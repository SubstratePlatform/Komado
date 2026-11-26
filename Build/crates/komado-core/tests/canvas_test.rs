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

    /// technically read/write, but it counts reads for testing ig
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
fn pixel_sink_receives_rows_and_flush() {
    struct RowSink {
        rows: [[u8; 2]; 2],
        flushed: bool,
    }

    impl PixelSink for RowSink {
        fn present_row(&mut self, row: u32, bytes: &[u8]) -> Result<()> {
            self.rows[row as usize].copy_from_slice(bytes);
            Ok(())
        }

        fn flush(&mut self) -> Result<()> {
            self.flushed = true;
            Ok(())
        }
    }

    let mut sink = RowSink {
        rows: [[0; 2]; 2],
        flushed: false,
    };
    // if this fails... i reallly messed up
    // later: phew it didn't
    sink.present_row(1, &[0x11, 0x22]).expect("row is in range");
    assert_eq!(sink.flush(), Ok(()));
    assert_eq!(sink.rows[1], [0x11, 0x22]);
    assert!(sink.flushed);
}
