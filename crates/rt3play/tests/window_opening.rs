//! A long game is worked out beside the window (#391, `docs/evidence/open-time-v1.md`): the
//! screen says how far it is, the player can go back, what *Continue* offers is begun early,
//! and it is the same game with the same refusals. It needs `RT3_HOME` and skips without.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use common::{pointer, HEIGHT, WIDTH};
use rt3ctl::session_cmd::SessionStore;
use rt3play::launch::{Launcher, Pair, Play, Search, Shelf, Started, Target};
use rt3play::Projection;

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const PLAY: Play = Play {
    width: WIDTH,
    height: HEIGHT,
    projection: Projection::ThreeD,
    boxes: true,
    profile: rt3_kit::profile::Profile::Vanilla105,
};

struct Ground {
    temp: Temp,
    home: PathBuf,
    games: Vec<Pair>,
}

/// Two kept games of some years each, the first the newer one, with their notes.
fn ground(tag: &str) -> Option<Ground> {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping");
        return None;
    };
    let temp = std::env::temp_dir().join(format!("rt3play-opening-{tag}-{}", std::process::id()));
    fs::create_dir_all(&temp).expect("a folder");
    let temp = Temp(temp);
    let shelf = Shelf::new(temp.0.clone(), "the saves folder".to_string());
    let mut games = Vec::new();
    for (map, years, hours) in [("Eastern Canada", 4, 1), ("Louisiana", 3, 2)] {
        let pair = shelf.create(&home, map, true).expect("a game");
        let open = SessionStore::open(
            pair.checkpoint.clone(),
            pair.log.clone(),
            Some(home.clone()),
        );
        let mut opened = open.unwrap_or_else(|refusal| panic!("{refusal}"));
        opened.session.step_ticks(years * 360);
        opened.store.save(&opened.session).expect("saved");
        pair.note(&opened.session).expect("noted");
        let file = fs::File::options().write(true).open(&pair.checkpoint);
        let then = SystemTime::now() - Duration::from_secs(hours * 3_600);
        file.expect("it").set_modified(then).expect("a time");
        games.push(pair);
    }
    Some(Ground { temp, home, games })
}

