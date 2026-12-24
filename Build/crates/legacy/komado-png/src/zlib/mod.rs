//! zlib stream handler
//!
//! Ref: https://www.rfc-editor.org/rfc/rfc1950

mod header;
mod inflate;
mod stream;
mod tables;

pub use header::{ZlibHeader, ZlibHeaderParser};
pub use inflate::{InflateOutput, Inflater};
pub(crate) use stream::AdlerOutput;
pub use stream::inflate_zlib;
