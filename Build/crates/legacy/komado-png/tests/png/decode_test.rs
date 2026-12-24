use komado_core::{FlatCanvas, SliceSource};
use komado_png::{PngReader, decode_static_png, decode_static_png_after_ihdr, raw_stream_len};

use super::support::{chunk, ihdr, png, zlib_stored};

fn make_png_rgb8_2x2(raw: &[u8]) -> Vec<u8> {
    png(&[
        chunk(b"IHDR", &ihdr(2, 2, 8, 2, 0, 0, 0)),
        chunk(b"IDAT", &zlib_stored(raw)),
        chunk(b"IEND", &[]),
    ])
}

fn raw_none_2x2() -> Vec<u8> {
    vec![0, 255, 0, 0, 0, 255, 0, 0, 0, 0, 255, 255, 255, 255]
}

fn raw_sub_2x2() -> Vec<u8> {
    vec![0, 255, 0, 0, 0, 255, 0, 1, 0, 0, 255, 255, 255, 0]
}

fn expected_rgb8_2x2() -> [u8; 12] {
    [
        255, 0, 0, 0, 255, 0, //
        0, 0, 255, 255, 255, 255,
    ]
}

fn decode(
    bytes: &[u8],
    canvas_bytes: &mut [u8],
    canvas_row_len: usize,
    row: &mut [u8],
    previous_row: &mut [u8],
    scratch: &mut [u8],
) -> komado_core::Result<komado_png::Ihdr> {
    let mut source = SliceSource::new(bytes);
    let mut reader = PngReader::new(&mut source);
    let mut canvas = FlatCanvas::new(canvas_bytes, canvas_row_len);
    decode_static_png(&mut reader, &mut canvas, row, previous_row, scratch)
}

#[test]
fn decode_static_png_unfilters_none_rows() {
    let bytes = make_png_rgb8_2x2(&raw_none_2x2());
    let mut pixels = [0u8; 12];
    let mut row = [0u8; 6];
    let mut previous_row = [0u8; 6];
    let mut scratch = [0u8; 14];

    let ihdr = decode(
        &bytes,
        &mut pixels,
        6,
        &mut row,
        &mut previous_row,
        &mut scratch,
    )
    .expect("decode png");

    assert_eq!(ihdr.width(), 2);
    assert_eq!(ihdr.height(), 2);
    assert_eq!(pixels, expected_rgb8_2x2());
    assert_eq!(raw_stream_len(&ihdr).expect("raw len"), 14);
}

#[test]
fn decode_static_png_unfilters_sub_rows() {
    let bytes = make_png_rgb8_2x2(&raw_sub_2x2());
    let mut pixels = [0u8; 12];
    let mut row = [0u8; 6];
    let mut previous_row = [0u8; 6];
    let mut scratch = [0u8; 14];

    decode(
        &bytes,
        &mut pixels,
        6,
        &mut row,
        &mut previous_row,
        &mut scratch,
    )
    .expect("decode png");

    assert_eq!(pixels, expected_rgb8_2x2());
}

#[test]
fn decode_static_png_skips_ancillary_chunks_before_idat() {
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(2, 2, 8, 2, 0, 0, 0)),
        chunk(b"gAMA", &[0, 0, 177, 143]),
        chunk(b"IDAT", &zlib_stored(&raw_none_2x2())),
        chunk(b"IEND", &[]),
    ]);
    let mut pixels = [0u8; 12];
    let mut row = [0u8; 6];
    let mut previous_row = [0u8; 6];
    let mut scratch = [0u8; 14];

    decode(
        &bytes,
        &mut pixels,
        6,
        &mut row,
        &mut previous_row,
        &mut scratch,
    )
    .expect("decode png");

    assert_eq!(pixels, expected_rgb8_2x2());
}

#[test]
fn decode_static_png_accepts_split_idat_chunks() {
    let zlib = zlib_stored(&raw_none_2x2());
    let split = zlib.len() / 2;
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(2, 2, 8, 2, 0, 0, 0)),
        chunk(b"IDAT", &zlib[..split]),
        chunk(b"IDAT", &zlib[split..]),
        chunk(b"IEND", &[]),
    ]);
    let mut pixels = [0u8; 12];
    let mut row = [0u8; 6];
    let mut previous_row = [0u8; 6];
    let mut scratch = [0u8; 14];

    decode(
        &bytes,
        &mut pixels,
        6,
        &mut row,
        &mut previous_row,
        &mut scratch,
    )
    .expect("decode png");

    assert_eq!(pixels, expected_rgb8_2x2());
}

