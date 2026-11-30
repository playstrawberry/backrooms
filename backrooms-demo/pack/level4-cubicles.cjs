'use strict';
// Draws Level 4's cubicles (design/level-4.md, "The cubicles"). A cubicle is a fabric
// panel a block and a half high in a thin aluminium frame with a top rail, a laminate worktop at
// desk height with a drawer pedestal under one end, and a dark fabric task chair. 32 x 32, like
// Level 4's other textures.
//
// Every texture here is a Java texture override (the pack's `textures`) of a vanilla block that
// nothing else in the maps uses; Bedrock shows the vanilla blocks until the pack tool converts
// overrides.
//
//   broomsl4_partition        block/light_gray_stained_glass: the panel's lower block. The pane's two faces
//                             show the whole picture across the block: blue-grey woven fabric, a strip of the
//                             frame at each side (two panels meet in a seam of two pixels), a dark base rail.
//   broomsl4_partition_edge   block/light_gray_stained_glass_pane_top: the lower block's top, bottom and the
//                             ends where two blocks meet, all inside the panel: dark.
//   broomsl4_partition_top    block/gray_stained_glass: the panel's upper block. Its upper half is clear, so
//                             the panel ends half way up the block; under the clear part the aluminium top
//                             rail, then the fabric down to the block below.
//   broomsl4_clear            block/gray_stained_glass_pane_top: wholly clear. The upper block's top, at
//                             two blocks, would otherwise draw a line in the air over the rail.
//   broomsl4_worktop          block/pale_oak_trapdoor and block/fletching_table_top: a warm light grey
//                             laminate with a fine speckle, the same on the worktop (a trapdoor shut in the
//                             top half of its block, its top at desk height) and on the pedestal under it.
//   broomsl4_pedestal_front   block/fletching_table_front: the pedestal's north and south faces. The top
//                             3/16 is the worktop's edge (the pedestal's top is the worktop), then two box
//                             drawers and a file drawer in painted steel, recessed pulls, a lock, a toe kick.
//   broomsl4_pedestal_side    block/fletching_table_side: the east and west faces, plain painted steel under
//                             the worktop's edge.
//   broomsl4_chair            block/polished_blackstone: a task chair's charcoal fabric (the chair is a
//                             stair of polished blackstone).
//
// Every working environment has a computer and a desk, so there is a computer on every
// desk, a beige 1990s CRT monitor, switched off. It is the game's dried ghast: a box ten sixteenths
// each way whose faces take the top left ten sixteenths of their pictures (20 x 20 of these 32 x
// 32), six tentacles one sixteenth high round its foot.
//
//   broomsl4_monitor_front    block/dried_ghast_hydration_0_north: the screen, dark grey-green glass with
//                             rounded corners and a faint glare, in a beige bezel with a chin, a power
//                             button and an unlit lamp. North is the face the block's facing turns.
//   broomsl4_monitor_side     _east and _west: the beige casing, a grille of short slots in the middle
//                             (the two faces are mirrored, so the side is the same both ways).
//   broomsl4_monitor_top      _top: the casing with two rows of vent slots.
//   broomsl4_monitor_back     _south: the casing's back, darker, a recessed panel with slots.
//   broomsl4_monitor_bottom   _bottom: the casing in shade.
//   broomsl4_monitor_feet     _tentacles: wholly clear, the worktop's colour under it (were the block drawn
//                             solid, its tentacles would be one sixteenth of worktop on the worktop).
//
//   node level4-cubicles.cjs   writes the files into textures/block/
const fs = require('node:fs');
const path = require('node:path');
const { rnd, broad, canvas, times, encode, encodeAlpha } = require('./photo.cjs');

const SIZE = 32;
const DIR = path.join(__dirname, 'textures', 'block');

// The palette of the cubicles.
const FABRIC = [104, 112, 122];
const ALU = [184, 184, 178];
const BASE = [58, 59, 62];
const LAMINATE = [198, 193, 182];
const STEEL = [164, 164, 160];
const CHAIR = [54, 56, 60];

/// Woven fabric: threads one pixel apart both ways, the warp a little lighter than the weft, a fine noise
/// and a broad, soft change.
function fabric(base, seed) {
  return (x, y) => {
    const weave = (x + y) % 2 === 0 ? 1.03 : 0.97;
    const thread = y % 2 === 0 ? 1.015 : 0.985;
    const k = weave * thread * (1 + (rnd(x, y, seed) - 0.5) * 0.08 + broad(x, y, seed + 1, SIZE) * 0.05);
    return times(base, k);
  };
}

/// The frame's strip at a column of the panel: lit on the left, in shade on the right.
const frame = (x) => (x === 0 ? times(ALU, 1.06) : times(ALU, 0.86));

