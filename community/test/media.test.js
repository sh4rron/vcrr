import { test } from 'node:test';
import assert from 'node:assert/strict';
import { accept, sniff, sweep, MAX_BYTES } from '../src/media.js';

const png = Uint8Array.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0]);
const webp = Uint8Array.from([0x52, 0x49, 0x46, 0x46, 1, 2, 3, 4, 0x57, 0x45, 0x42, 0x50]);
const gz = Uint8Array.from([0x1f, 0x8b, 0x08, 0, 0]);
const mp4 = Uint8Array.from([0, 0, 0, 0x18, 0x66, 0x74, 0x79, 0x70, 0x6d, 0x70, 0x34, 0x32]);
const exe = Uint8Array.from([0x4d, 0x5a, 0x90, 0]);
const zip = Uint8Array.from([0x50, 0x4b, 0x03, 0x04]);

test('pictures, gifs and gzipped logs are known by their bytes', () => {
  assert.equal(sniff(png), 'png');
  assert.equal(sniff(webp), 'webp');
  assert.equal(sniff(Uint8Array.from([0x47, 0x49, 0x46, 0x38, 0x39, 0x61])), 'gif');
  assert.equal(sniff(Uint8Array.from([0xff, 0xd8, 0xff, 0xe0])), 'jpeg');
  assert.equal(sniff(gz), 'log');
});

test('videos, programs and archives are refused whatever their name', () => {
  for (const bytes of [mp4, exe, zip]) assert.deepEqual(accept(bytes), { ok: false, why: 'kind' });
});

test('too big and over the weekly share are refused', () => {
  const big = new Uint8Array(MAX_BYTES + 1);
  big.set(png);
  assert.equal(accept(big).why, 'too-big');
  assert.equal(accept(png, { usedThisWeek: 50 * 1024 * 1024 }).why, 'weekly-share');
  assert.deepEqual(accept(png), { ok: true, kind: 'png' });
});

test('expired files go, then the oldest while the store is over 80 percent', () => {
  const day = 86_400_000;
  const now = 100 * day;
  const files = [
    { id: 'old-log', kind: 'log', size: 1, at: now - 15 * day },
    { id: 'young-log', kind: 'log', size: 1, at: now - 13 * day },
    { id: 'a', kind: 'png', size: 40, at: now - 3 * day },
    { id: 'b', kind: 'png', size: 30, at: now - 2 * day },
    { id: 'c', kind: 'png', size: 20, at: now - 1 * day },
  ];
  assert.deepEqual(sweep(files, { now, quota: 1000 }), ['old-log']);
  // 91 of 100 left after the expired one: the oldest go until 60 or less.
  assert.deepEqual(sweep(files, { now, quota: 100 }).sort(), ['a', 'old-log', 'young-log']);
});
