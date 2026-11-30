//! The doors (`design/game.md`, "Doors"): every door block of every level, of the
//! office and the sections, of the city and of Level 0's outskirts, read from the built world.
//!
//! The rule the game follows (the game's own `blockstates/iron_door.json` and door models; the
//! Minecraft wiki's Door page: "a door facing east occupies the west part of its block when
//! closed", "the side the hinge is on (when facing the same direction as the door's inside)"):
//!
//! - A shut door's leaf sits at the edge of its block **opposite** to `facing`. `facing` is the
//!   way one walks through the door from the side the leaf is on.
//! - `hinge` is the side the hinge is on for somebody who looks along `facing`: left of north is
//!   west, of east north, of south east, of west south. The handle is on the other side.
//! - An open door has turned a quarter about its hinge: its leaf lies along the block's edge on
//!   the hinge's side.
//!
//! What the maps must hold: the leaf is on the side a party comes from; two doors side by side
//! are hinged on their outer sides, so the handles meet in the middle; a door's two halves agree.

use std::collections::{HashMap, HashSet};

use super::vents::Cell;
use super::*;
use crate::geom::{FLOOR_Y, Face, L4_EXITS, Level};
use crate::palette::*;

fn template() -> &'static Template {
    static T: std::sync::OnceLock<Template> = std::sync::OnceLock::new();
    T.get_or_init(Template::build)
}

/// The built world as a party sees it before it opens a door: the city's doors are not blocks of
/// the world but shown to each party (`level188::door_leaf`).
fn at((x, y, z): Cell) -> u8 {
    level188::door_leaf(x, y, z).unwrap_or_else(|| template().block_at(x, y, z))
}

/// What a door block says of itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct State {
    iron: bool,
    facing: Face,
    lower: bool,
    left: bool,
    open: bool,
}

fn state(b: u8) -> Option<State> {
    let (name, props) = describe(b)?;
    if !name.ends_with("_door") {
        return None;
    }
    let prop = |k: &str| {
        props
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.as_str())
            .unwrap_or_else(|| panic!("{name} without {k}"))
    };
    Some(State {
        iron: name == "minecraft:iron_door",
        facing: match prop("facing") {
            "north" => Face::North,
            "south" => Face::South,
            "east" => Face::East,
            _ => Face::West,
        },
        lower: prop("half") == "lower",
        left: prop("hinge") == "left",
        open: prop("open") == "true",
    })
}

/// The block to the right of somebody who looks along `f`.
const fn right(f: Face) -> (i32, i32) {
    (-f.dz(), f.dx())
}

/// Nothing is in the block: air, a light, or an open door (the Manila Room's entry is two open
/// doors, one behind the other).
fn free(c: Cell) -> bool {
    passable(at(c))
        || describe(at(c))
            .is_none_or(|(name, _)| name == "minecraft:air" || name == "minecraft:light")
}

/// A place somebody stands in: nothing at his feet and at his head.
fn open((x, y, z): Cell) -> bool {
    free((x, y, z)) && free((x, y + 1, z))
}

/// A room's side of a door: nothing at head height. (A wall is two high at least; a case or a
/// desk may stand before a locked door, as in the Arrival Tower's tenth storey.)
fn room((x, y, z): Cell) -> bool {
    free((x, y + 1, z))
}

/// Every door of the built world: the lower half's block and what it says. The two halves of
/// each agree, and no half stands alone.
fn doors() -> &'static HashMap<Cell, State> {
    static DOORS: std::sync::OnceLock<HashMap<Cell, State>> = std::sync::OnceLock::new();
    DOORS.get_or_init(|| {
        let t = template();
        let mut halves: Vec<(Cell, State)> = Vec::new();
        // The levels, the office and the sections.
        for g in t.grids() {
            for x in 0..g.width {
                for z in 0..g.length {
                    for y in g.min_y..g.min_y + g.height {
                        if let Some(s) = state(g.get(x, y, z)) {
                            halves.push(((x + g.origin_x, y, z + g.origin_z), s));
                        }
                    }
                }
            }
        }
        // The city: a door stands on a storey's floor, in its first two blocks.
        let b = level188::BOX;
        for k in 0..=(level188::TOP_Y - level188::STREET_Y) / level188::STOREY {
            for y in [level188::floor_y(k) + 1, level188::floor_y(k) + 2] {
                for x in b[0]..=b[2] {
                    for z in b[1]..=b[3] {
                        if let Some(s) = state(at((x, y, z))) {
                            halves.push(((x, y, z), s));
                        }
                    }
                }
            }
        }
        // Level 0's outskirts: the Manila Room.
        let b = crate::manila::BOX;
        for x in b[0]..=b[2] {
            for z in b[1]..=b[3] {
                for y in FLOOR_Y + 1..=FLOOR_Y + 3 {
                    if let Some(s) = state(t.block_at(x, y, z)) {
                        halves.push(((x, y, z), s));
                    }
                }
            }
        }
        let all: HashMap<Cell, State> = halves.iter().copied().collect();
        let mut lowers = HashMap::new();
        for ((x, y, z), s) in halves {
            if s.lower {
                let upper = all.get(&(x, y + 1, z)).copied();
                assert_eq!(
                    upper,
                    Some(State { lower: false, ..s }),
                    "the door at {x} {y} {z}: its upper half"
                );
                lowers.insert((x, y, z), s);
            } else {
                assert!(
                    all.get(&(x, y - 1, z)).is_some_and(|l| l.lower),
                    "an upper half alone at {x} {y} {z}"
                );
            }
        }
        lowers
    })
}

