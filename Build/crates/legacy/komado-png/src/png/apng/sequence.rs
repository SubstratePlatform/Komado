//! APNG fcTL and fdAT

use komado_core::{Error, Result};

use super::control::Actl;

/// Tracks the single monotonic sequence of APNG control and frame-data chunks
///
/// Sequence numbers start at zero and increment by one for every fcTL and fdAT
/// chunk, including fdAT chunks with an empty `frame_data` field.
pub struct Sequence {
    next: u32,
    frames_seen: u32,
    expecting_data: bool,
    fdat_chunks: u32,
    idat_was_first_frame: bool,
    expecting_idat: bool,
}

impl Sequence {
    /// Creates an empty sequence tracker
    pub const fn new() -> Self {
        Self {
            next: 0,
            frames_seen: 0,
            expecting_data: false,
            fdat_chunks: 0,
            idat_was_first_frame: false,
            expecting_idat: false,
        }
    }

    /// Number of fcTL chunks seen so far
    pub const fn frames_seen(&self) -> u32 {
        self.frames_seen
    }

    /// True when a single fcTL preceded IDAT, making the static image frame 0
    pub const fn idat_was_first_frame(&self) -> bool {
        self.idat_was_first_frame
    }

    /// Validates an fcTL sequence number and starts its frame
    ///
    /// `before_idat` is true only for an fcTL appearing before the first IDAT.
    pub fn begin_frame(
        &mut self,
        sequence_number: u32,
        actl: Actl,
        before_idat: bool,
    ) -> Result<()> {
        if self.expecting_data || sequence_number != self.next {
            return Err(Error::InvalidSequenceNumber);
        }
        if before_idat && self.frames_seen != 0 {
            return Err(Error::InvalidChunk);
        }
        if self.frames_seen >= actl.num_frames() {
            return Err(Error::InvalidApng);
        }
        self.next = self
            .next
            .checked_add(1)
            .ok_or(Error::InvalidSequenceNumber)?;
        self.frames_seen += 1;
        self.expecting_data = true;
        self.fdat_chunks = 0;
        if before_idat {
            self.idat_was_first_frame = true;
            self.expecting_idat = true;
        }
        Ok(())
    }

    /// Validates an fdAT sequence number for the pending frame
    pub fn accept_fdat(&mut self, sequence_number: u32) -> Result<()> {
        if !self.expecting_data || self.expecting_idat || sequence_number != self.next {
            return Err(Error::InvalidSequenceNumber);
        }
        self.next = self
            .next
            .checked_add(1)
            .ok_or(Error::InvalidSequenceNumber)?;
        self.fdat_chunks += 1;
        Ok(())
    }

    /// Marks IDAT as the data for frame 0 when an fcTL preceded IDAT
    pub fn finish_idat(&mut self) -> Result<()> {
        if self.expecting_idat {
            self.expecting_idat = false;
            self.expecting_data = false;
        }
        Ok(())
    }

    /// Completes an fdAT-backed frame after its zlib stream ends
    pub fn finish_fdat_frame(&mut self) -> Result<()> {
        if !self.expecting_data || self.fdat_chunks == 0 {
            return Err(Error::InvalidChunk);
        }
        self.expecting_data = false;
        self.fdat_chunks = 0;
        Ok(())
    }

    /// Validates the declared frame count at IEND
    pub fn finish(&self, actl: Actl) -> Result<()> {
        if self.expecting_data || self.frames_seen != actl.num_frames() {
            return Err(Error::InvalidApng);
        }
        Ok(())
    }
}

impl Default for Sequence {
    fn default() -> Self {
        Self::new()
    }
}
