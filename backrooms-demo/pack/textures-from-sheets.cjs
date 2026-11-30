'use strict';
// Draws the blocks' textures again from three sheets of generated materials (design/block-textures.md):
// Level 188's city, Level 4's office and the vents, Level 4's tables. The sheets are kept in `design/art/blocks/`,
// a 4 x 4 grid of tiles (the tables' 2 x 2), one block's face a tile, made once by image generation from the prompts
// beside them.
//
// A tile becomes a texture in four ways:
//   joints     today's texture keeps its layout and colour (its slabs, courses, flutes, grid, frame, drawn by
//              the scripts beside this one) and the material's own light and shade is laid over it;
//   material   the material itself, its mean colour and contrast moved to today's texture's;
//   object     the generated thing as it is, shrunk (the vent's grille).
// Level 4's wall trim and the camp's note keep their skirting board and their sheet of paper, laid on the new wall.
// A material is first made to repeat without a seam (laid over itself moved by half, along one axis and then the
// other, the edges taken from the middle), then shrunk by averaging every pixel it covers.
//
// The layouts come from the scripts' own drawing in memory, never from the files this script writes, so the same
// sheets give the same bytes however often it runs.
//
//   node textures-from-sheets.cjs        writes the files into textures/block/
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');
const { encode } = require('./photo.cjs');

const DIR = path.join(__dirname, 'textures', 'block');
const ART = path.join(__dirname, '..', '..', 'design', 'art', 'blocks');
/// Tiles across a sheet: 4 x 4, but the tables' sheet, 2 x 2.
const GRIDS = { 188: 4, office: 4, tables: 2 };

// ------------------------------------------------------------------ PNG in (8-bit RGB or RGBA, not interlaced)

function decode(buf) {
  let p = 8;
  let [w, h, ct] = [0, 0, 0];
  const idat = [];
  while (p < buf.length) {
    const len = buf.readUInt32BE(p);
    const type = buf.toString('ascii', p + 4, p + 8);
    const data = buf.subarray(p + 8, p + 8 + len);
    if (type === 'IHDR') {
      [w, h, ct] = [data.readUInt32BE(0), data.readUInt32BE(4), data[9]];
      if (data[8] !== 8 || (ct !== 2 && ct !== 6) || data[12] !== 0) throw new Error('an 8-bit RGB or RGBA PNG');
    }
    if (type === 'IDAT') idat.push(data);
    p += 12 + len;
  }
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const bpp = ct === 6 ? 4 : 3;
  const stride = w * bpp;
  const rgb = new Float64Array(w * h * 3);
  let prev = new Uint8Array(stride);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (stride + 1)];
    const row = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
    const cur = new Uint8Array(stride);
    for (let i = 0; i < stride; i++) {
      const a = i >= bpp ? cur[i - bpp] : 0;
      const b = prev[i];
      const c = i >= bpp ? prev[i - bpp] : 0;
      let v = row[i];
      if (f === 1) v += a;
      else if (f === 2) v += b;
      else if (f === 3) v += (a + b) >> 1;
      else if (f === 4) {
        const q = a + b - c;
        const [pa, pb, pc] = [Math.abs(q - a), Math.abs(q - b), Math.abs(q - c)];
        v += pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
      }
      cur[i] = v & 255;
    }
    prev = cur;
    for (let x = 0; x < w; x++) for (let k = 0; k < 3; k++) rgb[(y * w + x) * 3 + k] = cur[x * bpp + k];
  }
  return { w, h, d: rgb };
}

// ------------------------------------------------------------------ pictures as floats

const lum = (d, i) => 0.2126 * d[i * 3] + 0.7152 * d[i * 3 + 1] + 0.0722 * d[i * 3 + 2];
const clamp = (v, a = 0, b = 255) => Math.max(a, Math.min(b, v));

/// The mean colour and the spread of the brightness of a picture.
function stats(img) {
  const n = img.w * img.h;
  const mean = [0, 0, 0];
  let [l1, l2] = [0, 0];
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < 3; k++) mean[k] += img.d[i * 3 + k] / n;
    const l = lum(img.d, i);
    l1 += l / n;
    l2 += (l * l) / n;
  }
  return { mean, lum: l1, sd: Math.sqrt(Math.max(0, l2 - l1 * l1)) };
}

