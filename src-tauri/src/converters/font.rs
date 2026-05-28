//! Font format converter: TTF/OTF ↔ WOFF1 ↔ WOFF2 ↔ EOT.
//!
//! WOFF1 is implemented here in pure Rust using flate2 for the per-table
//! zlib compression described in the WOFF1 specification (W3C).
//!
//! WOFF2 is implemented using Brotli compression (via the `brotli` crate).
//! Encoding always uses transform version 3 (no glyph table transformation)
//! which is fully valid per the spec but produces slightly larger files than
//! an optimally transformed WOFF2.  Decoding handles transform version 3
//! (no-transform, pass-through) directly.  Files that use the glyph table
//! transformation (transform version 0, the default produced by most tools)
//! return a clear error with a suggested workaround.
//!
//! EOT (Embedded OpenType) is a Microsoft format that wraps sfnt data with a
//! small metadata header.  This implementation reads and writes a minimal
//! version-0x00010000 EOT header with empty string fields.
//!
//! ## Supported conversions
//! - TTF / OTF → WOFF1, WOFF2, EOT
//! - WOFF1 → TTF, OTF, WOFF2, EOT
//! - WOFF2 → TTF (no-transform files only; glyph-transform files show an error)
//! - EOT → TTF

use std::io::{Read, Write};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::converters::{
    ext_lower, ConversionError, ConversionOutput, Converter, JobKind, JobSpec,
};
use crate::converters::progress::ProgressSink;
use crate::util::atomic_write::atomic_write;

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FontPresetConfig {
    /// Target format: "woff", "woff2", "ttf", "otf", "eot".
    #[serde(default = "default_target")]
    pub target_format: String,
}

fn default_target() -> String { "woff".into() }

impl Default for FontPresetConfig {
    fn default() -> Self {
        Self { target_format: default_target() }
    }
}

// ---------------------------------------------------------------------------
// Converter
// ---------------------------------------------------------------------------

pub struct FontConverter;

impl FontConverter {
    pub fn new() -> Self { Self }
}

const SFNT_IN: &[&str] = &["ttf", "otf"];
const WOFF_IN: &[&str] = &["woff"];
const WOFF2_IN: &[&str] = &["woff2"];
const EOT_IN: &[&str] = &["eot"];

#[async_trait]
impl Converter for FontConverter {
    fn id(&self) -> &'static str { "font" }

    fn supports(&self, spec: &JobSpec) -> bool {
        if spec.kind != JobKind::Font { return false; }
        let ext = ext_lower(&spec.input_path).unwrap_or_default();
        SFNT_IN.contains(&ext.as_str())
            || WOFF_IN.contains(&ext.as_str())
            || WOFF2_IN.contains(&ext.as_str())
            || EOT_IN.contains(&ext.as_str())
    }

    async fn convert(
        &self,
        spec: JobSpec,
        sink: ProgressSink,
        _cancel: CancellationToken,
    ) -> Result<ConversionOutput, ConversionError> {
        let cfg: FontPresetConfig =
            serde_json::from_value(spec.preset_config.clone()).unwrap_or_default();

        let ext = ext_lower(&spec.input_path).unwrap_or_default();

        sink.send(0.1, Some("Reading font…".to_string()), None);
        let input_bytes = tokio::fs::read(&spec.input_path).await?;
        let bytes_in = input_bytes.len() as u64;

        sink.send(0.4, Some("Converting…".to_string()), None);
        let output_bytes = tokio::task::spawn_blocking(move || {
            // First normalise input to raw sfnt bytes.
            let sfnt_bytes: Vec<u8> = match ext.as_str() {
                "ttf" | "otf" => input_bytes,
                "woff" => woff1_to_sfnt(&input_bytes)?,
                "woff2" => woff2_to_sfnt(&input_bytes)?,
                "eot" => eot_to_sfnt(&input_bytes)?,
                e => return Err(ConversionError::Other(format!("Unhandled font input: {e}"))),
            };
            // Then encode to the requested target.
            match cfg.target_format.as_str() {
                "ttf" | "otf" => Ok(sfnt_bytes),
                "woff" => sfnt_to_woff1(&sfnt_bytes),
                "woff2" => sfnt_to_woff2(&sfnt_bytes),
                "eot" => sfnt_to_eot(&sfnt_bytes),
                t => Err(ConversionError::Other(format!("Unsupported font target: {t}"))),
            }
        })
        .await
        .map_err(|e| ConversionError::Other(format!("Font task panicked: {e}")))??;

        let bytes_out = output_bytes.len() as u64;
        sink.send(0.9, Some("Writing…".to_string()), None);
        atomic_write(&spec.output_path, &output_bytes)?;
        sink.send(1.0, Some("Done".to_string()), None);

        Ok(ConversionOutput {
            output_path: spec.output_path,
            bytes_in,
            bytes_out,
            output_is_dir: false,
        })
    }
}

