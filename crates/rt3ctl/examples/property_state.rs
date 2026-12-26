//! Who owns what in saves, for `tools/event-property.py` (`docs/evidence/event-property-v1.md`).
//!
//! One line of JSON for each save, in the order asked: the pieces of track, the stations and
//! the other railway buildings with their owners, and the trains with their orders and loads.
//!
//! ```sh
//! cargo run --release -p rt3ctl --example property_state -- <save>...
//! ```

use std::process::ExitCode;

use rt3_kit::{rail, standing};
use serde_json::{json, Value};

fn main() -> ExitCode {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        eprintln!("usage: property_state <save>...");
        return ExitCode::from(2);
    }
    for path in paths {
        match state(&path) {
            Ok(told) => println!("{told}"),
            Err(error) => {
                eprintln!("property_state: {error}");
                return ExitCode::from(1);
            }
        }
    }
    ExitCode::SUCCESS
}

fn state(path: &str) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let all = standing::read(&bytes).ok_or("what stands does not read")?;
    let mut loads: Vec<Vec<Value>> = vec![Vec::new(); all.trains.len()];
    for car in &rail::cars(&bytes).ok_or("no cars")?.records {
        let word = |at: usize| -> Result<[u8; 4], String> {
            let found = car.data.get(at..).and_then(|rest| rest.first_chunk());
            found.copied().ok_or_else(|| "a car is cut short".into())
        };
        let train = i32::from_le_bytes(word(0x390)?);
        let of = usize::try_from(train - 1).ok();
        if let Some(cars) = of.and_then(|of| loads.get_mut(of)) {
            let cargo = i32::from_le_bytes(word(0x38c)?);
            cars.push(json!([cargo, f32::from_le_bytes(word(0x398)?)]));
        }
    }
    let trains = all.trains.iter().zip(loads).map(|(train, loads)| {
        let stops = train.stops.iter().map(|stop| json!(stop.station));
        json!({
            "owner": train.owner, "bought": train.bought, "vehicles": train.vehicles,
            "stops": stops.collect::<Vec<_>>(), "next": train.next, "loads": loads,
        })
    });
    let stations = all.stations.iter();
    let stations = stations.map(|one| json!([one.slot, one.owner, one.kind]));
    let pieces = all.pieces.iter();
    let pieces = pieces.map(|one| json!([one.slot, one.state.owner]));
    let works = all.works.iter();
    let works = works.map(|one| json!([one.owner, one.kind]));
    Ok(json!({
        "player": all.player, "trains": trains.collect::<Vec<_>>(),
        "stations": stations.collect::<Vec<_>>(), "pieces": pieces.collect::<Vec<_>>(),
        "works": works.collect::<Vec<_>>(),
    }))
}
