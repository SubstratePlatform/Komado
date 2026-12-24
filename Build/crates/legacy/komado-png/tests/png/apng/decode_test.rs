use komado_core::{Canvas, Error, FlatCanvas, Result, SliceSource};
use komado_png::{
    Actl, ApngBuffers, ApngFrameSink, ChunkType, Fctl, Ihdr, MetadataVisitor, NoMetadata, Palette,
    PngReader, decode_apng, frame_scratch_len, max_frame_scratch_len, rgba_canvas_len,
    rgba_pixel_bytes,
};

use super::super::support::{chunk, ihdr, png, zlib_stored};

#[derive(Default)]
struct MetadataRecorder {
    kinds: Vec<ChunkType>,
}

impl MetadataVisitor for MetadataRecorder {
    fn begin_chunk(&mut self, kind: ChunkType, _length: u32) -> Result<()> {
        self.kinds.push(kind);
        Ok(())
    }

    fn chunk_data(&mut self, _bytes: &[u8]) -> Result<()> {
        Ok(())
    }

    fn end_chunk(&mut self, _kind: ChunkType) -> Result<()> {
        Ok(())
    }
}

struct Recorder {
    width: usize,
    height: usize,
    pixel_bytes: usize,
    frames: Vec<Vec<u8>>,
    static_image: Option<Vec<u8>>,
}

impl Recorder {
    fn snapshot(&self, canvas: &mut dyn Canvas) -> Result<Vec<u8>> {
        let row_bytes = self.width * self.pixel_bytes;
        let mut bytes = vec![0u8; row_bytes * self.height];
        for row in 0..self.height {
            for column in 0..row_bytes {
                bytes[row * row_bytes + column] = canvas.get_byte(row as u32, column as u32)?;
            }
        }
        Ok(bytes)
    }
}

impl ApngFrameSink for Recorder {
    fn static_image(&mut self, canvas: &mut dyn Canvas) -> Result<()> {
        self.static_image = Some(self.snapshot(canvas)?);
        Ok(())
    }

    fn present_frame(
        &mut self,
        _frame: Fctl,
        _index: u32,
        _animation: Actl,
        canvas: &mut dyn Canvas,
    ) -> Result<()> {
        self.frames.push(self.snapshot(canvas)?);
        Ok(())
    }
}

#[derive(Debug, PartialEq)]
struct Output {
    ihdr: Ihdr,
    actl: Actl,
    frames: Vec<Vec<u8>>,
    static_image: Option<Vec<u8>>,
}

fn run(bytes: &[u8]) -> Result<Output> {
    run_with_visitor(bytes, &mut NoMetadata)
}

fn run_with_visitor<V: MetadataVisitor + ?Sized>(bytes: &[u8], visitor: &mut V) -> Result<Output> {
    let ihdr = Ihdr::parse(&bytes[16..29])?;
    let pixel_bytes = rgba_pixel_bytes(&ihdr);
    let row_bytes = (ihdr.width() as usize) * pixel_bytes;
    let canvas_len = rgba_canvas_len(&ihdr)?;
    let channels = match ihdr.color_type() {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => return Err(Error::InvalidIhdr),
    };
    let max_row = komado_png::row_bytes(ihdr.width(), ihdr.bit_depth(), channels)? + 1;
    let mut canvas_bytes = vec![0u8; canvas_len];
    let mut row = vec![0u8; max_row];
    let mut previous_row = vec![0u8; max_row];
    let mut scratch = vec![0u8; max_frame_scratch_len(&ihdr)?];
    let mut palette = Palette::new();
    let mut recorder = Recorder {
        width: ihdr.width() as usize,
        height: ihdr.height() as usize,
        pixel_bytes,
        frames: Vec::new(),
        static_image: None,
    };
    let mut source = SliceSource::new(bytes);
    let mut reader = PngReader::new(&mut source);
    let mut canvas = FlatCanvas::new(&mut canvas_bytes, row_bytes);
    let (ihdr, actl) = decode_apng(
        &mut reader,
        &mut canvas,
        ApngBuffers {
            row: &mut row,
            previous_row: &mut previous_row,
            scratch: &mut scratch,
        },
        &mut palette,
        visitor,
        &mut recorder,
    )?;
    Ok(Output {
        ihdr,
        actl,
        frames: recorder.frames,
        static_image: recorder.static_image,
    })
}

