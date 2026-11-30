'use strict';
// Draws Level 188's outdoor surfaces: 64 x 64, drawn as photographed material, not as
// pixel art. The look is a liminal city, not retro horror: empty, clean, quiet, too even. So every
// surface here is new and kept: no grime, no stains, no cracks, no moss, no rust, no dark joints.
// Colours are muted and light, as the materials are in daylight; the red of the city's night is the
// sky's light, not the paint's (`design/level-188.md`).
//
// How a tile is drawn: a base colour; broad, soft variation that wraps at the tile's edges (so a wall
// or a street of the same tile shows no seam and no grid); grain of one and two pixels; joints one
// pixel wide and only a little darker than the surface, with a pixel of softer shade beside them.
// Where a surface has two pictures picked by position (road, paving, lawn), both share their broad
// variation and differ only inside, so the two meet without a seam.
//
//   brooms188_concrete     the towers: smooth pale concrete, faint formwork lines, two plugged tie holes
//   brooms188_window       a window with its blinds down, dark, the slats soft
//   brooms188_road         asphalt: smooth, dark grey, even
//   brooms188_road_worn    its second picture (one block in six by position): the same asphalt
//   brooms188_pavement     pale concrete paving slabs, four to a block
//   brooms188_kerb         pale granite kerb stones, two to a block
//   brooms188_paving       a courtyard's pale stone flags, half a block, every other row offset
//   brooms188_paving_worn  its second picture: the same flags, other tones
//   brooms188_lawn         short even lawn, mown
//   brooms188_lawn_thin    its second picture: the same lawn, mown the other way
//   brooms188_earth        a planting bed along a courtyard's walls: fine dark soil, raked
//   brooms188_column       a column's shaft: four soft flutes to a face, pale concrete
//   brooms188_column_cap   a column's base and head, the ledges: a block with a soft moulding at both edges
//   brooms188_plinth       the towers' ground storey: pale dressed stone, courses of half a block
//   brooms188_shutter      a rolled-down shutter: pale steel ribs
//
// For realism the materials also have fine aggregate (single grains a little lighter or darker,
// warmer or cooler), a slight sheen of each slab's own, and crisp joints (one pixel, a touch
// darker, the arris on the lit side a touch lighter, no soft shade).
//
//   node level188-ground-textures.cjs   writes the files into textures/block/
const fs = require('node:fs');
const path = require('node:path');
const { rnd, smooth, broad, grain, canvas, times, mix, encode } = require('./photo.cjs');

const SIZE = 64;
const DIR = path.join(__dirname, 'textures', 'block');
const tile = (fn) => canvas(SIZE, fn);
const soft = (x, y, seed) => broad(x, y, seed, SIZE);
const fine = (x, y, seed) => grain(x, y, seed, SIZE);
/// A surface: `base` times one plus its broad variation (`b`) and its grain (`g`).
const surface = (base, x, y, seed, b, g) => times(base, 1 + soft(x, y, seed) * b + fine(x, y, seed + 7) * g);
/// How dark a joint is at a distance `d` (in pixels) from its line: the line itself and one pixel of
/// softer shade on each side.
const joint = (d, depth) => (d === 0 ? 1 - depth : d === 1 ? 1 - depth * 0.3 : 1);

// ---- the finer detail (the textures a little more realistic) ----

/// Fine aggregate: single grains, a few lighter and a few darker than the surface, each a little
/// warmer or cooler. `amount` is how strong a grain is; returns the colour multiplied.
function aggregate(c, x, y, seed, amount) {
  const r = rnd(x, y, seed);
  if (r > 0.955) {
    const k = 1 + amount * (0.6 + rnd(x, y, seed + 1) * 0.6);
    const warm = rnd(x, y, seed + 2) > 0.5 ? 1.012 : 0.988;
    return [c[0] * k * warm, c[1] * k, c[2] * k / warm];
  }
  if (r < 0.035) {
    const k = 1 - amount * (0.6 + rnd(x, y, seed + 3) * 0.5);
    return times(c, k);
  }
  return c;
}

/// A crisp joint: the line one pixel, a touch darker; the next pixel on its lit side (above or to
/// the left) a touch lighter, the arris catching the light; no soft shade.
const crisp = (d, depth, lit) => (d === 0 ? 1 - depth : d === 1 && lit ? 1 + depth * 0.22 : 1);

/// A slab's own sheen: a slight slope of brightness across it, its way and strength its own, and a
/// slight shift of colour, warm or cool.
function sheen(c, i, j, u, v, size, seed) {
  const a = rnd(i, j, seed) * Math.PI * 2;
  const k = 1 + ((Math.cos(a) * (u / size - 0.5) + Math.sin(a) * (v / size - 0.5)) * 0.028);
  const w = (rnd(i, j, seed + 1) - 0.5) * 0.014;
  return [c[0] * k * (1 + w), c[1] * k, c[2] * k * (1 - w)];
}

