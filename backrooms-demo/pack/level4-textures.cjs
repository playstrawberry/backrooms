'use strict';
// Draws Level 4's own textures (the office), 32 x 32 like its carpet and wall:
//   broomsl4_ceiling       the ceiling tile, a plain one (the lamp is a block of its own now)
//   broomsl4_light         the ceiling's light panel (Java only: pearlescent froglight's end)
//   broomsl4_wall_trim     the wall's lowest row: the wall with a black skirting board
//   broomsl4_window        a window painted black from inside, in its metal frame
//   broomsl4_exit_dark     an exit sign that is off: the running figure and the door, no word
//   broomsl4_exit_lit      the same sign lit
//   broomsl4_vending_top   a vending machine's upper half
//   broomsl4_vending_bottom   and its lower half
//   broomsl4_blinds        the hall's blinds, let down
//   broomsl4_note          a note of the survey's camp: the wall with a sheet pinned to it
//   broomsl4_light_off     the light panel switched off: the hall's fittings (Java only:
//                          polished diorite)
// Every pixel is computed here (the trim reads the wall's own file for the rows above the board), so
// the same script gives the same bytes.
//
//   node level4-textures.cjs        writes the files into textures/block/
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');

const SIZE = 32;
const DIR = path.join(__dirname, 'textures', 'block');
/// The wall's own picture as it was drawn: the trim and the note are laid on it. The wall's
/// texture in `textures/block/` is drawn from it again by `textures-from-sheets.cjs`.
const WALL = path.join(__dirname, 'sources', 'broomsl4_wall.png');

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
/// The rows of an 8-bit RGB PNG without interlacing (the wall's file).
function decodeRgb(png) {
  const idat = [];
  let kind = -1;
  for (let i = 8; i < png.length;) {
    const n = png.readUInt32BE(i);
    const type = png.toString('latin1', i + 4, i + 8);
    if (type === 'IHDR') kind = png[i + 8 + 9];
    if (type === 'IDAT') idat.push(png.subarray(i + 8, i + 8 + n));
    i += 12 + n;
  }
  if (kind !== 2) throw Error('an 8-bit RGB PNG is expected');
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const stride = SIZE * 3;
  const rows = Buffer.alloc(stride * SIZE);
  const paeth = (a, b, c) => {
    const p = a + b - c;
    const pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
    return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
  };
  for (let y = 0; y < SIZE; y++) {
    const f = raw[y * (stride + 1)];
    for (let i = 0; i < stride; i++) {
      const a = i >= 3 ? rows[y * stride + i - 3] : 0;
      const b = y > 0 ? rows[(y - 1) * stride + i] : 0;
      const c = y > 0 && i >= 3 ? rows[(y - 1) * stride + i - 3] : 0;
      rows[y * stride + i] = (raw[y * (stride + 1) + 1 + i] + [0, a, b, (a + b) >> 1, paeth(a, b, c)][f]) & 255;
    }
  }
  const px = [];
  for (let i = 0; i < SIZE * SIZE; i++) px.push([rows[i * 3], rows[i * 3 + 1], rows[i * 3 + 2]]);
  return px;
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
/// A colour with a little grain: each channel moves by at most `by`.
const grain = (c, x, y, seed, by) => c.map((v, k) => v + (rnd(x, y, seed + k) * 2 - 1) * by);
const mix = (a, b, t) => a.map((v, k) => v + (b[k] - v) * t);
const set = (px, x, y, c) => {
  if (x >= 0 && x < SIZE && y >= 0 && y < SIZE) px[y * SIZE + x] = c;
};
function rect(px, x0, y0, x1, y1, c) {
  for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) set(px, x, y, typeof c === 'function' ? c(x, y) : c);
}
/// A line of round dots of radius `r` from one point to another.
function stroke(px, [x0, y0], [x1, y1], r, c) {
  const steps = Math.ceil(Math.hypot(x1 - x0, y1 - y0) * 2) || 1;
  for (let s = 0; s <= steps; s++) disc(px, x0 + ((x1 - x0) * s) / steps, y0 + ((y1 - y0) * s) / steps, r, c);
}
function disc(px, cx, cy, r, c) {
  for (let y = Math.floor(cy - r); y <= Math.ceil(cy + r); y++) {
    for (let x = Math.floor(cx - r); x <= Math.ceil(cx + r); x++) {
      if (Math.hypot(x - cx, y - cy) <= r) set(px, x, y, c);
    }
  }
}