fn actl_chunk(frames: u32, plays: u32) -> Vec<u8> {
    let mut data = [0u8; 8];
    data[..4].copy_from_slice(&frames.to_be_bytes());
    data[4..8].copy_from_slice(&plays.to_be_bytes());
    chunk(b"acTL", &data)
}

fn fctl_chunk(
    seq: u32,
    width: u32,
    height: u32,
    x: u32,
    y: u32,
    dispose: u8,
    blend: u8,
) -> Vec<u8> {
    let mut data = [0u8; 26];
    data[..4].copy_from_slice(&seq.to_be_bytes());
    data[4..8].copy_from_slice(&width.to_be_bytes());
    data[8..12].copy_from_slice(&height.to_be_bytes());
    data[12..16].copy_from_slice(&x.to_be_bytes());
    data[16..20].copy_from_slice(&y.to_be_bytes());
    data[20..22].copy_from_slice(&10u16.to_be_bytes());
    data[22..24].copy_from_slice(&100u16.to_be_bytes());
    data[24] = dispose;
    data[25] = blend;
    chunk(b"fcTL", &data)
}

fn fdat_chunk(seq: u32, bytes: &[u8]) -> Vec<u8> {
    let mut data = Vec::with_capacity(4 + bytes.len());
    data.extend_from_slice(&seq.to_be_bytes());
    data.extend_from_slice(bytes);
    chunk(b"fdAT", &data)
}

fn pixel(rgba: [u8; 4]) -> Vec<u8> {
    vec![0, rgba[0], rgba[1], rgba[2], rgba[3]]
}

const RED_2X2_RAW: [u8; 18] = [
    0, 255, 0, 0, 255, 255, 0, 0, 255, 0, 255, 0, 0, 255, 255, 0, 0, 255,
];

const RED_2X2: [u8; 16] = [
    255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255,
];

const BLUE_HALF: [u8; 16] = [
    255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 127, 0, 128, 255,
];

const WITH_BLUE: [u8; 16] = [
    255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 255, 255,
];

const CLEARED: [u8; 16] = [255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 0, 0];

#[test]
fn idat_backed_first_frame_and_fallback_static_image() {
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(1, 1, 8, 6, 0, 0, 0)),
        actl_chunk(1, 0),
        chunk(b"IDAT", &zlib_stored(&pixel([1, 2, 3, 4]))),
        fctl_chunk(0, 1, 1, 0, 0, 2, 1),
        fdat_chunk(1, &zlib_stored(&pixel([5, 6, 7, 8]))),
        chunk(b"IEND", &[]),
    ]);
    let out = run(&bytes).unwrap();
    assert_eq!(out.actl.num_frames(), 1);
    assert_eq!(out.actl.num_plays(), 0);
    assert_eq!(out.static_image, Some(vec![1, 2, 3, 4]));
    assert_eq!(out.frames, vec![vec![5, 6, 7, 8]]);
}

#[test]
fn fctl_before_idat_makes_idat_first_frame() {
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(1, 1, 8, 6, 0, 0, 0)),
        actl_chunk(2, 3),
        fctl_chunk(0, 1, 1, 0, 0, 0, 0),
        chunk(b"IDAT", &zlib_stored(&pixel([10, 20, 30, 40]))),
        fctl_chunk(1, 1, 1, 0, 0, 0, 0),
        fdat_chunk(2, &zlib_stored(&pixel([50, 60, 70, 80]))),
        chunk(b"IEND", &[]),
    ]);
    let out = run(&bytes).unwrap();
    assert_eq!(out.static_image, None);
    assert_eq!(out.frames, vec![vec![10, 20, 30, 40], vec![50, 60, 70, 80]]);
}

