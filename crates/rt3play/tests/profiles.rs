//! The window under each installation profile (#458): the choice on the setup
//! screen, the games and folders apart, a railway built, bought, sent off,
//! kept and opened again under each, and the full patch's own art and names.
//! What needs an installation skips without its variable and says so.

mod common;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use client_core::Tool;
use common::*;
use engine::carriage::CargoChoice;
use engine::track::distance;
use rt3_kit::profile::Profile;
use rt3play::assets::Assets;
use rt3play::chrome::Control;
use rt3play::clock::SessionClock;
use rt3play::launch::{explain, Launcher, Pair, Play, Search, Shelf, Started, Target, REMEMBERED};
use rt3play::{edition, Projection};

const VANILLA: Profile = Profile::Vanilla105;
const CORE: Profile = Profile::Community106;
const FULL: Profile = Profile::Community106Full;
const PLAY: Play = Play {
    width: WIDTH,
    height: HEIGHT,
    projection: Projection::ThreeD,
    boxes: false,
    profile: VANILLA,
};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Temp {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("rt3play-profiles-{}-{next}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a folder");
        Temp(path)
    }

    fn saves(&self) -> PathBuf {
        self.0.join("saves")
    }

    fn shelf(&self) -> Shelf {
        Shelf::new(self.saves(), "the saves folder".to_string())
    }

    /// The program's setup screen, started again.
    fn start(&self, search: &Search) -> Launcher {
        let size = (WIDTH, HEIGHT);
        Launcher::start(size, Some(self.shelf()), search.clone(), false)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn home(profile: Profile) -> Option<PathBuf> {
    let variable = profile.root_variable();
    let set = std::env::var_os(variable).filter(|path| !path.is_empty());
    if set.is_none() {
        eprintln!("{variable} unset; skipping what needs it");
    }
    set.map(PathBuf::from)
}

/// The variables as they are set.
fn homes() -> [Option<OsString>; 3] {
    Profile::ALL.map(|profile| home(profile).map(PathBuf::into_os_string))
}

fn search() -> Search {
    Search {
        homes: homes(),
        ..Search::default()
    }
}

fn click_at(screen: &mut Launcher, at: (f64, f64)) {
    let at = Some((at.0 as f32, at.1 as f32));
    screen.route(&pointer(at, true, 0.0, 0));
    screen.route(&pointer(at, false, 0.0, 40));
}

/// A click on a target, and what the window then does.
fn click(screen: &mut Launcher, target: Target) -> Option<Started> {
    let rect = screen.rect_of(target).expect("the target is shown");
    click_at(screen, rect.centre());
    screen.open(PLAY)
}

/// Chooses the scenario after the one that is offered, from the list of all.
fn another(launcher: &mut Launcher) {
    let next = (launcher.offered() + 1) % rt3play::launch::OFFERS.len();
    click(launcher, Target::Another);
    click(launcher, Target::Offer(next));
}

/// Clicks on to a profile.
fn change(screen: &mut Launcher, profile: Profile) {
    for _ in 0..Profile::ALL.len() {
        if screen.profile() == profile {
            return;
        }
        assert!(click(screen, Target::Edition).is_none());
    }
    panic!("{profile} is never shown");
}

fn enabled(screen: &Launcher, target: Target) -> bool {
    let mut targets = screen.targets().into_iter();
    let found = targets.find(|placed| placed.target == target);
    found.expect("the target is shown").enabled
}

fn label(screen: &Launcher, target: Target) -> String {
    let mut targets = screen.targets().into_iter();
    let found = targets.find(|placed| placed.target == target);
    found.expect("the target is shown").label
}

/// Every file under a folder but the locks, with its bytes.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files(&path));
        } else if !entry.file_name().to_string_lossy().starts_with('.') {
            found.insert(path.clone(), fs::read(path).expect("a file"));
        }
    }
    found
}

/// Writes a private picture when `RT3_PROFILE_SHOTS` names a folder: it shows
/// the installation's art.
fn shot(frame: &raster2d::Frame, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_PROFILE_SHOTS") {
        let path = Path::new(&dir).join(format!("{name}.png"));
        fs::write(path, raster2d::png(frame)).expect("written");
    }
}

