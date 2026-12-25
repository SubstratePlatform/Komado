use crate::{ByteSource, Result};

/// A byte source that can save and restore a read position
pub trait Rewind: ByteSource {
    /// Opaque position marker
    type Mark: Copy;

    /// Captures the current read position
    fn mark(&self) -> Self::Mark;

    /// Restores a previously captured read position
    fn restore(&mut self, mark: Self::Mark) -> Result<()>;
}
