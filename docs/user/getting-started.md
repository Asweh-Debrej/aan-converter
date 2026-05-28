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
| ICNS (macOS app icon) | macOS application icon bundles |
| EPS (print-ready) | PostScript wrapper for print workflows |
| WebP thumbnail (256 px) | Small previews and thumbnails |
| RAW camera -> JPEG | Quick JPEG develop from CR2, NEF, ARW, DNG, CR3, PEF, SRW, and other RAW files |
| RAW camera -> TIFF | Archival TIFF develop from RAW files with metadata |
| HEIC/HEIF -> JPEG | Convert iPhone photos to a share-friendly format |
| HEIC/HEIF -> PNG | Lossless conversion from HEIC |
| SVG -> PNG (96 dpi) | Rasterise SVG files for screen use |
| SVG -> PNG (144 dpi) | Rasterise SVG at HiDPI / Retina resolution |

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

### Documents

| Preset | Use it for |
| ------ | ---------- |
| Markdown -> HTML | Standalone HTML page from a Markdown file |
| Markdown -> DOCX | Microsoft Word file from Markdown |
| DOCX -> Markdown | Extract editable text from a Word document |
| HTML -> Markdown | Convert web pages to plain Markdown |
| Markdown -> EPUB | Create a simple ebook from Markdown |
| Markdown -> PDF | PDF via LaTeX (requires a LaTeX installation) |
| Markdown -> RST | reStructuredText for Python docs |
| Markdown -> LaTeX | Raw .tex source from Markdown |
| Markdown -> Man page | Unix manual page |
| Document -> plain text | Strip formatting and extract text |
| DOCX -> HTML | Standalone web page from a Word document |
| HTML -> DOCX | Word file from a web page |
| RST -> HTML | HTML from reStructuredText |
| Markdown -> AsciiDoc | AsciiDoc format for technical documentation |

### PDF

| Preset | Use it for |
| ------ | ---------- |
| PDF -> PNG pages (150 dpi) | Render each page as a PNG image |
| PDF -> JPEG pages (150 dpi) | Render each page as a JPEG image |
| Images -> PDF (A4) | Merge images into an A4 PDF |
| Images -> PDF (Letter) | Merge images into a US Letter PDF |

### Archives

| Preset | Use it for |
| ------ | ---------- |
| Extract | Unpack any supported archive |
| ZIP (normal) | Create a standard ZIP with deflate compression |
| TAR.GZ | Compressed tarball |
| TAR.ZST | Fast-compress tarball (smaller, faster than GZ) |
| 7Z (normal) | 7-Zip archive (good compression, pure Rust) |
| RAR -> Extract | Extract RAR archives (requires 7-Zip installed) |

### Fonts

| Preset | Use it for |
| ------ | ---------- |
| Font -> WOFF1 | Legacy web font for older browsers |
| Font -> WOFF2 | Modern web font (smallest, best supported) |
| WOFF/WOFF2 -> TTF | Convert web font back to desktop TTF |
| Font -> EOT | Legacy IE web font (rarely needed) |

### Spreadsheets

| Preset | Use it for |
| ------ | ---------- |
| XLSX/ODS -> CSV | Export spreadsheet data as CSV |
| CSV -> XLSX | Create an Excel file from CSV |
| CSV -> TSV | Tab-separated from comma-separated |
| XLSX -> ODS | OpenDocument Spreadsheet (requires LibreOffice) |
| ODS -> XLSX | Excel file from ODS (requires LibreOffice) |

### Presentations

> Requires LibreOffice. Install from <https://www.libreoffice.org/download/>.

| Preset | Use it for |
| ------ | ---------- |
| PPTX -> PDF | Export slides as a PDF |
| PPTX -> ODP | Convert to OpenDocument Presentation |
| ODP -> PPTX | Convert to PowerPoint format |
| PPTX -> PNG slides | Export each slide as a PNG image |

### Ebooks

> Requires Calibre. Install from <https://calibre-ebook.com/download>.

| Preset | Use it for |
| ------ | ---------- |
| EPUB -> MOBI | Kindle-compatible ebook |
| MOBI -> EPUB | Universal ebook from Kindle format |
| EPUB -> PDF | Printable PDF from ebook |
| CBR/CBZ -> EPUB | Comic book to reflowable ebook |
| AZW/MOBI -> EPUB | Dedrm-free Kindle to EPUB |

### Vector graphics

> Requires Inkscape. Install from <https://inkscape.org/release/>.

| Preset | Use it for |
| ------ | ---------- |
| SVG -> PNG (96 dpi) | Raster from vector at screen resolution |
| SVG -> PNG (300 dpi) | High-resolution raster for print |
| SVG -> PDF | PDF from vector artwork |
| EPS -> SVG | Convert PostScript to editable SVG |

## Custom presets

Click the **+** button at the top of the preset list to create your own
preset. You can set all quality, size, and codec options. User presets
appear in the list alongside the built-ins and can be edited or deleted
(built-ins are protected).

## Supported input formats

**Images**: PNG, JPEG, BMP, GIF, TIFF, ICO, HDR, TGA, PNM variants, EXR,
WebP, AVIF, SVG, JPEG XL (JXL), PSD, and RAW camera files: CR2, CR3, NEF,
ARW, DNG, RAF, RW2, ORF, PEF, SRW, IIQ, FFF, 3FR, MRW, X3F, ERF, KDC, DCR,
K25, MEF, MOS, SR2, SRF, and RAW. HEIC and HEIF files are supported via the
FFmpeg sidecar.

**Video**: MP4, MOV, MKV, WebM, AVI, WMV, FLV, TS, 3GP, and more.

**Audio**: MP3, M4A, AAC, OGG, Opus, WAV, FLAC, WMA, APE, and more.

**Documents** (Pandoc): MD, HTML, DOCX, ODT, RST, TXT, LaTeX, and more.

**PDF**: Render pages to images, or assemble images into PDF.

**Archives**: ZIP, TAR.GZ, TAR.BZ2, TAR.XZ, TAR.ZST, 7Z (pure Rust).
RAR, LZH, CAB, ISO require 7-Zip to be installed.

**Fonts**: TTF, OTF, WOFF, WOFF2, EOT.

**Spreadsheets**: XLSX, XLSM, XLS, ODS, CSV, TSV.

**Presentations** (LibreOffice required): PPT, PPTX, PPTM, ODP, KEY, PPS,
PPSX, POTX, SDA.

**Ebooks** (Calibre required): EPUB, MOBI, AZW, AZW3, AZW4, FB2, LIT, CHM,
CBR, CBZ, PDB, HTMLZ, DJVU, TXT, HTML.

**Vector graphics** (Inkscape required): SVG, SVGZ, AI, EPS, EMF, WMF.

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
