//! DEFLATE and zlib decoding

#![no_std]
#![forbid(unsafe_code)]

mod deflate;
mod zlib;

pub use deflate::{
    Checkpoint, CheckpointHistory, InflateOutput, Inflater, WindowHistory, capture,
    capture_checkpoint, replay_from,
};
pub use zlib::{ZlibHeader, ZlibHeaderParser, inflate_zlib};