#[test]
fn decode_static_png_rejects_short_scratch() {
    let bytes = make_png_rgb8_2x2(&raw_none_2x2());
    let mut pixels = [0u8; 12];
    let mut row = [0u8; 6];
    let mut previous_row = [0u8; 6];
    let mut scratch = [0u8; 13];

    let error = decode(
        &bytes,
        &mut pixels,
        6,
        &mut row,
        &mut previous_row,
        &mut scratch,
    )
    .expect_err("short scratch should be rejected");
    assert_eq!(error, komado_core::Error::CanvasTooSmall);
}

#[test]
fn decode_static_png_decodes_adam7_rgb8_with_mixed_filters() {
    let zlib = [
        120, 218, 99, 96, 96, 96, 96, 116, 185, 194, 194, 84, 35, 99, 114, 224, 131, 5, 179, 82,
        22, 19, 11, 144, 201, 98, 199, 39, 5, 100, 2, 17, 131, 160, 41, 163, 241, 124, 102, 70,
        127, 103, 105, 32, 143, 9, 40, 14, 68, 140, 242, 236, 188, 64, 113, 56, 130, 10, 195, 17,
        0, 143, 248, 13, 49,
    ];
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(5, 5, 8, 2, 0, 0, 1)),
        chunk(b"IDAT", &zlib),
        chunk(b"IEND", &[]),
    ]);
    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);
    reader.read_signature().expect("sig");
    let ihdr = reader.read_ihdr().expect("ihdr");
    assert_eq!(raw_stream_len(&ihdr).expect("len"), 86);
    let mut pixels = [0u8; 5 * 5 * 3];
    let mut canvas = FlatCanvas::new(&mut pixels, 15);
    let mut row = [0u8; 15];
    let mut previous_row = [0u8; 15];
    let mut scratch = [0u8; 86];

    decode_static_png_after_ihdr(
        &mut reader,
        &mut canvas,
        &ihdr,
        &mut row,
        &mut previous_row,
        &mut scratch,
    )
    .expect("decode adam7 png");

    let expected = [
        [0, 0, 0, 17, 53, 1, 34, 106, 2, 51, 159, 3, 68, 212, 4],
        [31, 7, 13, 48, 60, 14, 65, 113, 15, 82, 166, 16, 99, 219, 17],
        [
            62, 14, 26, 79, 67, 27, 96, 120, 28, 113, 173, 29, 130, 226, 30,
        ],
        [
            93, 21, 39, 110, 74, 40, 127, 127, 41, 144, 180, 42, 161, 233, 43,
        ],
        [
            124, 28, 52, 141, 81, 53, 158, 134, 54, 175, 187, 55, 192, 240, 56,
        ],
    ];
    assert_eq!(pixels, expected.concat().as_slice());
}

#[test]
fn decode_static_png_decodes_subbyte_filters() {
    let zlib = [
        120, 218, 99, 8, 101, 96, 92, 117, 141, 105, 117, 3, 115, 131, 54, 203, 234, 213, 0, 34,
        160, 5, 12,
    ];
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(9, 5, 1, 0, 0, 0, 0)),
        chunk(b"IDAT", &zlib),
        chunk(b"IEND", &[]),
    ]);
    let mut pixels = [0u8; 5 * 2];
    let mut row = [0u8; 2];
    let mut previous_row = [0u8; 2];
    let mut scratch = [0u8; 15];

    decode(
        &bytes,
        &mut pixels,
        2,
        &mut row,
        &mut previous_row,
        &mut scratch,
    )
    .expect("decode subbyte png");

    assert_eq!(
        pixels,
        [
            0b0101_0101,
            0b0000_0000,
            0b1010_1010,
            0b1000_0000,
            0b0101_0101,
            0b0000_0000,
            0b1010_1010,
            0b1000_0000,
            0b0101_0101,
            0b0000_0000,
        ]
    );
}

#[test]
fn decode_static_png_decodes_adam7_subbyte_with_padding() {
    let zlib = [
        120, 218, 99, 96, 96, 100, 96, 98, 96, 102, 96, 1, 66, 134, 3, 140, 7, 152, 24, 24, 87, 48,
        49, 0, 0, 14, 250, 2, 61,
    ];
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(5, 5, 1, 0, 0, 0, 1)),
        chunk(b"IDAT", &zlib),
        chunk(b"IEND", &[]),
    ]);
    let mut pixels = [0u8; 5];
    let mut row = [0u8; 1];
    let mut previous_row = [0u8; 1];
    let mut scratch = [0u8; 22];

    decode(
        &bytes,
        &mut pixels,
        1,
        &mut row,
        &mut previous_row,
        &mut scratch,
    )
    .expect("decode adam7 subbyte png");

    assert_eq!(
        pixels,
        [
            0b0101_0000,
            0b1010_1000,
            0b0101_0000,
            0b1010_1000,
            0b0101_0000
        ]
    );
}
