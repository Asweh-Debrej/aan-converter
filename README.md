# Aan Converter

> Privacy-first desktop converter. Drop a file, pick a preset, done. Nothing leaves your device.

[![Status](https://img.shields.io/badge/status-alpha-orange)]()
[![Tauri](https://img.shields.io/badge/tauri-2.1-blue)]()
[![License](https://img.shields.io/badge/license-Proprietary-lightgrey)](LICENSE)

Aan Converter is a fully-offline desktop app for converting images, video, audio, documents, PDFs, archives, fonts, and spreadsheets. Native image conversion (no external binaries) is built in; video/audio uses a bundled FFmpeg sidecar; documents use a bundled Pandoc sidecar.

## Highlights

- Fully offline: no telemetry, no uploads, no accounts.
- **Image**: native conversion with 27+ supported input formats including SVG rasterisation, JPEG XL, RAW camera files (CR2, NEF, ARW, DNG, and more), HEIC/HEIF, PSD, and classic rasters. 10 output formats: PNG, JPEG, WebP, AVIF, GIF, BMP, TIFF, ICO, ICNS, EPS.
- **Video and audio**: via bundled FFmpeg (GPL) with progress, ETA, and cancellation.
- **PDF**: render PDF pages to images (PNG/JPEG/WebP) or assemble images into a PDF, via pdfium.
- **Archives**: create or extract ZIP, TAR.GZ, TAR.ZST, TAR.BZ2, TAR.XZ with zip-slip protection. Multi-file staging mode lets you add any mix of files and folders before creating the archive.
- **Documents**: Markdown, HTML, DOCX, ODT, RST, EPUB, LaTeX, PDF, and more via bundled Pandoc. Friendly error messages when LaTeX is required but not installed.
- **Fonts**: convert TTF/OTF to WOFF1 and back (pure Rust, no binary dependencies).
- **Spreadsheets**: convert between XLSX, XLS, ODS, CSV, and TSV.
- 35+ built-in presets; create, edit, and delete unlimited custom presets from the UI. Presets are grouped by kind with collapsible sections. LaTeX-requiring presets are marked with a warning icon.
- Format hints in the drop zone tell you exactly what file types the selected preset accepts.
- Queue filter tabs (All / Active / Done / Failed), batch retry, and smart success stats.
- Desktop completion notifications (opt-in) and configurable parallel-job limit.
- Drop files anywhere in the window or pick from the OS dialog.
- Resumable history, atomic writes (no half-written files), restart-safe.
- Light, dark, and system theme.

## Quick start

```powershell
# Prerequisites: Node 20+, pnpm 9+, Rust stable, platform Tauri prerequisites
# (see docs/developer/setup.md).

pnpm install                    # also generates placeholder icons
pnpm fetch-binaries             # downloads FFmpeg + FFprobe for your platform
pnpm tauri:dev                  # run the app in development mode
```

To produce a bundle:

```powershell
pnpm tauri:build
```

Output bundles are in `src-tauri/target/release/bundle`.

## Documentation map

- User guide: [docs/user/getting-started.md](docs/user/getting-started.md)
- Architecture: [docs/architecture/overview.md](docs/architecture/overview.md)
- ADRs: [docs/architecture/adr](docs/architecture/adr)
- Developer setup: [docs/developer/setup.md](docs/developer/setup.md)
- Tauri command API: [docs/api/tauri-commands.md](docs/api/tauri-commands.md)
- Licensing notes (FFmpeg GPL): [docs/LICENSING.md](docs/LICENSING.md)
- Security policy: [SECURITY.md](SECURITY.md)
- Contributing: [CONTRIBUTING.md](CONTRIBUTING.md)
- Changelog: [CHANGELOG.md](CHANGELOG.md)

## Status

Alpha. APIs and presets may change.

## License

Source license: see [LICENSE](LICENSE). The bundled FFmpeg sidecar is GPL-licensed; see [docs/LICENSING.md](docs/LICENSING.md) for details and source-code availability requirements.
