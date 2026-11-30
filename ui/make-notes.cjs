'use strict';
// Writes the windows of the notes a player reads with a right click (see
// design/platform-features.md, "The notes"): the note itself, drawn as its sheet of paper with its
// lines written on it, in place of the lines in chat. One window per note, into ui/game/screens/:
// note_manila (the Manila Room's table, Level 0), note_camp_0 to _2 (the camp's wall, Level 4) and
// note_notice (the survey's notice, Level 188).
//
// The words are the language files' (backrooms-demo/lang/*.lang): this script only lays them on the
// sheet's lines, so a change of a note there is a run of this script here. A paragraph takes the same
// number of lines in every language (a label has one place for all four), its words spread evenly
// over them.
//
//   node ui/make-notes.cjs     writes the files; then node ui/make-images.cjs and node ui/check.cjs
const fs = require('node:fs');
const path = require('node:path');
const { widthOf, NOTE, PANELS } = require('./make-images.cjs');

const LANGS = ['en', 'fr', 'es', 'tr'];
const LANG_DIR = path.join(__dirname, '..', 'backrooms-demo', 'lang');
const SCREENS = path.join(__dirname, 'game', 'screens');

const PENCIL = '#4F4B44'; // a pencil's grey: the notes written by hand
const INK = '#2E2C29'; // a typewriter's black: the survey's notice

const TITLES = {
  manila: { en: 'A note on the table', fr: 'Un mot sur la table', es: 'Una nota sobre la mesa', tr: 'Masadaki not' },
  camp: { en: 'A note on the wall', fr: 'Une note au mur', es: 'Una nota en la pared', tr: 'Duvardaki not' },
  notice: { en: "The survey's notice", fr: "L'avis de l'expédition", es: 'El aviso de la expedición', tr: 'Keşif ekibinin duyurusu' },
  page: { en: "A page of the survey's log", fr: 'Une page du journal', es: 'Una página del diario', tr: 'Keşif günlüğünden bir sayfa' },
};
const CLOSE = { en: 'Close', fr: 'Fermer', es: 'Cerrar', tr: 'Kapat' };

// The notes: their keys in the language files, in order. The Manila note's first line is the
// stage's ("(A note on the table, in pencil.)"), which the sheet shows instead of saying it; a camp
// note's line is "A note on the wall: "...."", of which the sheet holds what is in the quotes.
const NOTES = [
  { id: 'note_manila', title: TITLES.manila, panel: 'note_paper', ink: PENCIL, keys: [1, 2, 3, 4, 5].map((i) => `backrooms.l0.note.${i}`) },
  ...[0, 1, 2].map((i) => ({ id: `note_camp_${i}`, title: TITLES.camp, panel: 'note_pinned', ink: PENCIL, keys: [`backrooms.l4.note.${i}`], quoted: true })),
  { id: 'note_notice', title: TITLES.notice, panel: 'note_pinned', ink: INK, keys: [0, 1, 2].map((i) => `backrooms.l188.notice.${i}`) },
  // The survey's log: nine pages in pencil.
  ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map((i) => ({ id: `note_page_${i}`, title: TITLES.page, panel: 'note_paper', ink: PENCIL, keys: [`backrooms.survey.page.${i}`] })),
];

function readLang(lang) {
  const out = new Map();
  for (const line of fs.readFileSync(path.join(LANG_DIR, `${lang}.lang`), 'utf8').split('\n')) {
    const at = line.indexOf('=');
    if (line.startsWith('#') || at < 0) continue;
    out.set(line.slice(0, at), line.slice(at + 1));
  }
  return out;
}

/// The words a sheet holds of a line of the language files: its colour codes taken out; of a quoted
/// note, what stands in its quotes (a full stop after the closing quote, as Spanish writes it, goes in).
function onSheet(raw, quoted) {
  let t = raw;
  if (quoted) {
    const at = t.lastIndexOf('&f');
    if (at < 0) throw Error(`a quoted note without its "&f": ${raw}`);
    t = t.slice(at + 2);
  }
  t = t.replace(/&[0-9a-fk-or]/g, '').trim();
  if (quoted) t = t.replace(/^["“«]\s*/, '').replace(/\s*["”»](\.?)$/, '$1');
  return t;
}

