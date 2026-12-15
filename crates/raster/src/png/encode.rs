//! PNG signature, checksums, scanline filters and stream writers.

#[allow(unused_imports)]
use super::*;

/// The 8-byte PNG magic signature (PNG spec §5.2): `\x89PNG\r\n\x1a\n`.
pub const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// CRC-32 lookup table for the IEEE polynomial, computed at compile time.
pub(crate) const CRC_TABLE: [u32; 256] = build_crc_table();

/// Builds the CRC-32 (IEEE 802.3) lookup table in a `const` context.
pub(crate) const fn build_crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut n = 0usize;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0u32;
        while k < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
}

/// Slicing-by-8 CRC-32 tables (IEEE 802.3, reflected): `CRC_TABLES[0]` is the
/// byte table and each following table folds one more byte of the running
/// register, so eight input bytes are consumed per step. Built at compile
/// time; the produced checksums are identical to the byte-at-a-time loop.
pub(crate) const CRC_TABLES: [[u32; 256]; 8] = build_crc_tables();

pub(crate) const fn build_crc_tables() -> [[u32; 256]; 8] {
    let mut tables = [[0u32; 256]; 8];
    tables[0] = CRC_TABLE;
    let mut table = 1usize;
    while table < 8 {
        let mut entry = 0usize;
        while entry < 256 {
            let previous = tables[table - 1][entry];
            tables[table][entry] = (previous >> 8) ^ CRC_TABLE[(previous & 0xFF) as usize];
            entry += 1;
        }
        table += 1;
    }
    tables
}

/// Feeds `bytes` into a running CRC-32 register, eight bytes at a time
/// (slicing-by-8) with a byte-at-a-time tail. The result is exactly the
/// register the plain per-byte CRC-32 (PNG spec §5.4) produces.
pub(crate) fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    let (blocks, remainder) = bytes.as_chunks::<8>();
    for chunk in blocks {
        // The first four bytes fold into the register (little-endian, the
        // reflected CRC order); the next four index the low tables directly.
        let first = crc ^ u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        crc = CRC_TABLES[7][(first & 0xFF) as usize]
            ^ CRC_TABLES[6][((first >> 8) & 0xFF) as usize]
            ^ CRC_TABLES[5][((first >> 16) & 0xFF) as usize]
            ^ CRC_TABLES[4][((first >> 24) & 0xFF) as usize]
            ^ CRC_TABLES[3][chunk[4] as usize]
            ^ CRC_TABLES[2][chunk[5] as usize]
            ^ CRC_TABLES[1][chunk[6] as usize]
            ^ CRC_TABLES[0][chunk[7] as usize];
    }
    for &byte in remainder {
        let index = ((crc ^ u32::from(byte)) & 0xFF) as usize;
        crc = CRC_TABLE[index] ^ (crc >> 8);
    }
    crc
}

/// Computes the standardized CRC-32 of `bytes` (as used by PNG chunks).
pub fn crc32(bytes: &[u8]) -> u32 {
    crc32_update(0xFFFF_FFFF, bytes) ^ 0xFFFF_FFFF
}

/// Appends a PNG chunk (`length`, `type`, `data`, `CRC`) to `out`.
pub(crate) fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);

    let mut crc = crc32_update(0xFFFF_FFFF, kind);
    crc = crc32_update(crc, data);
    crc ^= 0xFFFF_FFFF;

    out.extend_from_slice(data);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// PNG `Paeth` predictor (PNG spec §6.6) for one byte position.
#[inline]
#[cfg(test)]
pub(crate) fn paeth_predictor(left: u8, above: u8, upper_left: u8) -> u8 {
    let p = i32::from(left) + i32::from(above) - i32::from(upper_left);
    let pa = (p - i32::from(left)).abs();
    let pb = (p - i32::from(above)).abs();
    let pc = (p - i32::from(upper_left)).abs();
    if pa <= pb && pa <= pc {
        left
    } else if pb <= pc {
        above
    } else {
        upper_left
    }
}

/// Builds the filtered PNG image data (one filter byte + filtered row per
/// scanline) using the deterministic `Sub` filter (PNG spec §6.6).
///
/// Each byte subtracts the byte one pixel (four bytes) to its left, so flat
/// colour runs become all-zero runs that the run encoder compresses directly.
/// The pass is linear, deterministic and decodes to the original RGBA bytes.
pub fn filter_scanlines(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let Some(expected_len) = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
    else {
        return Vec::new();
    };
    if width == 0 || height == 0 || rgba.len() != expected_len {
        return Vec::new();
    }
    let stride = width as usize * 4;
    let mut filtered = Vec::with_capacity(height as usize * (stride + 1));
    for row_index in 0..height as usize {
        let row = &rgba[row_index * stride..(row_index + 1) * stride];
        filter_row(row, stride, &mut filtered);
    }
    filtered
}