#[test]
fn over_blend_and_previous_disposal_restore() {
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(2, 2, 8, 6, 0, 0, 0)),
        actl_chunk(3, 0),
        fctl_chunk(0, 2, 2, 0, 0, 0, 0),
        chunk(b"IDAT", &zlib_stored(&RED_2X2_RAW)),
        fctl_chunk(1, 1, 1, 1, 1, 2, 1),
        fdat_chunk(2, &zlib_stored(&pixel([0, 0, 255, 128]))),
        fctl_chunk(3, 1, 1, 0, 0, 0, 1),
        fdat_chunk(4, &zlib_stored(&pixel([0, 255, 0, 0]))),
        chunk(b"IEND", &[]),
    ]);
    let out = run(&bytes).unwrap();
    assert_eq!(
        out.frames,
        vec![RED_2X2.to_vec(), BLUE_HALF.to_vec(), RED_2X2.to_vec()]
    );
}

#[test]
fn background_disposal_clears_region() {
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(2, 2, 8, 6, 0, 0, 0)),
        actl_chunk(3, 0),
        fctl_chunk(0, 2, 2, 0, 0, 0, 0),
        chunk(b"IDAT", &zlib_stored(&RED_2X2_RAW)),
        fctl_chunk(1, 1, 1, 1, 1, 1, 0),
        fdat_chunk(2, &zlib_stored(&pixel([0, 0, 255, 255]))),
        fctl_chunk(3, 1, 1, 1, 1, 0, 1),
        fdat_chunk(4, &zlib_stored(&pixel([0, 255, 0, 0]))),
        chunk(b"IEND", &[]),
    ]);
    let out = run(&bytes).unwrap();
    assert_eq!(
        out.frames,
        vec![RED_2X2.to_vec(), WITH_BLUE.to_vec(), CLEARED.to_vec()]
    );
}

#[test]
fn split_fdat_with_interleaved_ancillary_chunks() {
    let raw = pixel([11, 22, 33, 255]);
    let zlib = zlib_stored(&raw);
    let mut visitor = MetadataRecorder::default();
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(1, 1, 8, 6, 0, 0, 0)),
        actl_chunk(2, 0),
        fctl_chunk(0, 1, 1, 0, 0, 0, 0),
        chunk(b"IDAT", &zlib_stored(&pixel([1, 2, 3, 255]))),
        fctl_chunk(1, 1, 1, 0, 0, 0, 0),
        fdat_chunk(2, &zlib[..3]),
        chunk(b"tEXt", b"Author\0Komado"),
        fdat_chunk(3, &zlib[3..7]),
        chunk(b"tIME", &[7, 0xE6, 12, 23, 10, 11, 12]),
        fdat_chunk(4, &zlib[7..]),
        chunk(b"IEND", &[]),
    ]);
    let out = run_with_visitor(&bytes, &mut visitor).unwrap();
    assert_eq!(out.frames[1], vec![11, 22, 33, 255]);
    assert_eq!(
        visitor.kinds,
        vec![ChunkType::new(*b"tEXt"), ChunkType::TIME]
    );
}

#[test]
fn sub_byte_palette_previous_disposal_keeps_raw_stream_intact() {
    // Palette: index 0 = red, index 1 = blue; 8x2 and 4x2 packed 1-bit indices.
    // Frame 1's raw stream is 4 bytes while its PREVIOUS snapshot is 32 bytes.
    let plte = chunk(b"PLTE", &[255, 0, 0, 0, 0, 255]);
    let initial_raw = [0, 0x00, 0, 0x00];
    let blue_left = [0, 0xF0, 0, 0xF0];
    let red = [255, 0, 0, 255];
    let blue = [0, 0, 255, 255];
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(8, 2, 1, 3, 0, 0, 0)),
        plte,
        actl_chunk(3, 0),
        fctl_chunk(0, 8, 2, 0, 0, 0, 0),
        chunk(b"IDAT", &zlib_stored(&initial_raw)),
        fctl_chunk(1, 4, 2, 0, 0, 2, 0),
        fdat_chunk(2, &zlib_stored(&blue_left)),
        fctl_chunk(3, 1, 1, 0, 0, 0, 1),
        fdat_chunk(4, &zlib_stored(&[0, 0x00])),
        chunk(b"IEND", &[]),
    ]);
    let out = run(&bytes).unwrap();
    assert_eq!(out.frames.len(), 3);
    assert_eq!(out.frames[0], red.repeat(16));
    let mut expected_blue = Vec::new();
    for _ in 0..2 {
        expected_blue.extend_from_slice(&blue.repeat(4));
        expected_blue.extend_from_slice(&red.repeat(4));
    }
    assert_eq!(out.frames[1], expected_blue);
    assert_eq!(out.frames[2], red.repeat(16));
}

