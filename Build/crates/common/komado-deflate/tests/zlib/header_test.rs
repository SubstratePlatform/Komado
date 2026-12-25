use komado_core::Error;
use komado_deflate::{ZlibHeader, ZlibHeaderParser};

#[test]
fn valid_header_reports_window_and_level() {
    let header = ZlibHeader::parse([0x78, 0x9C]).expect("valid zlib header");
    assert_eq!(header.compression_method(), 8);
    assert_eq!(header.window_bits(), 15);
    assert_eq!(header.window_size(), 32_768);
    assert_eq!(header.compression_level(), 2);
}

#[test]
fn valid_header_accepts_the_smallest_window() {
    let header = ZlibHeader::parse([0x08, 0x1D]).expect("valid zlib header");
    assert_eq!(header.window_bits(), 8);
    assert_eq!(header.window_size(), 256);
}

#[test]
fn invalid_headers_are_rejected() {
    let cases = [
        ([0x79, 0x18], "compression method is not DEFLATE"),
        ([0x88, 0x1C], "window size is above 32 KiB"),
        ([0x78, 0x9D], "header check bits are wrong"),
        ([0x78, 0x20], "preset dictionary is forbidden"),
    ];

    for (bytes, reason) in cases {
        assert_eq!(
            ZlibHeader::parse(bytes),
            Err(Error::InvalidZlibHeader),
            "{reason}"
        );
    }
}

#[test]
fn parser_accepts_a_header_split_across_pushes() {
    let mut parser = ZlibHeaderParser::new();
    assert_eq!(parser.feed(0x78), Ok(None));

    let header = parser
        .feed(0x9C)
        .expect("valid second header byte")
        .expect("header is complete");
    assert_eq!(header.window_bits(), 15);
}

#[test]
fn parser_rejects_an_invalid_header_on_the_second_byte() {
    let mut parser = ZlibHeaderParser::new();
    assert_eq!(parser.feed(0x78), Ok(None));
    assert_eq!(parser.feed(0x9D), Err(Error::InvalidZlibHeader));
}

#[test]
fn parser_rejects_bytes_after_a_complete_header() {
    let mut parser = ZlibHeaderParser::new();
    parser.feed(0x78).expect("first header byte");
    parser.feed(0x9C).expect("second header byte");

    assert_eq!(parser.feed(0x00), Err(Error::InvalidZlibHeader));
}
