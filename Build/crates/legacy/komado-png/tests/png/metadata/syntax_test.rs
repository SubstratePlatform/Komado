use komado_core::{Error, FlatCanvas, Result, SliceSource};
use komado_png::{Ihdr, NoMetadata, PngReader, decode_png_with_metadata};

use super::{chunk, ihdr, png, zlib_stored};

fn decode_with_ancillary(ancillary: Vec<u8>) -> Result<Ihdr> {
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(2, 1, 8, 2, 0, 0, 0)),
        ancillary,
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
    decode_png_with_metadata(
        &mut reader,
        &mut canvas,
        &mut row,
        &mut previous_row,
        &mut scratch,
        &mut NoMetadata,
    )
}

#[test]
fn syntax_rejects_zero_or_oversized_sbit() {
    assert_eq!(
        decode_with_ancillary(chunk(b"sBIT", &[0, 8, 8])),
        Err(Error::InvalidChunk)
    );
    assert_eq!(
        decode_with_ancillary(chunk(b"sBIT", &[9, 8, 8])),
        Err(Error::InvalidChunk)
    );
    assert!(decode_with_ancillary(chunk(b"sBIT", &[8, 8, 8])).is_ok());
}

#[test]
fn syntax_rejects_invalid_srgb_intent() {
    assert_eq!(
        decode_with_ancillary(chunk(b"sRGB", &[4])),
        Err(Error::InvalidChunk)
    );
    assert!(decode_with_ancillary(chunk(b"sRGB", &[0])).is_ok());
}

#[test]
fn syntax_rejects_invalid_phys_unit() {
    assert_eq!(
        decode_with_ancillary(chunk(b"pHYs", &[0, 0, 0, 1, 0, 0, 0, 1, 2])),
        Err(Error::InvalidChunk)
    );
}

#[test]
fn syntax_rejects_nonzero_iccp_compression_method() {
    assert_eq!(
        decode_with_ancillary(chunk(b"iCCP", &[0, 0, 0])),
        Err(Error::InvalidChunk)
    );
}

#[test]
fn syntax_rejects_invalid_gama_length() {
    assert_eq!(
        decode_with_ancillary(chunk(b"gAMA", &[0, 0, 177, 143, 0])),
        Err(Error::InvalidChunk)
    );
}
