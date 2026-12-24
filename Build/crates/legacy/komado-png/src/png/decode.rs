use komado_core::{ByteSource, Canvas, Error, Result};

use super::metadata::{
    ChunkOrder, MetadataVisitor, NoMetadata, check_palette_indices, visit_ancillary_chunk,
};
use super::scanline::{
    FilterType, adam7_pass_dimensions, filter_bpp, place_adam7_row, row_bytes, unfilter_row,
};
use super::{ADAM7_PASSES, ChunkType, Ihdr, PngReader};
use crate::InflateOutput;

/// Required length of the raw scanline buffer for an image
pub fn raw_stream_len(ihdr: &Ihdr) -> Result<usize> {
    raw_stream_len_dims(ihdr, ihdr.width(), ihdr.height())
}

pub(crate) fn raw_stream_len_dims(ihdr: &Ihdr, width: u32, height: u32) -> Result<usize> {
    let channels = channels_for_color_type(ihdr.color_type())?;

    if ihdr.interlace_method() == 0 {
        let row_len = row_bytes(width, ihdr.bit_depth(), channels)?;
        return (row_len + 1)
            .checked_mul(height as usize)
            .ok_or(Error::OutOfRange);
    }

    let mut total = 0usize;
    for pass in 0..ADAM7_PASSES.len() {
        let (pass_width, pass_height) = adam7_pass_dimensions(width, height, pass)?;
        if pass_width == 0 || pass_height == 0 {
            continue;
        }
        let row_len = row_bytes(pass_width, ihdr.bit_depth(), channels)?;
        let stride = row_len.checked_add(1).ok_or(Error::OutOfRange)?;
        total = total
            .checked_add(
                stride
                    .checked_mul(pass_height as usize)
                    .ok_or(Error::OutOfRange)?,
            )
            .ok_or(Error::OutOfRange)?;
    }
    Ok(total)
}

/// Decodes a PNG image into `canvas`
pub fn decode_static_png<S, C>(
    reader: &mut PngReader<'_, S>,
    canvas: &mut C,
    row: &mut [u8],
    previous_row: &mut [u8],
    scratch: &mut [u8],
) -> Result<Ihdr>
where
    S: ByteSource + ?Sized,
    C: Canvas,
{
    decode_png_with_metadata(reader, canvas, row, previous_row, scratch, &mut NoMetadata)
}

/// Decodes a PNG image with metadata into `canvas`
pub fn decode_png_with_metadata<S, C, V>(
    reader: &mut PngReader<'_, S>,
    canvas: &mut C,
    row: &mut [u8],
    previous_row: &mut [u8],
    scratch: &mut [u8],
    visitor: &mut V,
) -> Result<Ihdr>
where
    S: ByteSource + ?Sized,
    C: Canvas,
    V: MetadataVisitor + ?Sized,
{
    reader.read_signature()?;
    let ihdr = reader.read_ihdr()?;
    decode_png_after_ihdr_with_metadata(
        reader,
        canvas,
        &ihdr,
        row,
        previous_row,
        scratch,
        visitor,
    )?;
    Ok(ihdr)
}

/// Decodes a PNG image after IHDR has been read
pub fn decode_static_png_after_ihdr<S, C>(
    reader: &mut PngReader<'_, S>,
    canvas: &mut C,
    ihdr: &Ihdr,
    row: &mut [u8],
    previous_row: &mut [u8],
    scratch: &mut [u8],
) -> Result<()>
where
    S: ByteSource + ?Sized,
    C: Canvas,
{
    decode_png_after_ihdr_with_metadata(
        reader,
        canvas,
        ihdr,
        row,
        previous_row,
        scratch,
        &mut NoMetadata,
    )
}

