//! Spreadsheet converter: XLSX / XLSM / XLS / ODS ↔ CSV ↔ TSV.
//!
//! ## Read support (via calamine)
//! - XLSX (Office Open XML)
//! - XLSM (Excel macro-enabled workbook — macros are stripped on conversion)
//! - XLS (legacy Excel binary)
//! - ODS (OpenDocument Spreadsheet)
//! - CSV / TSV
//!
//! ## Write support
//! - XLSX (via rust_xlsxwriter)
//! - ODS (via LibreOffice `soffice --headless`, if installed)
//! - CSV / TSV (via csv crate)
//!
//! Only the first sheet is converted for multi-sheet workbooks.
//!
//! ### ODS write requirement
//! Writing ODS requires LibreOffice to be installed on the host machine.
//! Download it from <https://www.libreoffice.org/download/>.

use std::path::Path;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::converters::{
    ext_lower, ConversionError, ConversionOutput, Converter, JobKind, JobSpec,
};
use crate::converters::progress::ProgressSink;

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpreadsheetPresetConfig {
    /// Target format: "xlsx", "ods", "csv", "tsv".
    #[serde(default = "default_target")]
    pub target_format: String,
    /// Column delimiter for CSV/TSV output.  Defaults to "," for csv, "\t" for tsv.
    #[serde(default)]
    pub delimiter: Option<String>,
    /// Whether the input has a header row (used for display only currently).
    #[serde(default = "default_true")]
    pub has_header: bool,
}

fn default_target() -> String { "csv".into() }
fn default_true() -> bool { true }

impl Default for SpreadsheetPresetConfig {
    fn default() -> Self {
        Self {
            target_format: default_target(),
            delimiter: None,
            has_header: true,
        }
    }
}

// ---------------------------------------------------------------------------
// Converter
// ---------------------------------------------------------------------------

pub struct SpreadsheetConverter;

impl SpreadsheetConverter {
    pub fn new() -> Self { Self }
}

const SPREADSHEET_IN: &[&str] = &["xlsx", "xlsm", "xls", "ods", "csv", "tsv"];

#[async_trait]
impl Converter for SpreadsheetConverter {
    fn id(&self) -> &'static str { "spreadsheet" }

    fn supports(&self, spec: &JobSpec) -> bool {
        if spec.kind != JobKind::Spreadsheet { return false; }
        let ext = ext_lower(&spec.input_path).unwrap_or_default();
        SPREADSHEET_IN.contains(&ext.as_str())
    }

