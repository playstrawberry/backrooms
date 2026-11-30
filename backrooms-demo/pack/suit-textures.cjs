'use strict';
// The hazmat suit (design/hazmat-suit.md). Every picture of it is computed here from the numbers
// below: it reads no picture and no other file, so nothing in it is traced or sampled from another suit. A yellow
// suit with dark seams and a dark belt line, grey gloves, boots with an orange band, a filter tank and its air hose
// on the back. The players' heads stay bare; the dead man of Level 0 wears the hood and its visor too.
// The same script gives the same bytes.
//
//   node suit-textures.cjs                       writes the suit's six pictures under textures/
//   node suit-textures.cjs <folder>              writes the same files under <folder> instead
//   node suit-textures.cjs --pictures <folder>   writes the design's pictures of it there
const fs = require('node:fs'); // for writing only
const path = require('node:path');
const zlib = require('node:zlib');

const COLOURS = {
  suit: [214, 168, 42],
  light: [233, 192, 70],
  shade: [180, 138, 30],
  seam: [106, 80, 24],
  belt: [48, 39, 27],
  buckle: [160, 160, 150],
  glove: [113, 116, 112],
  gloveLight: [139, 142, 136],
  gloveDark: [78, 81, 80],
  band: [196, 84, 28],
  bandLight: [232, 116, 42],
  sole: [55, 41, 33],
  tank: [80, 87, 92],
  tankLight: [126, 135, 140],
  tankDark: [46, 51, 56],
  strap: [92, 70, 24],
  hose: [36, 36, 41],
  rib: [70, 70, 78],
  glass: [28, 37, 46],
  glint: [102, 128, 145],
  rim: [62, 62, 66],
};
/// The colours that are cloth, and so grained.
const CLOTH = new Set(['suit', 'light', 'shade']);

/// A fixed grain from a pixel's place (an integer hash), from -4 to 4.
function grain(x, y) {
  let h = Math.imul(x + 11, 374761393) ^ Math.imul(y + 7, 668265263);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) % 9 - 4;
}

function canvas(w, h) {
  const rgba = Buffer.alloc(w * h * 4);
  const put = (x, y, name) => {
    if (!name) return;
    const colour = COLOURS[name];
    if (!colour) throw Error(`no colour ${name}`);
    const g = CLOTH.has(name) ? grain(x, y) : 0;
    rgba.set([...colour.map((v) => Math.max(0, Math.min(255, v + g))), 255], (y * w + x) * 4);
  };
  return { w, h, rgba, put };
}

/// A box of the skin layout: its corner (u, v) and its size in pixels (w wide, h high, d deep).
const box = (u, v, w, h, d) => ({ u, v, w, h, d });
/// Where each face of a box lies: [x, y, width, height]. `right` and `left` are the wearer's.
function faces({ u, v, w, h, d }) {
  return {
    top: [u + d, v, w, d],
    bottom: [u + d + w, v, w, d],
    right: [u, v + d, d, h],
    front: [u + d, v + d, w, h],
    left: [u + d + w, v + d, d, h],
    back: [u + 2 * d + w, v + d, w, h],
  };
}

/// Paints a box with `art(face, column, row)`. `mirror` makes the left limb from the right one's art.
function paint(on, where, art, mirror = false) {
  for (const [face, [x0, y0, w, h]] of Object.entries(faces(where))) {
    const from = mirror && (face === 'right' || face === 'left') ? (face === 'right' ? 'left' : 'right') : face;
    for (let row = 0; row < h; row++) {
      for (let col = 0; col < w; col++) {
        on.put(x0 + col, y0 + row, art(from, mirror ? w - 1 - col : col, row, w));
      }
    }
  }
}

/// The belt line's row of the body (of 12).
const BELT = 8;
/// The boots: the bottom rows of the leg (of 12).
const SHOE_ROWS = 2;
/// The rows of the body the trousers' layer draws: the waist and the belt.
const WAIST_ROWS = 5;

