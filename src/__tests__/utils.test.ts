import { describe, expect, it } from 'vitest';

import { cn, formatBytes, formatDuration } from '../lib/utils';

describe('cn', () => {
  it('merges duplicate utility classes deterministically', () => {
    expect(cn('p-2', 'p-4')).toBe('p-4');
    expect(cn('hidden', null, undefined, ['block'])).toBe('block');
  });
});

describe('formatBytes', () => {
  it('returns em-dash for null and zero', () => {
    expect(formatBytes(null)).toBe('—');
    expect(formatBytes(0)).toBe('—');
  });
  it('formats common sizes', () => {
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(1024 * 1024 * 5)).toBe('5.0 MB');
  });
});

describe('formatDuration', () => {
  it('returns em-dash for null', () => {
    expect(formatDuration(null)).toBe('—');
  });
  it('formats seconds, minutes, and hours', () => {
    expect(formatDuration(900)).toBe('1s');
    expect(formatDuration(62_000)).toBe('1m 2s');
    expect(formatDuration(3_661_000)).toBe('1h 1m');
  });
});
