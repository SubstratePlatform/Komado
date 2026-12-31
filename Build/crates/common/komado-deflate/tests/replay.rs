use komado_core::{BitReader, Error, Result, SliceSource};
use komado_deflate::{InflateOutput, Inflater, capture, replay_from};

struct VecSink {
    bytes: Vec<u8>,
}

impl VecSink {
    fn new() -> Self {
        Self { bytes: Vec::new() }
    }
}

impl InflateOutput for VecSink {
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

fn replay_stream(stream: &[u8]) -> Result<Vec<u8>> {
    let mut source = SliceSource::new(stream);
    let mut reader = BitReader::new(&mut source);
    let header_mark = reader.source_mut().position();
    let header_bits = reader.bit_state();

    let mut inflater = Inflater::new();
    let _final_block = inflater.begin_block(&mut reader)?;
    let cp = capture(&mut reader, 0, header_mark, header_bits)?;

    let mut sink = VecSink::new();
    replay_from(&mut source, &cp, 32_768, &mut sink)?;
    Ok(sink.bytes)
}

#[test]
fn replay_from_reproduces_a_single_stored_block() {
    // bhbeblblbo baggins
    let stream = [0x01, 0x05, 0x00, 0xFA, 0xFF, b'h', b'e', b'l', b'l', b'o'];
    assert_eq!(replay_stream(&stream), Ok(b"hello".to_vec()));
}

#[test]
fn replay_from_reproduces_two_stored_blocks() {
    // note: this is a bit of a contrived example, but it demonstrates the idea
    // and lets me test it works
    let stream = [
        0x00, 0x02, 0x00, 0xFD, 0xFF, b'a', b'b', 0x01, 0x02, 0x00, 0xFD, 0xFF, b'c', b'd',
    ];
    assert_eq!(replay_stream(&stream), Ok(b"abcd".to_vec()));
}