/// Every start is on 1.05. Without installations each profile says what it
/// misses and how to name it, nothing can be started, and the button leads
/// around to 1.05 again, whose games are still listed.
#[test]
fn every_start_is_on_1_05_and_a_missing_profile_leads_back() {
    let temp = Temp::new();
    fs::create_dir_all(temp.saves()).expect("saves");
    for ending in [".json", ".orders.jsonl"] {
        fs::write(temp.saves().join(format!("go-west-001{ending}")), "a file").expect("a file");
    }
    let pair = temp.shelf().games(None).remove(0).pair;
    pair.note(&session()).expect("a note");
    let kept = files(&temp.0);

    let mut screen = temp.start(&Search::default());
    for _ in 0..2 {
        assert_eq!(screen.profile(), VANILLA);
        assert_eq!(label(&screen, Target::Edition), "RT3 1.05");
        assert_eq!(screen.games().len(), 1);
        for (profile, name) in [(CORE, "RT3 1.06"), (FULL, "RT3 1.06 full")] {
            assert!(click(&mut screen, Target::Edition).is_none());
            assert_eq!(screen.profile(), profile);
            assert_eq!(label(&screen, Target::Edition), name);
            assert!(screen.games().is_empty(), "1.05's games are not its");
            for target in [Target::New, Target::Sandbox, Target::Continue] {
                assert!(!enabled(&screen, target));
            }
            let (words, _) = screen.words();
            for told in [
                format!("{name} was not found"),
                format!("--profile {profile} --path"),
                profile.root_variable().to_string(),
                REMEMBERED.to_string(),
            ] {
                assert!(words.contains(&told), "{told}: {words}");
            }
        }
        assert!(click(&mut screen, Target::Edition).is_none());
    }
    assert_eq!(files(&temp.0), kept, "looking writes nothing");
    // An earlier run's profile is not remembered; the option chooses for one run.
    change(&mut screen, FULL);
    drop(screen);
    assert_eq!(temp.start(&Search::default()).profile(), VANILLA);
    let named = Search {
        profile: Some(CORE),
        ..Search::default()
    };
    assert_eq!(temp.start(&named).profile(), CORE);
}

/// Quit stood alone in the middle of its row, where the recorded games are now. A click of
/// habit there loses nothing: it starts no game, and one is back with the next click.
#[test]
fn a_click_where_quit_was_starts_no_game() {
    let temp = Temp::new();
    let mut screen = temp.start(&Search::default());
    click_at(&mut screen, (400.0, 564.0));
    assert!(!screen.quitting());
    assert_eq!((screen.opening(), screen.profile()), (None, VANILLA));
    assert!(
        screen.rect_of(Target::Win(0)).is_none(),
        "no game lies here"
    );
    assert_eq!(screen.renderer(), None, "nor is it changed who draws");
    let quit = screen.rect_of(Target::Quit).expect("Quit is there too");
    click_at(&mut screen, quit.centre());
    assert!(screen.quitting());
}

#[test]
fn refusals_about_profiles_are_said_in_plain_words() {
    for (refusal, words) in [
        (
            "ProfileMismatch: this game was kept as community-106-full, and this run is x",
            "This is a game of RT3 1.06 full.",
        ),
        (
            "ProfileMismatch: this game was kept as community-106, and this run is x",
            "This is a game of RT3 1.06.",
        ),
        (
            "ProfileMismatch: this game was kept without a profile, as a game of vanilla-105, x",
            "This is a game of RT3 1.05,",
        ),
        (
            "ProfileMismatch: the installation's data is not what this x",
            "Put the earlier data back",
        ),
    ] {
        let said = explain(refusal);
        assert!(said.contains(words), "{said}");
        assert!(said.contains("left as they"), "{said}");
    }
}

