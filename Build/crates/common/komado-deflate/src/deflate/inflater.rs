//! DEFLATE decompression
//!
//! Ref: https://www.rfc-editor.org/rfc/rfc1951#section-3

use komado_core::{BitReader, ByteSource, Error, Huffman, Result};

use super::output::InflateOutput;
use super::tables::{
    CODE_LENGTH_ORDER, DISTANCE_BASE, DISTANCE_EXTRA, FIXED_DISTANCE_LENGTHS,
    FIXED_LITERAL_LENGTHS, LENGTH_BASE, LENGTH_EXTRA,
};

const MAX_LITERAL_LENGTH_SYMBOLS: usize = 286;
const MAX_DISTANCE_SYMBOLS: usize = 32;
const MAX_DYNAMIC_LENGTHS: usize = MAX_LITERAL_LENGTH_SYMBOLS + MAX_DISTANCE_SYMBOLS;
const LAST_LITERAL_SYMBOL: u16 = 255;
const END_OF_BLOCK: u16 = 256;
const FIRST_LENGTH_SYMBOL: u16 = 257;
const LAST_LENGTH_SYMBOL: u16 = 285;
const FIRST_RESERVED_DISTANCE: u16 = 30;
const REPEAT_PREVIOUS_LENGTH: u16 = 16;
const REPEAT_ZERO_SHORT: u16 = 17;
const REPEAT_ZERO_LONG: u16 = 18;

enum BlockKind {
    Stored,
    Fixed,
    Dynamic,
}

pub struct Inflater {
    literal_length: Huffman<288>,
    distance: Huffman<MAX_DISTANCE_SYMBOLS>,
    code_length: Huffman<19>,
    lengths: [u8; MAX_DYNAMIC_LENGTHS],
    produced: usize,
    block_kind: Option<BlockKind>,
}

impl Inflater {
    /// Creates an inflater with empty Huffman tables
    pub const fn new() -> Self {
        Self {
            literal_length: Huffman::empty(),
            distance: Huffman::empty(),
            code_length: Huffman::empty(),
            lengths: [0; MAX_DYNAMIC_LENGTHS],
            produced: 0,
            block_kind: None,
        }
    }

    /// Decompresses a complete raw DEFLATE stream
    /// (yes. decompress to inflate. totally makes sense.)
    pub fn inflate<S, O>(
        &mut self,
        reader: &mut BitReader<'_, S>,
        max_distance: usize,
        output: &mut O,
    ) -> Result<()>
    where
        S: ByteSource + ?Sized,
        O: InflateOutput + ?Sized,
    {
        self.produced = 0;

        loop {
            let final_block = self.begin_block(reader)?;
            self.run_block(reader, max_distance, output)?;
            if final_block {
                return Ok(());
            }
        }
    }

    /// Reads the next block HEAD and prepares tables for the block (readiness)
    pub fn begin_block<S: ByteSource + ?Sized>(
        &mut self,
        reader: &mut BitReader<'_, S>,
    ) -> Result<bool> {
        let final_block = reader.read_bits_lsb(1)? != 0;
        let block_type = reader.read_bits_lsb(2)?;

        self.block_kind = Some(match block_type {
            0 => BlockKind::Stored,
            1 => {
                self.literal_length.build_into(&FIXED_LITERAL_LENGTHS)?;
                self.distance.build_into(&FIXED_DISTANCE_LENGTHS)?;
                BlockKind::Fixed
            }
            2 => {
                self.dynamic_header(reader)?;
                BlockKind::Dynamic
            }
            _ => return Err(Error::InvalidDeflateBlock),
        });

        Ok(final_block)
    }

    /// Runs the current block until end
    pub fn run_block<S, O>(
        &mut self,
        reader: &mut BitReader<'_, S>,
        max_distance: usize,
        output: &mut O,
    ) -> Result<()>
    where
        S: ByteSource + ?Sized,
        O: InflateOutput + ?Sized,
    {
        let kind = match self.block_kind.take() {
            Some(kind) => kind,
            None => return Err(Error::InvalidDeflateBlock),
        };

        match kind {
            BlockKind::Stored => self.stored_block(reader, output),
            BlockKind::Fixed | BlockKind::Dynamic => {
                self.compressed_block(reader, max_distance, output)
            }
        }
    }

