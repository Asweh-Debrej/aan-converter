#!/usr/bin/env node
/**
 * Crawl markdown files under `/docs` and the repo root for broken local links
 * and missing files. Network-free.
 *
 * Exit code 1 if any broken links found.
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');

const SCAN_DIRS = ['docs', '.github'];
const ROOT_FILES = ['README.md', 'CONTRIBUTING.md', 'CHANGELOG.md', 'SECURITY.md'];

const LINK_RE = /\[[^\]]+\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g;
const HEADING_RE = /^#{1,6}\s+(.+?)\s*$/gm;

function listMarkdown() {
  const out = [];
  for (const f of ROOT_FILES) {
    const p = path.join(ROOT, f);
    if (fs.existsSync(p)) out.push(p);
  }
  for (const d of SCAN_DIRS) {
    const dir = path.join(ROOT, d);
    if (!fs.existsSync(dir)) continue;
    walk(dir, out);
  }
  return out;
}

function walk(dir, out) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full, out);
    else if (entry.isFile() && entry.name.endsWith('.md')) out.push(full);
  }
}

function slugify(heading) {
  return heading
    .toLowerCase()
    .replace(/[^\w\s-]/g, '')
    .trim()
    .replace(/\s+/g, '-');
}

function collectAnchors(text) {
  const set = new Set();
  let m;
  while ((m = HEADING_RE.exec(text))) set.add(slugify(m[1]));
  return set;
}

let broken = 0;
const files = listMarkdown();

for (const file of files) {
  const text = fs.readFileSync(file, 'utf8');
  const dir = path.dirname(file);
  let m;
  LINK_RE.lastIndex = 0;
  while ((m = LINK_RE.exec(text))) {
    const target = m[1];
    if (/^(https?:|mailto:|tel:|#)/.test(target)) continue;
    const [pathPart, anchor] = target.split('#');
    const resolved = path.resolve(dir, pathPart);
    if (!fs.existsSync(resolved)) {
      console.error(`BROKEN ${path.relative(ROOT, file)} -> ${target}`);
      broken += 1;
      continue;
    }
    if (anchor && resolved.endsWith('.md')) {
      const anchors = collectAnchors(fs.readFileSync(resolved, 'utf8'));
      if (!anchors.has(anchor.toLowerCase())) {
        console.error(`MISSING ANCHOR ${path.relative(ROOT, file)} -> ${target}`);
        broken += 1;
      }
    }
  }
}

if (broken === 0) {
  console.log(`OK: ${files.length} markdown file(s) checked, no broken links.`);
} else {
  console.error(`${broken} broken reference(s).`);
  process.exit(1);
}
