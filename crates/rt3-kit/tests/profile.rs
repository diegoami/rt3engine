//! The installation resolver (#452) on made-up installations, and on the
//! owner's three where their variables are set. No game file is needed.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use rt3_kit::profile::{
    Digest, Executable, Installation, Part, Problem, Profile, Records, Refusal, Request, Resolver,
    RootSource, Rules,
};

const VANILLA: Profile = Profile::Vanilla105;
const CORE: Profile = Profile::Community106;
const FULL: Profile = Profile::Community106Full;

const EXE_105: &[u8] = b"an executable";
const EXE_106: &[u8] = b"an Executable";

/// Three installations in miniature, shaped as the real ones: the core patch
/// changes the executable and adds extra files; the full one also changes a
/// recipe, adds a cargo and replaces a locomotive.
struct Lab {
    dir: PathBuf,
    resolver: Resolver,
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn write(root: &Path, file: &str, bytes: &[u8]) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn install(root: &Path, profile: Profile) {
    write(root, "maps/M.gmp", b"map");
    write(root, "Data/CargoTypes/Coal.cty", b"coal");
    write(root, "Data/BuildingTypes/Mill.bca", b"grain to flour");
    write(root, "Data/BuildingTypes/Mill.bty", b"mill");
    write(root, "Data/EngineTypes/Old.car", b"old");
    if profile == VANILLA {
        write(root, "RT3.exe", EXE_105);
    } else {
        write(root, "RT3.exe", EXE_106);
        write(root, "RT3.exe.105", EXE_105);
        write(root, "Data/PopTopExtraContent/Dialog.win", b"dialog");
    }
    if profile == FULL {
        write(root, "Data/CargoTypes/~1Ore.cty", b"ore");
        write(root, "Data/BuildingTypes/Mill.bca", b"grain and ore");
        write(root, "Data/EngineTypes/New.lco", b"new");
        fs::remove_file(root.join("Data/EngineTypes/Old.car")).unwrap();
        write(root, "Data/PopTopExtraContent/Loco.PK4", b"pack");
    } else {
        write(root, "Data/EngineTypes/Old.lco", b"old loco");
    }
}

impl Lab {
    fn new() -> Lab {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("rt3-profile-{}-{next}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        // Names that say nothing of what is inside.
        let roots = Profile::ALL.map(|profile| dir.join(["a", "b", "c"][profile as usize]));
        for (root, profile) in roots.iter().zip(Profile::ALL) {
            install(root, profile);
        }
        let [a, b, c] = &roots;
        let executables = [
            (Rules::V105, Digest::of(EXE_105)),
            (Rules::Community106, Digest::of(EXE_106)),
        ];
        let records = Records::read([a, b, c], executables).unwrap();
        let resolver = Resolver::new(records);
        Lab { dir, resolver }
    }

    fn root(&self, profile: Profile) -> PathBuf {
        self.dir.join(["a", "b", "c"][profile as usize])
    }

    /// A new installation to change.
    fn copy(&self, name: &str, profile: Profile) -> PathBuf {
        let root = self.dir.join(name);
        install(&root, profile);
        root
    }

    fn at(&self, profile: Profile, root: &Path) -> Result<Installation, Refusal> {
        let request = Request {
            profile: Some(profile),
            path: Some(root.to_path_buf()),
            remembered: None,
        };
        self.resolver.resolve(&request, |_| None)
    }

    fn problem(&self, profile: Profile, root: &Path) -> Problem {
        self.at(profile, root).expect_err("refused").problem
    }

    /// A run in an environment of the profiles' variables.
    fn run(
        &self,
        profile: Option<Profile>,
        set: &[(&str, &Path)],
    ) -> Result<Installation, Refusal> {
        let set: BTreeMap<&str, OsString> = set
            .iter()
            .map(|(name, path)| (*name, (*path).into()))
            .collect();
        let request = Request {
            profile,
            ..Request::default()
        };
        self.resolver
            .resolve(&request, |name| set.get(name).cloned())
    }
}

/// Every file under a folder with its bytes.
fn tree(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let bytes = fs::read(&path).unwrap();
                found.insert(path, bytes);
            }
        }
    }
    found
}

