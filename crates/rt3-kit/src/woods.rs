//! The original's woods: which tree each one of a cell is, and where in the
//! cell it stands (`docs/evidence/woods-v1.md`).
//!
//! A map says for a cell how many trees it has and of which wood
//! ([`crate::trees::stands`]). The rest the program makes up when it starts,
//! from two fixed seeds, so it is the same in every game: a table of kinds
//! (`0x004539f0`) and four of places (`0x00454790`). Made here by the same steps,
//! the tables are equal to those of the running program.

/// The woods (`0x005ef3e0`): the kinds of tree in each and their shares.
#[rustfmt::skip]
const WOODS: [&[(&str, f32)]; 28] = [
    &[("decid1", 1.0), ("decid2", 1.0), ("decid3", 1.0), ("decid4", 1.0), ("decid5", 1.0), ("decid6", 1.0), ("decid7", 1.0), ("decid8", 1.0)],
    &[("fir1", 1.0), ("pine1", 1.0), ("spruce1", 1.0), ("spruce2", 1.0)],
    &[("bush1", 0.5), ("bush2", 0.5), ("bush3", 0.4), ("bush4", 0.4), ("cypress", 0.3), ("dead1", 0.5), ("dead2", 0.4), ("decid2", 1.5), ("decid3", 1.1), ("decid4", 1.5), ("decid5", 0.5), ("decid6", 1.5), ("decid7", 1.2), ("decid8", 0.5), ("granite", 0.3), ("stump", 0.7)],
    &[("bush1", 0.2), ("bush2", 0.2), ("bush3", 0.4), ("bush4", 0.4), ("cypress", 0.2), ("dead1", 0.4), ("dead2", 0.3), ("decid1", 1.0), ("decid2", 0.5), ("decid3", 0.6), ("decid4", 1.5), ("decid5", 1.0), ("decid6", 0.5), ("decid7", 0.7), ("decid8", 1.0), ("granite", 0.3), ("stump", 0.4)],
    &[("bush3", 0.4), ("bush4", 0.4), ("cypress", 0.2), ("decid1", 1.0), ("decid3", 0.6), ("decid4", 1.5), ("decid5", 1.0), ("decid6", 0.2), ("decid7", 0.7), ("decid8", 1.0), ("granite", 0.3), ("stump", 0.3)],
    &[("bush3", 0.3), ("bush4", 0.3), ("dead1", 0.2), ("decid2", 0.2), ("decid8", 0.2), ("fir1", 1.0), ("pine1", 1.0), ("spruce1", 0.6), ("spruce2", 1.5), ("stump", 0.3)],
    &[("dead1", 0.3), ("decid2", 0.2), ("decid3", 0.2), ("fir1", 0.5), ("granite", 0.3), ("pine1", 0.5), ("spruce1", 1.0), ("spruce2", 1.0)],
    &[("cypress", 0.2), ("decid1", 0.5), ("decid3", 0.3), ("decid4", 0.5), ("decid5", 0.5), ("decid8", 0.4), ("fir1", 0.5), ("granite", 0.3), ("pine1", 0.5), ("spruce1", 0.2), ("spruce2", 0.2), ("bush3", 0.2), ("bush4", 0.2), ("dead1", 0.1)],
    &[("bush3", 0.3), ("bush4", 0.3), ("cypress", 1.3), ("dead1", 0.3), ("decid1", 1.0), ("decid2", 0.2), ("decid4", 0.6), ("decid5", 0.6), ("orange1", 0.4), ("palm1", 0.6), ("rubber", 0.8)],
    &[("bush1", 0.2), ("bush2", 0.2), ("bush3", 0.3), ("bush4", 0.3), ("cypress", 1.0), ("decid1", 0.5), ("decid5", 0.5), ("orange1", 0.3), ("palm1", 1.0), ("palm2", 1.0), ("rubber", 0.6), ("sandstone", 0.1)],
    &[("bush3", 0.2), ("bush4", 0.2), ("dead2", 0.2), ("orange1", 0.3), ("palm1", 1.0), ("palm2", 1.0), ("rubber", 0.2), ("sandstone", 0.3)],
    &[("bush1", 1.0), ("bush2", 1.0), ("dead1", 0.7), ("dead2", 2.0), ("decid2", 0.1), ("decid6", 0.1), ("stump", 0.3)],
    &[("bush1", 0.5), ("bush2", 0.5), ("cactus1", 2.0), ("cactus2", 2.0), ("cactus3", 2.0), ("dead2", 0.5), ("sandstone", 0.4)],
    &[("bush1", 1.0), ("bush2", 1.0), ("bush3", 0.3), ("bush4", 0.3), ("dead1", 0.2), ("dead2", 0.2), ("decid2", 0.2), ("decid3", 0.2), ("decid6", 0.2), ("sandstone", 0.2), ("stump", 0.3)],
    &[("bush1", 0.3), ("bush2", 0.3), ("bush3", 1.0), ("bush4", 1.0), ("dead1", 0.2), ("dead2", 0.2), ("decid4", 0.2), ("decid5", 0.2), ("decid7", 0.2), ("granite", 0.2), ("stump", 0.3)],
    &[("bush1", 1.0), ("bush2", 1.0), ("bush3", 1.0), ("bush4", 1.0)],
    &[("sandstone", 1.0)],
    &[("granite", 1.0)],
    &[("cypress", 0.6), ("decid1", 0.5), ("decid3", 0.3), ("decid4", 0.5), ("decid5", 0.5), ("decid8", 0.4), ("bush3", 0.3), ("bush4", 0.3), ("dead1", 0.2)],
    &[("bush3", 0.4), ("bush4", 0.4), ("cypress", 1.3), ("dead1", 0.3), ("decid1", 1.0), ("decid4", 0.6), ("decid5", 0.6), ("orange1", 0.4), ("rubber", 0.8)],
    &[("rubber", 1.0)],
    &[("wheat1", 1.0)],
    &[("sugar", 1.0)],
    &[("rice", 1.0)],
    &[("cotton", 1.0)],
    &[("corn", 1.0)],
    &[("coffee", 1.0)],
    &[("orange1", 1.0)],
];

