# Level 37, the pool

Level 37 is redesigned where some places were broken. The holes in its ceiling that show daylight stay: they look
good. The dry corner of the first room is mended, a few rooms lead nowhere, and some halls of the path are huge, with
pillars. The earlier version's designs, its textures above all, were better, so the level is mended and not redrawn.

So the level is **the earlier pool, mended, with the new places built into it**:

- **Back as they were:** the three tiles (the original game's, aqua, with the lamps drawn into the
  ceiling's tile), raw prismarine under clean water, the lanterns in the ceilings where they were, the ribs over the
  channels, the holes in a ceiling one block thick with their rim of lanterns; the first room (square, under its high
  ceiling), the second room, the Twin Pools, the marble room, the five channels and the whole east part.
- **Mended:** the round pool is whole (the dry corner) and the first hole is over its middle;
  the boats have their moorings; no ledge one block wide runs beside water any more, so no channel
  that needs a boat can be walked round; the columns go down to the bed (they stood on the water's surface).
- **Kept from the redraw:** the Great Basin and the Long Hall are huge, and five places beside the path lead nowhere.
  They wear the old tiles now.
- **Gone again** (the redraw's other additions): the white tiles, the round first room with its dome, the
  hall of 54 pillars, the causeway in the Twin Pools, the Stair Pit, the shafts of eight blocks over the holes, the
  daylight panels in every low ceiling.

Coordinates here are the level's own: local X 0..247, Z 0..207 (world X = local + 256,
world Z = local); a box is `[x1, z1, x2, z2]`, both ends inside, walls included. Pictures of the three states from
the same places (the earlier version, the redraw, now): `design/pictures/before-and-after/`.

A later redesign adds the survey's post, kit and locks to this level: `survey.md` is the newer word where it differs.

## Sources

- Wiki: [Level 37](https://backrooms-wiki.wikidot.com/level-37). Rooms and corridors filled with lukewarm, gently
  moving, blue-green water; every surface the same spotless white tile; a layout without purpose: far too many
  pillars standing in water, pools with no edge to climb out on, stairs that go down into deep pits; light from odd
  angles, some parts fully dark; sound that dies quickly; nothing alive; the deep parts drown the careless. Ways
  out: going under in its water, and dark closed tunnels.
- Kane Parsons: the tiled pool of "Found Footage #2" (2022) and of the film
  ([Tiled Pool Area](https://kane-pixels-backrooms.fandom.com/wiki/Tiled_Pool_Area)): walls, floor and ceiling of
  the same white ceramic tile, the water murky. It is reached through a hole from the yellow rooms. He has said it
  came from a dream of his.

| Where they disagree | The wiki | Kane Parsons | Level 37 follows |
| --- | --- | --- | --- |
| The water | clear, blue-green | murky | both, by place: clear where daylight falls, murky in the dim halls, and the last water of the level, the one a party must step into, is murky (Kane Parsons has the last word) |
| The way in | from other levels' water | a hole from the yellow rooms | Kane Parsons: the fall from Level 0's pit |
| The sky | not there | not there | the design's own: three holes in the ceiling show daylight |
| What lives there | nothing | nothing shown | nothing |

## What was wrong in the earlier version, and what became of it

Found on a top view made from the builder's own output (`design/pictures/level-37/old-top.png`):

| What | Now |
| --- | --- |
| The first room's round pool was cut off: a dry platform, the box `[13,17,22,30]`, lay over its west part; the hole in the ceiling was not over the pool's middle | mended: the whole disc is water, the hole is over its middle |
| Ledges one block wide along walls (the second room's west side, the Great Basin's long sides, the Twin Pools' east, west and south sides, the channels C3 and C5, the Long Hall); a channel that needs a boat could be walked round | mended: there the water meets the wall, or the deck is three wide or more |
| Columns stood on the water's surface in the Twin Pools | mended: every column is tile from the bed up |
| Clean and murky water are one surface in the Twin Pools | as it was: the redraw's causeway is gone again. The two waters' colours are the code's |
| Lanterns set by hand beside lanterns set by rule | as it was |
| Columns one block off the walls; ribs of which only the beam shows | as it was |
| Raw prismarine under clean water, aqua tiles, lamps drawn into the ceiling's tile | as it was: this look is the better one |
| The holes are a roof one block thick | as it was: kept on purpose |
| No way in: a party simply stands in the first room | the code's: the fall through the first hole |
| Far-off cave and enderman sounds | the code's |

## The place

- **Heights.** Deck and water surface at Y 64. Low ceiling at Y 72 (seven blocks of air), high ceiling at Y 76
  (eleven), as in the earlier version. The Great Basin's ceiling is at Y 90 (25 of air) and the Long Hall's at Y 89
  (24) with a roof of teeth up to Y 94. Water: wading, 1 deep; clean, 2 deep; murky, 3 deep; the siphons' and the
  dive's, 4.
- **Edges:** between water and a wall there are either no dry blocks or at least three.
- **Light:** the earlier version's rooms have their sea lanterns in the ceiling, as then: thirteen set by hand in R1, R2
  and R4, one every 12 blocks in each room's ceiling, one every 8 along each corridor's middle, the marble room's and
  the Last Bath's ceilings with a lantern wherever `(x + z) & 3 == 0`, and the sky through the three holes. They
  leave dim corners, as they did: that is the level's look. The two huge halls cannot be lit so (a lantern 25 blocks
  up lights nothing at the deck): theirs is the sky's light, through square panels of white glass in the Great
  Basin's ceiling and through the Long Hall's roof of glass. Clean water has no light under it but in the east part
  (the Lane Hall's three lines, the dive, the basin), in the Long Hall's clean pool, the Shallows and the Round Room.
- **The water** is one water: clean and murky differ by their bed (raw prismarine, dark prismarine) and by what the
  murky does to a walker. The map still names each column's water for the code (`geom::water_biome_at`).

| # | Room | Box (local) | Ceiling | What it is |
| --- | --- | --- | --- | --- |
| R1 | the first room | `[10,10,44,44]` | high, hole | as it was: a square room, four columns along each side wall; in its exact middle a round pool, 25 across, 2 deep, whole, under the first hole; a deck four wide at its narrowest; a jetty from the north deck with eight moorings beside it |
| C1 | canal | `[43,23,49,31]` | low | clean water wall to wall, 7 wide, cut through the deck from the pool |
| R2 | the second room | `[48,14,76,58]` | low | as it was: a clean pool 2 deep, now from the west wall to the east wall, between a deck eight deep in the north (two columns on it) and one four deep in the south with **valve 1** in the middle of its wall |
| C2 | first murky channel | `[75,39,105,51]` | low, four ribs | murky wall to wall, 11 wide; **gate 1** |
| R3 | the Great Basin | `[104,8,182,82]` | Y 90 | huge: murky wall to wall, 77 x 65, between a deck four deep at each end; six giant round pillars; a spiral stair to a balcony that leads nowhere; rows of dark windows; light panels; a dark arch in the east wall; **valve 2** in the south wall |
| C3 | second murky channel | `[118,81,130,109]` | low, three ribs | murky wall to wall, 11 wide; **gate 2** |
| R4 | the Twin Pools | `[96,108,154,148]` | high, hole | as they were: a clean pool (X 97..128) and a murky pool (X 129..153) side by side, one surface, now from wall to wall; a deck five deep in the north and three in the south; five columns along each end of the pools; the second hole over the clean pool, where it was |
| C4 | third murky channel | `[153,123,171,137]` | low, three ribs | murky wall to wall, 13 wide |
| R5 | the Long Hall | `[170,110,202,178]` | Y 89, hole | huge: murky in the north (31 x 35) under a sawtooth roof of glass, a causeway with **valve 3** at its west end, clean in the south (31 x 21) under the third hole; buttresses, portholes, ladders, a balcony |
| C5 | canal | `[188,177,202,191]` | low | clean, 13 wide; **gate 3** |
| R6 | the marble room | `[180,190,202,202]` | low | as it was: a dry room with a floor of quartz bricks and a ceiling of tile and lanterns; once the original game's ending, now a room on the way |
| C6 | dry corridor | `[202,193,214,199]` | low | five wide |
| R7 | the Lane Hall | `[212,146,246,204]` | high | a lane pool 27 x 49, 2 deep, lit only by three lines of lanterns in its bottom; an island 7 x 7 in the middle with **valve 4**; no ceiling light |
| D4 | grate | X 228..230 at Z 146 | | opens for a party with 4 valves |
| S | the corridor that doubles back | `[211,104,231,146]` | low | dry, 3 wide inside, five legs; water is heard behind its walls |
| R8 | the south siphon | `[208,82,246,104]` | high | a deep pool 13 x 14 against the dam |
| DAM | the dam | `[225,76,231,82]` | | solid from one block under the surface up; under it a passage 5 wide, 2 high and 7 long, lit from below: the dive |
| D5 | the dry way | `[209,76,213,82]` | low | a corridor beside the dam behind a grate that opens with 5 valves: one member dives and opens it for the others |
| R9 | the north siphon | `[208,56,246,76]` | high | a deep pool 13 x 10 against the dam; **valve 5**; two lanterns only |
| D6 | grate | X 226..230 at Z 56 | | opens with 5 valves |
| C8 | wading corridor | `[225,40,231,56]` | low | water 2 deep |
| R10 | the Last Bath | `[212,6,244,40]` | low | a wide dry room of quartz bricks under a ceiling of lanterns, and in its middle a basin 7 x 7 lit from its bottom: the way out |

R7 to R10, the corridor S, the dam and the grates are block for block what they were in the earlier version; a test
pins their shape and their own blocks.

- **The holes in the ceiling:** three, each a hole in a ceiling one block thick with a rim of sea lanterns
  round it in that ceiling and the sky straight over it. 9 x 9 over the round pool's middle (X 23..31, Z 23..31; in the
  earlier version it lay beside the middle), 13 x 11 over the Twin Pools' clean pool (X 113..125, Z 119..129, where it
  was), 13 x 11 over the Long Hall's clean pool (X 180..192, Z 159..169).

## What a party does

1. **Falls in.** The pit of Level 0 opens in the sky above the first hole: each member falls through it into the
   round pool (the code's).
2. **Takes a boat** (each player has his own, seen by his party; a hit takes it into the inventory, a right click
   on clean water puts it back). The boats lie in the round pool; the jetty leads to them.
3. **Valve 1** on the second room's south deck opens gate 1. Beyond it the water is murky: on foot it throws a
   player back and takes his air; the boat is the only way across.
4. **Valve 2** at the far end of the Great Basin opens gate 2; **valve 3** on the Long Hall's causeway opens gate 3.
5. **Valve 4** on the island of the Lane Hall (a swim in clean water) opens the grate to the corridor that doubles
   back.
6. **The dive.** At the dam one member swims under, turns **valve 5** on the far side, and the dry way opens for
   the rest. Alone, the same player dives and walks on.
7. **The Last Bath.** With five valves the last grate is open. Stepping into the basin is the way out: it is dark
   for three seconds, a lift hums, and its doors open in Level 4.

The boss bar counts valves, of 5. Checkpoints: the first room's deck and each valve.

Where a second player helps: the dive (one dives, the others wait dry), and the Great Basin (one boat can carry
two).

## Light, sound, air

- Light: as "The place" says. Lantern light in the rooms of 2026-11-09, dim between the lanterns; daylight under the
  three holes and in the two huge halls; three lines under water in the Lane Hall; two lanterns in the north siphon;
  the Last Bath bright under its ceiling of lanterns.
- Sound: water only; no cave sound and nothing that sounds alive. The
  level has two water sounds, calm where the water lies flat and louder only where there is a current:
  - **Still water, the bed.** Nearly all of the level's water lies flat, so nearly everywhere a player hears only
    the bed: a hall of tile over still pools, its air, water lapping at an edge every few seconds, a drop now and
    then, the echo cut short as the wiki tells it. Low and calm, and the same wherever he walks and turns. It is a
    sound of our own in two channels, computed by `backrooms-demo/pack/gramophone/` (nothing recorded).
  - **Running water, at its place.** Water runs in one place: the culvert under the dam, where the south siphon's
    pool goes under to the north one. There the running-water loop (a steady rush of water, one channel) plays
    at the culvert itself, heard within 28 blocks: it grows as he walks towards the dam and dies as he walks away.
    The table of such places is `geom::l37_currents`; a place added there sounds the same way.
  - Why it rose and fell before: the old loop was a sound in one channel started where the player stood, loud
    enough to carry 56 blocks. A client places such a sound in the world, so it sank as he walked away from that
    spot and jumped back to full when it started again 45 seconds later.
  - Drips, a far splash and a pump's hum still come now and then; where the corridor doubles back, water is still
    heard behind its wall.
- No hunger, no juice, no barrel. Under water the air bar is vanilla's.

## What hunts

Nothing.

## Palette

| Role | Block | The pack |
| --- | --- | --- |
| deck, the foundation under it, the side of a pool under a deck | `quartz_block` | `broomsl37_floor`: the original game's tile |
| wall, columns, pillars, the side of a pool under a wall | `smooth_quartz` | `broomsl37_wall`: the original game's tile |
| ceiling | `white_concrete` | `broomsl37_ceiling`: the original game's tile with its drawn lamps |
| clean bottom | `prismarine` | vanilla, as before |
| murky bottom | `dark_prismarine` | `broomsl37_dark_floor`, never changed |
| lantern | `sea_lantern` | vanilla |
| the marble room's and the Last Bath's floor | `quartz_bricks` | vanilla, as before |
| valve | lever on a wall | vanilla |
| grates | iron bars, per party | vanilla |
| the Great Basin's light panels, the Round Room's round window | `white_stained_glass` | vanilla |
| the Long Hall's roof, the Well's roof | `glass` | vanilla |
| the spiral stair's treads, the Drained Pool's steps | `smooth_quartz_slab`, both halves | vanilla (plain white: the pack tool draws no slab) |
| porthole | `cyan_concrete` | `broomsl37_porthole`: the wall's old tile with a dark round glass in a steel rim, drawn over the wall's file |
| rails, the tunnel's grate | iron bars | vanilla |
| ladders | `ladder`, also waterlogged | vanilla |
| the dark behind windows and the grate | `black_wool` | vanilla |

The three tiles are files again, not drawn: `backrooms-demo/pack/level37-textures.cjs` reads the wall's file and
draws only the porthole over it.

## The two huge halls and the five places

The rework mends the dry corner of the first room, gives the boats proper places to start from, adds a few rooms to the
left and right that lead nowhere, and makes some rooms of the main path huge, with pillars, for a strong liminal
effect. Two reference pictures give the feeling: a tiled hall with a pool, a giant round tiled pillar with a spiral
stair, rows of dark square windows, light panels in the ceiling, a dark arch at the far end; and a very tall hall
under slanted skylights, with slanted buttresses out of the water, ladders with rails, portholes and a balcony.
Nothing of them is copied: the halls are this level's own, in its own tile.

**The dry corner** was in the first room of the earlier version (`old-top-first-room.png`). Its cause: that builder
filled the round pool first and then laid a dry platform, the box `[13,17,22,30]`, over it; the box covered the
pool's west and north-west part and set its water to none. There is no such platform now, and a test asks that every
column of the round pool's disc that is not the jetty is water. The redraw had answered it with a round room under a
dome; since the mending it is the square room again, with the whole pool in it.

**The boats' moorings** (`L37_MOORINGS`): a jetty three wide runs from the first room's north deck into
the pool, `[26,15,28,21]`, and ends before the hole. Eight slots lie beside it, four on each side, two blocks apart:
`(24,16)`, `(24,18)`, `(24,20)`, `(24,22)` and the same at X 30; each is water with water round it and air above,
north of the way out (the canal's Z 24..30). The game's own dock grid (X 20..34, Z 32..36) lies in the pool's south
part and is water too.

- **R3, the Great Basin.** Murky water wall to wall between a north deck (Z 9..12) and the south deck
  (Z 78..81): `[105,13,181,77]`. Six giant round pillars, 9 across, stand in it from the bed to the ceiling, at
  X 119, 143, 167 and Z 33, 57: two rows with a lane 15 wide between them on the channel's axis (Z 45). Round the
  pillar `(143,57)` a white stair winds twice: 32 flat treads of half a block, three wide, from a pier
  (`[142,62,144,77]`, three wide, out of the south deck) up to Y 81. From its top a bridge with rails goes back
  south to a balcony on the south wall (`[133,78,153,81]`, floor Y 80, a rail on every open edge): it looks over
  the hall and leads nowhere. Where the bridge and the balcony pass under a panel of the ceiling, their floor is a
  panel of the same white glass. High in the two long walls are rows of dark windows: two wide, two high, every 4
  blocks, four rows from Y 70 to Y 86; each is a hole one deep with a black block behind, unlit. In the ceiling are
  light panels, 3 x 3 of white glass with the sky behind, on a grid of 12, none over a pillar. In the middle of the
  east wall, on the axis, a low dark arch (9 wide, 5 high at its top): the water goes on into a tunnel with no light
  and ends after 18 blocks at a grate with black behind it.
- **R5, the Long Hall.** Murky water in the north, a causeway four wide (Z 150..153) with valve 3 at its west end,
  clean water in the south. The roof over the murky water and the causeway is a sawtooth: five teeth of 8 blocks,
  each a slope of glass steps rising southwards from Y 89 to Y 94, a wall of tile under its high end and two blocks
  of flat tile; the daylight falls through. Over the clean pool the ceiling is flat (Y 89) with the third hole
  and four light panels over the pool's corners. Along both long walls slanted buttresses rise out of the water:
  two blocks wide, four out from the wall at the bed, stepping back one block every two blocks up, to Y 72; one
  every 8 blocks, none where the channel C4 comes in. Between them, two blocks above the water, portholes. Over the
  north deck is a balcony (floor Y 72, a rail towards the hall, two ladders up from the deck). Two ladders with
  rails go from the causeway into the clean pool, which is lit from its bed.

### Five places that lead nowhere

Each is reached through a plain doorway, three or four wide, from a hall of the path; none holds a valve, a
checkpoint or anything a task needs; each is a place of its own.

| Place | Reached from | Box | What it is |
| --- | --- | --- | --- |
| the Showers | the second room's south deck, its west wall `(48, 54..56)` | `[20,50,48,60]`, ceiling Y 70 | a long dry room, an aisle 5 wide between short partition walls every 4 blocks: stalls with nothing in them; three lanterns over the aisle |
| the Round Room | the Great Basin's south deck `(155..157, 82)`, a passage of 5 | a disc round `(156,96)`, 19 across, a low dome Y 71..75 | a round clean pool, 11 across, 2 deep, lit from its bed, under a round window of white glass |
| the Shallows | the Twin Pools' north deck, its west wall `(96, 109..111)` | `[62,100,96,124]`, ceiling Y 68 | very wide and three high: ankle-deep clean water wall to wall, lit from its bed and by nothing else; the far wall a row of five dark windows |
| the Drained Pool | the Twin Pools' south deck `(114..117, 148)`, a passage of 3 | `[100,151,132,179]`, ceiling Y 72 | a pool with no water: a tiled bed 3 deep, `[105,156,127,174]`, half steps across its whole north end, the nine lights in its bed still on; nine lanterns in its ceiling |
| the Well | the Long Hall's north deck, under the balcony `(185..187, 110)`, a passage of 6 | `[181,94,191,104]`, ceiling Y 96 | a dry room 9 x 9 and 31 high under a roof of glass |

**The vent (`vents.md`):** the Showers' west end wall, `(20, 54..56)` at the floor (Y 65), with the dry
floor `(21, 54..56)` in front of it (`L37_VENT_PLACE`). The mouth is the wall's middle block, `(276, 65, 55)` in the
world, its cover, an iron trapdoor, lying on the dry floor before it; a duct of 7 blocks leads west into a round
chamber 7 across, tile, 5 high, with a skylight of 3 x 3 white glass and a drain in the floor's middle. It is
entered by crawling.

### Long sight lines

Each on one axis at eye height: Z 27 from the first room's west deck across the pool, through C1 and the second room
to its east wall; Z 45 from the second room through C2, down the Great Basin's lane between the giant pillars and
into the dark arch to the grate, 151 blocks; X 186 from the Well's north wall through its passage, under the Long
Hall's balcony and down the whole hall to its south deck; X 115 from the Twin Pools' north deck over its clean pool
and through the doorway to the Drained Pool's south wall.

## What is built

`backrooms-demo/src/build/level37.rs` builds the level from the tables of `geom.rs`'s Level 37 part (`L37_*`);
`src/build/level37_tests.rs` tests it, one test for each line of "Tests the build must pass". Pictures:
`design/pictures/before-and-after/` (the earlier version, the redraw and now, from the same places) and
`design/pictures/level-37/` (the level's own list, `pictures_level_37`; the `old-*` files there are pictures of
the earlier version). The tasks' rules are the code's and run on this map's tables.

Boxes are local, both ends inside (a room's box is its walls); the world's X is the local X plus 256.

| What | Where | Depth |
| --- | --- | --- |
| the round pool | middle `(27,27)`, `d² <= 164`, 25 across; the jetty `[26,15,28,21]` is dry | 2 |
| C1, the canal | `[40,24,48,30]`, 7 wide | 2 |
| the second room's pool | `[49,23,75,53]`, wall to wall east and west | 2 |
| C2, murky | `[76,40,104,50]`, 11 wide | 3 |
| the Great Basin, murky | `[105,13,181,77]`, 77 x 65, round six pillars and the pier `[142,62,144,77]` | 3 |
| the tunnel, murky | `[182,41,199,49]` | 3 |
| C3, murky | `[119,78,129,113]`, 11 wide | 3 |
| the Twin Pools: clean, murky | `[97,114,128,144]`, `[129,114,153,144]` | 2 and 3 |
| C4, murky | `[154,124,170,136]`, 13 wide | 3 |
| the Long Hall: murky, causeway, clean | `[171,115,201,149]`, Z 150..153, `[171,154,201,174]` | 3 and 2 |
| C5, the canal | `[189,175,201,190]`, 13 wide | 2 |
| the Shallows | `[63,101,95,123]`, wall to wall | 1 |
| the Round Room's pool | middle `(156,96)`, `d² <= 30`, 11 across | 2 |
| the Drained Pool | `[105,156,127,174]`: no water; its bed goes down by half steps over four rows to Y 61 | (3) |
| the Lane Hall's pool | `[216,151,242,199]`, its island `[226,171,232,177]` | 2 |
| the siphons and the dive | `[222,83,234,96]`, `[226,76,230,82]`, `[222,66,234,75]` | 4 |
| C8 | `[226,42,230,54]` | 2 |
| the basin of the Last Bath | `[225,19,231,25]`, lit from its bottom | 2 |

- **Heights:** deck and water surface Y 64; the level's grid goes from Y 52 (`BUILD_MIN_Y`) to Y 97 (`L37_TOP_Y`,
  one over the Well's roof); the other levels keep Y 84. The tile under the level goes down to Y 56.
- **Columns** (`geom::l37_column`), where they stood in the earlier version: R1 `(12|42, 15|23|31|39)`, R2 `(51|73,
  17)`, R4 `(102|113|124|135|146, 114|144)`. Twenty, tile from the bed to the ceiling.
- **Ribs:** a beam of tile under the low ceiling across each murky channel: C2 at X 80, 88, 96, 104; C3 at Z 88, 96,
  104; C4 at X 156, 163, 170.
- **Valves:** 1 `(62,57)` in the second room's south wall (in the earlier version it hung ten blocks further east, at
  `(72,57)`; it keeps the place the code's tables have had since the redraw); 2 `(135,81)` in the Great Basin's south
  wall, on the deck east of the channel; 3 `(171,152)` in the Long Hall's west wall at the causeway's end; 4
  `(229,174)` on the Lane Hall's island; 5 `(236,57)` in the north siphon. Each is pulled from dry floor.
- **Checkpoints:** the deck `(12,27)` where a party stands today, then one beside each valve: `(62,56)`,
  `(135,80)`, `(172,152)`, `(229,173)`, `(236,58)`.
- **The Great Basin, the Long Hall, the five places:** as written above; their pieces' counts are in the test
  `the_two_huge_halls_have_their_height_and_their_pieces`.
- **Water and lanterns:** 13,249 columns of water, 5,751 clean and 7,498 murky (two hold the ladders of the
  Long Hall's clean pool; 54 clean columns lie in a murky cell of the biome's 4 by 4 grid, at the pools' seams);
  the round pool is 496 columns in a deck of 557. 681 lanterns: 144 in the three holes' rims, 314 in the marble
  ceilings of the sixth room and the Last Bath, 58 set by the rooms' and corridors' rule, 11 by hand, 25 under
  the lit pools, and the east part's own (the basin's 49, the dive's 20, the Lane Hall's 37, the Showers' and
  the Drained Pool's 21, the north siphon's 2). The level is 269,891 blocks in 208 chunks.

## What differs per party

Each party has its own world of this level (boats collide), made when the party reaches the Dark and deleted when
it has left, as today. Inside it only the three grates are packets. The world is the level block for block, the same
for every party.

## Tests the build must pass

- Closed to the void on every side but up the three holes; water closed on every side; nothing built outside the box.
- Each hole is open to the sky and has its rim of lanterns in its ceiling; the first is over the round pool's middle.
- No ledge: no dry strip between water and a wall is one or two blocks wide; where the earlier ledges ran, the
  water meets the wall.
- The earlier version's rooms stand as they stood: their boxes, their ceilings, their decks, the two waters of the Twin
  Pools, the marble room, the columns down to the bed, the ribs.
- The water's depths; raw prismarine under clean water and dark prismarine under murky water.
- Every lantern is where it was (set by hand, by rule, a hole's rim, the marble ceilings, the basin, the lanes, the
  dive, the north siphon's two) or one of the rework's own; murky water has none; the two huge halls have none over
  the water line but the Long Hall's hole's rim; every light panel is 3 x 3 of white glass with the sky over it.
- Every hall has light somewhere but the two corridors too short for a lantern; the two huge halls have 4 or more in
  every column; the tunnel's end is dark.
- Every murky water column lies in the murky biome; a biome cell has one biome.
- A walk of the level by its own rules (on foot on dry floor and in clean water, by boat on any water, gates and
  grates opening with their valves) reaches every valve in order, the island, the dive's far side, and the basin;
  with no valve turned it reaches valve 1 and nothing behind gate 1.
- The mooring places (the dock grid and `L37_MOORINGS`) are water with air above; the jetty's lie beside it, two
  apart, off the way out. Every checkpoint is dry floor.
- The whole disc of the round pool is water but the jetty, in its square room.
- The east part is what it was in the earlier version: the same shape block for block, and its own blocks.
- The two huge halls are 24 high or more; the giant pillars are tile from the bed to the ceiling; the stair is
  climbed by half steps from the pier to the balcony; the balcony, the bridge and the landing have a rail on every
  open edge; the windows have black behind them.
- Each of the five places is reached, has one way in and holds no valve, checkpoint, gate or mooring; the vent's
  place is as `vents.md` says.
- From everything a party reaches in the west part there is a way back (a shore, a step, a stair or a ladder).
- Four long sight lines are open at eye height from end to end.
- The level stays cheap: its grid's size, its blocks, the fills of a chunk and the time to make them are bounded.
- The same build twice gives the same blocks; a chunk built alone equals the same chunk of the whole.

## For the code

- The way in is the fall through R1's hole (`L37_FALL_IN`; the hole is in the first room's ceiling, Y 76, and the
  open sky is over it: `L37_SHAFT_TOP_Y`); the way out is the basin, then Level 4's lift.
- The tables the game reads (valves, gates, grates, moorings, checkpoints, clean and murky water) come from the
  map and keep their names; of their values only these moved with the mending: `L37_ROOMS[5]` (the marble room's box
  again), `L37_SHAFTS[1]` and the shafts' heights (no shaft: a hole), the round pool's depth (2). The Stair Pit's
  tables (`L37_STAIR_PIT`, `l37_stair_y`), `L37_ROTUNDA` and `l37_pillar` are gone; `l37_column` is new.
- Clean and murky water share the Twin Pools' surface again, with no causeway between them: a biome cell on their
  seam holds both and is murky (`L37Maps::murky_cell`). Whether the water gets two colours at all is still
  open: the earlier version had one.
- The sounds of this level are water only.
