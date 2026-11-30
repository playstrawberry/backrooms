'use strict';
// Draws the images and the letter sheet of Backrooms' windows (see
// design/platform-features.md) into the data folders of the market script `user_interface`,
// one per server: ui/game/, and ui/lobby/ where it is there (images/<name>.png, sheets/<name>.png and .json), and
// a picture of every window into design/pictures/ui/.
//
// Every pixel is computed here (our own drawing, in the look of our pack's chest screen), so the
// same script gives the same bytes. The letters are our own 5 x 7 pixel font, the one of
// backrooms-demo/pack/screens-pictures.cjs, with the marks French and Spanish need added.
//
//   node ui/make-images.cjs        writes the files
const fs = require('node:fs');
const path = require('node:path');
const { Picture, DARK, SLOT, EDGE, DIM, YELLOW, HOLLOW, DEEP } = require('../backrooms-demo/pack/screens-sprites.cjs');

const ROOT = __dirname;
const PICTURES = path.join(__dirname, '..', 'design', 'pictures', 'ui');

// ---- colours ----
const PAGE = [0x24, 0x22, 0x1d]; // a notebook's page: a shade lighter than the cover
const MARGIN = [0x3a, 0x32, 0x20]; // the page's margin line, a faded yellow
const PLATE = [0x2c, 0x29, 0x23]; // a button's plate
const PLATE_LIGHT = [0x3c, 0x38, 0x2f]; // its top and left edge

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
  '.': ['.', '.', '.', '.', '.', '.', '#'],
  ',': ['..', '..', '..', '..', '..', '..', '.#', '#.'],
  ':': ['.', '.', '#', '.', '.', '.', '#'],
  ';': ['..', '..', '.#', '..', '..', '..', '.#', '#.'],
  '-': ['...', '...', '...', '###', '...', '...', '...'],
  '–': ['....', '....', '....', '####', '....', '....', '....'],
  '(': ['.#', '#.', '#.', '#.', '#.', '#.', '.#'],
  ')': ['#.', '.#', '.#', '.#', '.#', '.#', '#.'],
  '[': ['##', '#.', '#.', '#.', '#.', '#.', '##'],
  ']': ['##', '.#', '.#', '.#', '.#', '.#', '##'],
  "'": ['#', '#', '.', '.', '.', '.', '.'],
  '/': ['....#', '....#', '...#.', '..#..', '.#...', '#....', '#....'],
  _: ['....', '....', '....', '....', '....', '....', '....', '####'],
  '?': ['.###.', '#...#', '....#', '...#.', '..#..', '.....', '..#..'],
  '¿': ['..#..', '.....', '..#..', '.#...', '#....', '#...#', '.###.'],
  '!': ['#', '#', '#', '#', '#', '.', '#'],
  '¡': ['#', '.', '#', '#', '#', '#', '#'],
  '·': ['.', '.', '.', '#', '.', '.', '.'],
  '+': ['.....', '..#..', '..#..', '#####', '..#..', '..#..', '.....'],
  '•': ['...', '...', '###', '###', '###', '...', '...'],
  // A narrow i with its mark in the rows over a small letter.
  í: ['..#', '.#.', '...', '.#.', '.#.', '.#.', '.#.'],
  ì: ['#..', '.#.', '...', '.#.', '.#.', '.#.', '.#.'],
  î: ['.#.', '#.#', '...', '.#.', '.#.', '.#.', '.#.'],
  ï: ['...', '#.#', '...', '.#.', '.#.', '.#.', '.#.'],
};
const ACUTE = ['...#.', '..#..'];
const GRAVE = ['.#...', '..#..'];
const CIRCUMFLEX = ['..#..', '.#.#.'];
const DIAERESIS = ['.#.#.'];
const TILDE = ['.##.#', '#..#.'];
const CEDILLA = ['..#..', '.#...'];
const breve = ['#...#', '.###.'];
// A capital's mark keeps one empty row above the capital.
const cap = (rows) => [...rows, '.....'];
// A letter with a mark: its plain letter, the rows above (the last of them right above the
// letter's body) and the rows under the baseline.
const MARKED = {
  ı: ['i', null, null, true],
  á: ['a', ACUTE, null],
  à: ['a', GRAVE, null],
  â: ['a', CIRCUMFLEX, null],
  ä: ['a', DIAERESIS, null],
  é: ['e', ACUTE, null],
  è: ['e', GRAVE, null],
  ê: ['e', CIRCUMFLEX, null],
  ë: ['e', DIAERESIS, null],
  ó: ['o', ACUTE, null],
  ò: ['o', GRAVE, null],
  ô: ['o', CIRCUMFLEX, null],
  ö: ['o', DIAERESIS, null],
  ú: ['u', ACUTE, null],
  ù: ['u', GRAVE, null],
  û: ['u', CIRCUMFLEX, null],
  ü: ['u', DIAERESIS, null],
  ñ: ['n', TILDE, null],
  ÿ: ['y', DIAERESIS, null],
  ç: ['c', null, CEDILLA],
  ş: ['s', null, CEDILLA],
  ğ: ['g', breve, null],
  Á: ['A', cap(ACUTE), null],
  À: ['A', cap(GRAVE), null],
  Â: ['A', cap(CIRCUMFLEX), null],
  Ä: ['A', cap(DIAERESIS), null],
  É: ['E', cap(ACUTE), null],
  È: ['E', cap(GRAVE), null],
  Ê: ['E', cap(CIRCUMFLEX), null],
  Ë: ['E', cap(DIAERESIS), null],
  Í: ['I', cap(['..#', '.#.']), null],
  Î: ['I', cap(['.#.', '#.#']), null],
  Ï: ['I', cap(['#.#']), null],
  Ó: ['O', cap(ACUTE), null],
  Ô: ['O', cap(CIRCUMFLEX), null],
  Ö: ['O', cap(DIAERESIS), null],
  Ú: ['U', cap(ACUTE), null],
  Ù: ['U', cap(GRAVE), null],
  Û: ['U', cap(CIRCUMFLEX), null],
  Ü: ['U', cap(DIAERESIS), null],
  Ñ: ['N', cap(TILDE), null],
  Ç: ['C', null, CEDILLA],
  Ş: ['S', null, CEDILLA],
  Ğ: ['G', cap(breve), null],
  İ: ['I', cap(['.#.']), null],
};
const ABOVE = 3; // rows kept over a capital for its mark
const BOX_W = 6; // a letter's box in the sheet: the widest letter and one empty column
const BOX_H = ABOVE + 7 + 2; // the rows over a capital, the capital, two rows under the baseline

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
  const small = rows[0].replace(/\./g, '') === '' && rows[1].replace(/\./g, '') === '';
  // A small letter's mark sits in the two rows over its body; a capital's above the capital.
  if (above) read(above, (small ? 1 : 0) - above.length);
  if (under) read(under, 7);
  return { dots, width: rows[0].length };
}

