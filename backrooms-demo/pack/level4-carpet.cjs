'use strict';
// Draws Level 4's floor, 64 x 64, drawn as photographed material like Level 188's outdoor
// surfaces: an office's carpet tiles, clean and even, the kind laid in every empty office.
//
//   broomsl4_floor   low-pile loop carpet in a muted grey-beige; four carpet tiles to a block (32 x 32
//                    pixels each, half a block a side), each laid a quarter turn from its neighbour as
//                    carpet tiles are, so its pile catches the light a shade differently; the seams
//                    between them faint.
//
// The loops are fine noise of one pixel with a weave of two (rows of loops a little lighter than the
// rows between); the broad variation wraps at the tile's edges, so a floor of it shows no seam and no
// grid but the tiles' own. Every pixel is computed here, so the same script gives the same bytes.
//
//   node level4-carpet.cjs   writes the file into textures/block/
const fs = require('node:fs');
const path = require('node:path');
const { rnd, broad, grain, canvas, times, encode } = require('./photo.cjs');

const SIZE = 64;
const DIR = path.join(__dirname, 'textures', 'block');

function carpet() {
  return canvas(SIZE, (x, y) => {
    const [i, j] = [x >> 5, y >> 5];
    // A quarter turn every other tile: the loops' rows run along x in two of them, along y in two.
    const turned = (i + j) % 2 === 1;
    const along = turned ? x : y;
    const weave = along % 2 === 0 ? 0.025 : -0.025;
    const loop = (rnd(x, y, 401) - 0.5) * 0.11 + grain(x, y, 402, SIZE) * 0.035;
    const pile = turned ? 0.992 : 1.006;
    const b = broad(x, y, 403, SIZE) * 0.03;
    const [u, v] = [x % 32, y % 32];
    const d = Math.min(u, 31 - u, v, 31 - v);
    const seam = d === 0 ? 0.93 : 1;
    return times([150, 144, 133], (1 + weave + loop + b) * pile * seam);
  });
}

const TEXTURES = [['broomsl4_floor', carpet]];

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