/// The door beside a door, to its right (`1`) or its left (`-1`), in the same wall.
fn beside((x, y, z): Cell, s: State, way: i32) -> Option<State> {
    let (rx, rz) = right(s.facing);
    doors()
        .get(&(x + way * rx, y, z + way * rz))
        .copied()
        .filter(|n| n.facing == s.facing && n.open == s.open)
}

/// The world has the doors the designs name, and no others: Level 4's two locked stair doors and
/// four exits, the city's locked doors (the towers' niches at the street, the Arrival Tower's
/// corridors, the ring's corridor), the Manila Room's five open ones. Level 0's dead man's door
/// is never built (the game shows it to a party; `the_dead_mans_door_...`). Level 37 has none.
#[test]
fn the_world_has_the_doors_the_designs_name() {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for (&(x, _, z), s) in doors() {
        let inside = |b: [i32; 4]| x >= b[0] && x <= b[2] && z >= b[1] && z <= b[3];
        let level = Level::ALL
            .iter()
            .find(|l| inside([l.min_x(), l.min_z(), l.max_x(), l.max_z()]));
        let site = if level188::contains(x, z) {
            "the city"
        } else if inside(crate::manila::BOX) {
            "the Manila Room"
        } else {
            match level {
                Some(Level::L0) => "Level 0",
                Some(Level::L4) => "Level 4",
                Some(Level::L37) => "Level 37",
                Some(Level::L188) => "the city",
                None => "elsewhere",
            }
        };
        assert_eq!(
            s.iron,
            site != "the Manila Room",
            "{site}: iron doors are locked ones, the Manila Room's are oak and open"
        );
        assert_eq!(s.open, !s.iron, "{site} at {x} {z}");
        *count.entry(site).or_default() += 1;
    }
    let mut count: Vec<(&str, usize)> = count.into_iter().collect();
    count.sort_unstable();
    // The city's are the map's own list, two leaves a door (every door has a room
    // behind it and no door stands alone).
    assert_eq!(
        count,
        [
            ("Level 4", 12),
            ("the Manila Room", 5),
            ("the city", 2 * level188::doors().len())
        ]
    );
}

/// The leaf of every shut door is on the side a party comes from: in front of the leaf is a
/// room or a corridor, not a wall. Where there is one on both sides, the door is one of Level 4's
/// exits, and its leaf is on the arm's side (a party comes along the arm; the dark lobby is
/// behind the door), or one of the ring's locked doors into a room behind the courtyard's windows.
#[test]
fn every_shut_doors_leaf_is_on_the_side_a_party_comes_from() {
    let l4 = Level::L4;
    let exits: HashMap<(i32, i32), Face> = L4_EXITS
        .iter()
        .flat_map(|e| {
            e.door
                .iter()
                .map(move |&(x, z)| ((x + l4.min_x(), z + l4.min_z()), e.face))
        })
        .collect();
    let mut both = HashSet::new();
    for (&(x, y, z), s) in doors().iter().filter(|(_, s)| !s.open) {
        let f = s.facing;
        let near = (x - f.dx(), y, z - f.dz());
        let far = (x + f.dx(), y, z + f.dz());
        assert!(
            room(near),
            "the door at {x} {y} {z} (facing {}): its leaf is at the far side, no room is \
             before it at {near:?}",
            f.name()
        );
        // Every door of the city has its room behind it; its leaf is on the side of the
        // street or the corridor.
        if level188::contains(x, z) {
            assert!(room(far), "the city's door at {x} {y} {z}: no room behind it");
        } else if room(far) {
            assert_eq!(
                exits.get(&(x, z)),
                Some(&f),
                "the door at {x} {y} {z} has a place on both sides and is no exit of Level 4, or \
                 its leaf is not on the arm's side"
            );
            both.insert((x, z));
        }
    }
    assert_eq!(both.len(), exits.len(), "every exit's door was met");
}