const has = (ch) => ch === ' ' || ch in GLYPHS || ch in MARKED;

/// Every letter the sheet holds: what the font draws (the letters of English, French, Spanish
/// and Turkish, the digits, the signs the windows use), sixteen in a row.
const LETTERS = [
  ...'ABCDEFGHIJKLMNOPQRSTUVWXYZ',
  ...'abcdefghijklmnopqrstuvwxyz',
  ...'0123456789',
  ...".,:;-–()[]'/_?¿!¡·•+",
  ...'ÁÀÂÄÉÈÊËÍÎÏÓÔÖÚÙÛÜÑÇŞĞİ',
  ...'áàâäéèêëíìîïóòôöúùûüñÿçşğı',
];
const PER_ROW = 16;

function sheet() {
  const rows = Math.ceil(LETTERS.length / PER_ROW);
  const p = new Picture(PER_ROW * BOX_W, rows * BOX_H);
  const names = [];
  LETTERS.forEach((ch, i) => {
    const bx = (i % PER_ROW) * BOX_W;
    const by = Math.floor(i / PER_ROW) * BOX_H;
    for (const [dx, dy] of glyph(ch).dots) p.set(bx + dx, by + ABOVE + dy, [0xff, 0xff, 0xff]);
  });
  for (let r = 0; r < rows; r++) names.push(LETTERS.slice(r * PER_ROW, (r + 1) * PER_ROW).join('').padEnd(PER_ROW, ' '));
  return { png: p, json: { rows: names, space: 3 } };
}

