'use strict';
// The two descriptions of the pack's two halves, cut from the one source: `backrooms-demo-pack.json`
// says what the pack holds, `backrooms-demo-split.json` says which half each thing is in. A thing in
// no half or in both stops this script, so the halves always add up to the source.
//   node split.cjs <folder for the two descriptions>
// The pack tool then builds each description as a pack of its own.
const fs = require('node:fs');
const path = require('node:path');

const out = process.argv[2];
if (!out) throw Error('usage: node split.cjs <folder>');
const source = JSON.parse(fs.readFileSync(path.join(__dirname, 'backrooms-demo-pack.json'), 'utf8'));
const split = JSON.parse(fs.readFileSync(path.join(__dirname, 'backrooms-demo-split.json'), 'utf8'));
const halves = [split.lobby, split.game];

/// Each thing of `all` in exactly one half's `list`, under its `key`.
function check(list, all, key) {
  const wanted = all.map((x) => x[key]).sort();
  const named = halves.flatMap((h) => h[list]).sort();
  if (JSON.stringify(wanted) !== JSON.stringify(named)) {
    throw Error(`${list}: the source has ${wanted}, the halves name ${named}`);
  }
}
check('retextures', source.retextures, 'block');
check('sounds', source.sounds, 'name');
check('lines', source.lines, 'key');
check('items', source.items || [], 'name');
check('skins', source.skins || [], 'name');
check('equipment', source.equipment || [], 'name');
check('shaders', source.shaders || [], 'path');
check('sprites', source.sprites || [], 'path');
check('textures', source.textures || [], 'path');
check('biomes', source.biomes || [], 'id');
// The pack's own fonts (the map on Tab) go whole into the one half that says `fonts`.
const withFonts = halves.filter((h) => h.fonts === true).length;
if (withFonts !== (source.fonts ? 1 : 0)) {
  throw Error(`fonts: the source ${source.fonts ? 'has' : 'has no'} fonts, ${withFonts} halves take them`);
}

fs.mkdirSync(out, { recursive: true });
for (const half of halves) {
  const pick = (all, key, list) => all.filter((x) => list.includes(x[key]));
  const description = {
    name: half.name,
    namespace: source.namespace,
    description: half.description,
    generation: half.generation,
    retextures: pick(source.retextures, 'block', half.retextures),
    sounds: pick(source.sounds, 'name', half.sounds),
    lines: pick(source.lines, 'key', half.lines),
    items: pick(source.items || [], 'name', half.items),
    skins: pick(source.skins || [], 'name', half.skins || []),
    equipment: pick(source.equipment || [], 'name', half.equipment || []),
    shaders: pick(source.shaders || [], 'path', half.shaders || []),
    sprites: pick(source.sprites || [], 'path', half.sprites || []),
    textures: pick(source.textures || [], 'path', half.textures || []),
    biomes: pick(source.biomes || [], 'id', half.biomes || []),
  };
  if (half.fonts === true) description.fonts = source.fonts;
  fs.writeFileSync(path.join(out, `${half.name}-pack.json`), JSON.stringify(description, null, 2) + '\n');
}
