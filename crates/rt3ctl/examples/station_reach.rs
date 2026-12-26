//! How much of its towns a station has in reach, on the towns the engine drew by itself and
//! on those it draws as the original does (`docs/evidence/new-game-openings-v1.md`, #616): at
//! the town's marker, and at the best place as near to it as serves the town.
//!
//! ```sh
//! cargo run --release -p rt3ctl --example station_reach -- "$RT3_HOME" "Eastern Canada" Montreal Ottawa
//! ```
//!
//! It counts the size of the buildings in the cells a small, a medium and a large station
//! sells from, over 16 seeds. Whether a station can stand at a place is not asked.

use std::path::Path;

use engine::freight::{load, Class, Loaded, OpeningDraws, Placed, CELL_SIDE, OPENING_VERSION};

/// How far the cells of the three stations may be (`crates/engine/src/freight/stops.rs`).
const REACH: [f64; 3] = [1.25, 2.0, 3.0];
/// Terrain cells from the marker where a station serves the town, and between two places.
const SERVES: f64 = engine::track::STATION_CATCHMENT / engine::freight::CELL_UNITS;
const STEP: f64 = 0.25;
const SEEDS: std::ops::RangeInclusive<u64> = 1..=16;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, map, asked @ ..] = args.as_slice() else {
        eprintln!("usage: station_reach <install-root> <map> [<town>...]");
        std::process::exit(2);
    };
    let home = Path::new(home);
    let loaded = load(&home.join("maps").join(format!("{map}.gmp")), home).expect("a map");
    println!("{map}, 16 seeds: the size of the buildings in reach of a small, a medium and a large station");
    println!("(houses and all others), at the marker | at the best place within {SERVES:.1} cells");
    let mut all = [[[0.0; 4]; 3]; 2];
    let towns = loaded.settlement.towns.iter().filter(|town| !town.region);
    let count = towns.clone().count() as f64;
    for town in towns {
        let shown = asked.iter().any(|name| *name == town.name);
        for (way, opening) in [None, Some(OPENING_VERSION)].into_iter().enumerate() {
            let sums = of_town(&loaded, [town.x, town.z], opening);
            for (sum, own) in all[way].iter_mut().flatten().zip(sums.iter().flatten()) {
                *sum += own / count;
            }
            if shown {
                print(&town.name, way, &sums);
            }
        }
    }
    for (way, sums) in all.iter().enumerate() {
        print("the mean of all", way, sums);
    }
}

fn print(name: &str, way: usize, sums: &[[f64; 4]; 3]) {
    let way = ["before", "with it"][way];
    let one = |[house, other, best_house, best_other]: &[f64; 4]| {
        format!("{house:5.1}+{other:4.1} | {best_house:5.1}+{best_other:4.1}")
    };
    let sizes: Vec<String> = sums.iter().map(one).collect();
    println!("{name:16} {way:8} {}", sizes.join("   "));
}

/// For each size of station: houses and others at the marker, and at the best place.
fn of_town(loaded: &Loaded, [x, z]: [f64; 2], opening: Option<u32>) -> [[f64; 4]; 3] {
    let mut sums = [[0.0; 4]; 3];
    for seed in SEEDS {
        let drawn = opening.and_then(|version| OpeningDraws::of(version, None, seed));
        let buildings = loaded.settled(seed, drawn).buildings;
        for (size, sum) in sums.iter_mut().enumerate() {
            let marker = in_reach(loaded, &buildings, [x, z], size);
            let steps = (SERVES / STEP) as i32;
            let places = (-steps..=steps).flat_map(|dx| (-steps..=steps).map(move |dz| [dx, dz]));
            let places = places
                .map(|by| by.map(|by| f64::from(by) * STEP))
                .filter(|[dx, dz]| dx.hypot(*dz) <= SERVES);
            let best = places
                .map(|[dx, dz]| in_reach(loaded, &buildings, [x + dx, z + dz], size))
                .max_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
            let best = best.unwrap_or(marker);
            for (sum, own) in sum.iter_mut().zip(marker.into_iter().chain(best)) {
                *sum += own / SEEDS.count() as f64;
            }
        }
    }
    sums
}

fn in_reach(loaded: &Loaded, buildings: &[Placed], at: [f64; 2], size: usize) -> [f64; 2] {
    let side = CELL_SIDE as f64;
    // As the engine places a station's cells: by the quarter of a cell for a small one.
    let [x, z] = at.map(|at| match size {
        0 => (at / side * 2.0).floor() * 0.5 + 0.25,
        _ => (at / side).floor() + 0.5,
    });
    let mut sums = [0.0; 2];
    for one in buildings {
        let [dx, dz] = [(one.x, x), (one.z, z)].map(|(at, own)| (at / side).floor() + 0.5 - own);
        if dx * dx + dz * dz < REACH[size] * REACH[size] {
            let house = loaded.settlement.traits[one.kind].class == Class::House;
            sums[usize::from(!house)] += f64::from(one.size);
        }
    }
    sums
}
