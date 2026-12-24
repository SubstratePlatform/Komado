use komado_core::{Canvas, Error, Result};

use super::super::Ihdr;
use super::super::decode::Layout;
use super::super::metadata::{Palette, Transparency};
use super::super::scanline::{ADAM7_PASSES, FilterType, adam7_pass_dimensions, unfilter_row};
use super::control::{BlendOp, DisposeOp, Fctl};

/// Bytes per composited pixel in the APNG output buffer
pub fn rgba_pixel_bytes(ihdr: &Ihdr) -> usize {
    if ihdr.bit_depth() == 16 { 8 } else { 4 }
}

/// Required byte length of the IHDR-sized APNG output buffer
pub fn rgba_canvas_len(ihdr: &Ihdr) -> Result<usize> {
    let row = (ihdr.width() as usize)
        .checked_mul(rgba_pixel_bytes(ihdr))
        .ok_or(Error::OutOfRange)?;
    row.checked_mul(ihdr.height() as usize)
        .ok_or(Error::OutOfRange)
}

/// Required bytes for a frame's `PREVIOUS` disposal snapshot
pub fn snapshot_len(fctl: &Fctl, pixel_bytes: usize) -> Result<usize> {
    (fctl.width() as usize)
        .checked_mul(fctl.height() as usize)
        .and_then(|pixels| pixels.checked_mul(pixel_bytes))
        .ok_or(Error::OutOfRange)
}

/// Required scratch bytes for one frame: inflated raw stream plus, for
/// `PREVIOUS` disposal, the pre-frame RGBA snapshot
pub fn frame_scratch_len(ihdr: &Ihdr, fctl: &Fctl, frame_index: u32) -> Result<usize> {
    let raw = Layout::new(*ihdr, fctl.width(), fctl.height())?.stream_len();
    let snapshot = if needs_snapshot(fctl, frame_index) {
        snapshot_len(fctl, rgba_pixel_bytes(ihdr))?
    } else {
        0
    };
    raw.checked_add(snapshot).ok_or(Error::OutOfRange)
}

/// Upper bound on [`frame_scratch_len`] for any frame in an APNG with `ihdr`
pub fn max_frame_scratch_len(ihdr: &Ihdr) -> Result<usize> {
    Layout::new(*ihdr, ihdr.width(), ihdr.height())?
        .stream_len()
        .checked_add(rgba_canvas_len(ihdr)?)
        .ok_or(Error::OutOfRange)
}

/// Effective disposal operation; first-frame PREVIOUS acts as BACKGROUND
pub fn effective_dispose_op(fctl: &Fctl, frame_index: u32) -> DisposeOp {
    if frame_index == 0 && fctl.dispose_op() == DisposeOp::Previous {
        DisposeOp::Background
    } else {
        fctl.dispose_op()
    }
}

/// True when `scratch` must hold the pre-frame output region for disposal
pub fn needs_snapshot(fctl: &Fctl, frame_index: u32) -> bool {
    effective_dispose_op(fctl, frame_index) == DisposeOp::Previous
}

/// Composes APNG frames into an IHDR-sized normalized RGBA canvas
pub(crate) struct FrameComposer<'a, C: ?Sized> {
    canvas: &'a mut C,
    ihdr: Ihdr,
    transparency: Transparency,
    row: &'a mut [u8],
    previous_row: &'a mut [u8],
    pixel_bytes: usize,
    max: u16,
}

impl<'a, C: Canvas + ?Sized> FrameComposer<'a, C> {
    /// Creates a composer bound to the caller's output and unfilter buffers
    pub(super) fn new(
        canvas: &'a mut C,
        ihdr: Ihdr,
        row: &'a mut [u8],
        previous_row: &'a mut [u8],
    ) -> Self {
        Self {
            canvas,
            ihdr,
            transparency: Transparency::new(),
            row,
            previous_row,
            pixel_bytes: rgba_pixel_bytes(&ihdr),
            max: sample_max(ihdr.bit_depth()),
        }
    }

