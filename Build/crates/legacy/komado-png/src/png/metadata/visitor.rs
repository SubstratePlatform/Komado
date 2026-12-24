//! Streaming ancillary chunk delivery to caller-owned metadata consumers

use komado_core::{ByteSource, Result};

use super::super::{ChunkDataReader, ChunkType, Ihdr, PngReader};
use super::syntax::SyntaxGate;

/// Receives ancillary chunk metadata as a stream of byte slices
///
/// The decoder validates PNG chunk ordering and CRC before calling
/// [`MetadataVisitor::end_chunk`], so a visitor only sees complete, verified
/// chunks. Slices passed to [`MetadataVisitor::chunk_data`] are bounded by the
/// decoder's small internal read buffer.
pub trait MetadataVisitor {
    /// Called before any data of an ancillary chunk is delivered
    fn begin_chunk(&mut self, kind: ChunkType, length: u32) -> Result<()>;

    /// Called for each sequential slice of the chunk's data
    fn chunk_data(&mut self, bytes: &[u8]) -> Result<()>;

    /// Called after the chunk's data and CRC are verified
    fn end_chunk(&mut self, kind: ChunkType) -> Result<()>;
}

impl<V: MetadataVisitor + ?Sized> MetadataVisitor for &mut V {
    fn begin_chunk(&mut self, kind: ChunkType, length: u32) -> Result<()> {
        (**self).begin_chunk(kind, length)
    }

    fn chunk_data(&mut self, bytes: &[u8]) -> Result<()> {
        (**self).chunk_data(bytes)
    }

    fn end_chunk(&mut self, kind: ChunkType) -> Result<()> {
        (**self).end_chunk(kind)
    }
}

/// Discards all ancillary metadata
#[derive(Clone, Copy, Debug, Default)]
pub struct NoMetadata;

impl MetadataVisitor for NoMetadata {
    fn begin_chunk(&mut self, _kind: ChunkType, _length: u32) -> Result<()> {
        Ok(())
    }

    fn chunk_data(&mut self, _bytes: &[u8]) -> Result<()> {
        Ok(())
    }

    fn end_chunk(&mut self, _kind: ChunkType) -> Result<()> {
        Ok(())
    }
}

/// Streams an already-opened ancillary chunk through `visitor`, then verifies CRC
pub fn visit_ancillary_chunk<S, V>(
    reader: &mut PngReader<'_, S>,
    ihdr: &Ihdr,
    visitor: &mut V,
    kind: ChunkType,
    length: u32,
) -> Result<()>
where
    S: ByteSource + ?Sized,
    V: MetadataVisitor + ?Sized,
{
    visitor.begin_chunk(kind, length)?;
    let mut gate = SyntaxGate::new(ihdr, kind, length)?;
    let mut buffer = [0u8; 64];
    loop {
        let read = reader.read_chunk_data(&mut buffer)?;
        if read == 0 {
            break;
        }
        gate.feed(&buffer[..read])?;
        visitor.chunk_data(&buffer[..read])?;
    }
    gate.finish()?;
    reader.finish_chunk()?;
    visitor.end_chunk(kind)
}