#[test]
fn the_names_are_exact_and_vanilla_is_the_default() {
    assert_eq!(Profile::default(), VANILLA);
    for profile in Profile::ALL {
        assert_eq!(profile.id().parse(), Ok(profile));
    }
    assert_eq!(
        Profile::ALL.map(Profile::id),
        ["vanilla-105", "community-106", "community-106-full"]
    );
    for wrong in [
        "",
        "Vanilla-105",
        "106",
        "community",
        "community-106 ",
        "openrt3",
    ] {
        let error = wrong.parse::<Profile>().unwrap_err().to_string();
        for profile in Profile::ALL {
            assert!(error.contains(profile.id()), "{error}");
        }
    }
    assert_eq!(CORE.rules(), FULL.rules());
    assert_ne!(CORE.rules(), VANILLA.rules());
}

#[test]
fn with_only_vanilla_installed_nothing_need_be_said() {
    let lab = Lab::new();
    let root = lab.root(VANILLA);
    let implicit = lab.run(None, &[("RT3_HOME", &root)]).unwrap();
    let explicit = lab.run(Some(VANILLA), &[("RT3_HOME", &root)]).unwrap();
    assert_eq!(implicit, explicit);
    assert_eq!(implicit.profile(), VANILLA);
    assert_eq!(implicit.root(), root);
    assert_eq!(implicit.source(), RootSource::Variable("RT3_HOME"));
    assert!(implicit.altered().is_empty());
    // A community profile is not made out of it.
    for profile in [CORE, FULL] {
        let refusal = lab.run(Some(profile), &[("RT3_HOME", &root)]).unwrap_err();
        assert_eq!(
            refusal.problem,
            Problem::NoRoot {
                research_only: false
            }
        );
        assert!(refusal.to_string().contains(profile.root_variable()));
    }
}

#[test]
fn with_all_three_installed_only_the_request_chooses() {
    let lab = Lab::new();
    let roots = Profile::ALL.map(|profile| lab.root(profile));
    let set: Vec<(&str, &Path)> = (Profile::ALL.iter())
        .map(|profile| (profile.root_variable(), roots[*profile as usize].as_path()))
        .collect();
    assert_eq!(lab.run(None, &set).unwrap().profile(), VANILLA);
    for profile in Profile::ALL {
        let found = lab.run(Some(profile), &set).unwrap();
        assert_eq!(
            (found.profile(), found.root()),
            (profile, lab.root(profile).as_path())
        );
    }
    // The other installations alone select nothing.
    let refusal = lab.run(None, &set[1..]).unwrap_err();
    assert_eq!(refusal.profile, VANILLA);
    assert_eq!(
        refusal.problem,
        Problem::NoRoot {
            research_only: false
        }
    );
}

#[test]
fn the_first_root_named_is_final() {
    let lab = Lab::new();
    let vanilla = lab.root(VANILLA);
    let resolve = |path: Option<&Path>, home: Option<&Path>, remembered: Option<&Path>| {
        let request = Request {
            profile: None,
            path: path.map(Path::to_path_buf),
            remembered: remembered.map(Path::to_path_buf),
        };
        let home = home.map(OsString::from);
        (lab.resolver).resolve(&request, |name| home.clone().filter(|_| name == "RT3_HOME"))
    };
    let nowhere = lab.dir.join("nowhere");
    let empty = Path::new("");
    let source = |found: Result<Installation, Refusal>| found.unwrap().source();
    assert_eq!(
        source(resolve(Some(&vanilla), Some(&nowhere), None)),
        RootSource::Path
    );
    let home = RootSource::Variable("RT3_HOME");
    assert_eq!(source(resolve(None, Some(&vanilla), Some(&nowhere))), home);
    assert_eq!(
        source(resolve(None, None, Some(&vanilla))),
        RootSource::Remembered
    );
    // An empty variable is none; a wrong one is an error, not a step down.
    assert_eq!(
        source(resolve(None, Some(empty), Some(&vanilla))),
        RootSource::Remembered
    );
    let refusal = resolve(Some(&nowhere), Some(&vanilla), Some(&vanilla)).unwrap_err();
    assert_eq!(
        (refusal.source, refusal.problem),
        (Some(RootSource::Path), Problem::NotAFolder)
    );
    let refusal = resolve(None, Some(&nowhere), Some(&vanilla)).unwrap_err();
    assert_eq!(
        (refusal.source, refusal.problem),
        (Some(home), Problem::NotAFolder)
    );
}

