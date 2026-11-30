# The survey's trail: the run, its kit and its puzzles

The aim of this redesign: the run's gameplay was very flat, so it becomes more interesting, with custom
items, puzzles, better and more detailed level design and a more coherent game.

`game.md` gives the run in short; this file holds what is new in every level, with its numbers. `gameplay-research.md`
says what was read and taken. The level files hold the maps and what was there before; where a level file and this
file differ, this file is the newer word.

## The one story

A survey went into the building before the party (the traces were already in the game: the dead man in a hazmat
suit, the camp in the office, the cases in the city). They did not come back. They left **posts**, a **log** and a
**kit**. The party falls in, finds the first post, takes the survey's lamp, and follows the trail through all four
levels, using each thing the survey left and finishing what the survey could not: opening the circle under the city.
The survey is never given a name. It is the survey of Kane Parsons' look (Async) in kind and nothing of his is
copied.

A party can finish without reading a word. A party that reads learns what happened and how each lock works.

## The kit (custom items)

Registered at load through the market script `custom-models` (four languages, textures in `pack/textures/item/`
drawn by `pack/survey-items.cjs`). Without that script, or before its pack reaches a player, the item is its vanilla
base with the same name and lines. Every item is described as `items-and-inventory.md` says. None can be dropped; all
leave the player when the run ends.

| Item | Kind | Base | Got | Used |
| --- | --- | --- | --- | --- |
| Survey Lamp | TOOL | paper | the post in Level 0 (everyone), and given on arrival in any later level to who has none | held in the main hand: shows the survey's ink near it |
| Wind-up Clock | SUPPLY | paper, 3 a stack | Level 0's locker, Level 188's post | right click on a floor block: it stands there and rings for 8 s |
| Valve Handle | TOOL | paper | Level 37: the round pool's bed and the Well | right click on a valve without a handle |
| Black Umbrella | TOOL | paper | Level 4's camp (everyone), and Level 188's post for who has none | held in the main hand: covers its holder from the windows |

**The lamp.** While a member holds it, every mark of the survey within 6 blocks shows, and **stays shown for his
whole party** (no holding up needed afterwards). In Level 188 the winch marks differ (below). The creature of Level 0
notices a lamp-holder from 26 blocks instead of 20.

**The wind-up clock.** It rings for 8 seconds (a bell, four times a second). Level 0: every creature of the party
within 24 blocks of it forgets its chase, goes to it and notices nobody until it stops (an owner's chase ends). Level
188: a member within 6 blocks of it is not seen by the windows while it rings. One clock rings per player at a time.
It is spent when placed. A member holds 3 at most.

**The umbrella.** In Level 188, while held in the main hand, its holder and every member within 2.5 blocks of him are
not seen. It wears one point for each second in which it protects someone (someone who would have been seen); it has
60. Worn out, it breaks in the hand with a sound.

## The log

Nine pages, one story, each also teaching the lock it stands beside. A page is read with a right click on the paper:
it opens as a sheet (the UI plugin's note sheets, `ui/make-notes.cjs`), counts for the party, and stays in the
notebook. Finding a page also marks it in the player's record (the lobby's wall shows how many of the nine).

| # | Where | What it says (en; fr, es, tr in the language files) |
| --- | --- | --- |
| 1 | Level 0, the post | We fell in like you. We marked the way in ink that only this lamp shows. Take one. Follow it. |
| 2 | Level 0, in the locker | It follows our lamps. When you hear it, put the light away. Wind a clock: it goes to the ringing first. |
| 3 | Level 37, the post | The water is still because we closed it. We took the handles off two valves. One sank in the round pool. One is down the well. |
| 4 | Level 37, by the gauges | Each wheel lifts two needles. The third valve gives only when all three stand at the middle mark. |
| 5 | Level 4, the camp | The signs run off the old panel. Every department's clock stopped when the power went. Trust only the circled one. |
| 6 | Level 4, by the umbrellas | One window is too big to paint. Under black cloth the city does not see you. Take one each. |
| 7 | Level 188, the post | The court has four winches. The mark that frees one is painted across from it, where its own side cannot read it. |
| 8 | Level 188, beside the circle | The circle is hollow. While one window still looks, it will not give. We never closed the fourth. |
| 9 | the end (given on finishing) | Whoever reads this got out. Do not tell anyone how you got in. |

## Level 0: the survey's first post

Adds to `level-0.md`. The required way is unchanged (the key, the door, the dead man, the hole): one locked door, one
lock.

- **The post**, in the landing room (local (84, 14)): a trestle table, a case, a lantern hanging low, an orange flag
  tab, black cables trailing to the wall; a pool of warm light (an invisible light block per party). On the table
  lies page 1; beside it a rack of lamps. A right click on the rack gives the lamp.
- **The locker** (optional, teaches the lamp and the dial): a steel cabinet beside the post with three dials (0 to 9).
  Its code is three digits, painted in survey ink on three walls within 40 blocks of the post; each is written with
  one, two or three dots for which dial it sets ("• 7", "•• 3", "••• 9"). The code is the party's own, drawn at
  random. A right click turns a dial one step; when all three are right the door swings open by itself, with the
  sound of the latch. Inside: page 2, and for each member two wind-up clocks and a juice (once per party and run).
- **After the dead man** (the chase to the hole): the moment the party takes his wind charge, every creature of the
  party stops waiting: its calm ends and it walks towards its owner. Nothing is said. The clock and the lamp
  are the party's tools for the way to the hole.
- **Sound:** the clocks ringing; the locker's latch; the dials' click.

## Level 37: the handles and the gauges

Adds to `level-37.md`. Five valves as before; three of them now ask something. Valve 1 teaches (turn it), valve 5
is the dive, as before.

- **The post** (first room, north deck): a table, a crate, a coil of rope, page 3.
- **Valve 2 has no handle.** A bare stem stands where the lever hung. **Handle A** lies on the bed of the Round
  Room's pool (a passage off the Great Basin's south deck): a short dive. A mark of ink beside valve 2 points to it.