/// Which folder is used for which profile, and what is remembered.
#[test]
fn folders_are_found_and_remembered_by_profile() {
    let (Some(vanilla), Some(core)) = (home(VANILLA), home(CORE)) else {
        return;
    };
    let same = |a: &Path, b: &Path| a.canonicalize().unwrap() == b.canonicalize().unwrap();
    let remembered = |shelf: &Shelf| {
        let text = fs::read_to_string(shelf.dir().join(REMEMBERED)).ok()?;
        Some(PathBuf::from(text.trim()))
    };
    let temp = Temp::new();
    // Started with 1.06's folder and no profile named: refused for 1.05, and
    // not remembered; the profile it holds is a click away, and takes it.
    let given = Search {
        path: Some(core.clone()),
        ..Search::default()
    };
    let mut screen = temp.start(&given);
    let (words, _) = screen.words();
    assert!(words.contains("holds RT3 1.06, not RT3 1.05"), "{words}");
    assert!(words.contains("The button below"), "{words}");
    assert!(!enabled(&screen, Target::New));
    assert_eq!(remembered(&temp.shelf()), None);
    change(&mut screen, CORE);
    assert!(enabled(&screen, Target::New), "{:?}", screen.words());
    let shelf = temp.shelf().of(CORE);
    assert!(same(&remembered(&shelf).expect("remembered"), &core));
    assert_eq!(remembered(&temp.shelf()), None);
    // It is no folder of the full patch, which is not remembered either.
    change(&mut screen, FULL);
    assert!(screen.words().0.contains("was not found"));
    assert_eq!(remembered(&temp.shelf().of(FULL)), None);

    // The next start from an icon: 1.05 first, and 1.06 is found.
    let mut screen = temp.start(&Search::default());
    assert_eq!(screen.profile(), VANILLA);
    assert!(screen.words().0.contains("was not found"));
    change(&mut screen, CORE);
    assert!(enabled(&screen, Target::New));

    // A folder of 1.05 remembered for 1.06, and the other way round.
    fs::write(shelf.dir().join(REMEMBERED), text(&vanilla)).expect("a file");
    fs::write(temp.saves().join(REMEMBERED), text(&core)).expect("a file");
    let mut screen = temp.start(&Search::default());
    let (words, _) = screen.words();
    assert!(
        words.contains("The remembered folder holds RT3 1.06"),
        "{words}"
    );
    let how = match cfg!(windows) {
        true => "Drop the game's folder (the one with RT3.exe) on tools\\play.cmd",
        false => "Start rt3play once with --path and the game's folder",
    };
    assert!(words.contains(how), "{words}");
    change(&mut screen, CORE);
    let (words, _) = screen.words();
    assert!(words.contains("holds RT3 1.05, not RT3 1.06"), "{words}");
    // The variable is asked before what is remembered, by profile.
    let mut screen = temp.start(&search());
    assert!(enabled(&screen, Target::New));
    change(&mut screen, CORE);
    assert!(enabled(&screen, Target::New));
}

fn text(path: &Path) -> String {
    let path = path.canonicalize().expect("a folder");
    path.to_str().expect("UTF-8").to_string()
}

/// Two towns near each other that are not one town, which the first money pays a line
/// between. The nearest, Kingston and Watertown, have the lake between them: since the full
/// patch's houses stand elsewhere (`opening` 2) no line goes round it there. So the next.
fn near_towns(window: &Window) -> [[f64; 2]; 2] {
    let places = window.host.session().places();
    let pairs = (0..places.len()).flat_map(|a| (a + 1..places.len()).map(move |b| (a, b)));
    let apart = |(a, b): &(usize, usize)| distance(places[*a].at, places[*b].at);
    let mut pairs: Vec<_> = pairs.filter(|pair| apart(pair) > 900.0).collect();
    pairs.sort_by(|a, b| apart(a).total_cmp(&apart(b)));
    let (a, b) = pairs[1];
    [places[a].at, places[b].at]
}

/// The last two stations, which the test built: a scenario can begin with one.
fn built(window: &Window) -> Vec<usize> {
    let stations = window.host.railway().stations.into_iter();
    let mut ids: Vec<usize> = stations.map(|station| station.id).collect();
    ids.sort_unstable();
    ids.split_off(ids.len() - 2)
}

fn played(started: Started) -> (Window, Pair) {
    let Started { chrome, host, pair } = started;
    let clock = SessionClock::new(500, true);
    let window = Window {
        chrome,
        host,
        clock,
    };
    (window, pair)
}

/// The scenario the journey is of. The full patch sells two locomotives in it
/// that neither other profile has.
const MAP: &str = "Eastern Canada";
const FULL_ONLY: &str = "tenwheelers loco";