#[test]
fn the_research_variable_is_named_but_not_read() {
    let lab = Lab::new();
    let refusal = lab
        .run(None, &[("RT3_HOME_105", &lab.root(VANILLA))])
        .unwrap_err();
    assert_eq!(
        refusal.problem,
        Problem::NoRoot {
            research_only: true
        }
    );
    assert!(refusal.to_string().contains("set RT3_HOME"), "{refusal}");
    let refusal = lab
        .run(Some(CORE), &[("RT3_HOME_105", &lab.root(CORE))])
        .unwrap_err();
    assert_eq!(
        refusal.problem,
        Problem::NoRoot {
            research_only: false
        }
    );
}

#[test]
fn a_root_of_another_profile_is_refused_by_its_content() {
    let lab = Lab::new();
    for selected in Profile::ALL {
        for held in Profile::ALL {
            let result = lab.at(selected, &lab.root(held));
            if selected == held {
                assert_eq!(result.unwrap().profile(), selected);
                continue;
            }
            let refusal = result.unwrap_err();
            assert_eq!(refusal.problem, Problem::OtherProfile { found: held });
            let text = refusal.to_string();
            assert!(text.contains("root from --path"), "{text}");
            assert!(
                text.contains(&format!("Choose {held} for this run")),
                "{text}"
            );
        }
    }
}

#[test]
fn a_moved_copy_is_the_same_content_and_the_user_s_files_are_none_of_it() {
    let lab = Lab::new();
    for profile in Profile::ALL {
        let here = lab.at(profile, &lab.root(profile)).unwrap();
        let name = format!("vanilla-105 of {profile}");
        let moved = lab.copy(&name, profile);
        for (file, bytes) in [
            ("Saved Games/a.gms", "a save"),
            ("rt3.log", "a log"),
            ("maps/Mine.gmp", "another map"),
            ("Data/Configuration/engine.cfg", "a setting"),
            ("Data/Language/RT3.lng", "Kohle"),
            ("Data/CargoTypes/Thumbs.db", "the system's"),
            ("rt3ctl.exe", "ours"),
        ] {
            write(&moved, file, bytes.as_bytes());
        }
        let old = std::time::SystemTime::UNIX_EPOCH;
        let coal = moved.join("Data/CargoTypes/Coal.cty");
        let coal = fs::File::options().write(true).open(coal).unwrap();
        coal.set_modified(old).unwrap();
        let there = lab.at(profile, &moved).unwrap();
        assert_eq!(here.identity(), there.identity());
        assert_ne!(here.root(), there.root());
        // What may be written down names no folder.
        let text = there.identity().to_string();
        assert!(!text.contains(moved.to_str().unwrap()), "{text}");
    }
}

#[test]
fn a_changed_recipe_or_locomotive_is_another_content() {
    let lab = Lab::new();
    let mut seen = vec![lab.at(VANILLA, &lab.root(VANILLA)).unwrap().identity()];
    type Change = fn(&Path);
    let cases: [(&str, Part, Change); 6] = [
        ("recipe", Part::Buildings, |root| {
            write(root, "Data/BuildingTypes/Mill.bca", b"grain to beer!")
        }),
        ("locomotive", Part::Vehicles, |root| {
            write(root, "Data/EngineTypes/Old.lco", b"new loco")
        }),
        ("added", Part::Cargo, |root| {
            write(root, "Data/CargoTypes/Salt.CTY", b"salt")
        }),
        ("removed", Part::Buildings, |root| {
            fs::remove_file(root.join("Data/BuildingTypes/Mill.bty")).unwrap()
        }),
        ("renamed", Part::Cargo, |root| {
            let dir = root.join("Data/CargoTypes");
            fs::rename(dir.join("Coal.cty"), dir.join("Turf.cty")).unwrap()
        }),
        ("extra", Part::Extra, |root| {
            write(root, "Data/PopTopExtraContent/Mine.pk4", b"mine")
        }),
    ];
    for (name, part, change) in cases {
        let root = lab.copy(name, VANILLA);
        change(&root);
        // An edited 1.05 goes on working, and says that it is edited.
        let found = lab.at(VANILLA, &root).unwrap();
        assert_eq!(found.altered(), [part], "{name}");
        assert!(!seen.contains(&found.identity()), "{name}");
        seen.push(found.identity());
    }
}