/// Smooth, pale, board-formed concrete: one panel to a block, the panel's edge a faint line at the
/// bottom and the right; within it a board line every sixteen pixels, hardly there; two tie holes,
/// plugged with the same concrete a shade darker.
function concrete() {
  return tile((x, y) => {
    let c = surface([198, 194, 186], x, y, 10, 0.05, 0.018);
    c = times(c, joint(Math.min(63 - y, y + 1), 0.07) * joint(Math.min(63 - x, x + 1), 0.05));
    if (y % 16 === 15) c = times(c, 0.985);
    const hole = [16, 48].some((hx) => (x - hx) ** 2 + (y - 22) ** 2 <= 2.3);
    if (hole) return times(c, 0.965);
    // Fine aggregate and a few tiny air holes of the pour.
    c = aggregate(c, x, y, 12, 0.035);
    return rnd(x, y, 14) > 0.9975 ? times(c, 0.9) : c;
  });
}

/// A window with its blinds down, dark from outside: a slim frame, slats of eight pixels shaded
/// softly from top to foot, a cord at one side.
function windowShut() {
  return tile((x, y) => {
    const frame = x < 3 || y < 3 || x > 60 || y > 60;
    if (frame) return surface([74, 74, 76], x, y, 20, 0.02, 0.02);
    const r = (y - 3) % 8;
    const shade = 1.06 - r * 0.035 - (r === 7 ? 0.12 : 0);
    const c = surface([92, 90, 88], x, y, 21, 0.03, 0.015);
    if (x === 54 || x === 55) return times(c, 1.12);
    return times(c, shade);
  });
}

/// Asphalt, new and even: dark grey, its grain fine; nothing on it. `seed` gives the second
/// picture its own grain, the broad variation is shared.
function asphalt(seed) {
  return tile((x, y) => {
    const b = soft(x, y, 30) * 0.035;
    const g = fine(x, y, seed) * 0.05;
    const speck = rnd(x, y, seed + 3) > 0.985 ? 0.06 : 0;
    // The stones of the mix show as pale grains, the binder as dark ones; a slight sheen where
    // the roller went.
    const roll = Math.cos((y / SIZE) * Math.PI * 2) * 0.012;
    return aggregate(times([80, 80, 82], 1 + b + g + speck + roll), x, y, seed + 9, 0.09);
  });
}

/// Concrete paving slabs, four to a block (32 pixels each), each a little apart in tone, the
/// joints thin and soft.
function pavement() {
  return tile((x, y) => {
    const [i, j] = [x >> 5, y >> 5];
    const tone = 1 + (rnd(i, j, 41) - 0.5) * 0.035;
    const [u, v] = [x % 32, y % 32];
    const d = Math.min(u, 31 - u, v, 31 - v);
    let c = surface([180, 176, 169], x, y, 42, 0.03, 0.022);
    c = sheen(c, i, j, u, v, 32, 43);
    c = aggregate(c, x, y, 44, 0.045);
    return times(c, tone * crisp(d, 0.11, u === 1 || v === 1));
  });
}

/// Granite kerb stones, two to a block along it, pale with a fine speckle.
function kerb() {
  return tile((x, y) => {
    const tone = 1 + (rnd(y >> 5, 0, 51) - 0.5) * 0.03;
    const d = Math.min(y % 32, 31 - (y % 32));
    const s = rnd(x, y, 52);
    const speck = s > 0.94 ? -0.07 : s < 0.05 ? 0.05 : 0;
    let c = surface([170, 168, 164], x, y, 53, 0.025, 0.02);
    c = sheen(c, y >> 5, 0, x, y % 32, 64, 54);
    return times(c, (tone + speck) * crisp(d, 0.1, y % 32 === 1));
  });
}

/// Pale stone flags, 32 by 32, the second row offset by 16; each flag a shade apart.
function flags(seed) {
  return tile((x, y) => {
    const row = y >> 5;
    const xs = (x + (row === 1 ? 16 : 0)) % SIZE;
    const tone = 1 + (rnd(xs >> 5, row, seed) - 0.5) * 0.045;
    const [u, v] = [xs % 32, y % 32];
    const d = Math.min(u, 31 - u, v, 31 - v);
    let c = surface([190, 185, 176], x, y, 60, 0.03, 0.02);
    c = sheen(c, xs >> 5, row, u, v, 32, seed + 2);
    c = aggregate(c, x, y, seed + 3, 0.04);
    return times(c, tone * crisp(d, 0.11, u === 1 || v === 1));
  });
}