// ---- the windows ----
// Every window has six rows: so all of them stand in the same place on the
// screen, and the band under the game's word "Inventory" has one place. A chest window of six rows
// is 176 x 222; slot n's 18 x 18 cell is at x = 7 + 18 x (n % 9), y = 17 + 18 x (n / 9). Under the
// menu's rows the game draws its own part: the word "Inventory" at (8, 128), the items of the
// player's slots at y 139, 157 and 175 and those of his hotbar at y 197.
const W = 176;
const ROWS = 6;
const height = (rows) => 114 + 18 * rows;
const H = height(ROWS);
// The canvas every client shows at every interface scale: 320 x 240 centred on the window (the
// script's README, "Larger than the chest"). Everything of a look lies inside it.
const CANVAS = { x: -72, y: (H - 240) / 2, w: 320, h: 240 };
// Where the game writes its word "Inventory" in its grey (#404040): x 8, line y H - 94. With the
// word "hidden" the script paints a band of that grey at x 8 to 167, from 3 above the line to 8 below
// it, which shows as a grey bar across a dark page. So the looks keep the word ("shown"): it is
// written in dark grey on the dark page, faint, until the server can drop it without the band.
// Nothing of ours lies there.
const CLIENT_GREY = [0x40, 0x40, 0x40];
const BAND = { x1: 8, y1: H - 97, x2: 167, y2: H - 86 };

// The two panels, each over the whole window, the player's slots included (no "Inventory", one large
// picture). Where each lies (window pixels) and the box its texts keep to.
const PANELS = {
  notebook: { x: -24, y: CANVAS.y, w: 224, h: 240, text: { x1: -6, x2: 189 } },
  window: { x: -16, y: CANVAS.y, w: 208, h: 240, text: { x1: -11, x2: 186 } },
};

// The notes' paper: a note read with a right click opens as the sheet itself, held up
// over the menu's rows, its lines written on the pad's rules. Wider than the window, because the
// letters cannot get smaller and the longest note (the Manila Room's, in French) needs nine lines of
// 212 pixels (about 40 letters; ten at 200, eleven at 190); no higher than the rows, because the
// game draws the items the player carries over everything under them. The sheet covers the menu's
// rows whole (so no slot shows around it) and ends above the game's word "Inventory"; his own slots
// stay as every chest shows them. `note_paper` is a sheet torn off a pad (the note on the Manila
// Room's table), `note_pinned` a whole sheet with a red pin at its top (the notes on Level 4's wall
// and the survey's notice on Level 188).
const NOTE = {
  x: -34, // the sheet's left edge, window pixels: the sheet centred on the canvas
  y: -6, // its top
  w: 246, // the image: the sheet and its shadow
  h: 131,
  right: 209, // the sheet's right edge (its shadow two further)
  bottom: 122, // its bottom edge: above "Inventory" (its box from y 125)
  margin: -16, // the pad's red margin line; the lines from 6 right of it to 8 from the edge
  first: 3, // the top of the first line's letter box (letters 12 high need y >= 1)
  pitch: 11, // one line to the next: a capital, two rows under the baseline, two between
  lines: 10, // ten rules: the last line's lowest pixel is nine above the sheet's edge
};
// A rule lies right under the baseline of its line (descenders cross it, as on a pad).
const ruleY = (k) => NOTE.first + ABOVE + 7 + NOTE.pitch * k;
PANELS.note_paper = { x: NOTE.x, y: NOTE.y, w: NOTE.w, h: NOTE.h, text: { x1: NOTE.margin + 6, x2: NOTE.right - 8 } };
PANELS.note_pinned = PANELS.note_paper;

const PAGE_EDGE = [0x30, 0x2d, 0x26]; // the edges of the pages under the open one
const GRID = [0x29, 0x27, 0x21]; // the page's survey grid, faint
const RIBBON_DARK = [0x6e, 0x5f, 0x24];

function slotCell(p, x, y) {
  p.box(x - 1, y - 1, x + 16, y + 16, EDGE);
  p.box(x, y, x + 15, y + 15, SLOT);
}

