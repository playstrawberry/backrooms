'use strict';
// Checks Backrooms' windows (ui/game, and ui/lobby where it is there) against the rules the market script
// `user_interface` states in its README, before a server owner copies them into
// plugins/data/user_interface/: the script itself refuses a file that breaks one of them, whole.
// Nothing here reads the script; it reads only our files.
//
// It also checks that every fixed text, in every language, stays inside the window.
//
//   node ui/check.cjs        prints each problem and exits 1 when there is one
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');

const ROOT = __dirname;
const LANGS = ['en', 'fr', 'es', 'tr'];
const ID = /^[a-z0-9_.:-]{1,64}$/;
const NAME = /^[a-z0-9_]{1,32}$/;
const PLATFORM = ['marketplace', 'store', 'plugin', 'ui'];
// The one command a window of Backrooms opens with.
const OPEN_COMMANDS = ['notebook'];
// The width of a text in our letters, as the game lays them out: each letter's width and one
// empty column, a space three columns. A text keeps four pixels from each side of the window.
const { widthOf, PANELS, ABOVE } = require('./make-images.cjs');
const notes = require('./make-notes.cjs');
const EDGE = 4;
const LABEL_H = ABOVE + 7 + 2; // a label's box: the rows over a capital, the capital, two under it
// The canvas around a window of `rows` rows (x -72 to 247, y T to T + 239) and the band under the
// game's word "Inventory" (x 8 to 167, from 3 above its line at height - 94 to 8 below it).
const canvasOf = (height) => ({ x1: -72, x2: 247, y1: (height - 240) / 2, y2: (height - 240) / 2 + 239 });
const bandOf = (height) => ({ x1: 8, x2: 167, y1: height - 97, y2: height - 86 });
const meets = (a, b) => a.x1 <= b.x2 && b.x1 <= a.x2 && a.y1 <= b.y2 && b.y1 <= a.y2;
const inside = (a, b) => a.x1 >= b.x1 && a.x2 <= b.x2 && a.y1 >= b.y1 && a.y2 <= b.y2;
const problems = [];
const say = (where, what) => problems.push(`${where}: ${what}`);

/// Width, height, bit depth and colour type of a PNG, from its header.
function pngHead(file) {
  const d = fs.readFileSync(file);
  if (d.readUInt32BE(0) !== 0x89504e47) return null;
  // The first chunk is IHDR; interlace is its last byte.
  return { w: d.readUInt32BE(16), h: d.readUInt32BE(20), depth: d[24], type: d[25], interlace: d[28], bytes: d.length };
}

/// The texts of a field: one string, or one per language; every language must be there.
function texts(where, value, { needAll = true } = {}) {
  if (typeof value === 'string') return [value];
  if (!value || typeof value !== 'object') {
    say(where, 'no text');
    return [];
  }
  if (needAll) for (const l of LANGS) if (typeof value[l] !== 'string') say(where, `no ${l}`);
  return LANGS.map((l) => value[l]).filter((t) => typeof t === 'string');
}

/// A placeholder alone (a value pushed per player) is in the player's language already.
const onlyValues = (t) => t.replace(/\{[a-z0-9_.-]{1,64}:[a-z0-9_.-]+\}|\{player\}/g, '').trim() === '';
const fixedPart = (t) => t.replace(/\{[a-z0-9_.-]{1,64}:[a-z0-9_.-]+\}|\{player\}/g, '');