/// A rectangle of a picture.
function crop(img, x0, y0, x1, y1) {
  const [w, h] = [x1 - x0, y1 - y0];
  const d = new Float64Array(w * h * 3);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) for (let k = 0; k < 3; k++) d[(y * w + x) * 3 + k] = img.d[((y0 + y) * img.w + x0 + x) * 3 + k];
  }
  return { w, h, d };
}

/// Tile `n` (1 to 16, row by row) of a sheet, `margin` (a fraction of the tile) inside its edges.
function tile(sheet, n, margin) {
  const grid = sheet.grid;
  const S = sheet.w / grid;
  const [r, c] = [Math.floor((n - 1) / grid), (n - 1) % grid];
  const m = margin * S;
  return crop(sheet, Math.round(c * S + m), Math.round(r * S + m), Math.round((c + 1) * S - m), Math.round((r + 1) * S - m));
}

/// The picture laid over itself moved by half along x, then along y; each pass takes its edges from the moved
/// copy (whose edges are the picture's middle) and its middle from the picture, so the result wraps.
function seamless(img) {
  let cur = img;
  for (const axis of [0, 1]) {
    const { w, h, d } = cur;
    const out = new Float64Array(d.length);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const t = axis === 0 ? (x + 0.5) / w : (y + 0.5) / h;
        const m = Math.sin(Math.PI * t) ** 2;
        const [sx, sy] = axis === 0 ? [(x + (w >> 1)) % w, y] : [x, (y + (h >> 1)) % h];
        for (let k = 0; k < 3; k++) out[(y * w + x) * 3 + k] = m * d[(y * w + x) * 3 + k] + (1 - m) * d[(sy * w + sx) * 3 + k];
      }
    }
    cur = { w, h, d: out };
  }
  return cur;
}

/// One axis of an area-average shrink: every new pixel averages the old pixels it covers, parts counted in part.
function shrink1(img, n, axis) {
  const [w, h] = [img.w, img.h];
  const len = axis === 0 ? w : h;
  const [W, H] = axis === 0 ? [n, h] : [w, n];
  const d = new Float64Array(W * H * 3);
  const step = len / n;
  for (let j = 0; j < n; j++) {
    const [a, b] = [j * step, (j + 1) * step];
    for (let s = Math.floor(a); s < Math.ceil(b); s++) {
      const wt = (Math.min(b, s + 1) - Math.max(a, s)) / step;
      if (wt <= 0) continue;
      const other = axis === 0 ? h : w;
      for (let o = 0; o < other; o++) {
        const [src, dst] = axis === 0 ? [o * w + s, o * W + j] : [s * w + o, j * W + o];
        for (let k = 0; k < 3; k++) d[dst * 3 + k] += wt * img.d[src * 3 + k];
      }
    }
  }
  return { w: W, h: H, d };
}
const shrink = (img, nw, nh = nw) => shrink1(shrink1(img, nw, 0), nh, 1);

/// A square picture turned a quarter `q` times clockwise.
function turn(img, q) {
  let cur = img;
  for (let t = 0; t < q; t++) {
    const { w, h, d } = cur;
    const out = new Float64Array(d.length);
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) for (let k = 0; k < 3; k++) out[(x * h + (h - 1 - y)) * 3 + k] = d[(y * w + x) * 3 + k];
    }
    cur = { w: h, h: w, d: out };
  }
  return cur;
}

/// A picture from a script's rows of [r, g, b] (a square).
function fromRows(px) {
  const n = Math.round(Math.sqrt(px.length));
  const d = new Float64Array(n * n * 3);
  px.forEach((c, i) => {
    for (let k = 0; k < 3; k++) d[i * 3 + k] = c[k];
  });
  return { w: n, h: n, d };
}
const toRows = (img) => Array.from({ length: img.w * img.h }, (_, i) => [0, 1, 2].map((k) => clamp(img.d[i * 3 + k])));

// ------------------------------------------------------------------ the four ways

