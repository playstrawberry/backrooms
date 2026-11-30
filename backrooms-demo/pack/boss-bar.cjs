'use strict';
// Draws the boss bar's own look (design/items-and-inventory.md): a thin dark strip with the game's
// colours, the wallpaper's yellow first, as the sprites of the vanilla bar. Java only; Bedrock draws its own bar.
// Nothing is read from anywhere. Run: node pack/boss-bar.cjs
const fs = require('node:fs');
const path = require('node:path');
const { encode } = require('./survey-items.cjs');

const WIDTH = 182;
const HEIGHT = 5;
const OUT = path.join(__dirname, 'textures', 'gui', 'sprites', 'boss_bar');

// The strip's dark: its outline and its empty body (the hotbar's).
const EDGE = [14, 13, 11];
const BODY = [38, 36, 31];

// Each colour the game's bars use, muted to the pack's look. Yellow is the wallpaper's own.
const COLOURS = {
  yellow: [232, 197, 71],
  white: [214, 208, 190],
  red: [158, 52, 44],
  green: [108, 150, 82],
  blue: [88, 128, 160],
  purple: [128, 96, 150],
};

const shade = (c, by) => c.map((v) => Math.max(0, Math.min(255, Math.round(v * by))));

/// A WIDTH x HEIGHT picture: `at(x, y)` gives a colour, or null for empty.
function picture(at) {
  const raw = Buffer.alloc(HEIGHT * (1 + WIDTH * 4));
  for (let y = 0; y < HEIGHT; y++) {
    const row = y * (1 + WIDTH * 4);
    for (let x = 0; x < WIDTH; x++) {
      const colour = at(x, y);
      if (colour) raw.set([...colour, 255], row + 1 + x * 4);
    }
  }
  return encode(WIDTH, HEIGHT, raw);
}

/// The empty strip: three rows high, thin and dark.
const background = () =>
  picture((x, y) => {
    if (y === 0 || y === HEIGHT - 1) return null;
    const end = x === 0 || x === WIDTH - 1;
    return y === 2 && !end ? BODY : EDGE;
  });

/// What fills it: a lit upper line, the colour, a shadow under it. The game cuts it at the progress.
const progress = (colour) =>
  picture((x, y) => {
    if (y === 0 || y === HEIGHT - 1 || x === 0 || x === WIDTH - 1) return null;
    return shade(colour, [1.18, 1, 0.62][y - 1]);
  });

/// The files the pack lists, by their sprite path.
const SPRITES = Object.keys(COLOURS).flatMap((name) => [
  [`boss_bar/${name}_background`, background],
  [`boss_bar/${name}_progress`, () => progress(COLOURS[name])],
]);

if (require.main === module) {
  fs.mkdirSync(OUT, { recursive: true });
  for (const [sprite, draw] of SPRITES) {
    fs.writeFileSync(path.join(OUT, `${path.basename(sprite)}.png`), draw());
  }
}

module.exports = { SPRITES };