#[test]
fn rgba16_output_and_over_blending() {
    let raw = [0, 0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0];
    let half = [0, 0x80, 0x00, 0, 0, 0xFF, 0xFF, 0x80, 0x00];
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(1, 1, 16, 6, 0, 0, 0)),
        actl_chunk(2, 0),
        fctl_chunk(0, 1, 1, 0, 0, 0, 0),
        chunk(b"IDAT", &zlib_stored(&raw)),
        fctl_chunk(1, 1, 1, 0, 0, 0, 1),
        fdat_chunk(2, &zlib_stored(&half)),
        chunk(b"IEND", &[]),
    ]);
    let out = run(&bytes).unwrap();
    assert_eq!(
        out.frames[0],
        [0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0]
    );
    assert_eq!(
        out.frames[1],
        [0x4C, 0xE4, 0x28, 0x40, 0xD0, 0xDC, 0xEF, 0x78]
    );
}

#[test]
fn interlaced_apng_frame() {
    // 2x2 Adam7: pass 1 covers (0,0), pass 6 covers (1,0), pass 7 covers row 1.
    let initial = [
        0, 10, 20, 30, 255, 0, 40, 50, 60, 255, 0, 70, 80, 90, 255, 100, 110, 120, 255,
    ];
    let second = [
        0, 1, 2, 3, 255, 0, 4, 5, 6, 255, 0, 7, 8, 9, 255, 10, 11, 12, 255,
    ];
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(2, 2, 8, 6, 0, 0, 1)),
        actl_chunk(2, 0),
        fctl_chunk(0, 2, 2, 0, 0, 0, 0),
        chunk(b"IDAT", &zlib_stored(&initial)),
        fctl_chunk(1, 2, 2, 0, 0, 0, 0),
        fdat_chunk(2, &zlib_stored(&second)),
        chunk(b"IEND", &[]),
    ]);
    let out = run(&bytes).unwrap();
    assert_eq!(
        out.frames[0],
        [
            10, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 100, 110, 120, 255
        ]
    );
    assert_eq!(
        out.frames[1],
        [1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255]
    );
}

#[test]
fn frame_scratch_len_helpers() {
    let ihdr = Ihdr::parse(&ihdr(8, 4, 1, 3, 0, 0, 0)).unwrap();
    let fctl = Fctl::parse(
        &{
            let mut data = [0u8; 26];
            data[4..8].copy_from_slice(&4u32.to_be_bytes());
            data[8..12].copy_from_slice(&2u32.to_be_bytes());
            data[24] = 2;
            data[25] = 0;
            data
        },
        &ihdr,
    )
    .unwrap();
    // 4x2 1-bit: 2 bytes per scanline including the filter byte, so 4 raw
    // bytes; normalized RGBA snapshot for PREVIOUS disposal is 4 * 2 * 4 = 32.
    assert_eq!(frame_scratch_len(&ihdr, &fctl, 0).unwrap(), 4);
    assert_eq!(frame_scratch_len(&ihdr, &fctl, 1).unwrap(), 36);
    assert!(max_frame_scratch_len(&ihdr).unwrap() >= 36);
}

#[test]
fn reject_bad_crc_in_fdat() {
    let mut apng = png(&[
        chunk(b"IHDR", &ihdr(1, 1, 8, 6, 0, 0, 0)),
        actl_chunk(2, 0),
        fctl_chunk(0, 1, 1, 0, 0, 0, 0),
        chunk(b"IDAT", &zlib_stored(&pixel([1, 2, 3, 255]))),
        fctl_chunk(1, 1, 1, 0, 0, 0, 0),
        fdat_chunk(2, &zlib_stored(&pixel([4, 5, 6, 255]))),
        chunk(b"IEND", &[]),
    ]);
    let marker = apng
        .windows(4)
        .position(|window| window == b"fdAT")
        .unwrap();
    let length = u32::from_be_bytes([
        apng[marker - 4],
        apng[marker - 3],
        apng[marker - 2],
        apng[marker - 1],
    ]) as usize;
    apng[marker + 4 + length] ^= 0x01;
    assert_eq!(run(&apng), Err(Error::ChecksumMismatch));
}

