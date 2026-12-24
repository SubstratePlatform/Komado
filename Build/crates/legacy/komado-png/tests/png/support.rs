use komado_core::{Adler32, Crc32, Result};
use komado_png::IDatSink;

pub fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0x78, 0x01, 0x01];
    let mut offset = 0;
    while offset < raw.len() {
        let end = (offset + u16::MAX as usize).min(raw.len());
        let length = (end - offset) as u16;
        bytes.extend_from_slice(&length.to_le_bytes());
        bytes.extend_from_slice(&(!length).to_le_bytes());
        bytes.extend_from_slice(&raw[offset..end]);
        offset = end;
    }
    let mut adler = Adler32::new();
    adler.update(raw);
    bytes.extend_from_slice(&adler.value().to_be_bytes());
    bytes
}

// Chunk help
pub fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(12 + data.len());
    bytes.extend_from_slice(&(data.len() as u32).to_be_bytes());
    bytes.extend_from_slice(kind);
    bytes.extend_from_slice(data);

    let mut crc = Crc32::new();
    crc.update(kind);
    crc.update(data);
    bytes.extend_from_slice(&crc.value().to_be_bytes());
    bytes
}

pub fn png(chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    for item in chunks {
        bytes.extend_from_slice(item);
    }
    bytes
}

pub fn ihdr(
    width: u32,
    height: u32,
    bit_depth: u8,
    color_type: u8,
    compression: u8,
    filter: u8,
    interlace: u8,
) -> [u8; 13] {
    let mut data = [0u8; 13];
    data[..4].copy_from_slice(&width.to_be_bytes());
    data[4..8].copy_from_slice(&height.to_be_bytes());
    data[8] = bit_depth;
    data[9] = color_type;
    data[10] = compression;
    data[11] = filter;
    data[12] = interlace;
    data
}

pub fn valid_ihdr_chunk() -> Vec<u8> {
    chunk(b"IHDR", &ihdr(1000, 1000, 8, 6, 0, 0, 0))
}

// recorder for bytes (simple snooper passthrough)
pub struct RecordingSink {
    pub bytes: Vec<u8>,
}

impl IDatSink for RecordingSink {
    fn push(&mut self, bytes: &[u8]) -> Result<()> {
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }
}

pub fn skip_chunk_data<R>(reader: &mut R) -> Result<()>
where
    R: komado_png::ChunkDataReader,
{
    let mut buffer = [0u8; 3];
    loop {
        let read = reader.read_chunk_data(&mut buffer)?;
        if read == 0 {
            return Ok(());
        }
    }
}
