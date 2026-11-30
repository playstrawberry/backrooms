//! Every block state the levels use, as a small palette. The builder stores palette indices; the
//! plugin resolves each entry to the engine's state id once at load (`world.resolve-block-state`).
//!
//! The properties are what Bukkit's `Block.setType(material, false)` leaves (the material's default
//! state) plus what the original game set on top (levers, trapdoor desks, stair chairs, connected
//! white glass panes). Physics stays off, as it did there, so panes and iron bars keep their
//! unconnected default (only the white panes are connected).

/// One palette entry: block name and the properties that differ from nothing.
pub struct Entry {
    pub name: &'static str,
    pub props: &'static [(&'static str, &'static str)],
}

const fn e(name: &'static str) -> Entry {
    Entry { name, props: &[] }
}

const fn p(name: &'static str, props: &'static [(&'static str, &'static str)]) -> Entry {
    Entry { name, props }
}

pub const AIR: u8 = 0;
pub const YELLOW_TERRACOTTA: u8 = 1;
pub const YELLOW_WOOL: u8 = 2;
pub const OCHRE_FROGLIGHT: u8 = 3;
pub const LODESTONE: u8 = 4;
pub const OAK_SLAB: u8 = 5;
pub const QUARTZ_BLOCK: u8 = 6;
pub const SMOOTH_QUARTZ: u8 = 7;
pub const WHITE_CONCRETE: u8 = 8;
pub const DARK_PRISMARINE: u8 = 9;
pub const PRISMARINE: u8 = 10;
pub const QUARTZ_PILLAR: u8 = 11;
pub const WATER: u8 = 12;
pub const SEA_LANTERN: u8 = 13;
pub const QUARTZ_BRICKS: u8 = 14;
pub const GRAY_CONCRETE: u8 = 15;
pub const LIGHT_GRAY_TERRACOTTA: u8 = 16;
pub const SMOOTH_STONE: u8 = 17;
pub const GLOWSTONE: u8 = 18;
pub const POLISHED_ANDESITE: u8 = 19;
pub const BLACK_STAINED_GLASS_PANE: u8 = 20;
pub const BLACK_STAINED_GLASS: u8 = 21;
pub const LIGHT_GRAY_CONCRETE: u8 = 22;
pub const LIGHT_BLUE_STAINED_GLASS: u8 = 23;
pub const BARREL: u8 = 24;
pub const BOOKSHELF: u8 = 25;
pub const CAULDRON: u8 = 26;
pub const IRON_BLOCK: u8 = 27;
pub const IRON_TRAPDOOR: u8 = 28;
pub const SPRUCE_PLANKS: u8 = 29;
pub const COBWEB: u8 = 30;
pub const CHISELED_QUARTZ_BLOCK: u8 = 31;
pub const POLISHED_TUFF: u8 = 32;
pub const REDSTONE_LAMP: u8 = 33;
pub const RESPAWN_ANCHOR: u8 = 34;
pub const IRON_BARS: u8 = 35;
pub const OAK_PLANKS: u8 = 36;
/// Reality's carpet floor (the office).
pub const GRAY_WOOL: u8 = 37;
pub const WHITE_TERRACOTTA: u8 = 38;
/// Level 0's floor: its own block, so the pack can give it its own texture.
pub const YELLOW_CONCRETE: u8 = 39;
/// Once the office's ceiling and Level 4's marble-room ceiling; nothing is built of it now.
pub const CALCITE: u8 = 40;
/// Wall levers (face wall, not powered), by facing: north, south, east, west.
pub const LEVER_N: u8 = 41;
/// Dark oak trapdoor desks (top half, closed), by facing: north, south, east, west.
pub const DESK_N: u8 = 45;
/// Dark oak stair chairs (bottom half, straight), by facing: north, south, east, west.
pub const CHAIR_N: u8 = 49;
/// White stained glass panes: this index plus a mask (north 1, east 2, south 4, west 8).
pub const WHITE_PANE: u8 = 53;
/// The states below are never built; the fake-block layer shows them to one party.
/// Iron bars joined east and west: a grate across a doorway in a wall that runs along X. The
/// client does not recompute a fake block's connections, so the plugin sends the joined state.
pub const IRON_BARS_EW: u8 = 69;
/// Wall levers pulled (powered), by facing: north, south, east, west.
pub const LEVER_ON_N: u8 = 70;
/// A lit redstone lamp.
pub const REDSTONE_LAMP_LIT: u8 = 74;
/// Iron bars joined north and south: a grate across a doorway in a wall that runs along Z.
pub const IRON_BARS_NS: u8 = 75;
/// Built nowhere any more; kept so that the numbers after it stay.
pub const RED_STAINED_GLASS: u8 = 76;
/// Reality's ceiling (the office).
pub const WHITE_WOOL: u8 = 77;
/// The states below are never built either: Level 0's props show them through block displays
/// (`props`), each with its front (if it has one) to the north, the model's -Z.
pub const CRAFTING_TABLE: u8 = 78;
/// Facing north, not lit.
pub const FURNACE: u8 = 79;
/// Facing north, no book.
pub const LECTERN: u8 = 80;
pub const CARTOGRAPHY_TABLE: u8 = 81;
/// Facing north, every slot empty: a bare shelf.
pub const CHISELED_BOOKSHELF: u8 = 82;
/// Level 0's rooms (`places`): a hall's invisible collision round a giant or a pile.
pub const BARRIER: u8 = 83;
/// Red things of the former red rooms (unused now; the palette's numbers stay).
pub const RED_CARPET: u8 = 84;
pub const RED_TERRACOTTA: u8 = 85;
pub const RED_WOOL: u8 = 86;
/// A red patch's light as a client was told it in 0.1.10 (a magma block in place of the ceiling
/// light); since a later version it is [`REDSTONE_LAMP_LIT`]. The palette's number stays.
pub const MAGMA_BLOCK: u8 = 87;
pub const LIGHT_7: u8 = 88;
/// The dead man's door, closed (never built: the fake-block layer shows it to each party until
/// its lock opens), facing north, lower and upper half.
pub const IRON_DOOR_LOWER: u8 = 89;
pub const IRON_DOOR_UPPER: u8 = 90;
/// Never built either: more of Level 0's props (`props`), shown by block displays, each with its
/// front (if it has one) to the north.
pub const ANVIL: u8 = 91;
pub const CHIPPED_ANVIL: u8 = 92;
pub const DAMAGED_ANVIL: u8 = 93;
pub const LANTERN: u8 = 94;
pub const LANTERN_HANGING: u8 = 95;
/// An iron chain standing upright.
pub const CHAIN: u8 = 96;
pub const POTTED_DEAD_BUSH: u8 = 97;
/// A closed oak door, facing north: lower and upper half.
pub const OAK_DOOR_LOWER: u8 = 98;
pub const OAK_DOOR_UPPER: u8 = 99;
pub const BROWN_WOOL: u8 = 100;
pub const LIGHT_GRAY_WOOL: u8 = 101;
/// Bottom slabs.
pub const SPRUCE_SLAB: u8 = 102;
pub const DARK_OAK_SLAB: u8 = 103;
/// Fence posts with no side joined: a thin leg.
pub const SPRUCE_FENCE: u8 = 104;
pub const DARK_OAK_FENCE: u8 = 105;
pub const DARK_OAK_PLANKS: u8 = 106;
pub const TINTED_GLASS: u8 = 107;
pub const BLACK_CONCRETE: u8 = 108;
pub const COMPOSTER: u8 = 109;
pub const CYAN_WOOL: u8 = 110;
pub const BROWN_CARPET: u8 = 111;
/// An oak stair, facing south (its back to +Z): a wooden chair.
pub const OAK_STAIRS_S: u8 = 112;
/// The Manila Room (`manila`): its doors, open oak doors in a wall along Z (facing east) and in a
/// wall along X (facing south), lower and upper half; they stay open (a click on them is cancelled,
/// `changes_the_world`).
pub const OAK_DOOR_OPEN_X_LOWER: u8 = 113;
pub const OAK_DOOR_OPEN_X_UPPER: u8 = 114;
pub const OAK_DOOR_OPEN_Z_LOWER: u8 = 115;
pub const OAK_DOOR_OPEN_Z_UPPER: u8 = 116;
/// Its manila wallpaper: birch planks, whose texture the server pack replaces for Java with the
/// pale brown-beige paper (`pack/office-textures.cjs`, `textures`); Bedrock shows birch planks.
pub const MANILA_WALL: u8 = 117;
/// The brown wall of its way in.
pub const BROWN_TERRACOTTA: u8 = 118;
/// Its two chairs: oak stairs, the back to the west and to the east.
pub const OAK_STAIRS_W: u8 = 119;
pub const OAK_STAIRS_E: u8 = 120;
/// The pit room at the end of the Dark: what a pit is lined with under its one block of
/// carpet, down to its bottom. (`BLACK_CONCRETE` is kept for Level 188's painted sky.)
pub const BLACK_WOOL: u8 = 121;
/// The Arches were built of these three; they were later taken out of Level 0 again and
/// nothing is built of them now. They keep their numbers, so that no later entry moves. The pale
/// wall:
pub const SMOOTH_SANDSTONE: u8 = 122;
/// The stepped top corners of an archway: upside-down stairs, the full side to the west (the
/// west corner of an archway in a wall along X) and to the east.
pub const SANDSTONE_ARCH_W: u8 = 123;
pub const SANDSTONE_ARCH_E: u8 = 124;
/// Level 4 (the office). Its ceiling light: a froglight on end in the ceiling's grid. The
/// pack tool retextures no block that gives light, so Java gets the panel's picture as a vanilla
/// texture override (`block/pearlescent_froglight_top`) and Bedrock shows the froglight.
pub const PEARLESCENT_FROGLIGHT: u8 = 125;
/// The wall's lowest row, with the black skirting board.
pub const GRAY_TERRACOTTA: u8 = 126;
/// A window painted black from inside.
pub const BLACK_TERRACOTTA: u8 = 127;
/// An exit sign that is off (what the world holds), and the same sign lit (never built: the
/// fake-block layer shows it to the party that solved its arm).
pub const EXIT_SIGN_DARK: u8 = 128;
pub const EXIT_SIGN_LIT: u8 = 129;
/// A vending machine's upper and lower half.
pub const VENDING_TOP: u8 = 130;
pub const VENDING_BOTTOM: u8 = 131;
/// The hall's blinds let down (never built: the fake-block layer shows them in place of the
/// window's glass).
pub const BLINDS: u8 = 132;
/// Clear glass: the hall's window, the upper half of the corridors' walls, the camp's room.
pub const GLASS: u8 = 133;
/// Shut iron doors by facing (south, east, west; north is `IRON_DOOR_LOWER`): this index plus
/// twice the facing's place in that list, plus one for the upper half.
pub const IRON_DOOR_S_LOWER: u8 = 134;
/// Polished andesite stairs that climb to the north and to the south: the stairwell's flights.
pub const ANDESITE_STAIRS_N: u8 = 140;
pub const ANDESITE_STAIRS_S: u8 = 141;
/// The survey team's camera on its stand: an observer, its face to the south.
pub const OBSERVER: u8 = 142;
/// A ladder against a wall to its north.
pub const LADDER: u8 = 143;
/// The lane lines in the bottom of Level 37's Lane Hall.
pub const LIGHT_BLUE_CONCRETE: u8 = 144;
/// Level 188, the city. Its street paving.
pub const ANDESITE: u8 = 145;
/// The ground of its two courtyards between the paths.
pub const MOSS_BLOCK: u8 = 146;
/// A window with its blinds down, dark: brown concrete, drawn by the pack (`brooms188_window`). Every window
/// of the city is this block in the world; what a party sees lit is packets.
pub const WINDOW_SHUT: u8 = 147;
/// The painted sky's stars: purple concrete here and there in the black wall
/// (`brooms188_sky_star`).
pub const SKY_STAR: u8 = 148;
/// Its corridors' floor: pink concrete (`brooms188_floor`). The pack tool draws only concrete,
/// terracotta, wool and a few more, and every white one has a role already.
pub const CITY_FLOOR: u8 = 149;
/// Its corridors' ceiling: pink wool (`brooms188_ceiling`).
pub const CITY_CEILING: u8 = 150;
/// Its corridors' walls and the Central Courtyard's: pink terracotta (`brooms188_wall`).
pub const CITY_WALL: u8 = 153;
/// The head of a street lamp.
pub const SHROOMLIGHT: u8 = 151;
/// The circle of the Central Courtyard: in the world it is a hole, a party sees this by packets.
pub const STRIPPED_BIRCH_WOOD: u8 = 152;
/// The city's tower concrete (`brooms188_concrete`).
pub const TOWER_CONCRETE: u8 = LIGHT_GRAY_CONCRETE;
/// The painted sky: blue concrete drawn black (`brooms188_sky`). Black concrete is the lobby's and
/// every other black block has a role.
pub const SKY: u8 = 154;
/// A window lit: a lit redstone lamp, vanilla (the pack tool draws no light-giving block). The
/// pictures of windows high in the towers are this block in the world; the windows that see turn
/// into it by packets.
pub const WINDOW_LIT: u8 = REDSTONE_LAMP_LIT;
/// Level 37's rework. The light panels in the ceilings of its high halls and
/// the Round Room's round window: white glass with the sky behind.
pub const WHITE_GLASS: u8 = 155;
/// The treads of the Great Basin's spiral stair and the half steps of the Drained Pool: a plain
/// white slab, in its lower and its upper half.
pub const QUARTZ_SLAB_BOTTOM: u8 = 156;
pub const QUARTZ_SLAB_TOP: u8 = 157;
/// A ladder under water (facing south, like [`LADDER`]): the Long Hall's ladders into its pool.
pub const LADDER_WET: u8 = 158;
/// A porthole of the Long Hall: cyan concrete, drawn by the pack (`broomsl37_porthole`) as the
/// wall's tile with a dark round glass in a rim.
pub const PORTHOLE: u8 = 159;
/// A vent's cover (`design/vents.md`): an iron trapdoor lying on the floor in front of
/// the mouth (the lower half, shut). The floor under it keeps its own
/// look, and the pack draws the trapdoor as a vent's cover (`block/iron_trapdoor`). The game draws
/// a shut trapdoor the same way whatever its facing (its block state file gives the shut models
/// no turn), so one state serves every mouth and the cover's slats run east and west everywhere.
/// Iron trapdoors are the vents' alone: nothing else in the maps is one.
pub const VENT_COVER: u8 = IRON_TRAPDOOR;
/// The ducts' sheet metal, the same in every level: orange terracotta (`brooms_duct`).
pub const VENT_DUCT: u8 = 160;
/// Shut iron doors hinged on the right, by facing (north, south, east, west): this index plus
/// twice the facing's place in that list, plus one for the upper half. The other leaf of a double
/// door ([`double_door`]).
pub const IRON_DOOR_RIGHT: u8 = 161;
/// Level 188's own ground and stone (the rework of the look): every surface of the
/// city's streets and courtyards is a picture of the pack's (`pack/level188-ground-textures.cjs`),
/// none a vanilla block. The asphalt of a street's road, and its worn, patched kind: terracotta
/// and magenta concrete (`brooms188_road`, `brooms188_road_worn`).
pub const ROAD: u8 = 169;
pub const ROAD_WORN: u8 = 170;
/// The pavement along a front: large concrete slabs, orange concrete (`brooms188_pavement`).
pub const PAVEMENT: u8 = 171;
/// The kerb between pavement and road, flush with both: granite setts, lime terracotta
/// (`brooms188_kerb`).
pub const KERB: u8 = 172;
/// A courtyard's paths: square stone flags, and their worn, cracked kind: green concrete and magenta
/// terracotta (red concrete is the lobby's)
/// (`brooms188_paving`, `brooms188_paving_worn`).
pub const PAVING: u8 = 173;
pub const PAVING_WORN: u8 = 174;
/// A courtyard's lawn, its thin, trodden kind, and bare earth: green, lime and orange wool
/// (`brooms188_lawn`, `brooms188_lawn_thin`, `brooms188_earth`). Wool steps softly, as grass does.
pub const LAWN: u8 = 175;
pub const LAWN_THIN: u8 = 176;
pub const EARTH: u8 = 177;
/// A column's shaft, and its base and head: fluted stone and a moulded block, magenta and purple
/// wool (`brooms188_column`, `brooms188_column_cap`). Nobody walks on them.
pub const COLUMN: u8 = 178;
pub const COLUMN_CAP: u8 = 179;
/// The plinth of a tower's ground storey: dark rusticated stone, blue wool (`brooms188_plinth`).
pub const PLINTH: u8 = 180;
/// A shop front's rolled-down shutter in a bay of the ground storey: light blue wool
/// (`brooms188_shutter`).
pub const SHUTTER: u8 = 181;
/// A table's top: a shut birch trapdoor in the lower half of its block, laid on the
/// table's legs a block above the floor, so there is room under it. The pack draws it as a wood-look
/// laminate (`block/birch_trapdoor`, `pack/level4-table.cjs`); birch trapdoors are the tables' alone.
/// The game turns a shut trapdoor's picture with its facing: facing north the grain runs along X
/// (`TABLE_TOP`), facing east along Z (`TABLE_TOP_NS`).
pub const TABLE_TOP: u8 = 182;
pub const TABLE_TOP_NS: u8 = 183;
/// A note of the survey's camp pinned to its north wall: the wall's own look with a sheet
/// of paper and a pin, purple terracotta (`broomsl4_note`), nothing else in the game uses it.
pub const NOTE_WALL: u8 = 184;
/// A dark light fitting of Level 4's hall: the ceiling's panel unlit, polished diorite,
/// which gives no light. The pack draws it as the level's light panel switched off
/// (`block/polished_diorite`, `broomsl4_light_off`, Java only; Bedrock shows the plain stone).
/// The code shows the level's lit panel in its place while the blinds are down
/// (`geom::L4_HALL_LIGHT_LIT`).
pub const HALL_LIGHT_OFF: u8 = 185;
/// Level 4's cubicles (`design/level-4.md`, "The cubicles"): a fabric panel a block and a
/// half high, thin, in an aluminium frame with a top rail. Its lower block: a light grey stained
/// glass pane, which the pack draws as the fabric with the frame at its sides and a dark base rail
/// (`block/light_gray_stained_glass`, `broomsl4_partition`; Java only, Bedrock shows the glass).
/// This index plus the pane's mask (`PANE_NORTH` and the rest), as [`WHITE_PANE`].
pub const PARTITION: u8 = 186;
/// The panel's upper block: a grey stained glass pane, its picture clear in its upper half, so that
/// the panel ends half way up the block under its top rail (`block/gray_stained_glass`,
/// `broomsl4_partition_top`). This index plus the pane's mask.
pub const PARTITION_TOP: u8 = 202;
/// A cubicle's worktop: a pale oak trapdoor shut in the top half of its block, its top at desk
/// height, drawn as a light grey laminate (`block/pale_oak_trapdoor`, `broomsl4_worktop`). Nothing
/// else in the maps is a pale oak trapdoor.
pub const WORKTOP: u8 = 218;
/// The drawer pedestal under a worktop's end: a fletching table, whose top the pack draws as the
/// worktop (`block/fletching_table_top`), its north and south faces as the drawers and its east and
/// west faces as plain steel. Its top is level with the worktop's.
pub const PEDESTAL: u8 = 219;
/// A cubicle's task chair, by facing (north, south, east, west): polished blackstone stairs, drawn
/// as a charcoal fabric (`block/polished_blackstone`, `broomsl4_chair`). Its facing is the side of
/// its back, as with [`CHAIR_N`].
pub const TASK_CHAIR_N: u8 = 220;
pub const TASK_CHAIR_W: u8 = TASK_CHAIR_N + 3;
/// A cubicle's computer, by facing (north, south, east, west): a beige 1990s CRT monitor on the
/// worktop, its screen to the facing (every working environment has a computer). The
/// game's dried ghast, dry: a box ten sixteenths each way on the block's floor, six tentacles one
/// sixteenth high round its foot; the pack draws its faces as the monitor
/// (`block/dried_ghast_hydration_0_*`, Java) and its tentacles as clear. Nothing else in the maps
/// is a dried ghast; one sounds only on soul sand or soul soil.
pub const COMPUTER_N: u8 = 224;
pub const COMPUTER_W: u8 = COMPUTER_N + 3;
/// Invisible light of level 11: the Central Courtyard's light in front of its fronts,
/// where the lit windows lit the walls before.
pub const LIGHT_11: u8 = 228;
/// A tuft of short grass on a lawn of Level 188 (it gives the lawn depth): the game's
/// short dry grass, a cross that is not tinted by the biome, drawn by the pack as a mown lawn's
/// tuft (`block/short_dry_grass`, Java). Dry grass sounds only on sand and terracotta; the lawns
/// are wool.
pub const GRASS_TUFT: u8 = 229;
/// The Central Courtyard's window while its front sees (dark glass, not a light): tinted
/// glass, with a room behind it. Shown by the party's view, as the lit window was.
pub const COURT_WINDOW: u8 = TINTED_GLASS;
/// Never built: a watermelon lying on a canteen table of Level 4, a block display of a melon
/// (`build::level4::table_things`).
pub const MELON: u8 = 230;
/// Invisible light of level 15: the Central Courtyard's wall lamps, one block out from
/// the wall where the lamp in the wall was.
pub const LIGHT_15: u8 = 231;
/// Never built: the top of the Manila Room's table, block displays of stripped dark
/// oak wood. Every face of it is the bare wood with its grain, and the grain runs along the
/// block's north-south line on its top, so a strip of the top has its grain along its length.
pub const STRIPPED_DARK_OAK_WOOD: u8 = 232;
/// Number of entries.
pub const COUNT: usize = 233;

