//! Streaming APNG decoding and frame presentation

use komado_core::{ByteSource, Canvas, Error, Result};

use super::super::decode::{Layout, RawStreamOutput};
use super::super::metadata::{CaptureMetadata, ChunkOrder, MetadataVisitor, Palette};
use super::super::{ChunkType, Ihdr, PngReader};
use super::compose::{FrameComposer, rgba_canvas_len, rgba_pixel_bytes};
use super::datastream::{FdAtZlibSource, read_actl, read_fctl, read_fdat_sequence};
use super::{Actl, Fctl, Sequence};
use crate::zlib::inflate_zlib;

/// Caller-owned scratch buffers for APNG frame decoding
pub struct ApngBuffers<'a> {
    /// Unfilter working row, at least as wide as the largest frame scanline
    pub row: &'a mut [u8],
    /// Previous unfiltered row, at least as wide as the largest frame scanline
    pub previous_row: &'a mut [u8],
    /// Inflated raw frame stream followed by any `PREVIOUS` disposal snapshot
    pub scratch: &'a mut [u8],
}

/// Receives APNG frames in presentation order
///
/// The decoder owns the output buffer only for the duration of each callback;
/// implementations can present or copy the normalized RGBA pixels before
/// disposal happens.
pub trait ApngFrameSink {
    /// Called for the static fallback image when it is not part of the animation
    fn static_image(&mut self, _canvas: &mut dyn Canvas) -> Result<()> {
        Ok(())
    }

    /// Called after each animation frame is composed into `canvas`, before disposal
    fn present_frame(
        &mut self,
        frame: Fctl,
        index: u32,
        animation: Actl,
        canvas: &mut dyn Canvas,
    ) -> Result<()>;

    /// Commits any cached presentation state
    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}

/// Discards all presented frames
#[derive(Clone, Copy, Debug, Default)]
pub struct NoFrames;

impl ApngFrameSink for NoFrames {
    fn present_frame(
        &mut self,
        _frame: Fctl,
        _index: u32,
        _animation: Actl,
        _canvas: &mut dyn Canvas,
    ) -> Result<()> {
        Ok(())
    }
}

