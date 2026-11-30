'use strict';
// Draws the screens' sprites (design/items-and-inventory.md, "The screens (the pack)"):
// the game's own interface sprites of these paths, in our look. Java only.
//   hud/hotbar                    182 x 22   the strip: dark, nine slots a shade lighter, a thin
//                                            line of dim yellow along its top
//   hud/hotbar_selection           24 x 23   the chosen slot's frame, wallpaper yellow
//   hud/hotbar_offhand_left        29 x 24   the off hand's slot left of the strip
//   hud/hotbar_offhand_right       29 x 24   the same right of it (a left-handed player)
//   container/slot_highlight_back  24 x 24   under the item of the slot the pointer is on: a
//                                            faint warm wash
//   container/slot_highlight_front 24 x 24   over that item: a soft yellow frame on the slot's edge
// The sizes are the game's own, so the client draws each one pixel for pixel and none needs
// scaling data. Where the client puts things (measured from each sprite's corner):
//   hotbar: slot i holds its item at x 3 + 20 i, y 3, 16 x 16;
//   hotbar_selection: drawn one left of and one above slot i's 20 x 22 cell, the item at 4, 4;
//   hotbar_offhand_left: ends where the strip begins and starts one row above it, the item at 3, 4;
//   hotbar_offhand_right: begins where the strip ends, one row above it, the item at 10, 4;
//   slot_highlight_*: the slot's 16 x 16 item at 4, 4, so the slot's 18 x 18 edge is 3..20.
// Every pixel is computed here, so the same script gives the same bytes.
//
// The screens and the description boxes:
//   gui/container/inventory        256 x 256  the inventory screen (176 x 166 in its top left)
//   gui/container/generic_54       256 x 256  the chest screen of the game's menus (any rows: the
//                                             client cuts its top after the last row of slots and
//                                             adds the 96 rows from Y 126 under it)
//   tooltip/background, tooltip/frame                 100 x 100  the description box, nine-sliced
//   tooltip/backrooms_<kind>_background, _frame       100 x 100  the same per kind (supply, tool,
//                                                                keepsake): the frame in its colour
//   container/slot/helmet, chestplate, leggings,       16 x 16   the marks the client draws in
//     boots, shield                                              empty armour and off-hand slots:
//                                                                dim shapes of our own
// Where the client puts things (the game's layout; Minecraft wiki, the inventory's and the chest's
// slot coordinates, item corner of each slot):
//   inventory: armour 8, 8 + 18 i; off hand 77, 62; the small crafting square 98 + 18 c, 18 + 18 r
//     and its result 154, 28; the backpack 8 + 18 c, 84 + 18 r; the hotbar 8 + 18 c, 142; the
//     player's figure in the box 26..75 x 8..77; the word "Crafting" written by the client at
//     97, 6 in its dark grey; the recipe book's button at 104, 61, 20 x 18.
//   generic_54: the menu's slots 8 + 18 c, 18 + 18 r; the menu's title at 8, 6; from Y 126 on the
//     player's part: its label at 8, 129, the backpack 8 + 18 c, 140 + 18 r, the hotbar 8 + 18 c, 198.
//   description box: for text at x, y, w x h the client draws the background and then the frame
//     over the same box, x - 12 .. x + w + 11 (each nine-sliced to it, borders 9 and 10), so the
//     ground's edge shows at x - 4 .. x + w + 3 and the frame one pixel inside it.
//
//   node screens-sprites.cjs        writes the files into textures/gui/sprites/ and
//                                   textures/gui/container/
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');

const DIR = path.join(__dirname, 'textures', 'gui', 'sprites');
const CONTAINERS = path.join(__dirname, 'textures', 'gui', 'container');

// ---- the look's colours ----
const DARK = [0x1b, 0x1a, 0x17]; // the strip and every panel
const SLOT = [0x26, 0x24, 0x1f]; // a slot: a shade lighter
const EDGE = [0x11, 0x10, 0x0e]; // a slot's darker inner edge, and a panel's outline
const DIM = [0x8e, 0x7a, 0x2e]; // the thin line
const YELLOW = [0xe8, 0xc5, 0x47]; // the wallpaper's yellow
const HOLLOW = [0x2c, 0x2a, 0x24]; // the outline of a slot the game never uses
const DEEP = [0x14, 0x13, 0x10]; // the player's box, and the description box
// The kinds' colours (design/items-and-inventory.md).
const KINDS = {
  supply: [0xe8, 0xc5, 0x47],
  tool: [0xa3, 0xb1, 0x8a],
  keepsake: [0x9a, 0x9a, 0x9a],
};

// ---- PNG, 8-bit RGBA ----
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