/// The brightness of a picture that wraps, less its average over a square of `r` pixels about each pixel: its
/// fine grain without its broad clouds.
function fine(img, r) {
  const { w, h } = img;
  const l = Float64Array.from({ length: w * h }, (_, i) => lum(img.d, i));
  const out = new Float64Array(w * h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      let sum = 0;
      for (let dy = -r; dy <= r; dy++) {
        for (let dx = -r; dx <= r; dx++) sum += l[((y + dy + h) % h) * w + ((x + dx + w) % w)];
      }
      out[y * w + x] = l[y * w + x] - sum / (2 * r + 1) ** 2;
    }
  }
  return out;
}

/// Today's texture with the material's light and shade laid over it: every pixel times the material's brightness
/// against its mean, scaled so that what is laid over has a spread of `sd` (brightness, 0 to 255). With `grain`,
/// only the material's fine grain is laid over (its broad clouds taken out over that many pixels); `keep` tells the
/// pixels that stay today's (a frame).
function joints(layout, material, sd, { grain = 0, keep = null } = {}) {
  const m = material.w === layout.w && material.h === layout.h ? material : shrink(seamless(material), layout.w);
  const n = layout.w * layout.h;
  const ms = stats(m);
  const detail = grain ? fine(m, grain) : Float64Array.from({ length: n }, (_, i) => lum(m.d, i) - ms.lum);
  let spread = 0;
  for (const v of detail) spread += (v * v) / n;
  const ls = stats(layout);
  const k = sd / (Math.sqrt(spread) || 1) / ls.lum;
  const d = new Float64Array(layout.d.length);
  for (let i = 0; i < n; i++) {
    const f = keep && keep(i % layout.w, Math.floor(i / layout.w)) ? 1 : 1 + k * detail[i];
    for (let k3 = 0; k3 < 3; k3++) d[i * 3 + k3] = clamp(layout.d[i * 3 + k3] * f);
  }
  return { w: layout.w, h: layout.h, d };
}

/// Depth from a picture's own light and shade (the ground near gets some depth): its
/// brightness taken as height, every pixel lit where the surface turns to the light (from the top
/// left) and shaded where it turns away, `k` how strongly. A joint becomes a groove, lit on its far
/// wall and shaded on its near one; a grain of aggregate or a blade of grass stands up. The picture
/// wraps, so a tile stays seamless.
function relief(img, k) {
  const { w, h, d } = img;
  const L = (x, y) => lum(d, ((y + h) % h) * w + ((x + w) % w));
  const out = new Float64Array(d.length);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const f = 1 - (k * (L(x - 1, y - 1) - L(x + 1, y + 1))) / 255;
      for (let c = 0; c < 3; c++) out[(y * w + x) * 3 + c] = clamp(d[(y * w + x) * 3 + c] * f);
    }
  }
  return { w, h, d: out };
}

/// The material itself at `size`, its mean colour moved to `mean` (or kept, without one) and the spread of its
/// brightness to `sd`.
function material(mat, size, mean, sd) {
  const m = shrink(seamless(mat), size);
  const ms = stats(m);
  const to = mean || ms.mean;
  const k = sd / (ms.sd || 1);
  const d = new Float64Array(m.d.length);
  for (let i = 0; i < size * size; i++) for (let c = 0; c < 3; c++) d[i * 3 + c] = clamp(to[c] + (m.d[i * 3 + c] - ms.mean[c]) * k);
  return { w: size, h: size, d };
}

// ------------------------------------------------------------------ today's layouts

/// Today's picture of `name`, drawn by its script in memory.
function layout(script, name) {
  const entry = require(`./${script}`).TEXTURES.find(([n]) => n === name);
  if (!entry) throw new Error(`${script} draws no ${name}`);
  return fromRows(entry[1]());
}
const L4_WALL = () => {
  const img = decode(fs.readFileSync(path.join(__dirname, 'sources', 'broomsl4_wall.png')));
  return img;
};

// ------------------------------------------------------------------ the textures

