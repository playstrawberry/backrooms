'use strict';
// Draws the lobby's watcher: a player skin of our own, 64 x 64, the wide model. A dark,
// faceless figure: every part of the body in near-black cloth, no face, no hands, no shoes, and
// nothing on the outer layer, so from far off in the dark it reads as something standing there and
// nothing more. A faint per-pixel grain keeps it from looking like a flat shape. Nothing is copied
// from any other skin: the colours and the grain are made here. The same script gives the same bytes.
//
//   node watcher-texture.cjs        writes textures/entity/watcher.png
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');

const SIZE = 64;
/// The inner layer of a 64 x 64 skin, as [x, y, width, height] boxes: each part's top and bottom,
/// then its four sides. The outer layer (hat, jacket, sleeves, trousers) stays empty.
const PARTS = {
  head: [[8, 0, 16, 8], [0, 8, 32, 8]],
  body: [[20, 16, 16, 4], [16, 20, 24, 12]],
  right_arm: [[44, 16, 8, 4], [40, 20, 16, 12]],
  right_leg: [[4, 16, 8, 4], [0, 20, 16, 12]],
  left_leg: [[20, 48, 8, 4], [16, 52, 16, 12]],
  left_arm: [[36, 48, 8, 4], [32, 52, 16, 12]],
};
/// Each part's colour: the head a shade darker than the cloth, so it reads as a hood.
const COLOURS = {
  head: [11, 11, 14],
  body: [17, 17, 21],
  right_arm: [15, 15, 19],
  right_leg: [14, 14, 18],
  left_leg: [14, 14, 18],
  left_arm: [15, 15, 19],
};
/// How far the grain moves a pixel's brightness, up or down.
const GRAIN = 3;

/// A fixed grain from a pixel's place (an integer hash), from -GRAIN to GRAIN.
function grain(x, y) {
  let h = (x * 73856093) ^ (y * 19349663);
  h = Math.imul(h ^ (h >>> 13), 0x5bd1e995);
  h ^= h >>> 15;
  return ((h >>> 0) % (2 * GRAIN + 1)) - GRAIN;
}

function pixels() {
  const rgba = Buffer.alloc(SIZE * SIZE * 4);
  for (const [part, boxes] of Object.entries(PARTS)) {
    for (const [bx, by, w, h] of boxes) {
      for (let y = by; y < by + h; y++) {
        for (let x = bx; x < bx + w; x++) {
          const at = (y * SIZE + x) * 4;
          const g = grain(x, y);
          COLOURS[part].forEach((v, k) => { rgba[at + k] = Math.max(0, Math.min(255, v + g)); });
          rgba[at + 3] = 255;
        }
      }
    }
  }
  return rgba;
}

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

/// An 8-bit RGBA PNG of the pixels, no filter, deflate at level 9.
function png(rgba) {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(SIZE, 0);
  header.writeUInt32BE(SIZE, 4);
  header[8] = 8; // bits per channel
  header[9] = 6; // RGBA
  const rows = Buffer.alloc(SIZE * (1 + SIZE * 4));
  for (let y = 0; y < SIZE; y++) rgba.copy(rows, y * (1 + SIZE * 4) + 1, y * SIZE * 4, (y + 1) * SIZE * 4);
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', header),
    chunk('IDAT', zlib.deflateSync(rows, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

if (require.main === module) {
  const dir = path.join(__dirname, 'textures', 'entity');
  fs.mkdirSync(dir, { recursive: true });
  const bytes = png(pixels());
  fs.writeFileSync(path.join(dir, 'watcher.png'), bytes);
  console.log(`watcher.png ${bytes.length} bytes`);
}

module.exports = { pixels, png, PARTS, SIZE };