function partition() {
  const cloth = fabric(FABRIC, 601);
  return canvas(SIZE, (x, y) => {
    if (y >= 29) return y === 29 ? times(BASE, 1.22) : times(BASE, 1 + (rnd(x, y, 602) - 0.5) * 0.06);
    if (x === 0 || x === SIZE - 1) return frame(x);
    // The base rail's shadow on the fabric over it.
    return y === 28 ? times(cloth(x, y), 0.84) : cloth(x, y);
  });
}

function partitionTop() {
  const cloth = fabric(FABRIC, 611);
  return canvas(SIZE, (x, y) => {
    if (y < 16) return null;
    // The top rail: its lit top, its face, its underside.
    if (y === 16) return times(ALU, 1.12);
    if (y === 17) return ALU;
    if (y === 18) return times(ALU, 0.8);
    if (x === 0 || x === SIZE - 1) return frame(x);
    return y === 19 ? times(cloth(x, y), 0.8) : cloth(x, y);
  });
}

const edge = () => canvas(SIZE, (x, y) => times(BASE, 0.72 + (rnd(x, y, 621) - 0.5) * 0.06));
const clear = () => canvas(SIZE, () => null);

/// Laminate: a fine speckle of lighter and darker flecks on a warm light grey, a faint broad sheen.
function laminate(x, y) {
  const r = rnd(x, y, 631);
  const fleck = r < 0.06 ? 0.9 : r > 0.95 ? 1.05 : 1;
  return times(LAMINATE, fleck * (1 + broad(x, y, 632, SIZE) * 0.035 + (rnd(x, y, 633) - 0.5) * 0.025));
}

/// Painted steel: an even colour, a faint vertical stroke of the brush.
const steel = (x, y) => times(STEEL, 1 + (rnd(x, 0, 641) - 0.5) * 0.03 + (rnd(x, y, 642) - 0.5) * 0.02);

/// The pedestal's top 3/16 (six rows) is the worktop's edge; under it a line of shadow, the steel, a toe kick.
function pedestal(drawers) {
  return canvas(SIZE, (x, y) => {
    if (y < 6) return times(laminate(x, y), y === 5 ? 0.9 : 1);
    if (y === 6) return times(BASE, 0.8);
    if (y >= 30) return times(BASE, 0.9);
    // The cabinet's side edges.
    if (x === 0) return times(steel(x, y), 1.06);
    if (x === SIZE - 1) return times(steel(x, y), 0.84);
    if (!drawers) return steel(x, y);
    // Two box drawers (rows 7 to 12, 14 to 19) and a file drawer (21 to 29), a dark gap between them.
    if (y === 13 || y === 20) return times(BASE, 0.9);
    if (x === 1 || x === SIZE - 2) return times(BASE, 1.1);
    const top = y < 13 ? 7 : y < 20 ? 14 : 21;
    // A recessed pull across the middle of each drawer's top: its shadow, then its lit lip.
    if (x >= 11 && x <= 20 && y === top + 1) return times(BASE, 1.15);
    if (x >= 11 && x <= 20 && y === top + 2) return times(steel(x, y), 1.1);
    // The lock, top right of the first drawer.
    if (top === 7 && (x === 26 || x === 27) && (y === 9 || y === 10)) return times(ALU, 1.08);
    return steel(x, y);
  });
}

const chair = () => canvas(SIZE, fabric(CHAIR, 651));

// ---- the computer ----

/// The monitor's beige plastic, a little aged: an even colour, a faint fine texture of the moulding.
const CASE = [196, 189, 170];
const plastic = (x, y, seed, k = 1) => times(CASE, k * (1 + (rnd(x, y, seed) - 0.5) * 0.035 + broad(x, y, seed + 1, SIZE) * 0.02));
/// The face of the box: its pictures' top left 20 x 20.
const FACE = 20;

