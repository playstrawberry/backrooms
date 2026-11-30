'use strict';
// Level 37's tiles, 32 x 32.
//   broomsl37_floor, broomsl37_wall, broomsl37_ceiling
//     the three tiles of the original game, as the level first wore them (they look
//     better than the white ones drawn for the rework). They are files, not drawn here; this script
//     reads the wall's.
//   broomsl37_porthole  the Long Hall's portholes: the wall's own tile with a round dark window
//     in a rim, drawn here over the wall's file
// broomsl37_dark_floor (the bottom of murky water) stays as it is.
// Every pixel is computed here from the wall's file, so the same script gives the same bytes.
//
//   node level37-textures.cjs        writes the porthole into textures/block/
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');

const SIZE = 32;
const DIR = path.join(__dirname, 'textures', 'block');

// ---- PNG, 8-bit RGB ----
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
function encode(px) {
  const raw = Buffer.alloc((SIZE * 3 + 1) * SIZE);
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      for (let k = 0; k < 3; k++) {
        raw[y * (SIZE * 3 + 1) + 1 + x * 3 + k] = Math.max(0, Math.min(255, Math.round(px[y * SIZE + x][k])));
      }
    }
  }
  const head = Buffer.alloc(13);
  head.writeUInt32BE(SIZE, 0);
  head.writeUInt32BE(SIZE, 4);
  head.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', head),
    chunk('IDAT', zlib.deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

// ---- PNG, read: 8-bit RGB, not interlaced (what the three tiles are) ----
function decode(bytes) {
  let at = 8;
  const idat = [];
  let width = 0;
  while (at < bytes.length) {
    const length = bytes.readUInt32BE(at);
    const type = bytes.toString('latin1', at + 4, at + 8);
    const data = bytes.subarray(at + 8, at + 8 + length);
    if (type === 'IHDR') {
      width = data.readUInt32BE(0);
      const [depth, colour, , , interlace] = data.subarray(8, 13);
      if (width !== SIZE || data.readUInt32BE(4) !== SIZE || depth !== 8 || colour !== 2 || interlace !== 0) {
        throw new Error('the tile is not 32 x 32, 8-bit RGB');
      }
    } else if (type === 'IDAT') idat.push(data);
    at += 12 + length;
  }
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const stride = width * 3;
  const out = Buffer.alloc(stride * SIZE);
  const paeth = (a, b, c) => {
    const p = a + b - c;
    const [pa, pb, pc] = [Math.abs(p - a), Math.abs(p - b), Math.abs(p - c)];
    return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
  };
  for (let y = 0; y < SIZE; y++) {
    const filter = raw[y * (stride + 1)];
    for (let i = 0; i < stride; i++) {
      const x = raw[y * (stride + 1) + 1 + i];
      const a = i >= 3 ? out[y * stride + i - 3] : 0;
      const b = y > 0 ? out[(y - 1) * stride + i] : 0;
      const c = i >= 3 && y > 0 ? out[(y - 1) * stride + i - 3] : 0;
      const add = [0, a, b, (a + b) >> 1, paeth(a, b, c)][filter];
      out[y * stride + i] = (x + add) & 0xff;
    }
  }
  return Array.from({ length: SIZE * SIZE }, (_, i) => [out[i * 3], out[i * 3 + 1], out[i * 3 + 2]]);
}

// ---- drawing ----
/// A number in 0..1 from a pixel and a seed, the same every run.
function rnd(x, y, seed) {
  let h = (Math.imul(x + 1, 374761393) + Math.imul(y + 1, 668265263) + Math.imul(seed + 1, 1442695041)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h ^= h >>> 16;
  return (h >>> 0) / 4294967295;
}
const canvas = (fn) => Array.from({ length: SIZE * SIZE }, (_, i) => fn(i % SIZE, Math.floor(i / SIZE)));
/// A grey with a little grain, the same on all three channels, then its tint.
const tone = (v, x, y, seed, by, tint) => {
  const g = v + (rnd(x, y, seed) * 2 - 1) * by;
  return [g + tint[0], g + tint[1], g + tint[2]];
};

/// The wall's tile, from its file.
const wall = () => decode(fs.readFileSync(path.join(DIR, 'broomsl37_wall.png')));

/// A porthole of the Long Hall (the rework): the wall's tile with a round window
/// set into its middle, a rim of pale steel three pixels wide round a dark glass with nothing
/// behind it and a thin glint in its upper left. The rim takes a little of the tile's aqua.
function porthole() {
  const tiles = wall();
  return canvas((x, y) => {
    const [dx, dy] = [x - 15.5, y - 15.5];
    const d = Math.sqrt(dx * dx + dy * dy);
    if (d > 13) return tiles[y * SIZE + x];
    // The rim: lit from the upper left, a dark line where it meets the tile and the glass.
    if (d > 9.5) {
      const lit = -(dx + dy) / d;
      const line = d > 12.2 || d < 10.3 ? -34 : 0;
      return tone(170 + lit * 22 + line, x, y, 41, 2.5, [-10, 6, 6]);
    }
    // The glass: nearly black, a shade lighter towards its lower right, the glint an arc.
    const glint = d > 6.4 && d < 7.6 && dx < -1 && dy < -1 ? 46 : 0;
    return tone(14 + (dx + dy) * 0.35 + glint, x, y, 42, 2, [0, 5, 9]);
  });
}

/// [written file, its picture]
const TEXTURES = [['broomsl37_porthole', porthole]];

if (require.main === module) {
  for (const [name, draw] of TEXTURES) {
    const png = encode(draw());
    fs.writeFileSync(path.join(DIR, `${name}.png`), png);
    console.log(`${name}.png ${png.length} bytes`);
  }
}

module.exports = { TEXTURES, encode };
