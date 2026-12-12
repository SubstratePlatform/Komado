use komado_core::{ByteSource, Crc32, Error, Result};

use super::{ChunkHeader, ChunkType, Ihdr};

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const MAX_CHUNK_LENGTH: u32 = 0x7FFF_FFFF;

/// Receives IDAT bytes
pub trait IDatSink {
    /// Pushes the next IDAT bytes
    fn push(&mut self, bytes: &[u8]) -> Result<()>;
}

/// Reads bytes from the current chunk
pub trait ChunkDataReader {
    /// Reads up to `out.len()` bytes from the current chunk
    ///
    /// Returns the number of bytes read. Zero means the chunk data is fully
    /// consumed btw
    fn read_chunk_data(&mut self, out: &mut [u8]) -> Result<usize>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ContainerState {
    Signature,
    BeforeIhdr,
    BeforeIdat,
    InIdat,
    AfterIdat,
    Done,
}

/// Streams PNG chunks from a borrowed byte source
pub struct PngReader<'a, S: ?Sized> {
    source: &'a mut S,
    state: ContainerState,
    current: Option<ChunkHeader>,
    remaining: u32,
    crc: Crc32,
}

impl<'a, S: ByteSource + ?Sized> PngReader<'a, S> {
    /// Creates a reader at the PNG signature
    pub const fn new(source: &'a mut S) -> Self {
        Self {
            source,
            state: ContainerState::Signature,
            current: None,
            remaining: 0,
            crc: Crc32::new(),
        }
    }

    /// Reads and validates the eight-byte PNG signature
    pub fn read_signature(&mut self) -> Result<()> {
        if self.state != ContainerState::Signature {
            return Err(Error::InvalidChunk);
        }

        for &expected in &SIGNATURE {
            if self.source.read_byte()? != expected {
                return Err(Error::InvalidChunk);
            }
        }
        self.state = ContainerState::BeforeIhdr;
        Ok(())
    }

    /// Reads and validates the next chunk's length and type fields
    pub fn read_chunk_header(&mut self) -> Result<ChunkHeader> {
        if self.state == ContainerState::Signature || self.state == ContainerState::Done {
            return Err(Error::InvalidChunk);
        }

        let length = read_be_u32(self.source)?;
        let kind = ChunkType::new(read_four_bytes(self.source)?);
        kind.validate()?;

        if length > MAX_CHUNK_LENGTH {
            return Err(Error::InvalidChunk);
        }
        if kind.is_critical()
            && !matches!(
                kind,
                ChunkType::IHDR | ChunkType::PLTE | ChunkType::IDAT | ChunkType::IEND
            )
        {
            return Err(Error::UnknownCriticalChunk);
        }
        if kind == ChunkType::IEND && length != 0 {
            return Err(Error::InvalidChunk);
        }

        match self.state {
            ContainerState::BeforeIhdr if kind != ChunkType::IHDR => {
                return Err(Error::InvalidChunk);
            }
            ContainerState::InIdat | ContainerState::AfterIdat => {
                if kind == ChunkType::IDAT && self.state == ContainerState::AfterIdat {
                    return Err(Error::InvalidChunk);
                }
                if kind == ChunkType::PLTE || kind == ChunkType::ACTL {
                    return Err(Error::InvalidChunk);
                }
            }
            _ => {}
        }

        let mut crc = Crc32::new();
        crc.update(kind.as_bytes());
        self.current = Some(ChunkHeader::new(length, kind));
        self.remaining = length;
        self.crc = crc;
        Ok(ChunkHeader::new(length, kind))
    }

    /// Reads IHDR (with validation) and returns header
    pub fn read_ihdr(&mut self) -> Result<Ihdr> {
        let header = self.read_chunk_header()?;
        if header.kind() != ChunkType::IHDR || header.length() != 13 {
            return Err(Error::InvalidIhdr);
        }

        let mut data = [0u8; 13];
        let mut filled = 0;
        while filled < data.len() {
            let read = self.read_chunk_data(&mut data[filled..])?;
            if read == 0 {
                return Err(Error::UnexpectedEof);
            }
            filled += read;
        }
        self.finish_chunk()?;
        Ihdr::parse(&data)
    }

    /// Streams the current chunk's data into `sink`
    ///
    /// Returns [`Error::InvalidChunk`] when the current chunk is not IDAT
    pub fn stream_idat<D: IDatSink>(&mut self, sink: &mut D, buffer: &mut [u8]) -> Result<()> {
        if self.current.map(|header| header.kind()) != Some(ChunkType::IDAT) {
            return Err(Error::InvalidChunk);
        }
        if buffer.is_empty() {
            return Err(Error::OutOfRange);
        }

        loop {
            let read = self.read_chunk_data(buffer)?;
            if read == 0 {
                break;
            }
            sink.push(&buffer[..read])?;
        }
        self.finish_chunk()?;
        Ok(())
    }

    /// Does the CRC check and finishes the chunk
    pub fn finish_chunk(&mut self) -> Result<ChunkType> {
        let header = self.current.ok_or(Error::InvalidChunk)?;
        if self.remaining != 0 {
            return Err(Error::UnexpectedEof);
        }

        let stored = read_be_u32(self.source)?;
        if stored != self.crc.value() {
            return Err(Error::ChecksumMismatch);
        }

        self.state = match header.kind() {
            ChunkType::IHDR => ContainerState::BeforeIdat,
            ChunkType::IDAT => ContainerState::InIdat,
            ChunkType::IEND => ContainerState::Done,
            _ if self.state == ContainerState::InIdat => ContainerState::AfterIdat,
            _ => self.state,
        };
        self.current = None;
        Ok(header.kind())
    }

    /// Returns the borrowed source
    pub fn into_inner(self) -> &'a mut S {
        self.source
    }
}

impl<S: ByteSource + ?Sized> ChunkDataReader for PngReader<'_, S> {
    fn read_chunk_data(&mut self, out: &mut [u8]) -> Result<usize> {
        if self.current.is_none() {
            return Err(Error::InvalidChunk);
        }
        if self.remaining == 0 {
            return Ok(0);
        }
        if out.is_empty() {
            return Err(Error::OutOfRange);
        }

        let count = out.len().min(self.remaining as usize);
        for slot in out[..count].iter_mut() {
            let byte = self.source.read_byte()?;
            self.crc.update_byte(byte);
            *slot = byte;
            self.remaining -= 1;
        }
        Ok(count)
    }
}

fn read_be_u32<S: ByteSource + ?Sized>(source: &mut S) -> Result<u32> {
    let bytes = read_four_bytes(source)?;
    Ok(u32::from_be_bytes(bytes))
}

fn read_four_bytes<S: ByteSource + ?Sized>(source: &mut S) -> Result<[u8; 4]> {
    Ok([
        source.read_byte()?,
        source.read_byte()?,
        source.read_byte()?,
        source.read_byte()?,
    ])
}
