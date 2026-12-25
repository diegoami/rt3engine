//! What saves say of their trains' cargo: the cars, the stations with their towns' terms and
//! the level of difficulty, for `tools/cargo-trip.py` (`docs/evidence/cargo-trip-v1.md`).
//!
//! One line of JSON for each save, in the order asked.
//!
//! ```sh
//! cargo run --release -p rt3ctl --example trip_state -- <save>...
//! ```

use std::process::ExitCode;

use rt3_kit::{buildings, rail, save};
use serde_json::{json, Value};

/// The tag before the game's settings, and the level of difficulty in them (`0x0041be5f`).
const SETTINGS: [u8; 4] = 0x3714u32.to_le_bytes();
const LEVEL: usize = 0x7d;
/// Where a save of version 9701 has the name of its map, 17 bytes into the settings.
const MAP_NAME: usize = 17;

fn main() -> ExitCode {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        eprintln!("usage: trip_state <save>...");
        return ExitCode::from(2);
    }
    for path in paths {
        match state(&path) {
            Ok(told) => println!("{told}"),
            Err(error) => {
                eprintln!("trip_state: {error}");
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

fn text(field: &[u8]) -> String {
    let end = field.iter().position(|&byte| byte == 0);
    let field = &field[..end.unwrap_or(field.len())];
    field.iter().map(|&byte| char::from(byte)).collect()
}

fn state(path: &str) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let read = save::from_bytes(&bytes).ok_or("not a version-9701 save")?;
    let mut starts = bytes.windows(4).enumerate().filter(|(at, tag)| {
        let name = &bytes[(at + 4 + MAP_NAME).min(bytes.len())..];
        *tag == SETTINGS && name.starts_with(read.source_map.as_bytes())
    });
    let (settings, _) = starts.next().ok_or("no settings")?;
    let level = *bytes.get(settings + 4 + LEVEL).ok_or("no settings")?;

    let mut cars = Vec::new();
    for car in &read.cars.records {
        let data = &car.data;
        cars.push(json!({
            "slot": car.slot, "vehicle": rail::vehicle_id(car).map(text), "train": int(data, 0x390)?,
            "cargo": int(data, 0x38c)?, "loads": float(data, 0x398)?, "value": float(data, 0x39c)?,
            "kept": float(data, 0x3a0)?, "cost": float(data, 0x3a4)?,
        }));
    }
    let mut trains = Vec::new();
    for train in &read.trains.records {
        let run = rail::train_run(train).ok_or("a train's record is cut short")?;
        trains.push(json!({ "position": run.position, "speed": run.speed }));
    }
    let mut stations = Vec::new();
    for station in &read.stations.records {
        let links = rail::station_links(station).ok_or("a station without a building")?;
        let name = rail::station_name(station).ok_or("a station without a name")?;
        let mut housed = read.buildings.records.iter();
        let building = housed.find(|building| building.slot == links.building_slot as usize);
        let town = building.and_then(buildings::town_slot);
        let mut towns = read.cities.records.iter();
        let town = towns.find(|city| Some(city.slot) == town);
        let town = town.ok_or("a station without a town")?;
        stations.push(json!({
            "name": text(name.name_bytes),
            "cell": [float(&station.data, 0x4a8)?, float(&station.data, 0x4ac)?],
            "town": town.label_bytes().map(text), "since": int(&town.data, 0x317)?,
            "terms": float(&town.data, 0x31b)?,
        }));
    }
    Ok(json!({ "level": level, "cars": cars, "trains": trains, "stations": stations }))
}
