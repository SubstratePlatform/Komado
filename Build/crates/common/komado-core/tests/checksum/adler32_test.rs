use komado_core::Adler32;

#[test]
fn adler32_matches_reference_vector() {
    let mut adler = Adler32::new();
    adler.update(b"123456789");
    assert_eq!(adler.value(), 0x091E_01DE);
}

#[test]
fn adler32_updates_one_byte_at_a_time() {
    let mut adler = Adler32::new();
    for &byte in b"a" {
        adler.update_byte(byte);
    }
    assert_eq!(adler.value(), 0x0062_0062);
}
