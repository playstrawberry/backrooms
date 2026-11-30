'use strict';
// Draws Level 188's indoor tiles and its painted sky (the city), 32 x 32 like Level 4's and
// Level 37's. Indoors the light is white and hard, so the corridor's three tiles are plain white. The
// towers' concrete and the windows are drawn with the outdoor surfaces, 64 x 64
// (`level188-ground-textures.cjs`).
//   brooms188_sky        the painted sky: black
//   brooms188_sky_star   the same with two faint stars (a block here and there in the wall)
//   brooms188_wall       corridor walls: white paint
//   brooms188_floor      corridor floors: pale speckled vinyl
//   brooms188_ceiling    corridor ceilings: four white panels to a block
// Every pixel is computed here, so the same script gives the same bytes.
//
//   node level188-textures.cjs        writes the files into textures/block/
const fs = require('node:fs');
const path = require('node:path');
const { encode } = require('./level37-textures.cjs');

const SIZE = 32;
const DIR = path.join(__dirname, 'textures', 'block');

/// A number in 0..1 from a pixel and a seed, the same every run.
function rnd(x, y, seed) {
  let h = (Math.imul(x + 1, 374761393) + Math.imul(y + 1, 668265263) + Math.imul(seed + 1, 1442695041)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h ^= h >>> 16;
  return (h >>> 0) / 4294967295;
}
const canvas = (fn) => Array.from({ length: SIZE * SIZE }, (_, i) => fn(i % SIZE, Math.floor(i / SIZE)));
/// A colour with a little grain on all three channels alike.
const grain = (rgb, x, y, seed, by) => {
  const g = (rnd(x, y, seed) * 2 - 1) * by;
  return [rgb[0] + g, rgb[1] + g * 0.8, rgb[2] + g * 0.8];
};

/// The painted sky.
function sky() {
  return canvas((x, y) => grain([5, 4, 7], x, y, 21, 1));
}

/// The painted sky with two stars, one of them hardly there.
function skyStar() {
  return canvas((x, y) => {
    if (x === 20 && y === 11) return [214, 204, 196];
    if ((Math.abs(x - 20) === 1 && y === 11) || (x === 20 && Math.abs(y - 11) === 1)) return [52, 48, 52];
    if (x === 7 && y === 25) return [104, 98, 106];
    return grain([5, 4, 7], x, y, 21, 1);
  });
}

/// White paint, rolled: faint vertical streaks.
function wall() {
  return canvas((x, y) => {
    const streak = (rnd(x, 0, 31) - 0.5) * 3;
    return grain([233 + streak, 233 + streak, 229 + streak], x, y, 32, 1.8);
  });
}

/// Pale vinyl: one tile to a block, a fine joint on two sides, dark and light speckles.
function floor() {
  return canvas((x, y) => {
    if (x === 31 || y === 31) return grain([176, 178, 170], x, y, 41, 2);
    const s = rnd(x, y, 42);
    const speck = s > 0.94 ? -22 : s < 0.06 ? 10 : 0;
    return grain([208 + speck, 210 + speck, 201 + speck], x, y, 43, 2.5);
  });
}

/// Four white panels of 16 x 16 in a grey grid, pin holes in each.
function ceiling() {
  return canvas((x, y) => {
    const [u, v] = [x % 16, y % 16];
    if (u === 15 || v === 15) return grain([198, 198, 196], x, y, 51, 2);
    if (u === 0 || v === 0) return grain([246, 246, 244], x, y, 52, 1);
    const pin = u % 4 === 2 && v % 4 === 2 && rnd(x, y, 53) > 0.35;
    return grain(pin ? [214, 214, 212] : [240, 240, 237], x, y, 54, 1.5);
  });
}

/// [written file, its picture]
const TEXTURES = [
  ['brooms188_sky', sky],
  ['brooms188_sky_star', skyStar],
  ['brooms188_wall', wall],
  ['brooms188_floor', floor],
  ['brooms188_ceiling', ceiling],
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

module.exports = { TEXTURES };
