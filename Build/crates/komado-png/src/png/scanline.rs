use komado_core::{Canvas, Error, Result};

/// PNG filters or smth
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum FilterType {
    None = 0,
    Sub = 1,
    Up = 2,
    Average = 3,
    Paeth = 4,
}

impl FilterType {
    /// Parses a filter byte
    pub fn from_byte(byte: u8) -> Result<Self> {
        match byte {
            0 => Ok(Self::None),
            1 => Ok(Self::Sub),
            2 => Ok(Self::Up),
            3 => Ok(Self::Average),
            4 => Ok(Self::Paeth),
            _ => Err(Error::InvalidFilter),
        }
    }
}

/// Number of bytes in a unfiltered scanline
pub fn row_bytes(width: u32, bit_depth: u8, channels: u8) -> Result<usize> {
    let bits_per_pixel = (bit_depth as usize)
        .checked_mul(channels as usize)
        .ok_or(Error::OutOfRange)?;
    let bits = (width as usize)
        .checked_mul(bits_per_pixel)
        .ok_or(Error::OutOfRange)?;
    Ok(bits.div_ceil(8))
}

/// Returns the bytes per complete pixel sample group used by filtering
pub fn filter_bpp(bit_depth: u8, channels: u8) -> usize {
    if bit_depth < 8 {
        1
    } else {
        ((bit_depth / 8) as usize) * (channels as usize)
    }
}

/// Unfilters one scanline in place (ram savings)
pub fn unfilter_row(filter: FilterType, bpp: usize, row: &mut [u8], previous: &[u8]) -> Result<()> {
    if !previous.is_empty() && previous.len() != row.len() {
        return Err(Error::OutOfRange);
    }

    match filter {
        FilterType::None => Ok(()),
        FilterType::Sub => {
            for index in 0..row.len() {
                let left = if index >= bpp { row[index - bpp] } else { 0 };
                row[index] = row[index].wrapping_add(left);
            }
            Ok(())
        }
        FilterType::Up => {
            for (index, byte) in row.iter_mut().enumerate() {
                let up = previous.get(index).copied().unwrap_or(0);
                *byte = byte.wrapping_add(up);
            }
            Ok(())
        }
        FilterType::Average => {
            for index in 0..row.len() {
                let left = if index >= bpp {
                    row[index - bpp] as u16
                } else {
                    0
                };
                let up = previous.get(index).copied().unwrap_or(0) as u16;
                row[index] = row[index].wrapping_add(((left + up) / 2) as u8);
            }
            Ok(())
        }
        FilterType::Paeth => {
            for index in 0..row.len() {
                let left = if index >= bpp { row[index - bpp] } else { 0 };
                let up = previous.get(index).copied().unwrap_or(0);
                let up_left = if index >= bpp {
                    previous.get(index - bpp).copied().unwrap_or(0)
                } else {
                    0
                };
                row[index] = row[index].wrapping_add(paeth(left, up, up_left));
            }
            Ok(())
        }
    }
}

fn paeth(left: u8, up: u8, up_left: u8) -> u8 {
    let left = left as i16;
    let up = up as i16;
    let up_left = up_left as i16;
    let p = left + up - up_left;
    let pa = (p - left).abs();
    let pb = (p - up).abs();
    let pc = (p - up_left).abs();

    if pa <= pb && pa <= pc {
        left as u8
    } else if pb <= pc {
        up as u8
    } else {
        up_left as u8
    }
}

/// Adam7 pass parameters (from spec and online)
pub const ADAM7_PASSES: [(u32, u32, u32, u32); 7] = [
    (0, 0, 8, 8),
    (4, 0, 8, 8),
    (0, 4, 4, 8),
    (2, 0, 4, 4),
    (0, 2, 2, 4),
    (1, 0, 2, 2),
    (0, 1, 1, 2),
];

/// Returns the dimensions after Adam7
pub fn adam7_pass_dimensions(width: u32, height: u32, pass: usize) -> Result<(u32, u32)> {
    let Some(&(x_origin, y_origin, x_step, y_step)) = ADAM7_PASSES.get(pass) else {
        return Err(Error::OutOfRange);
    };

    let pass_width = if width > x_origin {
        width.abs_diff(x_origin).div_ceil(x_step)
    } else {
        0
    };
    let pass_height = if height > y_origin {
        height.abs_diff(y_origin).div_ceil(y_step)
    } else {
        0
    };

    if pass_width == 0 || pass_height == 0 {
        Ok((0, 0))
    } else {
        Ok((pass_width, pass_height))
    }
}

/// Places the Adam7 scanline into the canvas
pub fn place_adam7_row(
    canvas: &mut impl Canvas,
    row: &[u8],
    image_width: u32,
    bit_depth: u8,
    channels: u8,
    pass: usize,
    pass_y: u32,
) -> Result<()> {
    let Some(&(x_origin, _y_origin, x_step, _y_step)) = ADAM7_PASSES.get(pass) else {
        return Err(Error::OutOfRange);
    };

    let y = ADAM7_PASSES[pass].1 + pass_y * ADAM7_PASSES[pass].3;
    let mut pass_x = 0u32;
    let mut bit_offset = 0usize;
    let row_bits = (row.len() as u32) * 8;

    while bit_offset < row_bits as usize {
        let x = x_origin + pass_x * x_step;
        if x >= image_width {
            break;
        }

        copy_sample(canvas, row, bit_depth, channels, bit_offset, y, x)?;
        bit_offset += (bit_depth as usize) * (channels as usize);
        pass_x += 1;
    }

    Ok(())
}

fn copy_sample(
    canvas: &mut impl Canvas,
    row: &[u8],
    bit_depth: u8,
    channels: u8,
    bit_offset: usize,
    y: u32,
    x: u32,
) -> Result<()> {
    let pixel_bits = (bit_depth as usize) * (channels as usize);
    let dst_bit = (x as usize) * pixel_bits;

    for bit in 0..pixel_bits {
        let value = get_bit(row, bit_offset + bit)?;
        let absolute = dst_bit + bit;
        let byte_index = (absolute / 8) as u32;
        let bit_index = 7 - (absolute % 8) as u8;
        let current = canvas.get_byte(y, byte_index)?;
        let mask = 1u8 << bit_index;
        let next = if value != 0 {
            current | mask
        } else {
            current & !mask
        };
        canvas.set_byte(y, byte_index, next)?;
    }

    Ok(())
}

fn get_bit(row: &[u8], bit_offset: usize) -> Result<u8> {
    let byte = row.get(bit_offset / 8).copied().ok_or(Error::OutOfRange)?;
    let shift = 7 - (bit_offset % 8) as u8;
    Ok((byte >> shift) & 1)
}
