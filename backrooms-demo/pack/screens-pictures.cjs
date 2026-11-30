'use strict';
// Draws the pictures of the screens' look (design/items-and-inventory.md) into
// design/pictures/screens/:
//   hotbar.png        the hotbar as the pack ships it (the sprites of screens-sprites.cjs, enlarged
//                     five times), over the game's own layout in plain grey
//   inventory.png     the inventory screen made of the drawn screen and slot marks
//                     (screens-sprites.cjs), with the juice in two slots, enlarged four times
//   travel-menu.png   the chest screen as the travel menu shows it (one row), enlarged four times
//   descriptions.png  the description boxes made of the drawn sprites, nine-sliced as the client
//                     does, for three items in English and one in Turkish, enlarged three times
// The screens and boxes are in the pack (the tool has since moved); no client has drawn them yet. The
// words the client writes itself ("Crafting", "Inventory", a menu's title) and the item names are
// set in a small pixel font drawn here (5 x 7, with the marks Turkish needs), not the game's font;
// no font file is read.
//
//   node screens-pictures.cjs        writes the files
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');
const { SPRITES, PENDING_SPRITES, PENDING_TEXTURES, KINDS, Picture, SLOT, EDGE, DIM, YELLOW } = require('./screens-sprites.cjs');

const OUT = path.join(__dirname, '..', '..', 'design', 'pictures', 'screens');
const sprite = (name) => [...SPRITES, ...PENDING_SPRITES].find(([n]) => n === name)[1]();
const screen = (name) => PENDING_TEXTURES.find(([n]) => n === name)[1]();

/// Reads one of the pack's own pictures (8-bit RGBA, as the pack's scripts write them).
function readPng(file) {
  const d = fs.readFileSync(file);
  let i = 8;
  let w = 0;
  let h = 0;
  const idat = [];
  while (i < d.length) {
    const len = d.readUInt32BE(i);
    const type = d.toString('latin1', i + 4, i + 8);
    const body = d.subarray(i + 8, i + 8 + len);
    if (type === 'IHDR') {
      [w, h] = [body.readUInt32BE(0), body.readUInt32BE(4)];
      if (body[8] !== 8 || body[9] !== 6) throw Error(`${file}: not 8-bit RGBA`);
    }
    if (type === 'IDAT') idat.push(body);
    i += 12 + len;
  }
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const p = new Picture(w, h);
  const stride = w * 4;
  let prev = Buffer.alloc(stride);
  for (let y = 0; y < h; y++) {
    const kind = raw[y * (stride + 1)];
    const line = Buffer.from(raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1)));
    for (let x = 0; x < stride; x++) {
      const a = x >= 4 ? line[x - 4] : 0;
      const b = prev[x];
      const c = x >= 4 ? prev[x - 4] : 0;
      const pa = Math.abs(b - c);
      const pb = Math.abs(a - c);
      const pc = Math.abs(a + b - 2 * c);
      const paeth = pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
      line[x] = (line[x] + [0, a, b, (a + b) >> 1, paeth][kind]) & 255;
    }
    p.px.set(line, y * stride);
    prev = line;
  }
  return p;
}

/// A picture scaled down to `w` x `h` by taking the nearest pixel (an item's icon into 16 x 16).
function shrink(src, w, h) {
  const p = new Picture(w, h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = (Math.floor((y * src.h) / h) * src.w + Math.floor((x * src.w) / w)) * 4;
      p.px.set(src.px.subarray(i, i + 4), (y * w + x) * 4);
    }
  }
  return p;
}

/// A part of a picture, from (x, y), `w` x `h`.
function part(src, x0, y0, w, h) {
  const p = new Picture(w, h);
  for (let y = 0; y < h; y++) p.px.set(src.px.subarray(((y0 + y) * src.w + x0) * 4, ((y0 + y) * src.w + x0 + w) * 4), y * w * 4);
  return p;
}

/// A sprite nine-sliced to `w` x `h` as the client does it: the corners kept, the edges and the
/// middle stretched (the drawn sprites are one colour along an edge, so stretching and tiling look
/// the same).
function nineSlice(src, border, w, h) {
  const p = new Picture(w, h);
  const from = (x, size, whole) => (x < border ? x : x >= size - border ? whole - (size - x) : border + Math.floor(((x - border) * (whole - 2 * border)) / (size - 2 * border)));
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = (from(y, h, src.h) * src.w + from(x, w, src.w)) * 4;
      p.px.set(src.px.subarray(i, i + 4), (y * w + x) * 4);
    }
  }
  return p;
}

