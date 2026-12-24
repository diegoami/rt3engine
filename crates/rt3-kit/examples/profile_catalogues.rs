//! What each installation profile's catalogue holds, where its resources come
//! from and what the maps offer of it, as counts, names and digests
//! (`docs/evidence/profile-catalogues-v1.md`). Reads files, writes standard
//! output only, and names no path of the machine.
//!
//!     cargo run --release -p rt3-kit --example profile_catalogues
//!
//! It needs `RT3_HOME`, `RT3_HOME_106` and `RT3_HOME_106_FULL`: one that is
//! missing is an error, since a part of the table is none.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::Write;
use std::path::Path;
use std::process::ExitCode;

use rt3_kit::catalogue::{Catalogue, MOST_CARGOES};
use rt3_kit::map::GmpMap;
use rt3_kit::pk4::Pk4Archive;
use rt3_kit::profile::{Installation, Profile, Request, Resolver};
use rt3_kit::vehicle::LOCOMOTIVE_KIND;
use rt3_kit::{locomotives, trade};

/// The original's resource folders, in the order it takes them
/// (`0x00624e14`): of loose files the last folder's is used, and of packed
/// ones the first archive's.
const FOLDERS: [&str; 10] = [
    "2D",
    "3D",
    "GrayscaleMaps",
    "Sound",
    "BuildingTypes",
    "CargoTypes",
    "EngineTypes",
    "Other",
    "PopTopExtraContent",
    "UserExtraContent",
];

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for character in text.chars() {
        match character {
            '"' | '\\' => out.extend(['\\', character]),
            ' '..='~' => out.push(character),
            _ => write!(out, "\\u{:04x}", u32::from(character)).unwrap(),
        }
    }
    out.push('"');
    out
}

fn list<'a>(names: impl IntoIterator<Item = &'a String>) -> String {
    let names: Vec<String> = names.into_iter().map(|name| quoted(name)).collect();
    format!("[{}]", names.join(", "))
}

/// Fields of one object, each on a line of its own.
fn object(indent: usize, fields: &[(&str, String)]) -> String {
    if fields.is_empty() {
        return "{}".to_owned();
    }
    let pad = " ".repeat(indent);
    let line = |(name, value): &(&str, String)| format!("{pad}  {}: {value}", quoted(name));
    let lines: Vec<String> = fields.iter().map(line).collect();
    format!("{{\n{}\n{pad}}}", lines.join(",\n"))
}

type Names = BTreeSet<String>;

fn names<T>(records: &[(String, T)], name: impl Fn(&T) -> &str) -> Names {
    records
        .iter()
        .map(|(_, one)| name(one).to_owned())
        .collect()
}

/// The titles of the locomotives one can buy.
fn titles(catalogue: &Catalogue) -> Names {
    let bodies = catalogue.vehicles.iter().map(|(_, car)| car);
    let bodies = bodies.filter(|car| car.flag == LOCOMOTIVE_KIND);
    bodies.map(|car| car.display_name.clone()).collect()
}

/// Loose and packed resources of the root, in the original's order.
fn resources(root: &Path) -> Result<String, Box<dyn Error>> {
    let (mut loose, mut packed) = (BTreeMap::new(), BTreeMap::new());
    let (mut archives, mut extra, mut hidden) = (0, 0, Names::new());
    for folder in FOLDERS {
        // A folder that is not there has none.
        let mut paths = Vec::new();
        if let Ok(entries) = std::fs::read_dir(root.join("Data").join(folder)) {
            for entry in entries {
                paths.push(entry?.path());
            }
        }
        let name = |path: &Path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.to_ascii_lowercase()
        };
        paths.sort_by_key(|path| name(path));
        let (packs, files): (Vec<_>, Vec<_>) =
            (paths.into_iter()).partition(|path| name(path).ends_with(".pk4"));
        loose.extend(files.iter().map(|path| (name(path), folder)));
        for path in packs {
            archives += 1;
            for entry in Pk4Archive::open(&path)?.entries() {
                let name = entry.name.to_ascii_lowercase();
                let is_extra = folder.ends_with("ExtraContent");
                extra += usize::from(is_extra);
                match packed.get(&name) {
                    // An earlier archive has it, so this one is never seen.
                    Some(first) if *first != folder && is_extra => {
                        hidden.insert(name);
                    }
                    Some(_) => {}
                    None => {
                        packed.insert(name, folder);
                    }
                }
            }
        }
    }
    let over: Names = (loose.iter())
        .filter(|(name, folder)| folder.ends_with("ExtraContent") && packed.contains_key(*name))
        .map(|(name, _)| name.clone())
        .collect();
    let typed = [".cty", ".bca", ".bty", ".lco", ".car", ".cgo", ".cct"];
    let in_archives = packed
        .keys()
        .filter(|name| typed.iter().any(|e| name.ends_with(e)));
    Ok(object(
        4,
        &[
            ("archives", archives.to_string()),
            ("extra_entries", extra.to_string()),
            ("extra_entries_an_earlier_archive_has", list(&hidden)),
            ("extra_files_over_a_packed_one", list(&over)),
            ("typed_records_in_archives", in_archives.count().to_string()),
        ],
    ))
}