/// The ribbed air hose: two shades in turn.
const ribbed = (col, row) => ((col + row) % 2 === 0 ? 'hose' : 'rib');

/// The waist, on every face around the body: cloth, the dark belt line with its buckle, the hem.
function waist(face, col, row, w) {
  if (row === BELT) return face === 'front' && (col === 3 || col === 4) ? 'buckle' : 'belt';
  if (row === 11) return 'shade';
  if (col === 0 || col === w - 1) return 'shade';
  return 'suit';
}

/// The filter tank on the back (columns 2 to 5, rows 2 to 7).
function tank(col, row) {
  if (col < 2 || col > 5 || row < 2 || row > 7) return null;
  if (row === 2) return col === 2 || col === 5 ? null : 'tankDark';
  if (row === 7 || row === 5) return 'tankDark';
  return ['tankDark', 'tankLight', 'tank', 'tankDark'][col - 2];
}

/// The hose on the back: out of the tank's head, down the wearer's right side and into its foot.
function hose(col, row) {
  const on = (col === 6 && row >= 1 && row <= 7) || (row === 1 && (col === 4 || col === 5));
  return on || (row === 8 && col === 5) ? ribbed(col, row) : null;
}

/// The jacket on the body.
function jacket(face, col, row, w) {
  if (face === 'top') return col >= 2 && col <= 5 && row >= 1 ? 'seam' : 'light';
  if (face === 'bottom') return 'shade';
  if (face === 'back') {
    const gear = hose(col, row) || tank(col, row);
    if (gear) return gear;
  }
  if (row === 0) return 'seam';
  if (row >= BELT) return waist(face, col, row, w);
  if (face === 'back') {
    // The harness the tank hangs in.
    if (col === 1) return 'strap';
    if (col === 0 || col === 7) return 'shade';
    return row === 1 ? 'light' : 'suit';
  }
  if (face === 'front') {
    if (col === 3) return 'seam';
    if (col === 4) return 'shade';
    // A pocket on each side of the zip.
    const pocket = col === 1 || col === 2 || col === 5 || col === 6;
    if (pocket && row === 3) return 'seam';
    if (pocket && row === 6) return 'shade';
    if (col === 0 || col === 7) return 'shade';
    return row === 1 ? 'light' : 'suit';
  }
  // The sides, with a seam down the middle.
  if (col === 1) return 'seam';
  return col === 2 ? 'shade' : 'suit';
}

/// The sleeve and the glove of the right arm.
function arm(face, col, row) {
  if (face === 'top') return 'light';
  if (face === 'bottom') return 'gloveDark';
  if (row === 8) return 'seam';
  if (row === 9) return 'gloveDark';
  if (row > 9) return face === 'front' && col === 1 ? 'gloveLight' : 'glove';
  if (row === 2) return 'shade';
  if (face === 'right' && col === 1) return 'seam';
  if (face === 'back' && (row === 4 || row === 5) && (col === 1 || col === 2)) return 'shade';
  if (row < 2) return 'light';
  return col === 0 || col === 3 ? 'shade' : 'suit';
}

/// The right leg of the trousers.
function trouser(face, col, row) {
  if (face === 'top') return 'shade';
  if (face === 'bottom') return 'shade';
  if (face === 'right' && col === 1) return 'seam';
  if (row === 9) return 'seam';
  if (row > 9) return 'shade';
  // The inner edge, so the two legs stay two.
  if ((face === 'front' && col === 3) || (face === 'back' && col === 0)) return 'shade';
  if (face === 'front') {
    // The knee patch.
    if (row === 4 || row === 7) return 'seam';
    if (row === 5 || row === 6) return 'shade';
    return col === 1 ? 'light' : 'suit';
  }
  if (row === 0) return 'shade';
  return col === 0 || col === 3 ? 'shade' : 'suit';
}

