use komado_core::{BitReader, Error, Huffman, SliceSource};

#[test]
fn huffman_decodes_codes() {
    let table = Huffman::<3>::new(&[1, 2, 2]).expect("valid table");
    let mut source = SliceSource::new(&[0x1A]);
    let mut reader = BitReader::new(&mut source);
    assert_eq!(table.decode(&mut reader), Ok(0));
    assert_eq!(table.decode(&mut reader), Ok(1));
    assert_eq!(table.decode(&mut reader), Ok(2));
}

#[test]
fn huffman_matches_rfc_example() {
    let table = Huffman::<8>::new(&[3, 3, 3, 3, 3, 2, 4, 4]).expect("valid table");
    let mut source = SliceSource::new(&[0x72, 0x3A, 0xEE, 0x01]);
    let mut reader = BitReader::new(&mut source);
    for expected in 0..8u16 {
        assert_eq!(table.decode(&mut reader), Ok(expected));
    }
}

#[test]
fn huffman_builds_into_an_existing_table() {
    let mut table = Huffman::<3>::empty();
    assert_eq!(table.build_into(&[1, 2, 2]), Ok(()));

    let mut source = SliceSource::new(&[0x1A]);
    let mut reader = BitReader::new(&mut source);
    assert_eq!(table.decode(&mut reader), Ok(0));
    assert_eq!(table.decode(&mut reader), Ok(1));
    assert_eq!(table.decode(&mut reader), Ok(2));
}

#[test]
fn huffman_accepts_fewer_lengths_than_capacity() {
    let table = Huffman::<4>::new(&[1, 2, 2]).expect("prefix is valid");

    let mut source = SliceSource::new(&[0x1A]);
    let mut reader = BitReader::new(&mut source);
    assert_eq!(table.decode(&mut reader), Ok(0));
    assert_eq!(table.decode(&mut reader), Ok(1));
    assert_eq!(table.decode(&mut reader), Ok(2));
}

#[test]
fn huffman_rejects_oversubscribed_tables() {
    assert_eq!(
        Huffman::<3>::new(&[1, 1, 1]).err(),
        Some(Error::InvalidHuffmanCode)
    );
}

#[test]
fn huffman_build_failure_leaves_table_usable() {
    let mut table = Huffman::<3>::empty();
    table.build_into(&[1, 2, 2]).expect("valid table");
    assert_eq!(table.build_into(&[1, 1, 1]), Err(Error::InvalidHuffmanCode));

    let mut source = SliceSource::new(&[0x1A]);
    let mut reader = BitReader::new(&mut source);
    assert_eq!(table.decode(&mut reader), Ok(0));
    assert_eq!(table.decode(&mut reader), Ok(1));
    assert_eq!(table.decode(&mut reader), Ok(2));
}