/// New, stations, track, a train, a schedule, a trip, Save and Quit by mouse;
/// then the program again, with 1.05 before it, and Continue.
fn journey(temp: &Temp, profile: Profile) -> (Pair, [u8; 32]) {
    let search = search();
    let mut screen = temp.start(&search);
    assert_eq!(screen.profile(), VANILLA);
    change(&mut screen, profile);
    let games = screen.games().len();
    while !label(&screen, Target::New).ends_with(MAP) {
        another(&mut screen);
    }
    shot(&screen.draw(), &format!("{profile}-1-setup"));
    // What the test player reached it reached in 1.05.
    let targets = screen.targets();
    let new = targets.iter().find(|placed| placed.target == Target::New);
    let claims = new.expect("shown").detail.contains("won gold");
    assert_eq!(claims, profile == VANILLA);
    let outlook = edition::outlook(profile);
    assert_eq!(outlook.is_some(), profile != VANILLA);
    if let Some(outlook) = outlook.filter(|_| games == 0) {
        assert!(screen.words().0.contains(outlook));
    }
    let started = click(&mut screen, Target::New).unwrap_or_else(|| panic!("{:?}", screen.words()));
    drop(screen);
    let (mut window, pair) = played(started);
    assert_eq!(window.host.profile(), profile);
    let state = window.host.chrome_state(true);
    let files = state.files.as_ref().expect("kept");
    assert_eq!(files.profile, profile);
    let rules = (profile != VANILLA).then_some(engine::session::COMMUNITY_VERSION);
    assert_eq!(files.community, rules, "the window says by which rules");
    assert!(window.chrome.briefing_open());
    assert!(window.chrome.briefing_spare(&state) >= 0, "it all fits");
    shot(&window.frame(), &format!("{profile}-2-briefing"));
    let mut t = 0;
    let mut press = |window: &mut Window, control: Control| {
        t += 1_000;
        window.click_control(control, t);
    };
    press(&mut window, Control::Start);
    window.read_on(1_200);
    press(&mut window, Control::File);
    window.poll(&pointer(None, false, 0.0, 1_500));
    shot(&window.frame(), &format!("{profile}-3-file"));
    press(&mut window, Control::CloseFile);

    press(&mut window, Control::Tool(Tool::Station));
    for (index, town) in near_towns(&window).into_iter().enumerate() {
        let (x, y) = window.chrome.overview_pixel(town).expect("on the radar");
        window.click((x as f32, y as f32), 10_000);
        let at = in_view(&window, town, true);
        window.click(at, 10_100);
        let said = window.host.notice();
        assert_eq!(window.host.orders().len(), index + 1, "{said:?}");
    }
    press(&mut window, Control::Tool(Tool::Track));
    press(&mut window, Control::Route);
    assert_eq!(window.host.orders().len(), 3, "{:?}", window.host.notice());

    press(&mut window, Control::Tool(Tool::Train));
    settle(&mut window, 20_000);
    let engines = window.host.railway().engines;
    let wanted = engines.iter().position(|engine| engine.name == FULL_ONLY);
    assert_eq!(wanted.is_some(), profile == FULL, "{engines:?}");
    if let Some(index) = wanted {
        for _ in 0..engines.len() {
            if window.chrome.rect_of(Control::Engine(index)).is_none() {
                press(&mut window, Control::MoreEngines);
            }
        }
        press(&mut window, Control::Engine(index));
        settle(&mut window, 21_000);
    }
    shot(&window.frame(), &format!("{profile}-4-buy"));
    press(&mut window, Control::Buy);
    let notice = window.host.notice();
    assert_eq!(window.host.orders().len(), 4, "bought: {notice:?}");
    settle(&mut window, 22_000);
    shot(&window.frame(), &format!("{profile}-4-stops"));
    let stations = built(&window);
    for station in &stations {
        press(&mut window, Control::AddStop(*station));
    }
    press(&mut window, Control::Dispatch);
    let trains = window.host.session().trains();
    assert_eq!(trains.len(), 1, "{:?}", window.host.notice());
    assert_eq!(
        trains[0].consist.locomotive == FULL_ONLY,
        profile == FULL,
        "{:?}",
        trains[0].consist
    );
    let loco = trains[0].consist.locomotive.clone();
    drop(trains);
    // Until it has made a trip.
    while window.host.session().trains()[0].last.is_none() {
        window.host.advance(1);
        assert!(window.host.session().tick() < 2_000, "it arrives");
    }
    // On its way again, with the map's news read.
    for _ in 0..60 {
        if !window.host.railway().trains[0].state.starts_with("At ") {
            break;
        }
        window.host.advance(1);
    }
    settle(&mut window, 50_000);
    window.read_on(50_100);
    press(&mut window, Control::FocusTrain);
    settle(&mut window, 60_000);
    shot(&window.frame(), &format!("{profile}-5-train"));
    assert!(window.host.models_loaded());
    press(&mut window, Control::Save);
    press(&mut window, Control::Quit);
    assert!(window.chrome.quitting());
    pair.note(window.host.session()).expect("a note");
    let (digest, orders) = (
        window.host.session().state_digest(),
        window.host.orders().len(),
    );
    drop(window);
    let folder = temp.shelf().of(profile);
    assert_eq!(pair.checkpoint.parent(), Some(folder.dir()));

    let screen = temp.start(&search);
    assert_eq!(screen.profile(), VANILLA, "every start is on 1.05");
    let window = continued(screen, profile, &pair);
    assert_eq!(window.host.session().state_digest(), digest);
    assert_eq!(window.host.orders().len(), orders);
    let consist = &window.host.session().trains()[0].consist;
    assert_eq!(consist.locomotive, loco, "{profile}");
    (pair, digest)
}