/// The words of `text` in exactly `n` lines no wider than `max`, as even as they go; null when they
/// do not fit.
function lay(text, n, max) {
  const words = text.split(/\s+/);
  const width = (i, j) => widthOf(words.slice(i, j).join(' '));
  // best[k][j]: the least cost of words 0..j in k lines; a line costs its empty pixels squared.
  const best = Array.from({ length: n + 1 }, () => new Array(words.length + 1).fill(Infinity));
  const from = Array.from({ length: n + 1 }, () => new Array(words.length + 1).fill(-1));
  best[0][0] = 0;
  for (let k = 1; k <= n; k++) {
    for (let j = 1; j <= words.length; j++) {
      for (let i = k - 1; i < j; i++) {
        const w = width(i, j);
        if (w > max || best[k - 1][i] === Infinity) continue;
        const cost = best[k - 1][i] + (max - w) ** 2;
        if (cost < best[k][j]) {
          best[k][j] = cost;
          from[k][j] = i;
        }
      }
    }
  }
  if (best[n][words.length] === Infinity) return null;
  const lines = [];
  for (let k = n, j = words.length; k > 0; j = from[k][j], k--) lines.unshift(words.slice(from[k][j], j).join(' '));
  return lines;
}

/// The lines of one note on its sheet, each one text per language.
function linesOf(note, langs) {
  const box = PANELS[note.panel].text;
  const max = box.x2 - box.x1 + 1;
  const lines = [];
  note.keys.forEach((key) => {
    const texts = Object.fromEntries(LANGS.map((l) => {
      const raw = langs[l].get(key);
      if (raw === undefined) throw Error(`${l}.lang has no ${key}`);
      return [l, onSheet(raw, note.quoted)];
    }));
    // The fewest lines every language fits in.
    let n = 1;
    while (LANGS.some((l) => !lay(texts[l], n, max))) {
      if (++n > NOTE.lines) throw Error(`${key} does not fit ${NOTE.lines} lines`);
    }
    const laid = Object.fromEntries(LANGS.map((l) => [l, lay(texts[l], n, max)]));
    for (let k = 0; k < n; k++) lines.push(Object.fromEntries(LANGS.map((l) => [l, laid[l][k]])));
  });
  if (lines.length > NOTE.lines) throw Error(`${note.id} takes ${lines.length} lines; the sheet has ${NOTE.lines}`);
  return lines;
}

/// Every note's window, as the files hold them.
function screens() {
  const langs = Object.fromEntries(LANGS.map((l) => [l, readLang(l)]));
  return NOTES.map((note) => ({
    id: note.id,
    kind: 'menu',
    title: note.title,
    rows: 6,
    // Nothing under the pointer: the sheet is the window, a click anywhere puts it down.
    tooltips: false,
    buttons: [
      {
        id: 'close',
        label: CLOSE,
        slots: Array.from({ length: 54 }, (_, i) => i),
        item: 'minecraft:paper',
        model: 'minecraft:air',
      },
    ],
    look: {
      panel: note.panel,
      panel_x: NOTE.x,
      panel_y: NOTE.y,
      inventory_label: 'shown',
      labels: linesOf(note, langs).map((text, k) => ({
        text,
        x: PANELS[note.panel].text.x1,
        y: NOTE.first + NOTE.pitch * k,
        color: note.ink,
        sheet: 'letters',
      })),
    },
  }));
}

/// The file's text of a window: the way the other windows are written.
const fileText = (screen) => `${JSON.stringify(screen, null, 2)}\n`;

if (require.main === module) {
  for (const screen of screens()) {
    const file = path.join(SCREENS, `${screen.id}.json`);
    fs.writeFileSync(file, fileText(screen));
    console.log(`${path.relative(path.join(__dirname, '..'), file)}: ${screen.look.labels.length} lines`);
  }
}

module.exports = { screens, fileText, NOTES };
