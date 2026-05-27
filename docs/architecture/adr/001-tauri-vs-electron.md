# ADR 001: Tauri vs Electron

- Status: Accepted
- Date: 2026-05-25

## Context

Aan Converter is a desktop conversion tool that must be fully offline, ship in megabytes (not hundreds of megabytes), and run safely against arbitrary user files. We considered Electron, Tauri, and a native Qt or WinUI shell.

## Decision

Use Tauri 2 with a Rust backend and a webview frontend.

## Rationale

- **Bundle size**: A Tauri build is typically 5 to 15 MB versus 80 to 200 MB for Electron. Most of our weight is the FFmpeg sidecar, not the runtime.
- **Memory**: The platform webview (WebView2 / WKWebView) avoids shipping a second copy of Chromium.
- **Security model**: Capability files explicitly enumerate allowed APIs. Default is deny.
- **Rust ecosystem**: First-class crates for image processing (`image`, `ravif`, `oxipng`), async (`tokio`), and SQLite (`sqlx`).
- **Sidecar support**: Built-in helper for shipping FFmpeg via `tauri-plugin-shell`.
- **License compatibility**: Tauri is MIT/Apache-2.0, friendly to both proprietary and OSS distributions.

## Trade-offs

- Smaller ecosystem of off-the-shelf desktop UI components than Electron.
- Webview quirks differ between platforms (Edge vs WebKit). Mitigated by Tailwind + tested primitives.
- Rust compile times. Mitigated with `cargo check` in dev and `dev-profile` settings.

## Alternatives considered

- **Electron**: Rejected primarily on bundle size and security defaults.
- **Native (Qt/WinUI)**: Rejected because we lose web-stack productivity for the UI and have to write platform-specific glue for every OS.
