use komado_core::{ByteSource, Error, Result};

use super::super::metadata::{CaptureMetadata, MetadataVisitor};
use super::super::{ChunkDataReader, ChunkHeader, ChunkType, Ihdr, PngReader};
use super::{Actl, Fctl, Sequence};

/// Reads an acTL chunk and verifies CRC
pub fn read_actl<S: ByteSource + ?Sized>(
    reader: &mut PngReader<'_, S>,
    header: ChunkHeader,
) -> Result<Actl> {
    let mut data = [0u8; 8];
    read_exact_chunk(reader, header, &mut data)?;
    Actl::parse(&data)
}

/// Reads an fcTL chunk and verifies CRC
pub fn read_fctl<S: ByteSource + ?Sized>(
    reader: &mut PngReader<'_, S>,
    ihdr: &Ihdr,
    header: ChunkHeader,
) -> Result<Fctl> {
    let mut data = [0u8; 26];
    read_exact_chunk(reader, header, &mut data)?;
    Fctl::parse(&data, ihdr)
}

/// Reads and validates the sequence number of an opened fdAT
pub fn read_fdat_sequence<S: ByteSource + ?Sized>(
    reader: &mut PngReader<'_, S>,
    sequence: &mut Sequence,
    header: ChunkHeader,
) -> Result<()> {
    if header.kind() != ChunkType::FDAT || header.length() < 4 {
        return Err(Error::InvalidApng);
    }
    let mut data = [0u8; 4];
    let mut filled = 0;
    while filled < data.len() {
        let read = reader.read_chunk_data(&mut data[filled..])?;
        if read == 0 {
            return Err(Error::UnexpectedEof);
        }
        filled += read;
    }
    sequence.accept_fdat(u32::from_be_bytes(data))
}

fn read_exact_chunk<S: ByteSource + ?Sized>(
    reader: &mut PngReader<'_, S>,
    header: ChunkHeader,
    data: &mut [u8],
) -> Result<()> {
    if header.length() as usize != data.len() {
        return Err(Error::InvalidApng);
    }
    let mut filled = 0;
    while filled < data.len() {
        let read = reader.read_chunk_data(&mut data[filled..])?;
        if read == 0 {
            return Err(Error::UnexpectedEof);
        }
        filled += read;
    }
    reader.finish_chunk()?;
    Ok(())
}

/// Feeds one frame's fdAT zlib stream to `inflate_zlib`
///
/// Ancillary chunks appearing between fdAT chunks are validated, delivered to
/// the metadata visitor, and skipped without ending the zlib stream.
pub struct FdAtZlibSource<'a, 'b, S: ByteSource + ?Sized, V: ?Sized> {
    reader: &'a mut PngReader<'b, S>,
    sequence: &'a mut Sequence,
    metadata: &'a mut CaptureMetadata<'a, V>,
}

impl<'a, 'b, S, V> FdAtZlibSource<'a, 'b, S, V>
where
    S: ByteSource + ?Sized,
    V: MetadataVisitor + ?Sized,
{
    /// Creates a source starting at an already-opened fdAT chunk
    pub fn new(
        reader: &'a mut PngReader<'b, S>,
        sequence: &'a mut Sequence,
        metadata: &'a mut CaptureMetadata<'a, V>,
    ) -> Self {
        Self {
            reader,
            sequence,
            metadata,
        }
    }

    /// Checks that the zlib stream ended on an fdAT boundary and defers the
    /// next chunk header to the outer chunk loop
    pub fn finish(&mut self) -> Result<()> {
        if self.reader.remaining() != 0 {
            return Err(Error::InvalidZlibStream);
        }
        self.reader.finish_chunk()?;
        let header = self.reader.peek_chunk_header()?;
        if header.kind() == ChunkType::FDAT {
            return Err(Error::InvalidApng);
        }
        self.reader.defer_chunk(header);
        Ok(())
    }
}

impl<S, V> ByteSource for FdAtZlibSource<'_, '_, S, V>
where
    S: ByteSource + ?Sized,
    V: MetadataVisitor + ?Sized,
{
    fn read_byte(&mut self) -> Result<u8> {
        loop {
            if self.reader.current_kind() != Some(ChunkType::FDAT) {
                return Err(Error::InvalidChunk);
            }
            if self.reader.remaining() != 0 {
                return self.reader.read_chunk_byte();
            }
            self.reader.finish_chunk()?;
            loop {
                let header = self.reader.peek_chunk_header()?;
                match header.kind() {
                    ChunkType::FDAT => {
                        self.reader.open_chunk(header)?;
                        read_fdat_sequence(self.reader, self.sequence, header)?;
                        break;
                    }
                    kind if kind.is_ancillary() => {
                        self.reader.open_chunk(header)?;
                        self.metadata.visit(self.reader, kind, header.length())?;
                    }
                    _ => return Err(Error::InvalidApng),
                }
            }
        }
    }
}