/// The side a door's hinge is on, for somebody who looks the way the door looks (`facing`). The
/// handle is on the other side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hinge {
    Left,
    Right,
}

/// The two halves of a shut iron door (lower, upper) that a party walks through in the way
/// `through`, hinged on `hinge`.
///
/// How the game places a door (its `blockstates/iron_door.json` and door models; the Minecraft
/// wiki's Door page: "a door facing east occupies the west part of its block when closed", and
/// `hinge` is "the side the hinge is on (when facing the same direction as the door's inside)"):
///
/// - The leaf is three sixteenths thick and sits at the edge of its block **opposite** to
///   `facing`. So `facing` is the way one walks through the door, and the leaf is flush with the
///   wall on the side one comes from. A door's `facing` here is always `through`: the way from
///   the corridor into the room, from the street into the tower, from the arm into the exit.
///   (Earlier, Level 188 gave the way the door's front looks, towards the corridor, and its
///   leaves stood a block deep in their doorways.)
/// - `hinge` is left or right for somebody who looks along `facing`: left of north is west, of
///   east north, of south east, of west south. The game draws the door's picture with its left
///   edge at the hinge on both faces (it mirrors the picture for the other hinge), so the
///   picture's handle, at its right, is always at the free edge.
/// - Two doors side by side are one double door when the left one is hinged left and the right
///   one right: the handles meet in the middle ([`double_door`]).
#[must_use]
pub const fn iron_door(through: crate::geom::Face, hinge: Hinge) -> (u8, u8) {
    let lower = match hinge {
        Hinge::Right => IRON_DOOR_RIGHT + 2 * facing_offset(through),
        Hinge::Left => match through {
            crate::geom::Face::North => IRON_DOOR_LOWER,
            crate::geom::Face::South => IRON_DOOR_S_LOWER,
            crate::geom::Face::East => IRON_DOOR_S_LOWER + 2,
            crate::geom::Face::West => IRON_DOOR_S_LOWER + 4,
        },
    };
    (lower, lower + 1)
}

