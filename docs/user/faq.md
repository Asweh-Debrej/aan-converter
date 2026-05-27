# FAQ

### Does Aan Converter upload my files?

No. The app never makes outbound network requests at runtime. All conversion happens on your computer.

### Why is the AVIF preset slow?

AVIF uses the `rav1e` encoder, which trades CPU for very small files. For everyday web use, the **WebP for web** preset is much faster with similar quality.

### Where is my converted file?

By default, next to the source file. You can set a global default output folder in **Settings**.

### Can I convert HEIC photos from my iPhone?

HEIC decoding is not enabled in the current build. Convert HEIC to JPEG in Photos first, or wait for a future release.

### Can I batch convert a whole folder?

Drop the folder onto the drop zone. Every supported file inside (recursively) becomes its own job.

### The app says "ffmpeg not found".

Run `pnpm fetch-binaries` if you're developing locally. Distributed builds include FFmpeg automatically.

### Will my EXIF (camera metadata) be preserved?

By default, EXIF is stripped for privacy. Future presets will allow keeping it.

### Why is there a "GPL" notice for FFmpeg?

The FFmpeg builds we ship include GPL components. We comply by bundling `NOTICE.md` and making the matching source available; see [docs/LICENSING.md](../LICENSING.md).
