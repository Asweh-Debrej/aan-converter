# Developer setup

## Prerequisites

| Tool                | Version     | Notes                                                                                             |
| ------------------- | ----------- | ------------------------------------------------------------------------------------------------- |
| Node.js             | 20 LTS      | Use [`nvm`](https://github.com/nvm-sh/nvm) or [`fnm`](https://github.com/Schniz/fnm).             |
| pnpm                | 9.x         | `corepack enable && corepack prepare pnpm@9.12.3 --activate`                                       |
| Rust                | stable 1.77+ | Install via [rustup](https://rustup.rs).                                                          |
| Platform toolchain  | OS-specific | See [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for WebView2, Xcode, build-essentials, etc. |

### Windows extra notes

- Install the Visual Studio Build Tools workload "Desktop development with C++".
- WebView2 ships with Edge; install the [Evergreen runtime](https://developer.microsoft.com/microsoft-edge/webview2/) if you build on a stripped image.

### macOS extra notes

- `xcode-select --install`
- For Apple Silicon, install the Rust target: `rustup target add aarch64-apple-darwin`.

### Linux extra notes

Install `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `build-essential`, `pkg-config`.

## First-time install

```powershell
pnpm install                # installs JS deps and generates placeholder icons
pnpm fetch-binaries         # downloads FFmpeg + FFprobe sidecars for this OS/arch
```

`pnpm fetch-binaries` writes into `src-tauri/binaries/` and names files with the Rust target triple suffix that Tauri requires (for example `ffmpeg-x86_64-pc-windows-msvc.exe`).

## Run locally

```powershell
pnpm tauri:dev
```

Frontend HMR runs on `http://localhost:1420`; the Tauri shell connects to it automatically.

## Build a bundle

```powershell
pnpm tauri:build
```

Output is under `src-tauri/target/release/bundle/`. The bundler reads icons from `src-tauri/icons/` (the placeholder set is generated on `pnpm install`; replace with real branding before shipping).

## Useful scripts

| Script                  | Purpose                                                                |
| ----------------------- | ---------------------------------------------------------------------- |
| `pnpm dev`              | Vite dev server only (used by Tauri).                                  |
| `pnpm build`            | Vite production build (used by Tauri).                                 |
| `pnpm tauri:dev`        | Launch the desktop shell against the dev server.                       |
| `pnpm tauri:build`      | Produce installers.                                                    |
| `pnpm typecheck`        | `tsc --noEmit`.                                                        |
| `pnpm lint`             | ESLint over the frontend.                                              |
| `pnpm test`             | Vitest run.                                                            |
| `pnpm fetch-binaries`   | Download FFmpeg + FFprobe for this platform.                           |
| `pnpm generate-icons`   | Recreate placeholder icons.                                            |
| `pnpm docs:link-check`  | Validate markdown links across `/docs`, `/.github`, and root MDs.      |

## Replacing the placeholder icons

`pnpm tauri icon path/to/source.png` regenerates `src-tauri/icons/` from a 1024x1024 source PNG. Run this once you have branded artwork.

## Database

SQLite file is created on first launch under the OS-appropriate data dir (Windows: `%APPDATA%\id.aan.converter\state.db`). Migrations are embedded; no manual schema setup needed.

## Troubleshooting

- `sqlx::migrate!` fails at startup: delete the `state.db` (you'll lose history) or run pending migrations.
- `Error: sidecar 'ffmpeg' not found`: run `pnpm fetch-binaries`.
- Webview shows a blank screen on Windows: install / repair the [WebView2 runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
