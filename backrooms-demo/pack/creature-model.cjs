'use strict';
// The Level 0 creature's own figure (design/creature.md): a tall, hunched tangle of dark cable
// strands with no face, our own shapes; nothing is read from anywhere. Each moving piece is one item model of
// the pack, built at half size around its pivot (the display draws it twice as large). Boxes turn about one
// axis only, by at most 45 degrees, as the pack's item models do. Run: node pack/creature-model.cjs
// (writes models/item/creature_*.json, textures/item/creature_*.png and creature-pivots.json).
const fs = require('node:fs');
const path = require('node:path');
const { encode } = require('./survey-items.cjs');

const TEX = 16;
// The cable's darks, and the rust that shows where it rubbed.
const SHADES = [
  [17, 15, 13], [24, 21, 18], [31, 27, 23], [12, 11, 10],
  [40, 31, 24], [66, 40, 24], [92, 54, 28],
];

// A small seeded generator, so the same file gives the same bytes.
function random(seed) {
  let x = seed >>> 0;
  return () => {
    x = (Math.imul(x, 1664525) + 1013904223) >>> 0;
    return x / 4294967296;
  };
}

/// The texture: strands of dark with a little rust, as vertical streaks.
function texture(seed) {
  const roll = random(seed);
  const raw = Buffer.alloc(TEX * (1 + TEX * 4));
  const column = Array.from({ length: TEX }, () => Math.floor(roll() * 4));
  for (let y = 0; y < TEX; y++) {
    for (let x = 0; x < TEX; x++) {
      let shade = column[x];
      const r = roll();
      if (r < 0.06) shade = 4;
      if (r < 0.025) shade = 5;
      if (r < 0.008) shade = 6;
      if (y % 5 === (x * 3) % 5) shade = 3;
      raw.set([...SHADES[shade], 255], y * (1 + TEX * 4) + 1 + x * 4);
    }
  }
  return encode(TEX, TEX, raw);
}

/// A chain of strands through `points`, `thick` wide.
const cable = (points, thick) => points.slice(1).map((p, i) => [points[i], p, thick]);

// The parts, in model units (16 to a block), the feet at y 0, facing -Z (north). Pivots are
// where each piece swings; src/creature.rs holds the same ones (a test compares them).
const PARTS = {
  creature_leg_a: {
    pivot: [2.5, 19, 1],
    strands: [
      cable([[2.5, 19, 1], [4, 10, -1], [3.5, 5, 1.5], [4.5, 0, 0]], 1.8, 1),
      cable([[1.5, 19, 2], [2.5, 12, 1.5], [4.5, 7, -0.5], [3, 1, -1.5]], 1, 7),
      cable([[4.5, 0.6, 0], [6, 0, -2.5]], 0.8, 11),
    ],
  },
  creature_leg_b: {
    pivot: [-2.5, 19, 1],
    strands: [
      cable([[-2.5, 19, 1], [-3.5, 11, 2], [-4.5, 5, -0.5], [-3.5, 0, 0.5]], 1.8, 3),
      cable([[-1.5, 19, 0], [-4, 13, -0.5], [-3, 7, 1.5], [-5, 1, 1.5]], 1, 13),
      cable([[-3.5, 0.6, 0.5], [-5.5, 0, -2]], 0.8, 17),
    ],
  },
  creature_body: {
    pivot: [0, 19, 1],
    strands: [
      // The spine bends forward and up to the shoulders.
      cable([[0, 18, 1.5], [0.8, 23, 2.8], [-0.5, 28, 2], [0, 33, -1]], 2.4, 19),
      cable([[2.5, 19, 1], [-1.5, 23, 0.5], [2, 28, 0], [5, 32, -0.5]], 1.2, 23),
      cable([[-2.5, 19, 1], [2, 24, 3.5], [-2.5, 29, 1], [-5, 32, -0.5]], 1.2, 29),
      cable([[-2, 20, 2], [1, 22, -0.5], [3, 25, 2], [-1, 30, 3], [2, 33, 0]], 0.8, 31),
      // The shoulders.
      cable([[-5.5, 32, -0.5], [0, 33.5, 0.5], [5.5, 32, -0.5]], 1.6, 37),
      cable([[-3, 18.5, 1], [3, 19.5, 1.5]], 1.6, 41),
    ],
  },
  creature_head: {
    pivot: [0, 33, -1],
    strands: [
      cable([[0, 33, -1], [-0.5, 36, -2.5]], 1.4, 43),
      // A knot of loops where a face would be; nothing looks out of it.
      cable([[-0.5, 36, -2.5], [2.5, 37.5, -3], [1.5, 41, -2], [-2, 41.5, -3], [-3, 38, -2], [-0.5, 36, -2.5]], 1.1, 47),
      cable([[-2.5, 37, -3.5], [1.5, 39, -4.5], [1, 40.5, -1], [-2, 39.5, -0.5], [0, 37, -4]], 0.8, 53),
      cable([[0.5, 40, -2.5], [3, 43, -1]], 0.5, 59),
    ],
  },
  creature_arm_a: {
    pivot: [5.5, 32, -0.5],
    strands: [
      cable([[5.5, 32, -0.5], [8.5, 24, 0.5], [8, 16, -1.5], [9.5, 9, -2]], 1.3, 61),
      cable([[5, 31, 0], [7, 25, -1.5], [9, 19, 0], [8, 11, -2.5]], 0.7, 67),
      cable([[9.5, 9, -2], [11, 4.5, -3.5]], 0.6, 71),
      cable([[9.5, 9, -2], [9, 3.5, -2]], 0.6, 73),
      cable([[9.5, 9, -2], [7.5, 5, -3.5]], 0.5, 79),
    ],
  },
  creature_arm_b: {
    pivot: [-5.5, 32, -0.5],
    strands: [
      cable([[-5.5, 32, -0.5], [-8, 25, -1], [-9.5, 17, 0], [-8.5, 8, -2.5]], 1.3, 83),
      cable([[-5, 31, -1], [-8.5, 23, 1], [-8, 17, -1.5], [-9.5, 10, -1.5]], 0.7, 89),
      cable([[-8.5, 8, -2.5], [-10.5, 3, -3]], 0.6, 97),
      cable([[-8.5, 8, -2.5], [-8, 2.5, -3.5]], 0.6, 101),
      cable([[-8.5, 8, -2.5], [-6.5, 4.5, -4]], 0.5, 103),
    ],
  },
};


