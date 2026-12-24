#[path = "metadata/order_test.rs"]
mod order_test;

#[path = "metadata/palette_test.rs"]
mod palette_test;

#[path = "metadata/syntax_test.rs"]
mod syntax_test;

#[path = "metadata/visitor_test.rs"]
mod visitor_test;

pub(super) use super::support::{chunk, ihdr, png, zlib_stored};