    async fn convert(
        &self,
        spec: JobSpec,
        sink: ProgressSink,
        _cancel: CancellationToken,
    ) -> Result<ConversionOutput, ConversionError> {
        let cfg: SpreadsheetPresetConfig =
            serde_json::from_value(spec.preset_config.clone()).unwrap_or_default();

        sink.send(0.1, Some("Reading spreadsheet…".to_string()), None);

        let input_path = spec.input_path.clone();
        let output_path = spec.output_path.clone();
        let target = cfg.target_format.clone();
        let delim = cfg.delimiter.clone();

        let result = tokio::task::spawn_blocking(move || {
            convert_spreadsheet(&input_path, &output_path, &target, delim.as_deref())
        })
        .await
        .map_err(|e| ConversionError::Other(format!("Spreadsheet task panicked: {e}")))?;

        let (bytes_in, bytes_out) = result?;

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
// Core conversion logic (blocking)
// ---------------------------------------------------------------------------

/// Read any supported input into a `Vec<Vec<String>>` (rows of cells).
fn read_spreadsheet(input: &Path) -> Result<Vec<Vec<String>>, ConversionError> {
    let ext = ext_lower(input).unwrap_or_default();
    match ext.as_str() {
        "csv" => read_delimited(input, b','),
        "tsv" => read_delimited(input, b'\t'),
        _ => read_calamine(input),
    }
}

fn read_delimited(input: &Path, delim: u8) -> Result<Vec<Vec<String>>, ConversionError> {
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delim)
        .has_headers(false)
        .from_path(input)
        .map_err(|e| ConversionError::Other(format!("CSV open: {e}")))?;

    let mut rows = Vec::new();
    for result in rdr.records() {
        let record = result.map_err(|e| ConversionError::Other(format!("CSV read: {e}")))?;
        rows.push(record.iter().map(|f| f.to_string()).collect());
    }
    Ok(rows)
}

fn read_calamine(input: &Path) -> Result<Vec<Vec<String>>, ConversionError> {
    use calamine::{open_workbook_auto, Data, Reader};

    let mut wb = open_workbook_auto(input)
        .map_err(|e| ConversionError::Other(format!("Could not open spreadsheet: {e}")))?;

    let sheet_names = wb.sheet_names().to_vec();
    let first_sheet = sheet_names
        .first()
        .ok_or_else(|| ConversionError::Other("Spreadsheet has no sheets".into()))?
        .clone();

    let range = wb
        .worksheet_range(&first_sheet)
        .map_err(|e| ConversionError::Other(format!("Could not read sheet '{first_sheet}': {e}")))?;

    let mut rows = Vec::new();
    for row in range.rows() {
        let cells: Vec<String> = row.iter().map(|cell| match cell {
            Data::Empty => String::new(),
            Data::String(s) => s.clone(),
            Data::Float(f) => {
                // Avoid unnecessary decimal places for whole numbers.
                if f.fract() == 0.0 && f.abs() < 1e15 {
                    format!("{}", *f as i64)
                } else {
                    f.to_string()
                }
            }
            Data::Int(i) => i.to_string(),
            Data::Bool(b) => b.to_string(),
            Data::DateTime(d) => d.to_string(),
            Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
            Data::Error(e) => format!("#ERR({e:?})"),
        }).collect();
        rows.push(cells);
    }
    Ok(rows)
}

fn write_xlsx(rows: &[Vec<String>], _output: &Path) -> Result<Vec<u8>, ConversionError> {
    use rust_xlsxwriter::Workbook;

    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();

    for (r, row) in rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            // Try numeric first for clean output.
            if let Ok(n) = cell.parse::<f64>() {
                ws.write_number(r as u32, c as u16, n)
                    .map_err(|e| ConversionError::Other(format!("xlsx write number: {e}")))?;
            } else {
                ws.write_string(r as u32, c as u16, cell)
                    .map_err(|e| ConversionError::Other(format!("xlsx write string: {e}")))?;
            }
        }
    }

    wb.save_to_buffer()
        .map_err(|e| ConversionError::Other(format!("xlsx save: {e}")))
}

fn write_delimited(rows: &[Vec<String>], _output: &Path, delim: u8) -> Result<Vec<u8>, ConversionError> {
    let mut wtr = csv::WriterBuilder::new()
        .delimiter(delim)
        .from_writer(Vec::new());

    for row in rows {
        wtr.write_record(row)
            .map_err(|e| ConversionError::Other(format!("CSV write: {e}")))?;
    }

    wtr.flush()
        .map_err(|e| ConversionError::Other(format!("CSV flush: {e}")))?;
    wtr.into_inner()
        .map_err(|e| ConversionError::Other(format!("CSV into_inner: {e}")))
}