function checkServer(server) {
  const dir = path.join(ROOT, server);
  const screens = new Map();
  for (const file of fs.readdirSync(path.join(dir, 'screens'))) {
    const where = `${server}/screens/${file}`;
    let s;
    try {
      s = JSON.parse(fs.readFileSync(path.join(dir, 'screens', file), 'utf8'));
    } catch (e) {
      say(where, `not JSON: ${e.message}`);
      continue;
    }
    if (`${s.id}.json` !== file) say(where, `id ${s.id} is not the file's name`);
    if (!ID.test(s.id)) say(where, `id ${s.id}`);
    screens.set(s.id, { s, where });
  }
  const sheets = new Map();
  const images = new Set();
  const keys = new Map();
  const commands = new Map();
  for (const { s, where } of screens.values()) {
    if (s.kind !== 'menu') say(where, `kind ${s.kind}: only menus are made here`);
    if (!(s.rows >= 1 && s.rows <= 6)) say(where, `rows ${s.rows}`);
    texts(`${where} title`, s.title);
    // Nothing under the pointer: the screen's `"tooltips": false`, which an older user_interface
    // ignores. Never a button's `"tooltip": false`: an older one refuses the whole screen for it.
    if (s.tooltips !== undefined && typeof s.tooltips !== 'boolean') say(where, `tooltips ${JSON.stringify(s.tooltips)}`);
    if (s.tooltips !== false) say(where, 'no "tooltips": false: its buttons would show their names under the pointer');
    const height = 114 + 18 * s.rows;
    if (s.open_key) {
      if (keys.has(s.open_key)) say(where, `open_key ${s.open_key} is also ${keys.get(s.open_key)}'s`);
      keys.set(s.open_key, s.id);
    }
    if (s.open_command) {
      if (!OPEN_COMMANDS.includes(s.open_command)) say(where, `open_command ${s.open_command}`);
      if (commands.has(s.open_command)) say(where, `open_command ${s.open_command} is also ${commands.get(s.open_command)}'s`);
      commands.set(s.open_command, s.id);
    }
    const taken = new Map();
    if ((s.buttons || []).length > 54) say(where, 'more than 54 buttons');
    for (const b of s.buttons || []) {
      const at = `${where} button ${b.id}`;
      if (!ID.test(b.id)) say(at, 'id');
      texts(`${at} label`, b.label, { needAll: typeof b.label !== 'string' });
      if (b.tooltip === false) say(at, 'tooltip false: an older user_interface refuses the whole screen for it; use the screen\'s "tooltips": false');
      else if (b.tooltip) texts(`${at} tooltip`, b.tooltip);
      for (const n of b.slots || [b.slot]) {
        if (!(Number.isInteger(n) && n >= 0 && n < 9 * s.rows)) say(at, `slot ${n} is not in ${s.rows} rows`);
        if (taken.has(n)) say(at, `slot ${n} is also ${taken.get(n)}'s`);
        taken.set(n, b.id);
      }
      if (!/^minecraft:[a-z0-9_]+$/.test(b.item || '')) say(at, `item ${b.item}`);
      if (b.command && b.function) say(at, 'a command and a function');
      if (b.command) {
        const run = typeof b.command === 'string' ? b.command : b.command.run;
        const word = run.split(' ')[0];
        if (run.startsWith('/') || run.includes(':') || run.length > 256 || run.includes('\n')) say(at, `command ${run}`);
        if (PLATFORM.includes(word)) say(at, `command ${word} belongs to the platform`);
        // Backrooms' windows never run a command as the console.
        if (typeof b.command === 'object' && b.command.as === 'console') say(at, `console command ${word}`);
        if (word.startsWith('{')) say(at, 'the command name is a placeholder');
      }
      if (b.open && !screens.has(b.open)) say(at, `opens ${b.open}, which is no screen of the ${server}`);
    }
    const look = s.look;
    if (!look) continue;
    images.add(look.panel);
    if ((look.pictures || []).length > 16) say(where, 'more than 16 pictures');
    if ((look.labels || []).length > 16) say(where, 'more than 16 labels');
    const sizeOf = (name) => {
      const file = path.join(dir, 'images', `${name}.png`);
      return fs.existsSync(file) ? pngHead(file) : null;
    };
    const canvas = canvasOf(height);
    const band = bandOf(height);
    // Nothing of ours lies where the game writes "Inventory": on the band when the word is hidden,
    // under the word itself when it is shown.
    if (!['hidden', 'shown'].includes(look.inventory_label ?? 'hidden')) say(where, `inventory_label ${look.inventory_label}`);
    const panel = sizeOf(look.panel);
    const px = look.panel_x ?? 0;
    const py = look.panel_y ?? 0;
    if (!panel) say(where, `no image ${look.panel}`);
    else {
      if (!inside({ x1: px, x2: px + panel.w - 1, y1: py, y2: py + panel.h - 1 }, canvas)) say(where, `panel ${look.panel} at ${px}, ${py} leaves the canvas`);
      if (py < 13 && panel.h < 13 - py) say(where, `panel ${look.panel} is too low for its place`);
    }
    // The box a fixed text keeps to: its panel's page (make-images.cjs), else the window.
    const textBox = PANELS[look.panel]?.text ?? { x1: EDGE, x2: 176 - EDGE };
    const plates = [];
    for (const pic of look.pictures || []) {
      images.add(pic.image);
      const size = sizeOf(pic.image);
      if (!size) {
        say(where, `no image ${pic.image}`);
        continue;
      }
      const box = { x1: pic.x, x2: pic.x + size.w - 1, y1: pic.y, y2: pic.y + size.h - 1 };
      if (!inside(box, canvas)) say(where, `picture ${pic.image} at ${pic.x}, ${pic.y} leaves the canvas`);
      if (meets(box, band)) say(where, `picture ${pic.image} at ${pic.x}, ${pic.y} lies where the game writes "Inventory"`);
      if (pic.y < 13 && size.h < 13 - pic.y) say(where, `picture ${pic.image} is too low for its place`);
      plates.push(box);
    }
    for (const l of look.labels || []) {
      const at = `${where} label at ${l.x}, ${l.y}`;
      const all = texts(at, l.text, { needAll: typeof l.text !== 'string' });
      if (typeof l.text === 'string' && !onlyValues(l.text) && /[a-z]{3,}/i.test(fixedPart(l.text).replace(/level|backrooms/gi, ''))) {
        say(at, 'a fixed text in one language only');
      }
      for (const t of all) {
        if ([...t].length > 96) say(at, 'longer than 96 characters');
        sheets.set(l.sheet, [...(sheets.get(l.sheet) || []), [at, fixedPart(t), l.y]]);
      }
      // A label on a plate keeps inside the plate, a few pixels from its edges.
      const on = plates.find((b) => l.x >= b.x1 && l.x <= b.x2 && l.y >= b.y1 && l.y <= b.y2);
      const room = on ? { x1: on.x1 + EDGE, x2: on.x2 - EDGE } : textBox;
      for (const t of all) {
        // The fixed part alone; a value pushed per player is the code's to keep short (the design).
        const fixed = fixedPart(t);
        if (fixed.trim() === '') continue;
        const w = widthOf(fixed);
        // Its first and last pixel, centred as the pictures draw it.
        const from = l.align === 'center' ? l.x - Math.floor(w / 2) : l.align === 'right' ? l.x - w : l.x;
        const last = from + w - 1;
        if (from < room.x1 || last > room.x2) say(at, `"${t}" is ${w} pixels wide and leaves its ${on ? 'plate' : 'page'}`);
        if (meets({ x1: from, x2: last, y1: l.y, y2: l.y + LABEL_H - 1 }, band)) say(at, `"${t}" lies where the game writes "Inventory"`);
      }
      if (meets({ x1: l.x, x2: l.x, y1: l.y, y2: l.y + LABEL_H - 1 }, band)) say(at, 'lies where the game writes "Inventory"');
      if (l.color && !/^#[0-9a-fA-F]{6}$/.test(l.color)) say(at, `colour ${l.color}`);
      if (!inside({ x1: l.x, x2: l.x, y1: l.y, y2: l.y + LABEL_H - 1 }, canvas)) say(at, 'outside the canvas');
    }
  }
  for (const name of images) {
    if (!NAME.test(name) || name.startsWith('__')) say(server, `image name ${name}`);
    const file = path.join(dir, 'images', `${name}.png`);
    if (!fs.existsSync(file)) continue;
    const h = pngHead(file);
    if (!h || h.depth !== 8 || h.type !== 6 || h.interlace !== 0) say(`${server}/images/${name}.png`, 'not a 32-bit RGBA PNG without interlace');
    else if (h.w > 512 || h.h > 256 || h.bytes > 256 * 1024) say(`${server}/images/${name}.png`, 'wider than 512, higher than 256 or over 256 KiB');
    else if (h.w > 256 && h.w % 2 !== 0) say(`${server}/images/${name}.png`, 'wider than 256 and not of an even width');
  }
  // 64 images a server, one of them the band's.
  if (images.size > 63) say(server, 'more than 63 images');
  if (sheets.size > 8) say(server, 'more than 8 sheets');
  for (const [name, uses] of sheets) {
    const json = path.join(dir, 'sheets', `${name}.json`);
    const png = path.join(dir, 'sheets', `${name}.png`);
    if (!fs.existsSync(json) || !fs.existsSync(png)) {
      say(server, `no sheet ${name}`);
      continue;
    }
    const sheet = JSON.parse(fs.readFileSync(json, 'utf8'));
    const letters = new Set(sheet.rows.join(''));
    if (sheet.rows.join('').replace(/ /g, '').length > 512) say(server, `sheet ${name} has more than 512 letters`);
    const head = pngHead(png);
    const cols = Math.max(...sheet.rows.map((r) => [...r].length));
    if (head.w % cols !== 0 || head.h % sheet.rows.length !== 0) say(server, `sheet ${name}: its picture is no grid of ${cols} x ${sheet.rows.length}`);
    for (const [at, text] of uses) for (const ch of text) if (ch !== ' ' && !letters.has(ch)) say(at, `"${ch}" is not in sheet ${name}`);
    // A letter is a glyph of its box's height, and the game draws a glyph at most its own height above
    // the title's line: as for a picture, a box whose top is higher than y 13 is at least 13 - y high
    // (user_interface warns "sheet letters at <y - 6>").
    const boxH = head.h / sheet.rows.length;
    for (const at of new Set(uses.filter(([, , y]) => y < 13 && boxH < 13 - y).map(([a]) => a))) {
      say(at, `the letters of sheet ${name} are ${boxH} high, so their top is at y ${13 - boxH} or lower`);
    }
  }
  return screens.size;
}

let count = 0;
for (const server of ['lobby', 'game'].filter((s) => fs.existsSync(path.join(ROOT, s)))) count += checkServer(server);
// The notes' windows hold the language files' words: a note changed there and not laid
// on its sheet again here is a problem.
for (const s of notes.screens()) {
  const file = path.join(ROOT, 'game', 'screens', `${s.id}.json`);
  if (!fs.existsSync(file) || fs.readFileSync(file, 'utf8') !== notes.fileText(s)) {
    say(`game/screens/${s.id}.json`, "not the language files' note: run node ui/make-notes.cjs");
  }
}
if (problems.length) {
  for (const p of problems) console.log(p);
  console.log(`${problems.length} problems`);
  process.exit(1);
}
console.log(`${count} screens checked, no problem`);