/// Decodes a PNG image with metadata after IHDR has been read
pub fn decode_png_after_ihdr_with_metadata<S, C, V>(
    reader: &mut PngReader<'_, S>,
    canvas: &mut C,
    ihdr: &Ihdr,
    row: &mut [u8],
    previous_row: &mut [u8],
    scratch: &mut [u8],
    visitor: &mut V,
) -> Result<()>
where
    S: ByteSource + ?Sized,
    C: Canvas,
    V: MetadataVisitor + ?Sized,
{
    let layout = Layout::new(*ihdr, ihdr.width(), ihdr.height())?;
    if scratch.len() < layout.stream_len
        || row.len() < layout.max_row_len
        || previous_row.len() < layout.max_row_len
    {
        return Err(Error::CanvasTooSmall);
    }

    let mut order = ChunkOrder::new();
    let mut header = reader.read_chunk_header()?;
    loop {
        match header.kind() {
            ChunkType::IDAT => break,
            ChunkType::IHDR | ChunkType::IEND => return Err(Error::InvalidChunk),
            kind if kind.is_critical() && kind != ChunkType::PLTE => {
                return Err(Error::UnknownCriticalChunk);
            }
            _ => {
                order.validate(ihdr, header, true)?;
                visit_ancillary_chunk(reader, ihdr, visitor, header.kind(), header.length())?;
                header = reader.read_chunk_header()?;
            }
        }
    }

    if ihdr.color_type() == 3 && !order.has_palette() {
        return Err(Error::InvalidChunk);
    }

    let scratch = &mut scratch[..layout.stream_len];
    {
        let mut output = RawStreamOutput::new(scratch);
        reader.inflate_idat(&mut output)?;
        if output.len() != layout.stream_len {
            return Err(Error::InvalidZlibStream);
        }
    }

    layout.unfilter_to_canvas(canvas, row, previous_row, scratch, order.palette_entries())?;
    canvas.flush()?;
    drain_to_iend(reader, ihdr, &mut order, visitor)
}

#[derive(Clone, Copy)]
pub(crate) struct Pass {
    pub adam7_pass: usize,
    pub row_len: usize,
    pub height: u32,
}

pub(crate) struct Layout {
    ihdr: Ihdr,
    bpp: usize,
    channels: u8,
    passes: [Pass; 7],
    pass_count: usize,
    max_row_len: usize,
    stream_len: usize,
}

impl Layout {
    pub(crate) fn new(ihdr: Ihdr, width: u32, height: u32) -> Result<Self> {
        let channels = channels_for_color_type(ihdr.color_type())?;
        let bpp = filter_bpp(ihdr.bit_depth(), channels);
        let mut passes = [Pass {
            adam7_pass: 0,
            row_len: 0,
            height: 0,
        }; 7];
        let mut pass_count = 0;
        let mut max_row_len = 0;
        let mut stream_len = 0usize;

        if ihdr.interlace_method() == 0 {
            let row_len = row_bytes(width, ihdr.bit_depth(), channels)?;
            passes[0] = Pass {
                adam7_pass: 0,
                row_len,
                height,
            };
            pass_count = 1;
            max_row_len = row_len;
            stream_len = (row_len + 1)
                .checked_mul(height as usize)
                .ok_or(Error::OutOfRange)?;
        } else {
            for adam7_pass in 0..ADAM7_PASSES.len() {
                let (pass_width, pass_height) = adam7_pass_dimensions(width, height, adam7_pass)?;
                if pass_width == 0 || pass_height == 0 {
                    continue;
                }
                let row_len = row_bytes(pass_width, ihdr.bit_depth(), channels)?;
                passes[pass_count] = Pass {
                    adam7_pass,
                    row_len,
                    height: pass_height,
                };
                pass_count += 1;
                max_row_len = max_row_len.max(row_len);
                let stride = row_len.checked_add(1).ok_or(Error::OutOfRange)?;
                stream_len = stream_len
                    .checked_add(
                        stride
                            .checked_mul(pass_height as usize)
                            .ok_or(Error::OutOfRange)?,
                    )
                    .ok_or(Error::OutOfRange)?;
            }
        }

        Ok(Self {
            ihdr,
            bpp,
            channels,
            passes,
            pass_count,
            max_row_len,
            stream_len,
        })
    }

