//! Files of the versions 9701, 9801 and 9901 (#454), on the private starts of the
//! three installations and the populated save, where they are.
//!
//! `RT3_CONTROL_SAVE_106` and `RT3_CONTROL_SAVE_106_FULL` name the two of
//! version 9901; without them they are looked for beside
//! `RT3_CONTROL_SAVE_105`. A test without its files says so and passes.

use std::path::{Path, PathBuf};

use rt3_kit::catalogue::Catalogue;
use rt3_kit::events::read_scenario;
use rt3_kit::formats::{new_in_1_06, unknown_to, Unknown};
use rt3_kit::map::GmpMap;
use rt3_kit::profile::{Profile, Rules};
use rt3_kit::save::{from_bytes, inventory, Inventory, NotListed};
use rt3_kit::{
    buildings, calendar, cellstate, cities, companies, players, rail, terrain, tiles, trade, trees,
};

fn named(variable: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(variable).filter(|path| !path.is_empty())?);
    Some(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
}

fn save(variable: &str, beside: &str) -> Option<Vec<u8>> {
    let path = named(variable).or_else(|| {
        let start = named("RT3_CONTROL_SAVE_105")?;
        Some(start.with_file_name(beside)).filter(|path| path.is_file() && !beside.is_empty())
    });
    if path.is_none() {
        eprintln!("{variable} unset; skipping what needs that save");
    }
    Some(std::fs::read(path?).expect("the save reads"))
}

fn vanilla() -> Option<Vec<u8>> {
    save("RT3_CONTROL_SAVE_105", "")
}

fn minimal() -> Option<Vec<u8>> {
    save("RT3_CONTROL_SAVE_106", "rt3c-bi-1829-106.gms")
}

fn full() -> Option<Vec<u8>> {
    save("RT3_CONTROL_SAVE_106_FULL", "rt3c-bi-1829-106-full.gms")
}

fn listed(bytes: &[u8]) -> Inventory {
    inventory(bytes).unwrap_or_else(|why| panic!("{why:?}"))
}

fn with_version(bytes: &[u8], version: u32) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    bytes[..4].copy_from_slice(&version.to_le_bytes());
    bytes
}

fn why(bytes: &[u8]) -> Option<NotListed> {
    inventory(bytes).err()
}

/// Everything of a start that the draws of a new game do not touch.
fn start(bytes: &[u8]) -> impl PartialEq + std::fmt::Debug {
    let save = listed(bytes).save;
    // What the readers of meaning say if they take it for the older version.
    let as_9701 = &with_version(bytes, 9701);
    let trade = trade::read(as_9701).expect("trade");
    let companies: Vec<_> = (save.companies.records.iter())
        .map(|one| {
            let cash = companies::Finance::read(one).expect("finance").cash();
            let name = companies::name(one).map(str::to_owned);
            (name, companies::founded_year(one), cash)
        })
        .collect();
    let players: Vec<_> = (save.players.records.iter())
        .map(|one| {
            (
                players::name(one).map(str::to_owned),
                players::character(one),
            )
        })
        .collect();
    // Without their height: a new game levels the ground under what it builds.
    let cities = cities::read_markers(bytes, &save.cities).expect("markers");
    let cities: Vec<_> = (cities.iter())
        .map(|one| {
            let [x, _, z] = one.position;
            (one.city_slot, [x, z], one.behaviors.len())
        })
        .collect();
    let events = read_scenario(as_9701)
        .expect("the scenario's events")
        .events;
    (
        (save.source_map, companies, players, cities),
        calendar::read(bytes).expect("a calendar"),
        (trade.economy, trade.density, trade.trades),
        events,
    )
}

/// The towns, the money, the dates, the ports' recipes and the events are the
/// same from the same scenario, started under each program.
#[test]
fn the_starts_of_both_versions_read_the_same() {
    let Some(old) = vanilla() else { return };
    let heights = |bytes: &[u8]| listed(bytes).save.terrain.heights;
    for bytes in [minimal(), full()].into_iter().flatten() {
        assert_eq!(listed(&bytes).version, 9901);
        assert_eq!(start(&bytes), start(&old));
        let (new, old) = (heights(&bytes), heights(&old));
        let other = new.iter().zip(&old).filter(|(a, b)| a != b).count();
        assert_eq!(new.len(), old.len());
        assert!(other * 100 < new.len(), "{other} heights differ");
        let save = listed(&bytes).save;
        // The markers behind the buildings hold their places a second time.
        let markers = buildings::read_markers(&bytes, &save.buildings).expect("markers");
        assert_eq!(markers.len(), save.buildings.records.len());
    }
}