/// Changes to the profile, whose newest game is the pair, and continues it.
fn continued(mut screen: Launcher, profile: Profile, pair: &Pair) -> Window {
    change(&mut screen, profile);
    assert_eq!(&screen.chosen().expect("a game").pair, pair);
    shot(&screen.draw(), &format!("{profile}-6-continue"));
    let started = click(&mut screen, Target::Continue);
    let (window, _) = played(started.unwrap_or_else(|| panic!("{:?}", screen.words())));
    assert_eq!(window.host.profile(), profile);
    window
}

/// 1.05, 1.06 and the full patch in one folder of saves, and 1.05 again. No
/// game changes a file of another profile's.
#[test]
fn a_railway_is_played_and_continued_under_each_profile_and_back() {
    let temp = Temp::new();
    let mut before: BTreeMap<PathBuf, Vec<u8>> = BTreeMap::new();
    let mut first = None;
    for profile in Profile::ALL {
        if home(profile).is_none() {
            continue;
        }
        let kept = journey(&temp, profile);
        first.get_or_insert((profile, kept));
        let now = files(&temp.0);
        for (path, bytes) in &before {
            assert_eq!(now.get(path), Some(bytes), "{profile}: {}", path.display());
        }
        before = now;
    }
    if let Some((VANILLA, (pair, digest))) = first {
        let window = continued(temp.start(&search()), VANILLA, &pair);
        assert_eq!(window.host.session().state_digest(), digest);
    }
}

/// A game in another profile's folder is listed and says where it belongs. It
/// is not opened and not changed.
#[test]
fn a_game_of_another_profile_is_not_opened() {
    let (Some(vanilla), Some(_)) = (home(VANILLA), home(CORE)) else {
        return;
    };
    let temp = Temp::new();
    let own = temp
        .shelf()
        .create(&vanilla, "Go West!", false)
        .expect("made");
    let core = home(CORE).expect("asked above");
    let other = temp.shelf().of(CORE);
    let other = other.create(&core, "Go West!", false).expect("made");
    let move_to = |pair: &Pair, dir: &Path| {
        for file in [&pair.checkpoint, &pair.log] {
            let name = file.file_name().expect("a name").to_string_lossy();
            fs::copy(file, dir.join(name.replace("001", "007"))).expect("copied");
        }
    };
    // The log is named in the checkpoint, so that both keep one name.
    for (pair, dir) in [(&other, temp.saves()), (&own, temp.saves().join(CORE.id()))] {
        move_to(pair, &dir);
        let checkpoint = dir.join("go-west-007.json");
        let text = fs::read_to_string(&checkpoint).expect("a checkpoint");
        let text = text.replace("go-west-001", "go-west-007");
        fs::write(&checkpoint, text).expect("a checkpoint");
    }
    let kept = files(&temp.0);
    let mut screen = temp.start(&search());
    for (profile, told) in [
        (VANILLA, "This is a game of RT3 1.06."),
        (CORE, "This is a game of RT3 1.05,"),
    ] {
        change(&mut screen, profile);
        let games = screen.games();
        assert_eq!(games.len(), 2);
        let odd = games.iter().find(|game| game.pair.name.ends_with("007"));
        let why = odd.expect("listed").about.clone().expect_err("refused");
        assert!(why.contains(told), "{why}");
    }
    let now = files(&temp.0);
    for (path, bytes) in kept {
        assert_eq!(now[&path], bytes, "{}", path.display());
    }
}