// ---- the font: rows from the top of a capital to the baseline, then two rows under it ----
const GLYPHS = {
  A: ['.###.', '#...#', '#...#', '#####', '#...#', '#...#', '#...#'],
  B: ['####.', '#...#', '#...#', '####.', '#...#', '#...#', '####.'],
  C: ['.###.', '#...#', '#....', '#....', '#....', '#...#', '.###.'],
  D: ['####.', '#...#', '#...#', '#...#', '#...#', '#...#', '####.'],
  E: ['#####', '#....', '#....', '####.', '#....', '#....', '#####'],
  F: ['#####', '#....', '#....', '####.', '#....', '#....', '#....'],
  G: ['.###.', '#...#', '#....', '#.###', '#...#', '#...#', '.####'],
  H: ['#...#', '#...#', '#...#', '#####', '#...#', '#...#', '#...#'],
  I: ['###', '.#.', '.#.', '.#.', '.#.', '.#.', '###'],
  J: ['..###', '...#.', '...#.', '...#.', '...#.', '#..#.', '.##..'],
  K: ['#...#', '#..#.', '#.#..', '##...', '#.#..', '#..#.', '#...#'],
  L: ['#....', '#....', '#....', '#....', '#....', '#....', '#####'],
  M: ['#...#', '##.##', '#.#.#', '#.#.#', '#...#', '#...#', '#...#'],
  N: ['#...#', '##..#', '#.#.#', '#..##', '#...#', '#...#', '#...#'],
  O: ['.###.', '#...#', '#...#', '#...#', '#...#', '#...#', '.###.'],
  P: ['####.', '#...#', '#...#', '####.', '#....', '#....', '#....'],
  Q: ['.###.', '#...#', '#...#', '#...#', '#.#.#', '#..#.', '.##.#'],
  R: ['####.', '#...#', '#...#', '####.', '#.#..', '#..#.', '#...#'],
  S: ['.####', '#....', '#....', '.###.', '....#', '....#', '####.'],
  T: ['#####', '..#..', '..#..', '..#..', '..#..', '..#..', '..#..'],
  U: ['#...#', '#...#', '#...#', '#...#', '#...#', '#...#', '.###.'],
  V: ['#...#', '#...#', '#...#', '#...#', '#...#', '.#.#.', '..#..'],
  W: ['#...#', '#...#', '#...#', '#.#.#', '#.#.#', '##.##', '#...#'],
  X: ['#...#', '#...#', '.#.#.', '..#..', '.#.#.', '#...#', '#...#'],
  Y: ['#...#', '#...#', '.#.#.', '..#..', '..#..', '..#..', '..#..'],
  Z: ['#####', '....#', '...#.', '..#..', '.#...', '#....', '#####'],
  a: ['.....', '.....', '.###.', '....#', '.####', '#...#', '.####'],
  b: ['#....', '#....', '####.', '#...#', '#...#', '#...#', '####.'],
  c: ['.....', '.....', '.###.', '#...#', '#....', '#...#', '.###.'],
  d: ['....#', '....#', '.####', '#...#', '#...#', '#...#', '.####'],
  e: ['.....', '.....', '.###.', '#...#', '#####', '#....', '.###.'],
  f: ['..##', '.#..', '####', '.#..', '.#..', '.#..', '.#..'],
  g: ['.....', '.....', '.####', '#...#', '#...#', '#...#', '.####', '....#', '.###.'],
  h: ['#....', '#....', '####.', '#...#', '#...#', '#...#', '#...#'],
  i: ['#', '.', '#', '#', '#', '#', '#'],
  j: ['..#', '...', '..#', '..#', '..#', '..#', '..#', '..#', '##.'],
  k: ['#...', '#...', '#..#', '#.#.', '##..', '#.#.', '#..#'],
  l: ['#', '#', '#', '#', '#', '#', '#'],
  m: ['.....', '.....', '##.#.', '#.#.#', '#.#.#', '#.#.#', '#.#.#'],
  n: ['.....', '.....', '####.', '#...#', '#...#', '#...#', '#...#'],
  o: ['.....', '.....', '.###.', '#...#', '#...#', '#...#', '.###.'],
  p: ['.....', '.....', '####.', '#...#', '#...#', '#...#', '####.', '#....', '#....'],
  q: ['.....', '.....', '.####', '#...#', '#...#', '#...#', '.####', '....#', '....#'],
  r: ['....', '....', '#.##', '##..', '#...', '#...', '#...'],
  s: ['.....', '.....', '.####', '#....', '.###.', '....#', '####.'],
  t: ['.#..', '.#..', '####', '.#..', '.#..', '.#..', '..##'],
  u: ['.....', '.....', '#...#', '#...#', '#...#', '#...#', '.####'],
  v: ['.....', '.....', '#...#', '#...#', '#...#', '.#.#.', '..#..'],
  w: ['.....', '.....', '#...#', '#...#', '#.#.#', '#.#.#', '.#.#.'],
  x: ['.....', '.....', '#...#', '.#.#.', '..#..', '.#.#.', '#...#'],
  y: ['.....', '.....', '#...#', '#...#', '#...#', '#...#', '.####', '....#', '.###.'],
  z: ['.....', '.....', '#####', '...#.', '..#..', '.#...', '#####'],
  0: ['.###.', '#...#', '#..##', '#.#.#', '##..#', '#...#', '.###.'],
  1: ['.#.', '##.', '.#.', '.#.', '.#.', '.#.', '###'],
  2: ['.###.', '#...#', '....#', '...#.', '..#..', '.#...', '#####'],
  3: ['####.', '....#', '....#', '.###.', '....#', '....#', '####.'],
  4: ['...#.', '..##.', '.#.#.', '#..#.', '#####', '...#.', '...#.'],
  5: ['#####', '#....', '####.', '....#', '....#', '#...#', '.###.'],
  6: ['.###.', '#....', '#....', '####.', '#...#', '#...#', '.###.'],
  7: ['#####', '....#', '...#.', '..#..', '..#..', '..#..', '..#..'],
  8: ['.###.', '#...#', '#...#', '.###.', '#...#', '#...#', '.###.'],
  9: ['.###.', '#...#', '#...#', '.####', '....#', '....#', '.###.'],
  ' ': ['...', '...', '...', '...', '...', '...', '...'],
  '.': ['.', '.', '.', '.', '.', '.', '#'],
  ',': ['..', '..', '..', '..', '..', '..', '.#', '#.'],
  ':': ['.', '.', '#', '.', '.', '.', '#'],
  ';': ['..', '..', '.#', '..', '..', '..', '.#', '#.'],
  '-': ['...', '...', '...', '###', '...', '...', '...'],
  '(': ['.#', '#.', '#.', '#.', '#.', '#.', '.#'],
  ')': ['#.', '.#', '.#', '.#', '.#', '.#', '#.'],
  "'": ['#', '#', '.', '.', '.', '.', '.'],
  '/': ['....#', '....#', '...#.', '..#..', '.#...', '#....', '#....'],
  _: ['....', '....', '....', '....', '....', '....', '....', '####'],
};
// A letter with a mark: its plain letter, and rows above the capital's top (the last of them is
// the row right above it) or under the baseline.
const MARKED = {
  ı: ['i', null, null, true],
  ü: ['u', ['.#.#.'], null],
  ö: ['o', ['.#.#.'], null],
  â: ['a', ['..#..', '.#.#.'], null],
  ğ: ['g', ['#...#', '.###.'], null],
  ş: ['s', null, ['..#..', '.#...']],
  ç: ['c', null, ['..#..', '.#...']],
  İ: ['I', ['.#.', '...'], null],
  Ü: ['U', ['.#.#.', '.....'], null],
  Ö: ['O', ['.#.#.', '.....'], null],
  Ş: ['S', null, ['..#..', '.#...']],
  Ç: ['C', null, ['..#..', '.#...']],
  Ğ: ['G', ['#...#', '.###.', '.....'], null],
};
const ABOVE = 3; // rows kept over a capital for marks
const LINE = ABOVE + 7 + 2 + 1; // a line's height in font pixels

