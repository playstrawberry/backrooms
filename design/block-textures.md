# The blocks' textures, drawn again from generated materials

The textures of Level 188 and of Level 4's office did not read well, so they are drawn again from materials an image
generator makes. No generation is wasted. Level 188's table things stay as they are.

## What is drawn again and what stays

| Textures | Here | Why |
| --- | --- | --- |
| Level 188's city: towers, columns, plinth, kerb, pavement, paving, road, lawn, soil, shutters, the corridors' wall, floor and ceiling (17) | drawn again | realistic textures wanted, where they still looked too much like a pixel game; then 10 to 15 % more realistic |
| Level 4's office: carpet, wall, its trim, ceiling, painted window, the camp's note, the table's top (7) | drawn again | did not read well; then its floor again, then a better table; the table's top a third time from its own sheet (below) |
| Level 4's vending machine | stays | side by side with the generated machine, the old, crisp one looked better |
| Level 4's light panel, on and off | stays | shrunk to 32 pixels, the generated panel kept no shape: a blank white or grey square; today's frame and prisms read better |
| Level 4's blinds | stay | never built (packets only) |
| the vents: the duct, the cover (`iron_trapdoor`) | drawn again | did not read well |
| Level 0, Level 37, the Manila Room, the office of reality (its three are Level 0's own, recoloured) | stay, byte for byte | the original game's files, which are kept |
| Level 0's iron door (also the city's locked doors) | stays | a Level 0 file |
| Level 188's painted sky | stays | flat black with two faint stars; nothing to gain |
| Level 188's shut window | stays | dark slats behind glass; a material laid over its slats would only beat against them |
| Level 4's exit signs | stay | a crisp pictogram of a few pixels; a shrunk picture would only blur it |
| Level 188's twelve table things | stay | they look very good as they are |

## The look

- **Level 188**: realistic, not pixel art, not high resolution; the liminal city at three in the
  morning: empty, clean, new, too even. No grime, stains, cracks, moss, rust or dark joints. Pale and muted.
- **Level 4** (Kane Parsons' "Commercial Office Area", the wiki's Level 4): an ordinary office left empty. Beige
  walls with a black trim at the floor, low-pile carpet tiles, a mineral-fibre tiled ceiling, flat panel lights.
  Used, never dirty.
- **The vents**: galvanised sheet steel, a steel grille.

## How a texture is made

