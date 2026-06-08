# NOTICE

Aan Converter incorporates and redistributes the following third-party software.

## Bundled binaries

### FFmpeg / FFprobe

- Upstream: https://ffmpeg.org
- License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
- Distribution: Bundled as a sidecar (see `src-tauri/binaries/`). Selected at build time by `scripts/fetch-binaries.mjs`.
- Source code availability: The corresponding source for the exact builds we ship is available from the upstream provider listed in `scripts/fetch-binaries.mjs` (`gyan.dev` on Windows, `evermeet.cx` on macOS, `johnvansickle.com` on Linux). Each provider mirrors the upstream FFmpeg source release tarballs.
- Distributing this product requires complying with the GPL. See `docs/LICENSING.md`.

## Rust crates

The Rust backend depends on numerous open-source crates. Generate a complete attribution list with `cargo about` (or equivalent) before distribution:

```powershell
cargo install cargo-about
cargo about generate about.hbs > THIRD_PARTY.html
```

Notable categories: `tauri`, `tauri-plugin-*` (MIT/Apache-2.0), `image` (MIT/Apache-2.0), `webp`, `ravif` (BSD-3-Clause / MIT), `oxipng` (MIT), `kamadak-exif` (BSD-2-Clause), `tokio` (MIT), `sqlx` (MIT/Apache-2.0), `pdf-extract` (MIT).

## JavaScript packages

The frontend depends on numerous open-source npm packages. Generate the inventory with:

```powershell
pnpm dlx license-checker-rseidelsohn --production --csv > THIRD_PARTY_JS.csv
```

Notable: `react` (MIT), `@tanstack/react-router` (MIT), `tailwindcss` (MIT), `zustand` (MIT), `sonner` (MIT), `zod` (MIT), `lucide-react` (ISC), shadcn/ui primitives via `@radix-ui/*` (MIT).
