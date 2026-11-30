'use strict';
// The things on Level 188's tables as 3D item models of our own: an alarm clock, two
// books, a notebook, a stack of three books, the four photographs in their frames, a vase, a dead
// plant in its pot and the gramophone. The style sheet is in `design/level-188.md` ("How the things
// look").
//
// Each thing is one Java item model built of boxes (`elements`) and drawn with one picture of its own, so the
// pack tool also makes it a Bedrock attachable. A round thing is an octagonal prism: four boxes, two of them
// turned 45 degrees. Every pixel is computed from where it sits on the thing (its point in space), so the
// boxes that overlap draw the same wood, glaze or groove where they meet, and the same script gives the same
// bytes.
//
// Units: a thing is built in its own frame, x to its right, y up from the desk's top, z to its front, in
// 1/64 m (four times the pixels of a block). The display draws the model at a quarter of its size, so 16 of
// its units are 0.25 m. A Java item display turns its model half round about Y, so the frame's front is the
// model's north (`frameToModel`).
//
//   node level188-props.cjs     writes models/item/<thing>.json and textures/item/<thing>.png
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');
const { rnd } = require('./photo.cjs');
const { SCENES, print } = require('./level188-things.cjs');

// ------------------------------------------------------------------ numbers and noise

const hex = (s) => [1, 3, 5].map((i) => parseInt(s.slice(i, i + 2), 16));
const clamp = (v, a = 0, b = 1) => Math.max(a, Math.min(b, v));
const fract = (v) => v - Math.floor(v);

/// A number in 0..1 for a point in space, the same every run.
function hash3(x, y, z, seed) {
  return rnd(Math.floor(x) & 0xffff, (Math.floor(y) & 0xffff) ^ ((Math.floor(z) & 0xffff) << 7), seed);
}
/// Smooth noise in -0.5..0.5 over space, lattice cells of `cell` units.
function noise3(p, cell, seed) {
  const [fx, fy, fz] = p.map((v) => v / cell + 4096);
  const [ix, iy, iz] = [Math.floor(fx), Math.floor(fy), Math.floor(fz)];
  const e = (t) => t * t * (3 - 2 * t);
  const [tx, ty, tz] = [e(fx - ix), e(fy - iy), e(fz - iz)];
  let v = 0;
  for (let k = 0; k < 8; k++) {
    const [a, b, c] = [k & 1, (k >> 1) & 1, (k >> 2) & 1];
    const w = (a ? tx : 1 - tx) * (b ? ty : 1 - ty) * (c ? tz : 1 - tz);
    v += w * hash3(ix + a, iy + b, iz + c, seed);
  }
  return v - 0.5;
}
const fbm = (p, cell, seed) => noise3(p, cell, seed) * 0.6 + noise3(p, cell / 2, seed + 1) * 0.3 + noise3(p, cell / 4, seed + 2) * 0.1;

/// A ramp of colours picked by a tone in 0..1, dithered by a pixel's own number so that the steps
/// between two colours break up the way a hand-drawn texture's do.
function ramp(colours, t, d, amount = 0.9) {
  const n = colours.length;
  const i = clamp(Math.floor(t * n + (d - 0.5) * amount), 0, n - 1);
  return colours[i];
}

/// The style sheet's colours (design/level-188.md, "How the things look").
const R = Object.fromEntries(
  Object.entries({
    walnut: ['#2E1C11', '#3B2416', '#4A2E1C', '#5A3A24', '#6A452B', '#7A5236'],
    walnutDark: ['#1E120B', '#281810', '#321F14', '#3B2416', '#48301E'],
    brass: ['#5A421E', '#735626', '#8C6B2E', '#9E7B36', '#B08A3E', '#C29C4A', '#D2B060', '#E4CA80'],
    patina: ['#4E5A3E', '#5E6A48'],
    nickel: ['#4A4A46', '#62625D', '#7C7B75', '#96958E', '#B0AEA6', '#CAC8BF'],
    oxblood: ['#3A1513', '#4A1B19', '#5A221F', '#6E2A26', '#80342E', '#923F37'],
    teal: ['#1F3334', '#294343', '#335351', '#3E6461', '#4B7470', '#5A847E'],
    mustard: ['#5A461C', '#705822', '#866A2C', '#A88A3A', '#B89A4A', '#C8AC5E'],
    bottle: ['#16231A', '#1E2F22', '#273C2B', '#2F4A33', '#3A583E', '#47674A'],
    pages: ['#968660', '#AA9A74', '#BBAB84', '#CABB96', '#D8CBA8', '#E4D9BC'],
    paper: ['#B9AD90', '#CDC2A6', '#DDD3B9', '#E9E1CB'],
    ink: ['#1E1A16', '#2E2822'],
    celadon: ['#465C48', '#56705A', '#668266', '#789478', '#8FA58C', '#A1B59C', '#B6C8B0', '#CAD8C2'],
    biscuit: ['#9A8A6A', '#B0A07E', '#C2B290'],
    terracotta: ['#5A3021', '#6A3927', '#7A4530', '#8A5036', '#9A5A3C', '#A86446', '#B6714E', '#C4805C'],
    crust: ['#B4AA94', '#CBC2AC', '#DCD4C0'],
    soil: ['#21170F', '#2B1F15', '#36291C', '#433324', '#53402E'],
    twig: ['#3A3026', '#4A3E31', '#5A4C3C', '#6A5A47', '#7A6853', '#8C7860', '#9C886E'],
    vinyl: ['#0D0C0B', '#131211', '#191817', '#21201E', '#2C2A27', '#3C3935'],
    felt: ['#16231A', '#1E2F22', '#2F4A33'],
    bakelite: ['#0E0D0C', '#1A1816', '#272421', '#36322E'],
    card: ['#33281E', '#43362A', '#534436', '#635242'],
    enamel: ['#A89E86', '#C2B99F', '#D8CFB8', '#E6DFCB', '#F1EBDB'],
    hollow: ['#120E08', '#1E170D', '#2C2212', '#3E3018', '#56421F', '#735626', '#8C6B2E'],
  }).map(([k, v]) => [k, v.map(hex)]),
);

/// A pixel's dither number from where it is: the same for two overlapping boxes at one place.
const dith = (P, seed = 0) => hash3(P[0] * 2, P[1] * 2, P[2] * 2, 900 + seed);