/// The boot on the bottom rows of the right leg, and its sole.
function boot(face, col, row) {
  if (face === 'bottom') return 'sole';
  if (face === 'top' || row < 12 - SHOE_ROWS) return null;
  if (row === 12 - SHOE_ROWS) return face === 'front' && (col === 1 || col === 2) ? 'buckle' : 'bandLight';
  return 'band';
}

/// The hood and its visor, for the dead man only.
function hood(face, col, row) {
  if (face === 'bottom') return 'shade';
  if (face === 'top') return col === 3 || col === 4 ? 'shade' : 'light';
  if (face === 'front') {
    // The breathing filter under the visor.
    if (row >= 6 && col >= 3 && col <= 4) return row === 6 ? 'tankLight' : 'tankDark';
    if (row >= 2 && row <= 5 && col >= 1 && col <= 6) {
      if ((row === 2 && (col === 2 || col === 3)) || (row === 3 && col === 2)) return 'glint';
      return 'glass';
    }
    if (row >= 1 && row <= 6 && col >= 0 && col <= 7) return 'rim';
    return 'suit';
  }
  if (face === 'right' && row === 6 && col >= 2) return ribbed(col, row);
  if (face === 'right' && row === 7 && col === 2) return ribbed(col, row);
  if (face === 'back' && col === 6 && row >= 6) return ribbed(col, row);
  if (face === 'back') return col === 3 || col === 4 ? 'shade' : row === 7 ? 'seam' : 'suit';
  if (row === 7) return 'seam';
  return 'suit';
}

/// The armour's boxes (a 64 x 32 layer: the game draws the left arm and leg as the right ones mirrored).
const HEAD = box(0, 0, 8, 8, 8);
const BODY = box(16, 16, 8, 12, 4);
const ARM = box(40, 16, 4, 12, 4);
const LEG = box(0, 16, 4, 12, 4);

/// The two armour layers: the jacket with the boots, and the trousers with their belt.
function layers() {
  const humanoid = canvas(64, 32);
  paint(humanoid, BODY, jacket);
  paint(humanoid, ARM, arm);
  paint(humanoid, LEG, boot);
  const leggings = canvas(64, 32);
  paint(leggings, LEG, trouser);
  paint(leggings, BODY, (face, col, row, w) => {
    if (face === 'bottom') return 'shade';
    if (face === 'top' || row < 12 - WAIST_ROWS) return null;
    return waist(face, col, row, w);
  });
  return { humanoid, leggings };
}

/// The dead man's whole skin, 64 x 64, the wide model: the suit with its hood.
function skin() {
  const on = canvas(64, 64);
  const leg = (face, col, row) => boot(face, col, row) || trouser(face, col, row);
  paint(on, HEAD, hood);
  paint(on, BODY, jacket);
  paint(on, ARM, arm);
  paint(on, LEG, leg);
  // The left limbs have places of their own in a 64 x 64 skin.
  paint(on, box(32, 48, 4, 12, 4), arm, true);
  paint(on, box(16, 48, 4, 12, 4), leg, true);
  // The tank, its hose and the breathing filter stand out, on the outer layer.
  paint(on, box(16, 32, 8, 12, 4), (face, col, row) => (face === 'back' ? hose(col, row) || tank(col, row) : null));
  paint(on, box(32, 0, 8, 8, 8), (face, col, row) =>
    face === 'front' && row >= 6 && col >= 3 && col <= 4 ? (row === 6 ? 'tankLight' : 'tankDark') : null,
  );
  return on;
}