    /// Borrows the output canvas for presentation
    pub(super) fn canvas(&mut self) -> &mut C {
        self.canvas
    }

    /// Borrows the tRNS key for capture while metadata chunks stream past
    pub(super) fn transparency_mut(&mut self) -> &mut Transparency {
        &mut self.transparency
    }

    /// Smallest of the two caller-provided unfilter row lengths
    pub(super) fn min_row_len(&self) -> usize {
        self.row.len().min(self.previous_row.len())
    }

    /// Initializes the whole output buffer to fully transparent black
    pub(super) fn clear_canvas(&mut self) -> Result<()> {
        let bytes_per_row = (self.ihdr.width() as usize) * self.pixel_bytes;
        for row in 0..self.ihdr.height() {
            for column in 0..bytes_per_row {
                self.canvas.set_byte(row, column as u32, 0)?;
            }
        }
        Ok(())
    }

    /// Unfilters a frame's raw stream and composites it into the canvas
    ///
    /// `scratch[..layout.stream_len()]` holds the inflated raw frame stream on
    /// entry. When [`needs_snapshot`] is true, `scratch[layout.stream_len()..]`
    /// receives the pre-frame RGBA pixels in frame row-major order for
    /// [`Self::dispose`]; keeping the snapshot after the raw stream avoids
    /// clobbering unread scanlines for sub-byte pixel depths.
    pub(super) fn compose(
        &mut self,
        layout: &Layout,
        fctl: &Fctl,
        frame_index: u32,
        scratch: &mut [u8],
        palette: &Palette,
    ) -> Result<()> {
        let save_previous = needs_snapshot(fctl, frame_index);
        let snapshot_base = layout.stream_len();
        let required = snapshot_base
            + if save_previous {
                snapshot_len(fctl, self.pixel_bytes)?
            } else {
                0
            };
        if scratch.len() < required {
            return Err(Error::CanvasTooSmall);
        }
        let interlaced = self.ihdr.interlace_method() != 0;
        let mut offset = 0usize;

        for pass in layout.passes() {
            let stride = pass.row_len + 1;
            let row = &mut self.row[..pass.row_len];
            let previous_row = &mut self.previous_row[..pass.row_len];
            previous_row.fill(0);

            let (x_origin, y_origin, x_step, y_step) = if interlaced {
                ADAM7_PASSES[pass.adam7_pass]
            } else {
                (0, 0, 1, 1)
            };
            let pass_width = if interlaced {
                adam7_pass_dimensions(fctl.width(), fctl.height(), pass.adam7_pass)?.0
            } else {
                fctl.width()
            };

            for pass_y in 0..pass.height {
                let filter = FilterType::from_byte(scratch[offset])?;
                let start = offset + 1;
                row.copy_from_slice(&scratch[start..start + pass.row_len]);
                unfilter_row(filter, layout.bpp(), row, previous_row)?;

                let local_y = y_origin + pass_y * y_step;
                for pass_x in 0..pass_width {
                    let local_x = x_origin + pass_x * x_step;
                    let dst_x = fctl.x_offset() + local_x;
                    let dst_y = fctl.y_offset() + local_y;
                    let source = decode_pixel(
                        row,
                        pass_x as usize,
                        &self.ihdr,
                        layout.channels(),
                        palette,
                        &self.transparency,
                        self.max,
                    )?;
                    let old = read_rgba(self.canvas, dst_y, dst_x, self.pixel_bytes)?;
                    let blended = if frame_index == 0 || fctl.blend_op() == BlendOp::Source {
                        source
                    } else {
                        composite_over(source, old, self.max)
                    };

                    if save_previous {
                        let snapshot_offset = snapshot_base
                            + ((local_y as usize * fctl.width() as usize) + local_x as usize)
                                * self.pixel_bytes;
                        write_rgba_bytes(
                            &mut scratch[snapshot_offset..snapshot_offset + self.pixel_bytes],
                            old,
                            self.pixel_bytes,
                        );
                    }
                    write_rgba(self.canvas, dst_y, dst_x, self.pixel_bytes, blended)?;
                }

                previous_row.copy_from_slice(row);
                offset += stride;
            }
        }

        if offset != layout.stream_len() {
            return Err(Error::InvalidZlibStream);
        }
        Ok(())
    }

