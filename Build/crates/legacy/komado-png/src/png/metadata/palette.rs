//! Caller-owned indexed-color palette and tRNS handling

use komado_core::{Canvas, Error, Result};

use super::super::row_bytes;

/// Caller-owned palette and transparency data for indexed-color PNGs
///
/// Storage lives in the caller, so keeping a full 256-entry palette costs no
/// Komado internal RAM. `PLTE` holds up to 768 RGB bytes and `tRNS` up to 256
/// alpha bytes; entries past the end of `tRNS` are fully opaque.
pub struct Palette {
    rgb: [u8; 768],
    alpha: [u8; 256],
    entries: usize,
    written_rgb: usize,
    trns_len: usize,
    written_alpha: usize,
}

impl Palette {
    /// Creates an empty palette
    pub const fn new() -> Self {
        Self {
            rgb: [0; 768],
            alpha: [255; 256],
            entries: 0,
            written_rgb: 0,
            trns_len: 0,
            written_alpha: 0,
        }
    }

    /// Number of RGB entries declared by PLTE
    pub const fn entries(&self) -> usize {
        self.entries
    }

    /// Returns the RGB triple for a palette index
    pub fn rgb_at(&self, index: usize) -> Result<[u8; 3]> {
        if index >= self.entries {
            return Err(Error::OutOfRange);
        }
        let start = index * 3;
        Ok([self.rgb[start], self.rgb[start + 1], self.rgb[start + 2]])
    }

    /// Returns the alpha sample (0..255) for a palette index
    pub fn alpha_at(&self, index: usize) -> Result<u8> {
        if index >= self.entries {
            return Err(Error::OutOfRange);
        }
        Ok(self.alpha[index])
    }

    /// Starts a PLTE chunk of `length` bytes
    ///
    /// Returns [`Error::InvalidChunk`] when the length is invalid.
    pub fn begin_plte(&mut self, length: u32) -> Result<()> {
        if length == 0 || length > 768 || !length.is_multiple_of(3) {
            return Err(Error::InvalidChunk);
        }
        self.entries = (length / 3) as usize;
        self.written_rgb = 0;
        Ok(())
    }

    /// Appends PLTE bytes in chunk order
    pub fn push_plte(&mut self, bytes: &[u8]) -> Result<()> {
        let offset = self.written_rgb;
        let end = offset.checked_add(bytes.len()).ok_or(Error::OutOfRange)?;
        if end > self.entries * 3 {
            return Err(Error::InvalidChunk);
        }
        self.rgb[offset..end].copy_from_slice(bytes);
        self.written_rgb = end;
        Ok(())
    }

    /// Starts a tRNS chunk of `length` bytes for an indexed image
    ///
    /// Returns [`Error::InvalidChunk`] when `length` exceeds the PLTE entries.
    pub fn begin_trns(&mut self, length: u32) -> Result<()> {
        if self.entries == 0 || length as usize > self.entries {
            return Err(Error::InvalidChunk);
        }
        self.trns_len = length as usize;
        self.written_alpha = 0;
        Ok(())
    }

    /// Appends tRNS bytes in chunk order
    pub fn push_trns(&mut self, bytes: &[u8]) -> Result<()> {
        let offset = self.written_alpha;
        let end = offset.checked_add(bytes.len()).ok_or(Error::OutOfRange)?;
        if end > self.trns_len || end > self.alpha.len() || end > self.entries {
            return Err(Error::InvalidChunk);
        }
        self.alpha[offset..end].copy_from_slice(bytes);
        self.written_alpha = end;
        Ok(())
    }

    /// Expands one packed row of palette indices into RGBA8 bytes
    ///
    /// `indices` is a unfiltered native PNG scanline of packed `bit_depth`
    /// indices (1, 2, 4, or 8 bits per pixel). `out_rgba` must have room for
    /// `4 * width` bytes. Any index beyond the PLTE entries is an error.
    pub fn expand_indexed_row(
        &self,
        indices: &[u8],
        bit_depth: u8,
        width: u32,
        out_rgba: &mut [u8],
    ) -> Result<()> {
        if !matches!(bit_depth, 1 | 2 | 4 | 8) {
            return Err(Error::InvalidIhdr);
        }
        let needed = (width as usize).checked_mul(4).ok_or(Error::OutOfRange)?;
        if out_rgba.len() < needed {
            return Err(Error::CanvasTooSmall);
        }

        let per_byte = 8 / bit_depth as usize;
        let mask = (1u16 << bit_depth) - 1;
        for pixel in 0..width as usize {
            let byte = indices
                .get(pixel / per_byte)
                .copied()
                .ok_or(Error::OutOfRange)?;
            let shift = 8 - bit_depth as usize * (pixel % per_byte + 1);
            let index = ((byte >> shift) as u16 & mask) as usize;
            if index >= self.entries {
                return Err(Error::OutOfRange);
            }
            let rgb = index * 3;
            let dst = pixel * 4;
            out_rgba[dst..dst + 4].copy_from_slice(&[
                self.rgb[rgb],
                self.rgb[rgb + 1],
                self.rgb[rgb + 2],
                self.alpha[index],
            ]);
        }
        Ok(())
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self::new()
    }
}

/// Reads one packed scanline of palette indices from `canvas` and expands it
pub fn expand_canvas_row<C: Canvas + ?Sized>(
    canvas: &mut C,
    palette: &Palette,
    row: u32,
    width: u32,
    bit_depth: u8,
    indices: &mut [u8],
    out_rgba: &mut [u8],
) -> Result<()> {
    let len = row_bytes(width, bit_depth, 1)?;
    if indices.len() < len {
        return Err(Error::CanvasTooSmall);
    }
    for (column, slot) in indices[..len].iter_mut().enumerate() {
        *slot = canvas.get_byte(row, column as u32)?;
    }
    palette.expand_indexed_row(&indices[..len], bit_depth, width, out_rgba)
}

/// Validates every index in a packed native PNG scanline against PLTE
pub fn check_palette_indices(row: &[u8], bit_depth: u8, palette_entries: usize) -> Result<()> {
    let per_byte = 8 / bit_depth as usize;
    let mask = (1u16 << bit_depth) - 1;
    for byte in row {
        for slot in 0..per_byte {
            let shift = 8 - bit_depth as usize * (slot + 1);
            let index = ((*byte >> shift) as u16 & mask) as usize;
            if index >= palette_entries {
                return Err(Error::OutOfRange);
            }
        }
    }
    Ok(())
}