/// A picture of RGBA pixels. `put` lays a colour over what is there by its alpha.
class Picture {
  constructor(w, h) {
    this.w = w;
    this.h = h;
    this.px = new Uint8Array(w * h * 4);
  }
  /// Sets the pixel, alpha and all (what a sprite is made of).
  set(x, y, [r, g, b], a = 255) {
    if (x < 0 || y < 0 || x >= this.w || y >= this.h) return;
    this.px.set([r, g, b, a], (y * this.w + x) * 4);
  }
  /// Lays the colour over the pixel.
  put(x, y, [r, g, b], a = 255) {
    if (x < 0 || y < 0 || x >= this.w || y >= this.h) return;
    const i = (y * this.w + x) * 4;
    const under = this.px[i + 3] / 255;
    const over = a / 255;
    const out = over + under * (1 - over);
    if (out === 0) return;
    const mix = (c, k) => Math.round((c * over + this.px[i + k] * under * (1 - over)) / out);
    this.px.set([mix(r, 0), mix(g, 1), mix(b, 2), Math.round(out * 255)], i);
  }
  /// A filled box, both corners inside it.
  box(x1, y1, x2, y2, rgb, a = 255, how = 'set') {
    for (let y = y1; y <= y2; y++) for (let x = x1; x <= x2; x++) this[how](x, y, rgb, a);
  }
  /// The outline of a box, `t` thick.
  frame(x1, y1, x2, y2, rgb, a = 255, t = 1, how = 'set') {
    for (let y = y1; y <= y2; y++) {
      for (let x = x1; x <= x2; x++) {
        if (x - x1 < t || x2 - x < t || y - y1 < t || y2 - y < t) this[how](x, y, rgb, a);
      }
    }
  }
  /// Lays another picture over this one, each of its pixels `scale` wide.
  draw(other, at_x, at_y, scale = 1) {
    for (let y = 0; y < other.h; y++) {
      for (let x = 0; x < other.w; x++) {
        const i = (y * other.w + x) * 4;
        const rgb = [other.px[i], other.px[i + 1], other.px[i + 2]];
        this.box(at_x + x * scale, at_y + y * scale, at_x + (x + 1) * scale - 1, at_y + (y + 1) * scale - 1, rgb, other.px[i + 3], 'put');
      }
    }
  }
  png() {
    const raw = Buffer.alloc((this.w * 4 + 1) * this.h);
    for (let y = 0; y < this.h; y++) {
      Buffer.from(this.px.buffer, y * this.w * 4, this.w * 4).copy(raw, y * (this.w * 4 + 1) + 1);
    }
    const head = Buffer.alloc(13);
    head.writeUInt32BE(this.w, 0);
    head.writeUInt32BE(this.h, 4);
    head.set([8, 6, 0, 0, 0], 8);
    return Buffer.concat([
      Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
      chunk('IHDR', head),
      chunk('IDAT', zlib.deflateSync(raw, { level: 9 })),
      chunk('IEND', Buffer.alloc(0)),
    ]);
  }
}

/// A slot of the strip: its item's 16 x 16 at (x, y), a darker edge one pixel around it.
function slot(p, x, y) {
  p.box(x - 1, y - 1, x + 16, y + 16, EDGE);
  p.box(x, y, x + 15, y + 15, SLOT);
}

/// A piece of the strip from (x1, y1), `w` wide and 22 high: dark, outlined, the thin line on top.
function strip(p, x1, y1, w) {
  p.box(x1, y1, x1 + w - 1, y1 + 21, DARK);
  p.frame(x1, y1, x1 + w - 1, y1 + 21, EDGE);
  p.box(x1, y1, x1 + w - 1, y1, DIM);
}

function hotbar() {
  const p = new Picture(182, 22);
  strip(p, 0, 0, 182);
  for (let i = 0; i < 9; i++) slot(p, 3 + 20 * i, 3);
  return p;
}

/// The chosen slot's frame: two pixels of yellow around the slot's cell, a dark line outside it
/// above and at the sides so it stands off whatever is behind the strip. The sprite is one row
/// short of square, as the game's is: its last row is the strip's last row.
function hotbarSelection() {
  const p = new Picture(24, 23);
  p.box(0, 0, 23, 0, EDGE, 150);
  p.box(0, 1, 0, 22, EDGE, 150);
  p.box(23, 1, 23, 22, EDGE, 150);
  p.frame(1, 1, 22, 22, YELLOW, 255, 2);
  return p;
}

/// The off hand's slot: a piece of the strip 22 wide, `x1` from the sprite's left edge.
function offhand(x1) {
  const p = new Picture(29, 24);
  strip(p, x1, 1, 22);
  slot(p, x1 + 3, 4);
  return p;
}