/// How much darker a point is near the desk: the thing's own shadow at its foot.
const foot = (P) => 1 - 0.12 * clamp(1 - P[1] / 1.5);

// ------------------------------------------------------------------ materials
//
// A material paints one pixel: from `c` (its point P in the thing's frame, the point L of its box before
// the box's own turn, its face's normal N, and (s, t) across the face) to [r, g, b, a].

/// Wood with its grain along `axis` (0 x, 1 y, 2 z), from the ramp `colours`.
const wood = (colours, axis, seed) => (c) => {
  const p = c.L;
  const [a, b] = [0, 1, 2].filter((k) => k !== axis);
  const across = p[a] * 0.85 + p[b] * 0.4 + fbm(p, 6, seed) * 5;
  const rings = Math.sin(across * 1.7 + Math.sin(p[axis] * 0.21 + seed) * 1.2);
  const fleck = noise3([p[a] * 3, p[b] * 3, p[axis] * 0.3], 1, seed + 5);
  const t = 0.52 + 0.2 * rings + 0.22 * fleck + 0.08 * c.N[1];
  return [...ramp(colours, clamp(t * foot(c.P)), dith(c.P, seed)), 255];
};

/// Brass: brighter where it faces up, a soft band of light across it. `dull` darkens it towards old,
/// tarnished brass (0 to about 0.25); `patina` scatters a few green spots.
const brass = (seed, { dull = 0, patina = true } = {}) => (c) => {
  const p = c.P;
  const band = Math.cos((p[1] * 0.55 + p[0] * 0.25 + p[2] * 0.2) + seed) * 0.5 + 0.5;
  const t = 0.42 - dull + 0.14 * c.N[1] + (0.3 - dull) * band ** 2 + fbm(p, 4, seed) * 0.12;
  if (patina && hash3(p[0] * 2, p[1] * 2, p[2] * 2, seed + 40) > 0.993) return [...R.patina[hash3(p[0], p[1], p[2], 3) > 0.5 ? 1 : 0], 255];
  return [...ramp(R.brass, clamp(t * foot(p)), dith(p, seed), 0.5), 255];
};

/// A plain worn surface from a ramp: a broad shade, a fine grain, lighter where it faces up.
const plain = (colours, seed, base = 0.55, grain = 0.25, amount = 0.9) => (c) => {
  const t = base + 0.1 * c.N[1] + fbm(c.P, 4, seed) * grain + (hash3(c.P[0] * 2, c.P[1] * 2, c.P[2] * 2, seed) - 0.5) * 0.12;
  return [...ramp(colours, clamp(t * foot(c.P)), dith(c.P, seed), amount), 255];
};