const GRID = [112, 113, 106];
const TILE = [154, 154, 144];

/// The ceiling: four tiles in their grid, as the old texture had them, with pinholes and no lamp.
function ceiling() {
  const px = canvas((x, y) => {
    if (x % 16 === 0 || y % 16 === 0 || x === 31 || y === 31) return grain(GRID, x, y, 11, 2);
    return grain(TILE, x, y, 12, 5);
  });
  for (let n = 0; n < 34; n++) {
    const x = 1 + Math.floor(rnd(n, 1, 13) * 30), y = 1 + Math.floor(rnd(n, 2, 13) * 30);
    if (x % 16 === 0 || y % 16 === 0 || x === 31 || y === 31) continue;
    set(px, x, y, grain([126, 126, 117], x, y, 14, 3));
  }
  return px;
}

/// The light: a white diffuser of small prisms in the ceiling's grid, two tubes behind it.
function light() {
  return canvas((x, y) => {
    if (x === 0 || y === 0 || x === 31 || y === 31) return grain(GRID, x, y, 21, 2);
    if (x === 1 || y === 1 || x === 30 || y === 30) return [196, 197, 188];
    const tube = Math.min(Math.abs(x - 10), Math.abs(x - 21));
    const glow = Math.max(0, 1 - tube / 7);
    let c = mix([232, 234, 224], [255, 255, 248], glow);
    if (x % 4 === 1 || y % 4 === 1) c = c.map((v) => v - 9);
    return grain(c, x, y, 22, 1.5);
  });
}

/// The wall's lowest row: the wall's own pixels and a black skirting board under them.
function trim() {
  const wall = decodeRgb(fs.readFileSync(WALL));
  return canvas((x, y) => {
    if (y < 22) return wall[y * SIZE + x];
    if (y === 22) return mix(wall[y * SIZE + x], [40, 40, 40], 0.45);
    if (y === 23) return grain([70, 70, 72], x, y, 31, 3);
    if (y === 31) return grain([14, 14, 15], x, y, 32, 1);
    return grain([30, 30, 32], x, y, 33, 2.5);
  });
}

/// A window pane painted black from the inside: brush marks, a few scratches, the frame smeared.
function window() {
  const frame = [146, 149, 146];
  const px = canvas((x, y) => {
    const edge = Math.min(x, y, 31 - x, 31 - y);
    if (edge < 2) return grain(edge === 0 ? [118, 121, 118] : frame, x, y, 41, 3);
    if (edge === 2) return grain([58, 60, 60], x, y, 42, 2);
    const brush = (rnd(x >> 1, 0, 43) - 0.5) * 9 + (rnd(x, y >> 3, 44) - 0.5) * 5;
    return grain([21 + brush, 22 + brush, 26 + brush], x, y, 45, 2);
  });
  // Scratches: thin places where the paint lets a little grey through.
  for (const [x, y, n] of [[8, 9, 6], [19, 14, 8], [11, 22, 5], [23, 6, 4]]) {
    for (let k = 0; k < n; k++) set(px, x + k, y + (k >> 1), [52 + k * 2, 56 + k * 2, 62 + k * 2]);
  }
  // Paint over the frame's inner edge.
  for (const [x, y] of [[5, 2], [6, 2], [14, 29], [15, 29], [16, 29], [2, 20], [29, 11], [29, 12], [24, 2]]) {
    set(px, x, y, [24, 25, 28]);
  }
  return px;
}

/// An exit sign: a running figure and the door he runs to, no word. `lit` is the sign switched on.
function exitSign(lit) {
  const housing = [34, 37, 35];
  const ground = lit ? [30, 186, 82] : [17, 42, 27];
  const figure = lit ? [246, 255, 246] : [84, 106, 90];
  const px = canvas((x, y) => {
    const edge = Math.min(x, y, 31 - x, 31 - y);
    if (edge < 2) return grain(housing, x, y, 51, 2);
    // A lit sign is brightest in its middle.
    const glow = lit ? 1 - Math.hypot(x - 15.5, y - 15.5) / 34 : 1;
    return grain(ground.map((v) => v * (0.72 + 0.28 * glow)), x, y, 52, lit ? 3 : 2);
  });
  // The door: an open doorway at the right.
  rect(px, 22, 6, 28, 27, figure);
  rect(px, 24, 8, 28, 27, (x, y) => mix(px[y * SIZE + x], ground, 0.82));
  // The figure, running to the right.
  disc(px, 12.5, 7.5, 2.4, figure);
  stroke(px, [13, 11], [10.5, 18], 1.5, figure); // body
  stroke(px, [13.5, 11.5], [17.5, 13.5], 0.9, figure); // front arm
  stroke(px, [17.5, 13.5], [20, 11.5], 0.9, figure);
  stroke(px, [12, 11.5], [8, 13], 0.9, figure); // back arm
  stroke(px, [8, 13], [6.5, 16], 0.9, figure);
  stroke(px, [10.5, 18], [15, 20.5], 1.1, figure); // front leg
  stroke(px, [15, 20.5], [14.5, 26], 1.1, figure);
  stroke(px, [10.5, 18], [8, 22.5], 1.1, figure); // back leg
  stroke(px, [8, 22.5], [4, 24], 1.1, figure);
  return px;
}

