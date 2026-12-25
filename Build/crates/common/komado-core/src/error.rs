#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    /// The input ended before the requested data was available
    UnexpectedEof,
    /// A checksum did not match the data it covered
    ChecksumMismatch,
    /// A Huffman table was malformed or a code was not present in the table
    InvalidHuffmanCode,
    /// The zlib header was malformed or used an unsupported feature
    InvalidZlibHeader,
    /// The zlib stream failed validation or ended before its checksum
    InvalidZlibStream,
    /// A DEFLATE block header used a reserved block type
    InvalidDeflateBlock,
    /// A caller-owned backend failed
    Io,
    /// The caller-supplied canvas is too small for the image
    CanvasTooSmall,
    /// A value exceeded the range allowed
    OutOfRange,
}

/// Result type
pub type Result<T> = core::result::Result<T, Error>;
