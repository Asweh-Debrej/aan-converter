# ADR 003: FFmpeg as a GPL sidecar

- Status: Accepted
- Date: 2026-05-25

## Context

Video and audio conversion is mandatory. The only realistic engine is FFmpeg. Linking it as a Rust library (`ffmpeg-next`) couples our binary to FFmpeg's license, complicates cross-compilation, and forces every dev to have system libraries installed.

## Decision

Ship FFmpeg and FFprobe as external binaries (sidecars) loaded via `tauri-plugin-shell`. Downloaded per platform by `scripts/fetch-binaries.mjs`. Invoked via `Command::sidecar("ffmpeg")` with a strict argument vector.

## Rationale

- **License isolation**: We avoid linking GPL code into our binary; we redistribute FFmpeg unmodified under its existing license. See `docs/LICENSING.md`.
- **Portability**: Dev setup is one script. No system FFmpeg required.
- **Updateability**: We can ship a newer FFmpeg without rebuilding the app.
- **Sandboxing**: Tauri's shell scope restricts which sidecars and arguments are allowed.

## Trade-offs

- We must still comply with the GPL: bundle `NOTICE.md`, make source code available for the exact FFmpeg build we ship.
- Slightly slower first-run (download). Mitigated by caching in `src-tauri/binaries/`.
- Per-platform binaries inflate the installer by 30 to 80 MB. Acceptable.

## Alternatives considered

- **Link `ffmpeg-next`**: Rejected on license entanglement and build complexity.
- **Require users to install FFmpeg themselves**: Rejected; conflicts with "drop a file and it just works".
- **Pure-Rust audio/video**: Mature crates exist for a few codecs but not the full matrix users expect.
