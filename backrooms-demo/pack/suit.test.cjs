'use strict';
// The hazmat suit is computed from nothing but its script, and the pack holds those pictures.
//   node --test suit.test.cjs                                the generator
//   PACK_CONVERT=<pack-convert> node --test suit.test.cjs    also builds the pack, in a copy of this folder
const { test } = require('node:test');
const assert = require('node:assert');
const { execFileSync, spawnSync } = require('node:child_process');
const crypto = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

/// The suit's six pictures under textures/, with their sizes.
const SIZES = {
  'entity/hazmat.png': [64, 64],
  'entity/equipment/humanoid/hazmat.png': [64, 32],
  'entity/equipment/humanoid_leggings/hazmat.png': [64, 32],
  'item/hazmat_jacket.png': [16, 16],
  'item/hazmat_trousers.png': [16, 16],
  'item/hazmat_boots.png': [16, 16],
};
const PICTURES = ['suit-front-back.png', 'dead-man.png', 'icons.png'];

/// Preloaded into the generator: any read of a file that is not a script of its own throws.
const GUARD = `
const fs = require('node:fs');
const script = (file) => /\\.c?js$/.test(String(file));
const writing = (flags) => typeof flags === 'string' && /^[wa]/.test(flags);
const guard = (on, name, reads) => {
  const real = on[name];
  on[name] = function (file, ...rest) {
    if (reads(rest[0]) && !script(file)) throw Error('the generator reads ' + file);
    return real.call(this, file, ...rest);
  };
};
for (const on of [fs, fs.promises]) {
  for (const name of ['readFile', 'readFileSync', 'createReadStream']) if (on[name]) guard(on, name, () => true);
  for (const name of ['open', 'openSync']) if (on[name]) guard(on, name, (flags) => !writing(flags));
}
`;

const temp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'suit-'));
const sha = (file) => crypto.createHash('sha256').update(fs.readFileSync(file)).digest('hex');

test('the suit is computed: no file read, the same bytes each time, the right sizes, as kept here', (t) => {
  const dir = temp();
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const guard = path.join(dir, 'guard.cjs');
  fs.writeFileSync(guard, GUARD);
  // The guard bites.
  const bite = spawnSync(process.execPath, ['--require', guard, '-e', "require('node:fs').readFileSync('any.png')"]);
  assert.notStrictEqual(bite.status, 0);
  assert.match(String(bite.stderr), /the generator reads any\.png/);
  const generate = (...args) =>
    execFileSync(process.execPath, ['--require', guard, path.join(__dirname, 'suit-textures.cjs'), ...args], { stdio: 'pipe' });
  for (const run of ['a', 'b']) generate(path.join(dir, run));
  generate('--pictures', path.join(dir, 'pictures'));
  for (const [name, [w, h]] of Object.entries(SIZES)) {
    const first = fs.readFileSync(path.join(dir, 'a', name));
    assert.deepStrictEqual(first, fs.readFileSync(path.join(dir, 'b', name)), `${name}: the same bytes twice`);
    assert.deepStrictEqual(first, fs.readFileSync(path.join(__dirname, 'textures', name)), `${name}: as kept`);
    assert.deepStrictEqual([first.readUInt32BE(16), first.readUInt32BE(20)], [w, h], name);
  }
  for (const name of PICTURES) {
    assert.deepStrictEqual(
      fs.readFileSync(path.join(dir, 'pictures', name)),
      fs.readFileSync(path.join(__dirname, '..', '..', 'design', 'pictures', 'hazmat', name)),
      `${name}: the design's picture is the generator's`,
    );
  }
});

test('the built pack gives the kept records, and its suit pictures in both editions are the computed ones', {
  skip: process.env.PACK_CONVERT ? false : 'PACK_CONVERT names no pack tool',
}, (t) => {
  const dir = temp();
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const pack = path.join(dir, 'pack');
  fs.cpSync(__dirname, pack, { recursive: true });
  const records = ['backrooms-demo-record.json', 'backrooms-demo-lobby-record.json', 'backrooms-demo-game-record.json'];
  const read = (name) => fs.readFileSync(path.join(pack, name), 'utf8');
  const before = records.map(read);
  for (const what of ['one', 'split']) execFileSync('bash', [path.join(pack, 'build.sh'), what, path.join(dir, 'out')], { stdio: 'pipe' });
  records.forEach((name, n) => assert.strictEqual(read(name), before[n], `${name}: the build's`));

  const ours = new Set(Object.keys(SIZES).map((name) => sha(path.join(pack, 'textures', name))));
  for (const name of records) {
    const { files } = JSON.parse(read(name));
    const suit = Object.keys(files).filter((file) => /hazmat.*\.png$/.test(file));
    if (name.includes('lobby')) {
      assert.deepStrictEqual(suit, [], 'the lobby holds no suit');
      continue;
    }
    // Java: the dead man's skin, the two layers, the three icons. Bedrock: the two armour pictures its
    // attachables draw and the three icons.
    assert.strictEqual(suit.filter((f) => f.startsWith('java/')).length, 6, name);
    assert.strictEqual(suit.filter((f) => f.startsWith('bedrock/')).length, 5, name);
    for (const piece of ['jacket', 'trousers', 'boots']) assert.ok(files[`bedrock/attachables/backrooms_demo/hazmat_${piece}.json`], name);
    for (const file of suit) assert.ok(ours.has(files[file]), `${name}: ${file} is the computed one`);
  }
});