function slotHighlightBack() {
  const p = new Picture(24, 24);
  p.box(4, 4, 19, 19, YELLOW, 26);
  return p;
}

/// The soft frame: on the slot's edge, its corners left out, a fainter line inside it.
function slotHighlightFront() {
  const p = new Picture(24, 24);
  p.frame(3, 3, 20, 20, YELLOW, 215);
  for (const [x, y] of [[3, 3], [20, 3], [3, 20], [20, 20]]) p.set(x, y, YELLOW, 90);
  p.frame(4, 4, 19, 19, YELLOW, 48);
  return p;
}

const SPRITES = [
  ['hud/hotbar', hotbar],
  ['hud/hotbar_selection', hotbarSelection],
  ['hud/hotbar_offhand_left', () => offhand(0)],
  ['hud/hotbar_offhand_right', () => offhand(7)],
  ['container/slot_highlight_back', slotHighlightBack],
  ['container/slot_highlight_front', slotHighlightFront],
];

// ---- the screens and the description boxes ----

/// A slot the game uses on a panel: its item's corner at (x, y), 18 x 18 with its edge.
function usedSlot(p, x, y) {
  slot(p, x, y);
}

/// A slot the game never uses: only its outline, so it recedes into the panel.
function hollowSlot(p, x, y) {
  p.frame(x - 1, y - 1, x + 16, y + 16, HOLLOW);
}

/// A panel from (x1, y1) to (x2, y2): dark, outlined, its corners cut, the thin line on top when
/// `top`, a closing edge at the bottom when `bottom`.
function panel(p, x1, y1, x2, y2, { top = true, bottom = true } = {}) {
  p.box(x1, y1, x2, y2, DARK);
  p.box(x1, y1, x1, y2, EDGE);
  p.box(x2, y1, x2, y2, EDGE);
  if (top) {
    p.box(x1 + 1, y1, x2 - 1, y1, DIM);
    p.set(x1, y1, DARK, 0);
    p.set(x2, y1, DARK, 0);
  }
  if (bottom) {
    p.box(x1 + 1, y2, x2 - 1, y2, EDGE);
    p.set(x1, y2, DARK, 0);
    p.set(x2, y2, DARK, 0);
  }
}

// Our own small letters for the word on the inventory, 3 x 5.
const SMALL = {
  B: ['##.', '#.#', '##.', '#.#', '##.'],
  A: ['.#.', '#.#', '###', '#.#', '#.#'],
  C: ['.##', '#..', '#..', '#..', '.##'],
  K: ['#.#', '#.#', '##.', '#.#', '#.#'],
  R: ['##.', '#.#', '##.', '#.#', '#.#'],
  O: ['.#.', '#.#', '#.#', '#.#', '.#.'],
  M: ['#.#', '###', '###', '#.#', '#.#'],
  S: ['.##', '#..', '.#.', '..#', '##.'],
};

/// Writes `word` in the small letters with its right end at `right`, its top at `y`.
function smallWord(p, word, right, y, rgb) {
  let x = right - (word.length * 4 - 1) + 1;
  for (const ch of word) {
    SMALL[ch].forEach((row, dy) => [...row].forEach((c, dx) => c === '#' && p.set(x + dx, y + dy, rgb)));
    x += 4;
  }
}

/// The inventory screen: 176 x 166 in the top left of a 256 x 256 picture.
function inventoryScreen() {
  const p = new Picture(256, 256);
  panel(p, 0, 0, 175, 165);
  // The player's figure stands in a deep box.
  p.frame(25, 7, 76, 78, EDGE);
  p.box(26, 8, 75, 77, DEEP);
  for (let i = 0; i < 4; i++) hollowSlot(p, 8, 8 + 18 * i); // armour
  hollowSlot(p, 77, 62); // the off hand
  for (const [x, y] of [[98, 18], [116, 18], [98, 36], [116, 36], [154, 28]]) hollowSlot(p, x, y);
  for (let row = 0; row < 3; row++) for (let col = 0; col < 9; col++) usedSlot(p, 8 + 18 * col, 84 + 18 * row);
  for (let col = 0; col < 9; col++) usedSlot(p, 8 + 18 * col, 142);
  // The word, small, right of the recipe book's button: the top right holds the client's
  // "Crafting".
  smallWord(p, 'BACKROOMS', 169, 70, DIM);
  return p;
}

