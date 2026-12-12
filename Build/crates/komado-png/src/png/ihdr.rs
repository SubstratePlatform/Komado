use komado_core::{Error, Result};

const MAX_DIMENSION: u32 = 0x7FFF_FFFF;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Ihdr {
    width: u32,
    height: u32,
    bit_depth: u8,
    color_type: u8,
    compression: u8,
    filter_method: u8,
    interlace_method: u8,
}

impl Ihdr {
    /// Parses the IHDR payload (13 bytes)
    ///
    /// Returns [`Error::InvalidIhdr`] when errors arise
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() != 13 {
            return Err(Error::InvalidIhdr);
        }

        let width = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
        let height = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
        let bit_depth = data[8];
        let color_type = data[9];
        let compression = data[10];
        let filter_method = data[11];
        let interlace_method = data[12];

        if width == 0
            || height == 0
            || width > MAX_DIMENSION
            || height > MAX_DIMENSION
            || compression != 0
            || filter_method != 0
            || interlace_method > 1
            || !valid_depth(bit_depth, color_type)
        {
            return Err(Error::InvalidIhdr);
        }

        Ok(Self {
            width,
            height,
            bit_depth,
            color_type,
            compression,
            filter_method,
            interlace_method,
        })
    }

    /// Returns the image width in pixels
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Returns the image height in pixels
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Returns the sample depth in bits
    pub const fn bit_depth(&self) -> u8 {
        self.bit_depth
    }

    /// Returns the PNG color type
    pub const fn color_type(&self) -> u8 {
        self.color_type
    }

    /// Returns the compression method
    pub const fn compression(&self) -> u8 {
        self.compression
    }

    /// Returns the filter method
    pub const fn filter_method(&self) -> u8 {
        self.filter_method
    }

    /// Returns the interlace method
    pub const fn interlace_method(&self) -> u8 {
        self.interlace_method
    }
}

fn valid_depth(depth: u8, color_type: u8) -> bool {
    match color_type {
        0 => matches!(depth, 1 | 2 | 4 | 8 | 16),
        2 | 4 | 6 => matches!(depth, 8 | 16),
        3 => matches!(depth, 1 | 2 | 4 | 8),
        _ => false,
    }
}
