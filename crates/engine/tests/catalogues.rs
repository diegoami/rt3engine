//! Worlds made from each installation profile's own catalogue (#453), on the
//! owner's roots. A profile whose variable is unset is left out, saying so.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::carriage::{Carriage, Opening};
use engine::freight::{load, load_with, Freight, Loaded};
use engine::industry::IndustryRules;
use rt3_kit::catalogue::Catalogue;
use rt3_kit::profile::{Installation, Profile, Request, Resolver, Rules};

const VANILLA: Profile = Profile::Vanilla105;
const CORE: Profile = Profile::Community106;
const FULL: Profile = Profile::Community106Full;

/// A profile's installation, or none without its variable.
fn owned(profile: Profile) -> Option<(Installation, Catalogue)> {
    let name = profile.root_variable();
    if std::env::var_os(name).is_none_or(|root| root.is_empty()) {
        eprintln!("{name} unset; skipping the worlds of {profile}");
        return None;
    }
    let request = Request {
        profile: Some(profile),
        ..Request::default()
    };
    let installation = Resolver::default()
        .resolve(&request, |name| std::env::var_os(name))
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    let catalogue = Catalogue::of(&installation).unwrap_or_else(|error| panic!("{error}"));
    Some((installation, catalogue))
}

fn map(installation: &Installation, name: &str) -> PathBuf {
    installation.root().join("maps").join(format!("{name}.gmp"))
}

fn read(map: &Path, catalogue: &Catalogue) -> Loaded {
    load_with(Rules::V105, map, catalogue).unwrap_or_else(|error| panic!("{error}"))
}

/// Loads made and used of a cargo since the run began.
fn flow(loaded: &Loaded, freight: &Freight, cargo: &str) -> (f64, f64) {
    let flow = freight.flow(loaded.cargo(cargo).unwrap_or_else(|| panic!("no {cargo}")));
    (flow.made, flow.used)
}

/// Logs to lumber, which every installation has.
#[test]
fn a_common_chain_runs_on_every_root() {
    let mut worlds = Vec::new();
    for profile in Profile::ALL {
        let Some((installation, catalogue)) = owned(profile) else {
            continue;
        };
        let map = map(&installation, "Germantown");
        let loaded = read(&map, &catalogue);
        assert_eq!(loaded.missing, Vec::<String>::new(), "{profile}");
        // From the root as from the catalogue that was read of it.
        let from_root = load(&map, installation.root()).expect("loads");
        assert_eq!(from_root.map, loaded.map, "{profile}");
        assert_eq!(loaded.map.cargo.len(), catalogue.cargoes.len());

        let freight = loaded.open(1).expect("opens");
        let (made, _) = flow(&loaded, &freight, "Lumber");
        let (_, used) = flow(&loaded, &freight, "Logs");
        // The mill makes a load of lumber from a load of logs.
        assert!(made > 1.0, "{profile}: {made} loads of lumber");
        assert!(
            (made - used).abs() < 1e-6 * made,
            "{profile}: {made} {used}"
        );
        worlds.push((profile, freight));
    }
    let of = |profile| worlds.iter().find(|(one, _)| *one == profile);
    if let (Some((_, vanilla)), Some((_, core))) = (of(VANILLA), of(CORE)) {
        assert_eq!(
            vanilla.state(),
            core.state(),
            "the core patch changes no data"
        );
    }
}

/// A map as the patched game's editor makes one, whose lists have three of
/// the full patch's industries: a shipped one with three names replaced, in
/// the scenario's list and in the towns'. Kept in a temporary folder.
struct Authored(PathBuf);

impl Drop for Authored {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

const REPLACED: [(&str, &str); 3] = [
    ("Iron Mine", "OreMine"),
    ("Coal Mine", "Quarry"),
    ("Tool And Die", "Furnace"),
];

fn authored(shipped: &Path) -> Authored {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let mut bytes = std::fs::read(shipped).expect("a map");
    for (old, new) in REPLACED {
        let old = [old.as_bytes(), &[0]].concat();
        let mut new = new.as_bytes().to_vec();
        new.resize(old.len(), 0);
        let mut found = 0;
        let mut at = 0;
        while let Some(next) = bytes[at..].windows(old.len()).position(|w| w == old) {
            at += next;
            bytes[at..at + old.len()].copy_from_slice(&new);
            found += 1;
        }
        assert!(found > 1, "the scenario and a town have it");
    }
    let next = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = format!("rt3-authored-{}-{next}.gmp", std::process::id());
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, bytes).expect("written");
    Authored(path)
}