// ---------------------------------------------------------------------------
// WOFF1 specification constants
// ---------------------------------------------------------------------------

const WOFF_SIGNATURE: u32 = 0x774F_4646; // "wOFF"
const WOFF_HEADER_SIZE: u32 = 44;
const WOFF_TABLE_ENTRY_SIZE: u32 = 20;

// ---------------------------------------------------------------------------
// sfnt (TTF/OTF) → WOFF1
// ---------------------------------------------------------------------------

/// Build a WOFF1 file from raw sfnt bytes.
///
/// Spec: <https://www.w3.org/TR/WOFF/>
fn sfnt_to_woff1(sfnt: &[u8]) -> Result<Vec<u8>, ConversionError> {
    if sfnt.len() < 12 {
        return Err(ConversionError::Other("Font too short to be valid sfnt".into()));
    }

    // Read sfnt offset table header.
    let num_tables = u16::from_be_bytes([sfnt[4], sfnt[5]]) as usize;
    if sfnt.len() < 12 + num_tables * 16 {
        return Err(ConversionError::Other("sfnt table directory truncated".into()));
    }

    struct TableEntry {
        tag: [u8; 4],
        checksum: u32,
        offset: usize,
        orig_len: usize,
        comp_data: Vec<u8>,
    }

    let mut tables: Vec<TableEntry> = Vec::with_capacity(num_tables);
    for i in 0..num_tables {
        let base = 12 + i * 16;
        let tag = [sfnt[base], sfnt[base+1], sfnt[base+2], sfnt[base+3]];
        let checksum = u32::from_be_bytes([sfnt[base+4], sfnt[base+5], sfnt[base+6], sfnt[base+7]]);
        let offset = u32::from_be_bytes([sfnt[base+8], sfnt[base+9], sfnt[base+10], sfnt[base+11]]) as usize;
        let length = u32::from_be_bytes([sfnt[base+12], sfnt[base+13], sfnt[base+14], sfnt[base+15]]) as usize;

        let end = offset.checked_add(length).unwrap_or(0);
        if end > sfnt.len() {
            return Err(ConversionError::Other(format!(
                "Table '{}' extends beyond font data",
                std::str::from_utf8(&tag).unwrap_or("????")
            )));
        }
        let table_data = &sfnt[offset..end];

        // Try zlib compression; keep original if compressed is not smaller.
        let comp = compress_zlib(table_data)?;
        let comp_data = if comp.len() < table_data.len() { comp } else { table_data.to_vec() };

        tables.push(TableEntry { tag, checksum, offset, orig_len: length, comp_data });
    }

    let num_tables_u16 = num_tables as u16;
    let total_sfnt_size = sfnt.len() as u32;

    // Compute total WOFF file size.
    let table_data_offset_start = WOFF_HEADER_SIZE + WOFF_TABLE_ENTRY_SIZE * num_tables as u32;
    // Each table block is padded to 4-byte boundary.
    let total_comp: u32 = tables.iter().map(|t| pad4(t.comp_data.len() as u32)).sum();
    let total_size = table_data_offset_start + total_comp;

    let mut out = Vec::with_capacity(total_size as usize);

    // Write WOFF header (44 bytes).
    macro_rules! w32 { ($v:expr) => { out.extend_from_slice(&($v as u32).to_be_bytes()) } }
    macro_rules! w16 { ($v:expr) => { out.extend_from_slice(&($v as u16).to_be_bytes()) } }

    w32!(WOFF_SIGNATURE);
    out.extend_from_slice(&sfnt[0..4]); // sfVersion (first 4 bytes of sfnt, the flavor)
    w32!(total_size);
    w16!(num_tables_u16);
    w16!(0_u16); // reserved
    w32!(total_sfnt_size);
    w16!(0_u16); // majorVersion
    w16!(0_u16); // minorVersion
    w32!(0_u32); // metaOffset (no metadata block)
    w32!(0_u32); // metaLength
    w32!(0_u32); // metaOrigLength
    w32!(0_u32); // privOffset (no private data)
    w32!(0_u32); // privLength

    // Write table directory.
    let mut current_offset = table_data_offset_start;
    for t in &tables {
        out.extend_from_slice(&t.tag);
        w32!(current_offset);
        w32!(t.comp_data.len() as u32);
        w32!(t.orig_len as u32);
        w32!(t.checksum);
        current_offset += pad4(t.comp_data.len() as u32);
    }

    // Write table data blocks (each padded to 4 bytes).
    for t in &tables {
        out.extend_from_slice(&t.comp_data);
        let padding = pad4(t.comp_data.len() as u32) as usize - t.comp_data.len();
        out.extend_from_slice(&[0u8; 4][..padding]);
    }

    Ok(out)
}

fn compress_zlib(data: &[u8]) -> Result<Vec<u8>, ConversionError> {
    use flate2::write::ZlibEncoder;
    let mut enc = ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    enc.write_all(data)
        .map_err(|e| ConversionError::Other(format!("zlib compress: {e}")))?;
    enc.finish()
        .map_err(|e| ConversionError::Other(format!("zlib finish: {e}")))
}

