'use strict';
// Draws the vents' two pictures (design/vents.md), 32 x 32 like the levels' own.
//   iron_trapdoor      a vent's cover: the game's iron trapdoor drawn as a grille. The whole
//                      picture is the grille (a frame, thin slats, four screws), because the
//                      trapdoor is the cover and lies on the level's ordinary floor. The slats run
//                      across the picture; the game lays a shut trapdoor's picture the same way
//                      whatever its facing, so they run east and west at every cover.
//   brooms_duct        the ducts' sheet metal: grey, dull, a seam and rivets
// The trapdoor's picture replaces the game's own (`textures`, `block/iron_trapdoor`), so every
// iron trapdoor wears it; the maps use iron trapdoors for nothing else. Every pixel is computed
// here, so the same script gives the same bytes.
//
//   node vents-textures.cjs        writes the files into textures/block/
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

const metal = (level, x, y, seed) => {
  const g = (rnd(x, y, seed) * 2 - 1) * 5;
  return [level + g, level + g + 1, level + g + 2];
};

/// The grille, the size of the whole trapdoor: a frame three pixels wide, lit along its top and
/// left edge and darker along the other two, a screw in each corner of it, and slats inside:
/// two pixels of sheet, one of the dark under it.
function cover() {
  const px = [];
  const last = SIZE - 1;
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      const edge = x === 0 || y === 0 || x === last || y === last;
      const rim = x <= 2 || y <= 2 || x >= last - 2 || y >= last - 2;
      const corner = (c) => c === 1 || c === 2 || c === last - 1 || c === last - 2;
      const screw = corner(x) && corner(y);
      const slot = screw && ((x === 1 && y === 1) || (x === last - 1 && y === 1)
        || (x === 1 && y === last - 1) || (x === last - 1 && y === last - 1));
      if (screw) {
        px.push(metal(slot ? 44 : 78, x, y, 21));
      } else if (rim) {
        const lit = x === 0 || y === 0 ? 14 : x === last || y === last ? -24 : 0;
        px.push(metal(150 + lit + (edge ? 0 : -4), x, y, 22));
      } else {
        const row = (y - 3) % 3;
        px.push(row === 2 ? metal(30, x, y, 23) : metal(row === 0 ? 142 : 120, x, y, 24));
      }
    }
  }
  return px;
}

/// Sheet metal: grey and dull, a little cloudy, a folded seam across the middle and down one side,
/// a rivet every eight pixels along the seam.
function duct() {
  const px = [];
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      const cloud = (rnd(x >> 2, y >> 2, 31) - 0.5) * 8;
      const streak = (rnd(0, y, 32) - 0.5) * 5;
      let level = 112 + cloud + streak;
      if (y === 15 || x === 31) level = 74;
      else if (y === 16 || x === 0) level = 134;
      else if (y === 14 || x === 30) level -= 10;
      const rivet = (y === 12 || y === 19) && x % 8 === 4;
      const under = (y === 13 || y === 20) && x % 8 === 4;
      if (rivet) level = 150;
      if (under) level = 82;
      px.push(metal(level, x, y, 33));
    }
  }
  return px;
}

const TEXTURES = [
  ['iron_trapdoor', cover],
  ['brooms_duct', duct],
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
