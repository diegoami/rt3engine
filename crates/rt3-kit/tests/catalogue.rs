//! The catalogue of an installation (#453) on made-up installations, and on
//! the owner's three where their variables are set. No game file is needed.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rt3_kit::catalogue::{Catalogue, Fault, Refused, MOST_CARGOES};
use rt3_kit::profile::{Digest, Installation, Profile, Records, Request, Resolver, Rules};
use rt3_kit::typed::{numbered_name, plain_name};

const VANILLA: Profile = Profile::Vanilla105;
const CORE: Profile = Profile::Community106;
const FULL: Profile = Profile::Community106Full;

fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
    bytes[at..at + value.len()].copy_from_slice(value);
}

fn cargo(name: &str, car: &str) -> Vec<u8> {
    let mut d = vec![0; 62];
    put(&mut d, 0, &1002i32.to_le_bytes());
    put(&mut d, 4, name.as_bytes());
    put(&mut d, 24, &30_000f32.to_le_bytes());
    put(&mut d, 33, &1800u32.to_le_bytes());
    put(&mut d, 37, car.as_bytes());
    d
}

/// A works that makes the first cargo from the second.
fn works(name: &str, makes: &str, takes: &str) -> Vec<u8> {
    let mut d = vec![0; 55 + 188 + 169];
    put(&mut d, 0, &1010i32.to_le_bytes());
    put(&mut d, 4, name.as_bytes());
    d[0x32] = 2;
    put(&mut d, 0x33, &1u32.to_le_bytes());
    put(&mut d, 55 + 4, &1f32.to_le_bytes());
    put(&mut d, 55 + 8, makes.as_bytes());
    put(&mut d, 55 + 0x20, &[8, 7, 15, 39]); // 1800 to 9999
    put(&mut d, 55 + 0x2c, &1i32.to_le_bytes());
    put(&mut d, 55 + 0x30, takes.as_bytes());
    put(&mut d, 55 + 0x30 + 24, &1f32.to_le_bytes());
    d
}

fn building(name: &str, behaviour: &str) -> Vec<u8> {
    let mut d = vec![0; 0xCF + 2 + 8 + 60 + 30 + 50];
    put(&mut d, 0, &1004i32.to_le_bytes());
    for (at, name) in [name, behaviour, name].iter().enumerate() {
        put(&mut d, 4 + 30 * at, name.as_bytes());
    }
    put(&mut d, 0xB8, &[1, 1, 2]);
    d
}

fn descriptor(name: &str) -> Vec<u8> {
    let mut d = vec![0; 91];
    put(&mut d, 0, &2005i32.to_le_bytes());
    put(&mut d, 4, name.as_bytes());
    d
}

fn body(title: &str, descriptor: &str) -> Vec<u8> {
    let mut d = vec![0; 272];
    put(&mut d, 0, &1002i32.to_le_bytes());
    put(&mut d, 4, &2u32.to_le_bytes());
    put(&mut d, 12, title.as_bytes());
    put(&mut d, 72, descriptor.as_bytes());
    d
}

fn hold(kind: &str) -> Vec<u8> {
    let mut d = vec![0; 25];
    put(&mut d, 4, kind.as_bytes());
    d
}

fn write(root: &Path, file: &str, bytes: &[u8]) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

/// The files of a made-up installation: a mill, a locomotive, and with the
/// full patch a second chain and a second locomotive.
fn files(profile: Profile) -> Vec<(&'static str, Vec<u8>)> {
    let mut files = vec![
        ("maps/M.gmp", b"map".to_vec()),
        ("Data/CargoTypes/Grain.cty", cargo("Grain", "Hopper")),
        ("Data/CargoTypes/Flour.cty", cargo("Flour", "Box")),
        (
            "Data/BuildingTypes/Mill.bca",
            works("Mill", "Flour", "Grain"),
        ),
        ("Data/BuildingTypes/Mill.bty", building("Mill", "Mill")),
        ("Data/EngineTypes/Old Loco.lco", descriptor("OldL")),
        (
            "Data/EngineTypes/Old Loco.car",
            body("Old 4-4-0", "Old Loco"),
        ),
        ("Data/EngineTypes/BoxA.cgo", hold("Box")),
        ("Data/EngineTypes/HopperA.cgo", hold("Hopper")),
    ];
    if profile != VANILLA {
        files.push(("Data/PopTopExtraContent/Dialog.win", b"dialog".to_vec()));
    }
    if profile == FULL {
        files.extend([
            ("Data/CargoTypes/~4505Ore.cty", cargo("~4505Ore", "Hopper")),
            (
                "Data/CargoTypes/~4488Ingots.cty",
                cargo("~4488Ingots", "Box"),
            ),
            (
                "Data/BuildingTypes/Furnace.bca",
                works("Furnace", "~4488Ingots", "~4505Ore"),
            ),
            (
                "Data/BuildingTypes/Furnace.bty",
                building("Furnace", "Furnace"),
            ),
            ("Data/EngineTypes/new.lco", descriptor("NewL")),
            ("Data/EngineTypes/new.car", body("New 2-6-0", "New")),
        ]);
    }
    files
}

