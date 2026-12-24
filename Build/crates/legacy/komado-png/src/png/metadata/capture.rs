//! Visitor decorator that captures palette and transparency for decoding

use komado_core::{ByteSource, Result};

use super::super::{ChunkHeader, ChunkType, Ihdr, PngReader, visit_ancillary_chunk};
use super::{ChunkOrder, MetadataVisitor, Palette, Transparency};

/// Captures PLTE and tRNS into caller-owned storage while forwarding every
/// chunk to an inner visitor
pub struct CaptureMetadata<'a, V: ?Sized> {
    ihdr: Ihdr,
    order: &'a mut ChunkOrder,
    palette: &'a mut Palette,
    transparency: &'a mut Transparency,
    inner: &'a mut V,
    current: ChunkType,
}

impl<'a, V: ?Sized> CaptureMetadata<'a, V> {
    /// Wraps `inner`, storing palette and transparency data in caller storage
    pub fn new(
        ihdr: Ihdr,
        order: &'a mut ChunkOrder,
        palette: &'a mut Palette,
        transparency: &'a mut Transparency,
        inner: &'a mut V,
    ) -> Self {
        Self {
            ihdr,
            order,
            palette,
            transparency,
            inner,
            current: ChunkType::new([0; 4]),
        }
    }

    /// Validates chunk ordering, then streams one ancillary chunk through both
    /// capture and `inner` before checking its CRC
    pub fn visit<S: ByteSource + ?Sized>(
        &mut self,
        reader: &mut PngReader<'_, S>,
        kind: ChunkType,
        length: u32,
    ) -> Result<()>
    where
        V: MetadataVisitor,
    {
        self.order.validate(
            &self.ihdr,
            ChunkHeader::new(length, kind),
            reader.before_idat(),
        )?;
        let ihdr = self.ihdr;
        visit_ancillary_chunk(reader, &ihdr, self, kind, length)
    }
}

impl<V: MetadataVisitor + ?Sized> MetadataVisitor for CaptureMetadata<'_, V> {
    fn begin_chunk(&mut self, kind: ChunkType, length: u32) -> Result<()> {
        self.current = kind;
        if kind == ChunkType::PLTE {
            self.palette.begin_plte(length)?;
        } else if kind == ChunkType::TRNS {
            if self.ihdr.color_type() == 3 {
                self.palette.begin_trns(length)?;
            } else {
                self.transparency.begin_trns(&self.ihdr, length)?;
            }
        }
        self.inner.begin_chunk(kind, length)
    }

    fn chunk_data(&mut self, bytes: &[u8]) -> Result<()> {
        if self.current == ChunkType::PLTE {
            self.palette.push_plte(bytes)?;
        } else if self.current == ChunkType::TRNS {
            if self.ihdr.color_type() == 3 {
                self.palette.push_trns(bytes)?;
            } else {
                self.transparency.push_trns(&self.ihdr, bytes)?;
            }
        }
        self.inner.chunk_data(bytes)
    }

    fn end_chunk(&mut self, kind: ChunkType) -> Result<()> {
        self.inner.end_chunk(kind)
    }
}
