'use strict';
// Draws the top of Level 4's tables, 64 x 64, as photographed material like the carpet
// and Level 188's outdoor surfaces.
//
//   broomsl4_table   an office canteen's table top: a wood-look laminate in a warm mid oak, its grain
//                    straight and fine along the table's length, a few darker figure lines that wander
//                    a little, short dark pores, and a faint sheen that varies over the board. No knot,
//                    no plank seam: it is one sheet of laminate.
//
// The texture sits on `block/birch_trapdoor` (a `textures` override): the tables' tops are shut birch
// trapdoors lying low, and nothing else in the maps is a birch trapdoor. The game draws a low trapdoor's
// top and underside with the whole texture and its four edges with the texture's lowest 3/16, so the
// edges show the same laminate end-on. The grain wraps at the tile's edges, so a table of four blocks
// shows one board.
//
//   node level4-table.cjs   writes the file into textures/block/
const fs = require('node:fs');
const path = require('node:path');
const { rnd, broad, canvas, times, mix, encode } = require('./photo.cjs');

const SIZE = 64;
const DIR = path.join(__dirname, 'textures', 'block');

/// Smooth noise in -0.5..0.5, stretched: `cx` cells along x and `cy` along y, wrapping at the tile's
/// edges. Wood's figure is long along the grain and narrow across it.
function streak(x, y, cx, cy, seed) {
  const ease = (t) => t * t * (3 - 2 * t);
  const wrap = (v, n) => ((v % n) + n) % n;
  const [fx, fy] = [(x * cx) / SIZE, (y * cy) / SIZE];
  const [ix, iy] = [Math.floor(fx), Math.floor(fy)];
  const [tx, ty] = [ease(fx - ix), ease(fy - iy)];
  const at = (i, j) => rnd(wrap(i, cx), wrap(j, cy), seed);
  const top = at(ix, iy) * (1 - tx) + at(ix + 1, iy) * tx;
  const bottom = at(ix, iy + 1) * (1 - tx) + at(ix + 1, iy + 1) * tx;
  return top * (1 - ty) + bottom * ty - 0.5;
}

function table() {
  const light = [184, 136, 90];
  const dark = [120, 78, 46];
  return canvas(SIZE, (x, y) => {
    // The grain runs along x: a line's place is y, pushed a little by slow noise so it wanders.
    const v = y + streak(x, y, 2, 4, 501) * 3 + streak(x, y, 4, 8, 508) * 1.2;
    // Fine growth lines, 21 to the tile (so they wrap): a sharp dark late-wood line on a pale band,
    // their strength uneven from line to line.
    const phase = (((v * 21) / SIZE) % 1 + 1) % 1;
    const line = Math.pow(Math.max(0, Math.cos(phase * Math.PI * 2)), 6);
    const strength = 0.45 + streak(x, Math.floor(v), 1, 32, 502) * 1.1;
    // Long figure streaks along the grain, darker and lighter.
    const figure = streak(x, v, 1, 6, 503) * 0.55 + streak(x, v, 2, 12, 509) * 0.3;
    let t = 0.42 + line * 0.34 * Math.max(0, strength) + figure * 0.6;
    // Pores: a few short dark ticks of two pixels along the grain.
    if (rnd(x >> 1, y, 505) < 0.012) t += 0.14;
    const c = mix(light, dark, Math.max(0, Math.min(1, t)));
    // Sheen: the laminate's soft, broad change of brightness, and a pixel's fine noise.
    const sheen = 1 + broad(x, y, 506, SIZE) * 0.06 + (rnd(x, y, 507) - 0.5) * 0.03;
    return times(c, sheen);
  });
}

const TEXTURES = [['broomsl4_table', table]];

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
