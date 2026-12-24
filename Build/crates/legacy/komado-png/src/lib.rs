//! PNG decoder for Komado

#![no_std]
#![forbid(unsafe_code)]

mod png;
mod zlib;

pub use png::{
    ADAM7_PASSES, Actl, ApngBuffers, ApngFrameSink, BlendOp, ChunkDataReader, ChunkHeader,
    ChunkOrder, ChunkType, DisposeOp, Fctl, FilterType, IDatSink, Ihdr, MetadataVisitor, NoFrames,
    NoMetadata, Palette, PngReader, Sequence, adam7_pass_dimensions, decode_apng,
    decode_png_after_ihdr_with_metadata, decode_png_with_metadata, decode_static_png,
    decode_static_png_after_ihdr, expand_canvas_row, filter_bpp, filter_byte, frame_scratch_len,
    gather_adam7_byte, max_frame_scratch_len, max_internal_state_bytes, place_adam7_row,
    raw_stream_len, rgba_canvas_len, rgba_pixel_bytes, row_bytes, snapshot_len, unfilter_byte,
    unfilter_row, visit_ancillary_chunk,
};
pub use zlib::{InflateOutput, Inflater, ZlibHeader, ZlibHeaderParser, inflate_zlib};