/// The dots of a character as [x, y] with y 0 at the capital's top, and its width.
function glyph(ch) {
  let rows = GLYPHS[ch];
  let above = null;
  let under = null;
  if (!rows) {
    const marked = MARKED[ch];
    if (!marked) throw Error(`the font has no "${ch}"`);
    rows = GLYPHS[marked[0]];
    [, above, under] = marked;
    if (marked[3]) rows = rows.map((r, i) => (i < 2 ? '.' : r));
  }
  const dots = [];
  const read = (list, y0) => list.forEach((row, y) => [...row].forEach((c, x) => c === '#' && dots.push([x, y0 + y])));
  read(rows, 0);
  // A small letter's mark sits in the two rows over its body; a capital's above the capital.
  const small = rows[0].replace(/\./g, '') === '' && rows[1].replace(/\./g, '') === '';
  if (above) read(above, (small ? 1 : 0) - above.length);
  if (under) read(under, 7);
  return { dots, width: rows[0].length };
}

function textWidth(text, scale, bold = false) {
  let w = 0;
  for (const ch of text) w += (glyph(ch).width + 1 + (bold ? 1 : 0)) * scale;
  return w - scale;
}

/// Writes one line; (x, y) is the left end of the capitals' top row. Italic leans the letters
/// (the rows nearer the top stand further right); bold draws each letter twice, one pixel apart.
function text(p, x, y, scale, string, rgb, { italic = false, bold = false } = {}) {
  for (const ch of string) {
    const g = glyph(ch);
    for (const [dx, dy] of g.dots) {
      const lean = italic ? Math.round(((6 - dy) * scale) / 4) : 0;
      for (const b of bold ? [0, 1] : [0]) {
        const px = x + (dx + b) * scale + lean;
        p.box(px, y + dy * scale, px + scale - 1, y + (dy + 1) * scale - 1, rgb, 255, 'put');
      }
    }
    x += (g.width + 1 + (bold ? 1 : 0)) * scale;
  }
  return x;
}

