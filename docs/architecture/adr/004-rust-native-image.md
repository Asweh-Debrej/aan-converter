# ADR 004: Pure-Rust image pipeline

- Status: Accepted
- Date: 2026-05-25

## Context

Image conversion is the most common task. Calling FFmpeg for every PNG to WebP feels heavy, has worse codec coverage for AVIF (depends on the build), and forces a process spawn per file.

## Decision

Use pure-Rust crates for the image converter:

- `image` 0.25 for decoding and basic encoding (PNG, JPEG).
- `webp` 0.3 for WebP encoding.
- `ravif` 0.11 for AVIF encoding (libavif via `rav1e`, all Rust).
- `oxipng` 9.1 for PNG re-optimisation when `png_level >= 4`.
- `kamadak-exif` 0.6 for EXIF inspection (strip-by-default policy is enforced at the pipeline level).

## Rationale

- Zero external process; spawns no children.
- Cancellation is responsive: we check the token between decode, resize, and encode stages.
- Cross-platform with no system library prerequisites.
- Smaller per-file overhead than FFmpeg.

## Trade-offs

- We carry an extra ~6 MB of pure-Rust codec code in the binary. Worth it.
- AVIF encoding is CPU-heavy (`rav1e`); we run it in `spawn_blocking` and surface progress as a single 0->1 transition because there's no incremental callback.

## Alternatives considered

- **Route everything through FFmpeg**: Rejected. Slower, worse codec coverage on macOS / Linux builds.
- **`libvips` / `imagemagick`**: System dependency, packaging headaches, GPL/LGPL entanglement.
