//! DEFLATE and zlib decoding (`no_std` and `no_alloc`)

#![no_std]
#![forbid(unsafe_code)]

mod deflate;
mod zlib;

pub use deflate::{
    capture_checkpoint, Checkpoint, CheckpointHistory, InflateOutput, Inflater, WindowHistory,
};
pub use zlib::{inflate_zlib, ZlibHeader, ZlibHeaderParser};