- **Valve 4 has no handle.** **Handle B** lies in the middle of the floor of the Well (off the Long Hall's north deck,
  under its high glass roof). A mark of ink on the Long Hall's wall beside the passage points down it.
- A handle picked up (a right click) gives **every member** in the level a Valve Handle. A right click on the stem
  with one fits it: the lever is back for the party and the handle leaves every member's inventory.
- **Valve 3 will not turn until the three gauges are level** (page 4 beside them). A board on the causeway's west
  wall shows three needles (I, II, III), each from 1 to 5 with a mark on 3. Three wheels stand along the causeway
  (at local x 176, 188, 200). Wheel A lifts I and II by one, wheel B lifts II and III, wheel C lifts III and I; a
  needle past 5 returns to 1. The board shows every turn at once. The start is the party's own, at random, never
  level and at least four turns from level. Three needles on 3: a clunk, the board's frame turns green, and valve 3
  turns. A wheel does nothing after that.
- Every one of these is also solvable alone.

## Level 4: the department clocks

Adds to `level-4.md`. The exit signs stand dark when a party arrives; the office's panel must be set before the way
out of the office exists.

- **The departments.** Four signs hang over the four fields, each with its symbol: ▲ Accounts (north-west, the
  cubicles), ■ Records (north-east, the camp's), ● Mailroom (south-west, the copiers), ◆ Canteen (south-east).
- **The clocks.** Three stopped clocks stand in each field, each showing an hour. Only one of the three is the
  department's true clock: the survey circled it in ink (seen with the lamp). The four true hours are the party's own.
- **The panel**, on the copy room's wall in the core: four dials under ▲ ■ ● ◆, each 1 to 12, and a lever. Pulled with
  all four right, the panel clicks, the lights over the office answer with one flicker, and the exit signs work as
  before (one lit, leaving when unwatched). Pulled wrong: a buzz, and each member in Level 4 loses one point of the
  mind.
- **The camp** holds, beside its cases and notes, page 5 and an umbrella stand: a right click gives each member one
  Black Umbrella (once per member and run) and page 6.
- Checkpoint and window as before.

## Level 188: the four winches

Adds to `level-188.md`.

- **Winches.** Each of the four winch rooms has, beside its cord, a dial of six symbols (▲ ■ ● ◆ ★ ✚). The cord shuts
  its front only when that front's dial shows its mark. A wrong pull: the winch snaps back, the front's windows flare
  and the member loses two points of the mind.
- **The marks.** Each front's mark is painted large on the court side of its own wall, above its windows, in the
  survey's ink. So a mark can be read only from the other side of the courtyard: from the **winch room opposite**
  (north-south, east-west), looking out of its window, with the lamp in the hand. A mark seen that way shows to that
  player while he holds the lamp in that room: it is not revealed for the party, because reading it for a friend at
  the far winch is the puzzle. The four marks are four different symbols of the six, drawn at random for each party.
- **Cover.** The umbrella and a ringing clock protect (above). A winch room is seen by the three fronts opposite as
  before.
- **Escalation.** Each front shut makes the waves outside the court hungrier: the silence is shorter by a sixth for
  each, and the music a second longer for each.
- **The post** (the arrival storey's station): as before, plus page 7, a clock, and for a member without an umbrella
  one. Page 8 lies on the table beside the circle.
- The circle, the fall and the end as before. Finishing gives page 9.

## The lobby

Adds to `lobby.md`.

- **The story wall** by the spawn: the survey's last radio message in four short lines.
- **The trophy wall:** each player reads, of himself only, how many runs he has finished and how many of the nine
  pages he has found. It is a record, not a reward: nothing is sold or given for it.

## What the code keeps

Puzzle state (codes, dials, gauges, handles, the panel, marks revealed, the winch marks) is the party's, in memory,
like the rest of a level's state: a restart, a reload or a new run draws it anew. What a player has found for
himself (pages, runs finished) is in the player's record.
