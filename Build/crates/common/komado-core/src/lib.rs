//! The core engine shared by Komado image decoders

#![no_std]
#![forbid(unsafe_code)]

mod checksum;
mod entropy;
mod error;
mod io;
mod surface;

pub use checksum::{Adler32, Checksum, Crc32};
pub use entropy::{Huffman, MAX_CODE_LENGTH};
pub use error::{Error, Result};
pub use io::{BitReader, BitState, ByteSource, Rewind, SliceSource};
pub use surface::{Canvas, FlatCanvas, PixelSink};
