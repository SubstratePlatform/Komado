use komado_core::{Error, Result};

use super::InflateOutput;

pub struct WindowHistory<'a> {
    bytes: &'a mut [u8],
    cursor: usize,
    len: usize,
    total: u64,
}

impl<'a> WindowHistory<'a> {
    pub fn new(bytes: &'a mut [u8]) -> Self {
        Self {
            bytes,
            cursor: 0,
            len: 0,
            total: 0,
        }
    }

    pub const fn total(&self) -> u64 {
        self.total
    }

    pub fn clear(&mut self) {
        self.cursor = 0;
        self.len = 0;
        self.total = 0;
    }

    fn push(&mut self, byte: u8) -> Result<()> {
        if self.bytes.is_empty() {
            return Err(Error::OutOfRange);
        }
        let index = self.cursor;
        self.bytes[index] = byte;
        self.cursor = (self.cursor + 1) % self.bytes.len();
        if self.len < self.bytes.len() {
            self.len += 1;
        }
        self.total = self.total.checked_add(1).ok_or(Error::OutOfRange)?;
        Ok(())
    }
}

impl InflateOutput for WindowHistory<'_> {
    fn push_byte(&mut self, byte: u8) -> Result<()> {
        self.push(byte)
    }

    fn total(&self) -> u64 {
        self.total
    }

    fn byte_at(&mut self, distance: usize) -> Result<u8> {
        if distance == 0 || distance > self.len {
            return Err(Error::OutOfRange);
        }
        let end = if self.cursor == 0 {
            self.bytes.len() - 1
        } else {
            self.cursor - 1
        };
        let index = (end + self.bytes.len() - (distance - 1)) % self.bytes.len();
        Ok(self.bytes[index])
    }
}