/// The outline of a window's part: dark, its corners cut, the thin yellow line on top.
function part(p, x1, y1, x2, y2, fill, { top = true } = {}) {
  p.box(x1, y1, x2, y2, fill);
  p.box(x1, y1, x1, y2, EDGE);
  p.box(x2, y1, x2, y2, EDGE);
  p.box(x1 + 1, y2, x2 - 1, y2, EDGE);
  p.set(x1, y2, fill, 0);
  p.set(x2, y2, fill, 0);
  if (top) {
    p.box(x1 + 1, y1, x2 - 1, y1, DIM);
    p.set(x1, y1, fill, 0);
    p.set(x2, y1, fill, 0);
  }
}

/// The player's own part of every window: the same as on the pack's chest screen.
function playerPart(p, rows) {
  const top = 18 * rows + 17;
  part(p, 0, top, W - 1, height(rows) - 1, DARK, { top: false });
  p.box(7, top + 1, 168, top + 1, EDGE);
  for (let r = 0; r < 3; r++) for (let c = 0; c < 9; c++) slotCell(p, 8 + 18 * c, 18 * rows + 31 + 18 * r);
  for (let c = 0; c < 9; c++) slotCell(p, 8 + 18 * c, 18 * rows + 89);
}

/// The chest window as our pack draws it (its chest screen): what the panels lie on.
/// Only the pictures draw it; the game draws its own.
function chestWindow() {
  const p = new Picture(W, H);
  part(p, 0, 0, W - 1, 18 * ROWS + 16, DARK);
  for (let r = 0; r < ROWS; r++) for (let c = 0; c < 9; c++) slotCell(p, 8 + 18 * c, 18 + 18 * r);
  playerPart(p, ROWS);
  return p;
}

/// The field notebook, over the whole window: a worn cover with its spine and stitching on the
/// left, the open page with the survey's faint grid (on the slots' lines) and a faded margin line,
/// the edges of the pages under it and the yellow ribbon over the top edge.
function notebookPanel() {
  const { x: ox, y: oy, w, h } = PANELS.notebook;
  const p = new Picture(w, h);
  const X = (wx) => wx - ox;
  const Y = (wy) => wy - oy;
  // The cover, its corners worn round.
  p.box(0, 0, w - 1, h - 1, DARK);
  p.frame(0, 0, w - 1, h - 1, EDGE);
  for (const [x, y] of [[0, 0], [1, 0], [0, 1], [w - 1, 0], [w - 2, 0], [w - 1, 1], [0, h - 1], [1, h - 1], [0, h - 2], [w - 1, h - 1], [w - 2, h - 1], [w - 1, h - 2]]) {
    p.set(x, y, DARK, 0);
  }
  p.set(1, 1, EDGE);
  p.set(w - 2, 1, EDGE);
  p.set(1, h - 2, EDGE);
  p.set(w - 2, h - 2, EDGE);
  // The spine and its stitching.
  p.box(1, 2, 9, h - 3, DEEP);
  p.box(10, 1, 10, h - 2, EDGE);
  for (let y = 5; y < h - 5; y += 4) p.set(6, y, HOLLOW);
  // The pages: the edges of those under the open one, then the open page.
  const [x1, x2, y1, y2] = [X(-10), X(193), Y(-4), Y(225)];
  p.box(x1 + 1, y1 + 2, x2 + 2, y2 + 2, PAGE_EDGE);
  p.box(x1 + 1, y2 + 1, x2 + 1, y2 + 1, EDGE);
  p.box(x2 + 1, y1 + 1, x2 + 1, y2, EDGE);
  p.box(x1, y1, x2, y2, PAGE);
  // The grid: a line every 9 pixels, on the lines of the slots.
  for (let y = y1 + 1; y < y2; y++) for (let x = x1 + 1; x < x2; x++) {
    if ((x + ox - 7) % 9 === 0 || (y + oy - 17) % 9 === 0) p.set(x, y, GRID);
  }
  // The margin line.
  p.box(X(1), y1, X(1), y2, MARGIN);
  // The ribbon: hangs from the cover's top over the page's right margin, cut in a notch.
  const [r1, r2] = [X(178), X(181)];
  const end = Y(14); // above the first line of text
  for (let y = 0; y <= end; y++) for (let x = r1; x <= r2; x++) p.set(x, y, DIM);
  p.set(r1 + 1, end, PAGE);
  p.set(r1 + 2, end, PAGE);
  p.set(r1 + 1, end - 1, RIBBON_DARK);
  p.set(r1 + 2, end - 1, RIBBON_DARK);
  p.box(r2 + 1, y1, r2 + 1, end - 1, RIBBON_DARK);
  // A worn spot on the cover's lower right corner.
  for (const [x, y] of [[w - 4, h - 3], [w - 3, h - 4], [w - 5, h - 3]]) p.set(x, y, [0x24, 0x22, 0x1e]);
  return p;
}

