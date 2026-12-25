//! Holds two readings of the original's program against saves that it wrote (#494,
//! `docs/evidence/town-change-v1.md`): by what a town's size changes as a year begins
//! (`0x00422320`), and where a farm with fields may come (`0x00415570`).
//!
//! ```sh
//! cargo run --release -p engine --example town_turn_against_saves -- <install-root> <run>...
//! ```
//!
//! With `--opening <save>...` in place of runs it tries what a game's three years alone left in a
//! save of its first month: the same sums and steps, but no size was changed by them.
//!
//! A run is a directory with `start.gms`, `month-1.gms`, `month-2.gms` and so on, a month
//! apart. The sizes are tried where a year begins, in the pair of saves about it. It reads
//! files alone and starts no game, and stops on a save that is missing or does not read.

use std::collections::BTreeMap;
use std::path::Path;

use engine::freight::{growth as engines, load, Class, Grower, Hauled, Loaded, Year};
use rt3_kit::{buildings, cities};

/// What a town's record has of a year (`0x00420c30`): what its industries took in and
/// earned, the loads trains brought and took, and the dollars for them.
const LAST_YEAR: usize = 0x2ca;
/// What `0x00422320` leaves in it: the result, how far it is from that of all, that in
/// bounds, and the growth.
const LEFT: usize = 0x2e2;
const SIZE: usize = 0x25e;
const REGION: usize = 0x23e;
const YEAR: usize = 974 + 0xd;
/// This year's of what trains did: loads and dollars brought and taken by turns.
const TRAINS: usize = 0x2ba;
/// The loads and dollars of the year the scenario has for all trains.
const HAULED: [usize; 2] = [974 + 0xbce, 974 + 0xbd6];

/// How much the heights under a field may differ in a month's step.
const LEVEL: f32 = 150.0;
/// The twelve shapes of fields (`0x005edd30`) by rows of eight cells, a bit for each, the
/// first cell the highest: read in the program.
const FIELDS: [[u8; 8]; 12] = [
    [0xff, 0xff, 0xfc, 0xf0, 0xe0, 0xe0, 0xf0, 0xf8],
    [0xff, 0xff, 0xff, 0x0f, 0x0f, 0x0f, 0x0f, 0x1f],
    [0x07, 0x0f, 0x0f, 0x1f, 0x7f, 0xff, 0xff, 0xff],
    [0xf0, 0xe0, 0xe0, 0xf8, 0xfc, 0xfe, 0xfe, 0xfe],
    [0x00, 0x00, 0xe7, 0xe7, 0xff, 0xff, 0xff, 0xff],
    [0x00, 0x00, 0x00, 0xc3, 0xff, 0xff, 0xff, 0xff],
    [0xff, 0xff, 0xff, 0xff, 0xc3, 0x00, 0x00, 0x00],
    [0xff, 0xff, 0xff, 0xe7, 0xe7, 0xe7, 0x00, 0x00],
    [0x7c, 0xfe, 0xff, 0x0f, 0xc7, 0xc7, 0x7e, 0x3c],
    [0x3c, 0x7e, 0xfc, 0xf0, 0xe0, 0xe0, 0x70, 0x38],
    [0x00, 0x78, 0x78, 0x60, 0x60, 0x60, 0x60, 0x60],
    [0x00, 0x7c, 0x7e, 0x66, 0x66, 0x06, 0x00, 0x00],
];

struct Building {
    kind: usize,
    size: u32,
    at: [f64; 2],
    town: usize,
    /// This year's and last year's, taken in and earned.
    books: [[f64; 2]; 2],
}

struct Town {
    name: String,
    region: bool,
    size: f32,
    last_year: [f32; 6],
    left: [f32; 4],
}