/// Write rows to ODS by first creating a temp XLSX, then converting with LibreOffice.
fn write_ods_via_libreoffice(
    rows: &[Vec<String>],
    _input: &Path,
    output: &Path,
) -> Result<u64, ConversionError> {
    let soffice = crate::util::system_tools::find_system_tool("soffice", &[
        r"C:\Program Files\LibreOffice\program",
        r"C:\Program Files (x86)\LibreOffice\program",
        "/Applications/LibreOffice.app/Contents/MacOS",
        "/usr/bin",
        "/usr/local/bin",
        "/opt/libreoffice/program",
        "/opt/homebrew/bin",
    ]).ok_or_else(|| ConversionError::Other(
        "LibreOffice is required to write ODS files. \
         Install it from https://www.libreoffice.org/download/ \
         and make sure `soffice` is in your PATH.".into()
    ))?;

    // Write an intermediate XLSX into a temp dir.
    let tmpdir = tempfile::tempdir()
        .map_err(|e| ConversionError::Other(format!("tmpdir: {e}")))?;
    let tmp_xlsx = tmpdir.path().join("__spread.xlsx");
    let xlsx_bytes = write_xlsx(rows, &tmp_xlsx)?;
    std::fs::write(&tmp_xlsx, &xlsx_bytes)
        .map_err(|e| ConversionError::Other(format!("write temp xlsx: {e}")))?;

    // Convert XLSX → ODS via LibreOffice.
    let status = std::process::Command::new(&soffice)
        .args([
            "--headless",
            "--convert-to", "ods",
            "--outdir", &tmpdir.path().to_string_lossy(),
            &tmp_xlsx.to_string_lossy(),
        ])
        .status()
        .map_err(|e| ConversionError::Other(format!("LibreOffice launch failed: {e}")))?;

    if !status.success() {
        return Err(ConversionError::Other(format!(
            "LibreOffice exited with code {} while writing ODS.",
            status.code().unwrap_or(-1)
        )));
    }

    let tmp_ods = tmpdir.path().join("__spread.ods");
    if !tmp_ods.exists() {
        return Err(ConversionError::Other(
            "LibreOffice did not produce an ODS file.".into()
        ));
    }

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(&tmp_ods, output)
        .map_err(|e| ConversionError::Other(format!("Move ODS: {e}")))?;

    output.metadata().map(|m| m.len())
        .map_err(|e| ConversionError::Other(format!("stat ODS: {e}")))
}

fn convert_spreadsheet(
    input: &Path,
    output: &Path,
    target: &str,
    custom_delim: Option<&str>,
) -> Result<(u64, u64), ConversionError> {
    let bytes_in = input.metadata().map(|m| m.len()).unwrap_or(0);
    let rows = read_spreadsheet(input)?;

    if target == "ods" {
        // ODS write requires LibreOffice as a helper.
        let bytes_out = write_ods_via_libreoffice(&rows, input, output)?;
        return Ok((bytes_in, bytes_out));
    }

    let out_bytes: Vec<u8> = match target {
        "xlsx" => write_xlsx(&rows, output)?,
        "tsv" => {
            let delim = custom_delim.map(|s| s.as_bytes()[0]).unwrap_or(b'\t');
            write_delimited(&rows, output, delim)?
        }
        _ /* "csv" */ => {
            let delim = custom_delim.map(|s| s.as_bytes()[0]).unwrap_or(b',');
            write_delimited(&rows, output, delim)?
        }
    };

    let bytes_out = out_bytes.len() as u64;
    // atomic_write needs async; use std here since we're already in spawn_blocking.
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(output, &out_bytes)?;
    Ok((bytes_in, bytes_out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use tempfile::TempDir;

    fn make_csv(tmp: &TempDir, content: &str) -> PathBuf {
        let p = tmp.path().join("test.csv");
        std::fs::write(&p, content).unwrap();
        p
    }

    #[test]
    fn csv_to_xlsx_roundtrip() {
        let tmp = TempDir::new().unwrap();
        let csv = make_csv(&tmp, "name,age\nAlice,30\nBob,25\n");
        let out = tmp.path().join("out.xlsx");
        let (_, bytes_out) = convert_spreadsheet(&csv, &out, "xlsx", None).unwrap();
        assert!(bytes_out > 0);
        assert!(out.exists());
    }

    #[test]
    fn csv_to_tsv_roundtrip() {
        let tmp = TempDir::new().unwrap();
        let csv = make_csv(&tmp, "a,b,c\n1,2,3\n");
        let out = tmp.path().join("out.tsv");
        convert_spreadsheet(&csv, &out, "tsv", None).unwrap();
        let content = std::fs::read_to_string(&out).unwrap();
        assert!(content.contains('\t'));
        assert!(content.contains('1'));
    }

    #[test]
    fn empty_csv_produces_empty_xlsx() {
        let tmp = TempDir::new().unwrap();
        let csv = make_csv(&tmp, "");
        let out = tmp.path().join("out.xlsx");
        let result = convert_spreadsheet(&csv, &out, "xlsx", None);
        assert!(result.is_ok());
    }
}
