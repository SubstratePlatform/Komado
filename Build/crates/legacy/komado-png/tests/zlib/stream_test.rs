use komado_core::Error;

use super::support::inflate_zlib_bytes;

/// i know, i know raw bytes in tests too is bad, but like... how else would i test this
/// without a whole file?
/// TODO: use actual PNGs anyways
const ZLIB_HELLO: &[u8] = &[
    0x78, 0xDA, 0xCB, 0x48, 0xCD, 0xC9, 0xC9, 0x07, 0x00, 0x06, 0x2C, 0x02, 0x15,
];

#[test]
fn zlib_stream_validates_header_deflate_and_adler() {
    assert_eq!(inflate_zlib_bytes(ZLIB_HELLO), Ok(b"hello".to_vec()));
}

#[test]
fn zlib_stream_rejects_an_invalid_header() {
    let mut stream = ZLIB_HELLO.to_vec();
    stream[0] = 0x79;
    stream[1] = 0x18;

    assert_eq!(inflate_zlib_bytes(&stream), Err(Error::InvalidZlibHeader));
}

#[test]
fn zlib_stream_rejects_a_checksum_mismatch() {
    let mut stream = ZLIB_HELLO.to_vec();
    let last = stream.len() - 1;
    stream[last] ^= 1;

    assert_eq!(inflate_zlib_bytes(&stream), Err(Error::ChecksumMismatch));
}

#[test]
fn zlib_stream_rejects_a_truncated_header() {
    assert_eq!(inflate_zlib_bytes(&[0x78]), Err(Error::UnexpectedEof));
}
