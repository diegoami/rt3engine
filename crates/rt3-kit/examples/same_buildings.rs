//! How many buildings saves have in common, by model and place: whether new games of a map
//! open on the same towns (#616).
//!
//! ```sh
//! cargo run --release -p rt3-kit --example same_buildings -- <save>...
//! ```

use std::collections::BTreeSet;

use rt3_kit::buildings;

/// The model and the place, to a tenth of a unit, of each building of a save.
fn stand_in(path: &str) -> Result<BTreeSet<(Vec<u8>, i64, i64)>, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let unread = || format!("{path}: its buildings do not read");
    let records = buildings::read(&bytes).ok_or_else(unread)?;
    let markers = buildings::read_markers(&bytes, &records).ok_or_else(unread)?;
    let tenths = |at: f32| (at * 10.0) as i64;
    let one = |marker: &buildings::BuildingMarker| {
        let [x, _, z] = marker.position;
        (marker.nested[0].to_vec(), tenths(x), tenths(z))
    };
    Ok(markers.iter().map(one).collect())
}

fn main() {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    let read: Result<Vec<_>, String> = paths.iter().map(|path| stand_in(path)).collect();
    let all = read.unwrap_or_else(|error| {
        eprintln!("same_buildings: {error}");
        std::process::exit(1);
    });
    for (path, own) in paths.iter().zip(&all) {
        let same: Vec<usize> = (all.iter())
            .map(|other| own.intersection(other).count())
            .collect();
        println!(
            "{path}: {} buildings, in common with each {same:?}",
            own.len()
        );
    }
}
