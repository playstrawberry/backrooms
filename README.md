# Backrooms

A co-op Backrooms game for Play Strawberry, as an example to read and learn from: the game script, its resource pack
and its design. Players go through Level 0, the Echo Maze, Level 37, Level 4 and Level 188, alone or as a party, on
Java Edition and Bedrock Edition, in English, French, Spanish and Turkish.

The lobby script that stands in front of the game on our own server is a separate script and is **not in this
repository**. The game runs without one; `backrooms-demo/README.md`, "A lobby", says what it expects from one.

It is built only from what every creator has: the public script SDK, the Creator Kit, the market's scripts and the
docs at <https://playstrawberry.net/docs>.

## The parts

| Part | What it is | Output |
| --- | --- | --- |
| `backrooms-demo/` | the game script `backrooms-demo`; it also generates the game's world, so there is no world file | `backrooms_demo.wasm` |
| `backrooms-demo/pack/` | the resource pack's sources: one description, textures, sounds and models | a Java zip and a Bedrock zip |
| `ui/` | the custom windows shown through the market script `user_interface` | screen files and pictures |
| `libs/` | code of this project that is a library of its own (see "Libraries") | |
| `design/` | the game's design, level by level; start at `design/README.md` | |

Details are in `backrooms-demo/README.md` (the game: its path, rules, commands, settings).

## Where to look to learn something

| How to | Look at |
| --- | --- |
| Start a script: events, commands, permissions | `backrooms-demo/src/lib.rs` |
| Generate a world from a script, endless rooms included | `backrooms-demo/src/chunkgen.rs`, `backrooms-demo/src/build/` |
| Show each party different blocks in one shared world | `backrooms-demo/src/fake_blocks.rs` |
| Give each party a world of its own, made and deleted while the server runs | `backrooms-demo/src/instances.rs` |
| Run parties, runs and `/continue` | `backrooms-demo/src/party.rs`, `backrooms-demo/src/runs.rs` |
| Save a player's progress | `backrooms-demo/src/data.rs` |
| Draw one menu for Java and Bedrock players | `backrooms-demo/src/screens.rs`, `backrooms-demo/src/edition.rs` |
| Open custom windows | `backrooms-demo/src/windows.rs`, `backrooms-demo/src/notebook.rs`, `ui/` |
| Sell something for Berry Points | `backrooms-demo/src/game/shop.rs` |
| Ship every text in four languages | `backrooms-demo/src/lang.rs`, `backrooms-demo/lang/` |
| Make a resource pack for both editions | `backrooms-demo/pack/` |
| Take a party over from a lobby | `backrooms-demo/src/game/server_move.rs`, `libs/backrooms-handoff` |
| Test game rules without a server | the unit tests beside the code (see "Test") |

## Build

You need:

- `rustup`. `rust-toolchain.toml` picks the Rust version and the `wasm32-wasip2` target.
- Python 3 for the release builds, and Node.js for the pack's two halves and the windows.
- The script SDK. First read and accept its licence at
  <https://playstrawberry.net/docs/get-started/get-the-sdk>. `.cargo/config.toml` already names the Play Strawberry
  registry, so cargo fetches the SDK by itself. No account or key is needed.

The script:

```
cargo build -p backrooms-demo --release --target wasm32-wasip2 --locked      # backrooms_demo.wasm
```

The file lands in `target/wasm32-wasip2/release/`. For a file to hand to others, use `bash
backrooms-demo/build-release.sh`: it replaces every path of your machine inside the file.
`bash tools/repro-build.sh [out folder]` builds it twice, checks that the bytes are the same and writes it with its
`SHA256SUMS`.

The pack:

```
cargo install pack-convert --version 0.1.2 --features cli --registry strawberry --config "registries.strawberry.index='sparse+https://sdk.playstrawberry.net/index/'"
bash backrooms-demo/pack/build.sh one out      # the whole pack: a Java zip and a Bedrock zip
bash backrooms-demo/pack/build.sh split out    # a lobby half and a game half: four zips
```

The pack tool comes from the Play Strawberry registry, once per machine. The `*-record.json` files beside the
description say what the last build held: the same sources give the same bytes, and changed content needs the next
`generation` in the description.

## Run it on a dev server

How to get a dev server and put a script on it: <https://playstrawberry.net/docs/dev-servers>.

**The game alone**, the quickest way to see it:

1. Install the market script `npc-lite` (Level 0's figure) and, for the notebook and the windows, `user_interface`
   with the files of `ui/game/`. `custom-models` gives the survey's kit its own look; without it the kit is vanilla
   items, and the console says that its models wait. The game starts without any of the three.
2. Use a new world and view distance 11 (`backrooms-demo/README.md`, "Settings", has the one other server setting).
3. Upload `backrooms_demo.wasm`. The script asks for these permissions: `fs.read.data`, `fs.write.data`,
   `store.offer`, `platform.player-data`, `platform.sub-servers`, `datapacks.register` and `worlds.manage`.
4. Add the whole pack to the server's resource packs and join. With no configuration file, you start in Level 0.
   `/backrooms exit` takes you to the office, where `/party` brings others along.

**With a lobby of your own.** Our server's lobby script is not part of this repository. A lobby on another server of
the same group, or in the same server, hands parties to the game as `backrooms-demo/README.md`, "A lobby", says.

## Test

```
cargo test --workspace --locked --lib --tests
```

Unit tests run on your machine, with no server: the game's rules, the levels, the pack's description and the
libraries. To play the scripts with scripted players on a dev server, see
<https://playstrawberry.net/docs/scripts/play-tests>.

`cargo test -p backrooms-demo --lib --locked -- --ignored pictures_level_0` with `BACKROOMS_PICTURES_OUT=<folder>`
draws a level's top views and walking views as pictures without a game client (`pictures_level_4`,
`pictures_level_37`, `pictures_level_188` for the others).

## Libraries

`libs/backrooms-handoff` holds what a party carries from a lobby to the game; it is part of this project.

The SDK `strawberry-plugin-api`, the Creator Kit `creator-kit`, `custom-models-api` and the pack tool `pack-convert`
come from the Play Strawberry registry. Moves between a lobby and the game need a Play Strawberry server group with
Sub-servers on.

## Licence

For use on Play Strawberry servers only; this is not open source. See `LICENSE.txt`.
