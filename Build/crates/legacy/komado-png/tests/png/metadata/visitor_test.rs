use komado_core::{Error, FlatCanvas, Result, SliceSource};
use komado_png::{ChunkType, MetadataVisitor, PngReader, decode_png_with_metadata};

use super::{chunk, ihdr, png, zlib_stored};

#[derive(Default)]
struct RecordingVisitor {
    chunks: Vec<([u8; 4], Vec<u8>)>,
    ends: Vec<[u8; 4]>,
}

impl MetadataVisitor for RecordingVisitor {
    fn begin_chunk(&mut self, kind: ChunkType, _length: u32) -> Result<()> {
        self.chunks.push((*kind.as_bytes(), Vec::new()));
        Ok(())
    }

    fn chunk_data(&mut self, bytes: &[u8]) -> Result<()> {
        self.chunks
            .last_mut()
            .expect("begin_chunk")
            .1
            .extend_from_slice(bytes);
        Ok(())
    }

    fn end_chunk(&mut self, kind: ChunkType) -> Result<()> {
        self.ends.push(*kind.as_bytes());
        Ok(())
    }
}

#[test]
fn visitor_receives_verified_metadata_before_and_after_idat() {
    let plte = [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255];
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(4, 1, 2, 3, 0, 0, 0)),
        chunk(b"gAMA", &[0, 0, 177, 143]),
        chunk(b"PLTE", &plte),
        chunk(b"tRNS", &[0, 128]),
        chunk(b"IDAT", &zlib_stored(&[0, 0b00_01_10_11])),
        chunk(b"tEXt", b"Comment\0hello"),
        chunk(b"IEND", &[]),
    ]);
    let mut pixels = [0u8; 1];
    let mut scratch = [0u8; 2];
    let mut row = [0u8; 1];
    let mut previous_row = [0u8; 1];
    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);
    let mut canvas = FlatCanvas::new(&mut pixels, 1);
    let mut visitor = RecordingVisitor::default();

    decode_png_with_metadata(
        &mut reader,
        &mut canvas,
        &mut row,
        &mut previous_row,
        &mut scratch,
        &mut visitor,
    )
    .expect("decode indexed png");

    assert_eq!(pixels, [0b00_01_10_11]);
    assert_eq!(
        visitor.chunks,
        vec![
            (*b"gAMA", vec![0, 0, 177, 143]),
            (*b"PLTE", plte.to_vec()),
            (*b"tRNS", vec![0, 128]),
            (*b"tEXt", b"Comment\0hello".to_vec()),
        ]
    );
    assert_eq!(visitor.ends, vec![*b"gAMA", *b"PLTE", *b"tRNS", *b"tEXt"]);
}

#[test]
fn visitor_does_not_commit_chunk_with_bad_crc() {
    let mut bad_text = chunk(b"tEXt", b"Key\0value");
    let last = bad_text.len() - 1;
    bad_text[last] ^= 1;
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(2, 1, 8, 2, 0, 0, 0)),
        bad_text,
        chunk(b"IDAT", &zlib_stored(&[0, 1, 2, 3, 4, 5, 6])),
        chunk(b"IEND", &[]),
    ]);
    let mut pixels = [0u8; 6];
    let mut scratch = [0u8; 7];
    let mut row = [0u8; 6];
    let mut previous_row = [0u8; 6];
    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);
    let mut canvas = FlatCanvas::new(&mut pixels, 6);
    let mut visitor = RecordingVisitor::default();

    assert_eq!(
        decode_png_with_metadata(
            &mut reader,
            &mut canvas,
            &mut row,
            &mut previous_row,
            &mut scratch,
            &mut visitor,
        ),
        Err(Error::ChecksumMismatch)
    );
    assert!(visitor.ends.is_empty());
}