struct Save {
    loaded: Loaded,
    year: u16,
    towns: BTreeMap<usize, Town>,
    /// This year's loads brought and taken and dollars brought and taken, over all towns, and
    /// the loads and dollars of the scenario.
    trains: [f64; 4],
    hauled: [f64; 2],
    buildings: BTreeMap<u32, Building>,
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn float(bytes: &[u8], at: usize) -> f32 {
    f32::from_bits(word(bytes, at))
}

fn half(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn stop(why: &str) -> ! {
    eprintln!("NOT COMPARED: {why}");
    std::process::exit(1);
}

fn read(path: &Path, home: &Path) -> Save {
    let bytes =
        std::fs::read(path).unwrap_or_else(|error| stop(&format!("{}: {error}", path.display())));
    let loaded = load(path, home)
        .unwrap_or_else(|error| stop(&format!("{}: {}", path.display(), error.detail())));
    let records = buildings::read(&bytes).expect("buildings").records;
    let placed = records.iter().zip(&loaded.map.buildings);
    let buildings = placed.map(|(record, placed)| {
        let data = &record.data;
        let books = [0, 1].map(|ago| {
            let of = |line: usize| f64::from(float(data, line + 4 * ago));
            [of(0x310), of(0x310) - of(0x338) - of(0x360)]
        });
        let one = Building {
            kind: placed.kind,
            size: placed.size,
            at: [placed.x, placed.z],
            town: usize::from(half(data, 0x26e)),
            books,
        };
        (word(data, 0x2a4), one)
    });
    let buildings = buildings.collect();
    let records = cities::read(&bytes).expect("towns").records;
    let trains = std::array::from_fn(|place| {
        let of = |record: &cities::CityRecord| f64::from(float(&record.data, TRAINS + 4 * place));
        records.iter().map(of).sum()
    });
    let towns = records.iter().zip(&loaded.settlement.towns);
    let towns = towns.map(|(record, town)| {
        let data = &record.data;
        let one = Town {
            name: town.name.clone(),
            region: word(data, REGION) != 0,
            size: float(data, SIZE),
            last_year: std::array::from_fn(|place| float(data, LAST_YEAR + 4 * place)),
            left: std::array::from_fn(|place| float(data, LEFT + 4 * place)),
        };
        (record.slot, one)
    });
    Save {
        year: half(&bytes, YEAR),
        trains,
        hauled: HAULED.map(|at| f64::from(float(&bytes, at))),
        towns: towns.collect(),
        buildings,
        loaded,
    }
}

impl Save {
    fn class(&self, building: &Building) -> Class {
        self.loaded.settlement.traits[building.kind].class
    }

    /// The industries of a town, whoever has them.
    fn industries(&self, town: usize) -> impl Iterator<Item = (&u32, &Building)> {
        let all = self.buildings.iter();
        all.filter(move |(_, one)| one.town == town && self.class(one) == Class::Industry)
    }

    /// Whether a kind makes a cargo, by which its money counts for its town.
    fn makes(&self, building: &Building) -> bool {
        let recipes = &self.loaded.map.kinds[building.kind].recipes;
        recipes.iter().any(|recipe| recipe.output.is_some())
    }

    fn name(&self, building: &Building) -> &str {
        &self.loaded.map.kinds[building.kind].name
    }

    /// Whether a type of building of this kind and size has fields.
    fn farm(&self, building: &Building) -> bool {
        let mut models = self.loaded.settlement.models.iter();
        models.any(|one| one.outside && (one.kind, one.size) == (building.kind, building.size))
    }
}

/// What the program works a town's growth out from: what industries took in, what they
/// earned, and what trains did (`0x004224c8`).
fn sums(last_year: &[f64; 6]) -> [f64; 3] {
    let [took, earned, out, into, paid, got] = *last_year;
    [
        took,
        earned,
        3.5 * (6_000.0 * (out + into) + 0.5 * (paid + got)),
    ]
}

/// The four numbers it leaves in each town, written anew from the program.
fn growth(save: &Save, before: &Save, region: bool) -> BTreeMap<usize, [f64; 4]> {
    let of = |town: &Town| town.last_year.map(f64::from);
    let alike = || save.towns.iter().filter(|(_, town)| town.region == region);
    let mut all = [0.0; 6];
    for (_, town) in alike() {
        for (sum, one) in all.iter_mut().zip(of(town)) {
            *sum += one;
        }
    }
    let [took, earned, trains] = sums(&all);
    let margin = (earned / took.max(1.0) + 0.5).max(0.7);
    let result = |[took, earned, trains]: [f64; 3]| {
        (margin * trains + earned) / f64::max(trains + took, 1.0)
    };
    let of_all = result([took, earned, trains]);
    let of_one = |(slot, town): (&usize, &Town)| {
        let own = result(sums(&of(town))).max(-1.0);
        let off = own - of_all;
        let bound = (2.5 * off).clamp(-0.7, 1.0);
        let mut growth = bound * if region { 0.05 } else { 0.07 };
        let hundreds = f64::from(before.towns[slot].size) / 100.0;
        if growth > 0.0 && hundreds > 1.0 {
            growth = growth / hundreds * 0.7 + growth * 0.3;
        } else if growth < 0.0 && hundreds < 1.0 {
            growth = growth * hundreds * 0.7 + growth * 0.3;
        }
        growth = match before.industries(*slot).count() {
            0 => growth.max(0.0),
            1 if growth > 0.0 => growth * 0.7,
            1 => growth * 0.5,
            _ => growth,
        };
        (*slot, [own, off, bound, growth])
    };
    alike().map(of_one).collect()
}

/// How often each rule was tried, and what refuted it.
#[derive(Default)]
struct Tally {
    tried: BTreeMap<&'static str, usize>,
    refuted: Vec<String>,
}

impl Tally {
    fn hold(&mut self, rule: &'static str, holds: bool, what: impl FnOnce() -> String) {
        *self.tried.entry(rule).or_default() += 1;
        if !holds {
            self.refuted.push(format!("{rule}: {}", what()));
        }
    }
}

/// The growth the engine gives for the same sums, against what the save has.
fn by_the_engine(after: &Save, before: &Save, region: bool, tally: &mut Tally) {
    let alike = || after.towns.iter().filter(|(_, town)| town.region == region);
    let growers = alike().map(|(slot, town)| {
        let [took, earned, to, from, paid_to, paid_from] = town.last_year.map(f64::from);
        Grower {
            size: f64::from(before.towns[slot].size),
            year: Year {
                took,
                earned,
                hauled: Hauled {
                    loads: to + from,
                    dollars: paid_to + paid_from,
                },
            },
            industries: before.industries(*slot).count(),
        }
    });
    let growers: Vec<Grower> = growers.collect();
    for ((_, town), own) in alike().zip(engines(&growers, region)) {
        let held = f64::from(town.left[3]);
        tally.hold("engine", (held - own).abs() <= 1e-5, || {
            format!("{} holds {held}, by the engine {own}", town.name)
        });
    }
}

/// The sizes about the beginning of a year. `gone` are the towns that lost an industry
/// since the run began, whose books are gone with it. Without a save from before it is the
/// year that ended as the game opened, which left the sizes alone.
fn turn(before: Option<&Save>, after: &Save, gone: &[usize], tally: &mut Tally) {
    let grown = before.is_some();
    let before = before.unwrap_or(after);
    for region in [false, true] {
        by_the_engine(after, before, region, tally);
        for (slot, reckoned) in growth(after, before, region) {
            let (was, town) = (&before.towns[&slot], &after.towns[&slot]);
            for (place, rule) in ["result", "off", "bound", "growth"].into_iter().enumerate() {
                let (held, own) = (f64::from(town.left[place]), reckoned[place]);
                tally.hold(rule, (held - own).abs() <= 1e-5, || {
                    format!("{} holds {held}, by the rule {own}", town.name)
                });
            }
            if grown {
                let size = f64::from(was.size) * (1.0 + reckoned[3]);
                let held = f64::from(town.size);
                tally.hold("size", (held - size).abs() <= 2e-5 * size.abs(), || {
                    format!("{}: {} to {held}, by the rule {size}", town.name, was.size)
                });
            }
            if gone.contains(&slot) {
                continue;
            }
            let mut sums = [0.0; 2];
            for (_, one) in after.industries(slot).filter(|(_, one)| after.makes(one)) {
                sums[0] += one.books[1][0];
                sums[1] += one.books[1][1];
            }
            let slack = f64::max(2.0, 1e-5 * sums[0].abs());
            for (rule, held, own) in [
                ("took", town.last_year[0], sums[0]),
                ("earned", town.last_year[1], sums[1]),
            ] {
                tally.hold(rule, (f64::from(held) - own).abs() <= slack, || {
                    format!("{} holds {held}, its industries' books {own}", town.name)
                });
            }
        }
    }
    let trains = |town: &Town| town.last_year[2..].iter().any(|one| *one != 0.0);
    let some = after.towns.values().filter(|town| trains(town));
    let some: Vec<&str> = some.map(|town| town.name.as_str()).collect();
    println!("  a year begins; trains took from or brought to {some:?}");
}

/// Whether the towns have of the year's loads and dollars what all trains were paid for
/// (`0x004abf00`): each is counted for the town it came to and for the one it came from. A save
/// without a load tries nothing.
fn counted(save: &Save, tally: &mut Tally) {
    let [loads, dollars] = save.hauled;
    if loads <= 0.0 {
        return;
    }
    let [to, from, paid_to, paid_from] = save.trains;
    let near = |held: f64, all: f64| (held - all).abs() <= f64::max(1e-3 * all, 1e-2);
    let what = || format!("{:?}, all trains {:?}", save.trains, save.hauled);
    tally.hold(
        "counted to",
        near(to, loads) && near(paid_to, dollars),
        what,
    );
    let within = |held: f64, all: f64| held <= all || near(held, all);
    tally.hold(
        "counted from",
        within(from, loads) && within(paid_from, dollars),
        what,
    );
    println!("  counted: {:?} of {:?}", save.trains, save.hauled);
}

/// Whether a field of any shape fits at a cell: on land, and level.
fn field_fits(save: &Save, col: i64, row: i64) -> bool {
    let land = &save.loaded.land;
    let (cols, rows) = (land.cols as i64, land.rows as i64);
    if col < 3 || row < 3 || col + 5 >= cols || row + 5 >= rows {
        return false;
    }
    let at = |i: i64, j: i64| ((row - 3 + i) * cols + col - 3 + j) as usize;
    let cells = || (0..8).flat_map(|i| (0..8).map(move |j| (i, j)));
    let heights = cells().map(|(i, j)| land.heights[at(i, j)]);
    let (low, high) = heights.fold((f32::MAX, f32::MIN), |(low, high), one| {
        (low.min(one), high.max(one))
    });
    let dry = |field: &[u8; 8]| {
        cells().all(|(i, j)| field[i as usize] >> (7 - j) & 1 == 0 || land.classes[at(i, j)] == 0)
    };
    high - low <= LEVEL && FIELDS.iter().any(dry)
}

/// The farms with fields that came between two saves, and in how much of their own land
/// one could stand.
fn farms(before: &Save, after: &Save, tally: &mut Tally) {
    let same = |a: &Building, b: &Building| a.kind == b.kind && a.at == b.at;
    let new = after.buildings.iter().filter(|(id, one)| {
        let there = before.buildings.get(id);
        !there.is_some_and(|other| same(one, other)) && after.farm(one)
    });
    for (_, one) in new {
        let fits = |at: [f64; 2]| field_fits(before, at[0] as i64, at[1] as i64);
        let owners = &before.loaded.settlement.owners;
        let ground = &before.loaded.map.ground;
        let own = ground
            .cell_at(one.at[0], one.at[1])
            .map(|cell| owners[cell]);
        let (mut all, mut good) = (0, 0);
        for row in 0..before.loaded.land.rows {
            for col in 0..before.loaded.land.cols {
                let at = [col as f64 + 0.5, row as f64 + 0.5];
                let cell = ground.cell_at(at[0], at[1]);
                let index = row * before.loaded.land.cols + col;
                if cell.map(|cell| owners[cell]) == own && before.loaded.land.classes[index] == 0 {
                    all += 1;
                    good += usize::from(fits(at));
                }
            }
        }
        let town = &after.towns[&one.town].name;
        let part = f64::from(good as u32) / f64::from(all.max(1) as u32);
        println!(
            "  + {} in {town}: a field fits at {part:.3} of its land",
            after.name(one)
        );
        tally.hold("field", fits(one.at), || {
            format!("{} in {town} at {:?}", after.name(one), one.at)
        });
    }
}

fn months_of(run: &Path) -> usize {
    let mut months = 0;
    let there = |month: usize| run.join(format!("month-{month}.gms")).exists();
    while there(months + 1) {
        months += 1;
    }
    let entries = std::fs::read_dir(run);
    let entries = entries.unwrap_or_else(|error| stop(&format!("{}: {error}", run.display())));
    let names = entries.map(|entry| entry.expect("an entry").file_name());
    let count = names
        .filter(|name| name.to_string_lossy().starts_with("month-"))
        .count();
    if months == 0 || count != months {
        stop(&format!(
            "{}: {count} months, and {months} in a row",
            run.display()
        ));
    }
    months
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, runs @ ..] = args.as_slice() else {
        eprintln!("usage: town_turn_against_saves <install-root> <run>... | --opening <save>...");
        std::process::exit(2);
    };
    let home = Path::new(home);
    let mut tally = Tally::default();
    let (openings, runs) = match runs.split_first() {
        Some((first, saves)) if first == "--opening" => (saves, &[][..]),
        _ => (&[][..], runs),
    };
    for save in openings {
        println!("== {save}");
        turn(None, &read(Path::new(save), home), &[], &mut tally);
    }
    for run in runs {
        let run = Path::new(run);
        let months = months_of(run);
        println!("== {}: {months} months found", run.display());
        let mut before = read(&run.join("start.gms"), home);
        let mut gone = Vec::new();
        for month in 1..=months {
            let after = read(&run.join(format!("month-{month}.gms")), home);
            farms(&before, &after, &mut tally);
            counted(&after, &mut tally);
            for (id, one) in &before.buildings {
                let there = after.buildings.get(id);
                let stays = there.is_some_and(|other| other.kind == one.kind && other.at == one.at);
                if !stays && before.class(one) == Class::Industry {
                    gone.push(one.town);
                }
            }
            if after.year > before.year {
                turn(Some(&before), &after, &gone, &mut tally);
            }
            before = after;
        }
    }
    println!("== all");
    for (rule, tried) in &tally.tried {
        let own = |one: &&String| one.starts_with(&format!("{rule}: "));
        let refuted = tally.refuted.iter().filter(own).count();
        println!("{rule}: tried {tried} times, refuted {refuted} times");
    }
    for one in &tally.refuted {
        println!("REFUTED {one}");
    }
}