/// What the patched program is seen to do in its code: it lists the buildings
/// that are no industry too, and clears the word at `+0x39`.
#[test]
fn the_scenario_lists_more_buildings_in_version_9901() {
    const WORD: std::ops::Range<usize> = 974 + 0x39..974 + 0x3d;
    let list = |bytes: &[u8]| trade::listed(bytes).expect("a list");
    let Some(old) = vanilla() else { return };
    assert_eq!(list(&old).len(), 67);
    assert_ne!(old[WORD], [0; 4]);
    for (bytes, more) in [(minimal(), 22), (full(), 24)] {
        let Some(bytes) = bytes else { continue };
        assert_eq!(bytes[WORD], [0; 4]);
        let list = list(&bytes);
        assert_eq!(list.len(), 67 + more);
        let has = |name: &str| list.iter().find(|(one, _)| one == name).map(|(_, on)| *on);
        assert_eq!((has("Hotel"), has("Church")), (Some(true), Some(false)));
        assert_eq!(has("Hospital").is_some(), more == 24);
        // The added industries are not on the old map's list.
        assert_eq!(has("Furnace"), None);
    }
}

#[test]
fn no_world_is_made_of_a_save_of_version_9901() {
    for bytes in [minimal(), full()].into_iter().flatten() {
        assert!(from_bytes(&bytes).is_none());
        // Nor by calling it 9701: the name of its map is elsewhere.
        let renamed = with_version(&bytes, 9701);
        assert!(from_bytes(&renamed).is_none());
        assert_eq!(why(&renamed), Some(NotListed::Unsupported));
    }
}

