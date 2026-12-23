//! Compares the freight model with the prices, demands and stocks the original
//! left in a save (`docs/evidence/freight-model-v1.md`, *Against the
//! original*).
//!
//! `freight_against_save <install-root> <map.gmp> <save> [seed]`: the save's
//! buildings are put on the map, the model runs its three years and on to the
//! save's date, and each cargo's cells of land are set beside the save's.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use engine::freight::{load, Freight, WARM_UP_YEARS};
use rt3_kit::{buildings, calendar, terrain, tiles};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [home, map, save, rest @ ..] = args.as_slice() else {
        eprintln!("usage: freight_against_save <install-root> <map.gmp> <save> [seed]");
        return ExitCode::from(2);
    };
    let seed = rest.first().and_then(|s| s.parse().ok()).unwrap_or(1);
    match compare(Path::new(home), Path::new(map), Path::new(save), seed) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(1)
        }
    }
}

fn quantile(sorted: &[f64], part: f64) -> f64 {
    let last = sorted.len().saturating_sub(1);
    sorted
        .get((last as f64 * part) as usize)
        .copied()
        .unwrap_or(0.0)
}

/// Pearson's correlation.
fn correlation(pairs: &[(f64, f64)]) -> f64 {
    let n = pairs.len() as f64;
    let (a, b) = pairs.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
    let (a, b) = (a / n, b / n);
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in pairs {
        ab += (x - a) * (y - b);
        aa += (x - a) * (x - a);
        bb += (y - b) * (y - b);
    }
    ab / (aa * bb).sqrt().max(1e-9)
}

fn compare(home: &Path, map: &Path, save: &Path, seed: u64) -> Result<(), String> {
    let fresh = load(map, home).map_err(|e| e.to_string())?;
    let saved = load(save, home).map_err(|e| e.to_string())?;
    let bytes = std::fs::read(save).map_err(|e| e.to_string())?;
    let grid = terrain::read_framed(&bytes).ok_or("no terrain in the save")?;
    let cells = tiles::read(&bytes, &grid)
        .ok_or("no tiles in the save")?
        .records;
    println!(
        "start {} economy {} buildings {} missing {:?}",
        saved.map.start_year,
        saved.map.economy,
        saved.map.buildings.len(),
        saved.missing
    );
    let flags = (0..cells.len())
        .filter(|&c| fresh.map.ground.flags(c) == cells[c].fixed[0] & 0b1011)
        .count();
    println!("flags alike in {flags} of {} cells", cells.len());

    let mut start = fresh.map.clone();
    start.buildings = saved.map.buildings.clone();
    let clock = std::time::Instant::now();
    let mut run = Freight::new(start, seed, WARM_UP_YEARS).map_err(|e| e.to_string())?;
    run.warm_up();
    let date = calendar::read(&bytes).ok_or("no calendar in the save")?;
    let days =
        |d: calendar::Date| (u32::from(d.year) * 12 + u32::from(d.month)) * 28 + u32::from(d.day);
    let passed = days(date.current) - days(date.start);
    for _ in 0..passed {
        run.advance_day();
    }
    println!(
        "three years and {passed} days in {:?}, {} upgrades",
        clock.elapsed(),
        run.upgrades()
    );
    println!("cargo         price: original | model (10%, median, 90%)      corr  off   demand        stock");
    for (index, cargo) in run.map().cargo.iter().enumerate() {
        if cargo.express || !run.is_traded(index) {
            continue;
        }
        let pairs: Vec<(f64, f64)> = cells
            .iter()
            .enumerate()
            .filter(|(c, _)| !run.map().ground.is_water(*c))
            .map(|(c, cell)| {
                (
                    f64::from(cell.first_u16[index + 1]) * 16.0,
                    f64::from(run.price(c, index)),
                )
            })
            .collect();
        let sorted = |of: fn(&(f64, f64)) -> f64| {
            let mut values: Vec<f64> = pairs.iter().map(of).collect();
            values.sort_by(f64::total_cmp);
            [0.1, 0.5, 0.9].map(|q| (quantile(&values, q) / 1000.0).round())
        };
        let mut off: Vec<f64> = pairs
            .iter()
            .map(|(a, b)| (a - b).abs() / f64::from(cargo.price) * 100.0)
            .collect();
        off.sort_by(f64::total_cmp);
        let sum = |of: &dyn Fn(usize) -> f64| (0..cells.len()).map(of).sum::<f64>();
        println!(
            "{:12} {:?} | {:?}  {:.2} {:3.0}%  {:.1} | {:.1}  {:.1} | {:.1}",
            cargo.name,
            sorted(|p| p.0),
            sorted(|p| p.1),
            correlation(&pairs),
            quantile(&off, 0.5),
            sum(&|c| f64::from(cells[c].second_u16[index + 1]) / 1024.0),
            sum(&|c| run.demand(c, index)),
            sum(&|c| f64::from(cells[c].values_f32[index + 1])),
            sum(&|c| run.stock(c, index)),
        );
    }
    compare_books(&bytes, &run)
}

/// How many industries, and the original's and the model's sum of each line.
type Sums = (usize, [[f64; 2]; 3]);

/// Sets what each industry earned in the last full year, and in the one before,
/// beside the save's own books (`docs/evidence/industry-ownership-v1.md`).
fn compare_books(bytes: &[u8], run: &Freight) -> Result<(), String> {
    let records = buildings::read(bytes)
        .ok_or("no buildings in the save")?
        .records;
    if records.len() != run.map().buildings.len() {
        return Err("a building of the save has no type".to_owned());
    }
    let sum = |record: &buildings::BuildingRecord, at: usize| {
        let bytes: [u8; 4] = record.data[at..at + 4].try_into().expect("four bytes");
        f64::from(f32::from_le_bytes(bytes))
    };
    println!("industry             year  revenue             material            overhead (dollars a building: original | model)");
    let mut lines: BTreeMap<(&str, usize), Sums> = BTreeMap::new();
    let mut profits = Vec::new();
    for (index, (record, placed)) in records.iter().zip(&run.map().buildings).enumerate() {
        let kind = &run.map().kinds[placed.kind];
        let Some(books) = run
            .books(index)
            .filter(|_| kind.industry && !kind.recipes.is_empty())
        else {
            continue;
        };
        for ago in 1..3 {
            let saved = [0x310, 0x338, 0x360].map(|line| sum(record, line + 4 * ago));
            let ours = [&books.revenue, &books.material, &books.overhead];
            let line = lines.entry((&kind.name, ago)).or_default();
            line.0 += 1;
            for (part, (saved, ours)) in line.1.iter_mut().zip(saved.into_iter().zip(ours)) {
                part[0] += saved;
                part[1] += f64::from(ours[ago]);
            }
            profits.push((saved[0] - saved[1] - saved[2], books.profit(ago)));
        }
    }
    for ((name, ago), (count, parts)) in &lines {
        let part = |part: usize| parts[part].map(|sum| sum / *count as f64);
        let shown: Vec<String> = (0..3)
            .map(|index| format!("{:8.0} | {:8.0}", part(index)[0], part(index)[1]))
            .collect();
        println!("{name:20} -{ago}   {}", shown.join("  "));
    }
    let mut off: Vec<f64> = profits.iter().map(|(a, b)| (a - b).abs()).collect();
    off.sort_by(f64::total_cmp);
    println!(
        "{} years of profit, correlation {:.4}, off by a median of ${:.0}, ${:.0} at 90 %",
        profits.len(),
        correlation(&profits),
        quantile(&off, 0.5),
        quantile(&off, 0.9)
    );
    Ok(())
}
