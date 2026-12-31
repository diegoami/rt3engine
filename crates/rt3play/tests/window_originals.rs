//! The original's saves in the launcher (#603), with the mouse alone: they are listed, looked
//! into, begun from and refused, and never written. It needs the installation (`RT3_HOME`)
//! and the kept saves (`docs/evidence/original-railway-files-v1.md`), and skips without.
//!
//! With `RT3_ORIGINALS_FRAMES=<folder>` it leaves pictures of the screens there. They hold the
//! original's art: read them, never commit them.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use common::{link, pointer, HEIGHT, WIDTH};
use rt3_kit::profile::Profile;
use rt3play::launch::{Choice, Launcher, Play, Search, Shelf, Started, Target};
use rt3play::Projection;

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn folder(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os(name).filter(|one| !one.is_empty())?;
    let path = root().join(path);
    path.is_dir()
        .then(|| path.canonicalize().expect("a folder"))
}

/// A kept save by its name.
fn kept(name: &str) -> Option<PathBuf> {
    let files = folder("RT3_RAILWAY_FILES")
        .unwrap_or_else(|| root().join(".cache/research/original-railway-files-2026-12-24"));
    let path = files.join(name);
    path.is_file().then_some(path)
}

/// An installation that is the real one but for its saved games, which are copies of kept
/// ones, each an hour older than the one before.
fn installation(temp: &Temp, tag: &str, home: &Path, saves: &[(&str, &[u8])]) -> PathBuf {
    let game = temp.0.join(tag);
    fs::create_dir_all(game.join("Saved Games")).expect("a folder");
    for entry in fs::read_dir(home).expect("the installation") {
        let entry = entry.expect("an entry");
        let name = entry.file_name();
        if !name.eq_ignore_ascii_case("Saved Games") {
            link(&entry.path(), &game.join(name));
        }
    }
    for (hours, (name, bytes)) in (1..).zip(saves) {
        let path = game.join("Saved Games").join(name);
        fs::write(&path, bytes).expect("a save");
        let file = fs::File::options().write(true).open(&path).expect("it");
        let then = SystemTime::now() - Duration::from_secs(hours * 3_600);
        file.set_modified(then).expect("a time");
    }
    game
}

/// Every file of a folder with its bytes and its time.
fn as_they_are(folder: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    let all = fs::read_dir(folder).expect("the saves");
    all.map(|one| {
        let path = one.expect("a save").path();
        let time = fs::metadata(&path).and_then(|data| data.modified());
        (
            path.clone(),
            (fs::read(path).expect("read"), time.expect("a time")),
        )
    })
    .collect()
}

fn play(profile: Profile) -> Play {
    Play {
        width: WIDTH,
        height: HEIGHT,
        projection: Projection::ThreeD,
        boxes: false,
        profile,
    }
}

fn click(launcher: &mut Launcher, target: Target) {
    let rect = launcher.rect_of(target);
    let (x, y) = rect
        .unwrap_or_else(|| panic!("{target:?} is not shown"))
        .centre();
    let at = Some((x as f32, y as f32));
    launcher.route(&pointer(at, true, 0.0, 0));
    launcher.route(&pointer(at, false, 0.0, 40));
}

fn picture(name: &str, frame: &raster2d::Frame) {
    if let Some(folder) = std::env::var_os("RT3_ORIGINALS_FRAMES") {
        let path = Path::new(&folder).join(format!("{name}.png"));
        fs::write(path, raster2d::png(frame)).expect("written");
    }
}

/// Looks into the save that is chosen, as the window does it: the words first.
fn look(launcher: &mut Launcher, picture_of: &str) -> String {
    click(launcher, Target::Look);
    assert!(matches!(launcher.opening(), Some(Choice::Look(_))));
    assert!(launcher.open(play(launcher.profile())).is_none());
    picture(picture_of, &launcher.draw());
    let page = launcher.page().expect("a page");
    let words = launcher.words_of_a_page(page).into_iter();
    words.map(|(words, _)| words).collect::<Vec<_>>().join("\n")
}

struct Ground {
    temp: Temp,
    homes: [Option<std::ffi::OsString>; 3],
    saves: PathBuf,
}

