use komado_core::Error;
use komado_png::{ChunkHeader, ChunkOrder, ChunkType, Ihdr};

use super::{chunk, ihdr, png, zlib_stored};

fn header(kind: &[u8; 4], length: u32) -> ChunkHeader {
    ChunkHeader::new(length, ChunkType::new(*kind))
}

#[test]
fn order_accepts_valid_pre_idat_chunks() {
    let ihdr = Ihdr::parse(&ihdr(4, 4, 4, 3, 0, 0, 0)).expect("ihdr");
    let mut order = ChunkOrder::new();

    order
        .validate(&ihdr, header(b"gAMA", 4), true)
        .expect("gAMA before PLTE");
    order
        .validate(&ihdr, header(b"PLTE", 48), true)
        .expect("PLTE");
    assert_eq!(order.palette_entries(), 16);
    order
        .validate(&ihdr, header(b"bKGD", 1), true)
        .expect("bKGD after PLTE");
    order
        .validate(&ihdr, header(b"hIST", 32), true)
        .expect("hIST with palette entries");
    order
        .validate(&ihdr, header(b"tRNS", 16), true)
        .expect("tRNS within palette");
}

#[test]
fn order_rejects_plte_for_gray_and_gray_alpha() {
    for color_type in [0, 4] {
        let ihdr = Ihdr::parse(&ihdr(4, 4, 8, color_type, 0, 0, 0)).expect("ihdr");
        let mut order = ChunkOrder::new();
        assert_eq!(
            order.validate(&ihdr, header(b"PLTE", 3), true),
            Err(Error::InvalidChunk)
        );
    }
}

#[test]
fn order_rejects_plte_entry_count_above_bit_depth_range() {
    let ihdr = Ihdr::parse(&ihdr(4, 4, 2, 3, 0, 0, 0)).expect("ihdr");
    let mut order = ChunkOrder::new();
    assert_eq!(
        order.validate(&ihdr, header(b"PLTE", 48), true),
        Err(Error::InvalidChunk)
    );
}

#[test]
fn order_rejects_duplicate_plte_and_trns() {
    let ihdr = Ihdr::parse(&ihdr(4, 4, 8, 3, 0, 0, 0)).expect("ihdr");
    let mut order = ChunkOrder::new();
    order
        .validate(&ihdr, header(b"PLTE", 3), true)
        .expect("PLTE");
    assert_eq!(
        order.validate(&ihdr, header(b"PLTE", 3), true),
        Err(Error::InvalidChunk)
    );
    order
        .validate(&ihdr, header(b"tRNS", 1), true)
        .expect("tRNS");
    assert_eq!(
        order.validate(&ihdr, header(b"tRNS", 1), true),
        Err(Error::InvalidChunk)
    );
}

#[test]
fn order_rejects_trns_for_alpha_color_types_and_wrong_lengths() {
    for color_type in [4, 6] {
        let ihdr = Ihdr::parse(&ihdr(4, 4, 8, color_type, 0, 0, 0)).expect("ihdr");
        let mut order = ChunkOrder::new();
        assert_eq!(
            order.validate(&ihdr, header(b"tRNS", 2), true),
            Err(Error::InvalidChunk)
        );
    }
    let gray = Ihdr::parse(&ihdr(4, 4, 8, 0, 0, 0, 0)).expect("ihdr");
    let mut order = ChunkOrder::new();
    assert_eq!(
        order.validate(&gray, header(b"tRNS", 1), true),
        Err(Error::InvalidChunk)
    );
    assert!(order.validate(&gray, header(b"tRNS", 2), true).is_ok());
}

#[test]
fn order_rejects_pre_plte_chunks_after_plte() {
    let ihdr = Ihdr::parse(&ihdr(4, 4, 8, 3, 0, 0, 0)).expect("ihdr");
    let mut order = ChunkOrder::new();
    order
        .validate(&ihdr, header(b"PLTE", 3), true)
        .expect("PLTE");
    assert_eq!(
        order.validate(&ihdr, header(b"sRGB", 1), true),
        Err(Error::InvalidChunk)
    );
}

#[test]
fn decode_rejects_missing_plte_for_indexed_png() {
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(2, 1, 8, 3, 0, 0, 0)),
        chunk(b"IDAT", &zlib_stored(&[0, 0, 1])),
        chunk(b"IEND", &[]),
    ]);
    let mut canvas = [0u8; 2];
    let mut row = [0u8; 2];
    let mut previous_row = [0u8; 2];
    let mut scratch = [0u8; 3];
    let mut source = komado_core::SliceSource::new(&bytes);
    let mut reader = komado_png::PngReader::new(&mut source);
    let mut flat = komado_core::FlatCanvas::new(&mut canvas, 2);

    assert_eq!(
        komado_png::decode_static_png(
            &mut reader,
            &mut flat,
            &mut row,
            &mut previous_row,
            &mut scratch
        ),
        Err(Error::InvalidChunk)
    );
}
