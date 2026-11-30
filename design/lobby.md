# The lobby

> The lobby script (`backrooms-lobby/`) is not part of this repository, and neither are its windows (`ui/lobby/`,
> `ui/sketch-friends-page.cjs`). What this page says of them describes the lobby of our own server.

Round one set the lobby's new design. The lobby looked good but felt very empty past a point. A click on the guide
opens the window the L key opens, as an inventory window; the guide wears the skin of the player looking at him. Six
platforms to start a game were too few: the number was to be 24, set out in an even order, neither everywhere nor close
together, on the left and right and walled off, in a lobby about 30 % smaller. The middle stays an empty aisle and the
sides are filled. The figure behind no longer stands on a 3 x 3 pad: it floats, about three times as far away.

Round two, after playing in that lobby: the platforms on the right and left with an empty middle are good, but there is
one platform a row, one row on the left and one on the right, not so wide, with no space wasted beside them and
especially behind them. The number of platforms is whatever looks right, and every platform is 3 x 3, the four-player
one too.

The lobby is the entrance of the Backrooms. What stays: the black floor, Level 0's wallpaper,
ceiling and lights, the title, the still figure in the dark night, the platforms left and right of an empty middle.
What round one changed:
- the platforms, in Level 0 rooms on both sides;
- the middle, a hall left empty;
- the ceiling, closed over all of it, so the night shows only behind the spawn;
- the watcher, now floating and farther out.

What round two changes:
- one row of rooms a side and one platform a room, where a room held two;
- every platform 3 x 3, the one for four players too;
- no empty floor beside or behind a platform: a room is the platform and the one block around it;
- so the lobby is 30 x 42 blocks, where it was 54 x 54.

The whole lobby is one file, `backrooms-lobby/configs/backrooms-demo.toml`, made of:
- the market lobby script's fills, platforms, texts and NPCs;
- `npc-lite` for the NPCs;
- `holograms` for the texts.

## The survey's walls

The lobby gains the story wall and the trophy wall of `survey.md`, "The lobby". Nothing that stood here moves.

## The place

![From the spawn](pictures/lobby/spawn.png)

- **The floor:** 30 x 42 blocks, `x -15..14`, `z -27..14`. It is black concrete at Y 64, a void world at midnight,
  with barrier walls and a barrier ceiling at Y 96.
- **The ceiling:** Level 0's, `yellow_wool` at Y 72, seven blocks over the floor as in Level 0, over the whole lobby,
  the hall included. It is closed.
  - Neither the sky nor anything outside shows above the walls.
  - The only opening is the hall's north end behind the spawn, 16 blocks wide and 7 high. Through it the night and the
    watcher are seen.
- **The hall:** `x -8..7`, 16 blocks wide, the whole length. It is as wide as it was: the empty middle works.
  - Nothing stands in it. The only things in it are the guide, the hint, the title and the wall at its south end.
  - One light hangs over its middle (x 0) in each row of rooms (z -21, -15, -9, -3, 3, 9), as in the rooms.
  - The players appear at its north end, at (0.5, 65, -22.5), looking south down it. The spawn, the guide, the hint
    and the watcher are where they were.
- **The rooms:** one row left and one row right of the hall, `x -15..-9` and `x 8..14`. They are Level 0's rooms,
  built from Backrooms Demo's own Level 0 blocks, which the pack the lobby loads retextures as in the game:
  - the wallpaper is `yellow_terracotta`;
  - the ceiling is the lobby's (above);
  - one light (`ochre_froglight`) hangs in each room's ceiling, over its platform.
- **The layout of the rooms:**
  - Six rooms a side, each 5 blocks wide (z) and 5 deep (x) inside.
  - Walls between them at z -18, -12, -6, 0 and 6. The rows' ends north of z -23 and south of z 11 are solid.
  - The outer wall of a side stands right behind its rooms, at `x -15` and `x 14`.
  - A header two blocks deep hangs over the rooms' openings to the hall, so each opening reads as a room and not as a
    gap.
