#!/usr/bin/env node
/**
 * Download and stage the FFmpeg / FFprobe sidecar binaries for the current
 * platform into `src-tauri/binaries/` with the Tauri target-triple suffix.
 *
 * Sources (all GPL-licensed, statically linked):
 *   Windows: https://github.com/BtbN/FFmpeg-Builds/releases
 *   macOS:   https://evermeet.cx/ffmpeg/
 *   Linux:   https://johnvansickle.com/ffmpeg/
 *
 * Naming convention follows Tauri sidecar resolution:
 *   binaries/ffmpeg-<target-triple>[.exe]
 *   binaries/ffprobe-<target-triple>[.exe]
 *
 * Idempotent: re-running is a no-op when the destination already exists,
 * unless `--force` is passed.
 *
 * NOTE: FFmpeg ships under GPL. See docs/LICENSING.md.
 */
import { execSync } from 'node:child_process';
import { createWriteStream, existsSync, mkdirSync, readdirSync, statSync } from 'node:fs';
import { chmod, mkdir, rename, rm } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { pipeline } from 'node:stream/promises';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');
const BIN_DIR = path.join(ROOT, 'src-tauri', 'binaries');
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

async function main() {
  ensureDir(BIN_DIR);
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
      console.log('  All binaries already present, skipping (--force to redownload).');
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

  await rm(tmp, { recursive: true, force: true });
  console.log('Done.');
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
