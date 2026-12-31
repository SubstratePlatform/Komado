use komado_core::{BitReader, Rewind, SliceSource};
use komado_deflate::capture_checkpoint;

#[test]
fn checkpoint_captures_source_mark_and_bit_state() {
    let mut source = SliceSource::new(&[0xB3, 0x4C, 0xAA]);
    let mut reader = BitReader::new(&mut source);
    assert_eq!(reader.read_bits_lsb(3), Ok(3));
    let header_mark = reader.source_mut().mark();
    let header_bits = reader.bit_state();
    assert_eq!(reader.read_bits_lsb(5), Ok(0x16));

    let saved_bits = reader.bit_state();
    let checkpoint = capture_checkpoint(
        reader.source_mut(),
        header_mark,
        42,
        header_bits,
        saved_bits,
        1,
    );
    assert_eq!(checkpoint.output_offset, 42);
    assert_eq!(checkpoint.flags, 1);
    assert_eq!(checkpoint.header_mark, header_mark);
    assert_eq!(checkpoint.saved_mark, reader.source_mut().mark());

    let _ = reader.read_bits_lsb(8).expect("bits");
    reader
        .source_mut()
        .restore(checkpoint.saved_mark)
        .expect("restore");
    reader.set_bit_state(checkpoint.saved_bits);
    assert_eq!(reader.read_bits_lsb(8), Ok(0x4C));
}