/// How many industries and locomotives each map of version 9701 offers.
fn maps(root: &Path, catalogue: &Catalogue) -> Result<String, Box<dyn Error>> {
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(root.join("maps"))? {
        let path = entry?.path();
        let bytes = std::fs::read(&path)?;
        if GmpMap::peek_version(&bytes) != Some(9701) {
            continue;
        }
        let trade = trade::read(&bytes).ok_or("a map without its trade")?;
        let allowed = locomotives::read(&bytes).ok_or("a map without its locomotives")?;
        let industries = (catalogue.industries.iter())
            .filter(|(_, one)| trade.has_industry(&one.name))
            .count();
        let titles = titles(catalogue);
        let engines = (titles.iter())
            .filter_map(|title| catalogue.locomotive(title))
            .filter(|(body, engine)| allowed.allows(&body.display_name, engine.regions()))
            .count();
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        found.insert(name.into_owned(), format!("[{industries}, {engines}]"));
    }
    let rows: Vec<(&str, String)> = (found.iter())
        .map(|(name, counts)| (name.as_str(), counts.clone()))
        .collect();
    Ok(object(4, &rows))
}

fn profile(installation: &Installation, catalogue: &Catalogue) -> Result<String, Box<dyn Error>> {
    let rules = || catalogue.industries.iter().flat_map(|(_, one)| &one.rules);
    let mut markers: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, building) in &catalogue.buildings {
        *markers.entry(building.marker_name()).or_default() += 1;
    }
    markers.retain(|_, types| *types > 1);
    let shared: Vec<(&str, String)> = (markers.iter())
        .map(|(name, types)| (*name, types.to_string()))
        .collect();
    let faults: Names = catalogue.faults().iter().map(ToString::to_string).collect();
    Ok(object(
        2,
        &[
            ("identity", quoted(&installation.identity().to_string())),
            ("cargoes", catalogue.cargoes.len().to_string()),
            ("room_for_cargoes", MOST_CARGOES.to_string()),
            ("industries", catalogue.industries.len().to_string()),
            ("building_types", catalogue.buildings.len().to_string()),
            ("rules", rules().count().to_string()),
            (
                "hidden_rules",
                rules().filter(|rule| rule.hidden).count().to_string(),
            ),
            ("locomotives", catalogue.locomotives.len().to_string()),
            ("vehicles", catalogue.vehicles.len().to_string()),
            ("types_by_shared_marker", object(4, &shared)),
            ("faults", list(&faults)),
            ("resources", resources(installation.root())?),
            (
                "industries_and_locomotives_offered_by_map",
                maps(installation.root(), catalogue)?,
            ),
        ],
    ))
}

/// What the second has that the first has not, and the other way round.
fn change(from: &Names, to: &Names) -> String {
    let (gone, new) = (from.difference(to), to.difference(from));
    format!("{{\"added\": {}, \"removed\": {}}}", list(new), list(gone))
}

fn run() -> Result<String, Box<dyn Error>> {
    let mut read = Vec::new();
    for profile in Profile::ALL {
        let request = Request {
            profile: Some(profile),
            ..Request::default()
        };
        let installation = Resolver::default().resolve(&request, |name| std::env::var_os(name))?;
        let catalogue = Catalogue::of(&installation)?;
        read.push((installation, catalogue));
    }
    let mut fields = Vec::new();
    for (installation, catalogue) in &read {
        fields.push((
            installation.profile().id(),
            profile(installation, catalogue)?,
        ));
    }
    let (minimal, full) = (&read[1].1, &read[2].1);
    let altered: Names = (minimal.industries.iter())
        .filter(|(_, one)| full.industry(&one.name).is_some_and(|other| other != one))
        .map(|(_, one)| one.name.clone())
        .collect();
    let of = |catalogue: &Catalogue| {
        [
            names(&catalogue.cargoes, |one| &one.name),
            names(&catalogue.industries, |one| &one.name),
            titles(catalogue),
        ]
    };
    let ([a, b, c], [d, e, f]) = (of(minimal), of(full));
    fields.push((
        "community-106 to community-106-full",
        object(
            2,
            &[
                ("cargoes", change(&a, &d)),
                ("industries", change(&b, &e)),
                ("industries_changed", list(&altered)),
                ("locomotive_titles", change(&c, &f)),
            ],
        ),
    ));
    fields.push((
        "vanilla-105 equals community-106",
        (read[0].1 == read[1].1).to_string(),
    ));
    Ok(object(0, &fields))
}

fn main() -> ExitCode {
    match run() {
        Ok(table) => {
            println!("{table}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("profile_catalogues: {error}");
            ExitCode::FAILURE
        }
    }
}
