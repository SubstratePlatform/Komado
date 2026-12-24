use komado_core::Error;
use komado_png::{Actl, Sequence};

fn actl(frames: u32) -> Actl {
    let mut data = [0u8; 8];
    data[..4].copy_from_slice(&frames.to_be_bytes());
    data[4..8].copy_from_slice(&0u32.to_be_bytes());
    Actl::parse(&data).unwrap()
}

#[test]
fn require_zero_based_strictly_ascending_sequence_numbers() {
    let animation = actl(2);
    let mut sequence = Sequence::new();
    assert_eq!(
        sequence.begin_frame(1, animation, false),
        Err(Error::InvalidSequenceNumber)
    );
    assert_eq!(sequence.begin_frame(0, animation, false), Ok(()));
    assert_eq!(sequence.accept_fdat(1), Ok(()));
    assert_eq!(sequence.accept_fdat(1), Err(Error::InvalidSequenceNumber));
    assert_eq!(sequence.finish_fdat_frame(), Ok(()));
    assert_eq!(sequence.frames_seen(), 1);
    assert_eq!(
        sequence.begin_frame(1, animation, false),
        Err(Error::InvalidSequenceNumber)
    );
    assert_eq!(sequence.begin_frame(2, animation, false), Ok(()));
    assert_eq!(sequence.accept_fdat(3), Ok(()));
    assert_eq!(sequence.finish_fdat_frame(), Ok(()));
    assert_eq!(sequence.finish(animation), Ok(()));
}

#[test]
fn reject_new_fctl_while_expecting_data() {
    let animation = actl(3);
    let mut sequence = Sequence::new();
    sequence.begin_frame(0, animation, false).unwrap();
    assert_eq!(
        sequence.begin_frame(1, animation, false),
        Err(Error::InvalidSequenceNumber)
    );
}

#[test]
fn idat_backed_first_frame_forbids_fdat() {
    let animation = actl(2);
    let mut sequence = Sequence::new();
    sequence.begin_frame(0, animation, true).unwrap();
    assert!(sequence.idat_was_first_frame());
    assert_eq!(sequence.accept_fdat(1), Err(Error::InvalidSequenceNumber));
    sequence.finish_idat().unwrap();
    assert_eq!(sequence.accept_fdat(1), Err(Error::InvalidSequenceNumber));
    sequence.begin_frame(1, animation, false).unwrap();
    assert_eq!(sequence.accept_fdat(2), Ok(()));
    sequence.finish_fdat_frame().unwrap();
    assert_eq!(sequence.finish(animation), Ok(()));
}

#[test]
fn fdat_frame_requires_at_least_one_chunk() {
    let animation = actl(1);
    let mut sequence = Sequence::new();
    sequence.begin_frame(0, animation, false).unwrap();
    assert_eq!(sequence.finish_fdat_frame(), Err(Error::InvalidChunk));
    assert_eq!(sequence.finish(animation), Err(Error::InvalidApng));
}

#[test]
fn reject_more_frames_than_actl_and_incomplete_animations() {
    let animation = actl(1);
    let mut sequence = Sequence::new();
    sequence.begin_frame(0, animation, false).unwrap();
    sequence.accept_fdat(1).unwrap();
    sequence.finish_fdat_frame().unwrap();
    assert_eq!(sequence.finish(animation), Ok(()));
    assert_eq!(
        sequence.begin_frame(2, animation, false),
        Err(Error::InvalidApng)
    );
}
