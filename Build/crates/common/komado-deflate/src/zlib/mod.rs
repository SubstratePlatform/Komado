//! zlib stream handler
//!
//! Ref: https://www.rfc-editor.org/rfc/rfc1950

mod header;
mod stream;

pub use header::{ZlibHeader, ZlibHeaderParser};
pub use stream::inflate_zlib;
