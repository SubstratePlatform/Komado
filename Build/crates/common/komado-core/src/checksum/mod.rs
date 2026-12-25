//! All checksum algorithms supported by Komado

mod adler32;
mod crc32;

pub use adler32::Adler32;
pub use crc32::Crc32;

pub trait Checksum {
    /// Feeds bytes into the accumulator
    fn update(&mut self, bytes: &[u8]);

    /// Feeds one byte into the accumulator
    fn update_byte(&mut self, byte: u8);

    /// Returns the checksum of all bytes fed so far
    fn value(&self) -> u32;

    /// Resets accumulator to initial state
    fn reset(&mut self);
}