    pub(crate) fn bpp(&self) -> usize {
        self.bpp
    }

    pub(crate) fn channels(&self) -> u8 {
        self.channels
    }

    pub(crate) fn passes(&self) -> &[Pass] {
        &self.passes[..self.pass_count]
    }

    pub(crate) fn max_row_len(&self) -> usize {
        self.max_row_len
    }

    pub(crate) fn stream_len(&self) -> usize {
        self.stream_len
    }

    fn unfilter_to_canvas<C: Canvas + ?Sized>(
        &self,
        canvas: &mut C,
        row: &mut [u8],
        previous_row: &mut [u8],
        scratch: &[u8],
        palette_entries: usize,
    ) -> Result<()> {
        let mut offset = 0usize;
        for pass_index in 0..self.pass_count {
            let pass = self.passes[pass_index];
            let stride = pass.row_len + 1;
            let row = &mut row[..pass.row_len];
            let previous_row = &mut previous_row[..pass.row_len];
            previous_row.fill(0);

            for pass_y in 0..pass.height {
                let filter = FilterType::from_byte(scratch[offset])?;
                let start = offset + 1;
                row.copy_from_slice(&scratch[start..start + pass.row_len]);
                unfilter_row(filter, self.bpp, row, previous_row)?;

                if self.ihdr.color_type() == 3 {
                    check_palette_indices(row, self.ihdr.bit_depth(), palette_entries)?;
                }

                if self.ihdr.interlace_method() == 0 {
                    for (column, &value) in row.iter().enumerate() {
                        canvas.set_byte(pass_y, column as u32, value)?;
                    }
                } else {
                    place_adam7_row(
                        canvas,
                        row,
                        self.ihdr.width(),
                        self.ihdr.bit_depth(),
                        self.channels,
                        pass.adam7_pass,
                        pass_y,
                    )?;
                }

                previous_row.copy_from_slice(row);
                offset += stride;
            }
        }
        Ok(())
    }
}

fn drain_to_iend<S, V>(
    reader: &mut PngReader<'_, S>,
    ihdr: &Ihdr,
    order: &mut ChunkOrder,
    visitor: &mut V,
) -> Result<()>
where
    S: ByteSource + ?Sized,
    V: MetadataVisitor + ?Sized,
{
    loop {
        let header = reader.read_chunk_header()?;
        if header.kind() == ChunkType::IEND {
            reader.finish_chunk()?;
            return Ok(());
        }
        if header.kind().is_critical() {
            return Err(Error::UnknownCriticalChunk);
        }
        order.validate(ihdr, header, reader.before_idat())?;
        visit_ancillary_chunk(reader, ihdr, visitor, header.kind(), header.length())?;
    }
}

fn channels_for_color_type(color_type: u8) -> Result<u8> {
    match color_type {
        0 => Ok(1),
        2 => Ok(3),
        3 => Ok(1),
        4 => Ok(2),
        6 => Ok(4),
        _ => Err(Error::InvalidIhdr),
    }
}

pub(crate) struct RawStreamOutput<'a> {
    scratch: &'a mut [u8],
    len: usize,
}

impl<'a> RawStreamOutput<'a> {
    pub(crate) fn new(scratch: &'a mut [u8]) -> Self {
        Self { scratch, len: 0 }
    }

    pub(crate) fn len(&self) -> usize {
        self.len
    }
}

impl InflateOutput for RawStreamOutput<'_> {
    fn push_byte(&mut self, byte: u8) -> Result<()> {
        let slot = self
            .scratch
            .get_mut(self.len)
            .ok_or(Error::CanvasTooSmall)?;
        *slot = byte;
        self.len += 1;
        Ok(())
    }

    fn byte_at(&mut self, distance: usize) -> Result<u8> {
        if distance == 0 || distance > self.len {
            return Err(Error::OutOfRange);
        }
        self.scratch
            .get(self.len - distance)
            .copied()
            .ok_or(Error::OutOfRange)
    }
}
