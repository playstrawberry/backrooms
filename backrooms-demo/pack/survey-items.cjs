'use strict';
// Draws the textures of the survey's kit (design/survey.md): 16 x 16 pictures of our own, one a
// pixel at a time, into pack/textures/item/. Nothing is read from anywhere. Run: node pack/survey-items.cjs
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');

const SIZE = 16;
const OUT = path.join(__dirname, 'textures', 'item');

// One letter a colour; a dot is empty.
const COLOURS = {
  k: [28, 26, 24], // the darkest edge
  d: [58, 54, 48], // dark steel
  s: [110, 104, 92], // steel
  l: [170, 163, 146], // light steel
  w: [222, 214, 188], // paper white
  y: [232, 197, 71], // the wallpaper's yellow
  o: [194, 108, 40], // brass orange
  b: [150, 108, 44], // brass
  r: [140, 52, 44], // oxblood
  c: [214, 255, 232], // the lamp's pale glass
  g: [150, 214, 188], // the lamp's glow
  n: [18, 18, 20], // black cloth
  m: [38, 38, 44], // black cloth, a fold
};

const PICTURES = {
  survey_lamp: [
    '................',
    '......kkkk......',
    '.....k....k.....',
    '....kbbbbbbk....',
    '....kyyyyyyk....',
    '...kbccggccbk...',
    '...kbcgcccgbk...',
    '...kbcccccgbk...',
    '...kbgccgccbk...',
    '...kbccccccbk...',
    '....kyyyyyyk....',
    '....kdddddsk....',
    '...kddssssddk...',
    '...kkkkkkkkkk...',
    '................',
    '................',
  ],
  windup_clock: [
    '................',
    '..kk........kk..',
    '..kbbk....kbbk..',
    '...kbbk..kbbk...',
    '....kkkkkkkk....',
    '...krrrrrrrrk...',
    '..krwwwwwwwwrk..',
    '..krwwwkwwwwrk..',
    '..krwwwkwwwwrk..',
    '..krwwwkkkwwrk..',
    '..krwwwwwwwwrk..',
    '...krrrrrrrrk...',
    '....kkkkkkkk....',
    '...kk......kk...',
    '................',
    '................',
  ],
  valve_handle: [
    '................',
    '.....kkkkkk.....',
    '...kkdsllsdkk...',
    '..kdsl....lsdk..',
    '..ksl..ss..lsk..',
    '.kdl...ss...ldk.',
    '.ksssssddsssssk.',
    '.kllllsddsllllk.',
    '.ksssssddsssssk.',
    '.kdl...ss...ldk.',
    '..ksl..ss..lsk..',
    '..kdsl....lsdk..',
    '...kkdsllsdkk...',
    '.....kkkkkk.....',
    '................',
    '................',
  ],
  black_umbrella: [
    '................',
    '.......k........',
    '.....kkmkk......',
    '...kknmmmnkk....',
    '..knnnmnmnnnk...',
    '.knmnnmnmnnmnk..',
    'knnmnnmnmnnmnnk.',
    'kkk.kk.s.kk.kkk.',
    '.......s........',
    '.......s........',
    '.......s........',
    '.......s........',
    '.......s..kk....',
    '.......s.kbbk...',
    '........kbbk....',
    '................',
  ],
};

const CRC = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return (bytes) => {
    let c = 0xffffffff;
    for (const b of bytes) c = table[(c ^ b) & 0xff] ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
})();

function chunk(kind, data) {
  const out = Buffer.alloc(12 + data.length);
  out.writeUInt32BE(data.length, 0);
  out.write(kind, 4, 'ascii');
  data.copy(out, 8);
  out.writeUInt32BE(CRC(out.subarray(4, 8 + data.length)), 8 + data.length);
  return out;
}

/// An RGBA PNG of `width` x `height`; `raw` holds each row behind its filter byte.
function encode(width, height, raw) {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 6, 0, 0, 0], 8); // 8 bits a channel, RGBA
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', header),
    chunk('IDAT', zlib.deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/// An RGBA PNG of SIZE x SIZE from the picture's rows.
function png(rows) {
  if (rows.length !== SIZE || rows.some((r) => r.length !== SIZE)) throw Error('a picture is 16 rows of 16');
  const raw = Buffer.alloc(SIZE * (1 + SIZE * 4));
  rows.forEach((row, y) => {
    const at = y * (1 + SIZE * 4);
    raw[at] = 0; // filter: none
    [...row].forEach((letter, x) => {
      if (letter === '.') return;
      const colour = COLOURS[letter];
      if (!colour) throw Error(`no colour ${letter}`);
      raw.set([...colour, 255], at + 1 + x * 4);
    });
  });
  return encode(SIZE, SIZE, raw);
}

if (require.main === module) {
  fs.mkdirSync(OUT, { recursive: true });
  for (const [name, rows] of Object.entries(PICTURES)) {
    fs.writeFileSync(path.join(OUT, `${name}.png`), png(rows));
  }
}

module.exports = { PICTURES, png, encode };