const WHITE = [0xff, 0xff, 0xff];
const PAGE = [0x0c, 0x0b, 0x0a];
const NOTE = [0x9a, 0x94, 0x84];

function save(name, p) {
  fs.mkdirSync(OUT, { recursive: true });
  const png = p.png();
  fs.writeFileSync(path.join(OUT, name), png);
  console.log(`${name} ${p.w} x ${p.h}, ${png.length} bytes`);
}

// ---- 1: the hotbar ----
function hotbarPicture() {
  const S = 5;
  const p = new Picture(40 + (29 + 182 + 29) * S + 40, 520);
  p.box(0, 0, p.w - 1, p.h - 1, PAGE);
  const left = 40 + 29 * S;

  text(p, 40, 28, 3, 'The hotbar as the pack ships it', WHITE);
  text(p, 40, 62, 2, 'hud/hotbar 182 x 22, hud/hotbar_selection 24 x 23 (slot 3 chosen),', NOTE);
  text(p, 40, 86, 2, 'hud/hotbar_offhand_left 29 x 24 (shown only while the off hand holds a thing)', NOTE);
  const top = 130;
  p.draw(sprite('hud/hotbar_offhand_left'), left - 29 * S, top - S, S);
  p.draw(sprite('hud/hotbar'), left, top, S);
  p.draw(sprite('hud/hotbar_selection'), left + (2 * 20 - 1) * S, top - S, S);

  // The game's own layout, in plain grey: the same boxes, nothing of the game's picture.
  const grey = (v) => [v, v, v];
  const y2 = 310;
  text(p, 40, y2 - 62, 3, "The game's own layout, in plain grey", WHITE);
  text(p, 40, y2 - 28, 2, 'the same sizes and places: the pack changes the look, not the layout', NOTE);
  const plain = (x, y, w) => {
    p.box(x, y, x + w * S - 1, y + 22 * S - 1, grey(0x6e));
    p.frame(x, y, x + w * S - 1, y + 22 * S - 1, grey(0x2c), 255, S);
  };
  const plainSlot = (x, y) => p.box(x, y, x + 16 * S - 1, y + 16 * S - 1, grey(0x8b));
  plain(left - 29 * S, y2, 22);
  plainSlot(left - 26 * S, y2 + 3 * S);
  plain(left, y2, 182);
  for (let i = 0; i < 9; i++) plainSlot(left + (3 + 20 * i) * S, y2 + 3 * S);
  p.frame(left + (2 * 20 - 1) * S, y2 - S, left + (2 * 20 + 23) * S - 1, y2 + 22 * S - 1, grey(0xe6), 255, 2 * S);

  // The slot under the pointer.
  const y3 = 470;
  text(p, 40, y3 - 8, 2, 'The slot under the pointer (container/slot_highlight_back and _front, 24 x 24):', NOTE);
  const sx = 40 + textWidth('The slot under the pointer (container/slot_highlight_back and _front, 24 x 24):', 2) + 24;
  const T = 3;
  for (let i = 0; i < 3; i++) {
    const x = sx + i * 18 * T;
    p.box(x, y3 - 30, x + 18 * T - 1, y3 - 30 + 18 * T - 1, EDGE);
    p.box(x + T, y3 - 30 + T, x + 17 * T - 1, y3 - 30 + 17 * T - 1, SLOT);
  }
  p.draw(sprite('container/slot_highlight_back'), sx + (18 - 3) * T, y3 - 30 - 3 * T, T);
  p.draw(sprite('container/slot_highlight_front'), sx + (18 - 3) * T, y3 - 30 - 3 * T, T);
  save('hotbar.png', p);
}

