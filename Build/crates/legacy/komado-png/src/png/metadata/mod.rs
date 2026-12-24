mod capture;
mod order;
mod palette;
mod syntax;
mod transparency;
mod visitor;

pub use capture::CaptureMetadata;
pub use order::ChunkOrder;
pub(super) use palette::check_palette_indices;
pub use palette::{Palette, expand_canvas_row};
pub(super) use syntax::SyntaxGate;
pub use transparency::Transparency;
pub use visitor::{MetadataVisitor, NoMetadata, visit_ancillary_chunk};
