use komado_core::Error;

use super::support::inflate_raw;

const MAX_DISTANCE: usize = 32_768;

#[test]
fn inflate_stored_block_emits_literals() {
    /// bhbeblblbo
    /// kinda sounds like Bilbo lmao
    let stream = [0x01, 0x05, 0x00, 0xFA, 0xFF, b'h', b'e', b'l', b'l', b'o'];
    assert_eq!(inflate_raw(&stream, MAX_DISTANCE), Ok(b"hello".to_vec()));
}

#[test]
fn inflate_fixed_block_emits_literals_and_back_references() {
    let stream = [0x4B, 0x4C, 0x4A, 0x4E, 0x44, 0x45, 0x00];
    assert_eq!(
        inflate_raw(&stream, MAX_DISTANCE),
        Ok(b"abcabcabcabcabcabc".to_vec())
    );
}

/// Dynamic blocks: blocks that define their own Huffman codes for literals and 
/// lengths/distances. (These are the most complex to decode, yet also the most 
/// common in practice :aaaaaaaa:)
#[test]
fn inflate_dynamic_block_handles_repeated_lengths() {
    let stream = [
        0xED, 0xC1, 0x01, 0x0D, 0x00, 0x00, 0x0C, 0x02, 0xA0, 0xAC, 0xFE, 0xFD, 0x3B, 0xD8, 0xC3,
        0x01, 0x09, 0xB0, 0xEE, 0x80, 0x79, 0x0F, 0xCC, 0x2B,
    ];

    let output = inflate_raw(&stream, MAX_DISTANCE).expect("valid dynamic block");
    assert_eq!(output.len(), 3_000);
    assert!(output[..1_000].iter().all(|&byte| byte == b'a'));
    assert!(output[1_000..2_000].iter().all(|&byte| byte == b'b'));
    assert!(output[2_000..].iter().all(|&byte| byte == b'c'));
}

#[test]
fn inflate_empty_final_block_emits_nothing() {
    assert_eq!(inflate_raw(&[0x03, 0x00], MAX_DISTANCE), Ok(Vec::new()));
}

#[test]
fn inflate_rejects_reserved_block_type() {
    assert_eq!(
        inflate_raw(&[0x07], MAX_DISTANCE),
        Err(Error::InvalidDeflateBlock)
    );
}

#[test]
fn inflate_rejects_bad_stored_length_complement() {
    let stream = [0x01, 0x05, 0x00, 0x00, 0x00];
    assert_eq!(
        inflate_raw(&stream, MAX_DISTANCE),
        Err(Error::InvalidDeflateBlock)
    );
}

#[test]
fn inflate_rejects_distance_beyond_the_declared_window() {
    let stream = [0x4B, 0x4C, 0x4A, 0x4E, 0x44, 0x45, 0x00];
    assert_eq!(inflate_raw(&stream, 2), Err(Error::InvalidDeflateBlock));
}

#[test]
fn inflate_rejects_truncated_streams() {
    assert_eq!(inflate_raw(&[], MAX_DISTANCE), Err(Error::UnexpectedEof));
}
