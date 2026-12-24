use komado_core::{Error, FlatCanvas};
use komado_png::{Palette, expand_canvas_row};

fn sample_palette() -> Palette {
    let mut palette = Palette::new();
    palette.begin_plte(9).expect("plte header");
    palette
        .push_plte(&[255, 0, 0, 0, 255, 0, 0, 0, 255])
        .expect("plte data");
    palette.begin_trns(2).expect("trns header");
    palette.push_trns(&[0, 128]).expect("trns data");
    palette
}

#[test]
fn palette_expands_8bit_indices_with_trns_and_opaque_default() {
    let palette = sample_palette();
    let mut rgba = [0u8; 16];
    palette
        .expand_indexed_row(&[0, 1, 2, 0], 8, 4, &mut rgba)
        .expect("expand row");
    assert_eq!(
        rgba,
        [
            255, 0, 0, 0, //
            0, 255, 0, 128, //
            0, 0, 255, 255, //
            255, 0, 0, 0,
        ]
    );
}

#[test]
fn palette_expands_packed_subbyte_indices() {
    let palette = sample_palette();
    let mut rgba = [0u8; 24];
    palette
        .expand_indexed_row(&[0b00_01_10_00, 0b01_00_00_00], 2, 6, &mut rgba)
        .expect("expand 2-bit row");
    assert_eq!(
        rgba,
        [
            255, 0, 0, 0, //
            0, 255, 0, 128, //
            0, 0, 255, 255, //
            255, 0, 0, 0, //
            0, 255, 0, 128, //
            255, 0, 0, 0,
        ]
    );
}

#[test]
fn palette_rejects_index_beyond_entries() {
    let palette = sample_palette();
    let mut rgba = [0u8; 4];
    assert_eq!(
        palette.expand_indexed_row(&[3], 8, 1, &mut rgba),
        Err(Error::OutOfRange)
    );
}

#[test]
fn palette_rejects_trns_longer_than_plte() {
    let mut palette = sample_palette();
    assert_eq!(palette.begin_trns(4), Err(Error::InvalidChunk));
}

#[test]
fn expand_canvas_row_reads_packed_indices_from_canvas() {
    let palette = sample_palette();
    let mut pixels = [0b00_01_10_00u8];
    let mut canvas = FlatCanvas::new(&mut pixels, 1);
    let mut indices = [0u8; 1];
    let mut rgba = [0u8; 16];
    expand_canvas_row(&mut canvas, &palette, 0, 4, 2, &mut indices, &mut rgba)
        .expect("expand canvas row");
    assert_eq!(
        rgba,
        [
            255, 0, 0, 0, //
            0, 255, 0, 128, //
            0, 0, 255, 255, //
            255, 0, 0, 0,
        ]
    );
}
