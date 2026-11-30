# The creature's own figure (Level 0)

The Level 0 creature gets a figure of our own in place of the vanilla Creaking's look. Its behaviour does
not change: the Creaking stays underneath and does everything it did (`level-0.md`).

## Canon

Where the sources disagree, Kane Parsons' version wins. Read as written descriptions, not checked
against the videos themselves; nothing of his or of any wiki is copied.

- Kane Parsons' "The Backrooms (Found Footage)" (2022): the creature fans and wikis describe as tall, thin and
  wiry, a humanoid tangle of dark strands with no visible face; he calls it "the Lifeform"
  (kane-pixels-backrooms.fandom.com/wiki/The_Lifeform, tvtropes.org "Kane Pixels' The Backrooms").
- The Backrooms wikidot wiki gives Level 0 no regular entity (backrooms-wiki.wikidot.com, Level 0), so Kane Parsons'
  look decides.

## Our figure

A tall (about 2.85 blocks), hunched figure of knotted dark cable with a little rust where it rubbed: the building's
own wiring standing up, kin to the survey's trailing cables (`survey.md`). Thin legs; arms that hang below its knees
and end in three loose strands; for a head a knot of loops with nothing looking out of it. No face, no eyes, no glow.

| Piece | Swings at | Carries |
| --- | --- | --- |
| body | the hips | head, both arms |
| head | the neck | |
| two arms | the shoulders | |
| two legs | the hips | |

Drawn by `pack/creature-model.cjs` as six item models of our pack (each at half size around its pivot, drawn twice as
large; boxes turn about one axis by at most 45 degrees, as the pack's models do), textures of our own.

## How it moves

| Motion | When | What |
| --- | --- | --- |
| idle (4 s, looped) | it stands | it sways; now and then its head jerks to one side and holds |
| walk (1.2 s, looped) | it roams | legs and arms swing against each other, leaning a little forward |
| chase (0.8 s, looped) | a chase | bent far forward, head up, arms out in front, a quick long step |
| strike (1 s, once) | its blow lands | arms back and over, then down |

The server plays the keyframes (five a second), and keeps the pieces with the Creaking; the game only says which
motion.

## Who sees what

- A Java player who has the pack sees the figure, and not the Creaking.
- A Bedrock player, and a Java player who refused the pack, see the Creaking as before.
- As before, only the creature's own party in Level 0 sees it at all.
- If the server cannot make the figure, everyone sees the Creaking.

## Not verified

How the figure looks and moves on a real client (the pieces' turn with the Creaking above all) has not been checked
yet.
