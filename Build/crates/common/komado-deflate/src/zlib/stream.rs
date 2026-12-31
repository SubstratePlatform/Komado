use komado_core::{Adler32, BitReader, ByteSource, Error, Result};

use super::ZlibHeader;
use crate::{InflateOutput, Inflater};

pub(crate) struct AdlerOutput<'a, O: ?Sized> {
    inner: &'a mut O,
    adler: Adler32,
}

impl<O: InflateOutput + ?Sized> InflateOutput for AdlerOutput<'_, O> {
    fn push_byte(&mut self, byte: u8) -> Result<()> {
        self.adler.update_byte(byte);
        self.inner.push_byte(byte)
    }

    fn byte_at(&mut self, distance: usize) -> Result<u8> {
        self.inner.byte_at(distance)
    }

    fn total(&self) -> u64 {
        self.inner.total()
    }
}

/// Decompresses one complete zlib stream into `output`
/// (this is icky because i need to save on RAM)
pub fn inflate_zlib<S, O>(source: &mut S, output: &mut O) -> Result<()>
where
    S: ByteSource + ?Sized,
    O: InflateOutput + ?Sized,
{
    let cmf = source.read_byte()?;
    let flg = source.read_byte()?;
    let header = ZlibHeader::parse([cmf, flg])?;

    let mut reader = BitReader::new(source);
    let mut adapter = AdlerOutput {
        inner: output,
        adler: Adler32::new(),
    };
    let mut inflater = Inflater::new();
    inflater.inflate(&mut reader, header.window_size() as usize, &mut adapter)?;

    reader.align_to_byte();
    let expected = read_be_u32(&mut reader)?;
    if expected != adapter.adler.value() {
        return Err(Error::ChecksumMismatch);
    }
    Ok(())
}

fn read_be_u32<S: ByteSource + ?Sized>(reader: &mut BitReader<'_, S>) -> Result<u32> {
    let mut value = 0u32;
    for _ in 0..4 {
        value = (value << 8) | reader.read_bits_lsb(8)? as u32;
    }
    Ok(value)
}