/// Two installations with the same five files among their saves, or `None`.
fn ground(tag: &str) -> Option<Ground> {
    let home = folder("RT3_HOME");
    let full = folder("RT3_HOME_106_FULL");
    let files = [
        "rt3c-bi-line-105.gms",
        "rt3c-ec-line-105.gms",
        "rt3c-bi-line-106-full.gms",
    ];
    let files: Vec<_> = files.iter().filter_map(|name| kept(name)).collect();
    let (Some(home), [isles, china, patched]) = (home, files.as_slice()) else {
        eprintln!("the installation or its kept saves are not there; skipping");
        return None;
    };
    let temp = std::env::temp_dir().join(format!("rt3play-originals-{tag}-{}", std::process::id()));
    fs::create_dir_all(&temp).expect("a folder");
    let temp = Temp(temp);
    let [isles, china, patched] = [isles, china, patched].map(|path| fs::read(path).expect("it"));
    let half = &isles[..isles.len() / 2];
    let all: [(&str, &[u8]); 7] = [
        ("Quicksave.gms", &isles),
        ("China 2.GMS", &china),
        ("patched.gms", &patched),
        ("half of one.gms", half),
        ("notes.gms", b"no save at all"),
        ("my railway.gms", &isles),
        ("not listed.txt", b"another file"),
    ];
    let vanilla = installation(&temp, "vanilla", &home, &all);
    let community = full.map(|full| installation(&temp, "full", &full, &all));
    Some(Ground {
        saves: vanilla.join("Saved Games"),
        homes: [
            Some(vanilla.into_os_string()),
            None,
            community.map(PathBuf::into_os_string),
        ],
        temp,
    })
}

impl Ground {
    fn launcher(&self, profile: Profile, save: Option<PathBuf>) -> Launcher {
        self.launcher_of((WIDTH, HEIGHT), profile, save)
    }

    fn launcher_of(&self, size: (u32, u32), profile: Profile, save: Option<PathBuf>) -> Launcher {
        let shelf = Shelf::new(self.temp.0.join("saves"), "the saves folder".to_string());
        let search = Search {
            renderer: None,
            profile: Some(profile),
            path: None,
            save,
            redirected: None,
            homes: self.homes.clone(),
        };
        Launcher::start(size, Some(shelf), search, false)
    }

    fn ours(&self) -> Vec<String> {
        let all = fs::read_dir(self.temp.0.join("saves"))
            .into_iter()
            .flatten();
        let names = all.map(|one| {
            one.expect("a file")
                .file_name()
                .into_string()
                .expect("text")
        });
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    }
}

const VANILLA: Profile = Profile::Vanilla105;

