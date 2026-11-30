'use strict';
// Helpers for tiles drawn as photographed material (Level 188's look; Level 4's
// carpet): smooth noise that wraps at the tile's edges, fine grain of one or two pixels, and a PNG
// writer that filters each row (a smooth surface then costs few bytes).
//
// A tile is `size` x `size` pixels, an array of [r, g, b] row by row. Every pixel is computed, so the same
// script gives the same bytes.
const zlib = require('node:zlib');

/// A number in 0..1 from a pixel and a seed, the same every run.
function rnd(x, y, seed) {
  let h = (Math.imul(x + 1, 374761393) + Math.imul(y + 1, 668265263) + Math.imul(seed + 1, 1442695041)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h ^= h >>> 16;
  return (h >>> 0) / 4294967295;
}
const wrap = (v, n) => ((v % n) + n) % n;
const ease = (t) => t * t * (3 - 2 * t);

/// Smooth noise in -0.5..0.5 on a lattice of `cells` x `cells` over a tile of `size`, wrapping at its
/// edges, so that a wall of the tile shows no seam.
function smooth(x, y, cells, seed, size) {
  const [fx, fy] = [(x * cells) / size, (y * cells) / size];
  const [ix, iy] = [Math.floor(fx), Math.floor(fy)];
  const [tx, ty] = [ease(fx - ix), ease(fy - iy)];
  const at = (i, j) => rnd(wrap(i, cells), wrap(j, cells), seed);
  const top = at(ix, iy) * (1 - tx) + at(ix + 1, iy) * tx;
  const bottom = at(ix, iy + 1) * (1 - tx) + at(ix + 1, iy + 1) * tx;
  return top * (1 - ty) + bottom * ty - 0.5;
}

/// Broad, soft variation over the whole tile: -0.5..0.5 roughly, the coarse octaves strongest.
const broad = (x, y, seed, size) =>
  smooth(x, y, 2, seed, size) * 0.55 + smooth(x, y, 4, seed + 1, size) * 0.3 + smooth(x, y, 8, seed + 2, size) * 0.15;

/// Grain: one pixel's noise and a softer one of two pixels, -1..1 roughly, centred.
const grain = (x, y, seed, size) =>
  (rnd(x, y, seed) + rnd(x, y, seed + 1) - 1) * 0.7 + smooth(x, y, size / 2, seed + 2, size) * 0.6;

const canvas = (size, fn) => Array.from({ length: size * size }, (_, i) => fn(i % size, Math.floor(i / size)));
/// A colour times a brightness factor.
const times = (rgb, k) => [rgb[0] * k, rgb[1] * k, rgb[2] * k];
const mix = (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

// ---- PNG, 8-bit RGB, each row filtered with the filter that leaves the smallest sum ----
const CRC = new Uint32Array(256).map((_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
function crc32(bytes) {
  let c = 0xffffffff;
  for (const b of bytes) c = CRC[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const head = Buffer.alloc(8);
  head.writeUInt32BE(data.length, 0);
  head.write(type, 4, 'latin1');
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])), 0);
  return Buffer.concat([head, data, crc]);
}
function paeth(a, b, c) {
  const p = a + b - c;
  const [pa, pb, pc] = [Math.abs(p - a), Math.abs(p - b), Math.abs(p - c)];
  return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
}
function encode(px, size) {
  const stride = size * 3;
  const rows = [];
  for (let y = 0; y < size; y++) {
    const row = Buffer.alloc(stride);
    for (let x = 0; x < size; x++) {
      for (let k = 0; k < 3; k++) row[x * 3 + k] = Math.max(0, Math.min(255, Math.round(px[y * size + x][k])));
    }
    rows.push(row);
  }
  const raw = [];
  for (let y = 0; y < size; y++) {
    const [row, up] = [rows[y], y > 0 ? rows[y - 1] : Buffer.alloc(stride)];
    let best = null;
    for (let f = 0; f < 5; f++) {
      const out = Buffer.alloc(stride + 1);
      out[0] = f;
      let sum = 0;
      for (let i = 0; i < stride; i++) {
        const [a, b, c] = [i >= 3 ? row[i - 3] : 0, up[i], i >= 3 ? up[i - 3] : 0];
        const pred = [0, a, b, (a + b) >> 1, paeth(a, b, c)][f];
        const v = (row[i] - pred) & 0xff;
        out[i + 1] = v;
        sum += v < 128 ? v : 256 - v;
      }
      if (!best || sum < best.sum) best = { out, sum };
    }
    raw.push(best.out);
  }
  const head = Buffer.alloc(13);
  head.writeUInt32BE(size, 0);
  head.writeUInt32BE(size, 4);
  head.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', head),
    chunk('IDAT', zlib.deflateSync(Buffer.concat(raw), { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/// A PNG with an alpha channel: `null` pixels are clear (their colour `under`, black unless given; a block drawn
/// solid shows that colour there), the rest opaque. Rows unfiltered.
function encodeAlpha(px, size, under = [0, 0, 0]) {
  const raw = Buffer.alloc(size * (size * 4 + 1));
  for (let y = 0; y < size; y++) {
    raw[y * (size * 4 + 1)] = 0;
    for (let x = 0; x < size; x++) {
      const p = px[y * size + x];
      const o = y * (size * 4 + 1) + 1 + x * 4;
      const c = p ?? under;
      for (let k = 0; k < 3; k++) raw[o + k] = Math.max(0, Math.min(255, Math.round(c[k])));
      raw[o + 3] = p ? 255 : 0;
    }
  }
  const head = Buffer.alloc(13);
  head.writeUInt32BE(size, 0);
  head.writeUInt32BE(size, 4);
  head.set([8, 6, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', head),
    chunk('IDAT', zlib.deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

module.exports = { rnd, wrap, smooth, broad, grain, canvas, times, mix, encode, encodeAlpha };
