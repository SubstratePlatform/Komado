//! Transparent color key for greyscale and truecolor PNGs

use komado_core::{Error, Result};

use super::super::Ihdr;

/// Transparent color key carried by tRNS for color types 0 and 2
///
/// Indexed-color transparency is stored in [`super::Palette`] instead.
#[derive(Clone, Copy, Debug, Default)]
pub struct Transparency {
    key: [u16; 3],
    len: usize,
    expected: usize,
    written: usize,
}

impl Transparency {
    /// Creates an empty transparency key
    pub const fn new() -> Self {
        Self {
            key: [0; 3],
            len: 0,
            expected: 0,
            written: 0,
        }
    }

    /// Starts a tRNS chunk for `ihdr`; non-key color types are ignored
    pub fn begin_trns(&mut self, ihdr: &Ihdr, length: u32) -> Result<()> {
        let (len, expected) = match (ihdr.color_type(), length) {
            (0, 2) => (1, 2),
            (2, 6) => (3, 6),
            (0 | 2, _) => return Err(Error::InvalidChunk),
            _ => (0, 0),
        };
        self.len = len;
        self.expected = expected;
        self.written = 0;
        Ok(())
    }

    /// Appends tRNS bytes for `ihdr`, masking off unused sample bits
    pub fn push_trns(&mut self, ihdr: &Ihdr, bytes: &[u8]) -> Result<()> {
        if self.expected == 0 || ihdr.color_type() == 3 {
            return Ok(());
        }
        let end = self.written + bytes.len();
        if end > self.expected {
            return Err(Error::InvalidChunk);
        }
        let mask = if ihdr.bit_depth() < 16 {
            (1u16 << ihdr.bit_depth()) - 1
        } else {
            u16::MAX
        };
        for (slot, &byte) in bytes.iter().enumerate() {
            let index = self.written + slot;
            let high = u16::from(byte) << 8;
            let low = u16::from(byte);
            let value = if index.is_multiple_of(2) { high } else { low };
            self.key[index / 2] = value & mask;
        }
        self.written = end;
        Ok(())
    }

    /// Returns true when the raw (unscaled) sample triple matches the key
    pub fn matches(&self, samples: &[u16; 3]) -> bool {
        if self.len == 0 {
            return false;
        }
        samples[..self.len] == self.key[..self.len]
    }
}
