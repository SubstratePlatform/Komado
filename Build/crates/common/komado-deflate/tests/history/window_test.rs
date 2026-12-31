use komado_core::Error;
use komado_deflate::{InflateOutput, WindowHistory};

#[test]
fn window_history_returns_recent_bytes() {
    let mut backing = [0u8; 4];
    let mut history = WindowHistory::new(&mut backing);
    for byte in [10, 20, 30, 40, 50] {
        history.push_byte(byte).expect("push");
    }
    assert_eq!(history.total(), 5);
    assert_eq!(history.byte_at(1), Ok(50));
    assert_eq!(history.byte_at(2), Ok(40));
    assert_eq!(history.byte_at(3), Ok(30));
    assert_eq!(history.byte_at(4), Ok(20));
    assert_eq!(history.byte_at(5), Err(Error::OutOfRange));
}

#[test]
fn window_history_rejects_empty_backing() {
    let mut backing = [];
    let mut history = WindowHistory::new(&mut backing);
    assert_eq!(history.push_byte(1), Err(Error::OutOfRange));
}