/// A door is set in its wall the way a building's door is: the wall closes over its upper half,
/// and where a door stands at the back of a shallow recess (its flanks walls one block out, the
/// space opening beyond them) the recess is closed over the door's height as well. So no hole of
/// air is over a door anywhere.
#[test]
fn no_air_is_over_a_door() {
    let solid = |c: Cell| !free(c);
    let mut recesses = 0;
    for (&(x, y, z), &s) in doors() {
        assert!(
            solid((x, y + 2, z)),
            "the door at {x} {y} {z}: air over it in its wall"
        );
        let f = s.facing;
        let (rx, rz) = right(f);
        // The door's place along its wall: this leaf and the other leaf of its pair.
        let lo = if beside((x, y, z), s, -1).is_some() {
            -1
        } else {
            0
        };
        let hi = if beside((x, y, z), s, 1).is_some() {
            1
        } else {
            0
        };
        // A row of cells `out` blocks out from the wall on the door's near side.
        let row = |out: i32, o: i32| (x + o * rx - out * f.dx(), z + o * rz - out * f.dz());
        let walled = |(cx, cz): (i32, i32)| solid((cx, y, cz)) && solid((cx, y + 1, cz));
        let flanked = |out: i32| walled(row(out, lo - 1)) && walled(row(out, hi + 1));
        if flanked(1) && !flanked(2) {
            recesses += 1;
            for o in lo..=hi {
                let (cx, cz) = row(1, o);
                assert!(
                    solid((cx, y + 2, cz)),
                    "the door at {x} {y} {z} (facing {}): its recess is open above at {cx} {}                      {cz}",
                    f.name(),
                    y + 2
                );
            }
        }
    }
    eprintln!("doors at the back of a recess: {recesses}");
}

/// Two doors side by side are one double door: hinged on the outer sides, so that the handles
/// meet in the middle. No three stand in a row. A door alone may be hinged on either side.
#[test]
fn a_double_doors_handles_meet_in_the_middle() {
    let (mut pairs, mut alone) = (0, 0);
    for (&c, &s) in doors() {
        match (beside(c, s, -1), beside(c, s, 1)) {
            (None, None) => alone += 1,
            (Some(_), Some(_)) => panic!("three doors in a row at {c:?}"),
            // The other leaf is to this one's right: this is the left leaf.
            (None, Some(other)) => {
                assert!(
                    s.left && !other.left,
                    "the double door at {c:?} (facing {}): the left leaf is hinged left, the \
                     right leaf right",
                    s.facing.name()
                );
                pairs += 1;
            }
            (Some(other), None) => assert!(
                !s.left && other.left,
                "the double door at {c:?} (facing {}): the right leaf is hinged right, the left \
                 leaf left",
                s.facing.name()
            ),
        }
    }
    // Level 4's six and the city's double doors; the Manila Room's five doors stand alone, and
    // none of the city's does any more (a door stands where its room is).
    assert_eq!(
        (pairs, alone),
        (6 + level188::doors().len(), 5),
        "double doors, and doors alone"
    );
}

/// An open door has turned about its hinge and lies along the edge of its block on the hinge's
/// side: there the doorway's jamb stands, and the way through is free.
#[test]
fn an_open_door_lies_against_its_jamb() {
    for (&(x, y, z), s) in doors().iter().filter(|(_, s)| s.open) {
        let (rx, rz) = right(s.facing);
        let side = if s.left { -1 } else { 1 };
        let jamb = (x + side * rx, y, z + side * rz);
        assert!(
            !open(jamb),
            "the open door at {x} {y} {z}: its leaf lies in the way, no jamb at {jamb:?}"
        );
        let f = s.facing;
        assert!(
            open((x - f.dx(), y, z - f.dz())) && open((x + f.dx(), y, z + f.dz())),
            "the open door at {x} {y} {z}: the way through it"
        );
    }
}

/// Level 0's dead man's door is not built: the game shows the palette's first iron door to a
/// party that has seen it. It stands in the room's south wall, a party comes from the south,
/// outside the room, so the door looks north and its leaf is at the block's south edge.
#[test]
fn the_dead_mans_doors_leaf_is_outside_the_room() {
    let (x, z) = crate::places::DEAD_DOOR;
    let room = crate::places::DEAD_ROOM;
    assert_eq!(z, room[3], "the door is in the south wall");
    let (lower, upper) = (
        state(IRON_DOOR_LOWER).unwrap(),
        state(IRON_DOOR_UPPER).unwrap(),
    );
    assert_eq!(
        lower,
        State {
            iron: true,
            facing: Face::North,
            lower: true,
            left: true,
            open: false
        }
    );
    assert_eq!(
        upper,
        State {
            lower: false,
            ..lower
        }
    );
    // Outside, south of the door, a party stands; the wall beside the door is the room's.
    assert!(open((x, FLOOR_Y + 1, z + 1)), "the place before the door");
    assert!(!open((x - 1, FLOOR_Y + 1, z)) && !open((x + 1, FLOOR_Y + 1, z)));
}