/// Distance from a point (x, y) to the segment from a to b.
function toSegment(x, y, a, b) {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const k = clamp(((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy || 1));
  return Math.hypot(x - (a[0] + dx * k), y - (a[1] + dy * k));
}

// ------------------------------------------------------------------ boxes

/// A box of the thing from `from` to `to` (the thing's frame), its faces (front, back, left, right, up,
/// down: frame names) each a material or `{ paint, density }`; `rot` turns it about one axis.
function box(from, to, faces, opt = {}) {
  return { from, to, faces, rot: opt.rot || null, shade: opt.shade !== false, density: opt.density || 1 };
}

/// An octagonal prism about the axis `axis` ('y' or 'z') through `c` (the other two coordinates), its
/// sides `apothem` from the axis, from `a` to `b` along it: four boxes, two turned 45 degrees. `side` paints
/// its eight sides; `caps` its ends ({ up/down } or { front/back }). The four boxes' ends are set apart by
/// 0.02 so that no two ends are drawn in one plane.
function oct(axis, c, apothem, a, b, side, caps = {}, opt = {}) {
  const s = apothem * Math.tan(Math.PI / 8);
  const out = [];
  [[apothem, s, 0], [s, apothem, 0], [apothem, s, 45], [s, apothem, 45]].forEach(([u, v, turn], k) => {
    const off = k * 0.02;
    const faces = {};
    if (axis === 'y') {
      if (u === apothem) Object.assign(faces, { left: side, right: side });
      else Object.assign(faces, { front: side, back: side });
      const lo = caps.down ? a - off : a;
      const hi = caps.up ? b + off : b;
      if (caps.up) faces.up = caps.up;
      if (caps.down) faces.down = caps.down;
      out.push(box([c[0] - u, lo, c[1] - v], [c[0] + u, hi, c[1] + v], faces, {
        ...opt,
        rot: turn ? { axis: 'y', angle: turn, origin: [c[0], a, c[1]] } : null,
      }));
    } else {
      if (u === apothem) Object.assign(faces, { left: side, right: side });
      else Object.assign(faces, { up: side, down: side });
      const lo = caps.back ? a - off : a;
      const hi = caps.front ? b + off : b;
      if (caps.front) faces.front = caps.front;
      if (caps.back) faces.back = caps.back;
      out.push(box([c[0] - u, c[1] - v, lo], [c[0] + u, c[1] + v, hi], faces, {
        ...opt,
        rot: turn ? { axis: 'z', angle: turn, origin: [c[0], c[1], a] } : null,
      }));
    }
  });
  return out;
}

/// The same boxes turned about an axis through `origin` (a placement, not a shape): only for boxes not
/// turned yet.
function turned(boxes, axis, angle, origin) {
  return boxes.map((b) => ({ ...b, rot: { axis, angle, origin } }));
}

// ------------------------------------------------------------------ geometry

const deg = Math.PI / 180;
/// A point turned about an axis through `o` by `angle` degrees, right-handed (as the game turns a box).
function rotate(p, rot) {
  if (!rot) return p;
  const [o, a] = [rot.origin, rot.angle * deg];
  const [x, y, z] = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
  const [cs, sn] = [Math.cos(a), Math.sin(a)];
  let q;
  if (rot.axis === 'x') q = [x, y * cs - z * sn, y * sn + z * cs];
  else if (rot.axis === 'y') q = [x * cs + z * sn, y, -x * sn + z * cs];
  else q = [x * cs - y * sn, x * sn + y * cs, z];
  return [q[0] + o[0], q[1] + o[1], q[2] + o[2]];
}
const rotateDir = (n, rot) => (rot ? rotate(n, { ...rot, origin: [0, 0, 0] }) : n);

/// The frame's faces as the model names them, and each one's normal in the frame.
const FACE = {
  front: ['north', [0, 0, 1]],
  back: ['south', [0, 0, -1]],
  right: ['west', [1, 0, 0]],
  left: ['east', [-1, 0, 0]],
  up: ['up', [0, 1, 0]],
  down: ['down', [0, -1, 0]],
};

/// Where (s, t) across a model face is in its box, as fractions of the frame box (fx, fy, fz): the game's
/// own mapping of a face's uv (north: u runs from the box's +x end; up: v runs from its -z end), with the
/// model's x and z the frame's turned half round.
function faceFraction(face, s, t) {
  switch (face) {
    case 'north': return [s, 1 - t, 1];
    case 'south': return [1 - s, 1 - t, 0];
    case 'west': return [1, 1 - t, s];
    case 'east': return [0, 1 - t, 1 - s];
    case 'up': return [1 - s, 1, 1 - t];
    default: return [1 - s, 0, t];
  }
}

/// A face's size in units: across (s) and down (t).
function faceSize(name, d) {
  if (name === 'front' || name === 'back') return [d[0], d[1]];
  if (name === 'left' || name === 'right') return [d[2], d[1]];
  return [d[0], d[2]];
}

const r3 = (v) => Math.round(v * 1000) / 1000;
/// A frame point in the model's units: its x and z turned half round about the model's middle.
const frameToModel = (p) => [r3(8 - p[0]), r3(p[1]), r3(8 - p[2])];

// ------------------------------------------------------------------ building one thing

/// Paints every face of `boxes` into one square picture and writes the model that draws them with it.
function build(name, boxes) {
  const faces = [];
  boxes.forEach((b, bi) => {
    const d = [0, 1, 2].map((k) => b.to[k] - b.from[k]);
    for (const [frameFace, spec] of Object.entries(b.faces)) {
      if (!spec) continue;
      const paint = typeof spec === 'function' ? spec : spec.paint;
      const density = (typeof spec === 'function' ? null : spec.density) || b.density;
      const [su, tu] = faceSize(frameFace, d);
      const w = Math.max(1, Math.round(su * density));
      const h = Math.max(1, Math.round(tu * density));
      faces.push({ bi, frameFace, paint, w, h });
    }
  });
  // Shelves, the tallest faces first.
  const order = [...faces].sort((p, q) => q.h - p.h || q.w - p.w);
  let size = 16;
  for (;;) {
    let [x, y, shelf, ok] = [0, 0, 0, true];
    for (const f of order) {
      if (f.w > size) { ok = false; break; }
      if (x + f.w > size) { x = 0; y += shelf; shelf = 0; }
      f.at = [x, y];
      x += f.w;
      shelf = Math.max(shelf, f.h);
    }
    if (ok && y + shelf <= size) break;
    size *= 2;
    if (size > 1024) throw new Error(`${name}: too many faces`);
  }
  const px = new Uint8Array(size * size * 4);
  for (const f of faces) {
    const b = boxes[f.bi];
    const [modelFace, n] = FACE[f.frameFace];
    const N = rotateDir(n, b.rot);
    for (let j = 0; j < f.h; j++) {
      for (let i = 0; i < f.w; i++) {
        const [s, t] = [(i + 0.5) / f.w, (j + 0.5) / f.h];
        const fr = faceFraction(modelFace, s, t);
        const L = [0, 1, 2].map((k) => b.from[k] + fr[k] * (b.to[k] - b.from[k]));
        const P = rotate(L, b.rot);
        const rgba = f.paint({ P, L, N, s, t, face: f.frameFace, box: b });
        const o = ((f.at[1] + j) * size + f.at[0] + i) * 4;
        for (let k = 0; k < 4; k++) px[o + k] = clamp(Math.round(rgba[k]), 0, 255);
      }
    }
  }
  const elements = boxes.map((b, bi) => {
    const lo = frameToModel(b.to);
    const hi = frameToModel(b.from);
    const el = { from: [lo[0], b.from[1], lo[2]].map(r3), to: [hi[0], b.to[1], hi[2]].map(r3) };
    if (b.rot) {
      // The model's x and z are the frame's turned half round: a turn about x or z goes the other way.
      const angle = b.rot.axis === 'y' ? b.rot.angle : -b.rot.angle;
      el.rotation = { angle: r3(angle), axis: b.rot.axis, origin: frameToModel(b.rot.origin) };
    }
    if (!b.shade) el.shade = false;
    el.faces = {};
    for (const f of faces.filter((q) => q.bi === bi)) {
      const k = 16 / size;
      el.faces[FACE[f.frameFace][0]] = {
        uv: [f.at[0] * k, f.at[1] * k, (f.at[0] + f.w) * k, (f.at[1] + f.h) * k].map(r3),
        texture: '#0',
      };
    }
    return el;
  });
  const model = { textures: { 0: name, particle: name }, elements };
  // The bounds of what is drawn, in the frame's units, the boxes turned.
  const lo = [Infinity, Infinity, Infinity];
  const hi = [-Infinity, -Infinity, -Infinity];
  for (const b of boxes) {
    for (let k = 0; k < 8; k++) {
      const c = rotate([k & 1 ? b.to[0] : b.from[0], k & 2 ? b.to[1] : b.from[1], k & 4 ? b.to[2] : b.from[2]], b.rot);
      for (let a = 0; a < 3; a++) {
        lo[a] = Math.min(lo[a], c[a]);
        hi[a] = Math.max(hi[a], c[a]);
      }
    }
  }
  for (const e of elements) {
    for (const v of [...e.from, ...e.to]) if (v < -16 || v > 32) throw new Error(`${name}: a box leaves -16..32`);
  }
  return { name, model, png: encodeRGBA(px, size), size, lo, hi, boxes: boxes.length };
}

// ------------------------------------------------------------------ PNG, 8-bit RGBA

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
  const out = Buffer.alloc(12 + data.length);
  out.writeUInt32BE(data.length, 0);
  out.write(type, 4, 'ascii');
  data.copy(out, 8);
  out.writeUInt32BE(crc32(out.subarray(4, 8 + data.length)), 8 + data.length);
  return out;
}
function encodeRGBA(px, size) {
  const raw = Buffer.alloc((size * 4 + 1) * size);
  for (let y = 0; y < size; y++) {
    raw[y * (size * 4 + 1)] = 0;
    Buffer.from(px.buffer, y * size * 4, size * 4).copy(raw, y * (size * 4 + 1) + 1);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', zlib.deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

// ------------------------------------------------------------------ the things

/// The alarm clock: a round body of oxblood enamel on two brass feet, its dial in a brass bezel, two bells
/// and their hammer on top, a winding key at the back. 18 cm tall without its bells.
function alarmClock() {
  const [cx, cy, r] = [0, 6.5, 4.5];
  const enamel = plain(R.oxblood, 11, 0.55, 0.3);
  const dialR = 3.6;
  // Ten past ten: the hour hand a little past the 10, the minute hand on the 2.
  const hands = [[305, 2.0, 0.26], [60, 3.0, 0.17]];
  const dial = (c) => {
    const [x, y] = [c.P[0] - cx, c.P[1] - cy];
    const rr = Math.hypot(x, y);
    const d = dith(c.P, 3);
    if (rr > dialR) {
      const light = Math.cos(Math.atan2(y, x) - 2.3) * 0.5 + 0.5;
      const lip = rr > r - 0.45 ? -0.15 : 0;
      return [...ramp(R.brass, clamp(0.28 + 0.36 * light + lip), d, 0.5), 255];
    }
    const ang = (Math.atan2(x, y) / deg + 360) % 360;
    for (const [a, len, w] of hands) {
      const tip = [Math.sin(a * deg) * len, Math.cos(a * deg) * len];
      if (toSegment(x, y, [0, 0], tip) < w) return [...R.ink[0], 255];
    }
    if (rr < 0.4) return [...ramp(R.brass, 0.6, d), 255];
    const mark = Math.round(ang / 30) * 30;
    const along = Math.abs(((ang - mark + 540) % 360) - 180) * deg * rr;
    const major = mark % 90 === 0;
    if (rr > (major ? 2.75 : 3.0) && rr < 3.4 && along < (major ? 0.32 : 0.2)) return [...R.ink[1], 255];
    const t = 0.78 - 0.3 * (rr / dialR) ** 4;
    return [...ramp(R.enamel, clamp(t), d, 0.3), 255];
  };
  const back = (c) => {
    const rr = Math.hypot(c.P[0] - cx, c.P[1] - cy);
    if (rr > r - 0.5) return brass(4, { dull: 0.15, patina: false })(c);
    return enamel(c);
  };
  const b = brass(2, { dull: 0.18, patina: false });
  const out = [];
  // The body: the dial on its front at a finer grain than the rest (two pixels a unit).
  out.push(...oct('z', [cx, cy], r, -2, 2, enamel, { front: { paint: dial, density: 2 }, back }));
  // The bells, tilted out, and the bar that carries them.
  for (const side of [-1, 1]) {
    const bx = cx + side * 2.6;
    const bell = [
      ...oct('y', [bx, 0], 1.9, 10.6, 11.3, b, { up: b, down: b }),
      ...oct('y', [bx, 0], 1.2, 11.3, 11.8, b, { up: b }),
    ];
    // Low domes, level, a little apart.
    out.push(...bell);
  }
  out.push(box([cx - 0.3, 10.9, -0.3], [cx + 0.3, 11.9, 0.3], { front: b, back: b, left: b, right: b }));
  out.push(box([cx - 0.6, 11.9, -0.45], [cx + 0.6, 12.4, 0.45], { front: b, back: b, left: b, right: b, up: b, down: b }));
  out.push(box([cx - 3.4, 10.4, -0.4], [cx + 3.4, 10.9, 0.4], { front: b, back: b, up: b, down: b, left: b, right: b }));
  // The feet, splayed.
  for (const side of [-1, 1]) {
    const fx = cx + side * 2.9;
    const leg = box([fx - 0.45, 0.029, -1.0], [fx + 0.45, 2.7, 1.0], { front: b, back: b, left: b, right: b, down: b });
    out.push(...turned([leg], 'z', side * 15, [fx, 2.7, 0]));
  }
  // The winding key at the back.
  out.push(box([cx - 0.3, cy - 0.3, -3.0], [cx + 0.3, cy + 0.3, -2.0], { left: b, right: b, up: b, down: b }));
  out.push(box([cx - 1.3, cy - 0.9, -3.4], [cx + 1.3, cy + 0.9, -3.0], { front: b, back: b, left: b, right: b, up: b, down: b }));
  return build('alarm_clock', out);
}

/// A book lying flat, centred at (cx, cz) and lifted by y0: its boards of cloth, its spine on the left with
/// two gilt bands and a darker label, the cream page block between the boards.
function book(o) {
  const { cx = 0, cz = 0, y0 = 0, w, h, t, cloth, seed, label = false, stain = null } = o;
  const [x0, x1, z0, z1] = [cx - w / 2, cx + w / 2, cz - h / 2, cz + h / 2];
  const board = 0.35;
  const spine = 0.7;
  const local = (c) => [c.L[0] - cx, c.L[1] - y0, c.L[2] - cz];
  const tape = (c) => [...ramp(R.bakelite, 0.7 + (hash3(c.L[0] * 3, c.L[1] * 3, c.L[2] * 3, seed) - 0.5) * 0.2, dith(c.L, seed + 4)), 255];
  const cover = (c) => {
    const [x, , z] = local(c);
    const d = dith(c.L, seed);
    const ex = Math.min(x - (-w / 2 + spine), w / 2 - x);
    const ez = Math.min(z + h / 2, h / 2 - z);
    const edge = Math.min(ex, ez);
    let tone = 0.42 + (hash3(c.L[0] * 3, c.L[1] * 3, c.L[2] * 3, seed) - 0.5) * 0.08;
    // The side towards the fore-edge faded by the sun.
    tone += 0.1 * clamp((x + w / 2) / w) ** 2;
    if (edge < 0.9) tone += 0.16;
    if (ex < 1.6 && ez < 1.6) tone += 0.12;
    // One ring where a cup stood, on some covers.
    if (stain && c.face === 'up' && Math.abs(Math.hypot(x - stain[0], z - stain[1]) - 2.1) < 0.3) tone -= 0.14;
    // A blind-stamped border a unit in from the edges.
    if (c.face === 'up' && Math.abs(edge - 1.1) < 0.35) tone -= 0.2;
    if (label && c.face === 'up') {
      const [lx, lz] = [x - 0.6, z + h * 0.18];
      if (Math.abs(lx) < 3.2 && Math.abs(lz) < 1.9) {
        if (Math.abs(lx) > 2.9 || Math.abs(lz) > 1.6) return [...R.paper[0], 255];
        const pencil = (row, end) => Math.abs(lz - row) < 0.2 && lx > -2.2 && lx < end && hash3(lx * 3, row * 7, 0, seed) > 0.35;
        if (pencil(-0.5, 2.0) || pencil(0.5, 0.6)) return [...ramp(R.card, 0.45, d), 255];
        return [...ramp(R.paper, clamp(0.62 + fbm(c.L, 3, seed) * 0.2), d), 255];
      }
    }
    if (c.face !== 'up' && c.face !== 'down') tone -= 0.12;
    // The notebook's spine is a dark cloth tape that wraps a little onto its covers.
    if (label && x < -w / 2 + spine + 1.3) return tape(c);
    return [...ramp(cloth, clamp(tone * foot(c.P)), d, 0.25), 255];
  };
  const spinePaint = (c) => {
    const [, , z] = local(c);
    const d = dith(c.L, seed + 1);
    const fromEnd = h / 2 - Math.abs(z);
    if (c.face === 'left' && (Math.abs(fromEnd - 2.0) < 0.35 || Math.abs(fromEnd - 3.2) < 0.25)) {
      return [...ramp(R.brass, clamp(0.55 + fbm(c.L, 2, seed) * 0.6), d), 255];
    }
    if (c.face === 'left' && Math.abs(z) < 2.6 && !label) return [...ramp(cloth, 0.1, d), 255];
    if (label) return tape(c);
    return cover(c);
  };
  const pages = (c) => {
    const p = local(c);
    const d = dith(c.L, seed + 2);
    let tone = 0.62 + 0.22 * Math.sin(p[1] * 9 + fbm(c.L, 3, seed) * 4) + fbm(c.L, 4, seed + 3) * 0.2;
    if (hash3(c.L[0] * 2, c.L[1] * 2, c.L[2] * 2, seed + 9) > 0.96) tone -= 0.35;
    return [...ramp(R.pages, clamp(tone), d), 255];
  };
  const xs = x0 + spine;
  return [
    box([xs, y0, z0], [x1, y0 + board, z1], { front: cover, back: cover, right: cover, up: cover }),
    box([xs, y0 + t - board, z0], [x1, y0 + t, z1], { front: cover, back: cover, right: cover, up: cover, down: cover }),
    box([x0, y0, z0], [xs, y0 + t, z1], { front: spinePaint, back: spinePaint, left: spinePaint, up: spinePaint }),
    box([xs, y0 + board, z0 + 0.3], [x1 - 0.3, y0 + t - board, z1 - 0.3], { front: pages, back: pages, right: pages }),
  ];
}

/// The four photographs: a print in a dark wooden frame on a card back, leaning back 14 degrees on its
/// stand, 13 units (20 cm) square.
const LEAN = 14;
function photograph(name, scene, seed) {
  const S = 13;
  const half = S / 2;
  const mould = 1.5;
  const prints = print(scene, 30, seed);
  const pr = (c) => {
    const [i, j] = [Math.min(29, Math.floor(c.s * 30)), Math.min(29, Math.floor(c.t * 30))];
    return [...prints[j * 30 + i], 255];
  };
  const frameWood = (axis) => (c) => {
    const base = wood(R.walnutDark, axis, seed + 3)(c);
    // The inner edge of the moulding catches the light.
    const [x, y] = [c.L[0], c.L[1]];
    const inner = Math.max(Math.abs(x) - (half - mould), Math.abs(y - half) - (half - mould));
    if (c.face === 'front' && inner < 0.4) return [...ramp(R.brass, 0.55 + 0.25 * Math.sign(-x - (y - half)), dith(c.L, seed)), 255];
    return base;
  };
  const board = plain(R.card, seed + 5, 0.4, 0.1, 0.3);
  // The back: kraft card held by four small brass turn-buttons, a darker paper tape along its edges.
  const card = (c) => {
    const [x, y] = [c.L[0], c.L[1] - half];
    if (c.face === 'back') {
      const edge = Math.min(half - Math.abs(x), half - Math.abs(y));
      for (const [bx, by] of [[0, half - 1.3], [0, -half + 1.3], [half - 1.3, 0], [-half + 1.3, 0]]) {
        if (Math.abs(x - bx) < 0.6 && Math.abs(y - by) < 0.6) return [...ramp(R.brass, 0.4, dith(c.L, seed)), 255];
      }
      if (edge < 0.9) return [...ramp(R.card, 0.15, dith(c.L, seed + 1), 0.3), 255];
    }
    return board(c);
  };
  const horiz = frameWood(0);
  const vert = frameWood(1);
  const lean = (bx) => turned(bx, 'x', -LEAN, [0, 0, -0.5]);
  const out = lean([
    box([-half, 0, -0.5], [half, S, 0], { back: card, left: card, right: card, up: card }),
    box([-half + mould, mould, 0], [half - mould, S - mould, 0.1], { front: { paint: pr, density: 3 } }),
    box([-half, 0, 0], [half, mould, 0.8], { front: horiz, up: horiz, left: horiz, right: horiz }),
    box([-half, S - mould, 0], [half, S, 0.8], { front: horiz, up: horiz, down: horiz, left: horiz, right: horiz }),
    box([-half, mould, 0], [-half + mould, S - mould, 0.8], { front: vert, left: vert, right: vert }),
    box([half - mould, mould, 0], [half, S - mould, 0.8], { front: vert, left: vert, right: vert }),
  ]);
  // The stand: a strip of card from two thirds up the back down to the desk behind.
  const top = rotate([0, 8.5, -0.5], { axis: 'x', angle: -LEAN, origin: [0, 0, -0.5] });
  const swing = 38;
  const lowest = (len) => {
    const b = box([-1, top[1] - len, top[2] - 0.4], [1, top[1], top[2]], {}, { rot: { axis: 'x', angle: swing, origin: top } });
    let m = Infinity;
    for (let k = 0; k < 8; k++) {
      const p = rotate([k & 1 ? b.to[0] : b.from[0], k & 2 ? b.to[1] : b.from[1], k & 4 ? b.to[2] : b.from[2]], b.rot);
      m = Math.min(m, p[1]);
    }
    return m;
  };
  let [lo, hi] = [1, 20];
  for (let k = 0; k < 40; k++) {
    const mid = (lo + hi) / 2;
    if (lowest(mid) > 0) lo = mid;
    else hi = mid;
  }
  const len = lo;
  out.push(box([-1, top[1] - len, top[2] - 0.4], [1, top[1], top[2]], { back: card, left: card, right: card, front: card, down: card }, {
    rot: { axis: 'x', angle: swing, origin: top },
  }));
  return build(name, out);
}

/// The vase: celadon glaze over a turned body, crackled, pooling darker at the foot, its unglazed foot ring,
/// a dark mouth. 19 units (30 cm) tall.
function vase() {
  // Foot, body, shoulder, neck, lip.
  const profile = [
    [0, 1, 3.0],
    [1, 10.5, 4.8],
    [10.5, 13, 3.7],
    [13, 17, 2.0],
    [17, 19, 2.6],
  ];
  const cells = 2.4;
  const crackle = (p) => {
    // The distance to the nearest edge between two cells of a Voronoi pattern.
    const q = p.map((v) => v / cells + 4096);
    const i = q.map(Math.floor);
    let [d1, d2] = [9, 9];
    for (let a = -1; a <= 1; a++) {
      for (let b = -1; b <= 1; b++) {
        for (let c = -1; c <= 1; c++) {
          const cell = [i[0] + a, i[1] + b, i[2] + c];
          const pt = cell.map((v, k) => v + hash3(cell[0], cell[1], cell[2], 70 + k));
          const d = Math.hypot(pt[0] - q[0], pt[1] - q[1], pt[2] - q[2]);
          if (d < d1) [d1, d2] = [d, d1];
          else if (d < d2) d2 = d;
        }
      }
    }
    return (d2 - d1) * cells;
  };
  const glaze = (c) => {
    const p = c.P;
    const d = dith(p, 21);
    if (p[1] < 1) return [...ramp(R.biscuit, clamp(0.5 + fbm(p, 2, 4) * 0.6), d), 255];
    const top = profile[profile.length - 1];
    const rr = Math.hypot(p[0], p[2]);
    if (c.face === 'up' && p[1] >= top[1] - 0.1 && rr < top[2] - 0.8) {
      return [...ramp(R.hollow, clamp(rr / (top[2] - 0.8)) * 0.5, d), 255];
    }
    const around = Math.atan2(p[0], p[2]) / deg;
    const sheen = Math.max(0, Math.cos((around + 35) * deg)) ** 6 * (p[1] > 3 && p[1] < 13 ? 1 : 0.3);
    let tone = 0.5 + 0.18 * (p[1] / 19) + 0.1 * c.N[1] + fbm(p, 9, 22) * 0.03 + sheen * 0.3;
    if (p[1] < 3) tone -= 0.15 * (1 - p[1] / 3);
    if (crackle(p) < 0.08) tone -= 0.12;
    return [...ramp(R.celadon, clamp(tone), d, 0.35), 255];
  };
  const out = [];
  profile.forEach(([a, b, r], k) => {
    const next = profile[k + 1];
    const prev = profile[k - 1];
    const caps = {};
    if (!next || next[2] < r) caps.up = glaze;
    if (prev && prev[2] < r) caps.down = glaze;
    out.push(...oct('y', [0, 0], r, a, b, glaze, caps));
  });
  return build('vase', out);
}

/// The dead plant: a terracotta pot, white with the salts of old water under its rim, dry soil, and the
/// grey twigs of what grew in it, four crossed planes. 32 units (50 cm) to the twigs' top.
function deadPlant() {
  const pot = [
    [0, 1, 3.3],
    [1, 4, 3.7],
    [4, 7.5, 4.1],
    [7.5, 10, 4.7],
  ];
  const rimTop = 10;
  const clay = (c) => {
    const p = c.P;
    const d = dith(p, 31);
    const rr = Math.hypot(p[0], p[2]);
    if (c.face === 'up' && p[1] >= rimTop - 0.1) {
      if (rr < 3.8) {
        let tone = 0.45 + fbm(p, 1.5, 33) * 0.6 - 0.3 * clamp((rr - 2.8) / 1.0);
        if (hash3(p[0] * 2, 0, p[2] * 2, 34) > 0.93) return [...ramp(R.twig, 0.5, d), 255];
        return [...ramp(R.soil, clamp(tone), d), 255];
      }
      return [...ramp(R.terracotta, clamp(0.72 + fbm(p, 2, 35) * 0.3), d), 255];
    }
    let tone = 0.48 + 0.12 * c.N[1] + fbm(p, 6, 36) * 0.16 + (hash3(p[0] * 3, p[1] * 3, p[2] * 3, 37) - 0.5) * 0.1;
    // The rim's band stands out; the salts gather just under it.
    if (p[1] > 7.5) tone += 0.1;
    const salt = fbm(p, 2, 38) + 0.2 - Math.abs(p[1] - 6.8) * 0.22;
    if (p[1] < 7.5 && salt > 0.2) return [...ramp(R.crust, clamp(0.4 + salt), d), 255];
    return [...ramp(R.terracotta, clamp(tone * foot(p)), d), 255];
  };
  const out = [];
  pot.forEach(([a, b, r], k) => {
    const next = pot[k + 1];
    const caps = {};
    if (!next || next[2] < r) caps.up = clay;
    if (k > 0 && pot[k - 1][2] < r) caps.down = clay;
    out.push(...oct('y', [0, 0], r, a, b, clay, caps));
  });
  // The twigs: stems from the soil, each forking twice, drawn on four upright planes through the middle.
  const planes = [45, -45];
  const stems = planes.map((_, k) => {
    const segs = [];
    const grow = (x, y, ang, len, width, depth, seed) => {
      const [ex, ey] = [x + Math.sin(ang * deg) * len, y + Math.cos(ang * deg) * len];
      segs.push([[x, y], [ex, ey], width, depth]);
      if (depth >= 1) return;
      const n = 2;
      for (let i = 0; i < n; i++) {
        const t = 0.45 + 0.4 * rnd(i, depth, seed);
        const [bx, by] = [x + (ex - x) * t, y + (ey - y) * t];
        const turn = (i % 2 ? 1 : -1) * (18 + 22 * rnd(i, depth + 4, seed));
        grow(bx, by, ang + turn, len * (0.5 + 0.2 * rnd(i, depth + 8, seed)), width * 0.7, depth + 1, seed * 3 + i + 1);
      }
    };
    const base = [-1.0, 1.0];
    base.forEach((bx, i) => grow(bx * (k % 2 ? 0.8 : 1), rimTop - 0.5, (bx * 16) + (rnd(i, k, 5) - 0.5) * 14, 13 + 6 * rnd(i, k, 6), 0.55, 0, 50 + k * 7 + i));
    return segs;
  });
  planes.forEach((angle, k) => {
    // A plane along x (z = 0) turned `angle` about y; the one at 90 degrees is a plane along z instead.
    const along = angle === 90 ? (c) => c.L[2] : (c) => c.L[0];
    const twig = (c) => {
      const [a, y] = [along(c), c.L[1]];
      let best = null;
      for (const [p0, p1, w, depth] of stems[k]) {
        if (toSegment(a, y, p0, p1) < 0.95 && (best === null || depth < best)) best = depth;
      }
      if (best === null) return [0, 0, 0, 0];
      const tone = 0.32 + 0.22 * best + (y - rimTop) / 60 + noise3([a, y, k], 3, 60) * 0.15;
      return [...ramp(R.twig, clamp(tone), dith([a, y, k], 61)), 255];
    };
    const opt = { shade: false };
    if (angle === 90) {
      out.push(box([0, rimTop - 0.5, -12], [0, 32, 12], { left: twig, right: twig }, opt));
    } else {
      const plane = box([-12, rimTop - 0.5, 0], [12, 32, 0], { front: twig, back: twig }, opt);
      out.push(...(angle ? turned([plane], 'y', angle, [0, 0, 0]) : [plane]));
    }
  });
  return build('dead_plant', out);
}

/// The gramophone: a walnut case on its darker plinth with a moulded panel and brass corners, a crank on its
/// right, the green felt platter under a black record with its oxblood label, a nickel tonearm, and the
/// brass horn rising from the back on its neck and opening forwards in six widening rings.
function gramophone() {
  const W = 9;
  const caseTop = 10;
  const walnut = wood(R.walnut, 0, 81);
  const walnutZ = wood(R.walnut, 2, 82);
  const plinth = wood(R.walnutDark, 0, 83);
  const b = brass(84);
  const nickel = plain(R.nickel, 85, 0.55, 0.3);
  const panel = (base) => (c) => {
    // The moulded panel of each side: a groove a unit and a half in, lit along its top and left; brass
    // corners at the top and the foot of each upright edge.
    const p = c.L;
    const across = c.face === 'front' || c.face === 'back' ? p[0] : p[2];
    const [u, v] = [W - Math.abs(across), Math.min(p[1] - 1, caseTop - p[1])];
    if (u < 1.6 && v < 1.6) return b(c);
    const g = Math.min(u, v);
    if (Math.abs(g - 1.6) < 0.35) return [...ramp(R.walnutDark, 0.3, dith(p, 86)), 255];
    if (Math.abs(g - 2.1) < 0.25) return [...ramp(R.walnut, 0.85, dith(p, 87)), 255];
    return base(c);
  };
  const out = [];
  out.push(box([-W - 0.6, 0, -W - 0.6], [W + 0.6, 1, W + 0.6], { front: plinth, back: plinth, left: plinth, right: plinth, up: plinth }));
  out.push(box([-W, 1, -W], [W, caseTop, W], { front: panel(walnut), back: panel(walnut), left: panel(walnutZ), right: panel(walnutZ) }));
  out.push(box([-W - 0.4, caseTop, -W - 0.4], [W + 0.4, caseTop + 0.6, W + 0.4], { front: plinth, back: plinth, left: plinth, right: plinth, up: walnut, down: plinth }));
  // The crank on the right side.
  out.push(box([W, 5, -0.4], [W + 2, 5.8, 0.4], { front: nickel, back: nickel, up: nickel, down: nickel }));
  out.push(box([W + 2, 4.6, -0.5], [W + 2.6, 9.0, 0.5], { front: nickel, back: nickel, left: nickel, right: nickel, up: nickel, down: nickel }));
  out.push(box([W + 2.6, 8.0, -0.6], [W + 4.0, 9.2, 0.6], { front: plain(R.bakelite, 88), back: plain(R.bakelite, 88), right: plain(R.bakelite, 88), up: plain(R.bakelite, 88), down: plain(R.bakelite, 88) }));
  // The platter and the record, a little left of the middle and to the front.
  const [px, pz] = [-1.2, 1.2];
  const plateTop = caseTop + 0.6;
  out.push(...oct('y', [px, pz], 7.4, plateTop, plateTop + 0.5, plain(R.felt, 89, 0.6, 0.4)));
  const record = (c) => {
    const p = c.P;
    const [x, z] = [p[0] - px, p[2] - pz];
    const rr = Math.hypot(x, z);
    const d = dith(p, 90);
    if (c.face !== 'up') return [...ramp(R.vinyl, 0.45, d), 255];
    if (rr < 0.35) return [...R.vinyl[0], 255];
    if (rr < 2.3) {
      if (Math.abs(rr - 1.9) < 0.15) return [...ramp(R.paper, 0.5, d), 255];
      return [...ramp(R.oxblood, clamp(0.55 + fbm(p, 1.5, 91) * 0.4), d), 255];
    }
    const ang = Math.atan2(z, x);
    const sheen = Math.max(0, Math.cos(2 * (ang - 0.6))) ** 10;
    const groove = Math.floor(rr * 3) % 2 ? 0.08 : 0;
    const edge = rr > 6.6 ? 0.2 : rr < 2.7 ? 0.1 : 0;
    return [...ramp(R.vinyl, clamp(0.2 + groove + edge + sheen * 0.55 + (hash3(rr * 6, 0, 0, 92) - 0.5) * 0.1), d), 255];
  };
  out.push(...oct('y', [px, pz], 7.1, plateTop + 0.5, plateTop + 0.8, record, { up: record }));
  out.push(box([px - 0.25, plateTop + 0.8, pz - 0.25], [px + 0.25, plateTop + 1.5, pz + 0.25], { front: nickel, back: nickel, left: nickel, right: nickel, up: nickel }));
  // The tonearm: its post at the back right, the arm over the record, the soundbox on the outer grooves.
  const [ax, az] = [6.0, -6.0];
  out.push(...oct('y', [ax, az], 1.0, plateTop - 0.6, plateTop + 1.6, nickel, { up: nickel }));
  const armY = plateTop + 1.2;
  const arm = [box([ax - 0.3, armY, az - 0.3], [ax + 0.3, armY + 0.6, az + 8.6], { left: nickel, right: nickel, up: nickel, down: nickel, front: nickel })];
  out.push(...turned(arm, 'y', -32, [ax, armY, az]));
  const head = rotate([ax, armY, az + 8.6], { axis: 'y', angle: -32, origin: [ax, armY, az] });
  const sb = [box([head[0] - 1.1, plateTop + 0.85, head[2] - 0.5], [head[0] + 1.1, plateTop + 1.9, head[2] + 0.5], { front: nickel, back: nickel, left: nickel, right: nickel, up: nickel })];
  out.push(...turned(sb, 'y', -32, [head[0], plateTop + 0.85, head[2]]));
  // The horn's neck: up from the post's back and over to the horn's throat.
  const [hx, hy] = [3.0, 21.0];
  out.push(box([ax - 0.7, plateTop + 1.6, az - 1.7], [ax + 0.7, hy + 0.7, az - 0.3], { front: b, back: b, left: b, right: b }));
  out.push(box([hx - 0.7, hy - 0.7, az - 1.7], [ax + 0.7, hy + 0.7, az - 0.3], { front: b, back: b, up: b, down: b, left: b, right: b }));
  // The horn: six rings, each wider, along the frame's front.
  const hornBrass = brass(93, { dull: 0.12 });
  const seam = (c) => {
    const p = c.P;
    const ang = (Math.atan2(p[1] - hy, p[0] - hx) / deg + 360 + 22.5) % 45;
    if (Math.min(ang, 45 - ang) * deg * Math.hypot(p[1] - hy, p[0] - hx) < 0.45) return [...ramp(R.brass, 0.14, dith(p, 94), 0.4), 255];
    return hornBrass(c);
  };
  const rings = [
    [az - 1.7, az + 1.5, 1.3],
    [az + 1.5, az + 4.6, 2.1],
    [az + 4.6, az + 7.6, 3.2],
    [az + 7.6, az + 10.4, 4.6],
    [az + 10.4, az + 12.8, 6.4],
    [az + 12.8, az + 14.4, 8.6],
  ];
  // The bell's rolled lip, a little wider than the last ring; its front shows the throat as flat rings,
  // darkest in the middle, and the lip's brass around them.
  const last = rings[rings.length - 1];
  const lipR = last[2] + 0.6;
  const mouth = (c) => {
    const p = c.P;
    const rr = Math.hypot(p[0] - hx, p[1] - hy);
    const inner = lipR - 1.2;
    if (rr > inner) return [...ramp(R.brass, clamp(0.3 + 0.25 * (rr > lipR - 0.6 ? 1 : 0)), dith(p, 95), 0.4), 255];
    const ring = Math.floor((rr / inner) * 4);
    return [...R.hollow[[0, 2, 4, 5][Math.min(3, ring)]], 255];
  };
  rings.forEach(([a, z1, r], k) => {
    out.push(...oct('z', [hx, hy], r, a, z1, seam, { back: seam }));
  });
  out.push(...oct('z', [hx, hy], lipR, last[1], last[1] + 0.8, hornBrass, { back: hornBrass, front: { paint: mouth, density: 1.5 } }));
  return build('gramophone', out);
}

// ------------------------------------------------------------------ the books

const BOOK = { w: 13, h: 17, t: 2.4 };

// ------------------------------------------------------------------ write

const THINGS = () => [
  alarmClock(),
  build('book_oxblood', book({ ...BOOK, cloth: R.oxblood, seed: 101, stain: [1.6, -2.5] })),
  build('book_teal', book({ ...BOOK, w: 12.4, h: 16.2, t: 2.2, cloth: R.teal, seed: 111 })),
  build('notebook', book({ w: 12, h: 16.6, t: 1.2, cloth: R.mustard, seed: 121, label: true })),
  build('book_stack', [
    ...book({ w: 15, h: 19.5, t: 3.0, cloth: R.bottle, seed: 131 }),
    ...turned(book({ cx: 0.5, cz: -0.4, y0: 3.0, w: 12.6, h: 16.4, t: 2.0, cloth: R.oxblood, seed: 141 }), 'y', 8, [0.5, 3.0, -0.4]),
    ...turned(book({ cx: -0.4, cz: 0.4, y0: 5.0, w: 10.8, h: 14.6, t: 2.6, cloth: R.teal, seed: 151 }), 'y', -6, [-0.4, 5.0, 0.4]),
  ]),
  photograph('photo_corridor', SCENES.corridor, 1880),
  photograph('photo_room', SCENES.room, 1891),
  photograph('photo_stair', SCENES.stair, 1902),
  photograph('photo_courtyard', SCENES.courtyard, 1913),
  vase(),
  deadPlant(),
  gramophone(),
];

module.exports = { THINGS, frameToModel, rotate, LEAN };

if (require.main === module) {
  const here = __dirname;
  const write = (file, bytes) => {
    fs.mkdirSync(path.dirname(path.join(here, file)), { recursive: true });
    fs.writeFileSync(path.join(here, file), bytes);
  };
  for (const t of THINGS()) {
    write(`models/item/${t.name}.json`, `${JSON.stringify(t.model)}\n`);
    write(`textures/item/${t.name}.png`, t.png);
    const f = (v) => v.map((x) => x.toFixed(3)).join(', ');
    console.log(`${t.name}: ${t.boxes} boxes, ${t.size} px, ${t.png.length} bytes; lo [${f(t.lo)}] hi [${f(t.hi)}]`);
  }
}
