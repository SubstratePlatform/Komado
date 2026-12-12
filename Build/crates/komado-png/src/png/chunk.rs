//! PNG chunk names and headers.

use komado_core::{Error, Result};

/// A four-byte PNG chunk type
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChunkType([u8; 4]);

impl ChunkType {
    /// IHDR is the "image header" chunk (HEAD)
    pub const IHDR: Self = Self(*b"IHDR");
    /// PLTE is the "palette" chunk (PALT in tBMP)
    pub const PLTE: Self = Self(*b"PLTE");
    /// IDAT is the "image data" chunk (DATA)
    pub const IDAT: Self = Self(*b"IDAT");
    /// IEND is the "image trailer" chunk. for some reason. 
    /// This should imo be in the header but whatevs
    pub const IEND: Self = Self(*b"IEND");
    /// acTL is the "animation control" chunk
    pub const ACTL: Self = Self(*b"acTL");
    // fcTL is the "frame control" chunk
    pub const FCTL: Self = Self(*b"fcTL");
    /// fdAT is the "frame data" chunk
    pub const FDAT: Self = Self(*b"fdAT");

    /// Creates a chunk type
    pub const fn new(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    /// Returns the four bytes
    pub const fn as_bytes(&self) -> &[u8; 4] {
        &self.0
    }

    /// Checks that all four bytes are ASCII letters
    pub fn validate(&self) -> Result<()> {
        for &byte in &self.0 {
            if !byte.is_ascii_alphabetic() {
                return Err(Error::InvalidChunk);
            }
        }
        Ok(())
    }

    /// Returns true when the first byte is uppercase
    pub const fn is_critical(&self) -> bool {
        Self::is_upper(self.0[0])
    }

    /// Returns true when the first byte is lowercase
    pub const fn is_ancillary(&self) -> bool {
        !Self::is_upper(self.0[0])
    }

    /// Returns true when the second byte is lowercase
    pub const fn is_private(&self) -> bool {
        !Self::is_upper(self.0[1])
    }

    /// Returns true when the third byte is uppercase
    pub const fn is_reserved(&self) -> bool {
        Self::is_upper(self.0[2])
    }

    /// Returns true when the fourth byte is lowercase
    pub const fn is_safe_to_copy(&self) -> bool {
        !Self::is_upper(self.0[3])
    }

    const fn is_upper(byte: u8) -> bool {
        byte.is_ascii_uppercase()
    }
}

/// The length and type fields
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChunkHeader {
    length: u32,
    kind: ChunkType,
}

impl ChunkHeader {
    /// Creates a chunk header
    pub const fn new(length: u32, kind: ChunkType) -> Self {
        Self { length, kind }
    }

    /// Return data length in bytes
    pub const fn length(&self) -> u32 {
        self.length
    }

    /// Returns chunk type
    pub const fn kind(&self) -> ChunkType {
        self.kind
    }
}
