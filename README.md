# Aan Converter

> Privacy-first desktop converter. Drop a file, pick a preset, done. Nothing leaves your device.

[![Status](https://img.shields.io/badge/status-alpha-orange)]()
[![Tauri](https://img.shields.io/badge/tauri-2.1-blue)]()
[![License](https://img.shields.io/badge/license-Proprietary-lightgrey)](LICENSE)

Aan Converter is a fully-offline desktop app for converting images, video, and audio. Native image conversion (no external binaries) is built in; video/audio uses a bundled FFmpeg sidecar.

## Highlights

- Fully offline: no telemetry, no uploads, no accounts.
- Native image conversion with 27 supported input formats including SVG rasterisation, JPEG XL, RAW camera files (CR2, NEF, ARW, DNG, and more), HEIC/HEIF, and classic rasters.
- 9 image output formats: PNG, JPEG, WebP, AVIF, GIF, BMP, TIFF, ICO.
- Video and audio via bundled FFmpeg (GPL) with progress, ETA, and cancellation.
- 21 built-in presets; create, edit, and delete unlimited custom presets from the UI.
- Queue filter tabs (All / Active / Done / Failed), batch retry, and compression ratio display.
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
