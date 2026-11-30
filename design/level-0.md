# Level 0, the yellow rooms

Level 0's design is good as it stands, with a few small changes: this file describes it as it is in version 0.1.2 and
names those changes. Coordinates are world blocks; a box is `[x1, z1, x2, z2]`, both ends
inside.

The creature's own figure: `creature.md`.

The earlier version of Level 0 is the better one; it is mended, not added to. So the two rooms a later change
added on its own, the Arches and the Pillar Hall, are taken out again: the outskirts are the earlier plan, wall for
wall. What was added on purpose stays: the Manila Room and the one door, the compass, the vents. The pit room at the
end of the Dark stays too: it is the game's way on to the pool (`game.md`), in the dark, and no room of the yellow
level. The three textures are the earlier version's files, byte for byte; they were never changed.

A later redesign adds the survey's post, kit and locks to this level: `survey.md` is the newer word where it differs.

## Sources

- Wiki: [Level 0](https://backrooms-wiki.wikidot.com/level-0). An endless maze of rooms: yellow wallpaper, damp
  carpet, buzzing fluorescent light, a smell of mould. Its named kinds of place: arches (pale, calm, a place to
  rest), pillar rooms, holes (black pits in a grid), blackout zones (no light, ankle-deep fluid, walk towards the
  first light or the buzzing), red rooms (closed loops, a red shift, turn back). Its two effects: the layout shifts
  when nobody looks, and people who came in together cannot find each other, except in the Manila Room. Nothing is
  confirmed to live there; wanderers tell of dark figures.
- Kane Parsons: the yellow rooms of "Found Footage" (2022), "Informational Video", "Pitfalls", "Found Footage #2",
  "Static Dead End" and the film (2026)
  ([series](https://en.wikipedia.org/wiki/Backrooms_(web_series)),
  [the rooms](https://kane-pixels-backrooms.fandom.com/wiki/Common_Backrooms)). Yellow patterned wallpaper, brown
  carpet, a drop ceiling, loud lights, sickly colour. Rooms out of scale, furniture grown into walls, wallpaper
  warped. A survey in hazmat suits (Async). One thin black creature. In room 14D the carpet is cut by a grid of pits;
  whoever falls in comes out somewhere else. In "Found Footage #2" a hole leads on to a tiled pool.

| Where they disagree | The wiki | Kane Parsons | Level 0 follows |
| --- | --- | --- | --- |
| Companions | cannot find each other (except the Manila Room) | a survey team walks together | Kane Parsons: a party plays together. The wiki's effect lives on in the red light, where a player and his friends stop seeing each other |
| What lives there | nothing confirmed | the creature | Kane Parsons: the stalker |
| The pits | nobody survives a fall | a fall leads elsewhere | Kane Parsons: the pit is the way on |
| The way out | a wall that flickers | holes, pits, the gate of Async | Kane Parsons, and a hole high in a wall |
| Hunger | the usual death | not shown | no hunger here |
| Objects | none | furniture sunk into walls, out of scale | Kane Parsons |

## The place

- **Heights.** Carpet at Y 64; walls Y 65 to 71 (seven blocks of air); ceiling at Y 72. Kane Parsons' rooms are of
  ordinary height; the seven blocks stay as they are built, and the height is what
  makes the giants and the hole high in the wall possible.
- **The core** `[0, 0, 175, 175]`: the first rooms, one open floor broken by long partitions (38), short fins (21),
  2 x 2 columns (14) and ribs; a ceiling light every 10 blocks. The party lands at (80, 65, 19) in a cleared room of
  24 x 18.
- **The outskirts** `[-210, -112, 175, 273]` around the core on three sides. Staggered 24-block square areas
  place two parallel partitions of 13 to 21 blocks, a perpendicular fin of 14 to 20 blocks and an occasional
  2 x 2 column. The partitions start at opposite ends of their area, and the seed turns the arrangement from
  one area to the next. Open floor at the edges joins neighbouring areas, and clear space around the fixed
  places gives access to their doors. In lots reserved for swallowed-object rows, two 20-block partitions sit
  along the edges or the old approach to a boundary wall stays in place for an existing row. The 7-block grid
  locates the fixed rooms and 18 core doorways. Lights hang on their 10-block grid, including the dead spots.
  Every block is a function of its position and one seed.

  | Measure | Core | Outskirts before the correction | Outskirts now |
  | --- | ---: | ---: | ---: |
  | Wall blocks per 100 floor blocks | 8.31 | 7.41 | 8.72 |
  | Mean straight wall run (blocks) | 9.24 | 2.57 | 8.76 |
  | Median longest axis sight line (blocks) | 25 | 79 | 28 |

  The count uses interior blocks outside the fixed rooms' boxes. A straight run is measured along its length.
  Sight lines take the longest of the four cardinal directions at a fixed sample of floor points.
- **The fixed rooms** (each owns its box in the grid):

| Room | Box | What it is |
| --- | --- | --- |
| seven halls, 28 x 28 | `[-126,140,-98,168]`, `[105,217,133,245]`, `[-196,0,-168,28]`, `[-63,-105,-35,-77]`, `[21,238,49,266]`, `[-133,210,-105,238]`, `[126,-84,154,-56]` | landmarks: a heap of furniture, a row of armchairs stepping into a wall, giant chairs and a giant table |
| the Manila Room | room `[153,251,162,260]` in the box `[147,245,168,266]` | 8 x 8, floorboards, manila paper, a door in each wall, a table with two chairs; the hum fades, a piano plays, the paper turns manila on the way to it |
| the Blackout Zone | `[-89,93,-65,117]` | 25 x 25 without light, the floor one lower under still water. A place, not a task |
| the dead surveyor's room | `[-182,-84,-168,-77]` | 13 x 6 behind the one locked door (at (-178, -77)); the dead man in a hazmat suit, a radio crackling |
| the hole | wall `[168,20,174,28]`, the hole 2 x 2 at Y 68 to 69 | the way out, high in a thick wall, a line of writing under it |

- **Things the place swallowed:** office chairs, desks, lamps, cabinets sunk into walls and floors, a little
  tilted; rows stepping into a wall; giants three to four times too big; heaps. Vanilla blocks and items shown as
  display entities, the same for everyone.
- **The rows**: one object and three or four copies of it, standing on the
  floor along a wall.
  - All of them are the same size and turned the same way, square to the wall, with no tilt.
  - The first stands clear of the wall. Each next one, a step to the right or the left along it, is deeper in the
    wall. The last is in it up to 0.8 of a block, so it is mostly gone and never comes out on the other side.
  - Side by side, a sixth of a block apart, they never touch each other.
  - Their kinds are the single things that stand on a floor against a wall: anvils, armchairs, chairs, sofas,
    crafting tables, furnaces, barrels, shelves, TVs, desks, doors and the others. Thin and tiny things are left out:
    a sign, a lantern, a pot.
  - A thing deeper than it is wide (a long anvil) is turned to lie along the wall, the same for every copy, so its
    last copy sinks as far as the others'.
  - Where: about one lot in six (a lot is 24 x 24 blocks) has a row instead of a single, so a player meets one every
    few rooms: 25 in the lots, of 15 kinds, and 5 in the halls. A hall with a row has one along its north wall.

  ![A row of armchairs](pictures/level-0/row-armchairs.png)
  ![A row of long anvils](pictures/level-0/row-anvils.png)

  The pictures are sketches drawn from the props and the level's walls (each display a box of its block's colour,
  an anvil as its box); they are not screenshots of the game.

## What a party does

The boss bar counts "events found", of 3, for the whole party.

1. **The Manila Room** (the key). Far out in the south-east. The party notices it before it sees it: the hum fades,
   a quiet piano plays, the wallpaper turns manila ("Light, sound, air": the quiet). On the table lies the dead surveyor's paper, and under the
   paper his key. A right click on the table lifts the paper: the key is the party's at once, with a juice for
   each member; a click after that reads the paper. The key is an item in each member's hands,
   the Old Key: every member in Level 0 gets one when it is found, a late member when he clicks
   the table. It cannot be dropped, and it leaves Level 0 with him.

   **The Manila Room's table** (the old table looked glitched, and no barrel belongs under it). The
   wiki's room has "an octagonal table". Ours, drawn by displays over two by two invisible blocks:
   - **The top** is a regular octagon, 1.9 wide and a tenth of a block thick, of bare dark oak: four strips, each
     as wide as one side of the octagon and as long as the whole top, laid across each other at 0, 90, 45 and 135
     degrees. Together they are the octagon exactly, with eight straight sides. Each strip is one piece of wood
     with its grain along its length, so the top reads as four boards let into each other. Each lies a
     millimetre and a half lower than the one before, so no two faces share a plane (a client flickers between
     two that do).
   - **Four legs**, thin posts of dark oak under the middles of the table's four blocks. Nothing else stands
     under the top: no cupboard, no barrel (the wiki's "cupboards under the table" are left out).
   - **The paper** lies on the top, north-east, resting on the wood.
   - Before: the top was five boards of planks in a stepped cross, whose plank lines met at odd widths; three
     legs; a small barrel pushed under the fourth corner; the paper sunk a little into the top. None of that is
     there any more.
   - A world that already has the old table keeps it: a decoration is saved with its chunk and the Creator Kit
     has no way to replace one. The new table stands in a world made with this version.
2. **The door.** One door, one lock, in plain sight in the far north-west; a radio crackles behind it. Without
   the key: "It's locked." With the key it opens for the party, and every member's Old Key is gone: it stays in the
   lock.
3. **The dead surveyor.** One right click on his head, torso, arms or legs gives every member playing in Level 0
   a wind charge in the same interaction. His whole lying figure is covered by invisible Interaction entities.
   A wind charge item display rests against his right glove and follows the figure's pose and yaw. When a party
   takes it, its members see an empty hand and other parties still see the charge. The body and hand prop go
   together when the script unloads.

   Before a later fix, the sleeping figure offered only a small vanilla target at its origin. Misses could reach
   a few carpet blocks that counted as the body (`places::event_at`). The grant ran inside the click handler.
   `flow::click_node` only visited the party if the clicker newly activated the node. A member who had already
   completed Level 0 could therefore click without handing the charge to teammates still waiting for it.

   The pickup is told by one line in chat and nothing else (the game is going for a tense experience, so no
   finishing sound and no title): "The dead man is holding a Wind Charge. It might be of use to us." No sound, no
   title, no toast, no second line; the bar counts 3 of 3. Where the hole is, the level itself says: the compass beyond
   100 blocks, the writing under the hole.
4. **The hole.** Under the hole in the wall, the wind charge throws a player up into it, whichever way he looks. The
   tunnel behind it leads into the Dark.

The Manila Room stays; the camcorder task goes, because it is hard, most of all for a party. Until then the door was
hidden as plain wall and shown only through a camcorder found in the Blackout Zone. Now the Blackout Zone is only a
place: dark, flooded, silent, the wiki's unlit zone, with nothing in it. No second task took its place.

### The compass

A player who is more than 100 blocks away from the thing the party must get next finds a
compass in his inventory; its needle points to that thing's place, and holds still on it, in his hand or in his
inventory. Closer than 80 blocks the compass is gone; between 80 and 100 nothing changes. It is his own: a friend who
is near has none.

| The party's step | The needle points to | From the landing place |
| --- | --- | --- |
| before the key | the Manila Room's table | 248 blocks |
| after the key | the dead surveyor (the locked door is three blocks before him) | 470 blocks from the Manila Room |
| after the wind charge | the hole in the wall | 363 blocks from the door |

So a player carries it from his first second in the level and again after each step, and walks the last 80 blocks
of each without it: there the place itself leads him (the hum fading and the piano for the Manila Room, the radio
behind the door, the writing under the hole). Distance is flat, X and Z. No compass in the Dark.

## The Dark (today's Echo Maze)

`[192, 80, 239, 127]`, 48 x 48: a part of Level 0 where no light works; 15 x 15 cells on a grid of 3, exactly one way
between any two cells. Its last three cells each way are the pit room (see "Changes"); with that room taken as one
place there is still exactly one way between any two places. The wiki's advice for such a place is to walk towards a sound or the first light. A party
walks by ear, and after a light that keeps ahead.

**The guiding light**. The light is ahead of a player and shows the way to go; on a wrong turn it leads
him back. Before, each member left a faint trail of sparks behind him. Now nothing marks where he was, and one thing
shows where to go:

- Ten blocks ahead of each member, on the one way from where he stands to the pit room, the corridor is lit: a
  soft pool of light with nothing in it, as if a door stood open round the next bend. It is brightest where it
  stands and falls off block by block, so where he stands the floor is barely lit: he walks at the dark edge of a
  glow he never reaches. As he walks on, it moves on.
- If he turns into a wrong passage, the way to the pit room leads back through where he came from. The corridor
  before him is black, and the glow is behind him, down the right passage. Nothing says so; he sees it when he
  turns round.
- Near the pit room it waits in the room's doorway and then goes: the room has the Dark's one working lamp.
- A party sees each member's light, so friends who split see each other's way.
- How it is made: an invisible light block (vanilla's `light`, level 11) shown through the fake-block layer, per
  party; a client lights the corridor from it as it darkens Level 0 from the blackout's unlit lamps. One block
  change takes it away where it stood and one puts it a block further, a few times a second while he walks,
  nothing while he stands. No particle, no entity, no sound, no word on the screen.
- Why light and nothing else: players walk towards light without being told to. Valve built
  Left 4 Dead's levels on it ("lighting and textural cues are really important to us to be able to guide the
  player through a level", Kim Swift; their playtests found players drifting to the bright places; Valve
  Developer Community, "Left 4 Dead Design Theory"), and the wiki's own advice for Level 0's dark is to walk
  towards the first light. Minecraft Wiki, "Light (block)": an invisible block that gives light, the map makers'
  tool for light without a lamp.

## Light, sound, air

- Light: one ceiling light per 10 blocks, never bright; one in eight dead in the outskirts. Lights out, per party:
  every 2 to 3 minutes the nearest lights flicker and go dark for 20 seconds. A light is heard where it hangs:
  a lamp's own click at the light nearest to the player as the lights go and as they come back, a little lower when
  the whole floor goes dark. No beacon's sound.
- Sound: the pack's Level 0 loop (the hum); in the walls, rarely, far knocks and steps. The Manila Room's piano. The
  radio behind the locked door. The hum is
  heard in two ways:
  - **The hum, the bed.** Everywhere in the level but the Manila Room's quiet, the hum of the fluorescent lights is
    the same wherever a player walks and turns: a loop with the same sound in both channels, which a
    client plays as it is, never placed in the world. It starts as he arrives (over half a second), plays again on
    the very tick its 28.3 seconds have passed with no gap (each file ends with its own first half-second fading
    out, under the next play's fade-in), and stops when he leaves the level. Played at 0.71, to be as loud as
    the old loop was where he stood (not yet checked by ear).
  - **The quiet, a place of its own.** The wiki's Manila Room is found as the "humming fades". Within 30 blocks of
    the room's middle (`manila::HUM_FADE`) the lights do not hum: what a player still hears is the halls he came
    from. So as he crosses into the quiet the bed stops, once, and the same hum plays in one channel at the point of
    the quiet's edge where he crossed (`manila::hum_from`, `ambience::LEVEL0_EDGE`): full there, as loud as the bed
    was, and his client fades it by itself as he walks on, to nothing 16 blocks in (`manila::EDGE_REACH`): the room,
    its walls and most of its corridor are silent but for the piano. Turning, he hears the hum behind him, from the
    way he came. Walking back out it grows again; two blocks past the edge (`manila::QUIET_LEAVE`) the bed is back.
    If he walks round inside the quiet, out of the edge's reach, the hum is heard from the edge nearest him
    instead: the halls beside him.
  - Why it rose and fell before: the old loop was a sound in one channel started where the player stood, carrying 56
    blocks. A client places such a sound in the world, so it sank as he walked away from that spot, came from
    behind him as he turned, and jumped back to full when it started again 28.3 seconds later; near the Manila
    Room it was stopped and started again at three volumes, heard as three steps.
  - A client without the pack hears vanilla's cave sound in its place each 28.3 seconds, as before: at the player,
    and in the quiet at its edge.
- The red zones: each party has three patches of the floor plan marked by redstone
  lamps. The carpet, walls and ceiling are Level 0's own. The patches stand on ordinary lights with open floor under
  them, away from the fixed rooms and the landing (45 blocks), at least 70 blocks from each other, and move to another
  light every 5 to 9 minutes, but only while nobody of the party is within 64 blocks of the place they leave or the place
  they go to. By packets, per party, as the blackout is: the world never changes. A red patch goes dark with the rest
  in a blackout and its lamps come back on with the rest.
  - **Its lamps.** The ceiling lights within 22 blocks of the centre are lit redstone lamps, the blackout's lamp
    switched on, sent as packets: it is redstone light that only packets show. From
    far off a patch is a field of orange-red lamps among the yellow ones.
  - **The red is a screen tint.** One colour over the player's whole view, drawn by the platform for Java and Bedrock
    alike (`Player::set_screen_tint`): colour `FF0000`, one call per change of step, only to the player it changes.
    The pack carries no shader, and the game uses no Night Vision, boss-bar flag, title, sound or status icon.
  - **Depth steps.** At the 22-block edge the view is clear. The walk along the line from the edge towards the
    existing 5 by 5 middle is six equal parts, and each part is one tenth of strength more: 0.1, 0.2, 0.3, 0.4, 0.5,
    and 0.6 in the middle (a Java client draws the strength in tenths). The tint moves one step per change and never
    jumps, also for a player who is put deep into a patch at once.
  - **How red at the most.** 0.6 of the colour: deep red all over, with the room still seen through it. At 1 the
    screen would be one flat colour and a locked player could not find the way out.
  - **Walking back.** Before the middle, a retreat takes one step off every half-second towards the strength for the
    new depth. Once outside, a tint from just short of the middle is gone in two and a half seconds.
  - **The middle.** Reaching the centre locks the tint at 0.6, and the player and all other players stop seeing each
    other both ways. Walking out keeps it. Death or leaving Level 0 takes it off at once, and the next join starts
    clear.
  - **Without tints.** A client whose Strawberry pack does not draw tints (switched off, or an older one) sees no red;
    the lock on who sees whom holds all the same.

## What hunts

The stalker. One per player with an open Level 0 task, visible to his party.
The Level 0 arrival starts the encounter at (68.5, 65, 20.5), at the west edge of the landing room.

- **It roams** to a random walking target 12 to 32 blocks from its owner. Arrival at the target, getting stuck, or
  spending 10 to 20 seconds on a route prompts a new target. When left far behind it continues on foot.
- **It notices him** within 20 blocks with a clear line of sight. It waits out a lights out, a duct, the Manila
  Room, its initial 31 to 64 seconds of calm, and 15 to 30 seconds after losing him.
- **It chases him** for up to 8 to 15 seconds. His movement speed is multiplied by 1.20 while chased, with no HUD
  icon or particles. A vanilla sprint at about 5.61 blocks per second becomes about 6.73 on level ground. The
  Creaking's pressure sounds and particles at its own position still play.
- **It catches him** within 2.35 blocks with an open line. A catch kills.
- **It loses him** after more than 2.5 continuous seconds without sight, when he goes beyond 32 blocks, at a lights
  out, in a duct, at the Manila Room, or when its chase time expires. Sight is sampled every two ticks. A clear
  line resets the timer. It resumes roaming where the chase ended.
- **Watched, it keeps moving**. The chase factor went from 1.377 to 1.17045 (× 0.85).

| Level 0 Creaking movement | Before | After |
| --- | ---: | ---: |
| Chase navigation, near, middle, far | 1.12914 / 1.54224 / 1.85895 | 0.959769 / 1.310904 / 1.5801075 |
| Roam navigation | 0.677484 | 0.5758614 |
| Watched chase, blocks per two ticks, straight / around a corner | 0.35802 / 0.196911 | 0.304317 / 0.16737435 |
| Watched roam, blocks per two ticks, straight / around a corner | 0.214812 / 0.1181466 | 0.1825902 / 0.10042461 |

Its fastest watched step covers about 3.04 blocks per second at 20 ticks per second. The navigation rows are SDK
arguments.
Its safe ground is in Level 0, so it stays out of the Dark.

- **The Manila Room is its refuge**: it never enters the room. The decision and its reasons:
  - *The canon.* The wiki's [Manila Room](https://backrooms-wiki.wikidot.com/manila-room) is rated "no hostile
    entities"; it is where wanderers meet and rest, and its piano soothes them. The sources of Kane Parsons'
    series named above have no Manila Room (his whole series: not verified), so the wiki's reading stands. The
    room's quiet (the hum stops, only the piano is left) already tells the player he has come
    somewhere else.
  - *Play.* The key lies there, so the room is the end of a run for it: a chase that reaches a door is lost at the
    door, a finish line the player can see. It does not make the level safe to wait out: the task stays open after
    the key (the door, the dead man, the hole), and the stalker never goes away while it is open: it roams 12
    to 32 blocks from him, outside, the whole time he stays, and is there when he comes out. For a party it is the
    same per player: each one's own stalker waits outside for him.
  - *What it means.* The room and its wall line with the four doors (`manila::ROOM`, `stalker::in_refuge`) are not
    safe ground for it: no first spot, roam target, relocation or step lies there; the corridor round the room is
    open to it. Its paths do not go through open doors (the room's four are the level's only open ones). A chase
    ends the moment he (or it) stands in the room or a door, as at a duct, and it does not notice him there; its
    own hit never lands into the room. It roams again from where it stands. One found standing in the room is
    returned to its fixed north approach when nobody of the party can see either point.

## The way in and the way out

- In: the noclip from the lobby (`game.md`): a drop of three blocks into the first room, a second of dark, the
  lights flicker on.
- Out: the hole → its tunnel → the Dark → a pit. The fall ends in Level 37's first pool.

## Palette

| Role | Block | The pack |
| --- | --- | --- |
| carpet | `yellow_concrete` | `broomsl0_floor` |
| wallpaper | `yellow_terracotta` | `broomsl0_wall` |
| ceiling | `yellow_wool` | `broomsl0_ceiling` |
| light | `ochre_froglight` | vanilla |
| manila paper | `birch_planks` | `broomsl0_manila` |
| red zone lamp (a ceiling light inside a patch, shown by packets) | `redstone_lamp`, lit | vanilla |
| the door | `iron_door`, looking north: its leaf is at the block's south edge, outside the room, where the party stands (`game.md`, "Doors") | `iron_door_top`, `iron_door_bottom` |
| **new: the pit's dark** | `black_wool` (`black_concrete` is kept for Level 188's painted sky) | vanilla |

The three textures are the original game's own files. They stay.

## Changes

Kept: everything above that is not marked new. The earlier points for Level 0 are already in 0.1.2: no
hunger; the Manila Room in place of the breaker room and the running key; one door and one lock; the compass gone (it
comes back in another form, "The compass" above); death ends the red state; red players hidden both ways.

1. **The pit room, the end of the Dark.** Before, the Dark ended at a lever. Now its last three cells each way, in
   the south-east corner, are one room: `[228, 116, 239, 127]` with its walls (the east and south ones are the Dark's
   outer wall), 10 x 10 inside (X 229..238, Z 117..126). Nine pits, 2 x 2 each, in a 3 x 3 grid with one block of
   carpet between them and round them: their north-west columns are X 230, 233, 236 by Z 118, 121, 124. A pit's side
   is carpet for one block, then black. The Dark's only working light, a lamp of 2 x 2 blocks, is in the ceiling over
   the middle pit. Water drips somewhere below. Jumping into any pit is the way on. The sound a party follows through
   the Dark becomes the dripping, not a chime. This is Kane Parsons' room of pits and the wiki's "holes", and it
   joins Level 0 to the pool the way "Found Footage #2" does.
   - **A pit is 40 deep and closed below** (black bottom at Y 24), not open to the void as first written. The world's
     time is noon: under an open pit the sky's light would come up its walls and the sky's colour would show at its
     bottom. Closed in black, a pit is black a few blocks down and nobody ever sees or reaches its bottom: a fall is
     caught at Y 40, sixteen blocks above it. The Dark's part of the build therefore reaches down to Y 24.
   - **The maze round it.** The room has as many doorways as the maze outside it has parts once the nine cells are
     taken out (each part keeps one of its passages into the room, the others are walled up), so the one-way rule
     holds.
2. **The Arches** and 3. **the Pillar Hall** were built earlier (two fixed rooms of 28 x 28 in the outskirts, at
   `[-161, 49, -133, 77]` and `[70, -105, 98, -77]`: pale walls with nine archways; 36 pillars on a grid of 4) and are
   taken out again: the Arches' pale wall was a vanilla block among the level's own textures, and the level
   without them was the better one. Their two boxes are the outskirts'
   own plan again.

A later change matches the scale of the core with staggered partitions in the outskirts. The fixed rooms, the
Manila wallpaper gradient and the Blackout Zone keep their blocks. The lights, swallowed-object rules, vents
and hole keep their existing builders.

Pictures of what is built, made from the build's own blocks (`src/build/pictures.rs`), are in
`design/pictures/level-0/`: top views of the level and of the pit room, where a walk reaches, and views at a
player's eye. Props are not in them. The whole plan is `top-level-0.png`. The outskirts views are
`top-outskirts-west.png`,
`top-outskirts-north.png`, `top-outskirts-south.png` and `walk-outskirts-long-look.png`. The walking view uses
feet at (-144.5, 65, -66.5), yaw 135°, pitch 2°. `design/pictures/before-and-after/`
holds the earlier version, the level before the mending and the level after it from the same places
(`src/build/pictures_before_after.rs`).

**Vents (`vents.md`):** two are built. The partition: the partition south of the landing room is 5 thick
at its east end, `[92, 26, 108, 30]`, and a duct of 17 blocks goes through it, mouths `(94, 65, 26)` and
`(106, 65, 30)`. The room with no door: a room of 5 x 5, `[31, 125, 35, 129]`, inside a block of wall
`[26, 123, 35, 130]`, one chair turned to the wall, lit by the level's own light at `(35, 125)`; its duct of 8
blocks begins at `(26, 65, 125)`. No light is added and no prop sinks within 2 blocks of either. They are
entered by crawling.

## What differs per party

Packets only, as today: lights out, the open door, the red light and who sees whom, the stalker, the guiding light in the
Dark. The world is the same for everyone and never changes.

## Tests the build must pass

- The outskirts' wall density, mean straight wall run and median longest axis sight line are within 20 % of
  the core. The measure leaves out the outer shell and the fixed rooms' boxes, including the Blackout Zone and hole.
- The pit room: nine pits of 2 x 2, each open from the carpet down to one block above its bottom and closed in by
  black on every side; the room is reached from the Dark's entry; no walk leaves the Dark; the lamp is the Dark's
  only light.
- Every block is still a function of its position (two builds are equal; a chunk built alone equals the same chunk
  of the whole).

## For the code

- The Dark ends at the pit: falling into a pit moves the party's member to Level 37; the sound to follow is dripping
  water; no lever.
- (The Arches' calm place goes with the Arches.)
- The landing: three blocks of fall, one second of dark, the first room's lights flicker on.
- The compass: given above 100 blocks from the next thing, taken under 80, per player.
- The camcorder task leaves the game: no camcorder, no hidden door; the door needs the key only; the bar
  counts three events.
