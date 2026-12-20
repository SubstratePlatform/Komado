//! PNG decoder for Komado

#![no_std]
#![forbid(unsafe_code)]

mod png;
mod zlib;

pub use png::{ChunkDataReader, ChunkHeader, ChunkType, IDatSink, Ihdr, PngReader};
pub use zlib::{InflateOutput, Inflater, ZlibHeader, ZlibHeaderParser, inflate_zlib};