/// The leaf at `column` (x, z) of a shut double iron door whose other leaf is at `other`, the
/// column beside it, walked through in the way `through`: hinged on its outer side.
#[must_use]
pub const fn double_door(
    through: crate::geom::Face,
    column: (i32, i32),
    other: (i32, i32),
) -> (u8, u8) {
    let (rx, rz) = through.right();
    // The other leaf is to this one's right: this is the left leaf.
    let left = (other.0 - column.0) * rx + (other.1 - column.1) * rz > 0;
    iron_door(through, if left { Hinge::Left } else { Hinge::Right })
}

/// The way a shut iron door of the palette is walked through (its `facing`), or `None` for any
/// other block: [`iron_door`] read backwards. The city's doors are shown to each party by packets,
/// so its map asks which of its blocks are doors.
#[must_use]
pub const fn iron_door_through(index: u8) -> Option<crate::geom::Face> {
    let n = if index == IRON_DOOR_LOWER || index == IRON_DOOR_UPPER {
        0
    } else if index >= IRON_DOOR_S_LOWER && index < ANDESITE_STAIRS_N {
        (index - IRON_DOOR_S_LOWER) / 2 + 1
    } else if index >= IRON_DOOR_RIGHT && index < ROAD {
        (index - IRON_DOOR_RIGHT) / 2
    } else {
        return None;
    };
    Some(match n {
        0 => crate::geom::Face::North,
        1 => crate::geom::Face::South,
        2 => crate::geom::Face::East,
        _ => crate::geom::Face::West,
    })
}

