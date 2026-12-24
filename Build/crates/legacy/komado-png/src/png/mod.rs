//! PNG container primitives

mod apng;
mod chunk;
mod decode;
mod ihdr;
mod metadata;
mod reader;
mod scanline;

pub use apng::{
    Actl, ApngBuffers, ApngFrameSink, BlendOp, DisposeOp, Fctl, NoFrames, Sequence, decode_apng,
    frame_scratch_len, max_frame_scratch_len, rgba_canvas_len, rgba_pixel_bytes, snapshot_len,
};
pub use chunk::{ChunkHeader, ChunkType};
pub use decode::{
    decode_png_after_ihdr_with_metadata, decode_png_with_metadata, decode_static_png,
    decode_static_png_after_ihdr, raw_stream_len,
};
pub use ihdr::Ihdr;
pub use metadata::{
    ChunkOrder, MetadataVisitor, NoMetadata, Palette, expand_canvas_row, visit_ancillary_chunk,
};
pub use reader::{ChunkDataReader, IDatSink, PngReader};
pub use scanline::{
    ADAM7_PASSES, FilterType, adam7_pass_dimensions, filter_bpp, filter_byte, gather_adam7_byte,
    place_adam7_row, row_bytes, unfilter_byte, unfilter_row,
};

use core::mem::size_of;
use komado_core::{BitReader, ByteSource, Canvas, Crc32};

use crate::zlib::{AdlerOutput, InflateOutput, Inflater, ZlibHeader, ZlibHeaderParser};

pub const fn max_internal_state_bytes() -> usize {
    size_of::<Inflater>()
        + size_of::<ZlibHeaderParser>()
        + size_of::<ZlibHeader>()
        + size_of::<PngReader<'_, dyn ByteSource>>()
        + size_of::<reader::IdatZlibSource<'_, '_, dyn ByteSource>>()
        + size_of::<apng::FrameComposer<'_, dyn Canvas>>()
        + size_of::<metadata::CaptureMetadata<'_, dyn MetadataVisitor>>()
        + size_of::<apng::FdAtZlibSource<'_, '_, dyn ByteSource, dyn MetadataVisitor>>()
        + size_of::<decode::RawStreamOutput<'_>>()
        + size_of::<AdlerOutput<'_, dyn InflateOutput>>()
        + size_of::<BitReader<'_, dyn ByteSource>>()
        + size_of::<metadata::SyntaxGate>()
        + size_of::<ChunkOrder>()
        + size_of::<Sequence>()
        + size_of::<Option<Actl>>()
        + size_of::<Option<Fctl>>()
        + size_of::<Ihdr>()
        + size_of::<metadata::Transparency>()
        + size_of::<Crc32>()
        + size_of::<komado_core::Adler32>()
}