/// The data of the installation changes while a game of it is open: Reopen is
/// refused, the game stays as it is, and it reopens once the data is back.
#[test]
fn a_refused_reopen_leaves_the_running_game() {
    let Some(core) = home(CORE) else { return };
    let temp = Temp::new();
    let root = temp.0.join("game");
    for folder in [
        "Data/CargoTypes",
        "Data/BuildingTypes",
        "Data/EngineTypes",
        "Data/PopTopExtraContent",
        "maps",
    ] {
        fs::create_dir_all(root.join(folder)).expect("a folder");
        for entry in fs::read_dir(core.join(folder)).expect("a folder") {
            let name = entry.expect("a file").file_name();
            if folder != "maps" || name == "Go West!.gmp" {
                let file = Path::new(folder).join(name);
                fs::copy(core.join(&file), root.join(&file)).expect("copied");
            }
        }
    }
    let search = Search {
        path: Some(root.clone()),
        profile: Some(CORE),
        ..Search::default()
    };
    let mut screen = temp.start(&search);
    let started = click(&mut screen, Target::Sandbox);
    let (mut window, _) = played(started.unwrap_or_else(|| panic!("{:?}", screen.words())));
    window.click_control(Control::Start, 100);
    window.host.advance(12);
    window.click_control(Control::Save, 200);
    let digest = window.host.session().state_digest();

    let cargo = root.join("Data/CargoTypes/Coal.cty");
    let old = fs::read(&cargo).expect("a cargo");
    let mut new = old.clone();
    new[30] ^= 1;
    fs::write(&cargo, new).expect("written");
    let kept = files(&temp.saves());
    window.click_control(Control::Reopen, 300);
    let files_state = window.host.chrome_state(true).files.expect("kept");
    assert!(!files_state.ok, "{files_state:?}");
    assert_eq!(files_state.profile, CORE);
    assert_eq!(window.host.session().state_digest(), digest);
    assert_eq!(files(&temp.saves()), kept);
    window.host.advance(3);
    window.click_control(Control::Save, 400);
    let digest = window.host.session().state_digest();

    fs::write(&cargo, old).expect("written");
    window.click_control(Control::Reopen, 500);
    let files_state = window.host.chrome_state(true).files.expect("kept");
    assert!(files_state.ok, "{files_state:?}");
    assert_eq!(window.host.session().state_digest(), digest);
}

/// The window's models are those of the data that is played: every locomotive
/// and every new building of the full patch is found and drawn as itself.
#[test]
fn the_full_patch_is_drawn_with_its_own_models() {
    let (Some(vanilla), Some(full)) = (home(VANILLA), home(FULL)) else {
        return;
    };
    let source = |profile: Profile, home: &Path| {
        let run = rt3ctl::profile::Choice::of(profile);
        run.open(Some(home.to_path_buf())).expect("an installation")
    };
    let (old, new) = (source(VANILLA, &vanilla), source(FULL, &full));
    let (old, new) = (old.catalogue().unwrap(), new.catalogue().unwrap());
    let added: Vec<String> = (new.buildings.iter())
        .filter(|(file, _)| old.buildings.iter().all(|(other, _)| other != file))
        .map(|(_, record)| record.names[2].clone())
        .collect();
    assert_eq!(added.len(), 10);
    let assets = Assets::load(&full, &added).expect("its models");
    let missing: Vec<&String> = (added.iter())
        .filter(|name| !assets.buildings.knows(name))
        .collect();
    assert_eq!(missing, Vec::<&String>::new(), "buildings without a model");
    let engines = |catalogue: &rt3_kit::catalogue::Catalogue| -> Vec<String> {
        let files = catalogue.locomotives.iter();
        files.map(|(file, _)| file.to_lowercase()).collect()
    };
    let known = engines(old);
    let fresh: Vec<String> = (engines(new).into_iter())
        .filter(|file| !known.contains(file))
        .collect();
    assert_eq!(fresh.len(), 19);
    let names = fresh.iter().map(|file| file.trim_end_matches(".lco"));
    let undrawn: Vec<&str> = names
        .filter(|name| assets.vehicle(name).is_none())
        .collect();
    assert_eq!(undrawn, Vec::<&str>::new(), "locomotives without a model");
}

