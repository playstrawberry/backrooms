# Vents and the crawl

Some levels have vents. A vent is a hole one block big in a wall at the floor, with a cover in front of it.
A player standing on the cover who presses shift goes down into a crawl (in about 0.2 seconds); anywhere else shift
is the ordinary sneak.

The first build drew a grille on the floor block before the mouth. A cover sunk into the floor like that did not look
good, so the floor stays the floor and the cover is an iron trapdoor lying on it, drawn as a vent's grille.

## Sources

- Kane Parsons: the Complex is a built thing with services of its own; his office and maintenance areas show ducts
  and grilles ([series](https://en.wikipedia.org/wiki/Backrooms_(web_series))). No scene of his is copied.
- Wiki: [Level 4](https://backrooms-wiki.wikidot.com/level-4) and
  [Level 188](https://backrooms-wiki.wikidot.com/level-188) are buildings with building services; the wiki names no
  vent as a way. So a vent is never the way a level's lore asks for: it is a second way, a hiding place or a
  place of its own.

## What a vent is

- **The mouth**: a hole one block wide and one block high in a wall, at the floor. Nothing covers it.
- **The cover on the floor**: the vent's own grille, taken off and left lying in front of the mouth. It is an iron
  trapdoor, the lower half, shut, lying on the level's ordinary floor in the block right in front of the mouth, drawn
  as a grille: a metal frame, thin slats, four screws. The floor under it is the floor of the level, unchanged. It
  needs no text, and it is the same in every level so a player learns it once. Iron trapdoors are used for nothing
  else in the game.
- **The duct**: behind the mouth a way one block wide and one high, of dull sheet metal with seams, unlit. It runs
  level (no climbing), turns at right angles, and ends at another mouth with its own cover on the floor, or in a
  small place that has no other way in.
- A duct is short: 6 to 24 blocks, except the one long duct of Level 4's hall.

## The crawl

- A player who **stands on a cover (his feet are in the trapdoor's block) and presses shift** lies down: within
  4 ticks (0.2 s) he is one block high and can move into the mouth. Anywhere else shift is the normal sneak.
- While he is inside a duct he stays lying, whatever he presses. He stands up when he is out of the duct and off its
  covers and has room, or when he presses shift again on a cover.
- While he stands on a cover, his action bar shows one line in his language: "Shift: crawl" (en), "Maj : ramper"
  (fr), "Mayús: gatear" (es), "Shift: sürün" (tr). No other text, no sound but a soft knock of sheet metal when he
  lies down.
- The server decides: whether he is on a cover comes from the map's table and his position on the server, never from
  what his client says; the pose is held by the server.
- The pose is put on and held by the server (`set-pose`), for Java and Bedrock alike. **No vent is on the way a party
  must go**, so the game is whole without them.

## What a vent is for

1. **A hiding place.** What hunts cannot come in: the stalker of Level 0 does not enter a duct and does not catch a
   player lying in one. In the city, a duct is cover from the windows.
2. **A second way**, slow and safe, beside a fast and dangerous one.
3. **A place of its own** that has no door.

A vent never leads past a lock: not behind Level 0's locked door, not past Level 4's exit doors, not into a cord
room of Level 188.

## Where

Ten vents, as built (the blocks are under "What is built"). A place is named by its room.

| Level | Vent | From | To | What it is for |
| --- | --- | --- | --- | --- |
| 0 | the partition | the room east of the landing room, in the core | the other side of a thick pier that stands in that room, 17 blocks through it | hiding from the stalker near the start; the first vent a player sees |
| 0 | the room with no door | the west face of a thick block of wall in the core's south-west part | a room of 5 x 5 inside that block: wallpaper, carpet, one light, one chair turned to the wall | a place of its own |
| 4 | the dead lift | the copy room's south wall | inside the lift that never opens beside the lift lobby: a car of 3 x 2, its light, its doors shut | a place of its own |
| 4 | the long duct | the corridor between the stair's top and the hall | the skywalk lobby, behind the hall's west wall, 117 blocks, with a slit of bars every 8 blocks through which the city's red falls in | the second way through the hall: the window does not see a player in the duct, and it takes about three times as long as running under the blinds |
| 4 | the camp | the north-east field, the west face of a buttress on the camp's north wall | inside the glass room, the foot of its north wall, 7 blocks | a short one that shows the survey used them |
| 37 | the dry duct | the Showers' west end wall (the place kept for it, see `level-37.md`) | a round chamber 7 across with a skylight and a floor drain, nothing else | a place of its own |
| 188 | four courtyard ducts | the foot of each front of the Central Courtyard | the ring's ground corridor behind that front, 8 blocks (13 with two turns on the north front) | cover: a way out of the courtyard when the windows light |

The Dark has none: nothing there is to be seen.

## The look (the pack)

- **The cover**: the iron trapdoor's own picture, replaced by the pack (`textures`, `block/iron_trapdoor`): the
  whole picture is the grille, a frame three pixels wide with a screw in each corner and slats inside. The
  trapdoor keeps the game's own shape, a plate three sixteenths of a block thick. The game lays a shut trapdoor's
  picture the same way whatever its facing (its block state file turns only the open ones), so the slats run east
  and west at every cover: along the wall before a mouth in a north or south wall, towards it before a mouth in an
  east or west wall. A grille taken off and left on the floor lies as it fell.
- **Java only.** The pack tool replaces a picture of the game's own for Java; a Bedrock player sees the plain iron
  trapdoor in the same place, which still reads as a metal plate before a hole. A creator cannot give a block
  another model or change such a picture for Bedrock today.
- **The duct's metal**, one block for all levels: grey sheet with a seam and rivets, dull, a plain cube on a block
  nothing else in the game uses.
- The mouth is only a hole; the wall around it stays the wall.

## What differs per party

Nothing. Vents are part of the world and the same for everyone.

## Tests the build must pass

- Every mouth is one wide and one high, at the floor, in a wall; the floor in front of it is the level's own, an
  iron trapdoor lies shut on it (the lower half), and it is reached on foot.
- Every iron trapdoor of the world is a cover of the table.
- Every duct is one wide and one high, closed on every side, unlit, level, and joins exactly its two ends.
- A place reached only by a vent has a cover inside, in front of its mouth.
- No duct shortens the way past a lock: the walk without ducts and the walk with ducts reach the same locked places.
- The long duct lies behind the hall's west wall, no floor block of it sees the window, and it has its slits.
- A chunk built alone equals the same chunk of the whole.

## What is built

`backrooms-demo/src/build/vents.rs` holds the table and builds it; `vents_tests.rs` beside it holds the tests.
Blocks are world blocks; a duct's floor is one below its cells. A cover is the block the trapdoor is in: the
block in front of the mouth, at the mouth's height, where a player's feet are when he stands on it.

| Vent | Mouth and cover | Mouth and cover | Cells | Turns |
| --- | --- | --- | --- | --- |
| the partition (Level 0) | `(94, 65, 26)`, cover `(94, 65, 25)` | `(106, 65, 30)`, cover `(106, 65, 31)` | 17 | 2 |
| the room with no door (Level 0) | `(26, 65, 125)`, cover `(25, 65, 125)` | `(30, 65, 128)`, cover `(31, 65, 128)` in the room | 8 | 2 |
| the dead lift (Level 4) | `(634, 65, 100)`, cover `(634, 65, 99)` | `(634, 65, 108)`, cover `(633, 65, 108)` in the car | 9 | 0 |
| the long duct (Level 4, upper floor) | `(701, 73, 161)`, cover `(702, 73, 161)` | `(708, 73, 60)`, cover `(709, 73, 60)` | 117 | 2 |
| the camp (Level 4) | `(663, 65, 28)`, cover `(662, 65, 28)` | `(667, 65, 30)`, cover `(667, 65, 31)` in the camp | 7 | 1 |
| the dry duct (Level 37) | `(276, 65, 55)`, cover `(277, 65, 55)` | `(270, 65, 55)`, cover `(269, 65, 55)` in the chamber | 7 | 0 |
| the west front (Level 188) | `(951, 23, 96)`, cover `(952, 23, 96)` | `(944, 23, 96)`, cover `(943, 23, 96)` | 8 | 0 |
| the south front (Level 188) | `(984, 23, 136)`, cover `(984, 23, 135)` | `(984, 23, 143)`, cover `(984, 23, 144)` | 8 | 0 |
| the east front (Level 188) | `(1000, 23, 127)`, cover `(999, 23, 127)` | `(1007, 23, 127)`, cover `(1008, 23, 127)` | 8 | 0 |
| the north front (Level 188) | `(972, 23, 87)`, cover `(972, 23, 88)` | `(967, 23, 80)`, cover `(967, 23, 79)` | 13 | 2 |

- **How a duct is cut.** Its cells are air, the block under each is duct metal. A block over or beside a cell
  becomes metal where it was open (a casing in the void or in a room) or where no room sees it; a block a room sees
  stays the wall. So the metal shows only from inside a duct, and a mouth is a hole in the level's own wall.
- **Level 0.** The partition is made 5 thick at its east end, `[92, 26, 108, 30]`, in the room east of the landing room;
  its duct goes in at the north face and comes out at the south face. The room with no door is `[31, 125, 35, 129]`
  inside a block of wall `[26, 123, 35, 130]` that leans on the wall at X 36. Its one light is the level's own
  ceiling light at `(35, 125)`: Level 0's lights stand on a fixed grid the lights-out rule counts, so none is
  added; the chair stands at `(33, 65, 125)` turned to the wall. The cover outside lies under the light at
  `(25, 125)`. Sunken props keep 2 blocks away from both.
- **Level 4.** The dead lift's car is `[631, 108, 633, 109]` (local `[119, 108, 121, 109]`) behind the shut doors
  east of the lift lobby, with one light in its ceiling at `(632, 68, 108)`; the flicker is the code's. The long
  duct runs at X 697 (local 185), one block west of the hall's west wall, in a casing of metal in the void, from
  Z 161 to Z 60; its twelve slits are iron bars in the hall's wall at Z 68, 76 ... 156, at the duct's height. Both
  its ends are on the upper floor. The camp's duct goes through a buttress `[663, 26, 669, 29]` (local
  `[151, 26, 157, 29]`) built on the glass room's north wall; no lower-floor light stands over the buttress.
- **Level 37.** The chamber is round, 7 across, its middle at `(266, 55)`, west of the Showers in the level's solid
  part: tile floor and walls, 5 high, a skylight of 3 x 3 white glass, and in the floor's middle the drain: a hole
  one block wide and one deep, black at its bottom. (It was an iron trapdoor; iron trapdoors are the covers now.)
- **Level 188.** The city stays a function of the position: the ducts are an overlay computed once from the city
  without them and looked up by position. The north front's duct turns twice, because the raised walkway and the
  gate stand in the straight line and the ring's locked doors are beside it.

**Where the build differs from the first table:** the partition's duct is 17 blocks, not 12; the room with no
door is reached from the west face of its block and its light is the level's own; the long duct is 117 blocks
(the hall is 96 long and the duct goes round its two ends), and it lies behind the wall, not inside it, since the
wall is one block thick; the camp's duct ends in the glass room's north wall, not under a table (the camp has
none), and no second grille leans on the glass (a leaning grille is no plain cube); the courtyard ducts are 8 and
13 blocks, the thickness of each front.

**What changed when the cover became a trapdoor:** the four cover blocks and their pictures left the palette and the
pack; the floor in front of every mouth is the level's own again; twenty iron trapdoors lie on it, one before each
mouth. Level 4's photocopier lids, which were iron trapdoors, are white quartz slabs (the lower half), so that no
copier wears a grille; the round chamber's drain is a hole.

**Pictures:** `design/pictures/vents/` (the ignored test `pictures_vents`): a plan of each vent with its covers
framed, each level's mouth with its cover, a view out of a duct, the places, and `tiles.png` with the cover's
picture, the ducts' metal and the four floors a cover lies on. The picture tool draws a trapdoor as the plate it is,
with the pack's picture turned as in the game.

A standing player does not fit a mouth: a vent is entered by crawling.

## For the code

- The table is `build::vents::VENTS` (`backrooms-demo/src/build/vents.rs`): for each vent its name, its site (a level
  or the city), its two ends (`mouth`, `facing`, `cover`, and whether the end leads to a way or to a place of its own)
  and `cells()`, all in world blocks. A `cover` is the trapdoor's block: the block a player's feet are in when he
  stands on the cover (it was the floor block under him before the cover became a trapdoor). `vents::cover_at(x, y, z)`
  answers for that block, `vents::duct_at(x, y, z)` for the cell he is in. `palette::VENT_COVER` is the block.
  `vents::L4_CAR_LIGHT` is the dead lift's light.
- An iron trapdoor is not opened by hand in the game (only by redstone, and the maps have none), so a cover stays
  shut whatever a player clicks.

- The crawl on a cover, as above; the table of vents (`VENTS`: level, covers, mouths, duct cells) comes from the map.
- The stalker neither enters a duct nor catches a player in one; a player in a duct in the city is not seen.
- The mind in Level 4 empties by time in the long duct as everywhere, not by the window.