// ---- 2: the inventory and the travel menu ----
const CLIENT_GREY = [0x40, 0x40, 0x40]; // what the client writes its own words in
const NOT_YET = 'in the pack since 2026-11-12; not yet seen in a client';

function inventoryPicture() {
  const S = 4;
  const [W, H] = [176, 166];
  const [ox, oy] = [48, 40];
  const p = new Picture(W * S + 2 * ox, H * S + oy + 76);
  p.box(0, 0, p.w - 1, p.h - 1, PAGE);
  p.draw(part(screen('gui/container/inventory'), 0, 0, W, H), ox, oy, S);
  // The marks the client draws in the empty armour and off-hand slots.
  ['helmet', 'chestplate', 'leggings', 'boots'].forEach((name, i) => p.draw(sprite(`container/slot/${name}`), ox + 8 * S, oy + (8 + 18 * i) * S, S));
  p.draw(sprite('container/slot/shield'), ox + 77 * S, oy + 62 * S, S);
  // The juice in the hotbar's first slot and in the backpack.
  const juice = shrink(readPng(path.join(__dirname, 'textures', 'item', 'juice.png')), 16, 16);
  for (const [x, y] of [[8, 142], [44, 84]]) p.draw(juice, ox + x * S, oy + y * S, S);
  // The word the client writes itself, in its dark grey (here in our pixel font).
  text(p, ox + 97 * S, oy + 6 * S, S, 'Crafting', CLIENT_GREY);
  const note = (x, y, string) => text(p, ox + x * S, oy + y * S, 2, string, NOTE);
  note(28, 36, 'the player');
  text(p, ox, oy + H * S + 18, 2, 'The inventory as the pack will ship it, 176 x 166, four times enlarged.', WHITE);
  text(p, ox, oy + H * S + 44, 2, NOT_YET, YELLOW);
  save('inventory.png', p);
}

function travelMenuPicture() {
  const S = 4;
  const rows = 1;
  const W = 176;
  const top = 17 + rows * 18;
  const [ox, oy] = [48, 40];
  const H = top + 96;
  const p = new Picture(W * S + 2 * ox, H * S + oy + 100);
  p.box(0, 0, p.w - 1, p.h - 1, PAGE);
  // As the client draws it: the top cut after the last row of the menu, the player's part under it.
  const chest = screen('gui/container/generic_54');
  p.draw(part(chest, 0, 0, W, top), ox, oy, S);
  p.draw(part(chest, 0, 126, W, 96), ox, oy + top * S, S);
  // The menu's title in the light grey asked of the game, the label the client's.
  text(p, ox + 8 * S, oy + 6 * S, S, 'Backrooms - Levels', [0xaa, 0xaa, 0xaa]);
  text(p, ox + 8 * S, oy + (top + 3) * S, S, 'Inventory', CLIENT_GREY);
  const juice = shrink(readPng(path.join(__dirname, 'textures', 'item', 'juice.png')), 16, 16);
  p.draw(juice, ox + 8 * S, oy + (top + 72) * S, S);
  text(p, ox, oy + H * S + 18, 2, 'The travel menu (one row) as the pack will ship it, four times enlarged.', WHITE);
  text(p, ox, oy + H * S + 44, 2, 'The same picture serves every menu of one to six rows.', NOTE);
  text(p, ox, oy + H * S + 70, 2, NOT_YET, YELLOW);
  save('travel-menu.png', p);
}

// ---- 3: the description box ----
const KIND = { SUPPLY: [0xe8, 0xc5, 0x47], TOOL: [0xa3, 0xb1, 0x8a], KEEPSAKE: [0x9a, 0x9a, 0x9a], ALET: [0xa3, 0xb1, 0x8a] };
// Each item's four parts; a line is at most 40 characters, broken by hand.
const ITEMS = [
  { name: 'Forgotten Fruit Juice', flavour: ['Sweet, flat, a little too old.'], use: ['Use: Drink it. It fills your bar again.'], kind: 'SUPPLY' },
  { name: 'Wind Charge', flavour: ['It hums in your hand.'], use: ['Use: Stand under the hole in the wall', 'and throw it at your feet.'], kind: 'TOOL' },
  { name: 'Old Note', flavour: ['It only says: the exits keep moving.'], use: ['Use: Nothing. It is yours until you', 'leave.'], kind: 'KEEPSAKE' },
  { name: 'Rüzgâr Yükü', flavour: ['Elinde uğulduyor.'], use: ['Kullanım: Duvardaki deliğin altında dur', 've ayaklarına fırlat.'], kind: 'ALET' },
];