/// The panel of the screens, over the whole window: dark, outlined, its corners cut, the thin
/// yellow line on top.
function windowPanel() {
  const { w, h } = PANELS.window;
  const p = new Picture(w, h);
  part(p, 0, 0, w - 1, h - 1, DARK);
  p.box(1, h - 1, w - 2, h - 1, EDGE);
  return p;
}

/// A button's plate, `cols` cells wide and `rows` high: lighter than the panel, a light top and
/// left edge, a dark bottom and right edge, a line of dim yellow along its foot.
function plate(cols, rows = 1) {
  const w = 18 * cols;
  const h = 18 * rows;
  const p = new Picture(w, h);
  p.box(0, 0, w - 1, h - 1, PLATE);
  p.box(0, 0, w - 1, 0, PLATE_LIGHT);
  p.box(0, 0, 0, h - 1, PLATE_LIGHT);
  p.box(0, h - 1, w - 1, h - 1, EDGE);
  p.box(w - 1, 0, w - 1, h - 1, EDGE);
  p.box(2, h - 3, w - 3, h - 3, DIM);
  return p;
}

const PAPER = [0xd4, 0xca, 0xa6]; // a cheap pad's sheet, gone yellow
const PAPER_EDGE = [0xb8, 0xac, 0x86]; // its edges, darker from hands and dust
const RULE = [0xa2, 0xab, 0xad]; // the pad's ruled lines, a faded blue
const RULE_MARGIN = [0xc6, 0x8f, 0x82]; // its margin line, a faded red
const PAPER_SHADOW = [0x08, 0x07, 0x06]; // under the sheet, on the dark of the screen
const PIN = [0xae, 0x2f, 0x29];
const PIN_DARK = [0x6d, 0x1a, 0x16];
const PIN_LIGHT = [0xe0, 0x7a, 0x6c];

/// A whole number from (a, b), the same every run: the paper's grain and its torn edge.
const grain = (a, b) => {
  let h = (a * 374761393 + b * 668265263) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return (h ^ (h >>> 16)) >>> 0;
};
const mix = (a, b, t) => a.map((v, i) => Math.round(v + (b[i] - v) * t));
const pixel = (p, x, y) => [...p.px.subarray((y * p.w + x) * 4, (y * p.w + x) * 4 + 3)];