#[test]
fn reject_sequence_gap_and_duplicate_fctl() {
    let missing_fdat = png(&[
        chunk(b"IHDR", &ihdr(1, 1, 8, 6, 0, 0, 0)),
        actl_chunk(2, 0),
        fctl_chunk(0, 1, 1, 0, 0, 0, 0),
        chunk(b"IDAT", &zlib_stored(&pixel([1, 2, 3, 255]))),
        fctl_chunk(1, 1, 1, 0, 0, 0, 0),
        fdat_chunk(3, &zlib_stored(&pixel([4, 5, 6, 255]))),
        chunk(b"IEND", &[]),
    ]);
    assert_eq!(run(&missing_fdat), Err(Error::InvalidSequenceNumber));

    let duplicate_fctl = png(&[
        chunk(b"IHDR", &ihdr(1, 1, 8, 6, 0, 0, 0)),
        actl_chunk(2, 0),
        fctl_chunk(0, 1, 1, 0, 0, 0, 0),
        chunk(b"IDAT", &zlib_stored(&pixel([1, 2, 3, 255]))),
        fctl_chunk(1, 1, 1, 0, 0, 0, 0),
        fdat_chunk(2, &zlib_stored(&pixel([4, 5, 6, 255]))),
        fctl_chunk(2, 1, 1, 0, 0, 0, 0),
        chunk(b"IEND", &[]),
    ]);
    assert_eq!(run(&duplicate_fctl), Err(Error::InvalidSequenceNumber));
}

#[test]
fn reject_invalid_apng_structure() {
    let no_actl = png(&[
        chunk(b"IHDR", &ihdr(1, 1, 8, 6, 0, 0, 0)),
        chunk(b"IDAT", &zlib_stored(&pixel([1, 2, 3, 255]))),
        chunk(b"IEND", &[]),
    ]);
    assert_eq!(run(&no_actl), Err(Error::InvalidApng));

    let zero_frames = png(&[
        chunk(b"IHDR", &ihdr(1, 1, 8, 6, 0, 0, 0)),
        actl_chunk(0, 0),
        chunk(b"IDAT", &zlib_stored(&pixel([1, 2, 3, 255]))),
        chunk(b"IEND", &[]),
    ]);
    assert_eq!(run(&zero_frames), Err(Error::InvalidApng));

    let partial_first_fctl = png(&[
        chunk(b"IHDR", &ihdr(2, 2, 8, 6, 0, 0, 0)),
        actl_chunk(1, 0),
        fctl_chunk(0, 1, 1, 0, 0, 0, 0),
        chunk(b"IDAT", &zlib_stored(&[0; 18])),
        chunk(b"IEND", &[]),
    ]);
    assert_eq!(run(&partial_first_fctl), Err(Error::InvalidApng));

    let fdat_before_idat = png(&[
        chunk(b"IHDR", &ihdr(1, 1, 8, 6, 0, 0, 0)),
        actl_chunk(1, 0),
        fctl_chunk(0, 1, 1, 0, 0, 0, 0),
        fdat_chunk(1, &zlib_stored(&pixel([1, 2, 3, 255]))),
        chunk(b"IEND", &[]),
    ]);
    assert_eq!(run(&fdat_before_idat), Err(Error::InvalidChunk));
}

#[test]
fn reject_trailing_data_in_fd_at_stream() {
    let mut zlib = zlib_stored(&pixel([1, 2, 3, 255]));
    zlib.push(0);
    let bytes = png(&[
        chunk(b"IHDR", &ihdr(1, 1, 8, 6, 0, 0, 0)),
        actl_chunk(2, 0),
        fctl_chunk(0, 1, 1, 0, 0, 0, 0),
        chunk(b"IDAT", &zlib_stored(&pixel([10, 20, 30, 255]))),
        fctl_chunk(1, 1, 1, 0, 0, 0, 0),
        fdat_chunk(2, &zlib),
        chunk(b"IEND", &[]),
    ]);
    assert_eq!(run(&bytes), Err(Error::InvalidZlibStream));
}