/// Decodes an APNG datastream and presents each animation frame
///
/// `canvas` is the IHDR-sized output buffer in normalized RGBA layout:
/// RGBA8888 for bit depths up to 8, and big-endian RGBA16 for bit depth 16.
/// Its required size is given by [`rgba_canvas_len`].
///
/// `buffers.scratch` holds the inflated frame's raw scanline stream followed by
/// the pre-frame RGBA snapshot when that frame uses `PREVIOUS` disposal; size it
/// with [`crate::max_frame_scratch_len`].
///
/// `palette` and `transparency` are caller-owned storage filled from PLTE and
/// tRNS, while `visitor` receives every ancillary metadata chunk after CRC
/// validation.
pub fn decode_apng<S, C, V, P>(
    reader: &mut PngReader<'_, S>,
    canvas: &mut C,
    buffers: ApngBuffers<'_>,
    palette: &mut Palette,
    visitor: &mut V,
    presenter: &mut P,
) -> Result<(Ihdr, Actl)>
where
    S: ByteSource + ?Sized,
    C: Canvas,
    V: MetadataVisitor + ?Sized,
    P: ApngFrameSink + ?Sized,
{
    reader.read_signature()?;
    let ihdr = reader.read_ihdr()?;
    let full_layout = Layout::new(ihdr, ihdr.width(), ihdr.height())?;
    if buffers.row.len() < full_layout.max_row_len()
        || buffers.previous_row.len() < full_layout.max_row_len()
        || buffers.scratch.len() < full_layout.stream_len()
        || rgba_canvas_len(&ihdr)? == 0
    {
        return Err(Error::CanvasTooSmall);
    }

    let ApngBuffers {
        row,
        previous_row,
        scratch,
    } = buffers;
    let mut composer = FrameComposer::new(canvas, ihdr, row, previous_row);
    let mut order = ChunkOrder::new();
    let mut sequence = Sequence::new();
    let mut actl: Option<Actl> = None;
    let mut pending_fctl: Option<Fctl> = None;
    let mut seen_idat = false;
    let mut frames_presented = 0u32;

    loop {
        let header = reader.read_chunk_header()?;
        match header.kind() {
            ChunkType::IEND => {
                reader.finish_chunk()?;
                let animation = actl.ok_or(Error::InvalidApng)?;
                sequence.finish(animation)?;
                composer.canvas().flush()?;
                presenter.flush()?;
                return Ok((ihdr, animation));
            }
            ChunkType::IHDR => return Err(Error::InvalidChunk),
            ChunkType::ACTL => {
                order.validate(&ihdr, header, reader.before_idat())?;
                let parsed = read_actl(reader, header)?;
                if actl.is_some() {
                    return Err(Error::InvalidChunk);
                }
                actl = Some(parsed);
            }
            ChunkType::FCTL => {
                let animation = actl.ok_or(Error::InvalidApng)?;
                order.validate(&ihdr, header, reader.before_idat())?;
                let fctl = read_fctl(reader, &ihdr, header)?;
                sequence.begin_frame(fctl.sequence_number(), animation, reader.before_idat())?;
                if reader.before_idat()
                    && (fctl.x_offset() != 0
                        || fctl.y_offset() != 0
                        || fctl.width() != ihdr.width()
                        || fctl.height() != ihdr.height())
                {
                    return Err(Error::InvalidApng);
                }
                pending_fctl = Some(fctl);
                if !reader.before_idat() && sequence.frames_seen() == 1 {
                    composer.clear_canvas()?;
                }
            }
            ChunkType::IDAT => {
                if seen_idat {
                    return Err(Error::InvalidChunk);
                }
                seen_idat = true;
                let first_frame = pending_fctl.take();
                if first_frame.is_some() != sequence.idat_was_first_frame() {
                    return Err(Error::InvalidSequenceNumber);
                }
                {
                    let mut output = RawStreamOutput::new(&mut scratch[..full_layout.stream_len()]);
                    reader.inflate_idat(&mut output)?;
                    if output.len() != full_layout.stream_len() {
                        return Err(Error::InvalidZlibStream);
                    }
                }
                sequence.finish_idat()?;

                if let Some(fctl) = first_frame {
                    composer.compose(&full_layout, &fctl, frames_presented, scratch, palette)?;
                    composer.canvas().flush()?;
                    presenter.present_frame(
                        fctl,
                        frames_presented,
                        actl.ok_or(Error::InvalidApng)?,
                        composer.canvas(),
                    )?;
                    composer.dispose(
                        &fctl,
                        frames_presented,
                        &scratch[full_layout.stream_len()..],
                    )?;
                    frames_presented += 1;
                } else {
                    let default = Fctl::default_image(&ihdr);
                    composer.compose(&full_layout, &default, 0, scratch, palette)?;
                    composer.canvas().flush()?;
                    presenter.static_image(composer.canvas())?;
                }
            }
            ChunkType::FDAT => {
                let animation = actl.ok_or(Error::InvalidApng)?;
                order.validate(&ihdr, header, reader.before_idat())?;
                let fctl = pending_fctl.ok_or(Error::InvalidSequenceNumber)?;
                read_fdat_sequence(reader, &mut sequence, header)?;

                let layout = Layout::new(ihdr, fctl.width(), fctl.height())?;
                let snap_len = if super::compose::needs_snapshot(&fctl, frames_presented) {
                    super::compose::snapshot_len(&fctl, rgba_pixel_bytes(&ihdr))?
                } else {
                    0
                };
                let required = layout
                    .stream_len()
                    .checked_add(snap_len)
                    .ok_or(Error::OutOfRange)?;
                if required > scratch.len() || layout.max_row_len() > composer.min_row_len() {
                    return Err(Error::CanvasTooSmall);
                }

                {
                    let mut metadata = CaptureMetadata::new(
                        ihdr,
                        &mut order,
                        palette,
                        composer.transparency_mut(),
                        visitor,
                    );
                    let mut fd_source = FdAtZlibSource::new(reader, &mut sequence, &mut metadata);
                    let mut output = RawStreamOutput::new(&mut scratch[..layout.stream_len()]);
                    inflate_zlib(&mut fd_source, &mut output)?;
                    fd_source.finish()?;
                    if output.len() != layout.stream_len() {
                        return Err(Error::InvalidZlibStream);
                    }
                }
                sequence.finish_fdat_frame()?;
                composer.compose(&layout, &fctl, frames_presented, scratch, palette)?;
                composer.canvas().flush()?;
                presenter.present_frame(fctl, frames_presented, animation, composer.canvas())?;
                composer.dispose(&fctl, frames_presented, &scratch[layout.stream_len()..])?;
                frames_presented += 1;
                pending_fctl = None;
            }
            _ if header.kind().is_critical() && header.kind() != ChunkType::PLTE => {
                return Err(Error::UnknownCriticalChunk);
            }
            _ => {
                let mut metadata = CaptureMetadata::new(
                    ihdr,
                    &mut order,
                    palette,
                    composer.transparency_mut(),
                    visitor,
                );
                metadata.visit(reader, header.kind(), header.length())?;
            }
        }
    }
}