/// The note's sheet: its grain and wear, the pad's rules and red margin line, a soft shadow. `torn`:
/// its top torn off a pad, its lower right corner folded over; else a whole sheet with a red pin.
function noteSheet({ torn }) {
  const p = new Picture(NOTE.w, NOTE.h);
  const X = (wx) => wx - NOTE.x;
  const Y = (wy) => wy - NOTE.y;
  const [r, b] = [X(NOTE.right), Y(NOTE.bottom)];
  // How deep the torn edge bites at each column: 0 to 3 rows, in runs of a few columns.
  const bite = (x) => (torn ? [0, 1, 1, 2, 1, 3, 2, 0][grain(Math.floor(x / 3), 7) % 8] : 0);
  // The folded corner: the triangle past the fold is gone, the fold's back lies over the sheet.
  const FOLD = 7;
  const gone = (x, y) => torn && x + y > r + b - FOLD;
  const back = (x, y) => torn && !gone(x, y) && x > r - FOLD && y > b - FOLD && x + y > r + b - 2 * FOLD + 1;
  // The shadow first, two pixels down and to the right.
  for (let y = 0; y <= b; y++) for (let x = 0; x <= r; x++) if (y >= bite(x) && !gone(x, y)) p.set(x + 2, y + 2, PAPER_SHADOW);
  for (let y = 0; y <= b; y++) {
    for (let x = 0; x <= r; x++) {
      if (y < bite(x) || gone(x, y)) continue;
      // The grain, and a slow wash of wear over the sheet: never more than a few shades.
      const n = (grain(x, y) % 7) - 3;
      const wash = Math.sin(x / 23 + y / 41) * 2 + Math.sin(x / 9.7 - y / 17) * 1.5;
      let c = PAPER.map((v) => v + n + Math.round(wash));
      // Darker towards the edges it was held by.
      const edge = Math.min(x, r - x, b - y, y - bite(x));
      if (edge < 3) c = mix(c, PAPER_EDGE, (3 - edge) / 4);
      if (back(x, y)) c = mix(c, PAPER_EDGE, 0.55);
      p.set(x, y, c);
    }
  }
  // The rules, the margin line over them; a fold's back has no rules.
  for (let k = 0; k < NOTE.lines; k++) {
    const y = Y(ruleY(k));
    for (let x = 0; x <= r; x++) if (y >= bite(x) && !gone(x, y) && !back(x, y)) p.set(x, y, mix(pixel(p, x, y), RULE, 0.8));
  }
  for (let y = 0; y <= b; y++) {
    const x = X(NOTE.margin);
    if (y >= bite(x)) p.set(x, y, mix(pixel(p, x, y), RULE_MARGIN, 0.8));
  }
  if (torn) {
    // The fold's crease, and the torn edge's fibres one row under the bite.
    for (let x = r - FOLD; x <= r; x++) {
      const y = r + b - FOLD - x;
      if (y >= 0 && y <= b) p.set(x, y, PAPER_EDGE);
    }
    for (let x = 0; x <= r; x++) p.set(x, bite(x), mix(pixel(p, x, bite(x)), PAPER_EDGE, 0.6));
  } else {
    // The pin, at the top's middle: a round red head with its light and its shadow on the sheet.
    const cx = Math.floor(r / 2) - 2;
    const HEAD = ['.###.', '#####', '#####', '#####', '.###.'];
    HEAD.forEach((row, dy) => [...row].forEach((ch, dx) => ch === '#' && p.set(cx + dx + 1, 4 + dy + 1, mix(pixel(p, cx + dx + 1, 4 + dy + 1), PAPER_SHADOW, 0.35))));
    HEAD.forEach((row, dy) => [...row].forEach((ch, dx) => {
      if (ch !== '#') return;
      const rim = dx + dy >= 6 || (dy === 4 && dx >= 2) || (dx === 4 && dy >= 2);
      p.set(cx + dx, 3 + dy, rim ? PIN_DARK : PIN);
    }));
    p.set(cx + 1, 4, PIN_LIGHT);
    p.set(cx + 2, 4, PIN_LIGHT);
    p.set(cx + 1, 5, PIN_LIGHT);
  }
  return p;
}

const IMAGES = {
  notebook: notebookPanel,
  window: windowPanel,
  note_paper: () => noteSheet({ torn: true }),
  note_pinned: () => noteSheet({ torn: false }),
  plate9: () => plate(9),
  plate9x2: () => plate(9, 2),
  plate4: () => plate(4),
  plate4x2: () => plate(4, 2),
  plate3: () => plate(3),
};

// ---- writing ----
function write(file, buffer) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, buffer);
  console.log(`${path.relative(path.join(__dirname, '..'), file)} ${buffer.length} bytes`);
}

/// The images and sheets each server's screens name, read from its screen files.
function used(server) {
  const names = new Set();
  const sheets = new Set();
  for (const file of fs.readdirSync(path.join(ROOT, server, 'screens'))) {
    const s = JSON.parse(fs.readFileSync(path.join(ROOT, server, 'screens', file), 'utf8'));
    if (!s.look) continue;
    names.add(s.look.panel);
    for (const pic of s.look.pictures || []) names.add(pic.image);
    for (const label of s.look.labels || []) sheets.add(label.sheet);
  }
  return { names, sheets };
}

/// The servers whose windows this copy has.
const servers = () => ['lobby', 'game'].filter((s) => fs.existsSync(path.join(ROOT, s)));

