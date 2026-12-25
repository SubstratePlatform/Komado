use komado_core::{BitReader, BitState, Error, Rewind, SliceSource};

#[test]
fn lsb_reader_consumes_bits_in_stream_order() {
    let mut source = SliceSource::new(&[0xB3]);
    let mut reader = BitReader::new(&mut source);
    assert_eq!(reader.read_bits_lsb(3), Ok(3));
    assert_eq!(reader.read_bits_lsb(2), Ok(2));
    assert_eq!(reader.read_bits_lsb(3), Ok(5));
    assert_eq!(reader.read_bits_lsb(1), Err(Error::UnexpectedEof));
}

#[test]
fn msb_reader_consumes_bits_in_stream_order() {
    let mut source = SliceSource::new(&[0xB3]);
    let mut reader = BitReader::new(&mut source);
    assert_eq!(reader.read_bits_msb(3), Ok(5));
    assert_eq!(reader.read_bits_msb(2), Ok(2));
    assert_eq!(reader.read_bits_msb(3), Ok(3));
}

#[test]
fn lsb_reader_spans_byte_boundaries() {
    let mut source = SliceSource::new(&[0xB3, 0x4C]);
    let mut reader = BitReader::new(&mut source);
    assert_eq!(reader.read_bits_lsb(5), Ok(19));
    assert_eq!(reader.read_bits_lsb(8), Ok(101));
    assert_eq!(reader.read_bits_lsb(3), Ok(2));
}

#[test]
fn msb_reader_spans_byte_boundaries() {
    let mut source = SliceSource::new(&[0xB3, 0x4C]);
    let mut reader = BitReader::new(&mut source);
    assert_eq!(reader.read_bits_msb(5), Ok(22));
    assert_eq!(reader.read_bits_msb(8), Ok(105));
    assert_eq!(reader.read_bits_msb(3), Ok(4));
}

#[test]
fn byte_alignment_skips_the_rest_of_the_current_byte() {
    let mut source = SliceSource::new(&[0xB3, 0x4C]);
    let mut reader = BitReader::new(&mut source);
    assert_eq!(reader.read_bits_lsb(3), Ok(3));
    reader.align_to_byte();
    assert_eq!(reader.read_bits_lsb(8), Ok(0x4C));
}

#[test]
fn reader_rejects_widths_above_sixteen_bits() {
    let mut source = SliceSource::new(&[0]);
    let mut reader = BitReader::new(&mut source);
    assert_eq!(reader.read_bits_lsb(17), Err(Error::OutOfRange));
    assert_eq!(reader.read_bits_msb(17), Err(Error::OutOfRange));
}

#[test]
fn bit_reader_returns_the_borrowed_source() {
    let mut source = SliceSource::new(&[0xB3, 0x4C]);
    let mut reader = BitReader::new(&mut source);
    assert_eq!(reader.read_bits_lsb(8), Ok(0xB3));
    assert_eq!(reader.into_inner().position(), 1);
}

#[test]
fn rewind_restores_source_and_bit_state() {
    let mut source = SliceSource::new(&[0xB3, 0x4C, 0xAA]);
    let mut reader = BitReader::new(&mut source);
    assert_eq!(reader.read_bits_lsb(3), Ok(3));

    let mark = reader.source_mut().mark();
    let bits: BitState = reader.bit_state();
    let first = reader.read_bits_lsb(10).expect("bits available");
    let second = reader.read_bits_lsb(8).expect("bits available");

    reader.source_mut().restore(mark).expect("mark is valid");
    reader.set_bit_state(bits);
    assert_eq!(reader.read_bits_lsb(10), Ok(first));
    assert_eq!(reader.read_bits_lsb(8), Ok(second));
}
