use komado_core::Error;
use komado_png::{BlendOp, DisposeOp, Fctl, Ihdr};

use super::super::support::ihdr;

const DEFAULT_WIDTH: u32 = 10;
const DEFAULT_HEIGHT: u32 = 8;

fn full() -> [u8; 13] {
    ihdr(DEFAULT_WIDTH, DEFAULT_HEIGHT, 8, 6, 0, 0, 0)
}

struct FctlFields {
    seq: u32,
    width: u32,
    height: u32,
    x: u32,
    y: u32,
    delay_num: u16,
    delay_den: u16,
    dispose: u8,
    blend: u8,
}

impl FctlFields {
    fn full_canvas() -> Self {
        Self {
            seq: 0,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            x: 0,
            y: 0,
            delay_num: 0,
            delay_den: 0,
            dispose: 0,
            blend: 0,
        }
    }

    fn bytes(&self) -> [u8; 26] {
        let mut data = [0u8; 26];
        data[..4].copy_from_slice(&self.seq.to_be_bytes());
        data[4..8].copy_from_slice(&self.width.to_be_bytes());
        data[8..12].copy_from_slice(&self.height.to_be_bytes());
        data[12..16].copy_from_slice(&self.x.to_be_bytes());
        data[16..20].copy_from_slice(&self.y.to_be_bytes());
        data[20..22].copy_from_slice(&self.delay_num.to_be_bytes());
        data[22..24].copy_from_slice(&self.delay_den.to_be_bytes());
        data[24] = self.dispose;
        data[25] = self.blend;
        data
    }
}

#[test]
fn parse_valid_fctl_and_accessors() {
    let ihdr = Ihdr::parse(&full()).unwrap();
    let fields = FctlFields {
        seq: 7,
        width: 4,
        height: 3,
        x: 2,
        y: 1,
        delay_num: 1,
        delay_den: 20,
        dispose: 2,
        blend: 1,
    };
    let frame = Fctl::parse(&fields.bytes(), &ihdr).unwrap();
    assert_eq!(frame.sequence_number(), 7);
    assert_eq!(frame.width(), 4);
    assert_eq!(frame.height(), 3);
    assert_eq!(frame.x_offset(), 2);
    assert_eq!(frame.y_offset(), 1);
    assert_eq!(frame.delay_num(), 1);
    assert_eq!(frame.delay_den(), 20);
    assert_eq!(frame.delay_cs(), 5);
    assert_eq!(frame.dispose_op(), DisposeOp::Previous);
    assert_eq!(frame.blend_op(), BlendOp::Over);
}

#[test]
fn delay_cs_uses_default_denominator_and_saturates() {
    let ihdr = Ihdr::parse(&full()).unwrap();
    let mut fields = FctlFields::full_canvas();
    fields.delay_num = 3;
    assert_eq!(Fctl::parse(&fields.bytes(), &ihdr).unwrap().delay_cs(), 3);
    fields.delay_num = u16::MAX;
    assert_eq!(
        Fctl::parse(&fields.bytes(), &ihdr).unwrap().delay_cs(),
        u16::MAX
    );
}

#[test]
fn reject_invalid_fctl_fields() {
    let ihdr = Ihdr::parse(&full()).unwrap();
    let mut fields = FctlFields::full_canvas();
    fields.x = 1;
    assert_eq!(Fctl::parse(&fields.bytes(), &ihdr), Err(Error::InvalidApng));
    let mut fields = FctlFields::full_canvas();
    fields.width = 0;
    assert_eq!(Fctl::parse(&fields.bytes(), &ihdr), Err(Error::InvalidApng));
    let mut fields = FctlFields::full_canvas();
    fields.dispose = 3;
    assert_eq!(
        Fctl::parse(&fields.bytes(), &ihdr),
        Err(Error::InvalidDisposeOp)
    );
    let mut fields = FctlFields::full_canvas();
    fields.blend = 2;
    assert_eq!(
        Fctl::parse(&fields.bytes(), &ihdr),
        Err(Error::InvalidBlendOp)
    );
    let data = FctlFields::full_canvas().bytes();
    assert_eq!(Fctl::parse(&data[..25], &ihdr), Err(Error::InvalidApng));
}

#[test]
fn parse_dispose_and_blend_ops() {
    assert_eq!(DisposeOp::from_byte(0), Ok(DisposeOp::None));
    assert_eq!(DisposeOp::from_byte(1), Ok(DisposeOp::Background));
    assert_eq!(DisposeOp::from_byte(2), Ok(DisposeOp::Previous));
    assert_eq!(DisposeOp::from_byte(3), Err(Error::InvalidDisposeOp));
    assert_eq!(BlendOp::from_byte(0), Ok(BlendOp::Source));
    assert_eq!(BlendOp::from_byte(1), Ok(BlendOp::Over));
    assert_eq!(BlendOp::from_byte(2), Err(Error::InvalidBlendOp));
}