/// Short lawn, mown: muted green, the blades as fine grain with a little more yellow in some, the
/// mower's stripes so faint they are felt rather than seen.
function lawn(seed, across) {
  return tile((x, y) => {
    const g = fine(x, y, seed);
    const tip = rnd(x, y, seed + 5) > 0.8 ? 0.06 : 0;
    const stripe = Math.cos(((across ? x : y) / SIZE) * Math.PI * 2) * 0.012;
    const b = soft(x, y, 70) * 0.04;
    const base = mix([112, 122, 94], [128, 132, 98], tip * 8);
    return times(base, 1 + b + g * 0.09 + stripe);
  });
}

/// A planting bed: fine dark soil, raked in faint lines, a few tiny light grains.
function earth() {
  return tile((x, y) => {
    const rake = Math.cos((y / 4) * Math.PI) * 0.015;
    const s = rnd(x, y, 81);
    const grit = s > 0.97 ? 0.12 : 0;
    const c = surface([96, 86, 76], x, y, 82, 0.04, 0.06);
    return times(c, 1 + rake + grit);
  });
}

/// A column's shaft: four flutes of sixteen pixels to a face, each lit softly as a curved surface
/// is.
function column() {
  return tile((x, y) => {
    const f = (x % 16) / 16;
    const flute = 1 - Math.sin(f * Math.PI) * 0.06 + (f < 0.07 || f > 0.93 ? 0.025 : 0);
    const c = aggregate(surface([200, 196, 188], x, y, 90, 0.03, 0.016), x, y, 91, 0.03);
    return times(c, flute);
  });
}

/// A column's base and head, and the ledges: a band of moulding at the top and at the foot, lit
/// from above (its upper faces lighter), the middle plain.
function columnCap() {
  return tile((x, y) => {
    const c = aggregate(surface([200, 196, 188], x, y, 95, 0.03, 0.016), x, y, 96, 0.03);
    const e = Math.min(y, 63 - y);
    const band = e < 3 ? (y < 32 ? 1.05 : 0.93) : e < 9 ? (y < 32 ? 0.97 : 1.03) : 1;
    const line = e === 9 ? 0.95 : 1;
    return times(c, band * line);
  });
}

/// Pale dressed stone: courses of 32, blocks of 64 offset by half; the joints thin and soft.
function plinth() {
  return tile((x, y) => {
    const course = y >> 5;
    const xs = (x + (course === 1 ? 32 : 0)) % SIZE;
    const tone = 1 + (rnd(course, 0, 101) - 0.5) * 0.04;
    const d = Math.min(xs, 63 - xs, y % 32, 31 - (y % 32));
    let c = surface([176, 171, 162], x, y, 102, 0.03, 0.022);
    c = sheen(c, course, 0, xs, y % 32, 64, 103);
    c = aggregate(c, x, y, 104, 0.04);
    return times(c, tone * crisp(d, 0.11, xs === 1 || y % 32 === 1));
  });
}

/// A roller shutter: ribs of eight pixels in pale steel, each rounded (lit along its top).
function shutter() {
  return tile((x, y) => {
    const r = (y % 8) / 8;
    const rib = 1 + Math.cos(r * Math.PI) * 0.05 - (y % 8 === 7 ? 0.04 : 0);
    const c = surface([156, 158, 160], x, y, 110, 0.025, 0.012);
    return times(c, rib);
  });
}

/// [written file, its picture]
const TEXTURES = [
  ['brooms188_concrete', concrete],
  ['brooms188_window', windowShut],
  ['brooms188_road', () => asphalt(31)],
  ['brooms188_road_worn', () => asphalt(35)],
  ['brooms188_pavement', pavement],
  ['brooms188_kerb', kerb],
  ['brooms188_paving', () => flags(61)],
  ['brooms188_paving_worn', () => flags(65)],
  ['brooms188_lawn', () => lawn(71, false)],
  ['brooms188_lawn_thin', () => lawn(75, true)],
  ['brooms188_earth', earth],
  ['brooms188_column', column],
  ['brooms188_column_cap', columnCap],
  ['brooms188_plinth', plinth],
  ['brooms188_shutter', shutter],
];

if (require.main === module) {
  // The textures drawn again from the generated sheets are written by textures-from-sheets.cjs,
  // which lays their materials over this script's pictures; this script leaves those files alone.
  const { REDRAWN } = require('./textures-from-sheets.cjs');
  for (const [name, draw] of TEXTURES) {
    if (REDRAWN.has(name)) continue;
    const png = encode(draw(), SIZE);
    fs.writeFileSync(path.join(DIR, `${name}.png`), png);
    console.log(`${name}.png ${png.length} bytes`);
  }
}

module.exports = { TEXTURES, SIZE };
