//! The maps on which all track of a company joins its own (`docs/evidence/build-bars-v1.md`),
//! as the installation has them. Needs `RT3_HOME`.

use std::path::PathBuf;

use engine::session::SessionOrder;
use engine::track::{StationRefusal, WorldPoint};
use rt3_kit::trade::build_bars;
use rt3ctl::session_cmd::new_map_session;

const JOINED: [&str; 11] = [
    "Alternate USA",
    "California Island",
    "Central Pacific",
    "Chicago to New York",
    "Crossing the Alps",
    "Dutchlantis",
    "Go West!",
    "Rhodes Unfinished",
    "Southern Pacific",
    "State of Germany",
    "War Effort",
];

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the maps where all track joins");
    }
    home
}

#[test]
fn eleven_maps_want_all_track_to_join() {
    let Some(home) = home() else {
        return;
    };
    let mut found = Vec::new();
    for entry in std::fs::read_dir(home.join("maps")).expect("the maps") {
        let path = entry.expect("a map").path();
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        if !path.extension().is_some_and(|kind| kind == "gmp") {
            continue;
        }
        let bytes = std::fs::read(&path).expect("it reads");
        if build_bars(&bytes).is_some_and(|bars| bars.apart) {
            found.push(name);
        }
    }
    found.sort();
    assert_eq!(found, JOINED);
}

/// *Crossing the Alps* takes one station on open ground and no second; *Britain* takes both.
#[test]
fn a_new_game_of_such_a_map_takes_one_station_off_the_track() {
    let Some(home) = home() else {
        return;
    };
    for (map, joined) in [("Crossing the Alps", true), ("Britain", false)] {
        let game = new_map_session(&home, map, 12, 1, true);
        let mut game = game.expect("a new game");
        assert_eq!(game.build_bars().apart, joined, "{map}");
        let towns = game.places().iter();
        let beside = towns.map(|town| [town.at[0] + 700.0, town.at[1]]);
        let mut free: Vec<WorldPoint> = beside
            .filter(|at| game.check_trackside_station(*at, 0.0).is_ok())
            .collect();
        assert!(free.len() > 2, "{map} has {} places", free.len());
        let first = SessionOrder::BuildTracksideStation {
            at: free.remove(0),
            heading: 0.0,
            size: Default::default(),
        };
        game.apply(first).expect("the first stands anywhere");
        for at in free {
            let said = game.check_trackside_station(at, 0.0);
            assert_eq!(
                said == Err(StationRefusal::MustJoin),
                joined,
                "{map}: {at:?}"
            );
        }
    }
}
