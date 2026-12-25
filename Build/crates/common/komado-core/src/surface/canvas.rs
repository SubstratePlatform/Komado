use crate::{Error, Result};

use super::PixelSink;

/// Random-access byte storage given by caller (aka, the output area)
pub trait Canvas: PixelSink {
    /// Reads the byte at row `row`, byte column `column`
    fn get_byte(&mut self, row: u32, column: u32) -> Result<u8>;

    /// Writes `value` at row `row`, byte column `column`
    fn set_byte(&mut self, row: u32, column: u32, value: u8) -> Result<()>;
}

/// A flat [`Canvas`] slice
pub struct FlatCanvas<'a> {
    bytes: &'a mut [u8],
    row_bytes: usize,
}

impl<'a> FlatCanvas<'a> {
    pub const fn new(bytes: &'a mut [u8], row_bytes: usize) -> Self {
        Self { bytes, row_bytes }
    }

    // just a helper for offsets
    fn offset(&self, row: u32, column: u32) -> Result<usize> {
        let column = column as usize;
        if column >= self.row_bytes {
            return Err(Error::CanvasTooSmall);
        }
        let start = (row as usize)
            .checked_mul(self.row_bytes)
            .and_then(|value| value.checked_add(column))
            .ok_or(Error::CanvasTooSmall)?;
        if start >= self.bytes.len() {
            return Err(Error::CanvasTooSmall);
        }
        Ok(start)
    }

    fn span_range(&self, row: u32, x: u32, len: usize) -> Result<core::ops::Range<usize>> {
        let x = x as usize;
        let end_col = x.checked_add(len).ok_or(Error::CanvasTooSmall)?;
        if end_col > self.row_bytes {
            return Err(Error::CanvasTooSmall);
        }
        let start = (row as usize)
            .checked_mul(self.row_bytes)
            .and_then(|value| value.checked_add(x))
            .ok_or(Error::CanvasTooSmall)?;
        let end = start.checked_add(len).ok_or(Error::CanvasTooSmall)?;
        if end > self.bytes.len() {
            return Err(Error::CanvasTooSmall);
        }
        Ok(start..end)
    }
}

impl PixelSink for FlatCanvas<'_> {
    fn present_span(&mut self, row: u32, x: u32, bytes: &[u8]) -> Result<()> {
        let range = self.span_range(row, x, bytes.len())?;
        self.bytes[range].copy_from_slice(bytes);
        Ok(())
    }
}

impl Canvas for FlatCanvas<'_> {
    fn get_byte(&mut self, row: u32, column: u32) -> Result<u8> {
        let offset = self.offset(row, column)?;
        Ok(self.bytes[offset])
    }

    fn set_byte(&mut self, row: u32, column: u32, value: u8) -> Result<()> {
        let offset = self.offset(row, column)?;
        self.bytes[offset] = value;
        Ok(())
    }
}
