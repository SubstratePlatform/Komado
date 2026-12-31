use komado_core::{BitReader, Error, Result, SliceSource};
use komado_deflate::{InflateOutput, Inflater};

pub struct VecOutput {
    pub bytes: Vec<u8>,
}

impl VecOutput {
    pub fn new() -> Self {
        Self { bytes: Vec::new() }
    }
}

impl InflateOutput for VecOutput {
    fn push_byte(&mut self, byte: u8) -> Result<()> {
        self.bytes.push(byte);
        Ok(())
    }

    fn total(&self) -> u64 {
        self.bytes.len() as u64
    }

    fn byte_at(&mut self, distance: usize) -> Result<u8> {
        let index = self
            .bytes
            .len()
            .checked_sub(distance)
            .ok_or(Error::OutOfRange)?;
        Ok(self.bytes[index])
    }
}

/// Helper function to inflate a raw deflate stream
pub fn inflate_raw(bytes: &[u8], max_distance: usize) -> Result<Vec<u8>> {
    let mut source = SliceSource::new(bytes);
    let mut reader = BitReader::new(&mut source);
    let mut output = VecOutput::new();
    let mut inflater = Inflater::new();
    inflater.inflate(&mut reader, max_distance, &mut output)?;
    Ok(output.bytes)
}

pub fn inflate_zlib_bytes(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut source = SliceSource::new(bytes);
    let mut output = VecOutput::new();
    komado_deflate::inflate_zlib(&mut source, &mut output)?;
    Ok(output.bytes)
}
