//! Compares the passengers, mail and troops of the freight model with the groups the
//! original left in a save (`docs/evidence/express-v1.md`, *Against the original*).
//!
//! `express_against_save <install-root> <map.gmp> <save> [seeds]`: the save's
//! buildings are put on the map, the model runs its three years and on to the save's
//! date, once for each seed, and what waits is set beside the save's groups.

use std::path::Path;
use std::process::ExitCode;

use engine::freight::{load, Freight, KINDS, WARM_UP_YEARS};
use rt3_kit::{calendar, express};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, map, save, rest @ ..] = args.as_slice() else {
        eprintln!("usage: express_against_save <install-root> <map.gmp> <save> [seeds]");
        return ExitCode::from(2);
    };
    let seeds = rest.first().and_then(|s| s.parse().ok()).unwrap_or(10);
    match compare(Path::new(home), Path::new(map), Path::new(save), seeds) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(1)
        }
    }
}

/// How many wait, what one pays in the mean, and how many of ten equal parts of the
/// longest wait each has left.
#[derive(Default)]
struct Crowd {
    count: usize,
    value: f64,
    left: [usize; 10],
}

impl Crowd {
    fn add(&mut self, kind: usize, value: f32, patience: u32) {
        self.count += 1;
        self.value += f64::from(value);
        let longest = [72, 62, 102][kind];
        self.left[(patience.saturating_sub(1) * 10 / longest).min(9) as usize] += 1;
    }

    fn mean(&self) -> f64 {
        self.value / self.count.max(1) as f64
    }
}

fn compare(home: &Path, map: &Path, save: &Path, seeds: u64) -> Result<(), String> {
    let fresh = load(map, home).map_err(|e| e.to_string())?;
    let saved = load(save, home).map_err(|e| e.to_string())?;
    let bytes = std::fs::read(save).map_err(|e| e.to_string())?;
    let groups = express::read(&bytes).ok_or("no groups in the save")?;
    let date = calendar::read(&bytes).ok_or("no calendar in the save")?;
    let days =
        |d: calendar::Date| (u32::from(d.year) * 12 + u32::from(d.month)) * 28 + u32::from(d.day);
    let passed = days(date.current) - days(date.start);
    println!(
        "{} buildings, {passed} days after the opening, {} groups",
        saved.map.buildings.len(),
        groups.len()
    );

    let mut original: [Crowd; 3] = Default::default();
    for group in &groups {
        let patience = group.patience.max(0) as u32;
        original[usize::from(group.kind)].add(usize::from(group.kind), group.value, patience);
    }
    let mut start = fresh.map.clone();
    start.buildings = saved.map.buildings.clone();
    let mut runs: Vec<[Crowd; 3]> = Vec::new();
    for seed in 1..=seeds {
        let run = Freight::new(start.clone(), seed, WARM_UP_YEARS);
        let mut run = run.map_err(|e| e.to_string())?;
        run.let_travel(fresh.draws.clone(), seed);
        run.warm_up();
        run.advance_quarters(u64::from(passed) * 4);
        let mut crowd: [Crowd; 3] = Default::default();
        for party in run.parties() {
            crowd[party.kind].add(party.kind, party.value, u32::from(party.patience));
        }
        runs.push(crowd);
    }
    println!("kind         groups: original | model, mean (least to most)   mean value: original | model");
    for (kind, name) in KINDS.iter().enumerate() {
        let counts: Vec<usize> = runs.iter().map(|run| run[kind].count).collect();
        let mean = counts.iter().sum::<usize>() as f64 / counts.len() as f64;
        let value = runs.iter().map(|run| run[kind].mean()).sum::<f64>() / runs.len() as f64;
        println!(
            "{name:12} {:5} | {mean:6.0} ({} to {})   {:8.0} | {value:8.0}",
            original[kind].count,
            counts.iter().min().unwrap_or(&0),
            counts.iter().max().unwrap_or(&0),
            original[kind].mean(),
        );
        let model: Vec<usize> = (0..10)
            .map(|part| runs.iter().map(|run| run[kind].left[part]).sum::<usize>() / runs.len())
            .collect();
        println!(
            "             by the wait left: {:?} | {model:?}",
            original[kind].left
        );
    }
    Ok(())
}