const STYLE = { SUPPLY: 'supply', TOOL: 'tool', KEEPSAKE: 'keepsake', ALET: 'tool' };

/// One description box at (x, y) of the page, `S` times enlarged, as the client lays it out: the
/// text's lines 10 apart (2 more after the name), the box's ground and frame nine-sliced over the
/// text's box grown by 12 on each side. Returns its outer size on the page.
function descriptionBox(p, x, y, item, S) {
  const lines = [
    [item.name, WHITE, {}],
    null,
    ...item.flavour.map((l) => [l, [0x8c, 0x8c, 0x8c], { italic: true }]),
    null,
    ...item.use.map((l) => [l, [0xa6, 0xa6, 0xa6], {}]),
    null,
    [item.kind, KIND[item.kind], { bold: true }],
  ];
  for (const l of lines) if (l && [...l[0]].length > 40) throw Error(`longer than 40: ${l[0]}`);
  // The text's box in the screen's pixels (our font is a little wider than the game's).
  // An italic line leans: its top row stands two pixels further right.
  const w = Math.max(...lines.filter(Boolean).map(([t, , how]) => textWidth(t, 1, how.bold) + (how.italic ? 2 : 0)));
  const h = lines.length * 10 + 2 - 2;
  const style = STYLE[item.kind];
  const ground = nineSlice(sprite(`tooltip/backrooms_${style}_background`), 9, w + 24, h + 24);
  const frame = nineSlice(sprite(`tooltip/backrooms_${style}_frame`), 10, w + 24, h + 24);
  p.draw(ground, x, y, S);
  p.draw(frame, x, y, S);
  let ty = y + 12 * S;
  lines.forEach((l, i) => {
    if (l) {
      const [string, rgb, how] = l;
      const colon = string.indexOf(':');
      const tx = x + 12 * S;
      // Our font's capitals are 7 high; the game's line is 10: the letters sit one pixel down.
      const at = ty + S;
      if (string.startsWith('Use:') || string.startsWith('Kullanım:')) {
        const end = text(p, tx, at, S, string.slice(0, colon + 1), [0xd9, 0xd9, 0xd9]);
        text(p, end, at, S, string.slice(colon + 1), rgb);
      } else {
        text(p, tx, at, S, string, rgb, how);
      }
    }
    ty += (i === 0 ? 12 : 10) * S;
  });
  return [(w + 24) * S, (h + 24) * S];
}

function descriptionsPicture() {
  const S = 3;
  const sizes = ITEMS.map((item) => descriptionBox(new Picture(1, 1), 0, 0, item, S));
  const bw = Math.max(...sizes.map(([w]) => w));
  const bh = Math.max(...sizes.map(([, h]) => h));
  const [gap, ox, oy] = [36, 40, 90];
  const p = new Picture(2 * ox + 2 * bw + gap, oy + 2 * (bh + 40) + 120);
  p.box(0, 0, p.w - 1, p.h - 1, PAGE);
  text(p, ox, 24, 3, 'An item under the pointer', WHITE);
  ITEMS.forEach((item, i) => {
    const x = ox + (i % 2) * (bw + gap);
    const y = oy + Math.floor(i / 2) * (bh + 40);
    text(p, x, y - 24, 2, `${['English', 'English', 'English', 'Turkish'][i]}, style backrooms_${STYLE[item.kind]}`, NOTE);
    descriptionBox(p, x, y, item, S);
  });
  const bottom = oy + 2 * (bh + 40) - 20;
  text(p, ox, bottom, 2, "the sprites tooltip/backrooms_KIND_background and _frame, nine-sliced as the client does;", NOTE);
  text(p, ox, bottom + 26, 2, 'three times enlarged; the letters are our pixel font, not the game\'s', NOTE);
  text(p, ox, bottom + 52, 2, NOT_YET, YELLOW);
  save('descriptions.png', p);
}

hotbarPicture();
inventoryPicture();
travelMenuPicture();
descriptionsPicture();
