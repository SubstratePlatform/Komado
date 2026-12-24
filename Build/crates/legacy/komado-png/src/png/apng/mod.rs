mod compose;
mod control;
mod datastream;
mod decode;
mod sequence;

pub(super) use compose::FrameComposer;
pub use compose::{
    frame_scratch_len, max_frame_scratch_len, rgba_canvas_len, rgba_pixel_bytes, snapshot_len,
};
pub use control::{Actl, BlendOp, DisposeOp, Fctl};
pub(super) use datastream::FdAtZlibSource;
pub use decode::{ApngBuffers, ApngFrameSink, NoFrames, decode_apng};
pub use sequence::Sequence;
