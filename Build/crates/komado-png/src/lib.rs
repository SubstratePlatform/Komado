//! PNG decoder for Komado

#![no_std]
#![forbid(unsafe_code)]

mod png;
mod zlib;

pub use png::{
    ADAM7_PASSES, ChunkDataReader, ChunkHeader, ChunkType, FilterType, IDatSink, Ihdr, PngReader,
    adam7_pass_dimensions, filter_bpp, place_adam7_row, row_bytes, unfilter_row,
};
pub use zlib::{InflateOutput, Inflater, ZlibHeader, ZlibHeaderParser, inflate_zlib};
