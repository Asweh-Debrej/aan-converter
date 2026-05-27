#!/usr/bin/env node
/**
 * Generate placeholder app icons so `tauri dev` and `tauri build` work out of
 * the box. Overwrite these with branded artwork later (or run
 * `pnpm tauri icon path/to/source.png`).
 *
 * We synthesise a solid-colour square PNG via the deflated raw RGBA scanlines
 * approach so we don't need any image library at install time.
 */
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');
const ICONS_DIR = path.join(ROOT, 'src-tauri', 'icons');

const BRAND_RGBA = [37, 99, 235, 255]; // tailwind blue-600

function crc32() {
  const table = new Uint32Array(256);
  for (let i = 0; i < 256; i += 1) {
    let c = i;
    for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[i] = c >>> 0;
  }
  return (buf) => {
    let c = 0xffffffff;
    for (const b of buf) c = (table[(c ^ b) & 0xff] ^ (c >>> 8)) >>> 0;
    return (c ^ 0xffffffff) >>> 0;
  };
}
const crc = crc32();

function chunk(type, data) {
  const typeBuf = Buffer.from(type, 'ascii');
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const crcBuf = Buffer.alloc(4);
  crcBuf.writeUInt32BE(crc(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([len, typeBuf, data, crcBuf]);
}

function makePng(size) {
  const sig = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // colour type RGBA
  ihdr[10] = 0;
  ihdr[11] = 0;
  ihdr[12] = 0;

  const rows = [];
  for (let y = 0; y < size; y += 1) {
    const row = Buffer.alloc(1 + size * 4);
    row[0] = 0; // filter: none
    for (let x = 0; x < size; x += 1) {
      const o = 1 + x * 4;
      row[o] = BRAND_RGBA[0];
      row[o + 1] = BRAND_RGBA[1];
      row[o + 2] = BRAND_RGBA[2];
      row[o + 3] = BRAND_RGBA[3];
    }
    rows.push(row);
  }
  const idat = zlib.deflateSync(Buffer.concat(rows));
  return Buffer.concat([sig, chunk('IHDR', ihdr), chunk('IDAT', idat), chunk('IEND', Buffer.alloc(0))]);
}

function makeIco(pngBuffers) {
  // ICO with multiple embedded PNGs (Vista+).
  const count = pngBuffers.length;
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(count, 4);

  const entries = Buffer.alloc(16 * count);
  let offset = 6 + 16 * count;
  const sizes = [16, 32, 48];
  for (let i = 0; i < count; i += 1) {
    const sz = sizes[i] ?? 32;
    const png = pngBuffers[i];
    const o = 16 * i;
    entries[o] = sz >= 256 ? 0 : sz;
    entries[o + 1] = sz >= 256 ? 0 : sz;
    entries[o + 2] = 0;
    entries[o + 3] = 0;
    entries.writeUInt16LE(1, o + 4);
    entries.writeUInt16LE(32, o + 6);
    entries.writeUInt32LE(png.length, o + 8);
    entries.writeUInt32LE(offset, o + 12);
    offset += png.length;
  }
  return Buffer.concat([header, entries, ...pngBuffers]);
}

function makeIcns(png512) {
  // Minimal ICNS with one ic09 (512x512) entry. macOS accepts this.
  const type = Buffer.from('ic09', 'ascii');
  const entryLen = Buffer.alloc(4);
  entryLen.writeUInt32BE(png512.length + 8, 0);
  const entry = Buffer.concat([type, entryLen, png512]);
  const header = Buffer.from('icns', 'ascii');
  const totalLen = Buffer.alloc(4);
  totalLen.writeUInt32BE(entry.length + 8, 0);
  return Buffer.concat([header, totalLen, entry]);
}

function writeIf(p, data) {
  if (fs.existsSync(p)) {
    console.log('  skip (exists)', path.relative(ROOT, p));
    return;
  }
  fs.mkdirSync(path.dirname(p), { recursive: true });
  fs.writeFileSync(p, data);
  console.log('  wrote', path.relative(ROOT, p));
}

function main() {
  fs.mkdirSync(ICONS_DIR, { recursive: true });
  const p32 = makePng(32);
  const p128 = makePng(128);
  const p256 = makePng(256);
  const p512 = makePng(512);

  writeIf(path.join(ICONS_DIR, '32x32.png'), p32);
  writeIf(path.join(ICONS_DIR, '128x128.png'), p128);
  writeIf(path.join(ICONS_DIR, '128x128@2x.png'), p256);
  writeIf(path.join(ICONS_DIR, 'icon.png'), p512);
  writeIf(path.join(ICONS_DIR, 'icon.ico'), makeIco([makePng(16), p32, makePng(48)]));
  writeIf(path.join(ICONS_DIR, 'icon.icns'), makeIcns(p512));
  console.log('Placeholder icons ready. Replace via `pnpm tauri icon source.png` when branding is finalised.');
}

main();