/// Every texture this script writes, and how it is drawn: sheet '188', 'office' or 'tables', its tile, its way.
const PLAN = [
  // Level 188's city: today's layouts and colours, the generated materials' light and shade over them.
  { name: 'brooms188_concrete', sheet: '188', tile: 1, way: 'joints', from: ['level188-ground-textures.cjs'], sd: 4, grain: 4 },
  { name: 'brooms188_column', sheet: '188', tile: 2, way: 'joints', from: ['level188-ground-textures.cjs'], sd: 4, grain: 4 },
  { name: 'brooms188_column_cap', sheet: '188', tile: 2, way: 'joints', from: ['level188-ground-textures.cjs'], sd: 4, grain: 4 },
  { name: 'brooms188_plinth', sheet: '188', tile: 3, way: 'joints', from: ['level188-ground-textures.cjs'], sd: 5, grain: 4 },
  { name: 'brooms188_kerb', sheet: '188', tile: 4, way: 'joints', from: ['level188-ground-textures.cjs'], sd: 6, relief: 0.8 },
  { name: 'brooms188_wall', sheet: '188', tile: 5, way: 'joints', from: ['level188-textures.cjs'], sd: 2 },
  { name: 'brooms188_floor', sheet: '188', tile: 6, way: 'joints', from: ['level188-textures.cjs'], sd: 4 },
  { name: 'brooms188_ceiling', sheet: '188', tile: 7, way: 'joints', from: ['level188-textures.cjs'], sd: 4 },
  { name: 'brooms188_shutter', sheet: '188', tile: 8, way: 'joints', from: ['level188-ground-textures.cjs'], sd: 5 },
  { name: 'brooms188_pavement', sheet: '188', tile: 11, way: 'joints', from: ['level188-ground-textures.cjs'], sd: 5, grain: 4, relief: 1 },
  { name: 'brooms188_paving', sheet: '188', tile: 12, way: 'joints', from: ['level188-ground-textures.cjs'], sd: 5, grain: 4, relief: 1 },
  { name: 'brooms188_paving_worn', sheet: '188', tile: 12, way: 'joints', from: ['level188-ground-textures.cjs'], sd: 5, grain: 4, relief: 1 },
  // Plain ground: the material itself in today's mean colour. The ground has relief.
  { name: 'brooms188_road', sheet: '188', tile: 9, way: 'material', from: ['level188-ground-textures.cjs'], sd: 5, relief: 1.4 },
  { name: 'brooms188_road_worn', sheet: '188', tile: 10, way: 'material', from: ['level188-ground-textures.cjs'], sd: 5, relief: 1.4 },
  { name: 'brooms188_lawn', sheet: '188', tile: 13, way: 'material', from: ['level188-ground-textures.cjs'], sd: 10, relief: 2 },
  { name: 'brooms188_lawn_thin', sheet: '188', tile: 14, way: 'material', from: ['level188-ground-textures.cjs'], sd: 10, relief: 2 },
  { name: 'brooms188_earth', sheet: '188', tile: 15, way: 'material', from: ['level188-ground-textures.cjs'], sd: 7, relief: 1.2 },
  // Level 4's office.
  { name: 'broomsl4_floor', sheet: 'office', tile: 1, way: 'carpet', from: ['level4-carpet.cjs'], sd: 6 },
  // Kane Parsons' office: plain beige paint (not today's spotted blocks) and an off-white tiled ceiling (not
  // today's dark one), the generated materials in their own colours.
  { name: 'broomsl4_wall', sheet: 'office', tile: 2, way: 'material', from: L4_WALL, sd: 3, own: true },
  { name: 'broomsl4_wall_trim', way: 'trim' },
  { name: 'broomsl4_ceiling', sheet: 'office', tile: 3, way: 'ceiling', from: ['level4-textures.cjs'], sd: 4 },
  // The brush strokes on the glass only: the frame (three pixels) stays today's.
  { name: 'broomsl4_window', sheet: 'office', tile: 5, way: 'joints', from: ['level4-textures.cjs'], sd: 8, keep: (x, y) => Math.min(x, y, 31 - x, 31 - y) < 3 },
  // The tables: the tables' own sheet, tile 1, a medium oak laminate of fine straight
  // grain, in its own colour.
  { name: 'broomsl4_table', sheet: 'tables', tile: 1, way: 'material', from: ['level4-table.cjs'], sd: 7, own: true },
  { name: 'broomsl4_note', way: 'note' },
  // The vents.
  { name: 'brooms_duct', sheet: 'office', tile: 11, way: 'joints', from: ['vents-textures.cjs'], sd: 4, grain: 3 },
  { name: 'iron_trapdoor', sheet: 'office', tile: 12, way: 'object' },
];