struct Lab {
    dir: PathBuf,
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Lab {
    fn new() -> Lab {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("rt3-catalogue-{}-{next}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&dir);
        Lab { dir }
    }

    fn install(&self, name: &str, profile: Profile) -> PathBuf {
        let root = self.dir.join(name);
        for (file, bytes) in files(profile) {
            write(&root, file, &bytes);
        }
        root
    }

    /// One whose records are the three made-up installations.
    fn resolver(&self) -> Resolver {
        let roots = Profile::ALL.map(|one| self.install(one.id(), one));
        recorded(&roots)
    }

    /// The installation at `root`, recorded as `profile`'s own content.
    fn resolve(&self, profile: Profile, root: &Path) -> Installation {
        let others = Profile::ALL.map(|one| {
            if one == profile {
                root.to_path_buf()
            } else {
                self.install(&format!("record-{}", one.id()), one)
            }
        });
        at(&recorded(&others), profile, root)
    }
}

/// Records of three folders, whose executables nobody asks for.
fn recorded([a, b, c]: &[PathBuf; 3]) -> Resolver {
    let none = [
        (Rules::V105, Digest::of(b"5")),
        (Rules::Community106, Digest::of(b"6")),
    ];
    Resolver::new(Records::read([a, b, c], none).unwrap())
}

fn at(resolver: &Resolver, profile: Profile, root: &Path) -> Installation {
    let request = Request {
        profile: Some(profile),
        path: Some(root.to_path_buf()),
        remembered: None,
    };
    let found = resolver.resolve(&request, |_| None);
    found.unwrap_or_else(|refusal| panic!("{refusal}"))
}

#[test]
fn a_record_is_found_by_its_name_whatever_its_place() {
    let lab = Lab::new();
    let core = Catalogue::read(&lab.install("core", CORE)).unwrap();
    let full = Catalogue::read(&lab.install("full", FULL)).unwrap();
    assert_eq!((core.faults(), full.faults()), (vec![], vec![]));
    let place = |catalogue: &Catalogue, name: &str| {
        let mut files = catalogue.industries.iter();
        files.position(|(_, one)| one.name == name)
    };
    // The added works comes first; the mill is the same mill.
    assert_eq!(
        (place(&core, "Mill"), place(&full, "Mill")),
        (Some(0), Some(1))
    );
    assert_eq!(core.industry("mill"), full.industry("MILL"));
    assert!(core.industry("Mill").is_some());
    // The files of the locomotive differ in the letters' case from its name.
    let (new, engine) = full.locomotive("new 2-6-0").expect("the new one");
    assert_eq!(
        (new.lco_name.as_str(), engine.name.as_str()),
        ("New", "NewL")
    );
    // Nothing of the one is in the other.
    assert!(core.locomotive("New 2-6-0").is_none());
    assert!(core.cargo("~4505Ore").is_none() && core.industry("Furnace").is_none());

    // The same files written in another order are the same catalogue.
    let back = lab.dir.join("back");
    for (file, bytes) in files(FULL).iter().rev() {
        write(&back, file, bytes);
    }
    assert_eq!(Catalogue::read(&back).unwrap(), full);

    // Files renamed so that the order turns round: the places change, and what
    // a name leads to does not.
    fs::rename(
        back.join("Data/CargoTypes/Flour.cty"),
        back.join("Data/CargoTypes/zz.cty"),
    )
    .unwrap();
    let turned = Catalogue::read(&back).unwrap();
    assert_ne!(turned.cargoes, full.cargoes);
    assert_eq!(turned.cargoes.last().unwrap().1.name, "~4505Ore");
    assert_eq!(turned.cargo("Flour"), full.cargo("Flour"));
    assert_eq!(turned.faults(), []);

    // Letters of either case are alike in the order, as the original has it.
    fs::rename(
        back.join("Data/CargoTypes/zz.cty"),
        back.join("Data/CargoTypes/flour.cty"),
    )
    .unwrap();
    let small = Catalogue::read(&back).unwrap();
    assert_eq!(small.cargoes[0].1.name, "Flour");
}

#[test]
fn what_does_not_fit_is_named_and_a_community_profile_refused() {
    let lab = Lab::new();
    let of = |name: &str, change: &dyn Fn(&Path)| {
        let root = lab.install(name, FULL);
        change(&root);
        root
    };
    let text = str::to_owned;
    let gone = |root: &Path, file: &str| fs::remove_file(root.join(file)).unwrap();
    let cases: Vec<(PathBuf, Vec<Fault>)> = vec![
        (
            of("cargo", &|root| gone(root, "Data/CargoTypes/~4505Ore.cty")),
            vec![Fault::NoCargo {
                file: text("Furnace.bca"),
                cargo: text("~4505Ore"),
            }],
        ),
        (
            of("behaviour", &|root| {
                gone(root, "Data/BuildingTypes/Furnace.bca")
            }),
            vec![Fault::NoBehaviour {
                file: text("Furnace.bty"),
                behaviour: text("Furnace"),
            }],
        ),
        (
            of("car", &|root| gone(root, "Data/EngineTypes/HopperA.cgo")),
            vec![
                Fault::NoCar {
                    file: text("Grain.cty"),
                    kind: text("HOPPER"),
                },
                Fault::NoCar {
                    file: text("~4505Ore.cty"),
                    kind: text("HOPPER"),
                },
            ],
        ),
        (
            of("descriptor", &|root| gone(root, "Data/EngineTypes/new.lco")),
            vec![Fault::NoDescriptor {
                file: text("new.car"),
                descriptor: text("New"),
            }],
        ),
        (
            of("body", &|root| gone(root, "Data/EngineTypes/new.car")),
            vec![Fault::NoBody {
                file: text("new.lco"),
            }],
        ),
        (
            of("twice", &|root| {
                write(root, "Data/CargoTypes/Meal.cty", &cargo("FLOUR", "Box"));
            }),
            vec![Fault::SameName {
                name: text("FLOUR"),
                files: [text("Flour.cty"), text("Meal.cty")],
            }],
        ),
    ];
    for (root, faults) in cases {
        assert_eq!(Catalogue::read(&root).unwrap().faults(), faults);
        let refused = Catalogue::of(&lab.resolve(FULL, &root)).expect_err("refused");
        let message = refused.to_string();
        let shown = lab.dir.to_string_lossy();
        assert!(!message.contains(&*shown), "no path: {message}");
        for fault in &faults {
            assert!(message.contains(&fault.to_string()), "{message}");
        }
        let Refused::Broken {
            profile,
            faults: of,
        } = refused
        else {
            panic!("{refused:?}");
        };
        assert_eq!((profile, of), (FULL, faults));
    }
}

#[test]
fn an_edited_vanilla_installation_goes_on_working() {
    let lab = Lab::new();
    let resolver = lab.resolver();
    let root = lab.install("edited", VANILLA);
    write(
        &root,
        "Data/BuildingTypes/Mine.bca",
        &works("Mine", "Flour", "Nothing"),
    );
    let edited = at(&resolver, VANILLA, &root);
    assert!(!edited.altered().is_empty());
    let catalogue = Catalogue::of(&edited).expect("tolerated");
    assert_eq!(catalogue.faults().len(), 1, "and told");

    // As many cargoes as a map has room for, and one more.
    for number in 2..=MOST_CARGOES {
        let (name, room) = (format!("C{number}"), number < MOST_CARGOES);
        let file = format!("Data/CargoTypes/{name}.cty");
        write(&root, &file, &cargo(&name, "Box"));
        if number + 2 >= MOST_CARGOES {
            let read = Catalogue::of(&at(&resolver, VANILLA, &root));
            assert_eq!(read.is_ok(), room, "{} cargoes", number + 1);
        }
    }
    let refused = Catalogue::of(&at(&resolver, VANILLA, &root)).expect_err("too many");
    assert!(refused.to_string().contains("53 cargoes"), "{refused}");
}

#[test]
fn a_file_that_does_not_read_and_a_missing_family_are_refused() {
    let lab = Lab::new();
    let root = lab.install("cut", VANILLA);
    write(&root, "Data/CargoTypes/Flour.cty", b"cut");
    let refused = Catalogue::read(&root).expect_err("refused").to_string();
    assert_eq!(refused, "Flour.cty: expected 62 bytes, found 3");
    let root = lab.install("bare", VANILLA);
    fs::remove_file(root.join("Data/EngineTypes/Old Loco.lco")).unwrap();
    let refused = Catalogue::read(&root).expect_err("refused").to_string();
    assert_eq!(refused, "no records: Data/EngineTypes/*.lco");
}

#[test]
fn equal_content_is_an_equal_catalogue_and_an_edit_is_another() {
    let lab = Lab::new();
    let resolver = lab.resolver();
    let root = |profile: Profile| lab.dir.join(profile.id());
    let get = |profile, root: &Path| {
        let installation = at(&resolver, profile, root);
        (
            installation.identity(),
            Catalogue::of(&installation).unwrap(),
        )
    };
    let [vanilla, core, full] = Profile::ALL.map(|profile| get(profile, &root(profile)));
    assert_eq!(
        vanilla.1, core.1,
        "the core patch leaves the typed data alone"
    );
    assert_ne!(vanilla.0, core.0);
    assert_ne!(core.1, full.1);
    assert_eq!(full, get(FULL, &lab.install("copy", FULL)));

    let edited = root(VANILLA);
    write(&edited, "Data/CargoTypes/Rye.cty", &cargo("Rye", "Hopper"));
    let edited = get(VANILLA, &edited);
    assert!(edited.0 != vanilla.0 && edited.1.cargo("Rye").is_some());
}

#[test]
fn a_numbered_name_shows_its_words() {
    assert_eq!(numbered_name("~4467Concrete"), Some((4467, "Concrete")));
    assert_eq!(plain_name("~4437Ore Mine"), "Ore Mine");
    for other in ["Steel", "~Steel", "~44", "~4467", "~44a7Steel", "~446é", ""] {
        assert_eq!((numbered_name(other), plain_name(other)), (None, other));
    }
}

/// The owner's roots, each under its own variable; a profile without one is
/// left out, saying so.
fn owned() -> Vec<(Profile, Catalogue)> {
    let mut found = Vec::new();
    for profile in Profile::ALL {
        let name = profile.root_variable();
        if std::env::var_os(name).is_none_or(|root| root.is_empty()) {
            eprintln!("{name} unset; skipping the catalogue of {profile}");
            continue;
        }
        let request = Request {
            profile: Some(profile),
            ..Request::default()
        };
        let installation = Resolver::default()
            .resolve(&request, |name| std::env::var_os(name))
            .unwrap_or_else(|refusal| panic!("{refusal}"));
        let catalogue = Catalogue::of(&installation);
        found.push((profile, catalogue.unwrap_or_else(|error| panic!("{error}"))));
    }
    found
}

#[test]
fn the_owners_installations_fit_together() {
    let owned = owned();
    for (profile, catalogue) in &owned {
        assert_eq!(catalogue.faults(), [], "{profile}");
        let counts = [
            catalogue.cargoes.len(),
            catalogue.buildings.len(),
            catalogue.industries.len(),
            catalogue.locomotives.len(),
            catalogue.vehicles.len(),
        ];
        let rules = || catalogue.industries.iter().flat_map(|(_, one)| &one.rules);
        let hidden = rules().filter(|rule| rule.hidden).count();
        // What only the full patch has, and nothing else may show.
        let added = catalogue.cargo("~4505Ore").is_some();
        let furnace = catalogue.industry("Furnace").is_some();
        let mogul = catalogue.locomotive("Mogul 2-6-0").is_some();
        let expected = match *profile {
            FULL => ([51, 200, 77, 85, 178], 159, 25, true),
            _ => ([41, 190, 67, 66, 145], 99, 0, false),
        };
        let full = expected.3;
        assert_eq!(
            (counts, rules().count(), hidden),
            (expected.0, expected.1, expected.2)
        );
        assert_eq!([added, furnace, mogul], [full; 3], "{profile}");
        // A hidden rule only uses something up, and stops at no upgrade.
        for rule in rules().filter(|rule| rule.hidden) {
            assert!(rule.output.is_none() && rule.applies(1900, true));
            assert_eq!(plain_name(&rule.inputs[0].cargo), "Machinery");
        }
        // The numbers a map knows its 41 cargoes by hold in all three.
        let first = |at: usize| catalogue.cargoes[at].1.name.as_str();
        assert_eq!((first(0), first(40)), ("Alcohol", "Wool"));
    }
    let of = |profile| owned.iter().find(|(one, _)| *one == profile);
    if let (Some((_, vanilla)), Some((_, core))) = (of(VANILLA), of(CORE)) {
        assert_eq!(vanilla, core);
    }
}