/// The chest screen of the game's menus, for any number of rows: its top part (the title and six
/// rows of the menu's slots, Y 0..124, without a bottom edge, since the client cuts it after the
/// last row it shows) and the player's part from Y 126.
function chestScreen() {
  const p = new Picture(256, 256);
  panel(p, 0, 0, 175, 124, { bottom: false });
  for (let row = 0; row < 6; row++) for (let col = 0; col < 9; col++) usedSlot(p, 8 + 18 * col, 18 + 18 * row);
  panel(p, 0, 126, 175, 221, { top: false });
  // A thin line between the menu and the player's own things.
  p.box(7, 127, 168, 127, EDGE);
  for (let row = 0; row < 3; row++) for (let col = 0; col < 9; col++) usedSlot(p, 8 + 18 * col, 140 + 18 * row);
  for (let col = 0; col < 9; col++) usedSlot(p, 8 + 18 * col, 198);
  return p;
}

/// The description box's ground: deep and nearly opaque, its edge 8 pixels in from each side of
/// the 100 x 100 sprite (nine-sliced with a border of 9), its corners cut.
function tooltipBackground() {
  const p = new Picture(100, 100);
  p.box(8, 8, 91, 91, DEEP, 245);
  for (const [x, y] of [[8, 8], [91, 8], [8, 91], [91, 91]]) p.set(x, y, DEEP, 0);
  return p;
}

/// The description box's frame: one pixel of `rgb` 9 pixels in from each side of the 100 x 100
/// sprite (nine-sliced with a border of 10), so one dark pixel of the ground shows outside it; its
/// corners cut; the middle is empty.
function tooltipFrame(rgb) {
  const p = new Picture(100, 100);
  p.frame(9, 9, 90, 90, rgb);
  for (const [x, y] of [[9, 9], [90, 9], [9, 90], [90, 90]]) p.set(x, y, rgb, 0);
  return p;
}

// The marks of empty armour and off-hand slots: plain shapes of our own, as dim as the outlines.
const MARKS = {
  helmet: ['................', '................', '................', '.....######.....', '....#......#....', '...#........#...', '...#........#...', '...#..####..#...', '...#.#....#.#...', '...###....###...', '................', '................', '................', '................', '................', '................'],
  chestplate: ['................', '................', '...###....###...', '..#...#..#...#..', '..#....##....#..', '..##........##..', '....#......#....', '....#......#....', '....#......#....', '....#......#....', '....#......#....', '....########....', '................', '................', '................', '................'],
  leggings: ['................', '................', '................', '....########....', '....#......#....', '....#..##..#....', '....#..##..#....', '....#..##..#....', '....#..##..#....', '....#..##..#....', '....#..##..#....', '....####.###....', '................', '................', '................', '................'],
  boots: ['................', '................', '................', '................', '................', '....##....##....', '....##....##....', '....##....##....', '....##....##....', '...###...###....', '..####..####....', '..####..####....', '................', '................', '................', '................'],
  shield: ['................', '................', '....########....', '....#......#....', '....#......#....', '....#......#....', '....#......#....', '....#......#....', '.....#....#.....', '......#..#......', '.......##.......', '................', '................', '................', '................', '................'],
};

function slotMark(name) {
  const p = new Picture(16, 16);
  MARKS[name].forEach((row, y) => [...row].forEach((c, x) => c === '#' && p.set(x, y, HOLLOW)));
  return p;
}

/// The screens' sprites, with the scaling data each one needs.
const NINE = (border) => ({ type: 'nine_slice', width: 100, height: 100, border });
const PENDING_SPRITES = [
  ['tooltip/background', tooltipBackground, NINE(9)],
  ['tooltip/frame', () => tooltipFrame(DIM), NINE(10)],
  ...Object.entries(KINDS).flatMap(([kind, rgb]) => [
    [`tooltip/backrooms_${kind}_background`, tooltipBackground, NINE(9)],
    [`tooltip/backrooms_${kind}_frame`, () => tooltipFrame(rgb), NINE(10)],
  ]),
  ...Object.keys(MARKS).map((name) => [`container/slot/${name}`, () => slotMark(name), null]),
];

/// The screens' pictures (the tool's `textures`, `gui/container/<screen>`).
const PENDING_TEXTURES = [
  ['gui/container/inventory', inventoryScreen],
  ['gui/container/generic_54', chestScreen],
];

function write(file, p) {
  const png = p.png();
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, png);
  console.log(`${path.relative(__dirname, file)} ${p.w} x ${p.h}, ${png.length} bytes`);
}

if (require.main === module) {
  for (const [name, draw] of [...SPRITES, ...PENDING_SPRITES]) write(path.join(DIR, `${name}.png`), draw());
  for (const [name, draw] of PENDING_TEXTURES) write(path.join(CONTAINERS, `${name.split('/').pop()}.png`), draw());
}

module.exports = {
  SPRITES,
  PENDING_SPRITES,
  PENDING_TEXTURES,
  KINDS,
  Picture,
  DARK,
  SLOT,
  EDGE,
  DIM,
  YELLOW,
  HOLLOW,
  DEEP,
};