/// The screen and its bezel. The screen's glass is 14 x 11 (x 3 to 16, y 2 to 12) with its corners cut a pixel,
/// set in a pixel of shade (top and left) and of light (bottom and right); under it the chin with a power button
/// and an unlit green lamp.
function monitorFront() {
  return canvas(SIZE, (x, y) => {
    if (x >= FACE || y >= FACE) return plastic(x, y, 701);
    // The casing's edge: lit at the top and left, in shade at the bottom and right.
    if (y === 0 || x === 0) return plastic(x, y, 701, 1.05);
    if (y === FACE - 1 || x === FACE - 1) return plastic(x, y, 701, 0.86);
    const [x0, x1, y0, y1] = [3, 16, 2, 12];
    const glass = x >= x0 && x <= x1 && y >= y0 && y <= y1;
    const corner = (x === x0 || x === x1) && (y === y0 || y === y1);
    if (glass && !corner) {
      // Dark grey-green, a shade lighter towards the middle (the tube's curve), a soft glare at the top left.
      const dx = (x - (x0 + x1) / 2) / 7, dy = (y - (y0 + y1) / 2) / 5.5;
      const bulge = 1 + (1 - Math.min(1, dx * dx + dy * dy)) * 0.18;
      const glare = x + y <= x0 + y0 + 4 && !(x === x0 || y === y0) ? 1.35 : 1;
      return times([36, 43, 41], bulge * glare * (1 + (rnd(x, y, 703) - 0.5) * 0.04));
    }
    // The bezel's lip round the glass: shade above and to the left, light below and to the right.
    const lip = x >= x0 - 1 && x <= x1 + 1 && y >= y0 - 1 && y <= y1 + 1;
    if (lip) return plastic(x, y, 701, y === y0 - 1 || x === x0 - 1 ? 0.8 : 1.08);
    // The chin: the power button, a dark slot, an unlit lamp.
    if (y === 15 && x >= 12 && x <= 14) return plastic(x, y, 701, 0.78);
    if (y === 16 && x >= 12 && x <= 14) return plastic(x, y, 701, 0.92);
    if (y === 15 && x === 16) return [58, 82, 56];
    if (y === 15 && x >= 3 && x <= 7) return plastic(x, y, 701, 0.9);
    return plastic(x, y, 701);
  });
}

/// A grille of short horizontal slots: whether (x, y) is in a slot.
const slot = (x, y, x0, x1, y0, y1) => x >= x0 && x <= x1 && y >= y0 && y <= y1 && (y - y0) % 2 === 0;

function monitorSide() {
  return canvas(SIZE, (x, y) => {
    if (x >= FACE || y >= FACE) return plastic(x, y, 711);
    if (y === 0) return plastic(x, y, 711, 1.05);
    if (y === FACE - 1) return plastic(x, y, 711, 0.84);
    if (x === 0 || x === FACE - 1) return plastic(x, y, 711, 0.93);
    if (slot(x, y, 6, 13, 4, 10)) return plastic(x, y, 711, 0.62);
    return plastic(x, y, 711, 0.97);
  });
}

function monitorTop() {
  return canvas(SIZE, (x, y) => {
    if (x >= FACE || y >= FACE) return plastic(x, y, 721);
    if (x === 0 || y === 0 || x === FACE - 1 || y === FACE - 1) return plastic(x, y, 721, 0.95);
    if (slot(x, y, 4, 15, 9, 15) && x % 3 !== 0) return plastic(x, y, 721, 0.66);
    return plastic(x, y, 721, 1.03);
  });
}

function monitorBack() {
  return canvas(SIZE, (x, y) => {
    if (x >= FACE || y >= FACE) return plastic(x, y, 731, 0.9);
    if (x === 0 || y === 0 || x === FACE - 1 || y === FACE - 1) return plastic(x, y, 731, 0.86);
    const panel = x >= 4 && x <= 15 && y >= 4 && y <= 15;
    if (panel && slot(x, y, 6, 13, 6, 12)) return plastic(x, y, 731, 0.6);
    if (panel) return plastic(x, y, 731, x === 4 || y === 4 ? 0.78 : 0.88);
    return plastic(x, y, 731, 0.92);
  });
}

const monitorBottom = () => canvas(SIZE, (x, y) => plastic(x, y, 741, 0.74));
const monitorFeet = () => canvas(SIZE, () => null);

const TEXTURES = [
  ['broomsl4_partition', partition],
  ['broomsl4_partition_edge', edge],
  ['broomsl4_partition_top', partitionTop],
  ['broomsl4_clear', clear],
  ['broomsl4_worktop', () => canvas(SIZE, laminate)],
  ['broomsl4_pedestal_front', () => pedestal(true)],
  ['broomsl4_pedestal_side', () => pedestal(false)],
  ['broomsl4_chair', chair],
  ['broomsl4_monitor_front', monitorFront],
  ['broomsl4_monitor_side', monitorSide],
  ['broomsl4_monitor_top', monitorTop],
  ['broomsl4_monitor_back', monitorBack],
  ['broomsl4_monitor_bottom', monitorBottom],
  ['broomsl4_monitor_feet', monitorFeet],
];

/// The colour under a clear pixel: the worktop's, for the monitor's feet; black for the rest.
const UNDER = { broomsl4_monitor_feet: LAMINATE };

if (require.main === module) {
  for (const [name, draw] of TEXTURES) {
    const px = draw();
    const png = px.some((p) => p === null) ? encodeAlpha(px, SIZE, UNDER[name]) : encode(px, SIZE);
    fs.writeFileSync(path.join(DIR, `${name}.png`), png);
    console.log(`${name}.png ${png.length} bytes`);
  }
}

module.exports = { TEXTURES, SIZE };
