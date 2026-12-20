//! Constant tables used by the DEFLATE decoder
//!
//! Ref: https://www.rfc-editor.org/rfc/rfc1951#section-3.2.5

/// Code lengths for the fixed literal/length alphabet
///
/// Always 288 symbols but 286 and 287 are reserved and 
/// must never appear in the compressed data (why don't they just... not show up? sigh)
pub const FIXED_LITERAL_LENGTHS: [u8; 288] = fixed_literal_lengths();

/// Code lengths for the fixed distance alphabet thing
pub const FIXED_DISTANCE_LENGTHS: [u8; 32] = [5; 32];

/// Order in which the dynamic header stores code-length code lengths (r/brandnewsentence)
pub const CODE_LENGTH_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// Base length for each literal/length code
pub const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];

/// Extra bits for each literal/length code
pub const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];

/// Base distance for each distance code
pub const DISTANCE_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];

/// Extra bits for each distance code
pub const DISTANCE_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

const fn fixed_literal_lengths() -> [u8; 288] {
    let mut lengths = [0u8; 288];
    let mut symbol = 0;

    while symbol < 144 {
        lengths[symbol] = 8;
        symbol += 1;
    }
    while symbol < 256 {
        lengths[symbol] = 9;
        symbol += 1;
    }
    while symbol < 280 {
        lengths[symbol] = 7;
        symbol += 1;
    }
    while symbol < 288 {
        lengths[symbol] = 8;
        symbol += 1;
    }

    lengths
}
