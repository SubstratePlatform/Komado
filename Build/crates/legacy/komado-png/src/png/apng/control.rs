//! APNG animation and frame control chunks

use komado_core::{Error, Result};

use super::super::Ihdr;

const MAX_DIMENSION: u32 = 0x7FFF_FFFF;

/// Animation control from the acTL chunk
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Actl {
    num_frames: u32,
    num_plays: u32,
}

impl Actl {
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() != 8 {
            return Err(Error::InvalidApng);
        }
        let num_frames = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
        let num_plays = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
        if num_frames == 0 {
            return Err(Error::InvalidApng);
        }
        Ok(Self {
            num_frames,
            num_plays,
        })
    }

    /// Total number of frames in the animation
    pub const fn num_frames(&self) -> u32 {
        self.num_frames
    }

    /// Number of plays; zero means loop indefinitely
    pub const fn num_plays(&self) -> u32 {
        self.num_plays
    }
}

/// Frame disposal operation
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum DisposeOp {
    None = 0,
    Background = 1,
    Previous = 2,
}

impl DisposeOp {
    /// Parses one byte from an fcTL chunk
    pub fn from_byte(byte: u8) -> Result<Self> {
        match byte {
            0 => Ok(Self::None),
            1 => Ok(Self::Background),
            2 => Ok(Self::Previous),
            _ => Err(Error::InvalidDisposeOp),
        }
    }
}

/// Frame blend operation
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum BlendOp {
    Source = 0,
    Over = 1,
}

impl BlendOp {
    /// Parses one byte from an fcTL chunk
    pub fn from_byte(byte: u8) -> Result<Self> {
        match byte {
            0 => Ok(Self::Source),
            1 => Ok(Self::Over),
            _ => Err(Error::InvalidBlendOp),
        }
    }
}

/// Frame control from the fcTL chunk
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Fctl {
    sequence_number: u32,
    width: u32,
    height: u32,
    x_offset: u32,
    y_offset: u32,
    delay_num: u16,
    delay_den: u16,
    dispose_op: DisposeOp,
    blend_op: BlendOp,
}

impl Fctl {
    pub fn parse(data: &[u8], ihdr: &Ihdr) -> Result<Self> {
        if data.len() != 26 {
            return Err(Error::InvalidApng);
        }
        let sequence_number = be_u32(&data[0..4]);
        let width = be_u32(&data[4..8]);
        let height = be_u32(&data[8..12]);
        let x_offset = be_u32(&data[12..16]);
        let y_offset = be_u32(&data[16..20]);
        let delay_num = u16::from_be_bytes([data[20], data[21]]);
        let delay_den = u16::from_be_bytes([data[22], data[23]]);
        let dispose_op = DisposeOp::from_byte(data[24])?;
        let blend_op = BlendOp::from_byte(data[25])?;

        if width == 0
            || height == 0
            || width > MAX_DIMENSION
            || height > MAX_DIMENSION
            || u64::from(x_offset) + u64::from(width) > u64::from(ihdr.width())
            || u64::from(y_offset) + u64::from(height) > u64::from(ihdr.height())
        {
            return Err(Error::InvalidApng);
        }

        Ok(Self {
            sequence_number,
            width,
            height,
            x_offset,
            y_offset,
            delay_num,
            delay_den,
            dispose_op,
            blend_op,
        })
    }

    /// Sequence number of le chunk
    pub const fn sequence_number(&self) -> u32 {
        self.sequence_number
    }

    /// Width of the frame region
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Height of the frame region
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Horizontal origin of the frame region
    pub const fn x_offset(&self) -> u32 {
        self.x_offset
    }

    /// Vertical origin of the frame region
    pub const fn y_offset(&self) -> u32 {
        self.y_offset
    }

    /// Frame delay numerator
    pub const fn delay_num(&self) -> u16 {
        self.delay_num
    }

    /// Frame delay denominator; zero means 100
    pub const fn delay_den(&self) -> u16 {
        self.delay_den
    }

    /// Disposal operation for this frame
    pub const fn dispose_op(&self) -> DisposeOp {
        self.dispose_op
    }

    /// Blend operation for this frame
    pub const fn blend_op(&self) -> BlendOp {
        self.blend_op
    }

    /// Creates a control describing the IHDR-sized static image
    pub(crate) fn default_image(ihdr: &Ihdr) -> Self {
        Self {
            sequence_number: 0,
            width: ihdr.width(),
            height: ihdr.height(),
            x_offset: 0,
            y_offset: 0,
            delay_num: 0,
            delay_den: 0,
            dispose_op: DisposeOp::None,
            blend_op: BlendOp::Source,
        }
    }

    /// Effective frame delay in 1/100ths of a second, saturating at u16::MAX
    pub const fn delay_cs(&self) -> u16 {
        let den = if self.delay_den == 0 {
            100
        } else {
            self.delay_den
        };
        let ticks = (self.delay_num as u32) * 100 / (den as u32);
        if ticks > u16::MAX as u32 {
            u16::MAX
        } else {
            ticks as u16
        }
    }
}

fn be_u32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}