function writeData() {
  const letters = sheet();
  for (const server of servers()) {
    const { names, sheets } = used(server);
    for (const name of [...names].sort()) {
      if (!IMAGES[name]) throw Error(`${server}: no image ${name}`);
      write(path.join(ROOT, server, 'images', `${name}.png`), IMAGES[name]().png());
    }
    for (const name of [...sheets].sort()) {
      if (name !== 'letters') throw Error(`${server}: no sheet ${name}`);
      write(path.join(ROOT, server, 'sheets', 'letters.png'), letters.png.png());
      write(path.join(ROOT, server, 'sheets', 'letters.json'), Buffer.from(`${JSON.stringify(letters.json, null, 2)}\n`));
    }
  }
}

// ---- the pictures: each window as a vanilla client would show it, the whole canvas ----
const SCALE = 4;

/// Writes a label's text with the sheet's letters, as the script draws it: (x, y) is the top of
/// the letter's box; `align` of x.
function label(p, x, y, string, rgb, align = 'left') {
  const widthOf = (s) => [...s].reduce((w, ch) => w + (ch === ' ' ? 3 : glyph(ch).width) + 1, 0) - 1;
  let at = align === 'center' ? x - Math.floor(widthOf(string) / 2) : align === 'right' ? x - widthOf(string) : x;
  for (const ch of string) {
    if (ch === ' ') {
      at += 4;
      continue;
    }
    if (!has(ch)) continue; // a letter the sheet lacks is left out
    const g = glyph(ch);
    for (const [dx, dy] of g.dots) p.put(at + dx, y + ABOVE + dy, rgb);
    at += g.width + 1;
  }
}

const hex = (s) => [1, 3, 5].map((i) => parseInt(s.slice(i, i + 2), 16));

/// Fills `{script:key}` and `{player}` with the sample values of a picture; a label whose value
/// is missing is not drawn, as in the game. `script` is the pushing script's name as the server
/// reports it, its `-` kept (`backrooms-lobby`, `backrooms-demo`).
function fill(text, values) {
  let missing = false;
  const out = text.replace(/\{([a-z0-9_.-]{1,64}:[a-z0-9_.-]+|player)\}/g, (_, key) => {
    if (values[key] === undefined) missing = true;
    return values[key] ?? '';
  });
  return missing ? null : out;
}

function render(server, file, lang, values, caption) {
  const s = JSON.parse(fs.readFileSync(path.join(ROOT, server, 'screens', file), 'utf8'));
  const look = s.look;
  const img = (name) => IMAGES[typeof name === 'string' ? name : name[lang] ?? name.en]();
  // The canvas, in its own pixels; (cx, cy) of a window pixel.
  const c = new Picture(CANVAS.w, CANVAS.h);
  const cx = (x) => x - CANVAS.x;
  const cy = (y) => y - CANVAS.y;
  c.box(0, 0, c.w - 1, c.h - 1, [0x10, 0x0f, 0x0d]); // the world behind, darkened by the game
  c.draw(chestWindow(), cx(0), cy(0));
  c.draw(img(look.panel), cx(look.panel_x || 0), cy(look.panel_y || 0));
  for (const pic of look.pictures || []) c.draw(img(pic.image), cx(pic.x), cy(pic.y));
  // The band, then the game's own word over it in the same grey (drawn here in our letters).
  if ((look.inventory_label ?? 'hidden') === 'hidden') c.box(cx(BAND.x1), cy(BAND.y1), cx(BAND.x2), cy(BAND.y2), CLIENT_GREY);
  label(c, cx(8), cy(H - 94) - ABOVE, { en: 'Inventory', fr: 'Inventaire', es: 'Inventario', tr: 'Envanter' }[lang], CLIENT_GREY);
  for (const l of look.labels || []) {
    const text = typeof l.text === 'string' ? l.text : l.text[lang] ?? l.text.en;
    const filled = fill(text, values);
    if (filled !== null) label(c, cx(l.x), cy(l.y), filled, hex(l.color || '#ffffff'), l.align || 'left');
  }
  const margin = 24;
  const out = new Picture(CANVAS.w * SCALE + 2 * margin, CANVAS.h * SCALE + 2 * margin + 44);
  out.box(0, 0, out.w - 1, out.h - 1, [0x0c, 0x0b, 0x0a]);
  out.draw(c, margin, margin, SCALE);
  const big = (x, y, string, rgb) => {
    let at = x;
    for (const ch of string) {
      if (ch === ' ') {
        at += 8;
        continue;
      }
      const g = glyph(ch);
      for (const [dx, dy] of g.dots) out.box(at + dx * 2, y + dy * 2, at + dx * 2 + 1, y + dy * 2 + 1, rgb);
      at += (g.width + 1) * 2;
    }
  };
  big(margin, CANVAS.h * SCALE + margin + 12, caption, [0x9a, 0x94, 0x84]);
  big(margin, CANVAS.h * SCALE + margin + 32, 'drawn by ui/make-images.cjs, not a picture from a client', YELLOW);
  return out;
}