impl Ground {
    fn launcher(&self) -> Launcher {
        let shelf = Shelf::new(self.temp.0.clone(), "the saves folder".to_string());
        let search = Search {
            path: Some(self.home.clone()),
            ..Search::default()
        };
        Launcher::start((WIDTH, HEIGHT), Some(shelf), search, false)
    }

    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let all = fs::read_dir(&self.temp.0).expect("the folder");
        let read = all.map(|one| {
            let path = one.expect("a file").path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, fs::read(path).expect("read"))
        });
        read.collect()
    }

    fn digest(&self, game: usize) -> [u8; 32] {
        let pair = &self.games[game];
        let (checkpoint, log) = (pair.checkpoint.clone(), pair.log.clone());
        let opened = SessionStore::open(checkpoint, log, Some(self.home.clone()));
        let opened = opened.unwrap_or_else(|refusal| panic!("{refusal}"));
        opened.session.state_digest()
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

/// Frames as the window makes them, until the game is there or it failed.
fn wait(launcher: &mut Launcher) -> Option<Started> {
    let began = Instant::now();
    while launcher.opening().is_some() {
        if let Some(started) = launcher.go_on_opening(PLAY) {
            return Some(started);
        }
        assert!(began.elapsed() < Duration::from_secs(120), "it never ends");
        std::thread::sleep(Duration::from_millis(2));
    }
    None
}

#[test]
fn the_screen_goes_on_while_a_game_is_opened() {
    let Some(ground) = ground("goes-on") else {
        return;
    };
    let digest = ground.digest(0);
    let mut launcher = ground.launcher();
    click(&mut launcher, Target::Continue);
    let (mut frames, mut years) = (0, Vec::new());
    let (mut last, mut pictured) = (0.0, false);
    let started = loop {
        if let Some(started) = launcher.go_on_opening(PLAY) {
            break started;
        }
        let (part, year) = launcher.so_far().expect("it is worked out");
        assert!((last..=1.0).contains(&part), "it goes on");
        last = part;
        years.extend(year.filter(|year| years.last() != Some(year)));
        if part > 0.4 && !pictured {
            pictured = true;
            if let Some(folder) = std::env::var_os("RT3_ORIGINALS_FRAMES") {
                let path = PathBuf::from(folder).join("c-opening.png");
                fs::write(path, raster2d::png(&launcher.draw())).expect("written");
            }
        }
        frames += 1;
        std::thread::sleep(Duration::from_millis(2));
    };
    assert!(frames > 5, "the window was not held up");
    assert!(!years.is_empty() && years.is_sorted(), "{years:?}");
    assert_eq!(started.host.session().state_digest(), digest);
}

#[test]
fn what_continue_offers_is_begun_early_and_only_read() {
    let Some(ground) = ground("early") else {
        return;
    };
    let digests = [ground.digest(0), ground.digest(1)];
    let mut launcher = ground.launcher();
    let before = ground.files();
    launcher.begin_early();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        ground.files(),
        before,
        "nothing is written and nothing locked"
    );
    // Another is chosen: that one is begun, and it is the one that opens.
    click(&mut launcher, Target::Game(1));
    launcher.begin_early();
    assert_eq!(ground.files(), before);
    click(&mut launcher, Target::Continue);
    let started = wait(&mut launcher).unwrap_or_else(|| panic!("{:?}", launcher.words().0));
    assert_eq!(started.pair, ground.games[1]);
    assert_eq!(started.host.session().state_digest(), digests[1]);
    drop(started);

    // Back, and Continue again.
    let mut launcher = ground.launcher();
    click(&mut launcher, Target::Continue);
    assert!(launcher.go_on_opening(PLAY).is_none());
    click(&mut launcher, Target::Back);
    assert_eq!(launcher.opening(), None);
    launcher.begin_early();
    click(&mut launcher, Target::Continue);
    let started = wait(&mut launcher).unwrap_or_else(|| panic!("{:?}", launcher.words().0));
    assert_eq!(started.host.session().state_digest(), digests[0]);
}

#[test]
fn a_game_begun_early_that_is_not_the_same_any_more_is_opened_anew_or_refused() {
    let Some(ground) = ground("changed") else {
        return;
    };
    let pair = &ground.games[0];
    let mut launcher = ground.launcher();
    launcher.begin_early();
    std::thread::sleep(Duration::from_millis(100));
    // Another program plays it on.
    let open = || {
        let (checkpoint, log) = (pair.checkpoint.clone(), pair.log.clone());
        let opened = SessionStore::open(checkpoint, log, Some(ground.home.clone()));
        opened.unwrap_or_else(|refusal| panic!("{refusal}"))
    };
    let mut other = open();
    // As long as it has the game, the window says so at once.
    click(&mut launcher, Target::Continue);
    assert!(launcher.go_on_opening(PLAY).is_none());
    assert_eq!(launcher.opening(), None);
    assert!(
        launcher.words().0.contains("open in another window"),
        "{}",
        launcher.words().0
    );
    other.session.step_ticks(90);
    other.store.save(&other.session).expect("saved");
    let digest = other.session.state_digest();
    drop(other);
    click(&mut launcher, Target::Continue);
    let started = wait(&mut launcher).unwrap_or_else(|| panic!("{:?}", launcher.words().0));
    assert_eq!(
        started.host.session().state_digest(),
        digest,
        "what is kept now"
    );
    drop(started);

    // A changed file is refused as ever.
    let text = fs::read_to_string(&pair.checkpoint).expect("read");
    let mut launcher = ground.launcher();
    launcher.begin_early();
    // The clock stands anywhere: the map's question stops some of these games early.
    let damaged = text.replacen("\"tick\": ", "\"tick\": 9", 1);
    assert_ne!(damaged, text);
    fs::write(&pair.checkpoint, damaged).expect("written");
    click(&mut launcher, Target::Continue);
    assert!(wait(&mut launcher).is_none());
    assert!(
        launcher.words().0.contains("damaged"),
        "{}",
        launcher.words().0
    );
}