const FACINGS: [&str; 4] = ["north", "south", "east", "west"];

/// The facing offset of a palette group (north 0, south 1, east 2, west 3).
#[must_use]
pub const fn facing_offset(face: crate::geom::Face) -> u8 {
    match face {
        crate::geom::Face::North => 0,
        crate::geom::Face::South => 1,
        crate::geom::Face::East => 2,
        crate::geom::Face::West => 3,
    }
}

/// Pane face masks.
pub const PANE_NORTH: u8 = 1;
pub const PANE_EAST: u8 = 2;
pub const PANE_SOUTH: u8 = 4;
pub const PANE_WEST: u8 = 8;

/// Where a retextured block belongs: a level (and the sections that take its look), or reality
/// (the office).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Level(crate::geom::Level),
    Reality,
    /// Level 188, the city: not a grid but a function of position (`build::level188`).
    City,
    /// The ducts of the vents, in every level that has one: the one role is "the inside
    /// of a duct", never a room's wall, floor or ceiling.
    Ducts,
}

/// A vanilla block that the server pack draws with one of the demo's textures. The pack changes
/// the block everywhere on the server, so each such block has one role: it is used only where its
/// owner is, never elsewhere (test `each_retextured_block_has_one_role`).
pub struct Retexture {
    pub block: u8,
    pub owner: Owner,
    /// The texture's name in the `backrooms_demo` namespace (`block/<texture>.png`).
    pub texture: &'static str,
}

const fn rt(block: u8, level: crate::geom::Level, texture: &'static str) -> Retexture {
    Retexture {
        block,
        owner: Owner::Level(level),
        texture,
    }
}

const fn city(block: u8, texture: &'static str) -> Retexture {
    Retexture {
        block,
        owner: Owner::City,
        texture,
    }
}

const fn reality(block: u8, texture: &'static str) -> Retexture {
    Retexture {
        block,
        owner: Owner::Reality,
        texture,
    }
}