/// Which of the four sets of places a wood has (`0x005ef3e4`): anywhere for the
/// wild ones, in rows for what is planted.
#[rustfmt::skip]
const PLACES: [u8; 28] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 1, 1, 3, 1, 1, 2, 2];

/// The share of the seven sizes at each of the seven ages of a wood.
#[rustfmt::skip]
const SIZES: [[f32; 7]; 7] = [
    [0.5, 0.3, 0.2, 0.0, 0.0, 0.0, 0.0],
    [0.2, 0.4, 0.4, 0.0, 0.0, 0.0, 0.0],
    [0.2, 0.25, 0.35, 0.2, 0.0, 0.0, 0.0],
    [0.0, 0.2, 0.25, 0.35, 0.2, 0.0, 0.0],
    [0.0, 0.0, 0.2, 0.25, 0.35, 0.2, 0.0],
    [0.0, 0.0, 0.0, 0.05, 0.25, 0.4, 0.3],
    [0.0, 0.0, 0.0, 0.05, 0.15, 0.25, 0.55],
];

/// The same for rocks.
#[rustfmt::skip]
const ROCKS: [[f32; 7]; 7] = [
    [0.3, 0.5, 0.2, 0.0, 0.0, 0.0, 0.0],
    [0.2, 0.5, 0.3, 0.0, 0.0, 0.0, 0.0],
    [0.1, 0.5, 0.4, 0.0, 0.0, 0.0, 0.0],
    [0.05, 0.45, 0.4, 0.1, 0.0, 0.0, 0.0],
    [0.05, 0.4, 0.4, 0.15, 0.0, 0.0, 0.0],
    [0.0, 0.35, 0.4, 0.2, 0.05, 0.0, 0.0],
    [0.0, 0.3, 0.4, 0.2, 0.1, 0.0, 0.0],
];
const ROCK: [&str; 2] = ["granite", "sandstone"];

const SIZE_COUNT: usize = 7;
/// The most trees a cell has.
const SLOTS: usize = 6;
/// How many cells the table of kinds goes on for before it begins again.
const VARIANTS: usize = 64;
/// The places are made for a block of so many cells a side.
const BLOCK: usize = 16;
const CELL: f64 = 92.0;
const KINDS_SEED: u32 = 0x7b;
const PLACES_SEED: u32 = 0x11;
/// How far apart two trees are, and by how much less after 32 failed tries.
const APART: f32 = 20.24;
const LESS_APART: f32 = 0.92;

