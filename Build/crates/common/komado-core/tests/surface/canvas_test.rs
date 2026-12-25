use komado_core::{Canvas, Error, FlatCanvas, PixelSink, Result};

#[test]
fn flat_canvas_round_trips_bytes_and_rejects_bad_addresses() {
    let mut storage = [0u8; 8];
    let mut canvas = FlatCanvas::new(&mut storage, 4);
    canvas.set_byte(1, 2, 0x7F).expect("address is in range");
    assert_eq!(canvas.get_byte(1, 2), Ok(0x7F));
    assert_eq!(canvas.get_byte(2, 0), Err(Error::CanvasTooSmall));
    assert_eq!(canvas.get_byte(0, 4), Err(Error::CanvasTooSmall));
}

#[test]
fn canvas_reads_can_mutate_caching_backend() {
    struct CachedCanvas {
        bytes: [u8; 4],
        reads: u32,
    }

    impl PixelSink for CachedCanvas {
        fn present_span(&mut self, row: u32, x: u32, bytes: &[u8]) -> Result<()> {
            let start = (row * 2 + x) as usize;
            self.bytes[start..start + bytes.len()].copy_from_slice(bytes);
            Ok(())
        }
    }

    // technically read/write, but it counts reads for testing ig
    impl Canvas for CachedCanvas {
        fn get_byte(&mut self, row: u32, column: u32) -> Result<u8> {
            self.reads += 1;
            Ok(self.bytes[(row * 2 + column) as usize])
        }

        fn set_byte(&mut self, row: u32, column: u32, value: u8) -> Result<()> {
            self.bytes[(row * 2 + column) as usize] = value;
            Ok(())
        }
    }

    let mut canvas = CachedCanvas {
        bytes: [0; 4],
        reads: 0,
    };
    canvas.set_byte(1, 1, 0x5A).expect("address is in range");
    assert_eq!(canvas.get_byte(1, 1), Ok(0x5A));
    assert_eq!(canvas.reads, 1);
}

#[test]
fn canvas_flush_defaults_to_no_op() {
    let mut storage = [0u8; 4];
    let mut canvas = FlatCanvas::new(&mut storage, 2);
    assert_eq!(canvas.flush(), Ok(()));
}

#[test]
fn pixel_sink_receives_spans_and_flush() {
    struct RowSink {
        rows: [[u8; 4]; 2],
        flushed: bool,
    }

    impl PixelSink for RowSink {
        fn present_span(&mut self, row: u32, x: u32, bytes: &[u8]) -> Result<()> {
            let start = x as usize;
            self.rows[row as usize][start..start + bytes.len()].copy_from_slice(bytes);
            Ok(())
        }

        fn flush(&mut self) -> Result<()> {
            self.flushed = true;
            Ok(())
        }
    }

    let mut sink = RowSink {
        rows: [[0; 4]; 2],
        flushed: false,
    };
    sink.present_span(1, 1, &[0x11, 0x22])
        .expect("span is in range");
    assert_eq!(sink.flush(), Ok(()));
    assert_eq!(sink.rows[1], [0, 0x11, 0x22, 0]);
    assert!(sink.flushed);
}