#[test]
fn a_game_begins_from_a_save_of_the_original_which_stays_as_it_is() {
    let Some(ground) = ground("begin") else {
        return;
    };
    let before = as_they_are(&ground.saves);
    let mut launcher = ground.launcher(VANILLA, None);
    picture("1-first-screen", &launcher.draw());
    click(&mut launcher, Target::Originals);
    picture("2-original-saves", &launcher.draw());
    let listed: Vec<_> = launcher
        .originals()
        .iter()
        .map(|one| {
            (
                one.name.as_str(),
                one.about
                    .as_ref()
                    .map(String::as_str)
                    .map_err(String::as_str),
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("Quicksave", Ok("British Isles, February 1829")),
            ("China 2", Ok("Eastern China, February 1953")),
            ("patched", Err("a save of 1.06")),
            // The beginning of it reads. That it is half of one is found as it is looked into.
            ("half of one", Ok("British Isles, February 1829")),
            ("notes", Err("no saved game")),
            ("my railway", Ok("British Isles, February 1829")),
        ]
    );
    // Five to a page.
    assert!(launcher.rect_of(Target::Original(5)).is_none());
    click(&mut launcher, Target::Older);
    assert!(launcher.rect_of(Target::Original(5)).is_some());
    click(&mut launcher, Target::Newer);

    click(&mut launcher, Target::Original(0));
    let said = look(&mut launcher, "3-page-british-isles");
    for part in [
        "February 1829, level Normal, medal pending",
        "17 miles, 1 train",
        "goals, news and questions",
        "Not taken over",
        "is not asked again",
        "only read",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(
        ground.ours().iter().all(|name| name == "installation.txt"),
        "nothing is made yet"
    );
    // Back, and in again.
    click(&mut launcher, Target::Back);
    assert!(launcher.page().is_none());
    look(&mut launcher, "3-page-british-isles");

    click(&mut launcher, Target::Begin);
    let Started { host, pair, chrome } = launcher
        .open(play(VANILLA))
        .unwrap_or_else(|| panic!("it did not begin: {:?}", launcher.words().0));
    assert_eq!(pair.name, "british-isles-001");
    assert_eq!(host.session().trains().len(), 1);
    assert!(host.goal().is_some());
    let clock = rt3play::clock::SessionClock::new(500, true);
    let mut window = common::Window {
        chrome,
        host,
        clock,
    };
    picture("a-game-briefing", &window.frame());
    window.chrome.close_briefing();
    picture("b-game", &window.frame());
    drop(window);
    let ours = ground.ours();
    for file in [
        "british-isles-001.gms",
        "british-isles-001.json",
        "british-isles-001.note",
    ] {
        assert!(ours.iter().any(|name| name == file), "{file}: {ours:?}");
    }
    assert_eq!(as_they_are(&ground.saves), before, "the original's saves");

    // The original writes over its quick save, and the game goes on from its copy.
    fs::write(ground.saves.join("Quicksave.gms"), b"another game").expect("written");
    let mut launcher = ground.launcher(VANILLA, None);
    picture("4-kept-game", &launcher.draw());
    let about = launcher.games()[0].about.clone().expect("it opens");
    assert_eq!(about.words(), "British Isles, February 1829, medal pending");
    click(&mut launcher, Target::Continue);
    assert!(
        launcher.open(play(VANILLA)).is_some(),
        "{:?}",
        launcher.words().0
    );

    // Watched and taken over, it is a new game with a copy of the save of its own.
    let mut launcher = ground.launcher(VANILLA, None);
    click(&mut launcher, Target::Watch);
    assert!(launcher.open(play(VANILLA)).is_none());
    let mut shown = launcher.take_shown().expect("it is shown");
    let (shelf, home) = launcher.places().expect("a folder and an installation");
    let mine = shelf.hand_over(&home, &mut shown).expect("a new game");
    assert_eq!(mine.name, "british-isles-002");
    drop(shown);
    for ending in ["gms", "json", "orders.jsonl", "note"] {
        fs::remove_file(shelf.dir().join(format!("british-isles-001.{ending}"))).expect("gone");
    }
    let mut launcher = ground.launcher(VANILLA, None);
    assert_eq!(launcher.games().len(), 1);
    click(&mut launcher, Target::Continue);
    let again = launcher
        .open(play(VANILLA))
        .expect("it needs no other game");
    assert_eq!(again.pair, mine);
}

#[test]
fn a_save_that_is_none_for_this_version_says_what_to_do() {
    let Some(ground) = ground("refuse") else {
        return;
    };
    let mut launcher = ground.launcher(VANILLA, None);
    click(&mut launcher, Target::Originals);
    for (index, name, words) in [
        (
            2,
            "5-refused-106",
            "This is a save of RT3 1.06. Change the version",
        ),
        (3, "6-refused-damaged", "cannot be read as a saved game"),
        (4, "7-refused-no-save", "cannot be read as a saved game"),
    ] {
        click(&mut launcher, Target::Original(index));
        let said = look(&mut launcher, name);
        assert!(said.contains(words), "{said}");
        assert!(
            launcher.rect_of(Target::Begin).is_none(),
            "nothing to begin"
        );
        click(&mut launcher, Target::Back);
    }
    assert!(ground.ours().iter().all(|name| name == "installation.txt"));
    if ground.homes[2].is_none() {
        return;
    }
    // The version is changed from the page, twice, since the one between is not there: the
    // same save is looked into again, though it lies in the other installation.
    let mut launcher = ground.launcher(VANILLA, None);
    click(&mut launcher, Target::Originals);
    click(&mut launcher, Target::Original(2));
    look(&mut launcher, "5-refused-106");
    click(&mut launcher, Target::Edition);
    assert!(launcher.open(play(VANILLA)).is_none());
    assert_eq!(launcher.profile(), Profile::Community106);
    assert!(launcher.originals().is_empty() && launcher.opening().is_none());
    click(&mut launcher, Target::Edition);
    assert!(launcher.open(play(VANILLA)).is_none());
    assert!(matches!(launcher.opening(), Some(Choice::Look(_))));
    assert!(launcher.open(play(VANILLA)).is_none());
    picture("8-page-106", &launcher.draw());
    let page = launcher.page().expect("a page");
    assert_eq!(page.original.path, ground.saves.join("patched.gms"));
    let look = page.look.as_ref().expect("it can be played");
    assert_eq!(look.map, "British Isles");
}

#[test]
fn a_file_that_is_named_opens_its_page_and_changed_ones_are_looked_into_again() {
    let Some(ground) = ground("named") else {
        return;
    };
    let elsewhere = ground.temp.0.join("from a friend.gms");
    fs::copy(ground.saves.join("China 2.GMS"), &elsewhere).expect("copied");
    let mut launcher = ground.launcher(VANILLA, Some(elsewhere.clone()));
    assert_eq!(launcher.opening(), Some(Choice::Look(0)));
    assert!(launcher.open(play(VANILLA)).is_none());
    let page = launcher.page().expect("a page").clone();
    assert_eq!(page.original.name, "from a friend");
    assert_eq!(page.look.expect("it can be played").map, "Eastern China");
    // The original saves over it in the meantime.
    fs::copy(ground.saves.join("my railway.gms"), &elsewhere).expect("copied");
    click(&mut launcher, Target::Begin);
    assert!(launcher.open(play(VANILLA)).is_none());
    assert!(
        launcher.words().0.contains("has changed since"),
        "{}",
        launcher.words().0
    );
    assert!(ground.ours().iter().all(|name| name == "installation.txt"));
}

/// The most a page has to say, with a save of 1.05 under 1.06 in which an event has put a
/// locomotive on sale: it all stands above the buttons.
#[test]
fn the_longest_page_has_room() {
    let runs = folder("RT3_RIVALS_RUNS")
        .unwrap_or_else(|| root().join(".cache/research/original-rivals-2026-12-25/saves"));
    let save = runs.join("germantown/g1/month-120.gms");
    let Some(ground) = ground("longest").filter(|one| save.is_file() && one.homes[2].is_some())
    else {
        eprintln!("the saves of germantown/g1 or 1.06 are not there; skipping");
        return;
    };
    let full = Profile::Community106Full;
    let mut launcher = ground.launcher(full, Some(save));
    assert!(launcher.open(play(full)).is_none());
    picture("9-longest-page", &launcher.draw());
    let page = launcher.page().expect("a page");
    let words = launcher.words_of_a_page(page);
    let said: Vec<_> = words.iter().map(|(words, _)| words.as_str()).collect();
    assert!(
        said.iter()
            .any(|words| words.contains("is another one in 1.06")),
        "{said:?}"
    );
    // A train of another company holds the record there (#763).
    let famous =
        "Famous trains lose their name, their star and the 20 % more that passengers pay: \
                  of other companies Madison Bullet.";
    assert!(said.contains(&famous), "{said:?}");
    assert!(launcher.has_room_for(page));
}

/// What a save has that a game from it goes without, each written into a copy of one where the
/// original keeps it: the page names it, and has room at the smallest size as well.
#[test]
fn the_page_names_what_this_save_loses() {
    let Some(ground) = ground("left") else {
        return;
    };
    let from = ground.saves.join("Quicksave.gms");
    let mut bytes = fs::read(&from).expect("the save");
    let said = |ground: &Ground, save: &Path, size: (u32, u32)| {
        let mut launcher = ground.launcher_of(size, VANILLA, Some(save.to_path_buf()));
        assert!(launcher.open(play(VANILLA)).is_none());
        picture(&format!("11-left-behind-{}", size.0), &launcher.draw());
        let page = launcher.page().expect("a page");
        assert!(launcher.has_room_for(page), "{size:?}");
        let words = launcher.words_of_a_page(page).into_iter();
        words.map(|(words, _)| words).collect::<Vec<_>>()
    };
    let plain = said(&ground, &from, (WIDTH, HEIGHT));
    assert!(plain.iter().any(|one| one.contains("the chairman's name")));
    assert!(
        !plain.iter().any(|one| one.contains("your stop of")),
        "{plain:?}"
    );

    let place = |bytes: &[u8], record: &[u8]| {
        let mut found = bytes.windows(record.len()).enumerate();
        found.find(|(_, bytes)| *bytes == record).expect("it").0
    };
    let trains = rt3_kit::rail::trains(&bytes).expect("trains").records;
    let player = rt3_kit::standing::read(&bytes).expect("a railway").player;
    assert_eq!(Some(u32::from(trains[0].data[0x51])), player);
    let train = place(&bytes, &trains[0].data);
    let you = rt3_kit::players::read(&bytes).expect("players").records;
    let you = place(&bytes, &you[0].data);
    // Stopped, broken down and famous; a call of the broker's; a year that is over.
    bytes[train + 0xd8..train + 0xdc].copy_from_slice(&0_i32.to_le_bytes());
    bytes[train + 0xe8..train + 0xec].copy_from_slice(&0x0b_i32.to_le_bytes());
    bytes[train + 0x1a1] = 1;
    bytes[you + 0x296..you + 0x29a].copy_from_slice(&1_i32.to_le_bytes());
    bytes[you + 0x1e9..you + 0x1f1].copy_from_slice(&5_000.0_f64.to_le_bytes());
    let save = ground.saves.join("left.gms");
    fs::write(&save, &bytes).expect("a save");
    for size in [(640, 480), (800, 600), (WIDTH, HEIGHT), (1920, 1080)] {
        let said = said(&ground, &save, size);
        let nor = said.iter().find(|one| one.starts_with("Nor of this save"));
        let nor = nor.expect("what it loses");
        for part in [
            "your stop of 1 train (off again)",
            "the breakdown of 1 train (running again)",
            "the broker's margin call",
            "what you were worth in past years",
        ] {
            assert!(nor.contains(part), "{nor}");
        }
        assert!(said.iter().any(|one| one.contains("of yours Train ")));
    }
    // One with another priority than normal is told apart from one that is stopped.
    bytes[train + 0xd8] = 3;
    fs::write(&save, &bytes).expect("a save");
    let high = said(&ground, &save, (WIDTH, HEIGHT)).join(" ");
    assert!(
        high.contains("the priority of 1 train (now normal)"),
        "{high}"
    );
    assert!(!high.contains("your stop of"), "{high}");
}

/// The save of `the_longest_page_has_room` with the record's mark on more trains, as the
/// original's window sets it: each is named, the player's own first, and there is room.
#[test]
fn each_famous_train_is_named() {
    let runs = folder("RT3_RIVALS_RUNS")
        .unwrap_or_else(|| root().join(".cache/research/original-rivals-2026-12-25/saves"));
    let from = runs.join("germantown/g1/month-120.gms");
    let Some(ground) = ground("famous").filter(|_| from.is_file()) else {
        eprintln!("the saves of germantown/g1 are not there; skipping");
        return;
    };
    let mut bytes = fs::read(from).expect("the save");
    let trains = rt3_kit::rail::trains(&bytes).expect("trains").records;
    let player = rt3_kit::standing::read(&bytes).expect("a railway").player;
    let mut others = 0;
    for train in &trains {
        let found = bytes.windows(train.data.len());
        let mut found = found.enumerate().filter(|(_, bytes)| *bytes == train.data);
        let (at, _) = found.next().expect("the record");
        assert!(found.next().is_none());
        if others < 3 && train.data[0x1a1] == 0 && Some(u32::from(train.data[0x51])) != player {
            others += 1;
            // With the mark that the original's text field leaves.
            let name = format!("Upper Sandusky Cannonball {others}|\0");
            bytes[at + 0x69..at + 0x69 + name.len()].copy_from_slice(name.as_bytes());
            bytes[at + 0x1a1] = 1;
        }
    }
    assert_eq!(others, 3);
    let save = ground.saves.join("famous.gms");
    fs::write(&save, &bytes).expect("a save");
    let mut launcher = ground.launcher(VANILLA, Some(save));
    assert!(launcher.open(play(VANILLA)).is_none());
    picture("10-famous-trains", &launcher.draw());
    let page = launcher.page().expect("a page");
    let words = launcher.words_of_a_page(page);
    let said = words.iter().map(|(words, _)| words.as_str());
    let said: Vec<_> = said.filter(|words| words.starts_with("Famous")).collect();
    assert_eq!(said.len(), 1);
    for name in ["1", "2", "3"].map(|one| format!("Upper Sandusky Cannonball {one}")) {
        assert!(said[0].contains(&name), "{said:?}");
    }
    assert!(said[0].contains("Madison Bullet"), "{said:?}");
    assert!(!said[0].contains('|'), "{said:?}");
    assert!(launcher.has_room_for(page));
}