/// Where in its cell each of the six trees is set down, for the four sets.
#[rustfmt::skip]
const SPOTS: [[[f32; 2]; SLOTS]; 4] = [
    [[0.5, 0.5], [0.5, 0.5], [0.5, 0.5], [0.5, 0.5], [0.5, 0.5], [0.5, 0.5]],
    [[0.25, 0.16], [0.75, 0.5], [0.25, 0.83], [0.75, 0.16], [0.25, 0.5], [0.75, 0.83]],
    [[0.16, 0.25], [0.5, 0.75], [0.83, 0.25], [0.16, 0.75], [0.5, 0.25], [0.83, 0.75]],
    [[0.25, 0.25], [0.75, 0.75], [0.25, 0.75], [0.75, 0.25], [0.0, 0.0], [0.0, 0.0]],
];
/// How far it may stand from there each way, east and north, in thousandths of
/// a cell.
const STRAY: [[i64; 2]; 4] = [[500, 500], [50, 15], [40, 40], [5, 5]];

fn stepped(state: u32) -> u32 {
    let high = (state >> 16) as i16;
    state
        .wrapping_mul(0x41c6_4e6d)
        .wrapping_add(0x3039)
        .wrapping_add(i32::from(high) as u32)
}

/// The program's generator (`0x00518be0`).
struct Dice(u32);

impl Dice {
    fn throw(&mut self, low: i64, high: i64) -> i64 {
        if low >= high {
            return high;
        }
        self.0 = stepped(self.0);
        i64::from(self.0 & 0x7fff_ffff) % (high - low + 1) + low
    }
}

/// A number that goes by its key alone (`0x00518cc0`).
fn keyed(key: u32, high: u32) -> u32 {
    let mixed = (key >> 16)
        .wrapping_add(key.wrapping_mul(0x41c6_4e6d))
        .wrapping_add(0x3039);
    (mixed >> 16 & 0x7fff) % (high + 1)
}

/// One tree of a cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tree {
    /// Its row in `TreeTypes.txt`.
    pub name: u16,
    /// Its place east and north of the south west corner of its block of 16
    /// by 16 cells.
    pub place: [f32; 2],
    /// Its quarter of the cell: 1 in the east half and 2 in the north one.
    pub quarter: u8,
}

/// The names of `TreeTypes.txt` in an installation, in its order: the first
/// word of every line that is no remark.
pub fn names(root: &std::path::Path) -> Option<Vec<String>> {
    let file = root.join("Data").join("TreeTypes").join("TreeTypes.txt");
    let text = String::from_utf8_lossy(&std::fs::read(file).ok()?).into_owned();
    let lines = text.lines().map(str::trim);
    let names = lines.filter(|line| !line.starts_with(';'));
    Some(
        names
            .filter_map(|line| Some(line.split_whitespace().next()?.to_string()))
            .collect(),
    )
}

/// The program's tables.
#[derive(Debug, Clone, PartialEq)]
pub struct Woods {
    /// By wood, age, tree and variant.
    names: Vec<u16>,
    /// By set, tree and cell of a block: the place and the quarter.
    places: Vec<([f32; 2], u8)>,
}

impl Woods {
    /// The tables for the tree names of `TreeTypes.txt`, in its order. `None`
    /// when a wood has a tree of which there is no size.
    pub fn new(names: &[String]) -> Option<Woods> {
        Some(Woods {
            names: kinds(names)?,
            places: places(),
        })
    }

    /// The tree number `nth` of the cell at `row` and `col`, of a kind as
    /// [`crate::trees::Stand`] has it.
    pub fn tree(&self, kind: u8, nth: usize, row: usize, col: usize) -> Option<Tree> {
        let kind = usize::from(kind);
        if nth >= SLOTS {
            return None;
        }
        let variant = (row % 8) * 8 + col % 8;
        let name = *self.names.get((kind * SLOTS + nth) * VARIANTS + variant)?;
        let set = usize::from(PLACES[kind / SIZE_COUNT]);
        let cell = row % BLOCK * BLOCK + col % BLOCK;
        let (place, quarter) = self.places[(set * SLOTS + nth) * BLOCK * BLOCK + cell];
        Some(Tree {
            name,
            place,
            quarter,
        })
    }
}