/// Round up to next multiple of 4.
fn pad4(n: u32) -> u32 { (n + 3) & !3 }

// ---------------------------------------------------------------------------
// WOFF1 → sfnt (TTF/OTF)
// ---------------------------------------------------------------------------

fn woff1_to_sfnt(woff: &[u8]) -> Result<Vec<u8>, ConversionError> {
    if woff.len() < WOFF_HEADER_SIZE as usize {
        return Err(ConversionError::Other("WOFF file too short".into()));
    }

    // Verify signature.
    let sig = u32::from_be_bytes([woff[0], woff[1], woff[2], woff[3]]);
    if sig != WOFF_SIGNATURE {
        return Err(ConversionError::Other("Not a valid WOFF1 file".into()));
    }

    let sfnt_flavor = &woff[4..8];
    let num_tables = u16::from_be_bytes([woff[12], woff[13]]) as usize;
    let total_sfnt_size = u32::from_be_bytes([woff[16], woff[17], woff[18], woff[19]]) as usize;

    struct WoffEntry {
        tag: [u8; 4],
        offset: u32,
        comp_len: u32,
        orig_len: u32,
        checksum: u32,
    }

    let dir_start = WOFF_HEADER_SIZE as usize;
    let mut entries: Vec<WoffEntry> = Vec::with_capacity(num_tables);
    for i in 0..num_tables {
        let base = dir_start + i * WOFF_TABLE_ENTRY_SIZE as usize;
        if base + 20 > woff.len() {
            return Err(ConversionError::Other("WOFF table directory truncated".into()));
        }
        let tag = [woff[base], woff[base+1], woff[base+2], woff[base+3]];
        let offset = u32::from_be_bytes([woff[base+4], woff[base+5], woff[base+6], woff[base+7]]);
        let comp_len = u32::from_be_bytes([woff[base+8], woff[base+9], woff[base+10], woff[base+11]]);
        let orig_len = u32::from_be_bytes([woff[base+12], woff[base+13], woff[base+14], woff[base+15]]);
        let checksum = u32::from_be_bytes([woff[base+16], woff[base+17], woff[base+18], woff[base+19]]);
        entries.push(WoffEntry { tag, offset, comp_len, orig_len, checksum });
    }

    // sfnt offset table header.
    let n = num_tables as u16;
    let search_range = (n.next_power_of_two() * 16).min(n * 16);
    let entry_selector = (n as f32).log2().floor() as u16;
    let range_shift = n * 16 - search_range;

    let sfnt_header_size = 12 + num_tables * 16;
    let mut sfnt = vec![0u8; total_sfnt_size.max(sfnt_header_size)];

    sfnt[0..4].copy_from_slice(sfnt_flavor);
    sfnt[4..6].copy_from_slice(&n.to_be_bytes());
    sfnt[6..8].copy_from_slice(&search_range.to_be_bytes());
    sfnt[8..10].copy_from_slice(&entry_selector.to_be_bytes());
    sfnt[10..12].copy_from_slice(&range_shift.to_be_bytes());

    // Lay out tables at their original offsets.
    let mut sfnt_data_offset = sfnt_header_size;
    for (i, e) in entries.iter().enumerate() {
        // Decompress or copy table data.
        let comp_end = (e.offset as usize) + (e.comp_len as usize);
        if comp_end > woff.len() {
            return Err(ConversionError::Other(format!(
                "WOFF table '{}' compressed data out of range",
                std::str::from_utf8(&e.tag).unwrap_or("????")
            )));
        }
        let comp_slice = &woff[e.offset as usize..comp_end];
        let table_bytes: Vec<u8> = if e.comp_len < e.orig_len {
            // Zlib-compressed; decompress.
            decompress_zlib(comp_slice, e.orig_len as usize)?
        } else {
            comp_slice.to_vec()
        };

        // Pad to 4-byte boundary.
        let padded_len = pad4(e.orig_len) as usize;
        let dest_end = sfnt_data_offset + padded_len;
        if dest_end > sfnt.len() {
            sfnt.resize(dest_end, 0);
        }
        let copy_len = table_bytes.len().min(padded_len);
        sfnt[sfnt_data_offset..sfnt_data_offset + copy_len].copy_from_slice(&table_bytes[..copy_len]);

        // Write table directory entry.
        let dir_base = 12 + i * 16;
        sfnt[dir_base..dir_base+4].copy_from_slice(&e.tag);
        sfnt[dir_base+4..dir_base+8].copy_from_slice(&e.checksum.to_be_bytes());
        sfnt[dir_base+8..dir_base+12].copy_from_slice(&(sfnt_data_offset as u32).to_be_bytes());
        sfnt[dir_base+12..dir_base+16].copy_from_slice(&e.orig_len.to_be_bytes());

        sfnt_data_offset += padded_len;
    }

    sfnt.truncate(sfnt_data_offset);
    Ok(sfnt)
}

