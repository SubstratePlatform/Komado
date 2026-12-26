use komado_core::{BitState, Rewind};

/// A saved inflate cursor position
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Checkpoint<M: Copy> {
    /// Source position at a block header
    pub header_mark: M,
    /// Source position for the next compressed bit to read
    pub saved_mark: M,
    /// Output bytes produced before `saved_mark`
    pub output_offset: u32,
    /// Buffered bit state at the block header
    pub header_bits: BitState,
    /// Buffered bit state at `saved_mark`
    pub saved_bits: BitState,
    /// Reserved for block kind and future flags
    pub flags: u16,
}

impl<M: Copy> Checkpoint<M> {
    pub const fn new(
        header_mark: M,
        saved_mark: M,
        output_offset: u32,
        header_bits: BitState,
        saved_bits: BitState,
        flags: u16,
    ) -> Self {
        Self {
            header_mark,
            saved_mark,
            output_offset,
            header_bits,
            saved_bits,
            flags,
        }
    }
}

/// Captures the current cursor for a checkpoint
pub fn capture_checkpoint<S>(
    source: &S,
    header_mark: S::Mark,
    output_offset: u32,
    header_bits: BitState,
    saved_bits: BitState,
    flags: u16,
) -> Checkpoint<S::Mark>
where
    S: Rewind + ?Sized,
{
    Checkpoint::new(
        header_mark,
        source.mark(),
        output_offset,
        header_bits,
        saved_bits,
        flags,
    )
}