/// The kind, as [`crate::trees::Stand`] has it, of a field of this crop full grown: the
/// planted woods have each one plant. `None` for a name of none.
pub fn crop(name: &str) -> Option<u8> {
    let planted = |wood: &[(&str, f32)]| {
        let [(plant, _)] = wood else {
            return false;
        };
        plant.eq_ignore_ascii_case(name) && !ROCK.contains(plant)
    };
    let wood = WOODS.iter().position(|wood| planted(wood))?;
    u8::try_from(wood * SIZE_COUNT + SIZE_COUNT - 1).ok()
}

/// The kind of what grows on land that a train has sown, full grown (`0x0044c7c0`).
pub fn seeded(hills: bool) -> u8 {
    let wood = if hills { 1 } else { 4 };
    (wood * SIZE_COUNT + SIZE_COUNT - 1) as u8
}

/// The table of kinds.
fn kinds(names: &[String]) -> Option<Vec<u16>> {
    // The rows of each species and size: `decid3_5B` is a decid3 of size 5.
    let rows = |species: &str, size: usize| -> Vec<u16> {
        let begins = format!("{species}_{}", size + 1);
        (names.iter().zip(0u16..))
            .filter(|(name, _)| {
                name.get(..begins.len())
                    .is_some_and(|start| start.eq_ignore_ascii_case(&begins))
            })
            .map(|(_, row)| row)
            .collect()
    };
    let mut dice = Dice(KINDS_SEED);
    let mut table = vec![0; WOODS.len() * SIZE_COUNT * SLOTS * VARIANTS];
    for (wood, shares) in WOODS.iter().enumerate() {
        let sizes: Vec<[Vec<u16>; SIZE_COUNT]> = (shares.iter())
            .map(|(species, _)| std::array::from_fn(|size| rows(species, size)))
            .collect();
        let whole: f32 = shares.iter().fold(0.0, |sum, (_, share)| sum + share);
        for slot in 0..SLOTS {
            for variant in 0..VARIANTS {
                let thrown = (dice.throw(0, 10_000) as f64 / 10_000.0) as f32;
                let mut left = if f64::from(thrown) < 0.999 {
                    thrown
                } else {
                    0.999
                } * whole;
                let species = shares.iter().position(|(_, share)| {
                    left -= share;
                    left <= 0.0
                });
                let species = species.unwrap_or(0);
                let sizes = &sizes[species];
                let rock = ROCK.contains(&shares[species].0);
                let key = (wood * SIZE_COUNT + slot + variant * 256) as u32;
                for age in 0..SIZE_COUNT {
                    let ages = if rock { &ROCKS[age] } else { &SIZES[age] };
                    let mut left = (f64::from(keyed(key, 10_000)) / 10_000.0) as f32;
                    let size = (0..SIZE_COUNT).find(|&size| {
                        left -= ages[size];
                        left < 0.0 && !sizes[size].is_empty()
                    });
                    let size =
                        size.or_else(|| (0..SIZE_COUNT).rfind(|&size| !sizes[size].is_empty()))?;
                    let nth = dice.throw(0, sizes[size].len() as i64 - 1);
                    table[((wood * SIZE_COUNT + age) * SLOTS + slot) * VARIANTS + variant] =
                        sizes[size][nth as usize];
                }
            }
        }
    }
    Some(table)
}