fn decompress_zlib(data: &[u8], expected_len: usize) -> Result<Vec<u8>, ConversionError> {
    use flate2::read::ZlibDecoder;
    let mut dec = ZlibDecoder::new(data);
    let mut out = Vec::with_capacity(expected_len);
    dec.read_to_end(&mut out)
        .map_err(|e| ConversionError::Other(format!("zlib decompress: {e}")))?;
    Ok(out)
}

// ---------------------------------------------------------------------------
// WOFF2 constants and helpers
// ---------------------------------------------------------------------------

const WOFF2_SIGNATURE: u32 = 0x774F_4632; // "wOF2"
const WOFF2_HEADER_LEN: usize = 48;

/// Known table tag index table from the WOFF2 spec (Table 3).
const KNOWN_TAGS: &[[u8; 4]; 63] = &[
    *b"cmap", *b"head", *b"hhea", *b"hmtx", *b"maxp", *b"name", *b"OS/2", *b"post",
    *b"cvt ", *b"fpgm", *b"glyf", *b"loca", *b"prep", *b"CFF ", *b"VORG", *b"EBDT",
    *b"EBLC", *b"gasp", *b"hdmx", *b"kern", *b"LTSH", *b"PCLT", *b"VDMX", *b"vhea",
    *b"vmtx", *b"BASE", *b"GDEF", *b"GPOS", *b"GSUB", *b"EBSC", *b"JSTF", *b"MATH",
    *b"CBDT", *b"CBLC", *b"COLR", *b"CPAL", *b"SVG ", *b"sbix", *b"acnt", *b"avar",
    *b"bdat", *b"bloc", *b"bsln", *b"cvar", *b"fdsc", *b"feat", *b"fmtx", *b"fvar",
    *b"gvar", *b"hsty", *b"just", *b"lcar", *b"morx", *b"mort", *b"opbd", *b"prop",
    *b"trak", *b"Zapf", *b"Silf", *b"Glat", *b"Gloc", *b"Feat", *b"Sill",
];

/// Find tag index in the known-tags table (0..62), or return None for arbitrary tags.
fn tag_index(tag: &[u8; 4]) -> Option<u8> {
    KNOWN_TAGS.iter().position(|t| t == tag).map(|i| i as u8)
}

/// Read a UIntBase128 value (variable-length base-128 big-endian integer).
/// Advances `pos` past the consumed bytes.
fn read_base128(data: &[u8], pos: &mut usize) -> Result<u32, ConversionError> {
    let mut accum: u32 = 0;
    for i in 0..5usize {
        if *pos >= data.len() {
            return Err(ConversionError::Other("WOFF2: truncated UIntBase128".into()));
        }
        let byte = data[*pos];
        *pos += 1;
        // Leading zeros (0x80) are not allowed for values larger than zero.
        if i == 0 && byte == 0x80 {
            return Err(ConversionError::Other("WOFF2: UIntBase128 has invalid leading byte".into()));
        }
        if accum > 0x0FFF_FFFF {
            return Err(ConversionError::Other("WOFF2: UIntBase128 overflow".into()));
        }
        accum = (accum << 7) | (byte & 0x7F) as u32;
        if byte & 0x80 == 0 {
            return Ok(accum);
        }
    }
    Err(ConversionError::Other("WOFF2: UIntBase128 exceeds 5 bytes".into()))
}

/// Write a UIntBase128 value to a byte buffer.
fn write_base128(out: &mut Vec<u8>, value: u32) {
    if value == 0 {
        out.push(0);
        return;
    }
    // Collect 7-bit groups, most significant first.
    let mut groups = [0u8; 5];
    let mut count = 0usize;
    let mut v = value;
    while v > 0 {
        groups[count] = (v & 0x7F) as u8;
        v >>= 7;
        count += 1;
    }
    // Write with continuation bits.
    for i in (0..count).rev() {
        let byte = if i > 0 { groups[i] | 0x80 } else { groups[i] };
        out.push(byte);
    }
}

fn brotli_decompress(data: &[u8]) -> Result<Vec<u8>, ConversionError> {
    let mut out = Vec::new();
    {
        let mut reader = brotli::Decompressor::new(data, 4096);
        reader.read_to_end(&mut out)
            .map_err(|e| ConversionError::Other(format!("Brotli decompress: {e}")))?;
    }
    Ok(out)
}

