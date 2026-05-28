//! Font format converter: TTF/OTF ↔ WOFF1.
//!
//! WOFF1 is implemented here in pure Rust using flate2 for the per-table
//! zlib compression described in the WOFF1 specification (W3C).
//!
//! WOFF2 requires Brotli compression and complex font table transforms; it is
//! not supported natively. A helpful error message is shown instead.
//!
//! ## Supported conversions
//! - TTF → WOFF1
//! - OTF → WOFF1
//! - WOFF1 → TTF  (decompress tables back to sfnt)
//! - WOFF1 → OTF  (same as → TTF; OTF is also sfnt-structured)
//! - WOFF2 → * : returns `ConversionError::ToolMissing` with guidance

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
    /// Target format: "woff", "ttf", "otf".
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

#[async_trait]
impl Converter for FontConverter {
    fn id(&self) -> &'static str { "font" }

    fn supports(&self, spec: &JobSpec) -> bool {
        if spec.kind != JobKind::Font { return false; }
        let ext = ext_lower(&spec.input_path).unwrap_or_default();
        SFNT_IN.contains(&ext.as_str())
            || WOFF_IN.contains(&ext.as_str())
            || WOFF2_IN.contains(&ext.as_str())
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

        if ext == "woff2" {
            return Err(ConversionError::ToolMissing { tool: "woff2" });
        }

        if cfg.target_format == "woff2" {
            return Err(ConversionError::ToolMissing { tool: "woff2" });
        }

        sink.send(0.1, Some("Reading font…".to_string()), None);
        let input_bytes = tokio::fs::read(&spec.input_path).await?;
        let bytes_in = input_bytes.len() as u64;

        sink.send(0.4, Some("Converting…".to_string()), None);
        let output_bytes = tokio::task::spawn_blocking(move || {
            match ext.as_str() {
                "ttf" | "otf" => {
                    match cfg.target_format.as_str() {
                        "woff" => sfnt_to_woff1(&input_bytes),
                        "ttf" | "otf" => Ok(input_bytes), // same structure, just rename
                        t => Err(ConversionError::Other(format!("Unsupported font target: {t}"))),
                    }
                }
                "woff" => {
                    match cfg.target_format.as_str() {
                        "ttf" | "otf" => woff1_to_sfnt(&input_bytes),
                        "woff" => Ok(input_bytes),
                        t => Err(ConversionError::Other(format!("Unsupported font target: {t}"))),
                    }
                }
                e => Err(ConversionError::Other(format!("Unhandled font extension: {e}"))),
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
}
