use komado_core::{Error, Result};

use super::super::{ChunkType, Ihdr};

pub(crate) struct SyntaxGate {
    kind: ChunkType,
    depth: u8,
    expected: usize,
    bytes: [u8; 9],
    len: usize,
}

impl SyntaxGate {
    pub(super) fn new(ihdr: &Ihdr, kind: ChunkType, length: u32) -> Result<Self> {
        let (expected, depth) = match kind {
            ChunkType::SBIT => {
                let channels = match ihdr.color_type() {
                    0 => 1,
                    2 | 3 => 3,
                    4 => 2,
                    6 => 4,
                    _ => return Err(Error::InvalidIhdr),
                };
                (
                    channels,
                    if ihdr.color_type() == 3 {
                        8
                    } else {
                        ihdr.bit_depth()
                    },
                )
            }
            ChunkType::SRGB | ChunkType::ICCP => (1, 0),
            ChunkType::GAMA => (4, 0),
            ChunkType::PHYS => (9, 0),
            _ => (0, 0),
        };
        if expected != 0 && length as usize != expected {
            return Err(Error::InvalidChunk);
        }
        Ok(Self {
            kind,
            depth,
            expected,
            bytes: [0; 9],
            len: 0,
        })
    }

    pub(super) fn feed(&mut self, bytes: &[u8]) -> Result<()> {
        if self.expected == 0 {
            return Ok(());
        }
        let end = self.len + bytes.len();
        if end > self.expected {
            return Err(Error::InvalidChunk);
        }
        self.bytes[self.len..end].copy_from_slice(bytes);
        self.len = end;
        if self.len == self.expected {
            self.check()?;
        }
        Ok(())
    }

    pub(super) fn finish(&self) -> Result<()> {
        if self.expected != 0 && self.len != self.expected {
            return Err(Error::InvalidChunk);
        }
        Ok(())
    }

    fn check(&self) -> Result<()> {
        match self.kind {
            ChunkType::SBIT => {
                for &value in &self.bytes[..self.expected] {
                    if value == 0 || value > self.depth {
                        return Err(Error::InvalidChunk);
                    }
                }
                Ok(())
            }
            ChunkType::SRGB => check_value(self.bytes[0] <= 3),
            ChunkType::PHYS => check_value(self.bytes[8] <= 1),
            ChunkType::ICCP => check_value(self.bytes[0] == 0),
            _ => Ok(()),
        }
    }
}

fn check_value(valid: bool) -> Result<()> {
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidChunk)
    }
}