const RECORD = { 'backrooms-lobby:games': '12', 'backrooms-lobby:tag': '[Pool]', 'backrooms-lobby:l0': '•', 'backrooms-lobby:l37': '•', 'backrooms-lobby:l4': '•', 'backrooms-lobby:l188': '–' };
const PARTY = { 'backrooms-demo:nb_stop': 'Level 37', 'backrooms-demo:nb_member_1': 'Wanderer_7', 'backrooms-demo:nb_member_2': 'Mira · at the exit', 'backrooms-demo:nb_member_3': 'Deniz · watching', 'backrooms-demo:nb_notes': '2 found' };
const PICTURE_LIST = [
  ['lobby', 'notebook.json', 'en', RECORD, 'lobby-notebook.png', 'The lobby: L opens the notebook. English.'],
  ['lobby', 'notebook.json', 'tr', RECORD, 'lobby-notebook-tr.png', 'The same in Turkish.'],
  ['lobby', 'notebook.json', 'es', RECORD, 'lobby-notebook-es.png', 'The same in Spanish, the longest.'],
  ['game', 'notebook.json', 'en', PARTY, 'game-notebook.png', 'A run: L opens the notebook. Items he carries lie on the lower page.'],
  ['game', 'notebook.json', 'fr', { ...PARTY, 'backrooms-demo:nb_member_2': 'Mira · à la sortie', 'backrooms-demo:nb_member_3': 'Deniz · regarde', 'backrooms-demo:nb_notes': '2 trouvées' }, 'game-notebook-fr.png', 'The same in French.'],
  ['game', 'notebook_leave.json', 'en', {}, 'game-notebook-leave.png', 'Leave to the lobby, asked a second time. English.'],
  ['game', 'travel.json', 'en', { 'backrooms-demo:lock_l4': 'locked' }, 'game-travel.png', 'The levels. English; Level 4 still locked.'],
  ['game', 'party_choice.json', 'en', { 'backrooms-demo:partners': 'Mira, Deniz' }, 'game-party-choice.png', "The leader's question. English."],
  ['game', 'party_invitation.json', 'es', { 'backrooms-demo:inviter': 'Wanderer_7' }, 'game-party-invitation-es.png', 'The invitation. Spanish.'],
  ['game', 'note_manila.json', 'en', {}, 'game-note-manila.png', "A right click on the Manila Room's table: the note. English."],
  ['game', 'note_manila.json', 'fr', {}, 'game-note-manila-fr.png', 'The same in French, the longest.'],
  ['game', 'note_camp_2.json', 'tr', {}, 'game-note-camp-tr.png', "One of the camp's notes on Level 4's wall. Turkish."],
  ['game', 'note_notice.json', 'es', {}, 'game-note-notice-es.png', "The survey's notice on Level 188, typed. Spanish."],
];

if (require.main === module) {
  writeData();
  for (const [server, file, lang, values, name, caption] of PICTURE_LIST.filter(([s]) => servers().includes(s))) {
    write(path.join(PICTURES, name), render(server, file, lang, values, caption).png());
  }
}

/// A text's width in our letters, as the game lays them out: each letter's width and one empty
/// column, a space three columns and its empty one.
const widthOf = (t) => [...t].reduce((w, ch) => w + (ch === ' ' ? 3 : has(ch) ? glyph(ch).width : 0) + 1, 0) - 1;

module.exports = { LETTERS, has, glyph, widthOf, IMAGES, height, W, H, ROWS, CANVAS, BAND, PANELS, ABOVE, NOTE };