/// The four tables of places. A tree is thrown again while it stands too near
/// to one of its cell or of a cell made before, round the block's edges.
fn places() -> Vec<([f32; 2], u8)> {
    const SIDE: f64 = BLOCK as f64 * CELL;
    const AROUND: [[usize; 2]; 8] = [
        [0, 15],
        [1, 15],
        [1, 0],
        [1, 1],
        [0, 1],
        [15, 1],
        [15, 0],
        [15, 15],
    ];
    let mut dice = Dice(PLACES_SEED);
    let mut all = Vec::with_capacity(4 * SLOTS * BLOCK * BLOCK);
    for (spots, stray) in SPOTS.iter().zip(STRAY) {
        let mut table = vec![([0.0f32; 2], 0u8); SLOTS * BLOCK * BLOCK];
        for cell in 0..BLOCK * BLOCK {
            let (row, col) = (cell / BLOCK, cell % BLOCK);
            for slot in 0..SLOTS {
                let (mut apart, mut tries) = (APART, 0);
                loop {
                    let within: [f32; 2] = std::array::from_fn(|axis| {
                        let thrown = dice.throw(-stray[axis], stray[axis]);
                        (thrown as f64 / 1000.0) as f32 + spots[slot][axis]
                    });
                    let place = [0, 1].map(|axis| {
                        let along = [col, row][axis] as f32 + within[axis];
                        ((f64::from(along) * CELL * 100.0 + 0.5).trunc() / 100.0) as f32
                    });
                    let near = |other: [f64; 2]| {
                        let [x, z] = [0, 1].map(|axis| f64::from(place[axis]) - other[axis]);
                        ((x * x + z * z).sqrt() as f32) < apart
                    };
                    let own = (0..slot)
                        .any(|one| near(table[one * BLOCK * BLOCK + cell].0.map(f64::from)));
                    let beside = || {
                        AROUND.iter().any(|[east, north]| {
                            let (r, c) = ((row + north) % BLOCK, (col + east) % BLOCK);
                            if r * BLOCK + c >= cell {
                                return false;
                            }
                            (0..SLOTS).any(|one| {
                                let at = one * BLOCK * BLOCK + r * BLOCK + c;
                                let mut other = table[at].0.map(f64::from);
                                // As the program has it: round the east edge it
                                // moves the other tree north, not east.
                                if c == 0 && col == BLOCK - 1 {
                                    other[1] += SIDE;
                                } else if col == 0 && c == BLOCK - 1 {
                                    other[0] -= SIDE;
                                }
                                if r == 0 && row == BLOCK - 1 {
                                    other[1] += SIDE;
                                } else if row == 0 && r == BLOCK - 1 {
                                    other[1] -= SIDE;
                                }
                                near(other)
                            })
                        })
                    };
                    if !own && !beside() {
                        let quarter = u8::from(within[0] >= 0.5) + 2 * u8::from(within[1] >= 0.5);
                        table[slot * BLOCK * BLOCK + cell] = (place, quarter);
                        break;
                    }
                    tries += 1;
                    if tries % 32 == 0 {
                        apart -= LESS_APART;
                    }
                }
            }
        }
        all.extend(table);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_crop_has_a_wood_of_its_own() {
        assert_eq!(crop("wheat1"), Some(21 * 7 + 6));
        assert_eq!(crop("Orange1"), Some(27 * 7 + 6));
        for name in ["decid1", "granite", "sandstone", ""] {
            assert_eq!(crop(name), None, "{name}");
        }
    }

    /// Digests of the two tables in the memory of the running program (1.05, a
    /// new game of *British Isles*, 2026-12-27): `0x00688120`, and what the four
    /// pointers at `0x006acd20` name, nine bytes a place and one behind the other.
    const NAMES: &str = "fa629f5112850abcd91d8304ea7af34ee73f88525aa30e6eeebf31944d60ba86";
    const PLACES: &str = "0952bbc8ea48e68e1ec019b0aa183f98b82bc627bc51ee6591f15d0274b5cc97";

    fn digest(bytes: &[u8]) -> String {
        let digest = crate::save::sha256(bytes);
        digest.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn the_places_are_those_of_the_program() {
        let bytes = places().into_iter().flat_map(|([x, z], quarter)| {
            [&x.to_le_bytes()[..], &z.to_le_bytes(), &[quarter]].concat()
        });
        assert_eq!(digest(&bytes.collect::<Vec<u8>>()), PLACES);
    }

    /// With the installation, whose list of trees it is by.
    #[test]
    fn the_kinds_are_those_of_the_program() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the kinds of trees");
            return;
        };
        let names = names(std::path::Path::new(&home)).expect("the list");
        assert_eq!(names.len(), 268);
        let table = kinds(&names).expect("a table");
        let bytes: Vec<u8> = table.iter().flat_map(|row| row.to_le_bytes()).collect();
        assert_eq!(digest(&bytes), NAMES);
    }

    #[test]
    fn a_kind_the_woods_do_not_have_is_no_tree() {
        let all: Vec<String> = (WOODS.iter().copied().flatten())
            .flat_map(|(species, _)| (1..8).map(move |size| format!("{species}_{size}A")))
            .collect();
        let woods = Woods::new(&all).expect("tables");
        assert!(woods.tree(195, 5, 300, 300).is_some());
        assert_eq!(woods.tree(196, 0, 0, 0), None);
        assert_eq!(woods.tree(0, 6, 0, 0), None);
        assert_eq!(Woods::new(&all[1..2]), None);
        assert_eq!(woods.tree(9, 1, 3, 5), woods.tree(9, 1, 19, 21));
    }
}
