# The pack's sounds: how they are made

The gramophone, its wind-down, the blinds and Level 37's still water are computed here from fixed seeds, by
`src/main.rs` and `src/water.rs`; no melody, recording or sample of anyone is used. The tune is composed here (its
score is in `src/main.rs`: `CHORDS` and `MELODY`; `design/level-188.md`). The still water is Level 37's
(`design/level-37.md`, "Light, sound, air").

| File in `../sounds/` | Pack name | Length | What it is |
| --- | --- | --- | --- |
| `backrooms_gramophone.ogg` | `gramophone` | 64.8 s (1296 ticks), a loop | a slow waltz of 24 bars in A minor on a soft piano, played on an old gramophone |
| `backrooms_gramophone_stop.ogg` | `gramophone_stop` | 5.0 s (100 ticks) | the tune from bar 21, the turntable losing its power, then the needle's last crackle |
| `backrooms_blinds.ogg` | `blinds` | 2.2 s (44 ticks) | metal blinds let down: the slats fall, the bottom rail lands, a few slats knock on |
| `backrooms_level37_still.ogg` | `level37_still` | 36 s (720 ticks), a loop | Level 37's bed: a hall of tile over still pools; its air, water lapping at an edge now and then, three drops |
| `backrooms_level0.ogg` | `level0` | 28.3 s (566 ticks) + 0.5 s, a loop | Level 0's bed: a lamp hum in two channels |
| `backrooms_level0_edge.ogg` | `level0_edge` | 28.3 s (566 ticks) + 0.5 s, a loop | the same hum in one channel, at the edge of the Manila Room's quiet |
| `backrooms_level4.ogg` | `level4` | 27.5 s (550 ticks) + 0.5 s, a loop | Level 4's bed: an office's air in two channels |
| `backrooms_level37.ogg` | `level37` | 45 s (900 ticks), a loop | Level 37's running water, at its place by the dam, one channel |

The first three are mono Ogg Vorbis at 22,050 Hz, the level loops' rate (the horn passes nothing
above about 4 kHz). The tune is encoded at quality 0.35, the two short sounds at 0.5. The still
water is in two channels at the same rate, at quality -0.1 (it holds nothing above 2.4 kHz).

**One channel or two.** A client places a sound of one channel in the world: it comes from its
place and fades with the distance. A sound of two channels it plays as it is, at one loudness
wherever the player walks and turns. So a sound that belongs to a place is made in one channel
(the gramophone, the blinds), and a bed that must neither swell nor fade as he walks is made in
two (the still water).

**The beds' loops**. Level 0's two files and Level 4's, and the running water, can be made two ways:

- `beds` takes your own recordings from `../sources/` (`backrooms_level0.ogg`, `backrooms_level4.ogg`, one channel),
  and writes each again with the same sound in both channels; nothing is added to them. Encoding at quality 0.3
  changes them about 20 dB under the sound (`compare`).
- `computed` makes all four from nothing (`src/computed.rs`): the lamps' hum, the office's air and the running water,
  each exactly as long as the game plays it and about as loud as the levels are mixed for.

`../sources/` is for recordings of your own. Where it holds none, the four files in `../sounds/` are the computed ones,
and `beds` and `compare` need recordings that you put there.

A bed is the loop with its first half-second fading in, and that half-second again after its end, fading out: the game
plays a bed again exactly when its length has passed, and if the packet comes a little late the two plays overlap
there instead of leaving a gap (on time, the two fades add up to the loop exactly).

## Run it

It is a project of its own, outside the game's workspace; the game never builds it. It needs only
Rust and a C compiler (the encoder builds libvorbis and libogg from source).

```sh
cd backrooms-demo/pack/gramophone
cargo run --release -- make ../sounds              # writes the four computed files
cargo run --release -- computed ../sounds           # writes the beds and the running water, computed
cargo run --release -- beds ../sources ../sounds    # writes the beds from your recordings instead
cargo run --release -- compare ../sources/backrooms_level0.ogg ../sounds/backrooms_level0.ogg  # the second encoding's loss
cargo run --release -- measure ../sounds/*.ogg     # length, peak and loudness of each
cargo run --release -- chords ../sounds/backrooms_gramophone.ogg   # the notes heard in each bar
cargo run --release -- slope ../sounds/backrooms_gramophone_stop.ogg  # loudness and brightness over time
```

The same program writes the same bytes. A changed sound is new pack content: the pack needs its next
generation (`../build.sh` says so) and `src/pack_tests.rs` follows.

## How it sounds, and how it is made

- **The piano:** each note is a sum of partials, a little sharp as on stiff strings, the higher ones
  dying faster; two strings a hair apart beat slowly; a soft touch is a darker one. A chord is never
  struck quite together, and four notes are a little out of tune.
- **The record:** the tune wobbles in pitch (a slow drift, the off-centre wobble of the platter, a fast
  flutter; each a whole number of cycles over the loop, so it joins), the loudest notes are clipped
  softly as in a worn groove, and the surface hisses (swelling with each turn of a 78) and clicks
  like dust. It does not pop: the record had a pop every three seconds, and through
  the horn's hump and the small hard room each one rang as a short blip at one pitch, like a
  computer's sound. No click is larger than a grain of dust now.
- **The horn:** nothing under about 300 Hz or over about 4 kHz, a hump where the horn sings; a small
  hard room around it. The loop is computed round its own end, so its last bar sounds into its first.
- **The wind-down:** speed and pitch fall together over four seconds, the loudness with the speed;
  the horn's low edge is gentler there so the last groan is heard.
- **The blinds:** each slat is a thin aluminium bar (the modes of a free bar), with a bounce or two.
- **The still water** (`src/water.rs`): the hall's air is low noise under 500 Hz, a little
  different in each ear; every four to nine seconds water laps at an edge, a soft wash that swells
  for a second and sinks for two or three, from its own side, with a few small bubbles at its
  crest (a tone that dies in a few hundredths of a second and rises as it dies); three drops in
  the loop. The hall's echo is gone in under a second, as the level's design says sound dies
  there. It is about 9 dB quieter than the running water, and the game plays it at half volume.

## Licence of what it uses

`vorbis_rs` 0.5.6 and its two sys crates (`aotuv_lancer_vorbis_sys`, `ogg_next_sys`): BSD-3-Clause.
The sounds belong to the game, like everything in this repository.