fn brotli_compress(data: &[u8]) -> Result<Vec<u8>, ConversionError> {
    let mut out = Vec::new();
    {
        // quality = 11 (maximum), lgwin = 22 (4 MB window).
        let mut writer = brotli::CompressorWriter::new(&mut out, 4096, 11, 22);
        writer.write_all(data)
            .map_err(|e| ConversionError::Other(format!("Brotli compress: {e}")))?;
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// sfnt (TTF/OTF) → WOFF2
// ---------------------------------------------------------------------------

/// Build a WOFF2 file from raw sfnt bytes using transform version 3 (no glyph
/// table transformation) for all tables.  This produces valid WOFF2 files
/// that are slightly larger than those with the glyph transform applied.
///
/// Spec: <https://www.w3.org/TR/WOFF2/>
fn sfnt_to_woff2(sfnt: &[u8]) -> Result<Vec<u8>, ConversionError> {
    if sfnt.len() < 12 {
        return Err(ConversionError::Other("Font too short to be valid sfnt".into()));
    }

    let flavor = &sfnt[0..4];
    let num_tables = u16::from_be_bytes([sfnt[4], sfnt[5]]) as usize;
    if sfnt.len() < 12 + num_tables * 16 {
        return Err(ConversionError::Other("sfnt table directory truncated".into()));
    }

    struct Entry {
        tag: [u8; 4],
        data: Vec<u8>,
    }

    let mut entries: Vec<Entry> = Vec::with_capacity(num_tables);
    for i in 0..num_tables {
        let base = 12 + i * 16;
        let tag = [sfnt[base], sfnt[base+1], sfnt[base+2], sfnt[base+3]];
        let offset = u32::from_be_bytes([sfnt[base+8], sfnt[base+9], sfnt[base+10], sfnt[base+11]]) as usize;
        let length = u32::from_be_bytes([sfnt[base+12], sfnt[base+13], sfnt[base+14], sfnt[base+15]]) as usize;
        let end = offset.checked_add(length).unwrap_or(0);
        if end > sfnt.len() {
            return Err(ConversionError::Other(format!(
                "Table '{}' extends beyond font data",
                std::str::from_utf8(&tag).unwrap_or("????")
            )));
        }
        entries.push(Entry { tag, data: sfnt[offset..end].to_vec() });
    }

    // Build uncompressed block: each table padded to 4 bytes.
    let mut uncompressed = Vec::new();
    for e in &entries {
        uncompressed.extend_from_slice(&e.data);
        let padding = (4 - (e.data.len() % 4)) % 4;
        uncompressed.extend_from_slice(&[0u8; 4][..padding]);
    }
    let total_sfnt_size = sfnt.len() as u32;
    let compressed = brotli_compress(&uncompressed)?;
    let total_compressed_size = compressed.len() as u32;

    // Build WOFF2 table directory.
    let mut dir: Vec<u8> = Vec::new();
    for e in &entries {
        let tidx = tag_index(&e.tag);
        // Transform version 3 (no transform) = bits 7-6 set to 0b11 = 0xC0.
        let flags: u8 = 0xC0 | tidx.unwrap_or(63);
        dir.push(flags);
        if tidx.is_none() {
            // Arbitrary tag: write 4-byte literal.
            dir.extend_from_slice(&e.tag);
        }
        write_base128(&mut dir, e.data.len() as u32);
        // No transformLength field for transform version 3.
    }

    // Compute total file size.
    let total_size = (WOFF2_HEADER_LEN + dir.len() + compressed.len()) as u32;

    // Build WOFF2 header (48 bytes).
    let mut out: Vec<u8> = Vec::with_capacity(total_size as usize);
    macro_rules! w32 { ($v:expr) => { out.extend_from_slice(&($v as u32).to_be_bytes()) } }
    macro_rules! w16 { ($v:expr) => { out.extend_from_slice(&($v as u16).to_be_bytes()) } }

    w32!(WOFF2_SIGNATURE);
    out.extend_from_slice(flavor);          // flavor (sfnt version)
    w32!(total_size);                        // length
    w16!(num_tables as u16);                 // numTables
    w16!(0u16);                              // reserved
    w32!(total_sfnt_size);                   // totalSfntSize
    w32!(total_compressed_size);             // totalCompressedSize
    w16!(0u16);                              // majorVersion
    w16!(0u16);                              // minorVersion
    w32!(0u32);                              // metaOffset
    w32!(0u32);                              // metaLength
    w32!(0u32);                              // metaOrigLength
    w32!(0u32);                              // privOffset
    w32!(0u32);                              // privLength

    out.extend_from_slice(&dir);
    out.extend_from_slice(&compressed);

    Ok(out)
}

// ---------------------------------------------------------------------------
// WOFF2 → sfnt (TTF/OTF)
// ---------------------------------------------------------------------------

/// Reconstruct sfnt bytes from a WOFF2 file.
///
/// Only supports WOFF2 files where all tables use transform version 3 (no
/// transformation).  Files with the glyph table transformation (transform
/// version 0) return an error with a suggested workaround using fonttools.
fn woff2_to_sfnt(data: &[u8]) -> Result<Vec<u8>, ConversionError> {
    if data.len() < WOFF2_HEADER_LEN {
        return Err(ConversionError::Other("WOFF2 file too short".into()));
    }

    let sig = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
    if sig != WOFF2_SIGNATURE {
        return Err(ConversionError::Other("Not a valid WOFF2 file (wrong signature)".into()));
    }

    let flavor = &data[4..8];
    let num_tables = u16::from_be_bytes([data[12], data[13]]) as usize;
    let total_compressed_size = u32::from_be_bytes([data[20], data[21], data[22], data[23]]) as usize;

    struct TableEntry {
        tag: [u8; 4],
        transform_version: u8,
        orig_len: u32,
        transform_len: Option<u32>, // only for glyf/loca with transform version 0
    }

    let mut pos = WOFF2_HEADER_LEN;
    let mut entries: Vec<TableEntry> = Vec::with_capacity(num_tables);
    let mut has_glyf_transform = false;

    for _ in 0..num_tables {
        if pos >= data.len() {
            return Err(ConversionError::Other("WOFF2 table directory truncated".into()));
        }
        let flags = data[pos];
        pos += 1;
        let tag_idx = flags & 0x3F;
        let transform_version = (flags >> 6) & 0x03;

        let tag: [u8; 4] = if tag_idx == 63 {
            if pos + 4 > data.len() {
                return Err(ConversionError::Other("WOFF2: arbitrary tag truncated".into()));
            }
            let t = [data[pos], data[pos+1], data[pos+2], data[pos+3]];
            pos += 4;
            t
        } else {
            KNOWN_TAGS[tag_idx as usize]
        };

        let orig_len = read_base128(data, &mut pos)?;

        // transformLength is only present for glyf or loca with transform version 0.
        let transform_len = if (&tag == b"glyf" || &tag == b"loca") && transform_version == 0 {
            let tl = read_base128(data, &mut pos)?;
            Some(tl)
        } else {
            None
        };

        if &tag == b"glyf" && transform_version == 0 {
            has_glyf_transform = true;
        }

        entries.push(TableEntry { tag, transform_version, orig_len, transform_len });
    }

    if has_glyf_transform {
        return Err(ConversionError::Other(
            "This WOFF2 file uses the glyph table transformation (transform version 0). \
             Direct decoding of this format is not yet supported. \
             Convert it with fonttools instead: \
             python -m fonttools ttLib.woff2 decompress font.woff2".into()
        ));
    }

    // Decompress the Brotli block.
    let brotli_start = pos;
    let brotli_end = brotli_start + total_compressed_size;
    if brotli_end > data.len() {
        return Err(ConversionError::Other("WOFF2: Brotli block extends beyond file".into()));
    }
    let uncompressed = brotli_decompress(&data[brotli_start..brotli_end])?;

    // Extract per-table data (tables are concatenated, each padded to 4 bytes).
    let mut unc_pos = 0usize;
    let mut sfnt_tables: Vec<([u8; 4], Vec<u8>)> = Vec::with_capacity(entries.len());

    for entry in &entries {
        let size = entry.orig_len as usize;
        if unc_pos + size > uncompressed.len() {
            return Err(ConversionError::Other(format!(
                "WOFF2: table '{}' extends beyond decompressed data",
                std::str::from_utf8(&entry.tag).unwrap_or("????")
            )));
        }
        let table_data = uncompressed[unc_pos..unc_pos + size].to_vec();
        sfnt_tables.push((entry.tag, table_data));
        // Each table is padded to 4 bytes in the Brotli block.
        let padded = pad4(size as u32) as usize;
        unc_pos += padded;
    }

    reconstruct_sfnt_tables(flavor, sfnt_tables)
}

fn reconstruct_sfnt_tables(
    flavor: &[u8],
    tables: Vec<([u8; 4], Vec<u8>)>,
) -> Result<Vec<u8>, ConversionError> {
    let n = tables.len() as u16;
    let search_range = {
        let mut sr = 1u16;
        while sr * 2 <= n { sr *= 2; }
        sr * 16
    };
    let entry_selector = {
        let mut es = 0u16;
        let mut v = n;
        while v > 1 { v >>= 1; es += 1; }
        es
    };
    let range_shift = n * 16 - search_range;

    let header_size = 12 + tables.len() * 16;

    // Compute table offsets.
    let mut current_offset = header_size as u32;
    let mut offsets: Vec<u32> = Vec::with_capacity(tables.len());
    for (_, data) in &tables {
        offsets.push(current_offset);
        current_offset += pad4(data.len() as u32);
    }

    let mut sfnt = Vec::with_capacity(current_offset as usize);

    // Offset table.
    sfnt.extend_from_slice(flavor);
    sfnt.extend_from_slice(&n.to_be_bytes());
    sfnt.extend_from_slice(&search_range.to_be_bytes());
    sfnt.extend_from_slice(&entry_selector.to_be_bytes());
    sfnt.extend_from_slice(&range_shift.to_be_bytes());

    // Table directory.
    for (i, (tag, data)) in tables.iter().enumerate() {
        sfnt.extend_from_slice(tag);
        let checksum = sfnt_table_checksum(data);
        sfnt.extend_from_slice(&checksum.to_be_bytes());
        sfnt.extend_from_slice(&offsets[i].to_be_bytes());
        sfnt.extend_from_slice(&(data.len() as u32).to_be_bytes());
    }

    // Table data.
    for (_, data) in &tables {
        sfnt.extend_from_slice(data);
        let padding = pad4(data.len() as u32) as usize - data.len();
        sfnt.extend_from_slice(&[0u8; 4][..padding]);
    }

    Ok(sfnt)
}

fn sfnt_table_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    let full = data.len() / 4;
    for i in 0..full {
        let b = i * 4;
        sum = sum.wrapping_add(u32::from_be_bytes([data[b], data[b+1], data[b+2], data[b+3]]));
    }
    let rem = data.len() % 4;
    if rem > 0 {
        let mut tail = [0u8; 4];
        tail[..rem].copy_from_slice(&data[data.len() - rem..]);
        sum = sum.wrapping_add(u32::from_be_bytes(tail));
    }
    sum
}

// ---------------------------------------------------------------------------
// EOT (Embedded OpenType) constants
// ---------------------------------------------------------------------------

/// Version 0x00010000 is the simplest EOT format requiring only the minimal
/// fixed header plus empty font-name string fields.
const EOT_VERSION: u32 = 0x0001_0000;
const EOT_MAGIC: u16 = 0x504C;
/// Offset of the MagicNumber field in the EOT header.
const EOT_MAGIC_OFFSET: usize = 34;
/// Byte length of the minimal EOT header (fixed part + 4 empty string fields).
const EOT_HEADER_LEN: usize = 96;

// ---------------------------------------------------------------------------
// sfnt (TTF/OTF) → EOT
// ---------------------------------------------------------------------------

/// Wrap raw sfnt bytes in a minimal EOT header (version 0x00010000).
fn sfnt_to_eot(sfnt: &[u8]) -> Result<Vec<u8>, ConversionError> {
    if sfnt.len() < 4 {
        return Err(ConversionError::Other("Font data too short to be valid sfnt".into()));
    }

    let total_size = EOT_HEADER_LEN + sfnt.len();
    let mut eot = vec![0u8; EOT_HEADER_LEN];

    // EOTSize (little-endian)
    eot[0..4].copy_from_slice(&(total_size as u32).to_le_bytes());
    // FontDataSize (little-endian)
    eot[4..8].copy_from_slice(&(sfnt.len() as u32).to_le_bytes());
    // Version
    eot[8..12].copy_from_slice(&EOT_VERSION.to_le_bytes());
    // Flags = 0 (not compressed, not subset)
    // [12..16] already zeroed
    // Panose [16..26] = zeroed (unknown)
    // Charset [26] = 0, Italic [27] = 0
    // Weight = 400 (normal weight)
    eot[28..32].copy_from_slice(&400u32.to_le_bytes());
    // fsType [32..34] = 0 (installable embedding)
    // MagicNumber [34..36] = 0x504C
    eot[34..36].copy_from_slice(&EOT_MAGIC.to_le_bytes());
    // UnicodeRange [36..52] = zeroed
    // CodePageRange [52..60] = zeroed
    // CheckSumAdjustment [60..64] = 0
    // Reserved [64..80] = zeroed
    // Padding1 [80..82] = 0
    // FamilyNameSize [82..84] = 0
    // Padding2 [84..86] = 0
    // StyleNameSize [86..88] = 0
    // Padding3 [88..90] = 0
    // VersionNameSize [90..92] = 0
    // Padding4 [92..94] = 0
    // FullNameSize [94..96] = 0
    // (All already zero from vec initialisation)

    eot.extend_from_slice(sfnt);
    Ok(eot)
}

// ---------------------------------------------------------------------------
// EOT → sfnt (TTF/OTF)
// ---------------------------------------------------------------------------

/// Extract the embedded sfnt bytes from an EOT file.
///
/// The sfnt data always occupies the last `FontDataSize` bytes of the file,
/// regardless of which EOT version or how many string fields are present.
fn eot_to_sfnt(eot: &[u8]) -> Result<Vec<u8>, ConversionError> {
    if eot.len() < 36 {
        return Err(ConversionError::Other("EOT file too short".into()));
    }

    // Verify magic number at offset 34 (little-endian).
    let magic = u16::from_le_bytes([eot[EOT_MAGIC_OFFSET], eot[EOT_MAGIC_OFFSET + 1]]);
    if magic != EOT_MAGIC {
        return Err(ConversionError::Other(
            "Not a valid EOT file (wrong magic number 0x504C)".into()
        ));
    }

    // FontDataSize is at offset 4 (little-endian).
    let font_data_size = u32::from_le_bytes([eot[4], eot[5], eot[6], eot[7]]) as usize;
    if font_data_size == 0 {
        return Err(ConversionError::Other("EOT: FontDataSize is zero".into()));
    }
    if font_data_size > eot.len() {
        return Err(ConversionError::Other(
            format!("EOT: FontDataSize ({font_data_size}) exceeds file length ({}).", eot.len())
        ));
    }

    // The sfnt data is the last FontDataSize bytes of the EOT file.
    let sfnt_start = eot.len() - font_data_size;
    let sfnt = &eot[sfnt_start..];

    // Basic sanity check: validate sfnt flavor.
    if sfnt.len() < 4 {
        return Err(ConversionError::Other("EOT: embedded font data too short".into()));
    }
    let flavor = u32::from_be_bytes([sfnt[0], sfnt[1], sfnt[2], sfnt[3]]);
    match flavor {
        // TrueType (0x00010000), OpenType CFF ('OTTO'), TrueType Collection ('ttcf').
        0x0001_0000 | 0x4F54_544F | 0x7474_6366 => {}
        _ => return Err(ConversionError::Other(
            "EOT: embedded data does not appear to be a valid sfnt".into()
        )),
    }

    Ok(sfnt.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a minimal valid sfnt header + one dummy table.
    fn minimal_sfnt() -> Vec<u8> {
        let mut sfnt = Vec::new();
        // sfnt flavor: TrueType (0x00010000).
        sfnt.extend_from_slice(&[0x00, 0x01, 0x00, 0x00]);
        // numTables = 1, searchRange=16, entrySelector=0, rangeShift=0.
        sfnt.extend_from_slice(&[0x00, 0x01, 0x00, 0x10, 0x00, 0x00, 0x00, 0x00]);
        // Table dir: tag "TEST", checksum=0, offset=28, length=4.
        sfnt.extend_from_slice(b"TEST");
        sfnt.extend_from_slice(&[0u8; 4]); // checksum
        let offset: u32 = 12 + 1 * 16; // header(12) + 1 dir entry(16)
        sfnt.extend_from_slice(&offset.to_be_bytes());
        sfnt.extend_from_slice(&4u32.to_be_bytes());
        // Table data: 4 bytes.
        sfnt.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
        sfnt
    }

    #[test]
    fn sfnt_to_woff1_produces_woff_signature() {
        let sfnt = minimal_sfnt();
        let woff = sfnt_to_woff1(&sfnt).unwrap();
        assert_eq!(&woff[0..4], b"wOFF");
    }

    #[test]
    fn woff1_roundtrip() {
        let sfnt = minimal_sfnt();
        let woff = sfnt_to_woff1(&sfnt).unwrap();
        let recovered = woff1_to_sfnt(&woff).unwrap();
        // Original table data should be present.
        assert!(recovered.windows(4).any(|w| w == [0xDE, 0xAD, 0xBE, 0xEF]));
    }

    #[test]
    fn sfnt_to_woff2_produces_woff2_signature() {
        let sfnt = minimal_sfnt();
        let woff2 = sfnt_to_woff2(&sfnt).unwrap();
        let sig = u32::from_be_bytes([woff2[0], woff2[1], woff2[2], woff2[3]]);
        assert_eq!(sig, WOFF2_SIGNATURE);
    }

    #[test]
    fn woff2_roundtrip() {
        let sfnt = minimal_sfnt();
        let woff2 = sfnt_to_woff2(&sfnt).unwrap();
        let recovered = woff2_to_sfnt(&woff2).unwrap();
        assert!(recovered.windows(4).any(|w| w == [0xDE, 0xAD, 0xBE, 0xEF]));
    }

    #[test]
    fn eot_roundtrip() {
        let sfnt = minimal_sfnt();
        let eot = sfnt_to_eot(&sfnt).unwrap();
        // Verify magic at EOT_MAGIC_OFFSET.
        let magic = u16::from_le_bytes([eot[EOT_MAGIC_OFFSET], eot[EOT_MAGIC_OFFSET + 1]]);
        assert_eq!(magic, EOT_MAGIC);
        let recovered = eot_to_sfnt(&eot).unwrap();
        assert!(recovered.windows(4).any(|w| w == [0xDE, 0xAD, 0xBE, 0xEF]));
    }

    #[test]
    fn base128_roundtrip() {
        let test_values = [0u32, 1, 127, 128, 255, 0xFFFF, 0x1FFFF, 0x1FFFFF];
        for &v in &test_values {
            let mut buf = Vec::new();
            write_base128(&mut buf, v);
            let mut pos = 0;
            let decoded = read_base128(&buf, &mut pos).unwrap();
            assert_eq!(decoded, v, "roundtrip failed for value {v}");
        }
    }

    #[test]
    fn eot_rejects_invalid_magic() {
        let bad = vec![0u8; 40];
        assert!(eot_to_sfnt(&bad).is_err());
    }

    #[test]
    fn woff2_rejects_wrong_signature() {
        let bad = vec![0u8; WOFF2_HEADER_LEN];
        assert!(woff2_to_sfnt(&bad).is_err());
    }
}