/// The three pieces' item pictures, 16 x 16.
const LETTERS = {
  o: 'seam',
  y: 'suit',
  l: 'light',
  d: 'shade',
  b: 'belt',
  k: 'buckle',
  g: 'glove',
  G: 'gloveDark',
  r: 'bandLight',
  R: 'band',
  s: 'sole',
};
const ICONS = {
  hazmat_jacket: [
    '................',
    '.....oo..oo.....',
    '...oolloolloo...',
    '..oyylloollyyo..',
    '.oyyyyyodyyyyyo.',
    '.oyyoyyodyyoyyo.',
    '.oyyoddodddoyyo.',
    '.oyyoyyodyyoyyo.',
    '.oddoyyodyyoddo.',
    '.oGGobbkkbboGGo.',
    '.oggoyyodyyoggo.',
    '.oggoddodddoggo.',
    '..oo.oooooo.oo..',
    '................',
    '................',
    '................',
  ],
  hazmat_trousers: [
    '................',
    '...oooooooooo...',
    '...obbbkkbbbo...',
    '...olyyooyyyo...',
    '...olyyooyyyo...',
    '...olyyooyyyo...',
    '...olyo..olyo...',
    '...olyo..olyo...',
    '...oooo..oooo...',
    '...oddo..oddo...',
    '...oooo..oooo...',
    '...olyo..olyo...',
    '...oddo..oddo...',
    '...oooo..oooo...',
    '................',
    '................',
  ],
  hazmat_boots: [
    '................',
    '................',
    '................',
    '..oooo....oooo..',
    '..oyyo....oyyo..',
    '..oooo....oooo..',
    '..orro....orro..',
    '..orko....orko..',
    '..oRRo....oRRo..',
    '..oRRooo..oRRooo',
    '..oRRRRo..oRRRRo',
    '..osssso..osssso',
    '..oooooo..oooooo',
    '................',
    '................',
    '................',
  ],
};

function icon(rows) {
  if (rows.length !== 16) throw Error(`an icon is 16 rows, not ${rows.length}`);
  const on = canvas(16, 16);
  rows.forEach((row, y) => {
    if (row.length !== 16) throw Error(`icon row ${y} is ${row.length} wide`);
    [...row].forEach((letter, x) => {
      if (letter !== '.') on.put(x, y, LETTERS[letter] || letter);
    });
  });
  return on;
}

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