/// Ore to ingots and rock to ceramics, of the full patch alone.
#[test]
fn a_chain_of_the_full_patch_runs_on_its_root_and_nowhere_else() {
    for profile in Profile::ALL {
        let Some((installation, catalogue)) = owned(profile) else {
            continue;
        };
        let map = authored(&map(&installation, "Germantown"));
        let loaded = read(&map.0, &catalogue);
        let rules = IndustryRules::read_with(&map.0, &catalogue).expect("rules");
        let from_root = IndustryRules::read(&map.0, installation.root()).expect("rules");
        assert_eq!(rules, from_root, "{profile}");
        if profile != FULL {
            // The names lead nowhere, and it is said.
            assert!(loaded.cargo("~4505Ore").is_none(), "{profile}");
            assert!(rules.get("Furnace").is_none(), "{profile}");
            let told = |name| loaded.missing.iter().any(|one| one.contains(name));
            assert!(REPLACED.iter().all(|(_, new)| told(new)), "{profile}");
            continue;
        }
        assert_eq!(loaded.missing, Vec::<String>::new());
        let furnace = rules.get("furnace").expect("a type");
        assert!(furnace.offered && furnace.can_build);
        assert_eq!(furnace.label, "Furnace", "not the number of its text");
        assert!(rules.get("OreMine").is_some_and(|mine| !mine.can_build));

        let freight = loaded.open(1).expect("opens");
        let of = |cargo: &str| flow(&loaded, &freight, cargo);
        for (raw, made) in [("~4505Ore", "~4488Ingots"), ("~4513Rock", "~4465Ceramics")] {
            let ((mined, used), (made, _)) = (of(raw), of(made));
            assert!(mined > used && made > 1.0, "{raw}: {mined} {used} {made}");
            assert!((made - used).abs() < 1e-6 * made, "{raw}: {made} {used}");
        }
        // Nothing makes these here, so the rules that need them wait.
        assert_eq!(of("~4467Concrete"), (0.0, 0.0));
    }
}

/// A map the original shipped lists none of the added industries, and one it
/// does not list it does not offer (`0x00434ea0`).
#[test]
fn a_shipped_map_offers_no_added_industry() {
    let Some((installation, catalogue)) = owned(FULL) else {
        return;
    };
    let map = map(&installation, "Texas Tea");
    let rules = IndustryRules::read_with(&map, &catalogue).expect("rules");
    let offered = |name: &str| rules.get(name).expect("a type").offered;
    assert!(offered("Iron Mine") && !offered("OreMine") && !offered("Furnace"));
    let loaded = read(&map, &catalogue);
    let ore = loaded.cargo("~4505Ore").expect("a cargo");
    assert!(!loaded.map.cargo[ore].offered);
}

/// The *Mogul* of the full patch, on maps that allow every type of North
/// America and on maps that do not.
#[test]
fn an_added_locomotive_is_there_on_its_root_alone() {
    for profile in Profile::ALL {
        let Some((installation, catalogue)) = owned(profile) else {
            continue;
        };
        let common = catalogue.locomotive("Planet 2-2-0");
        let mogul = catalogue.locomotive("Mogul 2-6-0");
        assert_eq!(mogul.is_some(), profile == FULL, "{profile}");
        let map = map(&installation, "Germantown");
        let opening = Opening::read_with(Rules::V105, &map, &catalogue, 1, true).expect("opens");
        assert_eq!(opening.speeds.len(), catalogue.locomotives.len());
        let carriage = Carriage::new(opening, 90);
        assert_eq!(carriage.cruise("mogull").is_some(), profile == FULL);
        let Some((body, engine)) = mogul else {
            continue;
        };
        assert!(common.is_some());
        assert!(carriage.cruise("mogull") > Some(0.0));
        let allows = |name: &str| {
            let map = installation.root().join("maps").join(format!("{name}.gmp"));
            let bytes = std::fs::read(map).expect("a map");
            let allowed = rt3_kit::locomotives::read(&bytes).expect("a list");
            allowed.allows(&body.display_name, engine.regions())
        };
        assert!(allows("Germantown") && allows("Go West!"));
        assert!(!allows("Ireland") && !allows("British Isles"));
    }
}

/// Every building that stands on a shipped map is the same one with the full
/// patch, though some of its types share a marker with an older type.
#[test]
fn what_stands_on_the_maps_is_the_same_with_the_full_patch() {
    let (Some((home, vanilla)), Some((_, full))) = (owned(VANILLA), owned(FULL)) else {
        return;
    };
    let mut compared = 0;
    for entry in std::fs::read_dir(home.root().join("maps")).expect("maps") {
        let path = entry.expect("a map").path();
        let bytes = std::fs::read(&path).expect("a map");
        if rt3_kit::map::GmpMap::peek_version(&bytes) != Some(9701) {
            continue;
        }
        let standing = |catalogue| {
            let loaded = read(&path, catalogue);
            assert_eq!(loaded.missing, Vec::<String>::new());
            let kinds = &loaded.map.kinds;
            let named = |one: &engine::freight::Placed| {
                (
                    kinds[one.kind].name.clone(),
                    one.x,
                    one.z,
                    one.size,
                    one.town,
                )
            };
            loaded.map.buildings.iter().map(named).collect::<Vec<_>>()
        };
        // What tells types of one marker apart: a label is a type's own name,
        // or a port's or a warehouse's with its slot.
        let placed = rt3_kit::buildings::read(&bytes).expect("buildings");
        for record in &placed.records {
            let label = String::from_utf8_lossy(record.label_bytes().expect("a label"));
            let label = label.split('\0').next().unwrap_or_default();
            let slot = label.trim_end_matches(|c: char| c.is_ascii_digit());
            let mut types = full.buildings.iter();
            let known = types.any(|(_, one)| one.names[0].eq_ignore_ascii_case(label));
            let slot = ["Port", "Warehouse"].contains(&slot);
            assert!(known || slot, "{}: {label}", path.display());
        }
        let buildings = standing(&vanilla);
        assert_eq!(buildings, standing(&full), "{}", path.display());
        compared += buildings.len();
    }
    assert_eq!(compared, 622);
}
