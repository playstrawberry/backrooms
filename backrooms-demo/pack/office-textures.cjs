'use strict';
// Draws the three textures of reality (the office) from Level 0's own: the same pixels, the colours
// of an ordinary office. And the Manila Room's wallpaper from Level 0's yellow one, a pale
// brown-beige paper (Java only: it replaces birch planks' texture). Each source is an indexed PNG,
// so only its palette changes: every colour keeps its brightness against the texture's mean and
// takes the office's colour. The pattern (the wallpaper's stripes, the carpet's weave, the
// ceiling's tiles) stays. The same sources give the same bytes.
//
//   node office-textures.cjs        writes textures/block/office_*.png and broomsl0_manila.png beside
//                                   the sources
const fs = require('node:fs');
const path = require('node:path');

/// [source, written, the office's colour]
const TEXTURES = [
  ['broomsl0_wall', 'office_wall', [212, 205, 190]],
  ['broomsl0_floor', 'office_floor', [104, 113, 128]],
  ['broomsl0_ceiling', 'office_ceiling', [226, 226, 220]],
  ['broomsl0_wall', 'broomsl0_manila', [222, 200, 156]],
];
/// How much of each colour's difference from the mean brightness stays (1 = all).
const CONTRAST = 0.8;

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

/// The chunks of a PNG, in order.
function chunks(png) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  if (!png.subarray(0, 8).equals(sig)) throw Error('not a PNG');
  const out = [];
  for (let i = 8; i < png.length;) {
    const n = png.readUInt32BE(i);
    out.push({ type: png.toString('latin1', i + 4, i + 8), data: png.subarray(i + 8, i + 8 + n) });
    i += 12 + n;
  }
  return out;
}

function chunk(type, data) {
  const head = Buffer.alloc(8);
  head.writeUInt32BE(data.length, 0);
  head.write(type, 4, 'latin1');
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([head.subarray(4), data])), 0);
  return Buffer.concat([head, data, crc]);
}

const luma = ([r, g, b]) => 0.299 * r + 0.587 * g + 0.114 * b;

function recolour(png, colour) {
  const parts = chunks(png);
  const header = parts[0];
  if (header.type !== 'IHDR' || header.data[8] !== 8 || header.data[9] !== 3) throw Error('not an 8-bit indexed PNG');
  if (parts.some((c) => c.type === 'tRNS')) throw Error('a transparent palette is not expected');
  const plte = parts.find((c) => c.type === 'PLTE').data;
  const colours = [];
  for (let i = 0; i < plte.length; i += 3) colours.push([plte[i], plte[i + 1], plte[i + 2]]);
  const mean = colours.reduce((s, c) => s + luma(c), 0) / colours.length;
  const out = Buffer.alloc(plte.length);
  colours.forEach((c, i) => {
    const f = 1 + (luma(c) / mean - 1) * CONTRAST;
    colour.forEach((v, k) => { out[i * 3 + k] = Math.max(0, Math.min(255, Math.round(v * f))); });
  });
  const sig = png.subarray(0, 8);
  return Buffer.concat([sig, ...parts.map((c) => chunk(c.type, c.type === 'PLTE' ? out : c.data))]);
}

if (require.main === module) {
  const dir = path.join(__dirname, 'textures', 'block');
  for (const [from, to, colour] of TEXTURES) {
    const png = recolour(fs.readFileSync(path.join(dir, `${from}.png`)), colour);
    fs.writeFileSync(path.join(dir, `${to}.png`), png);
    console.log(`${to}.png ${png.length} bytes`);
  }
}

module.exports = { recolour, TEXTURES };
