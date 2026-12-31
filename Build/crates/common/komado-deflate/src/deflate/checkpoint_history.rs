use komado_core::{Error, Result};

use super::checkpoints::Checkpoint;
use super::output::InflateOutput;

/// Recent-byte ring plus a caller-provided checkpoint table
pub struct CheckpointHistory<'a, M: Copy> {
    ring: &'a mut [u8],
    cursor: usize,
    len: usize,
    total: u64,
    checkpoints: &'a mut [Checkpoint<M>],
    checkpoint_count: usize,
}

impl<'a, M: Copy> CheckpointHistory<'a, M> {
    /// Creates an empty history
    pub fn new(ring: &'a mut [u8], checkpoints: &'a mut [Checkpoint<M>]) -> Self {
        Self {
            ring,
            cursor: 0,
            len: 0,
            total: 0,
            checkpoints,
            checkpoint_count: 0,
        }
    }

    /// Bytes emitted into this history
    pub const fn total(&self) -> u64 {
        self.total
    }

    /// Number of recorded checkpoints
    pub const fn checkpoint_count(&self) -> usize {
        self.checkpoint_count
    }

    /// Recorded checkpoints in capture order
    pub fn checkpoints(&self) -> &[Checkpoint<M>] {
        &self.checkpoints[..self.checkpoint_count]
    }

    /// Resets ring and checkpoints
    pub fn clear(&mut self) {
        self.cursor = 0;
        self.len = 0;
        self.total = 0;
        self.checkpoint_count = 0;
    }

    /// Records a checkpoint (when space remains)
    pub fn record_checkpoint(&mut self, checkpoint: Checkpoint<M>) -> Result<()> {
        if self.checkpoint_count >= self.checkpoints.len() {
            return Err(Error::OutOfRange);
        }
        self.checkpoints[self.checkpoint_count] = checkpoint;
        self.checkpoint_count += 1;
        Ok(())
    }

    /// Returns the latest checkpoint at or before `output_offset`
    pub fn checkpoint_before(&self, output_offset: u32) -> Option<Checkpoint<M>> {
        let mut found = None;
        for checkpoint in self.checkpoints() {
            if checkpoint.output_offset <= output_offset {
                found = Some(*checkpoint);
            } else {
                break;
            }
        }
        found
    }
}

impl<M: Copy> InflateOutput for CheckpointHistory<'_, M> {
    fn total(&self) -> u64 {
        self.total
    }

    fn push_byte(&mut self, byte: u8) -> Result<()> {
        if self.ring.is_empty() {
            return Err(Error::OutOfRange);
        }
        let index = self.cursor;
        self.ring[index] = byte;
        self.cursor = (self.cursor + 1) % self.ring.len();
        if self.len < self.ring.len() {
            self.len += 1;
        }
        self.total = self.total.checked_add(1).ok_or(Error::OutOfRange)?;
        Ok(())
    }

    fn byte_at(&mut self, distance: usize) -> Result<u8> {
        if distance == 0 || distance > self.len {
            return Err(Error::OutOfRange);
        }
        let end = if self.cursor == 0 {
            self.ring.len() - 1
        } else {
            self.cursor - 1
        };
        let index = (end + self.ring.len() - (distance - 1)) % self.ring.len();
        Ok(self.ring[index])
    }
}