/// Encodes a [`Pixmap`](crate::Pixmap)'s pixels directly, avoiding the
/// intermediate raw-RGBA buffer used by [`encode_rgba`].
///
/// The resulting PNG is **byte-identical** to
/// `encode_rgba(width, height, &pixmap.to_rgba_bytes())`; only the number of
/// memory passes changes (rows are materialized into a small reusable buffer).
pub fn encode_pixels(width: u32, height: u32, pixels: &[Color]) -> Vec<u8> {
    let Some(expected_len) = (width as usize).checked_mul(height as usize) else {
        return Vec::new();
    };
    if width == 0 || height == 0 || pixels.len() != expected_len {
        return Vec::new();
    }
    let stride = width as usize * 4;
    ENCODE_SCRATCH.with(|scratch| {
        let scratch = &mut *scratch.borrow_mut();
        let EncodeScratch { filtered, row } = scratch;
        filtered.clear();
        filtered.reserve(height as usize * (stride + 1));
        row.clear();
        row.resize(stride, 0);
        for chunk in pixels.chunks(width as usize) {
            let (row_pixels, _) = row.as_chunks_mut::<4>();
            for (destination, pixel) in row_pixels.iter_mut().zip(chunk) {
                *destination = [pixel.r, pixel.g, pixel.b, pixel.a];
            }
            filter_row(row, stride, filtered);
        }
        let out = finalize_png(width, height, filtered);
        const MAX_RETAINED_BYTES: usize = 4 * 1024 * 1024;
        if filtered.capacity() > MAX_RETAINED_BYTES {
            *filtered = Vec::new();
        }
        if row.capacity() > 64 * 1024 {
            *row = Vec::new();
        }
        out
    })
}

/// Reusable row/filtered buffers for [`encode_pixels`] (R231).
#[derive(Default)]
pub(crate) struct EncodeScratch {
    filtered: Vec<u8>,
    row: Vec<u8>,
}

thread_local! {
    static ENCODE_SCRATCH: RefCell<EncodeScratch> = RefCell::new(EncodeScratch::default());
}

/// Filters one scanline with the `Sub` filter and appends its filter byte +
/// filtered bytes to `filtered`.
///
/// Filter type 1 (`Sub`) subtracts the byte one pixel to the left (zero for
/// the first pixel of the row); it is deterministic and decodes to the
/// original RGBA bytes. A single fixed filter removes the adaptive five-score
/// scan that previously dominated PNG encoding.
pub(crate) fn filter_row(row: &[u8], stride: usize, filtered: &mut Vec<u8>) {
    filtered.push(1);
    let start = filtered.len();
    filtered.resize(start + stride, 0);
    let out = &mut filtered[start..];
    let first = 4.min(stride);
    out[..first].copy_from_slice(&row[..first]);
    for (output, (&byte, &left)) in out[first..].iter_mut().zip(
        row[first..]
            .iter()
            .zip(row[..stride.saturating_sub(4)].iter()),
    ) {
        *output = byte.wrapping_sub(left);
    }
}

/// Encodes raw `rgba` bytes (row-major, 4 bytes per pixel) as a PNG file.
///
/// Returns an empty vector when `width`/`height` are zero or when
/// `rgba.len() != width * height * 4`; the caller is expected to uphold the
/// pixel-buffer invariants (`Pixmap` always does).
pub fn encode_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let Some(expected_len) = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
    else {
        return Vec::new();
    };
    if width == 0 || height == 0 || rgba.len() != expected_len {
        return Vec::new();
    }

    let filtered = filter_scanlines(width, height, rgba);
    finalize_png(width, height, &filtered)
}

/// Wraps already-filtered image data into a complete PNG stream.
pub(crate) fn finalize_png(width: u32, height: u32, filtered: &[u8]) -> Vec<u8> {
    // Run-length matches with the fixed Huffman tree: linear, no hash chains. The
    // IDAT bytes differ from the LZ77 encoder; the decoded pixels do not.
    let compressed = crate::deflate::zlib_compress_runs(filtered);
    let mut out = Vec::with_capacity(compressed.len() + 128);
    out.extend_from_slice(&PNG_SIGNATURE);

    // IHDR: width, height, bit depth 8, color type 6 (RGBA), compression 0,
    // filter 0, interlace 0.
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 6;
    write_chunk(&mut out, b"IHDR", &ihdr);

    write_chunk(&mut out, b"IDAT", &compressed);
    write_chunk(&mut out, b"IEND", &[]);

    out
}