const BODY = [44, 49, 60];
const CANS = [[188, 52, 46], [222, 142, 44], [62, 158, 84], [64, 112, 198], [220, 200, 76], [200, 200, 204]];
function shelf(px, y, row) {
  rect(px, 4, y, 21, y, [96, 100, 106]);
  for (let n = 0; n < 6; n++) {
    const c = CANS[(n + row * 2) % CANS.length];
    rect(px, 4 + n * 3, y - 5, 5 + n * 3, y - 1, (x, yy) => (yy === y - 5 ? mix(c, [255, 255, 255], 0.35) : x % 3 === 2 ? mix(c, [0, 0, 0], 0.25) : c));
  }
}
/// The machine's body with its glass, shared by both halves.
function machine(seed) {
  const px = canvas((x, y) => {
    if (x === 0 || x === 31) return grain([28, 31, 38], x, y, seed, 2);
    return grain(BODY, x, y, seed + 1, 2.5);
  });
  return px;
}
function vendingTop() {
  const px = machine(61);
  rect(px, 1, 0, 30, 1, (x, y) => grain([78, 84, 98], x, y, 63, 2)); // the top's edge
  rect(px, 3, 3, 22, 31, [58, 62, 70]); // the glass's frame
  rect(px, 4, 4, 21, 31, (x, y) => grain([15, 19, 25], x, y, 64, 1.5));
  shelf(px, 11, 0);
  shelf(px, 20, 1);
  shelf(px, 29, 2);
  // The panel at the right: a small display, the keys, the coin slot.
  rect(px, 25, 5, 29, 7, [22, 60, 44]);
  for (let ky = 0; ky < 4; ky++) for (let kx = 0; kx < 2; kx++) rect(px, 25 + kx * 3, 10 + ky * 3, 26 + kx * 3, 11 + ky * 3, [150, 154, 160]);
  rect(px, 26, 24, 28, 24, [12, 12, 14]);
  rect(px, 25, 27, 29, 29, [70, 74, 84]);
  // A streak of light down the glass.
  for (let y = 5; y < 31; y++) set(px, 19 - (y >> 3), y, mix(px[y * SIZE + 19 - (y >> 3)], [200, 210, 220], 0.18));
  return px;
}
function vendingBottom() {
  const px = machine(71);
  rect(px, 3, 0, 22, 10, [58, 62, 70]);
  rect(px, 4, 0, 21, 9, (x, y) => grain([15, 19, 25], x, y, 74, 1.5));
  shelf(px, 7, 3);
  // The coin return and the lock at the right.
  rect(px, 25, 3, 29, 6, [70, 74, 84]);
  rect(px, 26, 4, 28, 5, [12, 12, 14]);
  disc(px, 27, 12, 1.2, [150, 154, 160]);
  // The tray the bottle falls into, its flap shut.
  rect(px, 4, 16, 21, 26, [26, 29, 36]);
  rect(px, 5, 17, 20, 25, (x, y) => grain([10, 11, 13], x, y, 75, 1));
  rect(px, 5, 17, 20, 17, [84, 90, 102]);
  rect(px, 9, 21, 16, 21, [40, 44, 52]);
  // The feet and the shadow under the body.
  rect(px, 0, 29, 31, 29, [24, 26, 32]);
  rect(px, 0, 30, 31, 31, (x, y) => (x < 5 || x > 26 ? [20, 21, 24] : [8, 8, 9]));
  return px;
}

/// Blinds let down: pale slats one under the other and two cords.
function blinds() {
  const slat = [[232, 229, 216], [214, 211, 198], [190, 187, 175], [128, 126, 118]];
  return canvas((x, y) => {
    let c = slat[y % 4];
    if (x === 7 || x === 24) c = y % 4 === 3 ? [96, 94, 88] : mix(c, [120, 118, 110], 0.55);
    return grain(c, x, y, 81, 2);
  });
}

