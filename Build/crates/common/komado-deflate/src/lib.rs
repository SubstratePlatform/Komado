//! DEFLATE and zlib decoding (`no_std` and `no_alloc`)

#![no_std]
#![forbid(unsafe_code)]

mod deflate;
mod zlib;

pub use deflate::{Checkpoint, InflateOutput, Inflater, WindowHistory, capture_checkpoint};
pub use zlib::{ZlibHeader, ZlibHeaderParser, inflate_zlib};
