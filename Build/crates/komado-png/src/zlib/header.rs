//! zlib stream header validation.
//!
//! Ref: https://www.rfc-editor.org/rfc/rfc1950#section-2.2

use komado_core::{Error, Result};

/// The compression method value that selects DEFLATE.
const COMPRESSION_METHOD_DEFLATE: u8 = 8;

/// The largest allowed `CINFO` value.
const MAX_WINDOW_BITS_CODE: u8 = 7;

/// `CINFO` is a four-bit field, and the window size is `1 << (CINFO + 8)`.
const MIN_WINDOW_BITS: u8 = 8;

/// The `FDICT` flag in the second header byte.
const FDICT_MASK: u8 = 0x20;

/// The modulus that the combined header value must satisfy.
const HEADER_CHECK_MODULUS: u16 = 31;

/// A validated zlib stream header.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ZlibHeader {
    cmf: u8,
    flg: u8,
}

impl ZlibHeader {
    /// Validates the zlib header (2 bytes)
    pub fn parse(bytes: [u8; 2]) -> Result<Self> {
        let [cmf, flg] = bytes;
        let compression_method = cmf & 0x0F;
        let window_bits_code = cmf >> 4;

        if compression_method != COMPRESSION_METHOD_DEFLATE
            || window_bits_code > MAX_WINDOW_BITS_CODE
            || flg & FDICT_MASK != 0
        {
            return Err(Error::InvalidZlibHeader);
        }

        let combined = u16::from(cmf) << 8 | u16::from(flg);
        if combined % HEADER_CHECK_MODULUS != 0 {
            return Err(Error::InvalidZlibHeader);
        }

        Ok(Self { cmf, flg })
    }

    /// Returns the compression method, which is always DEFLATE (for now? IDK)
    pub const fn compression_method(&self) -> u8 {
        self.cmf & 0x0F
    }

    /// Returns the base-2 logarithm of the window size (this is for the DEFLATE algo)
    pub const fn window_bits(&self) -> u8 {
        (self.cmf >> 4) + MIN_WINDOW_BITS
    }

    /// Returns the window size in bytes
    pub const fn window_size(&self) -> u32 {
        1u32 << self.window_bits()
    }

    /// Returns the compression level (FLEVEL gives it)
    pub const fn compression_level(&self) -> u8 {
        self.flg >> 6
    }
}

/// Incrementally parse a zlib header (yes. the header itself)
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ZlibHeaderParser {
    bytes: [u8; 2],
    filled: u8,
}

impl ZlibHeaderParser {
    /// Creates a parser waiting for the first header byte
    pub const fn new() -> Self {
        Self {
            bytes: [0; 2],
            filled: 0,
        }
    }

    /// Feeds the next header byte
    ///
    /// Returns `None` until both bytes have arrived, then returns the
    /// validated header
    pub fn feed(&mut self, byte: u8) -> Result<Option<ZlibHeader>> {
        if self.filled >= 2 {
            return Err(Error::InvalidZlibHeader);
        }

        self.bytes[self.filled as usize] = byte;
        self.filled += 1;

        if self.filled == 2 {
            ZlibHeader::parse(self.bytes).map(Some)
        } else {
            Ok(None)
        }
    }
}

impl Default for ZlibHeaderParser {
    fn default() -> Self {
        Self::new()
    }
}