const round = (v) => Math.round(v * 1000) / 1000;
const STEP = 22.5;
// For a box long along axis k leaning towards axis j: the axis it turns about, and the sign.
const TURNS = {
  '1,0': ['z', -1], '1,2': ['x', 1], '0,1': ['z', 1],
  '0,2': ['y', -1], '2,1': ['x', -1], '2,0': ['y', 1],
};

/// The boxes of one strand, in the piece's model: cut short, each along its longest axis and turned
/// towards the next longest by the nearest step the pack allows.
function boxes(pivot, [a, b, thick], seed) {
  const at = (p) => p.map((v, i) => 8 + (v - pivot[i]) / 2);
  const [from, to] = [at(a), at(b)];
  const d = to.map((v, i) => v - from[i]);
  const length = Math.hypot(...d);
  const order = [0, 1, 2].sort((i, j) => Math.abs(d[j]) - Math.abs(d[i]) || i - j);
  const [k, j] = order;
  const [axis, sign] = TURNS[`${k},${j}`];
  const angle = Math.round((Math.atan(d[j] / d[k]) * 180) / Math.PI / STEP) * STEP * sign || 0;
  const count = Math.max(1, Math.ceil(length / 2.5));
  const half = Math.max(0.2, thick / 4);
  return Array.from({ length: count }, (_, n) => {
    const mid = from.map((v, i) => v + (d[i] * (n + 0.5)) / count);
    const reach = [half, half, half];
    reach[k] = length / count / 2 + half / 2;
    const u = (seed * 5 + n * 3) % 12;
    const v = (seed * 7 + n * 5) % 10;
    const face = () => ({ uv: [u, v, u + 4, v + 6], texture: '#0' });
    const box = {
      from: mid.map((c, i) => round(c - reach[i])),
      to: mid.map((c, i) => round(c + reach[i])),
      faces: { north: face(), south: face(), east: face(), west: face(), up: face(), down: face() },
    };
    if (angle) box.rotation = { angle, axis, origin: mid.map(round) };
    return box;
  });
}

/// One piece's item model.
function model(name) {
  const { pivot, strands } = PARTS[name];
  const elements = strands.flat().flatMap((strand, i) => boxes(pivot, strand, i + 1));
  return { textures: { 0: name, particle: name }, elements };
}

const PIECES = Object.keys(PARTS);

if (require.main === module) {
  PIECES.forEach((name, i) => {
    fs.writeFileSync(path.join(__dirname, 'models', 'item', `${name}.json`), `${JSON.stringify(model(name))}\n`);
    fs.writeFileSync(path.join(__dirname, 'textures', 'item', `${name}.png`), texture(33 + i));
  });
  const pivots = Object.fromEntries(PIECES.map((name) => [name, PARTS[name].pivot]));
  fs.writeFileSync(path.join(__dirname, 'creature-pivots.json'), `${JSON.stringify(pivots)}\n`);
}

module.exports = { PARTS, PIECES, model };