/// The readers of what a file *means* take version 9801 as 9701, which one function writes,
/// and refuse one of 9901 that has something 1.05 has no meaning for.
#[test]
fn no_reader_of_meaning_takes_what_is_unproven() {
    type Reader = (&'static str, fn(&[u8]) -> bool);
    const READERS: [Reader; 13] = [
        ("trade", |b| trade::read(b).is_some()),
        ("track limit", |b| trade::limits_track(b).is_some()),
        ("build bars", |b| trade::build_bars(b).is_some()),
        ("events", |b| read_scenario(b).is_some()),
        ("money", |b| rt3_kit::money::read(b).is_some()),
        ("rivals", |b| rt3_kit::rivals::read(b).is_some()),
        ("market", |b| companies::Market::read(b).is_some()),
        ("standing", |b| rt3_kit::standing::read(b).is_some()),
        ("express", |b| rt3_kit::express::read(b).is_some()),
        ("locomotives", |b| rt3_kit::locomotives::read(b).is_some()),
        ("territories", |b| rt3_kit::territories::read(b).is_some()),
        ("territory map", |b| {
            rt3_kit::territories::read_map(b).is_some()
        }),
        ("trees", |b| {
            let grid = rt3_kit::terrain::read_framed(b).expect("terrain");
            rt3_kit::trees::read(b, &grid).is_some()
        }),
    ];
    let all = |bytes: &[u8]| READERS.map(|(name, reads)| (name, reads(bytes)));
    let every = |told: bool| READERS.map(|(name, _)| (name, told));
    for bytes in [vanilla(), minimal(), full()].into_iter().flatten() {
        assert_eq!(all(&with_version(&bytes, 9701)), every(true));
        assert_eq!(all(&with_version(&bytes, 9801)), every(true));
    }
    // What 1.06 wrote without anything new is told; with something new, nothing is.
    for bytes in [minimal(), full()].into_iter().flatten() {
        assert_eq!(new_in_1_06(&bytes), None);
        assert_eq!(all(&bytes), every(true));
        for at in LOCKS {
            let mut locked = bytes.clone();
            locked[at] = 1;
            assert!(new_in_1_06(&locked).is_some(), "byte {at}");
            assert_eq!(all(&locked), every(false), "byte {at}");
        }
    }
}

/// The four bytes that lock the economy and set weather and speed in 1.06.
const LOCKS: std::ops::Range<usize> = 974 + 0x39..974 + 0x3d;

#[test]
fn a_damaged_save_is_refused() {
    let Some(good) = minimal() else { return };
    assert_eq!(why(&good), None);
    for version in [0u32, 9609, 9702, 9900, 9902, 10_000] {
        let other = with_version(&good, version);
        assert_eq!(why(&other), Some(NotListed::Unsupported), "{version}");
    }
    let save = listed(&good).save;
    // What is missing is the first that is looked for, wherever it lies. A file
    // without the name of its map is hardly a save, and no section is named.
    let ends = [
        (0, None),
        (3, None),
        (4, None),
        (974, None),
        (30_400, None),
        (save.terrain.offset, Some("terrain")),
        (save.tiles.end_offset, Some("tiles")),
        (save.buildings.end_offset, Some("cities")),
        (save.companies.end_offset, Some("cities")),
        (save.players.end_offset, Some("cities")),
        (save.cities.end_offset, Some("cities")),
    ];
    for (end, missing) in ends {
        let cut = &good[..end - usize::from(end > 4)];
        let expected = missing.map_or(NotListed::Unsupported, NotListed::Missing);
        assert_eq!(why(cut), Some(expected), "cut at {end}");
    }
    // The tags before the map's name, and each section's own.
    let name = good.windows(4).position(|w| w == b".gmp").expect("a name");
    let name = good[..name]
        .iter()
        .rposition(|b| *b < b' ')
        .expect("its start")
        + 1;
    for (at, section) in [
        (name - 25, None),
        (name - 21, None),
        (name, None),
        (save.buildings.section_offset, Some("buildings")),
        (save.companies.section_offset, Some("companies")),
        (save.events.section_offset, Some("events")),
    ] {
        let mut broken = good.clone();
        broken[at] = 0xff;
        let expected = section.map_or(NotListed::Unsupported, NotListed::Missing);
        assert_eq!(why(&broken), Some(expected), "byte {at}");
    }
}

/// A file of `docs/evidence/original-railway-files-v1.md`, from the folder that
/// `RT3_RAILWAY_FILES` names or from where the artifacts are pulled to.
fn railway(name: &str) -> Option<Vec<u8>> {
    let folder = named("RT3_RAILWAY_FILES").unwrap_or_else(|| {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.cache/research/original-railway-files-2026-12-24")
    });
    let path = folder.join(name);
    if !path.is_file() {
        eprintln!("{name} is not there; skipping what needs it");
        return None;
    }
    Some(std::fs::read(path).expect("the file reads"))
}

/// What the clicks of the pair settle: stations by name, the train's vehicles and its
/// route, how much track of whom, and each record's width.
fn laid(bytes: &[u8]) -> impl PartialEq + std::fmt::Debug {
    let save = listed(bytes).save;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let names: Vec<_> = (save.stations.records.iter())
        .map(|one| {
            let links = rail::station_links(one).expect("links");
            let name = text(rail::station_name(one).expect("a name").name_bytes);
            // The building it stands in is there, and is a station.
            let building = save.buildings.records.iter();
            let mut building = building.filter(|b| b.slot == links.building_slot as usize);
            let label = text(
                building
                    .next()
                    .expect("its building")
                    .label_bytes()
                    .unwrap(),
            );
            (
                name,
                links.station_slot,
                links.track_slot,
                label.contains("Station"),
            )
        })
        .collect();
    let cars: Vec<_> = (save.cars.records.iter())
        .map(|one| text(rail::vehicle_id(one).expect("a vehicle")))
        .collect();
    let track: Vec<_> = (save.track.records.iter())
        .map(|one| {
            let state = rail::track_state(one).expect("a piece");
            (
                one.slot,
                state.owner,
                state.neighbors,
                state.structure,
                state.layout,
            )
        })
        .collect();
    let widths = [
        save.stations.records[0].data.len(),
        save.cars.records[0].data.len(),
        save.trains.records[0].data.len(),
        save.track.records[0].data.len(),
    ];
    let routes = format!("{:?}", rail::train_routes(&save.trains).expect("routes"));
    let consists = rail::train_consists(&save.trains, &save.cars).expect("consists");
    (
        names,
        cars,
        track,
        widths,
        (routes, consists.len(), save.track_lines.records.len()),
    )
}

/// The same railway laid by the same clicks in each program: the 9901 save says of it what
/// its 9701 twin says, and its company's books add up to the cash.
#[test]
fn a_railway_of_1_06_reads_as_its_twin_of_1_05() {
    let pair = ["rt3c-bi-line-105.gms", "rt3c-bi-line-106-full.gms"];
    let [Some(old), Some(new)] = pair.map(railway) else {
        return;
    };
    assert_eq!((listed(&old).version, listed(&new).version), (9701, 9901));
    assert_eq!(laid(&new), laid(&old));
    assert!(from_bytes(&new).is_none(), "no world is made of it");
    for bytes in [&old, &new] {
        let save = listed(bytes).save;
        let own = companies::Finance::read(&save.companies.records[2]).expect("books");
        // This year's income and costs, and what track, stations and the train cost.
        use companies::Line::*;
        let line = |line| own.line(line, 0).expect("this year");
        let flows = [
            ExpressRevenue,
            FreightRevenue,
            IndustryProfits,
            MiscRevenue,
            TrackMaintenance,
            StationMaintenance,
            TrainMaintenance,
            Fuel,
            Interest,
            Overhead,
            Salaries,
            MiscCosts,
        ];
        let earned: f64 = flows.map(line).iter().sum();
        let bought: f64 = [Stations, Track, Trains, IndustryBuildings]
            .map(line)
            .iter()
            .sum();
        let begun = own.line(Cash, 1).expect("the year before");
        let cash = begun + earned - bought;
        assert!((cash - own.cash()).abs() < 1.0, "{cash} and {}", own.cash());
        assert_eq!(
            (begun, line(Stations), line(Trains)),
            (1_100_000.0, 200_000.0, 10_000.0)
        );
        assert!(line(Interest) > 2_000.0 && line(Fuel) < -200.0);
    }
    // Damage is refused, by the section.
    let save = listed(&new).save;
    for (at, section) in [
        (save.stations.section_offset, "stations"),
        (save.cars.section_offset, "cars"),
        (save.trains.section_offset, "trains"),
        (save.track.section_offset, "track"),
        (save.track_lines.section_offset, "track lines"),
    ] {
        let mut broken = new.clone();
        broken[at] = 0xff;
        assert_eq!(why(&broken), Some(NotListed::Missing(section)));
    }
}

/// 1.05 writes 9801 for a train with a Class A1, by the function that writes 9701.
#[test]
fn a_save_of_version_9801_is_listed_and_makes_a_state_and_no_trip() {
    let Some(bytes) = railway("rt3c-ec-line-105.gms") else {
        return;
    };
    let Inventory { version, save } = listed(&bytes);
    assert_eq!(
        (version, save.source_map.as_str()),
        (9801, "Eastern China.gmp")
    );
    let cars = save.cars.records.iter();
    let cars: Vec<_> = cars.map(|one| rail::vehicle_id(one).unwrap()).collect();
    assert_eq!(cars, [&b"ClassA1L"[..], b"ClassA1T"]);
    let records = [&save.stations.records.len(), &save.trains.records.len()];
    assert_eq!(records, [&2, &1]);
    assert_eq!(save.track.records.len(), 99);
    assert!(calendar::read(&bytes).is_some());
    assert!(from_bytes(&bytes).is_none() && trade::read(&bytes).is_some());
    // A session begins from it by the rules of the program that wrote it (#454).
    use rt3_kit::profile::Rules;
    let state = |rules| rt3_kit::save::state_from_bytes(rules, &bytes);
    assert!(state(Rules::V105).is_ok_and(|save| save.track.records.len() == 99));
    assert!(state(Rules::Community106).is_err());
}

/// The shipped map of *British Isles*, and the same opened in 1.06's editor and saved
/// unchanged: whatever a game is made of is the same in both.
#[test]
fn a_map_of_1_06_says_what_its_twin_of_1_05_says() {
    let Some(new) = railway("rt3c-bi-map-106-full.gmp") else {
        return;
    };
    let Some(home) = named("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping the twin of a 1.06 map");
        return;
    };
    let old = std::fs::read(home.join("maps/British Isles.gmp")).expect("the map");
    let path = Path::new("British Isles.gmp");
    assert!(
        GmpMap::from_bytes(path, &new).is_err(),
        "1.05 does not open it"
    );
    let [a, b] = [&old, &new].map(|bytes| {
        let map = GmpMap::from_bytes_by(Rules::Community106, path, bytes);
        map.unwrap_or_else(|error| panic!("{error}"))
    });
    assert_eq!((a.version, b.version), (9701, 9901));
    assert_eq!((a.year_words(), a.text_len), (b.year_words(), b.text_len));

    let grids = [&old, &new].map(|bytes| terrain::read_framed(bytes).expect("terrain"));
    let bits = |grid: &terrain::HeightGrid| -> Vec<u32> {
        grid.heights.iter().map(|height| height.to_bits()).collect()
    };
    assert_eq!(bits(&grids[0]), bits(&grids[1]));
    macro_rules! same {
        ($($name:literal: $read:expr;)*) => {$(
            let read = $read;
            let [a, b] = [(&old, &grids[0]), (&new, &grids[1])]
                .map(|(bytes, grid)| format!("{:?}", read(bytes, grid)));
            assert!(a != "None", "{}", $name);
            assert!(a == b, "{} differs", $name);
        )*};
    }
    type Bytes<'a> = &'a Vec<u8>;
    type Grid<'a> = &'a terrain::HeightGrid;
    same! {
        "tiles": |b: Bytes, g: Grid| tiles::read(b, g).map(|all| all.records);
        "cells": |b: Bytes, g: Grid| cellstate::read(b, g);
        "trees": |b: Bytes, g: Grid| trees::read(b, g);
        "buildings": |b: Bytes, _: Grid| {
            let all = buildings::read(b)?;
            let markers = format!("{:?}", buildings::read_markers(b, &all)?);
            Some((all.records, markers))
        };
        // The records hold addresses of the program's memory beside what is read of them.
        "towns": |b: Bytes, _: Grid| {
            let all = cities::read(b)?;
            let places: Vec<_> = all.records.iter().map(|one| one.place()).collect();
            let labels = all.records.iter().filter_map(|one| one.label_bytes());
            let labels = labels.map(|one| one.split(|byte| *byte == 0).next());
            let labels: Vec<_> = labels.collect();
            Some(format!("{places:?} {labels:?} {:?}", cities::read_markers(b, &all)?))
        };
        "companies": |b: Bytes, _: Grid| companies::read(b).map(|all| {
            let books = all.records.iter().map(companies::Finance::read);
            books.collect::<Vec<_>>()
        });
        "players": |b: Bytes, _: Grid| players::read(b).map(|all| all.records);
        "trade": |b: Bytes, _: Grid| trade::read(b).map(|one| {
            // 1.06 lists the types that are no industry too.
            assert!(one.has_industry("Textile Mill"));
            (one.economy, one.density, one.trades, one.bars_building, one.bars_buying)
        });
        "track limit": |b: Bytes, _: Grid| trade::limits_track(b);
        "build bars": |b: Bytes, _: Grid| trade::build_bars(b);
        "events": |b: Bytes, _: Grid| read_scenario(b).map(|one| one.events);
        "money": |b: Bytes, _: Grid| rt3_kit::money::read(b);
        "rivals": |b: Bytes, _: Grid| rt3_kit::rivals::read(b);
        "standing railways": |b: Bytes, _: Grid| rt3_kit::standing::read(b);
        "passengers": |b: Bytes, _: Grid| rt3_kit::express::read(b);
        "locomotives": |b: Bytes, _: Grid| rt3_kit::locomotives::read(b);
        "territories": |b: Bytes, _: Grid| rt3_kit::territories::read(b);
        "territory map": |b: Bytes, _: Grid| rt3_kit::territories::read_map(b).map(|one| {
            let cells = (0..one.cols * one.rows).map(|at| one.cell(at % one.cols, at / one.cols));
            (one.cols, one.rows, cells.collect::<Vec<_>>())
        });
    }
    // Every industry the old list has is in the new one, on or off as it was.
    let [a, b] = [&old, &new].map(|bytes| trade::listed(bytes).expect("a list"));
    assert_eq!((a.len(), b.len()), (67, 91));
    assert!(a.iter().all(|one| b.contains(one)));

    // With something new in it, it is refused, and nobody tells what it means.
    let mut locked = new.clone();
    locked[LOCKS.start] = 1;
    let refused = GmpMap::from_bytes_by(Rules::Community106, path, &locked);
    let why = refused.expect_err("refused").to_string();
    assert!(
        why.contains("locked economy") && why.contains("not played yet"),
        "{why}"
    );
    for end in [4, 30_000, 2_000_000, new.len() - 4] {
        assert!(
            new_in_1_06(&new[..end]).is_some() || end > 7_000_000,
            "cut at {end}"
        );
    }
}

