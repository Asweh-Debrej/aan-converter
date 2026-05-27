# Sidecar binaries

This folder is populated at build time by `pnpm fetch-binaries`. It must never
contain committed binaries — they're large, platform-specific, and have their
own licenses to respect.

Expected layout after running the fetch script (Tauri 2 resolves the per-target
suffix automatically when `bundle.externalBin` references the base name):

```
binaries/
├── ffmpeg-x86_64-pc-windows-msvc.exe
├── ffprobe-x86_64-pc-windows-msvc.exe
├── ffmpeg-aarch64-apple-darwin
├── ffprobe-aarch64-apple-darwin
├── ffmpeg-x86_64-apple-darwin
├── ffprobe-x86_64-apple-darwin
├── ffmpeg-x86_64-unknown-linux-gnu
└── ffprobe-x86_64-unknown-linux-gnu
```

Sources:

- **Windows**: <https://github.com/BtbN/FFmpeg-Builds/releases> (GPL build)
- **macOS**: <https://evermeet.cx/ffmpeg/> (universal/static)
- **Linux**: <https://johnvansickle.com/ffmpeg/> (static, GPL)

License: FFmpeg is distributed under the GPL build configuration. The app
spawns it as a separate process and ships the FFmpeg source URL + license
notice in `docs/user/faq.md` to comply with redistribution requirements.