/// An 8-bit RGBA PNG of a canvas, no filter, deflate at level 9.
function png({ rgba, w, h }) {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(w, 0);
  header.writeUInt32BE(h, 4);
  header[8] = 8; // bits per channel
  header[9] = 6; // RGBA
  const rows = Buffer.alloc(h * (1 + w * 4));
  for (let y = 0; y < h; y++) rgba.copy(rows, y * (1 + w * 4) + 1, y * w * 4, (y + 1) * w * 4);
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk('IHDR', header),
    chunk('IDAT', zlib.deflateSync(rows, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/// Every file of the suit: its place under the suit's folder, and its bytes.
function files() {
  const suit = layers();
  return [
    ['entity/hazmat.png', png(skin())],
    ['entity/equipment/humanoid/hazmat.png', png(suit.humanoid)],
    ['entity/equipment/humanoid_leggings/hazmat.png', png(suit.leggings)],
    ...Object.entries(ICONS).map(([name, rows]) => [`item/${name}.png`, png(icon(rows))]),
  ];
}

/// A design picture: `views` side by side on a dark ground, each 16 x 32 skin pixels, enlarged. A part is
/// [source canvas, box, face, x, y, mirrored]; later parts cover earlier ones.
function sheet(views, scale) {
  const gap = 4;
  const w = (views.length * (16 + gap) - gap) * scale;
  const h = 32 * scale;
  const rgba = Buffer.alloc(w * h * 4);
  for (let i = 0; i < w * h; i++) rgba.set([38, 34, 28, 255], i * 4);
  const plot = (vx, vy, colour) => {
    if (colour[3] === 0) return;
    for (let dy = 0; dy < scale; dy++) {
      for (let dx = 0; dx < scale; dx++) rgba.set(colour, ((vy * scale + dy) * w + vx * scale + dx) * 4);
    }
  };
  views.forEach((parts, view) => {
    const left = view * (16 + gap);
    for (const [from, where, face, x, y, mirrored] of parts) {
      const [x0, y0, fw, fh] = faces(where)[face];
      for (let row = 0; row < fh; row++) {
        for (let col = 0; col < fw; col++) {
          const at = ((y0 + row) * from.w + x0 + (mirrored ? fw - 1 - col : col)) * 4;
          plot(left + x + col, y + row, from.rgba.subarray(at, at + 4));
        }
      }
    }
  });
  return { rgba, w, h };
}

/// The suit as a player wears it, front and back, the head a plain grey stand-in.
function worn(scale) {
  const { humanoid, leggings } = layers();
  const head = canvas(64, 32);
  for (const [x0, y0, w, h] of Object.values(faces(HEAD))) {
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) head.rgba.set([150, 150, 150, 255], ((y0 + y) * 64 + x0 + x) * 4);
  }
  return sheet(
    ['front', 'back'].map((face) => {
      // Seen from the front, the wearer's right is on the left of the picture; from the back, on the right.
      const [rightArm, leftArm, rightLeg, leftLeg] = face === 'front' ? [0, 12, 4, 8] : [12, 0, 8, 4];
      return [
        [head, HEAD, face, 4, 0, false],
        ...[leggings, humanoid].flatMap((layer) => [
          [layer, LEG, face, rightLeg, 20, false],
          [layer, LEG, face, leftLeg, 20, true],
          [layer, BODY, face, 4, 8, false],
        ]),
        [humanoid, ARM, face, rightArm, 8, false],
        [humanoid, ARM, face, leftArm, 8, true],
      ];
    }),
    scale,
  );
}

/// The dead man's skin, front and back, with its outer layer.
function standing(scale) {
  const on = skin();
  return sheet(
    ['front', 'back'].map((face) => {
      const [rightArm, leftArm, rightLeg, leftLeg] = face === 'front' ? [0, 12, 4, 8] : [12, 0, 8, 4];
      return [
        [on, HEAD, face, 4, 0, false],
        [on, box(32, 0, 8, 8, 8), face, 4, 0, false],
        [on, BODY, face, 4, 8, false],
        [on, box(16, 32, 8, 12, 4), face, 4, 8, false],
        [on, ARM, face, rightArm, 8, false],
        [on, box(32, 48, 4, 12, 4), face, leftArm, 8, false],
        [on, LEG, face, rightLeg, 20, false],
        [on, box(16, 48, 4, 12, 4), face, leftLeg, 20, false],
      ];
    }),
    scale,
  );
}

/// The three icons side by side, enlarged.
function iconSheet(scale) {
  const cells = Object.values(ICONS).map(icon);
  const w = (cells.length * 20 - 4) * scale;
  const h = 16 * scale;
  const rgba = Buffer.alloc(w * h * 4);
  for (let i = 0; i < w * h; i++) rgba.set([139, 139, 139, 255], i * 4);
  cells.forEach((cell, n) => {
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < 16 * scale; x++) {
        const at = (Math.floor(y / scale) * 16 + Math.floor(x / scale)) * 4;
        if (cell.rgba[at + 3]) rgba.set(cell.rgba.subarray(at, at + 4), (y * w + n * 20 * scale + x) * 4);
      }
    }
  });
  return { rgba, w, h };
}

function write(folder, list) {
  for (const [name, bytes] of list) {
    const file = path.join(folder, name);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, bytes);
    console.log(`${name} ${bytes.length} bytes`);
  }
}

if (require.main === module) {
  const [first, second] = process.argv.slice(2);
  if (first === '--pictures') {
    if (!second) throw Error('usage: node suit-textures.cjs --pictures <folder>');
    write(second, [
      ['suit-front-back.png', png(worn(16))],
      ['dead-man.png', png(standing(16))],
      ['icons.png', png(iconSheet(12))],
    ]);
  } else {
    write(first || path.join(__dirname, 'textures'), files());
  }
}

module.exports = { files, layers, skin, ICONS, SHOE_ROWS };