/// The place found through the list is the fixed one in every save of 9701.
#[test]
fn both_ways_to_the_maps_name_agree() {
    for variable in [
        "RT3_SAVE",
        "RT3_CONTROL_SAVE",
        "RT3_CONTROL_SAVE_2",
        "RT3_CONTROL_SAVE_105",
        "RT3_TRACK_SAVE",
    ] {
        let Some(bytes) = save(variable, "") else {
            continue;
        };
        let name = listed(&bytes).save.source_map;
        // Under 9901's word the list leads to it.
        assert_eq!(
            listed(&with_version(&bytes, 9901)).save.source_map,
            name,
            "{variable}"
        );
    }
}

fn catalogue(profile: Profile) -> Option<Catalogue> {
    let Some(root) = named(profile.root_variable()) else {
        eprintln!("{} unset; skipping its catalogue", profile.root_variable());
        return None;
    };
    Some(Catalogue::read(&root).unwrap_or_else(|error| panic!("{error}")))
}

#[test]
fn a_save_of_another_installations_content_shows() {
    let unknown = |profile, bytes: &[u8]| {
        let save = listed(bytes).save;
        Some(unknown_to(&catalogue(profile)?, &save, bytes))
    };
    let own = [
        (Profile::Vanilla105, vanilla()),
        (Profile::Community106, minimal()),
        (Profile::Community106Full, full()),
    ];
    for (profile, bytes) in &own {
        let Some(bytes) = bytes else { continue };
        if let Some(unknown) = unknown(*profile, bytes) {
            assert_eq!(unknown, [], "{profile}");
        }
    }
    let Some(full) = full() else { return };
    let behaviour = |name: &str| Unknown::Behaviour {
        name: name.to_owned(),
    };
    let firm = Unknown::Building {
        name: "ConstructionFirm".to_owned(),
    };
    for profile in [Profile::Vanilla105, Profile::Community106] {
        if let Some(unknown) = unknown(profile, &full) {
            let listed = [behaviour("ConstructionFirm"), behaviour("Hospital")];
            assert_eq!(unknown[0], firm, "{profile}");
            assert_eq!(unknown[1..], listed, "{profile}");
        }
    }
}

#[test]
fn a_missing_locomotive_and_a_cargo_past_the_last_are_named() {
    let (Some(bytes), Some(mut known)) =
        (save("RT3_TRACK_SAVE", ""), catalogue(Profile::Vanilla105))
    else {
        return;
    };
    let mut save = listed(&bytes).save;
    assert_eq!(unknown_to(&known, &save, &bytes), []);
    let last = known.cargoes.len();
    save.tiles.records[7].second_u16[last] = 1;
    assert_eq!(unknown_to(&known, &save, &bytes), [], "the last cargo");
    save.tiles.records[7].second_u16[last + 1] = 1;
    save.tiles.records[9].values_f32[52] = 0.5;
    known
        .vehicles
        .retain(|(_, one)| !one.id_name.eq_ignore_ascii_case("PlanetL"));
    assert_eq!(
        unknown_to(&known, &save, &bytes),
        [
            Unknown::Cargo { number: last + 1 },
            Unknown::Cargo { number: 52 },
            Unknown::Vehicle {
                id: "PlanetL".to_owned()
            },
        ]
    );
}
