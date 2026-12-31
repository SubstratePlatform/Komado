use komado_core::{BitReader, BitState, Result, Rewind};

use super::checkpoints::Checkpoint;
use super::inflater::Inflater;
use super::output::InflateOutput;

/// Captures a checkpoint at the reader's current cursor
pub fn capture<S>(
    reader: &mut BitReader<'_, S>,
    output_offset: u32,
    header_mark: S::Mark,
    header_bits: BitState,
) -> Result<Checkpoint<S::Mark>>
where
    S: Rewind + ?Sized,
{
    let saved_bits = reader.bit_state();
    let saved_mark = reader.source_mut().mark();
    Ok(Checkpoint::new(
        header_mark,
        saved_mark,
        output_offset,
        header_bits,
        saved_bits,
        0,
    ))
}

/// Replays a checkpoint from a point to the end of the stream
pub fn replay_from<S, O>(
    source: &mut S,
    cp: &Checkpoint<S::Mark>,
    max_distance: usize,
    output: &mut O,
) -> Result<()>
where
    S: Rewind + ?Sized,
    O: InflateOutput + ?Sized,
{
    source.restore(cp.header_mark)?;

    let mut reader = BitReader::new(source);
    reader.set_bit_state(cp.header_bits);
    let mut inflater = Inflater::new();
    let final_block = inflater.begin_block(&mut reader)?;
    drop(reader);

    source.restore(cp.saved_mark)?;
    let mut reader = BitReader::new(source);
    reader.set_bit_state(cp.saved_bits);
    inflater.run_block(&mut reader, max_distance, output)?;
    if final_block {
        return Ok(());
    }

    // todo: i have to be careful with this: infinite loop possibilities
    loop {
        let final_block = inflater.begin_block(&mut reader)?;
        inflater.run_block(&mut reader, max_distance, output)?;
        if final_block {
            return Ok(());
        }
    }
}