/// The names this script writes: the scripts beside it leave these files alone.
const REDRAWN = new Set(PLAN.map((p) => p.name));

function draw() {
  const sheets = {};
  const sheet = (id) => (sheets[id] ??= { ...decode(fs.readFileSync(path.join(ART, `sheet-${id}.png`))), grid: GRIDS[id] });
  const today = (p) => (typeof p.from === 'function' ? p.from() : layout(p.from[0], p.name));
  const out = new Map();
  for (const p of PLAN) {
    let img;
    if (p.way === 'joints') img = joints(today(p), tile(sheet(p.sheet), p.tile, 0.04), p.sd, p);
    else if (p.way === 'material') {
      const t = today(p);
      img = material(tile(sheet(p.sheet), p.tile, 0.04), t.w, p.own ? null : stats(t).mean, p.sd);
    } else if (p.way === 'ceiling') {
      // One ceiling tile to a block in its grid: a pale metal T-bar along two edges (the neighbours give the other
      // two), the tile's edge in its shade beside it.
      const t = today(p);
      img = material(tile(sheet(p.sheet), p.tile, 0.04), t.w, null, p.sd);
      for (let y = 0; y < t.w; y++) {
        for (let x = 0; x < t.w; x++) {
          const o = (y * t.w + x) * 3;
          if (x === 0 || y === 0) [0, 1, 2].forEach((k) => (img.d[o + k] = [206, 206, 200][k]));
          else if (x === 1 || y === 1) [0, 1, 2].forEach((k) => (img.d[o + k] *= 0.86));
        }
      }
    } else if (p.way === 'carpet') {
      // Four carpet tiles to a block, each a quarter turn from its neighbours: the material laid in each quarter.
      const t = today(p);
      const half = t.w / 2;
      const m = shrink(seamless(tile(sheet(p.sheet), p.tile, 0.04)), half);
      const quarters = { w: t.w, h: t.h, d: new Float64Array(t.d.length) };
      for (const [qx, qy] of [[0, 0], [1, 0], [0, 1], [1, 1]]) {
        const q = turn(m, (qx + qy) % 2);
        for (let y = 0; y < half; y++) {
          for (let x = 0; x < half; x++) for (let k = 0; k < 3; k++) quarters.d[((qy * half + y) * t.w + qx * half + x) * 3 + k] = q.d[(y * half + x) * 3 + k];
        }
      }
      img = joints(t, quarters, p.sd);
    } else if (p.way === 'object') img = shrink(tile(sheet(p.sheet), p.tile, 0.004), 32);
    else if (p.way === 'trim') {
      // The wall's own rows above a black skirting board: today's board under the new wall.
      const wall = out.get('broomsl4_wall');
      const board = layout('level4-textures.cjs', 'broomsl4_wall_trim');
      img = { w: 32, h: 32, d: Float64Array.from(board.d) };
      for (let i = 0; i < 22 * 32 * 3; i++) img.d[i] = wall.d[i];
      for (let i = 22 * 32 * 3; i < 23 * 32 * 3; i++) img.d[i] = wall.d[i] * 0.55 + 40 * 0.45;
    } else if (p.way === 'note') {
      // Today's sheet, pin and shadow (drawn on the wall's old picture) laid on the new wall: every pixel that
      // differs from the old wall is the note's.
      const wall = out.get('broomsl4_wall');
      const old = L4_WALL();
      const note = layout('level4-textures.cjs', 'broomsl4_note');
      img = { w: 32, h: 32, d: Float64Array.from(wall.d) };
      for (let i = 0; i < 32 * 32; i++) {
        const same = [0, 1, 2].every((k) => Math.abs(note.d[i * 3 + k] - old.d[i * 3 + k]) < 1);
        if (!same) for (let k = 0; k < 3; k++) img.d[i * 3 + k] = note.d[i * 3 + k];
      }
    } else throw new Error(p.way);
    if (p.relief) img = relief(img, p.relief);
    out.set(p.name, img);
  }
  return out;
}

if (require.main === module) {
  for (const [name, img] of draw()) {
    const png = encode(toRows(img), img.w);
    fs.writeFileSync(path.join(DIR, `${name}.png`), png);
    console.log(`${name}.png ${png.length} bytes`);
  }
}

module.exports = { REDRAWN, PLAN, draw };
