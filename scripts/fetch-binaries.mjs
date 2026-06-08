#!/usr/bin/env node
/**
 * Download and stage the sidecar binaries for the current platform into
 * `src-tauri/binaries/` and pdfium shared libraries into
 * `src-tauri/resources/` with Tauri target-triple suffixes.
 *
 * Binaries managed:
 *   - FFmpeg / FFprobe (GPL sidecar)    → src-tauri/binaries/
 *   - Pandoc (GPL sidecar)              → src-tauri/binaries/
 *   - pdfium shared library             → src-tauri/resources/
 *
 * Idempotent: re-running is a no-op when the destination already exists,
 * unless `--force` is passed.
 *
 * License notes (see docs/LICENSING.md):
 *   - FFmpeg ships under GPL.
 *   - Pandoc ships under GPL-2+.
 *   - pdfium (bblanchon/pdfium-binaries) ships under BSD-3-Clause.
 */
import { execSync } from 'node:child_process';
import { createWriteStream, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { chmod, mkdir, rename, rm } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { pipeline } from 'node:stream/promises';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');
const BIN_DIR = path.join(ROOT, 'src-tauri', 'binaries');
const RES_DIR = path.join(ROOT, 'src-tauri', 'resources');
const FORCE = process.argv.includes('--force');

function tauriTargetTriple() {
  // Match what Tauri appends. Resolve via `rustc -vV` to avoid drift.
  try {
    const out = execSync('rustc -vV', { encoding: 'utf8' });
    const line = out.split('\n').find((l) => l.startsWith('host:'));
    if (!line) throw new Error('rustc -vV missing host line');
    return line.replace('host:', '').trim();
  } catch (err) {
    console.error('Failed to detect target triple. Is Rust installed?');
    throw err;
  }
}

const PLATFORMS = {
  'x86_64-pc-windows-msvc': {
    url: 'https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip',
    archive: 'zip',
    members: { ffmpeg: '*/bin/ffmpeg.exe', ffprobe: '*/bin/ffprobe.exe' },
    ext: '.exe',
  },
  'aarch64-apple-darwin': {
    // evermeet provides separate zips for ffmpeg + ffprobe
    multiple: [
      { tool: 'ffmpeg', url: 'https://evermeet.cx/ffmpeg/getrelease/zip', archive: 'zip', member: 'ffmpeg' },
      { tool: 'ffprobe', url: 'https://evermeet.cx/ffmpeg/getrelease/ffprobe/zip', archive: 'zip', member: 'ffprobe' },
    ],
    ext: '',
  },
  'x86_64-apple-darwin': {
    multiple: [
      { tool: 'ffmpeg', url: 'https://evermeet.cx/ffmpeg/getrelease/zip', archive: 'zip', member: 'ffmpeg' },
      { tool: 'ffprobe', url: 'https://evermeet.cx/ffmpeg/getrelease/ffprobe/zip', archive: 'zip', member: 'ffprobe' },
    ],
    ext: '',
  },
  'x86_64-unknown-linux-gnu': {
    url: 'https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-amd64-static.tar.xz',
    archive: 'tar.xz',
    members: { ffmpeg: '*/ffmpeg', ffprobe: '*/ffprobe' },
    ext: '',
  },
  'aarch64-unknown-linux-gnu': {
    url: 'https://johnvansickle.com/ffmpeg/releases/ffmpeg-release-arm64-static.tar.xz',
    archive: 'tar.xz',
    members: { ffmpeg: '*/ffmpeg', ffprobe: '*/ffprobe' },
    ext: '',
  },
};

/** Platform-specific Pandoc asset names on GitHub releases.
 *  Pandoc 3.x changed the zip layout: pandoc(.exe) is now directly inside the
 *  versioned directory (e.g. pandoc-3.9.0.2/pandoc.exe) with no bin/ sub-dir.
 */
const PANDOC_ASSETS = {
  'x86_64-pc-windows-msvc': { asset: 'windows-x86_64.zip', member: '*/pandoc.exe', ext: '.exe' },
  'x86_64-apple-darwin':    { asset: 'x86_64-macOS.zip',   member: '*/pandoc',     ext: '' },
  'aarch64-apple-darwin':   { asset: 'arm64-macOS.zip',     member: '*/pandoc',     ext: '' },
  'x86_64-unknown-linux-gnu':   { asset: 'linux-amd64.tar.gz', member: '*/pandoc', ext: '' },
  'aarch64-unknown-linux-gnu':  { asset: 'linux-arm64.tar.gz', member: '*/pandoc', ext: '' },
};

/** Platform-specific pdfium asset names from bblanchon/pdfium-binaries.
 *
 * Windows layout (chromium/7869+): the runtime DLL is under `bin/` and the
 * MSVC import library (.lib) is under `lib/`.  Older releases used `lib/` for
 * the DLL as well — keep this comment to explain the asymmetry.
 */
const PDFIUM_ASSETS = {
  'x86_64-pc-windows-msvc': { asset: 'pdfium-win-x64.tgz',      lib: 'bin/pdfium.dll',        dest: 'pdfium.dll' },
  'x86_64-apple-darwin':    { asset: 'pdfium-mac-x64.tgz',      lib: 'lib/libpdfium.dylib',    dest: 'libpdfium.dylib' },
  'aarch64-apple-darwin':   { asset: 'pdfium-mac-arm64.tgz',    lib: 'lib/libpdfium.dylib',    dest: 'libpdfium.dylib' },
  'x86_64-unknown-linux-gnu':  { asset: 'pdfium-linux-x64.tgz', lib: 'lib/libpdfium.so',       dest: 'libpdfium.so' },
  'aarch64-unknown-linux-gnu': { asset: 'pdfium-linux-arm64.tgz', lib: 'lib/libpdfium.so',     dest: 'libpdfium.so' },
};

async function download(url, destFile) {
  console.log('  Downloading', url);
  const res = await fetch(url, { redirect: 'follow' });
  if (!res.ok || !res.body) {
    throw new Error(`HTTP ${res.status} for ${url}`);
  }
  await pipeline(res.body, createWriteStream(destFile));
}

function ensureDir(p) {
  if (!existsSync(p)) mkdirSync(p, { recursive: true });
}

async function extract(archivePath, type, targetDir) {
  ensureDir(targetDir);
  if (type === 'zip') {
    if (os.platform() === 'win32') {
      execSync(
        `powershell -NoProfile -Command "Expand-Archive -LiteralPath '${archivePath}' -DestinationPath '${targetDir}' -Force"`,
        { stdio: 'inherit' }
      );
    } else {
      execSync(`unzip -o "${archivePath}" -d "${targetDir}"`, { stdio: 'inherit' });
    }
  } else if (type === 'tar.xz') {
    execSync(`tar -xJf "${archivePath}" -C "${targetDir}"`, { stdio: 'inherit' });
  } else if (type === 'tar.gz' || type === 'tgz') {
    execSync(`tar -xzf "${archivePath}" -C "${targetDir}"`, { stdio: 'inherit' });
  } else {
    throw new Error(`Unknown archive type: ${type}`);
  }
}

function findExtracted(rootDir, glob) {
  // Supports:
  //   name            -> rootDir/name
  //   sub/name        -> rootDir/sub/name (literal)
  //   */name          -> rootDir/<any>/name
  //   */sub/name      -> rootDir/<any>/sub/name  (BtbN Windows layout)
  const parts = glob.split('/');
  if (parts[0] !== '*') {
    // Literal path.
    const candidate = path.join(rootDir, ...parts);
    if (existsSync(candidate)) return candidate;
  } else {
    // Wildcard first segment: try each direct child of rootDir.
    const rest = parts.slice(1);
    for (const child of readdirSync(rootDir)) {
      const candidate = path.join(rootDir, child, ...rest);
      if (existsSync(candidate)) return candidate;
    }
  }
  throw new Error(`Could not locate ${glob} under ${rootDir}`);
}

async function placeBinary(srcPath, finalPath) {
  ensureDir(path.dirname(finalPath));
  await rename(srcPath, finalPath);
  if (os.platform() !== 'win32') {
    await chmod(finalPath, 0o755);
  }
  console.log('  Placed', path.relative(ROOT, finalPath), `(${(statSync(finalPath).size / 1e6).toFixed(1)} MB)`);
}

/** Fetch the latest GitHub release tag for a given repo (owner/name). */
async function latestGitHubTag(repo) {
  const res = await fetch(`https://api.github.com/repos/${repo}/releases/latest`, {
    headers: { 'User-Agent': 'aan-converter fetch-binaries' },
  });
  if (!res.ok) throw new Error(`GitHub API ${res.status} for ${repo}`);
  const data = await res.json();
  return data.tag_name;
}

async function fetchPandoc(triple, tmp) {
  const spec = PANDOC_ASSETS[triple];
  if (!spec) {
    console.warn(`  Pandoc: no prebuilt binary for ${triple} — skipping.`);
    return;
  }

  const dest = path.join(BIN_DIR, `pandoc-${triple}${spec.ext}`);
  if (existsSync(dest) && !FORCE) {
    console.log(`  ${path.basename(dest)} already present, skipping (--force to redownload).`);
    return;
  }

  console.log('\nFetching Pandoc …');
  const tag = await latestGitHubTag('jgm/pandoc');
  // Tag is like "3.1.11" (no "v" prefix for pandoc)
  const ver = tag.startsWith('v') ? tag.slice(1) : tag;
  const archiveExt = spec.asset.endsWith('.tar.gz') ? 'tar.gz' : 'zip';
  const url = `https://github.com/jgm/pandoc/releases/download/${tag}/pandoc-${ver}-${spec.asset}`;

  const arch = path.join(tmp, `pandoc.${archiveExt}`);
  await download(url, arch);
  const extractDir = path.join(tmp, 'pandoc-extracted');
  await extract(arch, archiveExt, extractDir);
  const src = findExtracted(extractDir, spec.member);
  await placeBinary(src, dest);
}

async function fetchPdfium(triple, tmp) {
  const spec = PDFIUM_ASSETS[triple];
  if (!spec) {
    console.warn(`  pdfium: no prebuilt binary for ${triple} — skipping.`);
    return;
  }

  const dest = path.join(RES_DIR, spec.dest);
  if (existsSync(dest) && !FORCE) {
    console.log(`  ${spec.dest} already present, skipping (--force to redownload).`);
    return;
  }

  console.log('\nFetching pdfium …');
  const tag = await latestGitHubTag('bblanchon/pdfium-binaries');
  // Tag is like "chromium%2F7055" — percent-encode it for the download URL.
  const url = `https://github.com/bblanchon/pdfium-binaries/releases/download/${tag}/${spec.asset}`;

  const arch = path.join(tmp, `pdfium.tgz`);
  await download(url, arch);
  const extractDir = path.join(tmp, 'pdfium-extracted');
  await extract(arch, 'tgz', extractDir);
  const src = path.join(extractDir, ...spec.lib.split('/'));
  if (!existsSync(src)) {
    throw new Error(`pdfium library not found at ${src} after extraction.`);
  }
  ensureDir(path.dirname(dest));
  await rename(src, dest);
  console.log('  Placed', path.relative(ROOT, dest), `(${(statSync(dest).size / 1e6).toFixed(1)} MB)`);

  // Register the pdfium library in tauri.conf.json resources so it is bundled
  // with the application. Resources is kept empty until pdfium is fetched.
  const tauriConfPath = path.join(ROOT, 'src-tauri', 'tauri.conf.json');
  const conf = JSON.parse(readFileSync(tauriConfPath, 'utf8'));
  const resEntry = `resources/${spec.dest}`;
  if (!conf.bundle.resources.includes(resEntry)) {
    conf.bundle.resources.push(resEntry);
    writeFileSync(tauriConfPath, JSON.stringify(conf, null, 2) + '\n', 'utf8');
    console.log(`  Updated tauri.conf.json: added ${resEntry} to resources.`);
  }
}

async function main() {
  ensureDir(BIN_DIR);
  ensureDir(RES_DIR);
  const triple = tauriTargetTriple();
  console.log(`Target triple: ${triple}`);

  const spec = PLATFORMS[triple];
  if (!spec) {
    console.error(`Unsupported triple: ${triple}. Add it to PLATFORMS or download manually.`);
    process.exit(2);
  }

  const tmp = path.join(BIN_DIR, '.tmp');
  await rm(tmp, { recursive: true, force: true });
  await mkdir(tmp, { recursive: true });

  const skipIfPresent = (name) => {
    const target = path.join(BIN_DIR, `${name}-${triple}${spec.ext}`);
    if (existsSync(target) && !FORCE) {
      console.log(`  ${path.basename(target)} already present, skipping (--force to redownload).`);
      return true;
    }
    return false;
  };

  // FFmpeg
  console.log('\nFetching FFmpeg …');
  if (spec.multiple) {
    for (const item of spec.multiple) {
      if (skipIfPresent(item.tool)) continue;
      const arch = path.join(tmp, `${item.tool}.${item.archive}`);
      await download(item.url, arch);
      await extract(arch, item.archive, tmp);
      const src = findExtracted(tmp, item.member);
      const final = path.join(BIN_DIR, `${item.tool}-${triple}${spec.ext}`);
      await placeBinary(src, final);
    }
  } else {
    const allPresent =
      !FORCE &&
      Object.keys(spec.members).every((k) => existsSync(path.join(BIN_DIR, `${k}-${triple}${spec.ext}`)));
    if (allPresent) {
      console.log('  All FFmpeg binaries already present, skipping (--force to redownload).');
    } else {
      const arch = path.join(tmp, `pkg.${spec.archive}`);
      await download(spec.url, arch);
      await extract(arch, spec.archive, tmp);
      for (const [tool, member] of Object.entries(spec.members)) {
        const src = findExtracted(tmp, member);
        const final = path.join(BIN_DIR, `${tool}-${triple}${spec.ext}`);
        await placeBinary(src, final);
      }
    }
  }

  // Pandoc
  await fetchPandoc(triple, tmp);

  // pdfium (optional: PDF rendering support)
  await fetchPdfium(triple, tmp);

  await rm(tmp, { recursive: true, force: true });
  console.log('\nDone.');
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
