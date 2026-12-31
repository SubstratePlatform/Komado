use komado_core::Result;

/// Receives decompressed bytes and exposes emitted history.
pub trait InflateOutput {
    /// Appends one decompressed byte.
    fn push_byte(&mut self, byte: u8) -> Result<()>;

    /// Returns the byte `distance` positions before the current end.
    ///
    /// `distance` is one-based, so 1 is the most recently emitted byte.
    fn byte_at(&mut self, distance: usize) -> Result<u8>;

    /// Returns the number of bytes emitted so far
    fn total(&self) -> u64;
}
