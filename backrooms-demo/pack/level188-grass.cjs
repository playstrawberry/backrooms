'use strict';
// Draws the tuft of grass that stands on Level 188's lawns (it gives the ground near the
// player some depth): blades of a mown lawn, short, in the lawn's own muted greens, darker at the
// root and lighter at the tip, a few straw-coloured, the rest of the picture clear. 32 x 32; the
// blades reach at most nine pixels up, a little over a quarter of a block.
//
//   brooms188_grass_tuft   block/short_dry_grass: the game's short dry grass is a cross the biome does not tint,
//                          so the pack's colours are what a player sees (Java; Bedrock shows dry grass).
//
//   node level188-grass.cjs   writes the file into textures/block/
const fs = require('node:fs');
const path = require('node:path');
const { rnd, mix, encodeAlpha } = require('./photo.cjs');

const SIZE = 32;
const DIR = path.join(__dirname, 'textures', 'block');

const ROOT = [78, 88, 60];
const BLADE = [112, 122, 94];
const TIP = [140, 148, 106];
const STRAW = [150, 146, 104];

function tuft() {
  const px = new Array(SIZE * SIZE).fill(null);
  for (let x = 0; x < SIZE; x++) {
    // Most columns hold a blade; its height, its lean, whether it is straw.
    if (rnd(x, 0, 801) < 0.45) continue;
    const high = 3 + Math.floor(rnd(x, 1, 802) * 7);
    const lean = rnd(x, 2, 803) < 0.5 ? -1 : 1;
    const straw = rnd(x, 3, 804) < 0.12;
    for (let k = 0; k < high; k++) {
      const y = SIZE - 1 - k;
      const bx = x + (k >= 4 && rnd(x, 4, 805) < 0.6 ? lean : 0) + (k >= 7 ? lean : 0);
      if (bx < 0 || bx >= SIZE) continue;
      const t = k / Math.max(1, high - 1);
      const c = t < 0.5 ? mix(ROOT, BLADE, t * 2) : mix(BLADE, straw ? STRAW : TIP, (t - 0.5) * 2);
      px[y * SIZE + bx] = c.map((v) => v * (1 + (rnd(bx, y, 806) - 0.5) * 0.06));
    }
  }
  return px;
}

const TEXTURES = [['brooms188_grass_tuft', tuft]];

if (require.main === module) {
  for (const [name, draw] of TEXTURES) {
    const png = encodeAlpha(draw(), SIZE, BLADE);
    fs.writeFileSync(path.join(DIR, `${name}.png`), png);
    console.log(`${name}.png ${png.length} bytes`);
  }
}

module.exports = { TEXTURES, SIZE };
