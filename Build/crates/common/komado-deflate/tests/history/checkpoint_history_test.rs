use komado_core::{Error, SliceSource};
use komado_deflate::{Checkpoint, InflateOutput, WindowHistory};

#[test]
fn checkpoint_history_records_in_order() {
    let mut ring = [0u8; 8];
    let mut slots =
        [Checkpoint::new(0usize, 0usize, 0, Default::default(), Default::default(), 0); 4];
    let mut history = komado_deflate::CheckpointHistory::new(&mut ring, &mut slots);

    history.push_byte(1).expect("push");
    history
        .record_checkpoint(Checkpoint::new(
            0,
            1,
            0,
            Default::default(),
            Default::default(),
            0,
        ))
        .expect("cp");
    history.push_byte(2).expect("push");
    history
        .record_checkpoint(Checkpoint::new(
            0,
            2,
            1,
            Default::default(),
            Default::default(),
            0,
        ))
        .expect("cp");

    assert_eq!(history.total(), 2);
    assert_eq!(history.checkpoint_count(), 2);
    assert_eq!(history.checkpoint_before(0).unwrap().output_offset, 0);
    assert_eq!(history.checkpoint_before(1).unwrap().output_offset, 1);
    assert_eq!(history.checkpoint_before(99).unwrap().output_offset, 1);
}

#[test]
fn checkpoint_history_rejects_when_full() {
    let mut ring = [0u8; 8];
    let mut slots =
        [Checkpoint::new(0usize, 0usize, 0, Default::default(), Default::default(), 0); 1];
    let mut history = komado_deflate::CheckpointHistory::new(&mut ring, &mut slots);
    history
        .record_checkpoint(Checkpoint::new(
            0,
            0,
            0,
            Default::default(),
            Default::default(),
            0,
        ))
        .expect("cp");
    assert_eq!(
        history.record_checkpoint(Checkpoint::new(
            0,
            0,
            1,
            Default::default(),
            Default::default(),
            0
        )),
        Err(Error::OutOfRange)
    );
}

#[test]
fn window_history_serves_recent_distances_during_inflate() {
    struct Mirror<'a> {
        out: &'a mut Vec<u8>,
        history: WindowHistory<'a>,
    }
    impl InflateOutput for Mirror<'_> {
        fn total(&self) -> u64 {
            self.out.len() as u64
        }

        fn push_byte(&mut self, byte: u8) -> komado_core::Result<()> {
            self.out.push(byte);
            self.history.push_byte(byte)
        }
        fn byte_at(&mut self, distance: usize) -> komado_core::Result<u8> {
            let a = self.history.byte_at(distance)?;
            let b = self.out[self.out.len() - distance];
            assert_eq!(a, b);
            Ok(a)
        }
    }

    let mut backing = [0u8; 64];
    let mut bytes = Vec::new();
    let mut mirror = Mirror {
        out: &mut bytes,
        history: WindowHistory::new(&mut backing),
    };
    let mut source = SliceSource::new(&[0x4B, 0x4C, 0x4A, 0x4E, 0x44, 0x45, 0x00]);
    let mut reader = komado_core::BitReader::new(&mut source);
    let mut inflater = komado_deflate::Inflater::new();
    inflater
        .inflate(&mut reader, 64, &mut mirror)
        .expect("inflate");
    assert_eq!(bytes, b"abcabcabcabcabcabc");
}