/// The full patch's installation with a *Germantown* whose lists have three of
/// its industries. No shipped map names one, so none has a new cargo either.
fn with_new_industries(temp: &Temp, full: &Path) -> PathBuf {
    let root = temp.0.join("game");
    fs::create_dir_all(root.join("maps")).expect("a folder");
    let data = full.canonicalize().expect("a folder").join("Data");
    link(&data, &root.join("Data"));
    let map = |name: &str| fs::read(full.join("maps").join(name)).expect("a map");
    fs::write(root.join("maps/Go West!.gmp"), map("Go West!.gmp")).expect("written");
    let mut bytes = map("Germantown.gmp");
    for (old, new) in [
        ("Iron Mine", "OreMine"),
        ("Coal Mine", "Quarry"),
        ("Tool And Die", "Furnace"),
    ] {
        let old = [old.as_bytes(), &[0]].concat();
        let mut new = new.as_bytes().to_vec();
        new.resize(old.len(), 0);
        while let Some(at) = bytes.windows(old.len()).position(|part| part == old) {
            bytes[at..at + old.len()].copy_from_slice(&new);
        }
    }
    fs::write(root.join("maps/Germantown.gmp"), bytes).expect("written");
    root
}

/// No number of the language file stands before a name the player reads, where
/// the patch's cargoes are made, wait, are carried and are chosen.
#[test]
fn new_cargoes_are_words() {
    use rt3play::chrome::List;
    const ROCK: &str = "~4513Rock";
    const WARES: &str = "~4465Ceramics";
    let Some(full) = home(FULL) else { return };
    let temp = Temp::new();
    let search = Search {
        profile: Some(FULL),
        path: Some(with_new_industries(&temp, &full)),
        ..Search::default()
    };
    let numbered = |text: &str| {
        let mut after = text.split('~').skip(1);
        after.any(|rest| rest.len() > 4 && rest.bytes().take(4).all(|byte| byte.is_ascii_digit()))
    };
    assert!(numbered("a ~4505Ore") && !numbered("Ore ~ 4505"));
    let mut screen = temp.start(&search);
    while !label(&screen, Target::New).ends_with("Germantown") {
        another(&mut screen);
    }
    let started = click(&mut screen, Target::Sandbox);
    let (mut window, _) = played(started.unwrap_or_else(|| panic!("{:?}", screen.words())));
    window.click_control(Control::Start, 100);
    window.read_on(150);

    // A station where rock is broken and burnt to ceramics, and one in the town nearest to it.
    let mine = window.host.session().richest(ROCK, 1, |_| true)[0];
    window.host.look_at(mine);
    for t in 0..2 {
        window.click_control(Control::Camera(rt3play::chrome::Camera::ZoomIn), 160 + t);
    }
    settle(&mut window, 180);
    shot(&window.frame(), "new-industry");
    let away = |at: &[f64; 2]| distance(*at, mine);
    // One of the patch's industries stands there: it is in the picture above.
    let industries = window.host.session().industries().into_iter();
    let mut near = industries.filter(|one| away(&one.at) < 600.0);
    assert!(near.any(|one| one.kind == "Furnace"));
    let places = window.host.session().places().iter().map(|place| place.at);
    let town = places.filter(|at| away(at) > 900.0);
    let town = town
        .min_by(|a, b| away(a).total_cmp(&away(b)))
        .expect("a town");
    window.click_control(Control::Tool(Tool::Station), 200);
    for at in [mine, town] {
        window.host.look_at(at);
        settle(&mut window, 900);
        let pixel = in_view(&window, at, true);
        window.click(pixel, 1_000);
    }
    window.click_control(Control::Tool(Tool::Track), 1_200);
    window.click_control(Control::Route, 1_300);
    window.click_control(Control::Tool(Tool::Train), 1_400);
    window.click_control(Control::Buy, 1_500);
    let stations = built(&window);
    for station in &stations {
        window.click_control(Control::AddStop(*station), 1_600);
    }
    window.click_control(Control::Dispatch, 1_700);
    settle(&mut window, 1_750);

    // Named by its button, the order has the whole name.
    window.click_control(Control::List(List::Trains), 1_800);
    settle(&mut window, 1_850);
    if window.chrome.rect_of(Control::TakesOn).is_none() {
        let train = window.host.session().trains()[0].id;
        window.click_control(Control::Train(train), 1_900);
        settle(&mut window, 1_950);
    }
    window.click_control(Control::TakesOn, 2_000);
    settle(&mut window, 2_050);
    let choice = window.host.railway().choice.expect("a choice");
    let index = choice.cargo.iter().position(|one| one == WARES);
    let wares = Control::TakeNamed(index.expect("ceramics are traded"));
    for (control, _) in window.chrome.controls() {
        let label = window.chrome.label_of(control).expect("it is shown");
        assert!(!numbered(&label), "{label}");
    }
    while window.chrome.rect_of(wares).is_none() {
        window.click_control(Control::CargoScroll(6), 2_100);
        settle(&mut window, 2_150);
    }
    assert_eq!(window.chrome.label_of(wares).as_deref(), Some("Ceramics"));
    window.click_control(wares, 2_200);
    settle(&mut window, 2_250);
    shot(&window.frame(), "new-cargo-choice");
    let named = window.host.session().trains()[0].choices.cloned();
    let all = named.expect("choices").all;
    assert_eq!(all, CargoChoice::Named(vec![WARES.to_string()]));
    let takes = window.host.railway().takes.expect("words");
    assert!(takes.contains("ceramics") && !numbered(&takes), "{takes}");
    window.click_control(Control::LeaveCargo, 2_300);

    // The map of a cargo has their names on its buttons.
    window.click_control(Control::List(List::Cargoes), 2_400);
    settle(&mut window, 2_450);
    let labels: Vec<String> = (window.chrome.controls().into_iter())
        .filter(|(control, _)| matches!(control, Control::MapCargo(_)))
        .filter_map(|(control, _)| window.chrome.label_of(control))
        .collect();
    assert!(labels.iter().any(|label| label == "Ceramics"), "{labels:?}");
    assert!(!labels.iter().any(|label| numbered(label)), "{labels:?}");

    // What it carries: aboard, in the station's table and in the ledger.
    let mut seen = Vec::new();
    for tick in 0..400 {
        window.host.advance(1);
        let trains = window.host.railway().trains;
        seen.extend(trains.into_iter().map(|train| train.load));
        if tick % 100 == 0 {
            window.read_on(3_000);
        }
    }
    assert!(
        seen.iter().any(|load| load.ends_with(" Ceramics")),
        "{seen:?}"
    );
    assert!(!seen.iter().any(|load| numbered(load)));
    window
        .host
        .read_ledger(Some(rt3play::railway::LedgerPage::Accounts));
    let mut railway = window.host.railway();
    assert!(railway.ledger.iter().any(|row| row.name == "Ceramics"));
    let mut shown = Vec::new();
    for station in stations {
        // The choice keeps the names orders use; its buttons are asked above.
        railway.choice = None;
        railway.cargo_names.clear();
        shown.push(format!("{railway:?}{:?}", window.host.chrome_state(true)));
        window.click_control(Control::List(List::Stations), 4_000);
        settle(&mut window, 4_050);
        window.click_control(Control::Station(station), 4_100);
        settle(&mut window, 4_150);
        railway = window.host.railway();
        shot(&window.frame(), &format!("new-cargo-station-{station}"));
        let goods = railway.goods.as_ref().expect("a table");
        assert!(!numbered(&format!("{goods:?}")), "{goods:?}");
    }
    assert!(shown.iter().all(|text| !numbered(text)), "{shown:?}");
}
