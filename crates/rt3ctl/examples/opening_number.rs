//! The number that a new game of the original drew its towns from
//! (`docs/evidence/new-game-openings-v1.md`): found from the sizes of the towns in a save, of all
//! 4,901 there can be.
//!
//! ```sh
//! cargo run --release -p rt3ctl --example opening_number -- <map> <save>...
//! ```

use rt3_kit::cities;

/// The sizes of the towns that are no regions, in the order of their list.
fn sizes(path: &str) -> Vec<f32> {
    let bytes = std::fs::read(path).expect("a map or save");
    let cities = cities::read(&bytes).expect("its cities");
    let places = cities.records.iter().filter_map(|one| one.place());
    places
        .filter(|place| !place.region)
        .map(|place| place.size)
        .collect()
}

/// A draw of the game's own generator (`0x00518c20`).
fn step(state: u32) -> u32 {
    let high = (state >> 16) as i16;
    let next = state.wrapping_mul(0x41c6_4e6d);
    next.wrapping_add(i32::from(high) as u32)
        .wrapping_add(0x3039)
}

/// The next state of the second one, that the number comes from (`0x00518d70`).
fn second(state: u32) -> u32 {
    state.wrapping_mul(0x0019_660d).wrapping_add(0x3c6e_f35f)
}

fn number(state: u32) -> u32 {
    100 + (state & 0x7fff) % 4_901
}

/// What the towns become from a number (`0x00438127`): one draw for each.
fn opened(map: &[f32], number: u32) -> Vec<f32> {
    let mut state = number;
    let varied = |size: &f32| {
        let part = match *size {
            size if size > 450.0 => 0.15,
            size if size > 400.0 => 0.35,
            size if size > 300.0 => 0.65,
            size if size > 200.0 => 0.8,
            size if size < 50.0 => 1.3,
            _ => 1.0,
        };
        let most = ((22.0 * part) as f32).max(3.0) as i32;
        state = step(state);
        let by = (state & 0x7fff_ffff) as i32 % (2 * most + 1) - most;
        ((by + 100) as f32 / 100.0) * size
    };
    map.iter().map(varied).collect()
}

fn main() {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    let [map, saves @ ..] = paths.as_slice() else {
        eprintln!("usage: opening_number <map> <save>...");
        std::process::exit(2);
    };
    let map = sizes(map);
    let mut state = 7;
    let sequence: Vec<u32> = std::iter::repeat_with(|| {
        state = second(state);
        number(state)
    })
    .take(100)
    .collect();
    for save in saves {
        let found = sizes(save);
        let fits = |number: u32| {
            let pairs = opened(&map, number).into_iter().zip(&found);
            pairs.filter(|(a, b)| (a - *b).abs() < 1e-3).count()
        };
        let mut all: Vec<(usize, u32)> = (100..=5_000).map(|one| (fits(one), one)).collect();
        all.sort_unstable_by(|a, b| b.cmp(a));
        let place = sequence.iter().position(|one| *one == all[0].1);
        println!(
            "{save}: {} for {} of {} towns, the next {} for {}; draws since 7: {}",
            all[0].1,
            all[0].0,
            found.len(),
            all[1].1,
            all[1].0,
            place.map_or("not in the first 100".into(), |at| (at + 1).to_string()),
        );
    }
}
