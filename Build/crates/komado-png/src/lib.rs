//! PNG decoder for Komado

#![no_std]
#![forbid(unsafe_code)]

mod png;

pub use png::{ChunkDataReader, ChunkHeader, ChunkType, IDatSink, Ihdr, PngReader};