    /// Applies this frame's disposal operation after it has been presented
    ///
    /// `snapshot` is the slice of caller scratch beginning at the raw stream
    /// end where [`Self::compose`] stored the pre-frame RGBA pixels.
    pub(super) fn dispose(&mut self, fctl: &Fctl, frame_index: u32, snapshot: &[u8]) -> Result<()> {
        match effective_dispose_op(fctl, frame_index) {
            DisposeOp::None => Ok(()),
            DisposeOp::Background => clear_region(self.canvas, fctl, self.pixel_bytes),
            DisposeOp::Previous => restore_region(self.canvas, fctl, self.pixel_bytes, snapshot),
        }
    }
}

fn clear_region<C: Canvas + ?Sized>(canvas: &mut C, fctl: &Fctl, pixel_bytes: usize) -> Result<()> {
    let start = (fctl.x_offset() as usize) * pixel_bytes;
    let end = (fctl.x_offset() as usize + fctl.width() as usize) * pixel_bytes;
    for local_y in 0..fctl.height() {
        let row = fctl.y_offset() + local_y;
        for column in start..end {
            canvas.set_byte(row, column as u32, 0)?;
        }
    }
    Ok(())
}

fn restore_region<C: Canvas + ?Sized>(
    canvas: &mut C,
    fctl: &Fctl,
    pixel_bytes: usize,
    snapshot: &[u8],
) -> Result<()> {
    let len = snapshot_len(fctl, pixel_bytes)?;
    let snapshot = snapshot.get(..len).ok_or(Error::CanvasTooSmall)?;
    let mut index = 0usize;
    for local_y in 0..fctl.height() {
        let row = fctl.y_offset() + local_y;
        for local_x in 0..fctl.width() {
            let slice = &snapshot[index..index + pixel_bytes];
            let pixel = read_rgba_bytes(slice, pixel_bytes);
            write_rgba(canvas, row, fctl.x_offset() + local_x, pixel_bytes, pixel)?;
            index += pixel_bytes;
        }
    }
    Ok(())
}

fn sample_max(bit_depth: u8) -> u16 {
    if bit_depth == 16 { u16::MAX } else { 255 }
}

fn scale_sample(raw: u16, bit_depth: u8) -> u16 {
    match bit_depth {
        16 | 8 => raw,
        4 => raw * 17,
        2 => raw * 85,
        1 => raw * 255,
        _ => 0,
    }
}

fn read_sample(row: &[u8], bit_offset: usize, bit_depth: u8) -> Result<u16> {
    if bit_depth == 16 {
        let index = bit_offset / 8;
        let bytes = row.get(index..index + 2).ok_or(Error::OutOfRange)?;
        return Ok(u16::from_be_bytes([bytes[0], bytes[1]]));
    }
    let index = bit_offset / 8;
    let byte = row.get(index).copied().ok_or(Error::OutOfRange)?;
    let shift = 8 - bit_depth - (bit_offset % 8) as u8;
    Ok((byte >> shift) as u16 & ((1u16 << bit_depth) - 1))
}

