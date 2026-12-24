use komado_core::Crc32;

#[test]
fn crc32_matches_reference_vector() {
    let mut crc = Crc32::new();
    crc.update(b"123456789");
    assert_eq!(crc.value(), 0xCBF4_3926);
}

#[test]
fn crc32_updates_one_byte_at_a_time() {
    let mut crc = Crc32::new();
    for &byte in b"a" {
        crc.update_byte(byte);
    }
    assert_eq!(crc.value(), 0xE8B7_BE43);
}
