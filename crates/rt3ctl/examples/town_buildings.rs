//! The placed buildings of saves, each with the town it belongs to, for
//! `tools/town-change.py` (`docs/evidence/town-change-observed-v1.md`).
//!
//! One line of JSON for each save, in the order asked.
//!
//! ```sh
//! cargo run --release -p rt3ctl --example town_buildings -- <save>...
//! ```

use std::process::ExitCode;

use rt3_kit::{buildings, save};
use serde_json::{json, Value};

/// Where a save's scenario record begins, and the density of the towns in it.
const DENSITY: usize = 974 + 0xbde;

fn main() -> ExitCode {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        eprintln!("usage: town_buildings <save>...");
        return ExitCode::from(2);
    }
    for path in paths {
        match listed(&path) {
            Ok(told) => println!("{told}"),
            Err(error) => {
                eprintln!("town_buildings: {error}");
                return ExitCode::from(1);
            }
        }
    }
    ExitCode::SUCCESS
}

fn text(field: &[u8]) -> String {
    let end = field.iter().position(|&byte| byte == 0);
    field[..end.unwrap_or(field.len())]
        .iter()
        .map(|&byte| char::from(byte))
        .collect()
}

fn listed(path: &str) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let read = save::from_bytes(&bytes).ok_or("not a version-9701 save")?;
    let markers =
        buildings::read_markers(&bytes, &read.buildings).ok_or("the markers cannot be read")?;
    let mut placed = Vec::new();
    for (record, marker) in read.buildings.records.iter().zip(&markers) {
        let town = buildings::town_slot(record).ok_or("a building's record is cut short")?;
        let [x, _, z] = marker.position;
        placed.push(json!([text(marker.fields[0]), town, x, z]));
    }
    let mut towns = Vec::new();
    for record in &read.cities.records {
        let place = record.place().ok_or("a town's record is cut short")?;
        towns.push(json!({
            "slot": record.slot, "region": place.region, "size": place.size,
            "name": record.label_bytes().map(text).unwrap_or_default(),
        }));
    }
    let density = bytes.get(DENSITY..).and_then(|rest| rest.first_chunk());
    let density = f32::from_le_bytes(*density.ok_or("the scenario is cut short")?);
    Ok(json!({ "towns": towns, "buildings": placed, "density": density }))
}