- **The south end:** the hall is closed there by Level 0's wall, under the title.

![From above, the ceiling taken off](pictures/lobby/above.png)

The pictures are sketches drawn from the config (voxels, Minecraft-like block and sky
light, texts as glyphs; the plan shows what stands at a player's height). They are not screenshots of the game, and
this layout was not seen in a client.

## The 12 platforms

Every room holds one platform, 3 x 3, in its middle: `x -13..-11` on the west side, `x 10..12` on the east.

| Rooms from the spawn, each side | For | Platforms | Ids |
| --- | --- | --- | --- |
| 1 and 2 | one player | 4 | `solo-w1`, `solo-w2`, `solo-e1`, `solo-e2` |
| 3 and 4 | two players | 4 | `duo-w3`, `duo-w4`, `duo-e3`, `duo-e4` |
| 5 and 6 | four players | 4 | `quad-w5`, `quad-w6`, `quad-e5`, `quad-e6` |

The id is the size, the side (`w`, `e`) and the room's number from the spawn. The rooms nearest the spawn are the
ones most players take.

**How many: 12, and the layout as it is.** The number is whatever looks right. The layout was looked at
again for it (second pass) from a player's place, the spawn and the hall in front of the rooms, in sketches drawn from
the config (below). It does what round two asks:
- One row a side: from the spawn the rooms' walls stand in one even line down each side of the hall, every opening
  the same width, one platform behind each.
- Narrow: a room is the platform and its one block, the wall right beside it and right behind it. Nothing is wider
  than the lobby script lets it be (below).
- No gaps: between two platforms of a row there is the ring, one wall, the ring; the row's two ends are solid wall.
- The middle stays empty, as before.

So nothing in the layout changes, and six rooms a side is the number that looks right:
- **Six a side gives every size its pair on both sides,** the same two rooms left and right: one player nearest the
  spawn, then two, then four. Four, five, seven or eight a side would leave the three sizes unequal on a side; nine
  is the next number that keeps them equal.
- **More rooms make the hall longer, not the rooms tighter.** Each pair of rooms adds 12 blocks to the hall's length.
  Nine a side (18 platforms) makes the lobby 60 long and twelve a side (24) 78 long, both longer than round one's
  lobby of 54 x 54 that round two asked to narrow. The title (scale 9, the
  largest that fits the hall's width) would stand 53 or 71 blocks from the spawn instead of 35, and the far rooms
  would be a long walk from the spawn.
- At 42 long the hall ends at the title with the last pair of rooms just before it: the end of the lobby reads as a
  place, not as empty floor.

![Halfway down the hall, facing the east row](pictures/lobby/row.png)

**How tight.** A room is as small as the lobby script lets it be:
- The script keeps one block clear around a platform on every side. Its barriers go up there when a player steps on,
  and a wall standing in that block would vanish for him behind them.
- So a 3 x 3 platform needs 5 x 5 of floor. The room is exactly that: the walls and the outer wall stand right at the
  ring, and the ring's fourth side is the opening to the hall.
- Two platforms of a row are 3 blocks apart: a block of ring, the wall, a block of ring. In round one's lobby they were
  5 to 7 apart with a second platform 6 blocks behind.

Everything else of a platform is as before: the sea lantern floor, the red floor for its members, the count, the
host. Four players stand on 9 blocks.
- **The seats' text** above it faces the hall (`hologram_yaw -90` on the west side, `90` on the east).
- **Its exit** is the hall in front of its room, facing the platform, so "Right click to exit" lies upright for a
  player who walked on.

From the hall in front of a room its text is read under the header. No wall stands on the line from the hall or from
an exit to any text. This was checked for all 12 with a sight-line script, and the lobby script's test
does the same.

![From the hall into a room](pictures/lobby/room.png)

## The texts

- **The title** "BACKROOMS" (`&e&l`, scale 9, the largest that fits the hall) is centred across the hall's south wall,
  facing the spawn 35 blocks away.
- **The hint** "Step on a platform: 1, 2 or 4 players" (in four languages, scale 1.2) floats in the hall ten blocks in
  front of the spawn, above eye height.

## The guide

He stands at (3.5, 65, -19.5), by the spawn on the hall's east side, facing it.
- **A right click opens the lobby's notebook:** the same window as L and `/notebook`
  (`ui/lobby/screens/notebook.json`), which holds Join a friend, Continue and the record. It replaces his chat lines.
- **He wears the skin of the player looking at him**, so each viewer sees himself.

Both are features of the market plugins.
- **The click:** npc-lite's action `{"on": "right", "ui": "notebook"}` (`/npc action <npc> add right ui notebook`)
  asks `user_interface` to open its file `notebook` exactly as `/notebook` does, buttons included. That works for the
  lobby's notebook because it has `open_command` and `open_key`.
- **The skin:** `"skin": "viewer"` (`/npc skin <npc> viewer`). He stays one NPC and each player sees him in his own
  skin. He gets no `texture`, since a pack texture is drawn over any skin.

The lobby's config gives him `skin = "viewer"` and `ui = "notebook"`; the lobby script passes them to npc-lite.

A player new to the game is also shown the way to a platform by arrows on the floor: "The way to a platform", below.

## The way to a platform

From the row "guide arrows on the ground for one player" (`platform-features.md`).

A new player appears at the hall's north end looking south. The nearest platforms are not in front of them: rooms 1
open to the hall on the left and the right of the spawn, 12 blocks to each side. The arrows turn them toward one.

**The tool** is the market script `minimap` (playstrawberry/minimap), through its public call only (its README,
"Arrows on the ground"): `guide<TAB><uuid><TAB><world><TAB><x><TAB><z>` in a `minimap/1` message lays up to ten flat
orange arrows on the ground for that one player, every 2.5 blocks along a straight line to the place. They lie still
while the player walks along the line; when the place changes they glide to the new line over 6 ticks. The minimap
takes them away by itself when the player comes within 3 blocks of the place; `guide<TAB><uuid><TAB>-` takes them
away at once. The line is straight, so a way around a wall is sent one leg at a time.

**Who sees them.** A player whose record holds no game yet (the notebook's record, read from the game's player data
as the sidebar reads it), on every visit to the lobby until they first stand on a platform in that visit. Not only
the very first join: a player who looked round and left before playing still does not know the way the next time.
A player who has played a game never sees them. A player whose player data is unavailable is guided too, played or
not; only while their record is still loading are there no arrows.

**Where they lead: the nearest free platform for one player.** One player's platforms are the rooms nearest the
spawn, the ones most players take ("The 12 platforms"), and one player is always enough to start one. In this order,
the first one on which nobody stands:

| Order | Platform | Leg 1: its exit, in the hall | Leg 2: its middle |
| --- | --- | --- | --- |
| 1 | `solo-w1` | (-7.5, -20.5) | (-11.5, -20.5) |
| 2 | `solo-e1` | (7.5, -20.5) | (11.5, -20.5) |
| 3 | `solo-w2` | (-7.5, -14.5) | (-11.5, -14.5) |
| 4 | `solo-e2` | (7.5, -14.5) | (11.5, -14.5) |

- **West first.** Both rooms 1 are 12 blocks from the spawn. The guide stands three blocks east of the spawn and
  three in front of it; the line to `solo-e1`'s exit would pass two blocks from his feet. Leading west keeps the
  arrows and the guide apart, so the first look sees one thing, not two.
- **Two legs, always.** Leg 1 ends at the platform's exit, the hall's edge in front of its room; nothing stands in
  the hall, so that line is clear from anywhere in it. Leg 2 runs straight into the room, square to its opening, so
  it never crosses a room's wall. A straight line from the spawn to a room 2's middle would cut the end of the wall
  at z -18 (east) or pass it by a quarter of a block (west).
- **The switch.** Leg 2 is sent when the player comes within 4 blocks of leg 1's end: one block before the minimap
  would end leg 1 (3 blocks), so the floor is never empty between the legs.
- **From where the player stands.** Inside the target's own room: leg 2 at once. Inside another room: first that
  room's own exit, then leg 1. The lobby script reads where the player stands; the minimap only draws.
- **When the target is taken** before the player gets there, the next free one in the order is sent, and the arrows
  glide to it. When all four are taken, the arrows go away until one is free again; the hint and the open rooms stay.
- The arrows lead to one player's platform only. A party that came together reads the hint ("1, 2 or 4 players")
  and picks its own size; the arrows never send anyone to a platform that holds strangers.

**When they stop.**
- The player stands on any platform, of any size: the arrows go away (`guide <uuid> -`), and none again in that visit.
- The player comes within 3 blocks of leg 2's end, the platform's middle: the minimap ends them. The guide is over for
  that visit; the platform is one step away.
- The player leaves the lobby world or the server: `guide <uuid> -`. A player who left takes no place among the 64
  that the minimap can guide at once.

**How they look next to the rest.** The minimap's own orange arrows, flat on the black floor, with nothing added: no
text, no sound, no light, no particles.
- Nothing else in the lobby is orange. It does not read as the yellow of the wallpaper, the ceiling and
  the title, the white of the platforms' lit floor or the red floor of a platform's members. On the black floor it
  reads as the way and as nothing else.
- Few at once: leg 1 from the spawn is about 8 blocks (three arrows), leg 2 about 4 to 7 (one or two).
- They lie on the floor, under everything the lobby says: the hint floats above eye height, ten blocks down the hall,
  and keeps saying what to do; the arrows only show where. The title, the guide's click and the rooms do not change.
- Still, as the lobby is still: they move only when the line changes, and then glide.
- No text: the hint is already in four languages, and a second line would say the same thing.
- Bedrock players are guided like Java players: `minimap` 0.1.2 draws the arrows for both.

**What the lobby server needs:**
- the minimap script, with `backrooms-lobby` in its `marker_plugins`;
- no area rendered and `tab_map=off`, so no map shows on anyone's screen (Backrooms has no minimap).

`minimap` 0.1.2 adds its own arrow to the server's packs; the lobby's pack holds nothing of it.

Not verified: how the arrows look in this lobby in a client (their colour on the black floor under Level 0's light,
the glide); and what the minimap does when the new place lies within 15 degrees of the old line (its README lays
the arrows again only past 15 degrees; from the spawn, leg 2 turns about 7 degrees off leg 1).

## The watcher

![Turned round](pictures/lobby/watcher.png)

- **Where he is:** the dark, faceless figure no longer stands on a pad. He floats six blocks over the floor's height,
  at (0.5, 71, -76.5), behind the spawn and past the barrier wall, facing the lobby.
- **Who is sent him:** `range = 128` sends him to everyone in the lobby. Before, he was sent only to players within 48
  blocks, so nobody on a platform ever had him.
- **How far:** 54 blocks from the spawn, 41 before.
- **The ceiling does not hide him.** From the spawn's eyes, the line to his head crosses the lobby's north edge at
  about Y 67, five blocks under the ceiling.

Two limits keep him there:
- **The lobby's view distance is 4 chunks.** He is 3 chunks from the spawn's chunk, so a player at the spawn and in
  the hall's north half is sent his chunk. A client does not draw an entity in a chunk it does not have.
- **How far a client draws him.** A Java client draws an entity of a player's size only to about 64 blocks at the
  default Entity Distance. This was read from how vanilla culls entities and not yet looked at in a client.

"Three times as far" (about 160 blocks) is therefore not drawn. He would have to be three times taller there, and the
lobby's view distance would have to reach him. He stays at 54 blocks, at a player's size, and moves no farther: 54
blocks is plenty. A larger NPC is not needed for the lobby.

## The friend page

The notebook's JOIN A FRIEND opens it: a full-screen page of the UI script, one button per party in which the
player's friends play now. Its places, colours and words are in `platform-features.md`
("Friends: a full-screen page"). This part holds the decision on a party that cannot be joined.

**A party that cannot be joined now** (its friends are in a level's match) keeps its row and its
words, "Mira, Deniz · Level 37", so the player sees where their friends are. It is not a button: a click on it would
lead nowhere. Its first values drew it as the buttons' own plate, `#2c2923`, with dimmer
words. They are changed, because on the same plate an off row looks like a button at rest and only its words tell
it apart; Play Strawberry's look draws an off control as a flat well with fainter words.

| Element | Place | Look |
| --- | --- | --- |
| the plate (`block`, `off_<n>`) | (520, the row's y), 880 x 88, layer 1: as a party button | `#23211c`: the buttons' plate at 45 % over the panel (`#1b1a17`), a well a step under the buttons |
| the words (`text`, `off_<n>_text`) | x 528 (a left label's 8 px), y plate + 30, size 1.5, left, layer 2 | `#908b7e`, about 4.7 to 1 on the well: readable, and clearly fainter than a button's label |

- **Place and size stay the code's.** The plate is a party button's box, so the list keeps one rhythm of 104 a row. x
  528 is where the UI script puts a left label (8 px in). The words' size and height cannot be made equal to a fitted
  button label through the public page format: its README gives neither the canvas height of a line nor where a label
  sits. The format lacks a button that is shown but off, fitted like the others; once it has one, the off rows become
  off buttons and these two elements go.
- **No hover, no click:** a block and a text take neither; the page's `+` pointer passes over them.
- **When every party is off,** the page's line no longer says "Pick a party to join.", which asks for what cannot be
  done. It says, in the words of the page's refusal line:

  | en | fr | es | tr |
  | --- | --- | --- | --- |
  | No party can be joined now. | Aucun groupe ne peut être rejoint maintenant. | No puedes unirte a ningún grupo ahora. | Şu an hiçbir partiye katılamazsın. |

  When at least one party can be joined, the line stays "Pick a party to join.". The rows' stops ("Level 37")
  already say where the friends are, so the line names no reason that might not hold for every row.
- **Bedrock:** a form shows only a page's buttons, so an off party is not in it; with every party off, the form holds
  Back alone under "Join a friend". That is the page format's; the game builds nothing around it.

The code is a task of its own (the two colours and the new line, with their tests).

Not verified: how the well and the words look in a client next to a party button (the Strawberry Core mod's page and
another Java client's page in the world); whether the words at size 1.5 and y + 30 sit level with a button's fitted
label.

## What is not in it

- No carpet: the lobby's floor stays the black floor, and a carpet would have to go around every platform
  and its ring.
- Nothing in the hall but the guide and the two texts.

## For the code

Round one:
- **The guide's click and skin:** the lobby script passes `ui = "notebook"` and `skin = "viewer"`
  on to npc-lite (above).
- **The tests that pin the old layout:** they are rewritten for this one. Their intent is kept:
  - every text is seen from where a player reads it, now from the hall in front of its room and from its exit, no
    longer from the spawn;
  - the entrance is built from Level 0's wall, ceiling and light only.
- **The world:** a lobby world made before must be reset for the new fills (the README's rule: fills are made with the
  world's generation).

The ceiling over the whole lobby and the hall's six lights, 39 fills in all, with the tests of the hall
moved to them. They need a world reset, as every fill does.

Round two (the config, the design and the tests in one change):
- **The config** is generated from the numbers above: 12 platforms and 38 fills.
- **The tests that pin the layout** follow it: one platform a room and one row a side, every platform 3 x 3, the
  walls at the ring of every platform, the lobby's size, the lights, one text a room for the sight lines.
- **The lobby script** is unchanged; an old lobby world must be reset for the new fills.
- **The second pass** kept the layout and the 12 platforms, for the reasons under "How many". The config and its tests
  did not change; only this design and one more sketch.

The guide arrows (a code task of their own), as in "The way to a platform": who, the four targets and their two legs
read from the config, the switch at 4 blocks, the stops, the minimap's `guide` call; the lobby server's minimap
settings and the arrow model in the lobby's pack.