An image generator draws sheets of tiles (two of 16, the tables' of 4; the prompts are in `design/art/blocks/`); each
tile is one block's face. A tool of ours, `backrooms-demo/pack/textures-from-sheets.cjs`, turns a tile into the
block's texture:

1. It cuts the tile, a little inside its edges, from the sheet kept in `design/art/blocks/`.
2. A **material** (concrete, asphalt, carpet, steel) is made to repeat without a seam: the tile is laid over itself
   moved by half, the two blended so that the edges come from the middle.
3. It shrinks the tile to the texture's size today (64 or 32 pixels), averaging every pixel it covers.
4. Then, by the texture's kind:
   - **joints kept**: today's texture keeps its layout and its colour (the slabs, courses, flutes, grid, frames as
     before), and the material's own light and shade is laid over it: today's pixel times the
     material's brightness against its mean. Where today's picture already has its broad shading (the city's
     slabs, courses, concrete, the duct), only the material's fine grain is laid over (its average over a few
     pixels taken out), or the generated clouds would show as blotches. A frame can stay today's (the painted
     window's: its strokes are on the glass only);
   - **material**: the material itself, its mean and its contrast moved to today's texture's, so the level
     keeps its approved colours. Level 4's wall and ceiling are the exception: laid over today's pictures, the
     office still looked as before (the spotted stone blocks of its walls, its dark spotted ceiling), so they take
     the generated materials in their own colours, as Kane Parsons' office has them: plain beige paint, and an
     off-white mineral-fibre tile, one to a block, in a pale metal grid;
   - **object**: the generated thing as it is, shrunk: the vent's grille.
   Level 4's wall trim keeps its black skirting board and the camp's note its sheet of paper and red pin, laid on
   the new wall: the generated note, shrunk to 18 pixels, lost its scribble and took a pink edge from the magenta.
   The note's sheet hangs straight down from its pin since the third turn: its lower half slid to the
   right before.
   - **relief** (third turn, for some depth in Level 188's ground): the ground's
     textures (pavement, flags, kerb, road, lawn, earth) take a relief from their own picture, brightness read as
     height and lit from the top left: each pixel is multiplied by `1 - k * (L(x-1, y-1) - L(x+1, y+1)) / 255`, `k`
     from 0.8 (the kerb) to 2 (the lawn). A joint sinks and a slab's edge catches the light; at 1.6 the slabs'
     joints read as white grout, so the stone takes 1.
5. The same sheets give the same bytes; the scripts that draw today's pictures hand them over in memory and no longer
   write the files drawn again. Level 4's wall as it was drawn is kept in `pack/sources/broomsl4_wall.png`, the
   ground of its trim and note.

## The sheets

**Sheet 1, Level 188's materials** (`design/art/blocks/sheet-188.png`):

| Tile | Material | Texture | Kind |
| --- | --- | --- | --- |
| 1 | smooth pale cast concrete, faint formwork | `brooms188_concrete` | joints kept |
| 2 | smooth pale precast concrete, finer | `brooms188_column`, `brooms188_column_cap` | joints kept |
| 3 | pale dressed limestone | `brooms188_plinth` | joints kept |
| 4 | pale grey granite | `brooms188_kerb` | joints kept |
| 5 | white matte painted plaster | `brooms188_wall` | joints kept |
| 6 | pale speckled vinyl floor tile | `brooms188_floor` | joints kept |
| 7 | white mineral-fibre ceiling tile | `brooms188_ceiling` | joints kept |
| 8 | pale brushed steel | `brooms188_shutter` | joints kept |
| 9 | smooth dark asphalt | `brooms188_road` | material |
| 10 | the same asphalt, its own grain | `brooms188_road_worn` | material |
| 11 | pale concrete paving slab | `brooms188_pavement` | joints kept |
| 12 | pale stone flag | `brooms188_paving`, `brooms188_paving_worn` | joints kept |
| 13 | short mown lawn | `brooms188_lawn` | material |
| 14 | the same lawn, mown the other way | `brooms188_lawn_thin` | material |
| 15 | fine dark raked soil | `brooms188_earth` | material |
| 16 | a second choice of 1: pale cast concrete, a touch warmer | (1 was taken) | not used |

**Sheet 2, Level 4's office and the vents** (`design/art/blocks/sheet-office.png`); tiles 13 to 16 are second
choices of 1, 2, 3 and 8, picked by looking:

| Tile | Material or thing | Texture | Kind |
| --- | --- | --- | --- |
| 1 | low-pile loop carpet, grey-beige | `broomsl4_floor` | joints kept (four carpet tiles, each a quarter turn) |
| 2 | beige matte painted wall | `broomsl4_wall`, `broomsl4_wall_trim`, the note's ground | material, its own colour |
| 3 | off-white mineral-fibre ceiling tile | `broomsl4_ceiling` | material, its own colour, a pale metal grid on two edges |
| 4 | white painted aluminium | (the blinds stay) | not used |
| 5 | glass painted black by brush | `broomsl4_window` | joints kept, the frame today's |
| 6 | a square ceiling light panel, lit | (stays) | not used |
| 7 | the same panel, off | (stays) | not used |
| 8 | brown wood-grain laminate | `broomsl4_table` | material |
| 9 | a sheet of lined paper pinned askew, scribbled, on magenta | (today's note on the new wall) | not used |
| 10 | a drink vending machine's front, one wide and two high, on magenta | (the old machine stays) | not used |
| 11 | galvanised sheet steel | `brooms_duct` | joints kept |
| 12 | a steel floor grille, slats across | `iron_trapdoor` | object |
| 13 to 16 | a darker carpet, a warmer beige wall, a greyer ceiling tile, a darker laminate | (the first choices were taken) | not used |

**Sheet 3, Level 4's tables** (`design/art/blocks/sheet-tables.png`, prompt `prompt-tables.txt`; third
turn: the table tops are generated too), 2 x 2:

| Tile | Material | Texture | Kind |
| --- | --- | --- | --- |
| 1 | warm medium oak laminate, the grain straight along the table | `broomsl4_table` | material, its own colour |
| 2 | a paler maple laminate | (1 was taken) | not used |
| 3 | light grey speckled laminate | (1 was taken) | not used |
| 4 | dark walnut veneer | (1 was taken) | not used |

Three generations in all, one a sheet, all used as they came. No test picture was generated; a tile that did not
serve is left unused and its texture keeps today's picture.

## Level 4's cubicles, drawn by script

The cubicles of the second turn (`level-4.md`, "The cubicles") are no material but a frame, a rail, drawers
and a pull: shapes a few pixels wide that a shrunk picture would blur. `backrooms-demo/pack/level4-cubicles.cjs`
draws them, 32 x 32, from a palette of five colours with a fine weave, speckle or brush stroke: the panel's lower
and upper block (the upper clear in its upper half), the panel's dark inside, a wholly clear top, the worktop's
laminate, the pedestal's front and side, the chair's fabric. None of them is generated.

The third turn's computer is drawn the same way (`broomsl4_monitor_front`, `_side`, `_top`, `_back`, `_bottom`,
`_feet`, on `block/dried_ghast_hydration_0_*`): the game's dry ghast is a box ten sixteenths each way, its faces the
picture's top left 20 x 20 of 32. A beige case, a bezel round a dark grey-green screen with cut corners and a faint
glare, a chin with a button and an unlit lamp, slots on the sides, the tentacles clear. Level 188's tuft of grass
(`brooms188_grass_tuft`, `pack/level188-grass.cjs`, on `block/short_dry_grass`) is drawn too: 32 x 32, a blade in about
half the columns, three to nine pixels high and leaning a little, root to tip in the lawn's muted greens, one in
eight straw-coloured, the rest clear.

## Not verified

Nothing seen in a client yet: the pictures are the render tool's, which draws the pack's own textures and vanilla
blocks as flat colour.