fn decode_pixel(
    row: &[u8],
    pixel: usize,
    ihdr: &Ihdr,
    channels: u8,
    palette: &Palette,
    transparency: &Transparency,
    max: u16,
) -> Result<[u16; 4]> {
    let depth = ihdr.bit_depth();
    let base = pixel * (depth as usize) * (channels as usize);
    let sample = |channel: usize| read_sample(row, base + channel * depth as usize, depth);

    match ihdr.color_type() {
        0 => {
            let gray = sample(0)?;
            let alpha = if transparency.matches(&[gray, 0, 0]) {
                0
            } else {
                max
            };
            let gray = scale_sample(gray, depth);
            Ok([gray, gray, gray, alpha])
        }
        2 => {
            let raw = [sample(0)?, sample(1)?, sample(2)?];
            let alpha = if transparency.matches(&raw) { 0 } else { max };
            Ok([
                scale_sample(raw[0], depth),
                scale_sample(raw[1], depth),
                scale_sample(raw[2], depth),
                alpha,
            ])
        }
        3 => {
            let index = sample(0)? as usize;
            Ok([
                palette.rgb_at(index)?[0] as u16,
                palette.rgb_at(index)?[1] as u16,
                palette.rgb_at(index)?[2] as u16,
                palette.alpha_at(index)? as u16,
            ])
        }
        4 => {
            let gray = scale_sample(sample(0)?, depth);
            Ok([gray, gray, gray, scale_sample(sample(1)?, depth)])
        }
        6 => Ok([
            scale_sample(sample(0)?, depth),
            scale_sample(sample(1)?, depth),
            scale_sample(sample(2)?, depth),
            scale_sample(sample(3)?, depth),
        ]),
        _ => Err(Error::InvalidIhdr),
    }
}

fn composite_over(src: [u16; 4], dst: [u16; 4], max: u16) -> [u16; 4] {
    let src_a = src[3];
    if src_a == 0 {
        return dst;
    }
    if src_a == max || dst[3] == 0 {
        return src;
    }
    let scale = max as u64;
    let inv = (max - src_a) as u64;
    let out_a = (src_a as u64 + (dst[3] as u64 * inv + scale / 2) / scale).min(scale) as u16;
    if out_a == 0 {
        return [0; 4];
    }
    let mut out = [0u16; 4];
    for channel in 0..3 {
        let weighted_dst = (dst[channel] as u64 * dst[3] as u64 * inv + scale / 2) / scale;
        let numerator = src[channel] as u64 * src_a as u64 + weighted_dst;
        out[channel] = ((numerator + out_a as u64 / 2) / out_a as u64).min(scale) as u16;
    }
    out[3] = out_a;
    out
}

fn read_rgba<C: Canvas + ?Sized>(
    canvas: &mut C,
    row: u32,
    column: u32,
    pixel_bytes: usize,
) -> Result<[u16; 4]> {
    let base = (column as usize) * pixel_bytes;
    let mut bytes = [0u8; 8];
    for (slot, target) in bytes[..pixel_bytes].iter_mut().enumerate() {
        *target = canvas.get_byte(row, (base + slot) as u32)?;
    }
    Ok(read_rgba_bytes(&bytes[..pixel_bytes], pixel_bytes))
}

fn write_rgba<C: Canvas + ?Sized>(
    canvas: &mut C,
    row: u32,
    column: u32,
    pixel_bytes: usize,
    pixel: [u16; 4],
) -> Result<()> {
    let base = (column as usize) * pixel_bytes;
    let mut bytes = [0u8; 8];
    write_rgba_bytes(&mut bytes[..pixel_bytes], pixel, pixel_bytes);
    for (slot, &value) in bytes[..pixel_bytes].iter().enumerate() {
        canvas.set_byte(row, (base + slot) as u32, value)?;
    }
    Ok(())
}

fn read_rgba_bytes(bytes: &[u8], pixel_bytes: usize) -> [u16; 4] {
    if pixel_bytes == 8 {
        [
            u16::from_be_bytes([bytes[0], bytes[1]]),
            u16::from_be_bytes([bytes[2], bytes[3]]),
            u16::from_be_bytes([bytes[4], bytes[5]]),
            u16::from_be_bytes([bytes[6], bytes[7]]),
        ]
    } else {
        [
            bytes[0] as u16,
            bytes[1] as u16,
            bytes[2] as u16,
            bytes[3] as u16,
        ]
    }
}

fn write_rgba_bytes(bytes: &mut [u8], pixel: [u16; 4], pixel_bytes: usize) {
    if pixel_bytes == 8 {
        for (slot, value) in pixel.iter().enumerate() {
            bytes[slot * 2..slot * 2 + 2].copy_from_slice(&value.to_be_bytes());
        }
    } else {
        for (slot, value) in pixel.iter().enumerate() {
            bytes[slot] = *value as u8;
        }
    }
}
