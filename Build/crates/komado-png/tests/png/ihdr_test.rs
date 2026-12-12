use komado_core::Error;
use komado_png::Ihdr;

use super::support::ihdr;

/// taken from https://www.w3.org/TR/PNG/#11IHDR
#[test]
fn ihdr_accepts_allowed_depth_and_color_combinations() {
    let cases = [
        ihdr(1, 1, 1, 0, 0, 0, 0),
        ihdr(1, 1, 2, 0, 0, 0, 0),
        ihdr(1, 1, 4, 0, 0, 0, 0),
        ihdr(1, 1, 8, 0, 0, 0, 0),
        ihdr(1, 1, 16, 0, 0, 0, 0),
        ihdr(1, 1, 1, 3, 0, 0, 0),
        ihdr(1, 1, 2, 3, 0, 0, 0),
        ihdr(1, 1, 4, 3, 0, 0, 0),
        ihdr(1, 1, 8, 3, 0, 0, 0),
        ihdr(1, 1, 8, 2, 0, 0, 0),
        ihdr(1, 1, 16, 2, 0, 0, 0),
        ihdr(1, 1, 8, 4, 0, 0, 0),
        ihdr(1, 1, 16, 4, 0, 0, 0),
        ihdr(1, 1, 8, 6, 0, 0, 0),
        ihdr(1, 1, 16, 6, 0, 0, 1),
    ];

    for data in cases {
        assert!(Ihdr::parse(&data).is_ok());
    }
}

#[test]
fn ihdr_rejects_reserved_and_invalid_fields() {
    let cases = [
        ihdr(1000, 1000, 3, 0, 0, 0, 0),
        ihdr(1000, 1000, 16, 3, 0, 0, 0),
        ihdr(1000, 1000, 8, 6, 1, 0, 0),
        ihdr(1000, 1000, 8, 6, 0, 1, 0),
        ihdr(1000, 1000, 8, 6, 0, 0, 2),
        ihdr(0, 1000, 8, 6, 0, 0, 0),
        ihdr(1000, 0, 8, 6, 0, 0, 0),
    ];

    for data in cases {
        assert_eq!(Ihdr::parse(&data), Err(Error::InvalidIhdr));
    }
}
