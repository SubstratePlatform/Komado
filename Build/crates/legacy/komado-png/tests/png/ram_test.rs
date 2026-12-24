use core::mem::size_of;
use komado_core::{Huffman, SliceSource};
use komado_png::{Inflater, PngReader, max_internal_state_bytes};

const RAM_BUDGET: usize = 10 * 1024;

#[test]
fn fixed_internal_state_stays_under_the_ram_budget() {
    assert!(max_internal_state_bytes() <= RAM_BUDGET);
    assert_eq!(size_of::<Huffman<288>>(), 704);
    assert!(size_of::<Inflater>() <= 1536);
    assert!(size_of::<PngReader<'_, &mut SliceSource>>() <= 64);
}