#[test]
fn a_community_root_must_be_as_recorded() {
    let lab = Lab::new();
    let root = lab.copy("edited", FULL);
    write(&root, "Data/EngineTypes/New.lco", b"faster");
    let parts = vec![Part::Vehicles];
    let executable = false;
    assert_eq!(
        lab.problem(FULL, &root),
        Problem::Unrecorded { parts, executable }
    );
    let text = lab.at(FULL, &root).unwrap_err().to_string();
    assert!(
        text.contains("Data/EngineTypes") && text.contains("community-106-full"),
        "{text}"
    );

    let root = lab.copy("other-build", CORE);
    write(&root, "RT3.exe", b"another build");
    let parts = vec![];
    let executable = true;
    assert_eq!(
        lab.problem(CORE, &root),
        Problem::Unrecorded { parts, executable }
    );
}

#[test]
fn a_partial_or_mixed_root_is_named_part_by_part() {
    let lab = Lab::new();
    // The full patch without its locomotives.
    let root = lab.copy("partial", FULL);
    let engines = root.join("Data/EngineTypes");
    fs::remove_dir_all(&engines).unwrap();
    write(&root, "Data/EngineTypes/Old.car", b"old");
    write(&root, "Data/EngineTypes/Old.lco", b"old loco");
    let Problem::Mixed {
        foreign,
        unrecorded,
        executable,
    } = lab.problem(FULL, &root)
    else {
        panic!("mixed");
    };
    assert_eq!(foreign, [(Part::Vehicles, vec![VANILLA, CORE])]);
    assert_eq!((unrecorded, executable), (vec![], None));
    let text = lab.at(FULL, &root).unwrap_err().to_string();
    let words = "Data/EngineTypes is that of vanilla-105 and community-106";
    assert!(text.contains(words), "{text}");
    // It is no minimal installation and no vanilla one either.
    assert!(matches!(lab.problem(CORE, &root), Problem::Mixed { .. }));
    assert!(matches!(lab.problem(VANILLA, &root), Problem::Mixed { .. }));

    // One component of the full patch over vanilla, with vanilla's executable
    // or none: the content alone gives it away.
    let root = lab.copy("one-part", VANILLA);
    write(&root, "Data/CargoTypes/~1Ore.cty", b"ore");
    for _ in 0..2 {
        let foreign = vec![(Part::Cargo, vec![FULL])];
        let (unrecorded, executable) = (vec![], None);
        let mixed = Problem::Mixed {
            foreign,
            unrecorded,
            executable,
        };
        assert_eq!(lab.problem(VANILLA, &root), mixed);
        let _ = fs::remove_file(root.join("RT3.exe"));
    }

    // The patched executable alone, over vanilla's content.
    let root = lab.copy("exe", VANILLA);
    write(&root, "RT3.exe", EXE_106);
    let Problem::Mixed {
        foreign,
        executable,
        ..
    } = lab.problem(VANILLA, &root)
    else {
        panic!("mixed");
    };
    assert_eq!((foreign, executable), (vec![], Some(Rules::Community106)));
    assert!(matches!(lab.problem(CORE, &root), Problem::Mixed { .. }));
}

#[test]
fn the_executable_is_evidence_and_not_needed() {
    let lab = Lab::new();
    for profile in Profile::ALL {
        let with = lab.at(profile, &lab.root(profile)).unwrap();
        assert!(
            matches!(with.executable(), Executable::Recorded(rules, _) if rules == profile.rules())
        );
        let root = lab.copy(&format!("no-exe {profile}"), profile);
        fs::remove_file(root.join("RT3.exe")).unwrap();
        let without = lab.at(profile, &root).unwrap();
        assert_eq!(without.executable(), Executable::Absent);
        assert_eq!(without.identity(), with.identity());
    }
    // An unknown build of 1.05 runs, as before.
    let root = lab.copy("retail", VANILLA);
    write(&root, "RT3.exe", b"another build");
    let found = lab.at(VANILLA, &root).unwrap();
    assert_eq!(
        found.executable(),
        Executable::Unrecorded(Digest::of(b"another build"))
    );
    assert!(found.altered().is_empty());
}

