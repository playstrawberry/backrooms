# Level 4, the office

Level 4 is designed anew: it has no air timer but hunger, shown through the pack as something about mental health. The
Level 4 before this came unchanged from the original game and was never designed here. Coordinates
are the level's own: local X 0..207, Z 0..207 (world X = local + 512, world Z = local); a box is `[x1, z1, x2, z2]`,
both ends inside.

A later redesign adds the survey's post, kit and locks to this level: `survey.md` is the newer word where it differs.

## Sources

- Wiki: [Level 4](https://backrooms-wiki.wikidot.com/level-4). An empty office building with almost no furniture.
  Most windows are blacked out; the ones still uncovered are traps. Water coolers, vending machines and fountains
  everywhere: the level where wanderers stock up. Hardly anything lives there. One gets in by lift or by a door, and
  out by office stairways or lifts, and an exit may be gone once nobody has it in sight.
- Kane Parsons: the office areas of "Pitfalls" and "Found Footage #3" (2024)
  ([Commercial Office Area](https://kane-pixels-backrooms.fandom.com/wiki/Commercial_Office_Area),
  [Found Footage #3](https://kane-pixels-backrooms.fandom.com/wiki/Found_Footage_3)): beige walls with a black
  trim at the floor, carpet tiles, a tiled ceiling, water jugs, printers, paper, a little furniture left behind;
  a conference area whose windows look out into a red-lit city, and skywalks that lead across it. "Overflow": an
  office filling with green light. Furniture stretched far beyond its size is his, too.

| Where they disagree | The wiki | Kane Parsons | Level 4 follows |
| --- | --- | --- | --- |
| Who is there | many wanderers, bases, groups | nobody; a survey passed through | Kane Parsons: nobody. What is left is a survey's camp |
| What is outside the windows | not told; uncovered windows are traps | a red-lit city | both: the one uncovered window shows the city, and it is a trap |
| The way on | stairs or lifts to Level 5 and 6 | a skywalk into the city | Kane Parsons: the skywalk; the wiki's stairs lead up to it |
| The drink | almond water by name | water jugs | the game's juice, in coolers and machines |

## What was wrong before

Seen on a top view made from the builder's output:

1. **A room is sealed**: the sixth room, 31 x 35, with a corridor inside it that joins nothing, a juice barrel, desks
   and lights nobody can reach.
2. **The level's centrepiece is never seen**: the "atrium", a glass cylinder standing in the void, is only visible
   from a gallery whose doorway opens onto a solid wall.
3. A side office is sealed the same way.
4. **Rooms overlap** and cut each other with stray walls; corridor walls run through rooms; the exit wall is reached
   through a notch one block wide.
5. **Dark**: one strip of light per room of 30 to 40 blocks; corridors unlit.
6. 49 barrels, of which 10 give juice and 39 look the same.
7. Against both sources: dense furniture, no window anywhere, rooms seven blocks high.

So nothing of the plan is kept. Kept are the place in the world, the mind bar, the juice, and what an office is
made of.

## The place

Two storeys of an office building, and nothing outside it.

- **Heights.** Lower floor: carpet at Y 64, four blocks of air, ceiling at Y 69. Upper floor: carpet at Y 72, four
  blocks of air, ceiling at Y 77. An office is low; the rest of the game is seven high, and stepping out of the lift
  the ceiling comes down on the player.
- **The lower floor** is one plate, `[16, 8, 207, 199]`, 192 x 192, on a grid of 8 with a column at every crossing
  out in the open areas.

| Part | Box (local) | What it is |
| --- | --- | --- |
| the core | `[96,88,127,119]` | 32 x 32 in the middle: the lift lobby (open to the south), four lifts (one stands open: the way in; three are shut and dead), a copy room, two locked stair doors (double doors, their leaves on the ring's side) |
| the ring | 4 wide around the core, `[92,84,131,123]` | the corridor every way starts from |
| four arms | west `[17,102,91,105]`, east `[132,102,206,105]`, north `[110,9,113,83]`, south `[110,124,113,198]` | straight corridors 4 wide and 75 long from the ring to the outer wall, half-glazed walls on both sides, a doorway into the open floor every 16 blocks |
| four exits | at the outer end of each arm | a door with a sign above it: a green running figure. Behind each door a dark lobby 3 deep |
| north-west field | between the north and west arms | the landmark: what is left of the cubicles, three rows of panels, most desks gone ("The cubicles") |
| north-east field | between north and east | the survey's camp in a glass meeting room `[150,30,161,38]`: cots, cases, a camera on a tripod, paint buckets and a ladder, three notes on the wall |
| south-west field | between south and west | empty; a row of nine photocopiers along one wall, one of them still humming |
| south-east field | between south and east | the canteen: tables without chairs, a heap of water jugs, four vending machines in a row |
| the outer wall | all four sides | a window every 4 blocks, 2 wide and 2 high, every one painted black from inside |

- **Juice**: ten stations, each reached on foot from the lift and each looking like what it is: six water coolers
  (one in the lift lobby, one in each field, one in the copy room) and the canteen's four vending machines. No
  barrel anywhere.
- **The upper floor** is a strip on the east side only, `[176, 48, 207, 183]`, reached by one stair.

| Part | Box (local) | What it is |
| --- | --- | --- |
| the stair | `[184,164,199,179]` | two flights; its foot is a dark lobby like the ones behind the exit doors |
| the conference hall | `[186,64,206,159]` | 21 x 96. One table 80 blocks long down its middle with a chair every 2 blocks on both sides: Kane Parsons' stretched furniture. Its whole east side is **the window nobody painted**: glass 88 long and 3 high (X 207, Z 68..155), and through it the city: a red night, towers, a boulevard far below |
| the blinds | at both ends of the hall | a cord by the south door and one at the north end |
| the skywalk lobby | `[196,56,206,63]` | glass doors; the skywalk leaves east at Z 58..62, carpet at Y 72 |

- **The skywalk** is real: a glass corridor 3 wide inside that runs 60 blocks east, 50 above the street, into a tower
  of Level 188. It is described in `level-188.md`. Level 4's east wall is, seen from the city, a part of the
  black wall that closes the city in: the conference window is a lit strip in the night sky, and the skywalk comes
  out of it.

## What a party does

1. **Arrives by lift.** Its doors open on the lift lobby; nine lights flicker on (as today). The food bar is now the
   mind (the pack's icons) and empties slowly.
2. **Finds the camp**, or does not. Three notes, each in the reader's language:
   "We painted every window we could reach." / "The door with the green light stays only while one of us keeps
   looking at it." / "Upstairs, east side: one window is too big to paint. Pull the blinds and run."
   The cases hold a juice for each member.
3. **The exit that leaves** (the wiki's exit that is gone once out of sight). Of the four exit signs exactly one is
   lit for the party. When no living member has had the lit sign in sight for four seconds, it goes dark and
   another lights. A member who reaches the lit door while it is in someone's sight opens it for the whole party,
   for good.
   - Alone: from the ring one looks down each arm in turn, finds the green light, and walks to it without looking
     away.
   - Together: one stands in the ring and keeps looking; the others run.
4. **Climbs the stair** (stepping into the dark lobby behind the door brings a player to the stair's foot).
5. **The window.** The hall's window is open: whoever stands in the hall is seen by the city, and his mind empties
   fast. A cord lowers the blinds for 25 seconds for the whole party; they rattle three seconds before they rise
   again. The hall is 96 blocks long: enough time for one who does not stop.
6. **Walks the skywalk** into the city. There is no door behind the party that closes and nothing is loaded: Level
   188 begins where the glass ends.

The boss bar reads "Find the way out." and counts nothing. Checkpoints: the lift lobby, the stair's foot, the
skywalk lobby.

Where a second player helps: the exit (one watches, one walks), and the blinds (one holds the far cord for a
friend who is late).

## Light, sound, air

- Light: ceiling panels on a grid of 4 by 8 over the whole lower floor, cold and even, one in six dead; the arms a
  little darker than the fields so that a green sign at an arm's end is seen from the ring. The hall upstairs has no
  light of its own: it is lit red by the city, and white for 25 seconds when the blinds are down. Its ceiling holds
  24 fittings that stand dark: two rows along the table, 5 blocks in from the west wall and from the
  window, one every 8 blocks. With the blinds up they give no light; while a party's blinds are down the game shows
  that party the level's own lit panel in their place, and the hall turns white.
- Sound: the pack's Level 4 loop (air conditioning). A photocopier. A water cooler's bubble near each cooler. The
  blinds' rattle. Upstairs, with the blinds up: nothing at all.
  - **The loop is a bed**: the original game's file with the same sound in both channels, so the air
    conditioning is as loud wherever a player walks and turns, as an office's air is. It starts as he arrives (over
    half a second), plays again on the very tick its 27.5 seconds have passed with no gap (the file ends with its own
    first half-second fading out, under the next play's fade-in), and stops when he leaves the level. Played at 0.71,
    to be as loud as the old loop was where he stood (not yet checked by ear).
  - Why it rose and fell before: the old loop was one channel started where he stood, carrying 53 blocks; his
    client placed it in the world, so it sank as he walked off, came from behind as he turned and jumped back to
    full every 27.5 seconds.
- The mind: empties with time, as Level 4's hunger: the hidden Hunger effect is on, and every exhaustion counts 0.75
  times vanilla's (`juice::SANITY_DRAIN`; halved from 1.5). Standing still, a full mind keeps its
  saturation about 4 minutes, then loses a point about every 53 seconds: about 18 more minutes to empty; walking and
  running take more, at the same 0.75. In the hall with the blinds up it also loses one point every two seconds
  (`level4::HALL_DRAIN_TICKS`; it was one a second). At zero it hurts as hunger does.

## What hunts

Nothing walks here. The window sees.

## Palette

| Role | Block | The pack |
| --- | --- | --- |
| carpet tile | `gray_concrete` | `broomsl4_floor`, drawn again: an office's low-pile loop carpet in a muted grey-beige, 64 x 64, four carpet tiles to a block each laid a quarter turn from its neighbour, the seams faint, clean; drawn by `pack/level4-carpet.cjs` as photographed material (`pack/photo.cjs`). Pictures: `before-walk-02-ring-north-side`, `before-walk-07-cubicle-field` and the retaken views |
| wall | `light_gray_terracotta` | `broomsl4_wall`: plain beige paint, a generated material (`block-textures.md`); until then a beige panel of spotted blocks |
| wall, lowest row | `gray_terracotta` | new: the same panel with a black trim at the floor |
| ceiling tile | `smooth_stone` | `broomsl4_ceiling`: an off-white mineral-fibre tile in a pale metal grid, a generated material; until then a dark grey tile, redrawn without the lamp that was drawn into it |
| ceiling light | `pearlescent_froglight` | a real light block. Java: its end faces are drawn as a white panel light (`broomsl4_light`, a texture override). Bedrock: the vanilla froglight, because the pack tool retextures plain full blocks only |
| painted window | `black_terracotta` | new, `broomsl4_window`: a window frame, the glass brushed black |
| exit sign, dark / lit | `green_terracotta` / `lime_concrete` | new, `broomsl4_exit_dark` / `broomsl4_exit_lit`: the running figure, unlit / bright green. No word on it. The world holds the dark one; the lit one is shown by packets. It gives no light of its own (a plain block): the arm's last light, 4 blocks before the door, shows it |
| vending machine, top / bottom | `cyan_terracotta` / `blue_terracotta` | new, `broomsl4_vending_top` / `broomsl4_vending_bottom` |
| glass | `glass` (whole blocks) | vanilla |
| blinds | `light_blue_terracotta`, shown by packets over the window's glass | new, `broomsl4_blinds`: white slats. Never built |
| the camp's note | `purple_terracotta`, the wall block of each of the three notes | new, `broomsl4_note`: the wall's own panel with a sheet of lined paper hanging straight down from its pin (third turn: it leaned), a few lines of scribble that read as handwriting and say nothing, a folded corner, a red pin. A retexture, so Bedrock sees it too. Nothing else in the game uses it |
| the hall's fitting, dark | `polished_diorite`, in the hall's ceiling | new, `broomsl4_light_off` on `block/polished_diorite` (a texture override, Java): the level's light panel switched off, its diffuser dull grey. Bedrock: the plain stone. It gives no light; the game shows the lit panel (`pearlescent_froglight`) in its place while the blinds are down |
| a cubicle's panel, lower / upper block | `light_gray_stained_glass_pane` / `gray_stained_glass_pane`, joined | `broomsl4_partition` / `broomsl4_partition_top` on `block/light_gray_stained_glass` / `block/gray_stained_glass`, their tops `broomsl4_partition_edge` / `broomsl4_clear` (Java texture overrides; Bedrock shows the grey glass panes): see "The cubicles" |
| a cubicle's worktop | `pale_oak_trapdoor`, shut, in the top half of its block | `broomsl4_worktop` on `block/pale_oak_trapdoor` (Java) |
| a cubicle's drawer pedestal | `fletching_table` | `block/fletching_table_top` the worktop, `_front` the drawers, `_side` plain steel (Java; Bedrock shows the vanilla fletching table) |
| a cubicle's task chair | `polished_blackstone_stairs` | `broomsl4_chair` on `block/polished_blackstone` (Java; Bedrock: the dark stone stair) |
| a cubicle's computer | `dried_ghast`, dry (`hydration` 0), facing its chair | `block/dried_ghast_hydration_0_*` (third turn, Java texture overrides): a beige box monitor of the nineties, ten sixteenths each way, its screen dark grey-green inside a bezel with a faint glare, a chin with a button and an unlit lamp, slots on its sides; its six tentacles drawn clear. Bedrock shows the vanilla dried ghast. A dried ghast sounds only on soul sand or soul soil; nothing else in the maps is one |
| a table's top | `birch_trapdoor`, shut, in the lower half of its block | `broomsl4_table` on `block/birch_trapdoor` (a texture override, Java), drawn again (the tables had no legs, and their brown tops needed a better texture): a canteen's wood-look laminate in a warm mid oak, its grain fine and straight along the table, long figure streaks, a faint sheen, 64 x 64, by `pack/level4-table.cjs`; drawn a third time: a medium oak veneer from the third sheet of generated materials, in its own colour (`block-textures.md`). Birch trapdoors are the tables' alone. Bedrock shows the vanilla birch trapdoor until the pack tool turns texture overrides into Bedrock's |
| a table's legs | `iron_bars`, a bare post | vanilla: a thin metal leg |
| the hall's chairs, coolers, jugs, copiers, cots, cases, camera, stair | vanilla blocks (trapdoors, stairs, cauldrons, light blue glass, iron blocks with a white quartz slab as the copier's lid, spruce slabs, lodestones, an observer on a fence, polished andesite stairs) | vanilla |

A later pass draws the carpet, wall, trim, ceiling, painted window, note and table again from
generated materials; how is in `block-textures.md`. The vending machine stays as it was drawn: shown beside the
generated one, the old one was better.

The first draft of this table named glazed terracotta and froglights for the new looks. The pack tool cannot
retexture either (glazed terracotta turns with its facing, a froglight is a pillar), so each new look took a plain
block that nothing else in the game uses: `gray`, `black`, `green`, `cyan`, `blue` and `light_blue_terracotta` and
`lime_concrete`.

## What is built

The map is built: `backrooms-demo/src/build/level4.rs` from the tables of `geom.rs`'s Level 4 part (`L4_*`),
tested by `src/build/level4_tests.rs`, one test for each line of "Tests the build must pass". Pictures:
`design/pictures/level-4/`.

Where the build differs from the plan above:

- **The east arm** is `[132,102,202,105]`, 71 long, not 75: its door stands in a wall of its own at X 203 and its
  dark lobby is `[204,102,206,105]`, inside the plate, because nothing of Level 4 may stand east of X 207 (world
  X 720 is Level 188's). The other three lobbies stand outside the plate's wall: west `[13,102,15,105]`, north
  `[110,5,113,7]`, south `[110,200,113,202]`. Each sign is still seen from its ring end over 70 blocks.
- **The walls of the ring and the arms** are half-glazed as two rows of wall under two rows of glass: a player
  sees the next room's ceiling and its lights over the wall, not the room. So the longest straight view stays
  one field wide and nobody sees a sign through a wall. The last 24 blocks of an arm before its door have no
  glass at all. The camp's meeting room is glass from the skirting row up, so one sees into it.
- **The lights**: the fields have the grid of 4 by 8 with one in six dead (a dead one is a plain ceiling tile).
  The lift lobby has its nine, the copy room two, the ring one every 8 blocks, an arm one every 16 with the last
  one 4 blocks before the door. Upstairs: one over the stair, two in the skywalk lobby, none in the hall.
- **The stair** has two flights of 4 steps, 6 wide, a landing between them and the top landing over its dark
  foot; a short corridor `[190,160,193,163]` leads from its top to the hall's south door.
- **The skywalk lobby** has a glass wall with a doorway to the hall, no door blocks. The skywalk's mouth is the
  opening X 207, Z 59..61, Y 73..75 in a frame of glass (Z 58 and 62, Y 76), its carpet at Y 72: the skywalk's
  inside is 3 wide and its middle line is Z 60.
- **The window** is glass at X 207, Z 68..155, Y 73..75; the blinds are those blocks shown as the blinds' block.
- **Juice**: the coolers stand at `(117,105)` in the lift lobby, `(101,90)` in the copy room and beside a column
  in each field; the four machines stand in a row against the stair's north wall, `(188..191,163)`.
- The copy room has four more photocopiers and a table. The canteen has eight tables.
- **Tables on legs**. Every table of the level, the canteen's eight (4 x 2), the copy room's
  (6 x 2, `[109, 94, 114, 95]`) and the hall's (2 x 80), stands on thin metal legs: a bare post of iron bars on the
  carpet under each corner and, along a long side, never more than 8 blocks from the next (the hall's table has 22).
  The top is a shut birch trapdoor in the lower fifth of the block over the legs, so its face is a block and three
  sixteenths above the carpet, with a block of open room under it: a player walks round a table, cannot get under
  it and can jump onto it (a trapdoor's top is 1.19 high; a jump reaches 1.25). The top's grain runs along the
  table (the hall's trapdoors face east). A right click on a top would open it for everyone, so the game cancels it
  like a desk's. The hall's chairs stay where they were. Test: `level4_tables_stand_on_legs`. Pictures:
  `walk-11-canteen` (before: `before-walk-11-canteen`), `walk-11b-canteen-table`, `walk-16-hall-from-its-south-door`,
  the two tops and the two reach maps.

**The camp's notes and the hall's fittings.** Each of the camp's three notes is a
block of its own on the north wall, `palette::NOTE_WALL` at `L4_NOTES` (local `(154|156|158, FLOOR_Y + 2, 30)`):
the wall with a pinned sheet, so a player sees where to click; the code reads the note on a click on that block or
the one over it. The hall's ceiling has 24 dark fittings, `L4_HALL_LIGHTS`: local x 191 and 202, z 69 to 157 every
8, at `L4_UPPER_CEILING_Y`, each over the carpet with open room under it and clear of the table (x 196, 197) and
its chairs (x 195, 198). They are `palette::HALL_LIGHT_OFF` and give no light, so the hall with the blinds up is
lit by the city alone; under the blinds the code shows `L4_HALL_LIGHT_LIT` there. Tests:
`level4_the_camps_notes_are_pinned_to_its_wall`, `level4_the_halls_fittings_are_dark_until_the_blinds_come_down`.
The pack takes the next generation (19 whole, 18 the game's half), since the note reaches Bedrock. Pictures:
`walk-09b-the-camps-notes`; `walk-16b-hall-under-the-blinds` and `walk-17b-hall-window-under-the-blinds` (the
hall as a party sees it with its blinds down: blinds and lit fittings drawn as the packets show them); before:
`before-2-walk-08-survey-camp`, `before-2-walk-09-survey-camp-inside`, `before-2-walk-16-hall-from-its-south-door`,
`before-2-walk-17-hall-window`, `before-2-textures`.

**The cubicles.** The first field, wool blocks with glass on them and bare dark desks, did not look like an
office. The aim: solid fabric partition panels with a thin frame and a top rail, at the right height, desks with a
worktop, a chair where it fits; the look of Kane Parsons' office. Part of the first picture was the render tool's (it
drew every pane as a whole tinted block), but the field was a metre-thick wool block with a pane on it in the game
too, and read as no office.

- **Height.** A real cubicle's panel is 53 to 65 inches, 1.35 to 1.65 m (the low kind 42, the full kind 66 and
  more), its worktop at about 0.75 m (office furniture vendors' buyer's guides, e.g.
  [officefurniture2go](https://www.officefurniture2go.com/answers/cubicles-workstations/what-panel-heights-are-available-for-cubicles.html)).
  Next to a player of 1.8 blocks: a panel of **1.5 blocks**, which a standing player sees over (eyes at 1.62) and
  cannot jump; a worktop at **1 block** (a trapdoor shut high in the block over the carpet), seat at 0.5.
- **A panel** is thin (2/16) and stands in the middle of its blocks: a pane in the lower block and one in the
  upper, joined to each other along the spine and the stubs as panes join, never to anything else. The pack draws
  the lower block as blue-grey woven fabric with a strip of the aluminium frame at each side (two blocks meet in a
  seam: a panel a metre wide) and a dark base rail; the upper block's picture is clear in its upper half, so the
  panel ends half way up under a three-pixel aluminium top rail, the fabric down to the block below. The upper
  pane's top is drawn clear, or the game would draw a line in the air at two blocks. A piece left alone, which the
  game would draw as a bare post, is not built.
- **A desk** stands in every bay (in nearly half before the third turn, below), against the spine: two worktops and a drawer pedestal at one end of
  the bay's three blocks (two box drawers, a file drawer, a lock, a toe kick), its top the same laminate and level
  with the worktops'. Where a desk stands, the spine's panel behind it stands. The worktop's back edge is 7/16 of a
  block from the panel's face, as the game puts a pane in the middle of its block.
- **A task chair** at about four desks in five, at the bay's middle (always a worktop, the knee space), its back to
  the bay's open side: a stair of charcoal fabric.
- What is left as before: three rows (Z 28, 44, 60; Z 30, 50, 70 before the third turn) from X 28 to 84, stubs to both sides every 4 blocks, about a
  third of the spine and the stubs gone, never a closed cell.
- Counted on the build: 246 panel blocks, 78 desks with 78 computers, 64 chairs (247, 35 and 22 before the
  third turn). Test: `level4_cubicles_are_panels_desks_and_chairs`.
  The render tool draws the panes as the game's models place them, their clear pixels seen through, and the
  pedestal's three pictures (test: `a_cubicles_panel_is_thin_and_ends_half_way_up`). Pictures:
  `walk-07-cubicle-field`, `walk-07b-a-cubicle`.
- The game's sight (the exit signs) counted the old pane over the wool as clear; the panel's upper block
  is clear over its rail too, which the code must count the same. The computer on the worktop, a box
  lower than a standing player's eyes, counts as clear as the chair does.

**The cubicles' third turn.** Every workstation of an office needs a desk and a computer, and rows that run
along walls or have a wall in them look wrong.

- **Off the columns.** The rows stood across the columns' lines (a column every 8 blocks each way), so a stub or a
  desk met a column. The spines are moved to Z 28, 44 and 60: each row, two blocks to either side of its spine, lies
  between two column lines with a free row of carpet on each side. Test: no column within three blocks of a spine
  over the field's length.
- **A desk in every bay**, and on its worktop's middle block a **computer**: a beige box monitor facing the chair's
  place, its back to the spine (palette, "a cubicle's computer"). Kane Parsons' office and the wiki's Level 4 are an
  ordinary office left as it was: every workstation has its desk and its machine, nobody at them.
- **A chair** at about four bays in five (64 of 78); the rest of the bays stand empty, as if the chair was taken.
- Pictures: `walk-07-cubicle-field`, `walk-07b-a-cubicle`, `top-cubicles` (the field from above, ceiling cut away).

**The things on the tables (third turn).** Some tables hold books and the like, some fruit (a watermelon
lying flat, eggs), shown with item displays. Seventeen displays on seven of the level's tables
(`build::level4::table_things`, `decor::level4`):

| Table | On it |
| --- | --- |
| canteen 1 | a whole watermelon lying on its side (a block display of `melon`, turned so its stripes run level) |
| canteen 2 | three eggs |
| canteen 3 | a stack of books and an oxblood book |
| canteen 6 | two apples and a slice of melon |
| canteen 8 | a notebook and two eggs |
| the copy room's table | a stack of books, a notebook, a teal book |
| the hall's long table | an oxblood book and a notebook, far apart |

Canteen tables 4, 5 and 7 stay bare. The eggs, apples and the slice are the game's own items lying flat; the books and
notebooks are Level 188's 3D models (`backrooms_demo:book_*`, `notebook`), which are kept. They are decorations only:
no task reads them, nobody can take them. Each is one display spawned once with its chunk for a player in Level 4 and
never touched again: few entities and no work per tick. The game spawns decorations only in the levels its code names;
Level 4 is one of them. Test: `level4_tables_hold_books_and_fruit` (each thing's foot on a table's top, books and
fruit both, the models the pack's).

**Vents (`vents.md`):** three are built. The dead lift: a duct of 9 blocks from the copy room's south
wall, `(634, 65, 100)`, into the car `[631, 108, 633, 109]` behind the shut doors, one light in its ceiling. The
long duct: 117 blocks on the upper floor from the corridor before the hall, `(701, 73, 161)`, to the skywalk lobby,
`(708, 73, 60)`, in a casing one block west of the hall's west wall, with twelve slits of iron bars in that wall
(Z 68 to 156, every 8). The camp: a duct of 7 blocks through a buttress `[663, 26, 669, 29]` on the glass room's
north wall, from the field `(663, 65, 28)` into the camp `(667, 65, 30)`; no light stands over the buttress.
They are entered by crawling.

## What is kept and what goes

- **Kept:** the level's box; the mind bar and its icons; juice and its rule; the three textures (one redrawn); the
  flicker on arrival; a lift (now the way in); cubicles, coolers and a copy room as things.
- **Goes:** all eleven rooms and fourteen corridors; the three power nodes, the exit wall, the escape corridor and
  the marble room; the atrium and its gallery; every barrel; bookshelves and cobwebs.
- **New:** the plan; two storeys; the painted windows; the camp and its notes; the exit that leaves; the stair; the
  hall, its table, its window and blinds; the skywalk.

## What differs per party

One world for all. By packets, per party: which sign is lit, the opened exit door, the blinds. Per player: his
juice stations, his mind. Parties do not see each other, as everywhere.

## Tests the build must pass

- Closed to the void: no opening in floor, walls or ceiling except the skywalk's mouth.
- From the lift, a walk on foot reaches every floor block of the lower floor outside the four dark lobbies and the
  stair; no sealed room.
- Every juice station has a free floor block in front of it that the walk reaches.
- Exactly four exit doors; each sign is in straight, unbroken sight from the ring end of its arm (at least 70
  blocks); no sign is in sight from the ring end of another arm.
- The upper floor is reached only by the stair; from the stair's foot a walk reaches the hall, both cords and the
  skywalk's mouth.
- Every floor block of the hall has unbroken sight of the window.
- Every window of the lower floor is the painted block.
- No two ceiling lights touch; the grid holds.
- Each of the camp's notes is the pinned sheet, open to the camp, and no other block is one.
- The cubicles: every panel two blocks of joined pane, the same joins in both, none alone; a desk in every bay, two
  worktops and a pedestal in a row with the spine's panel behind and a computer on a worktop facing away from the
  spine; every chair at a worktop, its back to the bay; no column within three blocks of a spine.
- Every thing on a table stands on a table's top; there are books and there is fruit.
- The hall's fittings stand only in its ceiling, over its floor with open room under them; with the blinds up
  nothing in the hall gives light.
- The same build twice gives the same blocks; a chunk built alone equals the same chunk of the whole.

## For the code

- The lift as the way in; the three notes; the camp's juice.
- The exit that leaves: the lit sign, sight, the open door, the lobby that leads to the stair.
- The hall: being seen, the cords, the blinds for 25 seconds.
- The stations: coolers and machines from the map's table; no barrels.
- The skywalk as the border between two stops, crossed on foot.
- The power nodes, the exit wall, the escape corridor and the marble room leave the game.

What the new tasks read, by name:

- the exit that leaves: `L4_EXITS` (each exit's `face`, `arm`, `door`, `lobby` and `ring_end()`),
  `L4_SIGN_Y`, `palette::EXIT_SIGN_DARK` and `EXIT_SIGN_LIT`, `palette::double_door(e.face, column, other)` (an exit's door is
  a double door, its leaves on the arm's side, hinged outside; `game.md`, "Doors"), `L4_STAIR_FOOT`;
- the window and its blinds: `L4_HALL_FLOOR`, `L4_WINDOW_X`, `L4_WINDOW_Z`, `L4_WINDOW_Y`,
  `palette::BLINDS`, `L4_CORDS`, `L4_CORD_Y`; and the hall's fittings `L4_HALL_LIGHTS` (local (x, z) at
  `L4_UPPER_CEILING_Y`; the world holds `palette::HALL_LIGHT_OFF`): while a party's blinds are down, send that
  party's players `L4_HALL_LIGHT_LIT` (`palette::PEARLESCENT_FROGLIGHT`, light 15) at each, and
  `HALL_LIGHT_OFF` again when the blinds rise;
- the juice, the notes, the arrival: `L4_STATIONS` (`L4Station::Cooler` / `Machine`), `L4_CAMP`,
  `L4_NOTES` (each is `palette::NOTE_WALL`, the pinned sheet), `L4_CASES`, `L4_LIFT`, `L4_LIFT_LOBBY`, `l4_lobby_lights()`, `L4_COPIERS`, `L4_HUMMING_COPIER`;
- the skywalk: `L4_SKYWALK_LOBBY_FLOOR`, `L4_MOUTH_X`, `L4_MOUTH_Z`, `L4_MOUTH_Y`, `L4_MOUTH_MID_Z`;
- the checkpoints: `L4_CHECKPOINTS`.