    fn stored_block<S, O>(&mut self, reader: &mut BitReader<'_, S>, output: &mut O) -> Result<()>
    where
        S: ByteSource + ?Sized,
        O: InflateOutput + ?Sized,
    {
        reader.align_to_byte();

        let length = reader.read_bits_lsb(16)?;
        let complement = reader.read_bits_lsb(16)?;
        if complement != !length {
            return Err(Error::InvalidDeflateBlock);
        }

        for _ in 0..length {
            let byte = reader.read_bits_lsb(8)? as u8;
            self.emit(output, byte)?;
        }
        Ok(())
    }

    fn dynamic_header<S: ByteSource + ?Sized>(
        &mut self,
        reader: &mut BitReader<'_, S>,
    ) -> Result<()> {
        let literal_count = reader.read_bits_lsb(5)? as usize + FIRST_LENGTH_SYMBOL as usize;
        let distance_count = reader.read_bits_lsb(5)? as usize + 1;
        let code_length_count = reader.read_bits_lsb(4)? as usize + 4;

        if literal_count > MAX_LITERAL_LENGTH_SYMBOLS || distance_count > MAX_DISTANCE_SYMBOLS {
            return Err(Error::InvalidDeflateBlock);
        }

        let mut code_lengths = [0u8; 19];
        for &symbol in CODE_LENGTH_ORDER.iter().take(code_length_count) {
            code_lengths[symbol] = reader.read_bits_lsb(3)? as u8;
        }
        self.code_length.build_into(&code_lengths)?;

        let total = literal_count + distance_count;
        let mut index = 0;
        while index < total {
            let symbol = self.code_length.decode(reader)?;
            match symbol {
                0..=15 => {
                    self.lengths[index] = symbol as u8;
                    index += 1;
                }
                REPEAT_PREVIOUS_LENGTH..=REPEAT_ZERO_LONG => {
                    let (value, repeat) = self.repeat_run(reader, symbol, index)?;
                    if index + repeat > total {
                        return Err(Error::InvalidDeflateBlock);
                    }
                    for slot in &mut self.lengths[index..index + repeat] {
                        *slot = value;
                    }
                    index += repeat;
                }
                _ => return Err(Error::InvalidDeflateBlock),
            }
        }

        self.literal_length
            .build_into(&self.lengths[..literal_count])?;
        self.distance
            .build_into(&self.lengths[literal_count..total])?;
        Ok(())
    }

    fn repeat_run<S: ByteSource + ?Sized>(
        &self,
        reader: &mut BitReader<'_, S>,
        symbol: u16,
        index: usize,
    ) -> Result<(u8, usize)> {
        match symbol {
            REPEAT_PREVIOUS_LENGTH => {
                if index == 0 {
                    return Err(Error::InvalidDeflateBlock);
                }
                let value = self.lengths[index - 1];
                let repeat = reader.read_bits_lsb(2)? as usize + 3;
                Ok((value, repeat))
            }
            REPEAT_ZERO_SHORT => {
                let repeat = reader.read_bits_lsb(3)? as usize + 3;
                Ok((0, repeat))
            }
            _ => {
                let repeat = reader.read_bits_lsb(7)? as usize + 11;
                Ok((0, repeat))
            }
        }
    }

    fn compressed_block<S, O>(
        &mut self,
        reader: &mut BitReader<'_, S>,
        max_distance: usize,
        output: &mut O,
    ) -> Result<()>
    where
        S: ByteSource + ?Sized,
        O: InflateOutput + ?Sized,
    {
        loop {
            let symbol = self.literal_length.decode(reader)?;
            match symbol {
                0..=LAST_LITERAL_SYMBOL => self.emit(output, symbol as u8)?,
                END_OF_BLOCK => return Ok(()),
                FIRST_LENGTH_SYMBOL..=LAST_LENGTH_SYMBOL => {
                    let length = self.read_length(reader, symbol)?;
                    let distance = self.read_distance(reader)?;

                    if distance > max_distance || distance > self.produced {
                        return Err(Error::InvalidDeflateBlock);
                    }

                    for _ in 0..length {
                        let byte = output.byte_at(distance)?;
                        self.emit(output, byte)?;
                    }
                }
                _ => return Err(Error::InvalidDeflateBlock),
            }
        }
    }

    fn read_length<S: ByteSource + ?Sized>(
        &self,
        reader: &mut BitReader<'_, S>,
        symbol: u16,
    ) -> Result<usize> {
        let index = (symbol - FIRST_LENGTH_SYMBOL) as usize;
        let extra = reader.read_bits_lsb(LENGTH_EXTRA[index])? as usize;
        Ok(LENGTH_BASE[index] as usize + extra)
    }

    fn read_distance<S: ByteSource + ?Sized>(
        &self,
        reader: &mut BitReader<'_, S>,
    ) -> Result<usize> {
        let symbol = self.distance.decode(reader)?;
        if symbol >= FIRST_RESERVED_DISTANCE {
            return Err(Error::InvalidDeflateBlock);
        }

        let index = symbol as usize;
        let extra = reader.read_bits_lsb(DISTANCE_EXTRA[index])? as usize;
        Ok(DISTANCE_BASE[index] as usize + extra)
    }

    fn emit<O: InflateOutput + ?Sized>(&mut self, output: &mut O, byte: u8) -> Result<()> {
        output.push_byte(byte)?;
        self.produced += 1;
        Ok(())
    }
}

impl Default for Inflater {
    fn default() -> Self {
        Self::new()
    }
}
