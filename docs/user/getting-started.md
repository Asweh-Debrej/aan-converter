# Getting started

Welcome. Aan Converter runs entirely on your computer; nothing is uploaded.

## Convert your first file

1. Launch the app.
2. Pick a preset on the left (for example, **WebP for web** under Images).
3. Drag one or more files onto the drop area, or click **Browse files**.
4. Watch progress in the queue on the right. Each running job shows its
   current step and ETA; completed jobs show final sizes and a compression
   ratio.
5. Click the folder icon on a finished job to open the output folder, or
   click the external-link icon to open the file directly.

## Where output files go

By default, converted files are saved next to the source file with a new
extension. If a file with the same name already exists, a numbered suffix
is appended (`name (2).webp`).

To always save to a single folder, open **Settings** and set a
**Default output folder**.

## Built-in presets

### Image

| Preset | Use it for |
| ------ | ---------- |
| WebP for web | Smaller images for websites and chat apps |
| JPEG for sharing | Wide-compatibility shareable photos |
| PNG (lossless, optimised) | Screenshots and graphics with transparency |
| AVIF (archival quality) | Smallest size for archives; modern viewers |
| GIF (web, 800 px wide) | Short animated graphics for the web |
| BMP (legacy compatibility) | Legacy applications that require uncompressed bitmaps |
| TIFF (archival, with metadata) | Archival masters with EXIF metadata preserved |
| ICO (app icon, 256 px) | Windows application icons |
| WebP thumbnail (256 px) | Small previews and thumbnails |
| RAW camera -> JPEG | Quick JPEG develop from CR2, NEF, ARW, DNG, and other RAW files |
| RAW camera -> TIFF | Archival TIFF develop from RAW files with metadata |
| HEIC/HEIF -> JPEG | Convert iPhone photos to a share-friendly format |
| HEIC/HEIF -> PNG | Lossless conversion from HEIC |
| SVG -> PNG (96 dpi) | Rasterise SVG files for screen use |
| SVG -> PNG (144 dpi) | Rasterise SVG at HiDPI / Retina resolution |
| JPEG XL -> WebP | Convert modern JXL files to broadly-supported WebP |

### Video

| Preset | Use it for |
| ------ | ---------- |
| MP4 (H.264, 1080p) | Phone-friendly video, broad compatibility |
| WebM (VP9) | Smaller video for web sharing |

### Audio

| Preset | Use it for |
| ------ | ---------- |
| MP3 192 kbps | Universally compatible audio |
| Opus 128 kbps | Small, modern audio for podcasts and chat |

## Custom presets

Click the **+** button at the top of the preset list to create your own
preset. You can set all quality, size, and codec options. User presets
appear in the list alongside the built-ins and can be edited or deleted
(built-ins are protected).

## Supported input formats

**Images**: PNG, JPEG, BMP, GIF, TIFF, ICO, HDR, TGA, PNM variants, EXR,
WebP, AVIF, SVG, JPEG XL (JXL), and RAW camera files (CR2, NEF, ARW, DNG,
RAF, RW2, ORF, RAW). HEIC and HEIF files are also supported via the FFmpeg
sidecar.

**Video**: MP4, MOV, MKV, WebM, AVI, WMV, FLV, TS, 3GP, and more.

**Audio**: MP3, M4A, AAC, OGG, Opus, WAV, FLAC, WMA, APE, FLAC, and more.

## Cancelling and retrying

- Click **Cancel** to stop a running job. Any partial output is removed.
- If a job fails, click **Retry** to run it again with the same preset.
- Use **Retry failed** in the jobs header to restart all failed jobs at once.

## Queue filters

Use the **All / Active / Done / Failed** tabs above the job list to focus on
a subset of jobs.

## Settings

- **Default output folder**: override where converted files are saved.
- **Parallel jobs**: maximum conversions running simultaneously (takes effect
  on the next app launch).
- **Completion notifications**: desktop notification when a batch finishes.
- **FFmpeg sidecar**: verify the bundled FFmpeg binary is present.

## Privacy

- No accounts, no telemetry, no network calls at runtime.
- Files never leave your machine.
- Source files are never modified; we always write a new file.

## Need help?

See [installation.md](installation.md) and [faq.md](faq.md).