/// The forty-three retextured blocks. The last is the ducts' metal (`pack/vents-textures.cjs`; a
/// vent's cover is the iron trapdoor, which the pack draws by a texture of the game's own name).
/// The twenty before it are the city's: its concrete, its shut window, the painted sky and its
/// star, its corridors' wall, floor and ceiling (`pack/level188-textures.cjs`), then its ground,
/// columns, plinth and shutter (`pack/level188-ground-textures.cjs`). The first twenty-one: floor, wall and ceiling of each level and of reality, Level 37's
/// dirty pools, and Level 4's own (the wall's skirting row, the painted window, the exit sign off and
/// lit, the vending machine's two halves, the blinds, the camp's pinned note;
/// `pack/level4-textures.cjs`). Reality's three
/// textures are Level 0's own in an ordinary office's colours (`pack/office-textures.cjs`).
pub static RETEXTURES: [Retexture; 43] = {
    use crate::geom::Level::{L0, L4, L37};
    [
        rt(YELLOW_CONCRETE, L0, "broomsl0_floor"),
        rt(YELLOW_TERRACOTTA, L0, "broomsl0_wall"),
        rt(YELLOW_WOOL, L0, "broomsl0_ceiling"),
        rt(QUARTZ_BLOCK, L37, "broomsl37_floor"),
        rt(SMOOTH_QUARTZ, L37, "broomsl37_wall"),
        rt(WHITE_CONCRETE, L37, "broomsl37_ceiling"),
        rt(DARK_PRISMARINE, L37, "broomsl37_dark_floor"),
        rt(PORTHOLE, L37, "broomsl37_porthole"),
        rt(GRAY_CONCRETE, L4, "broomsl4_floor"),
        rt(LIGHT_GRAY_TERRACOTTA, L4, "broomsl4_wall"),
        rt(SMOOTH_STONE, L4, "broomsl4_ceiling"),
        rt(GRAY_TERRACOTTA, L4, "broomsl4_wall_trim"),
        rt(BLACK_TERRACOTTA, L4, "broomsl4_window"),
        rt(EXIT_SIGN_DARK, L4, "broomsl4_exit_dark"),
        rt(EXIT_SIGN_LIT, L4, "broomsl4_exit_lit"),
        rt(VENDING_TOP, L4, "broomsl4_vending_top"),
        rt(VENDING_BOTTOM, L4, "broomsl4_vending_bottom"),
        rt(BLINDS, L4, "broomsl4_blinds"),
        rt(NOTE_WALL, L4, "broomsl4_note"),
        reality(GRAY_WOOL, "office_floor"),
        reality(WHITE_TERRACOTTA, "office_wall"),
        reality(WHITE_WOOL, "office_ceiling"),
        city(TOWER_CONCRETE, "brooms188_concrete"),
        city(WINDOW_SHUT, "brooms188_window"),
        city(SKY, "brooms188_sky"),
        city(SKY_STAR, "brooms188_sky_star"),
        city(CITY_WALL, "brooms188_wall"),
        city(CITY_FLOOR, "brooms188_floor"),
        city(CITY_CEILING, "brooms188_ceiling"),
        city(ROAD, "brooms188_road"),
        city(ROAD_WORN, "brooms188_road_worn"),
        city(PAVEMENT, "brooms188_pavement"),
        city(KERB, "brooms188_kerb"),
        city(PAVING, "brooms188_paving"),
        city(PAVING_WORN, "brooms188_paving_worn"),
        city(LAWN, "brooms188_lawn"),
        city(LAWN_THIN, "brooms188_lawn_thin"),
        city(EARTH, "brooms188_earth"),
        city(COLUMN, "brooms188_column"),
        city(COLUMN_CAP, "brooms188_column_cap"),
        city(PLINTH, "brooms188_plinth"),
        city(SHUTTER, "brooms188_shutter"),
        Retexture {
            block: VENT_DUCT,
            owner: Owner::Ducts,
            texture: "brooms_duct",
        },
    ]
};

static FIXED: [Entry; 41] = [
    e("minecraft:air"),
    e("minecraft:yellow_terracotta"),
    e("minecraft:yellow_wool"),
    e("minecraft:ochre_froglight"),
    e("minecraft:lodestone"),
    p(
        "minecraft:oak_slab",
        &[("type", "bottom"), ("waterlogged", "false")],
    ),
    e("minecraft:quartz_block"),
    e("minecraft:smooth_quartz"),
    e("minecraft:white_concrete"),
    e("minecraft:dark_prismarine"),
    e("minecraft:prismarine"),
    p("minecraft:quartz_pillar", &[("axis", "y")]),
    p("minecraft:water", &[("level", "0")]),
    e("minecraft:sea_lantern"),
    e("minecraft:quartz_bricks"),
    e("minecraft:gray_concrete"),
    e("minecraft:light_gray_terracotta"),
    e("minecraft:smooth_stone"),
    e("minecraft:glowstone"),
    e("minecraft:polished_andesite"),
    p(
        "minecraft:black_stained_glass_pane",
        &[
            ("north", "false"),
            ("east", "false"),
            ("south", "false"),
            ("west", "false"),
            ("waterlogged", "false"),
        ],
    ),
    e("minecraft:black_stained_glass"),
    e("minecraft:light_gray_concrete"),
    e("minecraft:light_blue_stained_glass"),
    p(
        "minecraft:barrel",
        &[("facing", "north"), ("open", "false")],
    ),
    e("minecraft:bookshelf"),
    e("minecraft:cauldron"),
    e("minecraft:iron_block"),
    p(
        "minecraft:iron_trapdoor",
        &[
            ("facing", "north"),
            ("half", "bottom"),
            ("open", "false"),
            ("powered", "false"),
            ("waterlogged", "false"),
        ],
    ),
    e("minecraft:spruce_planks"),
    e("minecraft:cobweb"),
    e("minecraft:chiseled_quartz_block"),
    e("minecraft:polished_tuff"),
    p("minecraft:redstone_lamp", &[("lit", "false")]),
    p("minecraft:respawn_anchor", &[("charges", "0")]),
    p(
        "minecraft:iron_bars",
        &[
            ("north", "false"),
            ("east", "false"),
            ("south", "false"),
            ("west", "false"),
            ("waterlogged", "false"),
        ],
    ),
    e("minecraft:oak_planks"),
    e("minecraft:gray_wool"),
    e("minecraft:white_terracotta"),
    e("minecraft:yellow_concrete"),
    e("minecraft:calcite"),
];