#[test]
fn an_incomplete_root_names_all_that_is_missing() {
    let lab = Lab::new();
    let root = lab.copy("holes", VANILLA);
    fs::remove_dir_all(root.join("maps")).unwrap();
    fs::remove_dir_all(root.join("Data/EngineTypes")).unwrap();
    fs::remove_file(root.join("Data/CargoTypes/Coal.cty")).unwrap();
    let missing = vec!["Data/CargoTypes", "Data/EngineTypes", "maps"];
    assert_eq!(lab.problem(VANILLA, &root), Problem::Incomplete { missing });
    // A file is no root.
    assert_eq!(
        lab.problem(VANILLA, &root.join("RT3.exe")),
        Problem::NotAFolder
    );
}

#[test]
fn unreadable_content_stops_and_is_named() {
    let lab = Lab::new();
    // A folder where a record should be cannot be read as one, on any system.
    let root = lab.copy("folder", VANILLA);
    fs::create_dir_all(root.join("Data/CargoTypes/Iron.cty")).unwrap();
    let refusal = lab.at(VANILLA, &root).unwrap_err();
    let Problem::Unreadable { path, .. } = &refusal.problem else {
        panic!("{refusal}");
    };
    assert_eq!(path, "Data/CargoTypes/Iron.cty");
    assert!(
        !refusal.to_string().contains(root.to_str().unwrap()),
        "{refusal}"
    );
}

#[test]
fn two_names_for_one_file_are_ambiguous() {
    let lab = Lab::new();
    let root = lab.copy("twice", VANILLA);
    write(&root, "Data/CargoTypes/COAL.cty", b"other coal");
    if fs::read(root.join("Data/CargoTypes/Coal.cty")).unwrap() == b"other coal" {
        eprintln!("this file system knows no two such names; skipping");
        return;
    }
    let names = ["COAL.cty", "Coal.cty"].map(str::to_string);
    let folder = "Data/CargoTypes";
    assert_eq!(
        lab.problem(VANILLA, &root),
        Problem::Ambiguous { folder, names }
    );
}

#[test]
fn launches_in_turn_leave_nothing_behind() {
    let lab = Lab::new();
    let roots = Profile::ALL.map(|profile| lab.root(profile));
    let set: Vec<(&str, &Path)> = (Profile::ALL.iter())
        .map(|profile| (profile.root_variable(), roots[*profile as usize].as_path()))
        .collect();
    let before = tree(&lab.dir);
    let first = lab.run(None, &set).unwrap();
    for profile in [CORE, FULL, CORE, VANILLA, FULL] {
        let chosen = lab.run(Some(profile), &set).unwrap();
        assert_eq!(chosen.profile(), profile);
        // A failed run in between too.
        lab.at(profile, &lab.dir.join("nowhere")).unwrap_err();
        assert_eq!(lab.run(None, &set).unwrap(), first);
    }
    assert_eq!(tree(&lab.dir), before);
}

#[test]
fn an_inspection_judges_nothing() {
    let lab = Lab::new();
    for profile in Profile::ALL {
        let held = lab.resolver.inspect(&lab.root(profile)).unwrap();
        assert_eq!(held.is(), Some(profile));
    }
    let root = lab.copy("odd", CORE);
    write(&root, "Data/CargoTypes/Salt.cty", b"salt");
    let held = lab.resolver.inspect(&root).unwrap();
    assert_eq!(held.is(), None);
    assert!(held.recorded_for(Part::Cargo).is_empty());
    assert_eq!(held.recorded_for(Part::Buildings), [VANILLA, CORE]);
    assert_eq!(held.recorded_for(Part::Extra), [CORE]);
}

/// The owner's three installations against the records of this program:
/// each is its own profile and no other's.
#[test]
fn the_owner_s_installations_are_the_recorded_ones() {
    let set = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
    let resolver = Resolver::default();
    for profile in Profile::ALL {
        let variable = profile.root_variable();
        let Some(root) = set(variable) else {
            eprintln!("{variable} unset; skipping the {profile} installation");
            continue;
        };
        for selected in Profile::ALL {
            let request = Request {
                profile: Some(selected),
                path: Some(root.clone().into()),
                remembered: None,
            };
            let result = resolver.resolve(&request, |_| None);
            if selected == profile {
                let found = result.unwrap();
                assert!(found.altered().is_empty(), "{:?}", found.altered());
            } else {
                let found = profile;
                assert_eq!(result.unwrap_err().problem, Problem::OtherProfile { found });
            }
        }
    }
}
