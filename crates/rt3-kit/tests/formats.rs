//! Saves of the versions 9701 and 9901 (#454), on the private starts of the
//! three installations and the populated save, where they are.
//!
//! `RT3_CONTROL_SAVE_106` and `RT3_CONTROL_SAVE_106_FULL` name the two of
//! version 9901; without them they are looked for beside
//! `RT3_CONTROL_SAVE_105`. A test without its files says so and passes.

use std::path::{Path, PathBuf};

use rt3_kit::catalogue::Catalogue;
use rt3_kit::events::read_scenario;
use rt3_kit::formats::{reading, unknown_to, File, Reading, Unknown};
use rt3_kit::profile::{Profile, Rules};
use rt3_kit::save::{from_bytes, inventory, Inventory, NotListed};
use rt3_kit::{buildings, calendar, cities, companies, players, trade};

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

/// The readers of what a file *means* refuse the versions that the table does
/// not let a world be made of, and read the very same bytes as 9701.
#[test]
fn no_reader_of_meaning_takes_an_unproven_version() {
    type Reader = (&'static str, fn(&[u8]) -> bool);
    const READERS: [Reader; 12] = [
        ("trade", |b| trade::read(b).is_some()),
        ("track limit", |b| trade::limits_track(b).is_some()),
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
    let saves = [vanilla(), minimal(), full()];
    for bytes in saves.into_iter().flatten() {
        for version in [9701, 9801, 9901] {
            let bytes = with_version(&bytes, version);
            let world = [Rules::V105, Rules::Community106]
                .map(|rules| reading(rules, File::Save, version) == Reading::World);
            assert_eq!(world[0], world[1], "no world for one alone yet");
            for (name, reads) in READERS {
                assert_eq!(reads(&bytes), world[0], "{name} of {version}");
            }
        }
    }
}

#[test]
fn a_damaged_save_is_refused() {
    let Some(good) = minimal() else { return };
    assert_eq!(why(&good), None);
    for version in [0u32, 9609, 9702, 9801, 9900, 9902, 10_000] {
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

/// Neither start has a railway, so one that has is not listed. The populated
/// save under the other version's word stands for it.
#[test]
fn a_railway_in_version_9901_is_refused_as_unchecked() {
    let Some(bytes) = save("RT3_TRACK_SAVE", "") else {
        return;
    };
    assert_eq!(listed(&bytes).version, 9701);
    let bytes = with_version(&bytes, 9901);
    assert_eq!(why(&bytes), Some(NotListed::RailwayUnchecked("stations")));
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
        // Under 9901's word the list leads to it; a railway is told of last.
        match inventory(&with_version(&bytes, 9901)) {
            Ok(found) => assert_eq!(found.save.source_map, name, "{variable}"),
            Err(why) => {
                let railway = matches!(why, NotListed::RailwayUnchecked(_));
                assert!(
                    railway && variable == "RT3_TRACK_SAVE",
                    "{variable}: {why:?}"
                );
            }
        }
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
