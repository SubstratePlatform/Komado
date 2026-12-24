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
    /// tRNS is the "transparency" chunk
    pub const TRNS: Self = Self(*b"tRNS");
    /// bKGD is the "background color" chunk
    pub const BKGD: Self = Self(*b"bKGD");
    /// hIST is the "image histogram" chunk
    pub const HIST: Self = Self(*b"hIST");
    /// cHRM is the "primary chromaticities" chunk
    pub const CHRM: Self = Self(*b"cHRM");
    /// cICP is the "coding-independent code points" chunk
    pub const CICP: Self = Self(*b"cICP");
    /// gAMA is the "gamma" chunk
    pub const GAMA: Self = Self(*b"gAMA");
    /// iCCP is the "embedded ICC profile" chunk
    pub const ICCP: Self = Self(*b"iCCP");
    /// mDCV is the "mastering display color volume" chunk
    pub const MDCV: Self = Self(*b"mDCV");
    /// cLLI is the "content light level information" chunk
    pub const CLLI: Self = Self(*b"cLLI");
    /// sBIT is the "significant bits" chunk
    pub const SBIT: Self = Self(*b"sBIT");
    /// sRGB is the "standard RGB color space" chunk
    pub const SRGB: Self = Self(*b"sRGB");
    /// eXIf is the "EXIF metadata" chunk
    pub const EXIF: Self = Self(*b"eXIf");
    /// pHYs is the "physical pixel dimensions" chunk
    pub const PHYS: Self = Self(*b"pHYs");
    /// sPLT is the "suggested palette" chunk
    pub const SPLT: Self = Self(*b"sPLT");
    /// tIME is the "image last-modification time" chunk
    pub const TIME: Self = Self(*b"tIME");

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
