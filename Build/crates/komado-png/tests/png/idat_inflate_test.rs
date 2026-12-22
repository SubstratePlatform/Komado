use komado_core::{Error, SliceSource};
use komado_png::{ChunkType, InflateOutput, PngReader};

use super::support::{chunk, png, valid_ihdr_chunk};

struct VecOutput {
    bytes: Vec<u8>,
}

impl VecOutput {
    fn new() -> Self {
        Self { bytes: Vec::new() }
    }
}

impl InflateOutput for VecOutput {
    fn push_byte(&mut self, byte: u8) -> komado_core::Result<()> {
        self.bytes.push(byte);
        Ok(())
    }

    fn byte_at(&mut self, distance: usize) -> komado_core::Result<u8> {
        let index = self
            .bytes
            .len()
            .checked_sub(distance)
            .ok_or(Error::OutOfRange)?;
        Ok(self.bytes[index])
    }
}

#[test]
fn inflate_idat_reads_a_zlib_stream_split_across_consecutive_chunks() {
    // again with the raw bytes but i'll fix it later
    let zlib = [
        0x78, 0xDA, 0xCB, 0x48, 0xCD, 0xC9, 0xC9, 0x07, 0x00, 0x06, 0x2C, 0x02, 0x15,
    ];
    let bytes = png(&[
        valid_ihdr_chunk(),
        chunk(b"IDAT", &zlib[..5]),
        chunk(b"IDAT", &zlib[5..]),
        chunk(b"IEND", &[]),
    ]);

    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);
    let mut output = VecOutput::new();
    reader.read_signature().expect("signature");
    reader.read_ihdr().expect("ihdr");
    let header = reader.read_chunk_header().expect("idat header");
    assert_eq!(header.kind(), ChunkType::IDAT);

    reader.inflate_idat(&mut output).expect("inflate idat");
    assert_eq!(output.bytes, b"hello");

    let end = reader.read_chunk_header().expect("iend header");
    assert_eq!(end.kind(), ChunkType::IEND);
}

#[test]
fn inflate_idat_rejects_a_stream_that_continues_past_the_current_idat() {
    let zlib = [
        0x78, 0xDA, 0xCB, 0x48, 0xCD, 0xC9, 0xC9, 0x07, 0x00, 0x06, 0x2C, 0x02, 0x15,
    ];
    let bytes = png(&[
        valid_ihdr_chunk(),
        chunk(b"IDAT", &zlib),
        chunk(b"IDAT", b"extra"),
        chunk(b"IEND", &[]),
    ]);

    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);
    let mut output = VecOutput::new();
    reader.read_signature().expect("signature");
    reader.read_ihdr().expect("ihdr");
    let header = reader.read_chunk_header().expect("idat header");
    assert_eq!(header.kind(), ChunkType::IDAT);

    assert_eq!(reader.inflate_idat(&mut output), Err(Error::InvalidChunk));
}
