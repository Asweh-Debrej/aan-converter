# Licensing notes

This document summarises the licensing obligations that affect distribution of Aan Converter.

## Project source

The source code in this repository is licensed under the terms in [LICENSE](../LICENSE).

## Bundled FFmpeg (GPL)

We ship FFmpeg / FFprobe as a Tauri sidecar so users get video and audio conversion offline. The builds we download (`scripts/fetch-binaries.mjs`) are linked against GPL-only components and are therefore distributed under the GNU General Public License v2.0 or later.

Implications:

1. The combined work *as distributed* (Aan Converter installer + FFmpeg sidecar) must be made available under GPL-compatible terms, or you must arrange for the FFmpeg binary to be installed separately by the user.
2. Source code corresponding to the FFmpeg build you ship must be made available to recipients. The upstream mirrors listed in `scripts/fetch-binaries.mjs` provide matching source tarballs. Mirror them or link to them in your release notes.
3. Include `NOTICE.md` in distributed bundles.

If you wish to ship under a non-GPL-compatible commercial license, replace the sidecar with an LGPL-only build (`--disable-gpl --disable-nonfree`) and remove encoders that require GPL components (`libx264`, `libx265`, etc.). At that point you must also remove any UI affordance that exposes those encoders.

## Rust crates

Generate a complete attribution list at release time with `cargo about` and ship the resulting HTML or text file alongside the installer.

## npm packages

Generate a complete attribution list with `pnpm dlx license-checker-rseidelsohn --production --csv` and ship the resulting file.

## Quick checklist for releases

- [ ] `NOTICE.md` bundled
- [ ] FFmpeg source tarballs available for the same version we ship
- [ ] `cargo about` output bundled
- [ ] npm license report bundled
- [ ] CHANGELOG mentions any third-party version bumps
