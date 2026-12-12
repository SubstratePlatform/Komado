use komado_core::{Error, SliceSource};
use komado_png::PngReader;

use super::support::{chunk, png, valid_ihdr_chunk};

#[test]
fn chunk_types_must_contain_only_letters() {
    let mut bytes = png(&[valid_ihdr_chunk(), chunk(b"IEND", &[])]);
    let type_start = 8 + 4;
    bytes[type_start + 2] = b'1';
    let mut source = SliceSource::new(&bytes);
    let mut reader = PngReader::new(&mut source);

    assert_eq!(reader.read_signature(), Ok(()));
    assert_eq!(reader.read_chunk_header(), Err(Error::InvalidChunk));
}
    