//! DEFLATE and zlib decoding (`no_std` and `no_alloc`)

#![no_std]
#![forbid(unsafe_code)]

mod deflate;
mod zlib;

pub use deflate::{InflateOutput, Inflater};
pub use zlib::{ZlibHeader, ZlibHeaderParser, inflate_zlib};
