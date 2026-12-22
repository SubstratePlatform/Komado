use komado_core::{Canvas, FlatCanvas};
use komado_png::{
    FilterType, adam7_pass_dimensions, filter_bpp, place_adam7_row, row_bytes, unfilter_row,
};

#[test]
fn row_bytes_rounds_subbyte_pixels_up() {
    assert_eq!(row_bytes(1, 1, 1).unwrap(), 1);
    assert_eq!(row_bytes(2, 1, 1).unwrap(), 1);
    assert_eq!(row_bytes(9, 1, 1).unwrap(), 2);
    assert_eq!(row_bytes(4, 2, 1).unwrap(), 1);
    assert_eq!(row_bytes(5, 2, 1).unwrap(), 2);
    assert_eq!(row_bytes(2, 8, 3).unwrap(), 6);
    assert_eq!(row_bytes(1, 16, 4).unwrap(), 8);
}

#[test]
fn filter_bpp_uses_one_byte_for_subbyte_depths() {
    assert_eq!(filter_bpp(1, 1), 1);
    assert_eq!(filter_bpp(2, 3), 1);
    assert_eq!(filter_bpp(8, 3), 3);
    assert_eq!(filter_bpp(16, 4), 8);
}

#[test]
fn unfilter_none_leaves_row_unchanged() {
    let mut row = [10, 20, 30, 40, 50, 60];
    unfilter_row(FilterType::None, 3, &mut row, &[]).unwrap();
    assert_eq!(row, [10, 20, 30, 40, 50, 60]);
}

#[test]
fn unfilter_sub_reconstructs_from_left_pixel() {
    let mut row = [255, 0, 0, 0, 255, 0];
    unfilter_row(FilterType::Sub, 3, &mut row, &[]).unwrap();
    assert_eq!(row, [255, 0, 0, 255, 255, 0]);
}

#[test]
fn unfilter_up_reconstructs_from_previous_row() {
    let previous = [10, 20, 30, 40, 50, 60];
    let mut row = [1, 2, 3, 4, 5, 6];
    unfilter_row(FilterType::Up, 3, &mut row, &previous).unwrap();
    assert_eq!(row, [11, 22, 33, 44, 55, 66]);
}

#[test]
fn unfilter_average_uses_left_and_up() {
    let previous = [10, 20, 30, 40, 50, 60];
    let mut row = [5, 5, 5, 5, 5, 5];
    unfilter_row(FilterType::Average, 3, &mut row, &previous).unwrap();
    // index 0: left 0, up 10 => avg 5, result 10
    // index 1: left 0, up 20 => avg 10, result 15, and so on.
    assert_eq!(row, [10, 15, 20, 30, 37, 45]);
}

#[test]
fn unfilter_paeth_matches_png_predictor() {
    let previous = [10, 20, 30, 40, 50, 60];
    let mut row = [5, 5, 5, 5, 5, 5];
    unfilter_row(FilterType::Paeth, 3, &mut row, &previous).unwrap();
    // index 0: a=0 b=10 c=0 => paeth 10, result 15
    // index 1: a=0 b=20 c=0 => paeth 20, result 25, and so on.
    // paeth is not a typo
    assert_eq!(row, [15, 25, 35, 45, 55, 65]);
}

#[test]
fn adam7_pass_dimensions_match_spec_examples() {
    assert_eq!(adam7_pass_dimensions(8, 8, 0).unwrap(), (1, 1));
    assert_eq!(adam7_pass_dimensions(8, 8, 1).unwrap(), (1, 1));
    assert_eq!(adam7_pass_dimensions(8, 8, 2).unwrap(), (2, 1));
    assert_eq!(adam7_pass_dimensions(8, 8, 3).unwrap(), (2, 2));
    assert_eq!(adam7_pass_dimensions(8, 8, 4).unwrap(), (4, 2));
    assert_eq!(adam7_pass_dimensions(8, 8, 5).unwrap(), (4, 4));
    assert_eq!(adam7_pass_dimensions(8, 8, 6).unwrap(), (8, 4));

    // 1x1 image only has pass 1.
    assert_eq!(adam7_pass_dimensions(1, 1, 0).unwrap(), (1, 1));
    assert_eq!(adam7_pass_dimensions(1, 1, 1).unwrap(), (0, 0));
    assert_eq!(adam7_pass_dimensions(1, 1, 6).unwrap(), (0, 0));
}

#[test]
fn place_adam7_row_places_subbyte_pixels() {
    // 4x4 1-bit grayscale
    // For 4x4
    // pass 0 and 3 => (1,1)
    // pass 4 => (2,1)
    // pass 5 => (2,2)
    // pass 6 => (4,2)
    let mut bytes = [0u8; 2 * 4];
    let mut canvas = FlatCanvas::new(&mut bytes, 1);

    place_adam7_row(&mut canvas, &[0xA0], 4, 1, 1, 6, 0).unwrap();
    assert_eq!(canvas.get_byte(1, 0).unwrap(), 0xA0);
    assert_eq!(canvas.get_byte(0, 0).unwrap(), 0x00);
}
