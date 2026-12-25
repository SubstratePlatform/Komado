use crate::Result;

/// Write-only display surface given by the caller
pub trait PixelSink {
    fn present_span(&mut self, row: u32, x: u32, bytes: &[u8]) -> Result<()>;

    fn flush(&mut self) -> Result<()> {
        Ok(())
    }
}
