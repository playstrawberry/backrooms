'use strict';
// Draws the pictures of Level 188's things and the white screen at the end of its fall:
//
// - four old photographs, each a sepia print (its frame is the 3D model's): an empty corridor with its
//   ceiling lights, an empty room with a window, a stair going up, a courtyard under a facade of windows.
//   Invented places with nobody in them, drawn here from a few shapes in perspective; faded, grained and
//   spotted like an old print. They stand framed on the city's tables (`design/level-188.md`).
// - the white screen: 64 x 64, opaque white, the camera overlay worn at the end of the fall.
//
// Nothing is copied from any picture. Every pixel is computed, so the same script gives the same bytes.
//
// The photographs are printed into the pictures of their 3D frames by `level188-props.cjs`, which
// takes `SCENES` and `print` from here.
//
//   node level188-things.cjs     writes textures/entity/white_screen.png
const fs = require('node:fs');
const path = require('node:path');
const { rnd, encode } = require('./photo.cjs');

/// The print's tones, from its deepest shadow to its paper.
const DARK = [44, 30, 20];
const LIGHT = [222, 204, 168];

/// A scene is a brightness in 0..1 for a point (x, y) of the print, both 0..1 from its top left.
const SCENES = {
  // One-point perspective down a corridor: dark walls, a floor lighter than them, panels of light down the
  // ceiling growing smaller, and at its far end a bright doorway the eye goes to.
  corridor(x, y) {
    const [vx, vy] = [0.5, 0.46];
    const [px, py] = [x - vx, y - vy];
    // The far end: a wall with an open door full of light.
    const [ex, ey] = [0.09, 0.12];
    if (Math.abs(px) < ex && Math.abs(py) < ey) {
      if (Math.abs(px) < 0.035 && py > -0.07) return 1;
      return 0.3;
    }
    const fog = (v, z) => v + (0.42 - v) * Math.min(1, z / 14);
    if (Math.abs(py) * (ex / ey) >= Math.abs(px)) {
      const z = ey / Math.abs(py) * 4;
      const across = px / Math.abs(py);
      if (py < 0) {
        // The ceiling: a panel of light every few metres, along its middle.
        const panel = ((z % 3) + 3) % 3 < 0.9 && Math.abs(across) < 0.35;
        return panel ? fog(0.98, z * 0.4) : fog(0.36, z);
      }
      // The floor shines a little under each panel.
      const shine = ((z % 3) + 3) % 3 < 0.9 && Math.abs(across) < 0.3;
      return fog(shine ? 0.62 : 0.5, z);
    }
    const z = ex / Math.abs(px) * 4;
    // The walls: dark, a darker skirting along the floor, a door frame now and then.
    const h = py / Math.abs(px);
    if (h > 0.62) return fog(0.12, z);
    if (((z % 5) + 5) % 5 < 0.25) return fog(0.1, z);
    return fog(0.22, z);
  },
  // An empty room: the far wall with a tall window, the side walls, floorboards running away.
  room(x, y) {
    const horizon = 0.62;
    const [l, r, t] = [0.2, 0.8, 0.12];
    if (y > horizon) {
      const d = (y - horizon) / (1 - horizon);
      const u = (x - 0.5) / (0.3 + 0.7 * d);
      const board = Math.abs(((u * 6 + 50) % 1) - 0.5) > 0.44;
      return board ? 0.2 : 0.38 + 0.1 * d;
    }
    if (x < l || x > r) {
      const side = x < l ? (l - x) / l : (x - r) / (1 - r);
      if (y < t * (1 - side) + side * 0) return 0.5;
      return 0.4 - 0.12 * side;
    }
    if (y < t) return 0.66;
    const [wx, wy] = [(x - 0.5) / 0.15, (y - 0.38) / 0.2];
    if (Math.abs(wx) < 1 && Math.abs(wy) < 1) {
      if (Math.abs(wx) < 0.1 || Math.abs(wy) < 0.1) return 0.25;
      return 0.97;
    }
    const glow = Math.max(0, 1 - Math.hypot(wx * 0.5, wy * 0.5)) * 0.12;
    return 0.58 + glow;
  },
  // A stair rising to the right along a wall, its handrail above the steps, a landing's door at the top.
  stair(x, y) {
    const steps = 7;
    const k = Math.min(steps - 1, Math.floor(x * steps));
    const tread = 0.95 - (k + 1) * 0.1;
    const rail = 0.95 - x * 0.7 - 0.3;
    if (Math.abs(y - rail) < 0.03 && x < 0.8) return 0.08;
    const post = Math.abs(((x * steps) % 1) - 0.5) < 0.07 && y > rail && y < tread && x < 0.8;
    if (post) return 0.15;
    if (y > tread) return y < tread + 0.03 ? 0.95 : 0.24;
    if (x > 0.8 && y > 0.1 && y < tread) return 0.06;
    return 0.72;
  },
  // A courtyard at night: a pale band of sky, a dark facade of rows of windows of which a few are lit, the
  // paving in perspective at its foot.
  courtyard(x, y) {
    if (y < 0.2) return 0.82 - y;
    if (y < 0.72) {
      const [col, row] = [Math.floor(x * 7), Math.floor((y - 0.22) * 9)];
      const [cx, cy] = [(x * 7) % 1, ((y - 0.22) * 9) % 1];
      const window = cx > 0.3 && cx < 0.72 && cy > 0.25 && cy < 0.78 && y > 0.22 && y < 0.7;
      if (window) {
        const lit = [[1, 1], [4, 0], [5, 2], [2, 3]].some(([c, r]) => c === col && r === row);
        return lit ? 0.97 : 0.06;
      }
      return 0.24 - 0.06 * y;
    }
    const d = (y - 0.72) / 0.28;
    const u = (x - 0.5) / (0.2 + 0.8 * d);
    const joint = Math.abs(((u * 5 + 50) % 1) - 0.5) > 0.45 || Math.abs(((1 / (d + 0.15)) % 1) - 0.5) > 0.45;
    return joint ? 0.28 : 0.5;
  },
};

/// The print of a scene, `n` x `n`: its brightness supersampled, faded at the corners, grained, a few
/// light specks, then toned from the shadow to the paper.
function print(scene, n, seed) {
  const out = [];
  for (let y = 0; y < n; y++) {
    for (let x = 0; x < n; x++) {
      let v = 0;
      for (let j = 0; j < 4; j++) {
        for (let i = 0; i < 4; i++) v += scene((x + (i + 0.5) / 4) / n, (y + (j + 0.5) / 4) / n);
      }
      v /= 16;
      const [dx, dy] = [(x + 0.5) / n - 0.5, (y + 0.5) / n - 0.5];
      v *= 1 - 0.9 * (dx * dx + dy * dy);
      // A print's real blacks and whites: the tones stretched about the middle.
      v = 0.5 + (v - 0.5) * 1.45;
      v = 0.04 + 0.92 * v + (rnd(x, y, seed) - 0.5) * 0.07;
      if (rnd(x, y, seed + 7) > 0.985) v = Math.min(1, v + 0.25);
      v = Math.max(0, Math.min(1, v));
      out.push(DARK.map((d, k) => d + (LIGHT[k] - d) * v));
    }
  }
  return out;
}

module.exports = { SCENES, print };

if (require.main === module) {
  const here = __dirname;
  const file = 'textures/entity/white_screen.png';
  fs.mkdirSync(path.dirname(path.join(here, file)), { recursive: true });
  const bytes = encode(Array(64 * 64).fill([255, 255, 255]), 64);
  fs.writeFileSync(path.join(here, file), bytes);
  console.log(`${file}: ${bytes.length} bytes`);
}