/// A note of the camp: the wall's own pixels, and on them a sheet of lined paper hanging straight
/// down from its pin, a few lines of scribble that read as handwriting and say nothing, a fold at a
/// corner, its shadow and a red pin at the top. (It once leaned a pixel every 12 rows.)
function note() {
  const wall = decodeRgb(fs.readFileSync(WALL));
  const px = canvas((x, y) => wall[y * SIZE + x]);
  // The sheet: 18 wide and 23 high, its top-left at (7, 5), straight.
  const inSheet = (x, y) => y >= 5 && y <= 27 && x >= 7 && x <= 24;
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      if (!inSheet(x, y) && inSheet(x - 1, y - 1)) set(px, x, y, mix(wall[y * SIZE + x], [40, 38, 34], 0.35));
    }
  }
  for (let y = 5; y <= 27; y++) {
    for (let x = 7; x <= 24; x++) {
      let c = grain([226, 221, 200], x, y, 91, 3);
      if ((y - 9) % 3 === 0 && y >= 9 && y <= 26) c = mix(c, [168, 182, 196], 0.35);
      set(px, x, y, c);
    }
  }
  // The fold at the lower right corner.
  for (let k = 0; k < 4; k++) {
    for (let j = 0; j <= k; j++) {
      const x = 24 - 3 + k, y = 27 - j;
      set(px, x, y, j === k ? [176, 170, 150] : wall[y * SIZE + x]);
    }
  }
  // The scribble: short strokes along the lines, gaps between words, no letter.
  for (let line = 0; line < 6; line++) {
    const y = 8 + line * 3;
    let x = 9 + (line === 0 ? 2 : 0);
    const end = 22 - (line === 5 ? 6 : 0);
    while (x < end) {
      const word = 2 + Math.floor(rnd(x, y, 93) * 4);
      for (let i = 0; i < word && x + i < end; i++) {
        const up = rnd(x + i, y, 94) < 0.35 ? -1 : 0;
        set(px, x + i, y + up, grain([52, 56, 78], x + i, y, 95, 6));
      }
      x += word + 1;
    }
  }
  // The pin.
  set(px, 15, 4, [120, 28, 24]);
  set(px, 16, 4, [150, 36, 30]);
  set(px, 15, 5, [196, 54, 44]);
  set(px, 16, 5, [176, 44, 38]);
  set(px, 17, 6, [60, 54, 46]);
  return px;
}

/// The light panel switched off: the same frame and prisms, the diffuser a dull grey with the two
/// tubes dark behind it.
function lightOff() {
  return canvas((x, y) => {
    if (x === 0 || y === 0 || x === 31 || y === 31) return grain(GRID, x, y, 21, 2);
    if (x === 1 || y === 1 || x === 30 || y === 30) return [150, 151, 144];
    const tube = Math.min(Math.abs(x - 10), Math.abs(x - 21));
    let c = mix([168, 169, 162], [138, 139, 133], Math.max(0, 1 - tube / 3));
    if (x % 4 === 1 || y % 4 === 1) c = c.map((v) => v - 7);
    return grain(c, x, y, 23, 1.5);
  });
}

/// [written file, its picture]
const TEXTURES = [
  ['broomsl4_ceiling', ceiling],
  ['broomsl4_light', light],
  ['broomsl4_wall_trim', trim],
  ['broomsl4_window', window],
  ['broomsl4_exit_dark', () => exitSign(false)],
  ['broomsl4_exit_lit', () => exitSign(true)],
  ['broomsl4_vending_top', vendingTop],
  ['broomsl4_vending_bottom', vendingBottom],
  ['broomsl4_blinds', blinds],
  ['broomsl4_note', note],
  ['broomsl4_light_off', lightOff],
];

if (require.main === module) {
  // The textures drawn again from the generated sheets are written by textures-from-sheets.cjs,
  // which lays their materials over this script's pictures; this script leaves those files alone.
  const { REDRAWN } = require('./textures-from-sheets.cjs');
  for (const [name, draw] of TEXTURES) {
    if (REDRAWN.has(name)) continue;
    const png = encode(draw());
    fs.writeFileSync(path.join(DIR, `${name}.png`), png);
    console.log(`${name}.png ${png.length} bytes`);
  }
}

module.exports = { TEXTURES, encode };