/// The block name and properties of a palette index (owned, because the grouped entries are built).
#[must_use]
pub fn describe(index: u8) -> Option<(&'static str, Vec<(String, String)>)> {
    let owned = |props: &[(&str, &str)]| {
        props
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    };
    let i = usize::from(index);
    if let Some(entry) = FIXED.get(i) {
        return Some((entry.name, owned(entry.props)));
    }
    let facing = |base: u8| FACINGS[usize::from(index - base)].to_owned();
    match index {
        LEVER_N..DESK_N => Some((
            "minecraft:lever",
            vec![
                ("face".into(), "wall".into()),
                ("facing".into(), facing(LEVER_N)),
                ("powered".into(), "false".into()),
            ],
        )),
        DESK_N..CHAIR_N => Some((
            "minecraft:dark_oak_trapdoor",
            vec![
                ("facing".into(), facing(DESK_N)),
                ("half".into(), "top".into()),
                ("open".into(), "false".into()),
                ("powered".into(), "false".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        CHAIR_N..WHITE_PANE => Some((
            "minecraft:dark_oak_stairs",
            vec![
                ("facing".into(), facing(CHAIR_N)),
                ("half".into(), "bottom".into()),
                ("shape".into(), "straight".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        WHITE_PANE..IRON_BARS_EW => {
            let mask = index - WHITE_PANE;
            let side = |bit: u8| (mask & bit != 0).to_string();
            Some((
                "minecraft:white_stained_glass_pane",
                vec![
                    ("north".into(), side(PANE_NORTH)),
                    ("east".into(), side(PANE_EAST)),
                    ("south".into(), side(PANE_SOUTH)),
                    ("west".into(), side(PANE_WEST)),
                    ("waterlogged".into(), "false".into()),
                ],
            ))
        }
        IRON_BARS_EW => Some((
            "minecraft:iron_bars",
            vec![
                ("north".into(), "false".into()),
                ("east".into(), "true".into()),
                ("south".into(), "false".into()),
                ("west".into(), "true".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        LEVER_ON_N..REDSTONE_LAMP_LIT => Some((
            "minecraft:lever",
            vec![
                ("face".into(), "wall".into()),
                ("facing".into(), facing(LEVER_ON_N)),
                ("powered".into(), "true".into()),
            ],
        )),
        REDSTONE_LAMP_LIT => Some((
            "minecraft:redstone_lamp",
            vec![("lit".into(), "true".into())],
        )),
        IRON_BARS_NS => Some((
            "minecraft:iron_bars",
            vec![
                ("north".into(), "true".into()),
                ("east".into(), "false".into()),
                ("south".into(), "true".into()),
                ("west".into(), "false".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        RED_STAINED_GLASS => Some(("minecraft:red_stained_glass", Vec::new())),
        WHITE_WOOL => Some(("minecraft:white_wool", Vec::new())),
        CRAFTING_TABLE => Some(("minecraft:crafting_table", Vec::new())),
        FURNACE => Some((
            "minecraft:furnace",
            vec![
                ("facing".into(), "north".into()),
                ("lit".into(), "false".into()),
            ],
        )),
        LECTERN => Some((
            "minecraft:lectern",
            vec![
                ("facing".into(), "north".into()),
                ("has_book".into(), "false".into()),
                ("powered".into(), "false".into()),
            ],
        )),
        CARTOGRAPHY_TABLE => Some(("minecraft:cartography_table", Vec::new())),
        CHISELED_BOOKSHELF => {
            let mut props = vec![("facing".to_owned(), "north".to_owned())];
            props.extend((0..6).map(|i| (format!("slot_{i}_occupied"), "false".to_owned())));
            Some(("minecraft:chiseled_bookshelf", props))
        }
        BARRIER => Some((
            "minecraft:barrier",
            vec![("waterlogged".into(), "false".into())],
        )),
        RED_CARPET => Some(("minecraft:red_carpet", Vec::new())),
        RED_TERRACOTTA => Some(("minecraft:red_terracotta", Vec::new())),
        RED_WOOL => Some(("minecraft:red_wool", Vec::new())),
        MAGMA_BLOCK => Some(("minecraft:magma_block", Vec::new())),
        LIGHT_7 => Some((
            "minecraft:light",
            vec![
                ("level".into(), "7".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        IRON_DOOR_LOWER | IRON_DOOR_UPPER | OAK_DOOR_LOWER | OAK_DOOR_UPPER => {
            let name = if matches!(index, IRON_DOOR_LOWER | IRON_DOOR_UPPER) {
                "minecraft:iron_door"
            } else {
                "minecraft:oak_door"
            };
            let half = if matches!(index, IRON_DOOR_LOWER | OAK_DOOR_LOWER) {
                "lower"
            } else {
                "upper"
            };
            Some((
                name,
                vec![
                    ("facing".into(), "north".into()),
                    ("half".into(), half.into()),
                    ("hinge".into(), "left".into()),
                    ("open".into(), "false".into()),
                    ("powered".into(), "false".into()),
                ],
            ))
        }
        ANVIL => Some(("minecraft:anvil", vec![("facing".into(), "north".into())])),
        CHIPPED_ANVIL => Some((
            "minecraft:chipped_anvil",
            vec![("facing".into(), "north".into())],
        )),
        DAMAGED_ANVIL => Some((
            "minecraft:damaged_anvil",
            vec![("facing".into(), "north".into())],
        )),
        LANTERN | LANTERN_HANGING => Some((
            "minecraft:lantern",
            vec![
                ("hanging".into(), (index == LANTERN_HANGING).to_string()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        CHAIN => Some((
            "minecraft:iron_chain",
            vec![
                ("axis".into(), "y".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        POTTED_DEAD_BUSH => Some(("minecraft:potted_dead_bush", Vec::new())),
        BROWN_WOOL => Some(("minecraft:brown_wool", Vec::new())),
        LIGHT_GRAY_WOOL => Some(("minecraft:light_gray_wool", Vec::new())),
        SPRUCE_SLAB | DARK_OAK_SLAB => Some((
            if index == SPRUCE_SLAB {
                "minecraft:spruce_slab"
            } else {
                "minecraft:dark_oak_slab"
            },
            vec![
                ("type".into(), "bottom".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        SPRUCE_FENCE | DARK_OAK_FENCE => Some((
            if index == SPRUCE_FENCE {
                "minecraft:spruce_fence"
            } else {
                "minecraft:dark_oak_fence"
            },
            vec![
                ("east".into(), "false".into()),
                ("north".into(), "false".into()),
                ("south".into(), "false".into()),
                ("waterlogged".into(), "false".into()),
                ("west".into(), "false".into()),
            ],
        )),
        DARK_OAK_PLANKS => Some(("minecraft:dark_oak_planks", Vec::new())),
        TINTED_GLASS => Some(("minecraft:tinted_glass", Vec::new())),
        BLACK_CONCRETE => Some(("minecraft:black_concrete", Vec::new())),
        COMPOSTER => Some(("minecraft:composter", vec![("level".into(), "0".into())])),
        CYAN_WOOL => Some(("minecraft:cyan_wool", Vec::new())),
        BROWN_CARPET => Some(("minecraft:brown_carpet", Vec::new())),
        OAK_DOOR_OPEN_X_LOWER
        | OAK_DOOR_OPEN_X_UPPER
        | OAK_DOOR_OPEN_Z_LOWER
        | OAK_DOOR_OPEN_Z_UPPER => {
            let facing = if index <= OAK_DOOR_OPEN_X_UPPER {
                "east"
            } else {
                "south"
            };
            let half = if matches!(index, OAK_DOOR_OPEN_X_LOWER | OAK_DOOR_OPEN_Z_LOWER) {
                "lower"
            } else {
                "upper"
            };
            Some((
                "minecraft:oak_door",
                vec![
                    ("facing".into(), facing.into()),
                    ("half".into(), half.into()),
                    ("hinge".into(), "left".into()),
                    ("open".into(), "true".into()),
                    ("powered".into(), "false".into()),
                ],
            ))
        }
        MANILA_WALL => Some(("minecraft:birch_planks", Vec::new())),
        BROWN_TERRACOTTA => Some(("minecraft:brown_terracotta", Vec::new())),
        OAK_STAIRS_W | OAK_STAIRS_E => Some((
            "minecraft:oak_stairs",
            vec![
                (
                    "facing".into(),
                    if index == OAK_STAIRS_W {
                        "west"
                    } else {
                        "east"
                    }
                    .into(),
                ),
                ("half".into(), "bottom".into()),
                ("shape".into(), "straight".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        OAK_STAIRS_S => Some((
            "minecraft:oak_stairs",
            vec![
                ("facing".into(), "south".into()),
                ("half".into(), "bottom".into()),
                ("shape".into(), "straight".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        BLACK_WOOL => Some(("minecraft:black_wool", Vec::new())),
        SMOOTH_SANDSTONE => Some(("minecraft:smooth_sandstone", Vec::new())),
        SANDSTONE_ARCH_W | SANDSTONE_ARCH_E => Some((
            "minecraft:smooth_sandstone_stairs",
            vec![
                (
                    "facing".into(),
                    if index == SANDSTONE_ARCH_W {
                        "west"
                    } else {
                        "east"
                    }
                    .into(),
                ),
                ("half".into(), "top".into()),
                ("shape".into(), "straight".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        PEARLESCENT_FROGLIGHT => Some((
            "minecraft:pearlescent_froglight",
            vec![("axis".into(), "y".into())],
        )),
        GRAY_TERRACOTTA => Some(("minecraft:gray_terracotta", Vec::new())),
        BLACK_TERRACOTTA => Some(("minecraft:black_terracotta", Vec::new())),
        EXIT_SIGN_DARK => Some(("minecraft:green_terracotta", Vec::new())),
        EXIT_SIGN_LIT => Some(("minecraft:lime_concrete", Vec::new())),
        VENDING_TOP => Some(("minecraft:cyan_terracotta", Vec::new())),
        VENDING_BOTTOM => Some(("minecraft:blue_terracotta", Vec::new())),
        BLINDS => Some(("minecraft:light_blue_terracotta", Vec::new())),
        GLASS => Some(("minecraft:glass", Vec::new())),
        IRON_DOOR_S_LOWER..ANDESITE_STAIRS_N => {
            let n = index - IRON_DOOR_S_LOWER;
            Some((
                "minecraft:iron_door",
                vec![
                    ("facing".into(), FACINGS[usize::from(n / 2) + 1].to_owned()),
                    (
                        "half".into(),
                        if n % 2 == 0 { "lower" } else { "upper" }.into(),
                    ),
                    ("hinge".into(), "left".into()),
                    ("open".into(), "false".into()),
                    ("powered".into(), "false".into()),
                ],
            ))
        }
        IRON_DOOR_RIGHT..ROAD => {
            let n = index - IRON_DOOR_RIGHT;
            Some((
                "minecraft:iron_door",
                vec![
                    ("facing".into(), FACINGS[usize::from(n / 2)].to_owned()),
                    (
                        "half".into(),
                        if n % 2 == 0 { "lower" } else { "upper" }.into(),
                    ),
                    ("hinge".into(), "right".into()),
                    ("open".into(), "false".into()),
                    ("powered".into(), "false".into()),
                ],
            ))
        }
        ANDESITE_STAIRS_N | ANDESITE_STAIRS_S => Some((
            "minecraft:polished_andesite_stairs",
            vec![
                (
                    "facing".into(),
                    if index == ANDESITE_STAIRS_N {
                        "north"
                    } else {
                        "south"
                    }
                    .into(),
                ),
                ("half".into(), "bottom".into()),
                ("shape".into(), "straight".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        OBSERVER => Some((
            "minecraft:observer",
            vec![
                ("facing".into(), "south".into()),
                ("powered".into(), "false".into()),
            ],
        )),
        LADDER => Some((
            "minecraft:ladder",
            vec![
                ("facing".into(), "south".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        LIGHT_BLUE_CONCRETE => Some(("minecraft:light_blue_concrete", Vec::new())),
        ANDESITE => Some(("minecraft:andesite", Vec::new())),
        MOSS_BLOCK => Some(("minecraft:moss_block", Vec::new())),
        WINDOW_SHUT => Some(("minecraft:brown_concrete", Vec::new())),
        SKY_STAR => Some(("minecraft:purple_concrete", Vec::new())),
        CITY_FLOOR => Some(("minecraft:pink_concrete", Vec::new())),
        CITY_CEILING => Some(("minecraft:pink_wool", Vec::new())),
        SHROOMLIGHT => Some(("minecraft:shroomlight", Vec::new())),
        STRIPPED_BIRCH_WOOD => Some((
            "minecraft:stripped_birch_wood",
            vec![("axis".into(), "y".into())],
        )),
        CITY_WALL => Some(("minecraft:pink_terracotta", Vec::new())),
        SKY => Some(("minecraft:blue_concrete", Vec::new())),
        WHITE_GLASS => Some(("minecraft:white_stained_glass", Vec::new())),
        QUARTZ_SLAB_BOTTOM | QUARTZ_SLAB_TOP => Some((
            "minecraft:smooth_quartz_slab",
            vec![
                (
                    "type".into(),
                    if index == QUARTZ_SLAB_TOP {
                        "top".into()
                    } else {
                        "bottom".into()
                    },
                ),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        LADDER_WET => Some((
            "minecraft:ladder",
            vec![
                ("facing".into(), "south".into()),
                ("waterlogged".into(), "true".into()),
            ],
        )),
        PORTHOLE => Some(("minecraft:cyan_concrete", Vec::new())),
        VENT_DUCT => Some(("minecraft:orange_terracotta", Vec::new())),
        ROAD => Some(("minecraft:terracotta", Vec::new())),
        ROAD_WORN => Some(("minecraft:magenta_concrete", Vec::new())),
        PAVEMENT => Some(("minecraft:orange_concrete", Vec::new())),
        KERB => Some(("minecraft:lime_terracotta", Vec::new())),
        PAVING => Some(("minecraft:green_concrete", Vec::new())),
        PAVING_WORN => Some(("minecraft:magenta_terracotta", Vec::new())),
        LAWN => Some(("minecraft:green_wool", Vec::new())),
        LAWN_THIN => Some(("minecraft:lime_wool", Vec::new())),
        EARTH => Some(("minecraft:orange_wool", Vec::new())),
        COLUMN => Some(("minecraft:magenta_wool", Vec::new())),
        COLUMN_CAP => Some(("minecraft:purple_wool", Vec::new())),
        PLINTH => Some(("minecraft:blue_wool", Vec::new())),
        SHUTTER => Some(("minecraft:light_blue_wool", Vec::new())),
        NOTE_WALL => Some(("minecraft:purple_terracotta", Vec::new())),
        HALL_LIGHT_OFF => Some(("minecraft:polished_diorite", Vec::new())),
        PARTITION..WORKTOP => {
            let (name, base) = if index < PARTITION_TOP {
                ("minecraft:light_gray_stained_glass_pane", PARTITION)
            } else {
                ("minecraft:gray_stained_glass_pane", PARTITION_TOP)
            };
            let mask = index - base;
            let side = |bit: u8| (mask & bit != 0).to_string();
            Some((
                name,
                vec![
                    ("north".into(), side(PANE_NORTH)),
                    ("east".into(), side(PANE_EAST)),
                    ("south".into(), side(PANE_SOUTH)),
                    ("west".into(), side(PANE_WEST)),
                    ("waterlogged".into(), "false".into()),
                ],
            ))
        }
        WORKTOP => Some((
            "minecraft:pale_oak_trapdoor",
            vec![
                ("facing".into(), "north".into()),
                ("half".into(), "top".into()),
                ("open".into(), "false".into()),
                ("powered".into(), "false".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        PEDESTAL => Some(("minecraft:fletching_table", Vec::new())),
        COMPUTER_N..=COMPUTER_W => Some((
            "minecraft:dried_ghast",
            vec![
                ("facing".into(), facing(COMPUTER_N)),
                ("hydration".into(), "0".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        LIGHT_11 => Some((
            "minecraft:light",
            vec![
                ("level".into(), "11".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        LIGHT_15 => Some((
            "minecraft:light",
            vec![
                ("level".into(), "15".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        GRASS_TUFT => Some(("minecraft:short_dry_grass", Vec::new())),
        MELON => Some(("minecraft:melon", Vec::new())),
        STRIPPED_DARK_OAK_WOOD => Some((
            "minecraft:stripped_dark_oak_wood",
            vec![("axis".into(), "y".into())],
        )),
        TASK_CHAIR_N..=TASK_CHAIR_W => Some((
            "minecraft:polished_blackstone_stairs",
            vec![
                ("facing".into(), facing(TASK_CHAIR_N)),
                ("half".into(), "bottom".into()),
                ("shape".into(), "straight".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        TABLE_TOP | TABLE_TOP_NS => Some((
            "minecraft:birch_trapdoor",
            vec![
                (
                    "facing".into(),
                    if index == TABLE_TOP { "north" } else { "east" }.into(),
                ),
                ("half".into(), "bottom".into()),
                ("open".into(), "false".into()),
                ("powered".into(), "false".into()),
                ("waterlogged".into(), "false".into()),
            ],
        )),
        _ => None,
    }
}

/// The block (type, as Bukkit's `getType` compares it) of a palette index: grouped variants share one.
#[must_use]
pub const fn kind(index: u8) -> u8 {
    match index {
        LEVER_N..DESK_N | LEVER_ON_N..REDSTONE_LAMP_LIT => LEVER_N,
        DESK_N..CHAIR_N => DESK_N,
        CHAIR_N..WHITE_PANE => CHAIR_N,
        WHITE_PANE..IRON_BARS_EW => WHITE_PANE,
        IRON_BARS_EW | IRON_BARS_NS => IRON_BARS,
        REDSTONE_LAMP_LIT => REDSTONE_LAMP,
        OAK_DOOR_OPEN_X_LOWER..=OAK_DOOR_OPEN_Z_UPPER => OAK_DOOR_OPEN_X_LOWER,
        OAK_STAIRS_W | OAK_STAIRS_E => OAK_STAIRS_S,
        SANDSTONE_ARCH_E => SANDSTONE_ARCH_W,
        TABLE_TOP_NS => TABLE_TOP,
        PARTITION..PARTITION_TOP => PARTITION,
        PARTITION_TOP..WORKTOP => PARTITION_TOP,
        TASK_CHAIR_N..=TASK_CHAIR_W => TASK_CHAIR_N,
        COMPUTER_N..=COMPUTER_W => COMPUTER_N,
        _ => index,
    }
}

/// Whether a right click on this block of the levels would change the shared world, so that
/// another group saw it: a container a player fills (barrel, furnace, chiseled
/// bookshelf, cauldron, lectern), a lever that flips, a desk's trapdoor that opens, an anchor
/// that charges. The game's own levers, nodes and stations answer before this; for anyone but a
/// builder the click is cancelled. A crafting or cartography table changes nothing and stays.
#[must_use]
pub const fn changes_the_world(index: u8) -> bool {
    matches!(
        index,
        BARREL
            | CAULDRON
            | RESPAWN_ANCHOR
            | FURNACE
            | LECTERN
            | CHISELED_BOOKSHELF
            | LEVER_N..CHAIR_N
            | LEVER_ON_N..REDSTONE_LAMP_LIT
            | OAK_DOOR_OPEN_X_LOWER..=OAK_DOOR_OPEN_Z_UPPER
            | TABLE_TOP
            | TABLE_TOP_NS
            | WORKTOP
    )
}

/// Whether a player walks through this block at body height: air, a tuft of grass, invisible light,
/// and the Manila Room's open doors (their leaf stands at the block's side).
#[must_use]
pub const fn passable(index: u8) -> bool {
    matches!(
        index,
        AIR | OAK_DOOR_OPEN_X_LOWER..=OAK_DOOR_OPEN_Z_UPPER | GRASS_TUFT | LIGHT_11 | LIGHT_15
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every block a right click would change for everyone is one the game cancels; plain
    /// blocks and the tables are not.
    #[test]
    fn the_blocks_a_click_would_change() {
        for index in [
            BARREL,
            FURNACE,
            LECTERN,
            CHISELED_BOOKSHELF,
            CAULDRON,
            RESPAWN_ANCHOR,
        ] {
            assert!(changes_the_world(index), "{index}");
        }
        for index in LEVER_N..CHAIR_N {
            assert!(changes_the_world(index), "lever or desk {index}");
        }
        for index in LEVER_ON_N..REDSTONE_LAMP_LIT {
            assert!(changes_the_world(index), "pulled lever {index}");
        }
        for index in [TABLE_TOP, TABLE_TOP_NS, WORKTOP] {
            assert!(
                changes_the_world(index),
                "a table's or a worktop's top {index}"
            );
        }
        for index in [
            YELLOW_CONCRETE,
            CRAFTING_TABLE,
            CARTOGRAPHY_TABLE,
            IRON_TRAPDOOR,
            REDSTONE_LAMP,
            REDSTONE_LAMP_LIT,
            CHAIR_N,
            PEDESTAL,
            TASK_CHAIR_N,
            COMPUTER_N,
            PARTITION,
            PARTITION_TOP + 15,
        ] {
            assert!(!changes_the_world(index), "{index}");
        }
    }

    #[test]
    fn every_index_has_one_distinct_state() {
        let mut seen = std::collections::HashSet::new();
        for i in 0..u8::try_from(COUNT).unwrap() {
            let (name, props) = describe(i).unwrap_or_else(|| panic!("index {i}"));
            assert!(
                seen.insert(format!("{name}{props:?}")),
                "duplicate {name} {props:?}"
            );
        }
        assert!(describe(u8::try_from(COUNT).unwrap()).is_none());
        assert_eq!(FIXED.len(), usize::from(LEVER_N));
    }

    /// Every block the palette names is a block of the server's Minecraft version, with properties
    /// and values it has, by the SDK's own offline lists.
    #[test]
    fn every_block_name_is_a_vanilla_block() {
        for i in 0..u8::try_from(COUNT).unwrap() {
            let (name, props) = describe(i).unwrap();
            let props: Vec<String> = props.iter().map(|(k, v)| format!("{k}={v}")).collect();
            let state = format!("{name}[{}]", props.join(","));
            if let Err(e) = strawberry_plugin_api::BlockType::check_state(&state) {
                panic!("palette index {i}: {e}");
            }
        }
    }

    #[test]
    fn kinds_group_the_variants() {
        assert_eq!(kind(LEVER_N + 3), LEVER_N);
        assert_eq!(kind(WHITE_PANE + 15), WHITE_PANE);
        assert_eq!(kind(PARTITION + 15), PARTITION);
        assert_eq!(kind(PARTITION_TOP), PARTITION_TOP);
        assert_eq!(kind(PARTITION_TOP + 15), PARTITION_TOP);
        assert_eq!(kind(TASK_CHAIR_W), TASK_CHAIR_N);
        assert_eq!(kind(COMPUTER_W), COMPUTER_N);
        assert_eq!(kind(BARREL), BARREL);
    }
}
