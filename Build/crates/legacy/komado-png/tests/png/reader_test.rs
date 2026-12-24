use komado_core::{Error, SliceSource};
use komado_png::{ChunkType, PngReader};

use super::support::{RecordingSink, chunk, png, skip_chunk_data, valid_ihdr_chunk};

#[test]
fn valid_signature_and_ihdr_are_accepted() {
    let bytes = png(&[valid_ihdr_chunk(), chunk(b"IEND", &[])]);
    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);

    assert_eq!(reader.read_signature(), Ok(()));
    let header = reader.read_ihdr().expect("valid IHDR");
    assert_eq!(header.width(), 1000);
    assert_eq!(header.height(), 1000);
    assert_eq!(header.bit_depth(), 8);
    assert_eq!(header.color_type(), 6);
    assert_eq!(header.compression(), 0);
    assert_eq!(header.filter_method(), 0);
    assert_eq!(header.interlace_method(), 0);

    let end = reader.read_chunk_header().expect("IEND header");
    assert_eq!(end.kind(), ChunkType::IEND);
    assert_eq!(end.length(), 0);
    assert_eq!(reader.finish_chunk(), Ok(ChunkType::IEND));
}

#[test]
fn bad_signature_is_rejected() {
    let mut bytes = png(&[valid_ihdr_chunk(), chunk(b"IEND", &[])]);
    bytes[0] = 0;
    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);
    assert_eq!(reader.read_signature(), Err(Error::InvalidChunk));
}

#[test]
fn chunk_crc_covers_type_and_data() {
    let mut broken = valid_ihdr_chunk();
    broken[12] ^= 1;
    let bytes = png(&[broken, chunk(b"IEND", &[])]);
    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);

    assert_eq!(reader.read_signature(), Ok(()));
    assert_eq!(reader.read_ihdr(), Err(Error::ChecksumMismatch));
}

#[test]
fn consecutive_idat_chunks_are_delivered_in_order() {
    let bytes = png(&[
        valid_ihdr_chunk(),
        chunk(b"IDAT", b"abc"),
        chunk(b"IDAT", b"def"),
        chunk(b"IEND", &[]),
    ]);
    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);
    let mut sink = RecordingSink { bytes: Vec::new() };
    let mut buffer = [0u8; 2];

    reader.read_signature().expect("signature");
    reader.read_ihdr().expect("IHDR");
    for _ in 0..2 {
        let header = reader.read_chunk_header().expect("IDAT header");
        assert_eq!(header.kind(), ChunkType::IDAT);
        reader
            .stream_idat(&mut sink, &mut buffer)
            .expect("IDAT stream");
    }

    assert_eq!(sink.bytes, b"abcdef");
    let end = reader.read_chunk_header().expect("IEND header");
    assert_eq!(end.kind(), ChunkType::IEND);
    assert_eq!(reader.finish_chunk(), Ok(ChunkType::IEND));
}

#[test]
fn unknown_ancillary_chunks_are_skipped() {
    let bytes = png(&[
        valid_ihdr_chunk(),
        chunk(b"tEXt", b"key\0value"),
        chunk(b"IEND", &[]),
    ]);
    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);

    reader.read_signature().expect("signature");
    reader.read_ihdr().expect("IHDR");
    let header = reader.read_chunk_header().expect("tEXt header");
    assert!(header.kind().is_ancillary());
    skip_chunk_data(&mut reader).expect("skip tEXt");
    assert_eq!(reader.finish_chunk(), Ok(ChunkType::new(*b"tEXt")));

    let end = reader.read_chunk_header().expect("IEND header");
    assert_eq!(end.kind(), ChunkType::IEND);
}

#[test]
fn unknown_critical_chunks_are_rejected() {
    let bytes = png(&[valid_ihdr_chunk(), chunk(b"ABCD", &[]), chunk(b"IEND", &[])]);
    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);

    reader.read_signature().expect("signature");
    reader.read_ihdr().expect("IHDR");
    assert_eq!(reader.read_chunk_header(), Err(Error::UnknownCriticalChunk));
}

#[test]
fn non_consecutive_idat_chunks_are_rejected() {
    let bytes = png(&[
        valid_ihdr_chunk(),
        chunk(b"IDAT", b"first"),
        chunk(b"tEXt", b"key\0value"),
        chunk(b"IDAT", b"second"),
        chunk(b"IEND", &[]),
    ]);
    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);
    let mut sink = RecordingSink { bytes: Vec::new() };
    let mut buffer = [0u8; 4];

    reader.read_signature().expect("signature");
    reader.read_ihdr().expect("IHDR");
    reader.read_chunk_header().expect("first IDAT header");
    reader
        .stream_idat(&mut sink, &mut buffer)
        .expect("first IDAT");
    let ancillary = reader.read_chunk_header().expect("tEXt header");
    assert_eq!(ancillary.kind(), ChunkType::new(*b"tEXt"));
    skip_chunk_data(&mut reader).expect("skip tEXt after first IDAT");
    reader.finish_chunk().expect("finish tEXt");

    assert_eq!(reader.read_chunk_header(), Err(Error::InvalidChunk));
}

#[test]
fn actl_after_idat_is_rejected() {
    let bytes = png(&[
        valid_ihdr_chunk(),
        chunk(b"IDAT", b"image"),
        chunk(b"acTL", &[0; 8]),
        chunk(b"IEND", &[]),
    ]);
    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);
    let mut sink = RecordingSink { bytes: Vec::new() };
    let mut buffer = [0u8; 4];

    reader.read_signature().expect("signature");
    reader.read_ihdr().expect("IHDR");
    reader.read_chunk_header().expect("IDAT header");
    reader.stream_idat(&mut sink, &mut buffer).expect("IDAT");
    assert_eq!(reader.read_chunk_header(), Err(Error::InvalidChunk));
}

#[test]
fn iend_must_be_empty_and_last() {
    let bad_length = png(&[valid_ihdr_chunk(), chunk(b"IEND", b"x")]);
    let mut source = SliceSource::new(&bad_length);
    let mut reader = PngReader::new(&mut source);
    reader.read_signature().expect("signature");
    reader.read_ihdr().expect("IHDR");
    assert_eq!(reader.read_chunk_header(), Err(Error::InvalidChunk));

    let not_last = png(&[
        valid_ihdr_chunk(),
        chunk(b"IEND", &[]),
        chunk(b"tEXt", b"key\0value"),
    ]);
    let mut source = SliceSource::new(&not_last);
    let mut reader = PngReader::new(&mut source);
    reader.read_signature().expect("signature");
    reader.read_ihdr().expect("IHDR");
    reader.read_chunk_header().expect("IEND header");
    reader.finish_chunk().expect("IEND");
    assert_eq!(reader.read_chunk_header(), Err(Error::InvalidChunk));
}
