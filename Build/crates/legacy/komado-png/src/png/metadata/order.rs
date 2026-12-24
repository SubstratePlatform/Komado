//! PNG chunk ordering and duplicate-chunk validation

use komado_core::{Error, Result};

use super::super::{ChunkHeader, ChunkType, Ihdr};

/// Tracks which ordered chunks have appeared in the datastream
///
/// Enforces the standard chunk ordering rules from PNG Third Edition table 5.1
/// for the chunks the decoder understands, plus duplicate-chunk rules.
pub struct ChunkOrder {
    seen_plte: bool,
    seen_trns: bool,
    seen_actl: bool,
    seen_fctl_before_idat: bool,
    palette_entries: usize,
}

impl ChunkOrder {
    /// Creates an empty ordering tracker
    pub const fn new() -> Self {
        Self {
            seen_plte: false,
            seen_trns: false,
            seen_actl: false,
            seen_fctl_before_idat: false,
            palette_entries: 0,
        }
    }

    /// Number of entries declared by PLTE
    pub const fn palette_entries(&self) -> usize {
        self.palette_entries
    }

    /// True when a valid PLTE chunk has been seen
    pub const fn has_palette(&self) -> bool {
        self.seen_plte
    }

    /// Validates one chunk against PNG 3rd edition ordering and length rules
    ///
    /// `before_idat` is true before the first IDAT chunk has completed.
    pub fn validate(&mut self, ihdr: &Ihdr, header: ChunkHeader, before_idat: bool) -> Result<()> {
        let kind = header.kind();
        let length = header.length();

        if kind == ChunkType::PLTE {
            self.validate_plte(ihdr, length, before_idat)?;
            return Ok(());
        }

        if kind == ChunkType::TRNS {
            self.validate_trns(ihdr, length, before_idat)?;
            return Ok(());
        }

        if kind == ChunkType::ACTL {
            if self.seen_actl || !before_idat || length != 8 {
                return Err(Error::InvalidChunk);
            }
            self.seen_actl = true;
            return Ok(());
        }

        if kind == ChunkType::FCTL {
            if !self.seen_actl || length != 26 {
                return Err(Error::InvalidChunk);
            }
            if before_idat {
                if self.seen_fctl_before_idat {
                    return Err(Error::InvalidChunk);
                }
                self.seen_fctl_before_idat = true;
            }
            return Ok(());
        }

        if kind == ChunkType::FDAT {
            if !self.seen_actl || before_idat || length < 4 {
                return Err(Error::InvalidChunk);
            }
            return Ok(());
        }

        if matches!(
            kind,
            ChunkType::CHRM
                | ChunkType::CICP
                | ChunkType::GAMA
                | ChunkType::ICCP
                | ChunkType::MDCV
                | ChunkType::CLLI
                | ChunkType::SBIT
                | ChunkType::SRGB
        ) && (!before_idat || self.seen_plte)
        {
            return Err(Error::InvalidChunk);
        }

        if matches!(kind, ChunkType::BKGD | ChunkType::HIST)
            && (!before_idat || (ihdr.color_type() == 3 && !self.seen_plte))
        {
            return Err(Error::InvalidChunk);
        }

        if matches!(kind, ChunkType::EXIF | ChunkType::PHYS | ChunkType::SPLT) && !before_idat {
            return Err(Error::InvalidChunk);
        }

        validate_lengths(ihdr, kind, length, self.palette_entries)
    }

    fn validate_plte(&mut self, ihdr: &Ihdr, length: u32, before_idat: bool) -> Result<()> {
        if !before_idat || self.seen_plte {
            return Err(Error::InvalidChunk);
        }
        if matches!(ihdr.color_type(), 0 | 4)
            || length == 0
            || length > 768
            || !length.is_multiple_of(3)
        {
            return Err(Error::InvalidChunk);
        }
        let entries = (length / 3) as usize;
        if ihdr.color_type() == 3 && entries > (1usize << ihdr.bit_depth()) {
            return Err(Error::InvalidChunk);
        }
        self.seen_plte = true;
        self.palette_entries = entries;
        Ok(())
    }

    fn validate_trns(&mut self, ihdr: &Ihdr, length: u32, before_idat: bool) -> Result<()> {
        if self.seen_trns || !before_idat {
            return Err(Error::InvalidChunk);
        }
        match ihdr.color_type() {
            0 => {
                if length != 2 {
                    return Err(Error::InvalidChunk);
                }
            }
            2 => {
                if length != 6 {
                    return Err(Error::InvalidChunk);
                }
            }
            3 => {
                if !self.seen_plte || length == 0 || length as usize > self.palette_entries {
                    return Err(Error::InvalidChunk);
                }
            }
            _ => return Err(Error::InvalidChunk),
        }
        self.seen_trns = true;
        Ok(())
    }
}

impl Default for ChunkOrder {
    fn default() -> Self {
        Self::new()
    }
}

fn validate_lengths(
    ihdr: &Ihdr,
    kind: ChunkType,
    length: u32,
    palette_entries: usize,
) -> Result<()> {
    let expected = match kind {
        ChunkType::GAMA | ChunkType::CICP => 4,
        ChunkType::SRGB => 1,
        ChunkType::MDCV => 24,
        ChunkType::CLLI => 8,
        ChunkType::CHRM => 32,
        ChunkType::PHYS => 9,
        ChunkType::TIME => 7,
        ChunkType::BKGD => match ihdr.color_type() {
            0 | 4 => 2,
            2 | 6 => 6,
            3 => 1,
            _ => return Err(Error::InvalidIhdr),
        },
        ChunkType::HIST => return check_length(length, palette_entries * 2),
        ChunkType::SBIT => match ihdr.color_type() {
            0 => 1,
            2 | 3 => 3,
            4 => 2,
            6 => 4,
            _ => return Err(Error::InvalidIhdr),
        },
        _ => return Ok(()),
    };
    check_length(length, expected)
}

fn check_length(length: u32, expected: usize) -> Result<()> {
    if length as usize == expected {
        Ok(())
    } else {
        Err(Error::InvalidChunk)
    }
}
