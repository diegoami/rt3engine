//! The trains, their cars and the prices at their stations in saves of both versions, for
//! `tools/rival-trains.py` (`docs/evidence/rival-orders-v1.md`).
//!
//! One line of JSON for each save, in the order asked. Each section is read by itself: the
//! project does not list a version-9901 save with a railway, and this claims no more of one
//! than these sections.
//!
//! ```sh
//! cargo run --release -p rt3ctl --example rail_state -- <save>...
//! ```

use std::process::ExitCode;

use rt3_kit::{rail, terrain, tiles};
use serde_json::{json, Value};

fn main() -> ExitCode {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        eprintln!("usage: rail_state <save>...");
        return ExitCode::from(2);
    }
    for path in paths {
        match state(&path) {
            Ok(told) => println!("{told}"),
            Err(error) => {
                eprintln!("rail_state: {error}");
                return ExitCode::from(1);
            }
        }
    }
    ExitCode::SUCCESS
}

fn word(bytes: &[u8], at: usize) -> Result<[u8; 4], String> {
    let found = bytes.get(at..).and_then(|rest| rest.first_chunk());
    found.copied().ok_or_else(|| "a record is cut short".into())
}

fn int(bytes: &[u8], at: usize) -> Result<i32, String> {
    word(bytes, at).map(i32::from_le_bytes)
}

fn float(bytes: &[u8], at: usize) -> Result<f32, String> {
    word(bytes, at).map(f32::from_le_bytes)
}

fn state(path: &str) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let mut cars = Vec::new();
    for car in &rail::cars(&bytes).ok_or("no cars")?.records {
        let data = &car.data;
        cars.push(json!({
            "train": int(data, 0x390)?, "cargo": int(data, 0x38c)?, "loads": float(data, 0x398)?,
            "value": float(data, 0x39c)?, "cost": float(data, 0x3a4)?,
        }));
    }
    let trains = rail::trains(&bytes).ok_or("no trains")?;
    let routes = rail::train_routes(&trains).ok_or("no orders")?;
    let mut told = Vec::new();
    for (train, route) in trains.records.iter().zip(routes) {
        let stops = route.destinations.iter().map(|stop| match stop {
            rail::TrainDestination::Station(slot) => json!(slot),
            rail::TrainDestination::Track(_) => Value::Null,
        });
        told.push(json!({
            "id": int(&train.data, 0)?, "to": route.current_destination,
            "stops": stops.collect::<Vec<_>>(), "speed": float(&train.data, 0xcc)?,
        }));
    }
    let grid = terrain::read_framed(&bytes).ok_or("no terrain")?;
    let cells = tiles::read(&bytes, &grid).ok_or("no cells")?;
    let across = (grid.cols - 1) / 4;
    let mut stations = Vec::new();
    for station in &rail::stations(&bytes).ok_or("no stations")?.records {
        let at = [
            float(&station.data, 0x4a8)? as usize,
            float(&station.data, 0x4ac)? as usize,
        ];
        let cell = cells.records.get(at[1] * across + at[0]);
        let cell = cell.ok_or("a station off the map")?;
        stations.push(json!({
            "slot": int(&station.data, 0)?, "cell": at,
            "price": cell.first_u16.map(|price| u32::from(price) * 16).to_vec(),
        }));
    }
    Ok(json!({ "cars": cars, "trains": told, "stations": stations }))
}
