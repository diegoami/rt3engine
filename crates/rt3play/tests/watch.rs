//! A kept game is watched in the window (#653): played from its first order to the very
//! state it was kept in, with the view on what is built, and only read. It needs `RT3_HOME`
//! and skips without; `RT3_WATCH` names a recording's folder for a whole game, and
//! `RT3_WATCH_PICTURES` a folder for pictures of it.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use client_core::view::ZoomLevel;
use client_core::Tool;
use rt3_kit::profile::Profile;
use rt3play::chrome::{Chrome, Control, List, Viewing};
use rt3play::clock::{SessionClock, Speed};
use rt3play::launch::{Play, Setup, Shelf, Shown, OFFERS};
use rt3play::skin::Skin;
use rt3play::store;
use rt3play::watch::{self, Watch, TICK_MS};
use rt3play::{HostKey, PointerState, Poll, Projection, SessionHost};

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn play(art: bool) -> Play {
    Play {
        width: 1024,
        height: 768,
        projection: Projection::ThreeD,
        boxes: !art,
        profile: Default::default(),
    }
}

/// A window that watches, and its time.
struct Seat {
    chrome: Chrome,
    host: SessionHost,
    clock: SessionClock,
    watch: Watch,
    now: u64,
}

impl Seat {
    fn at(checkpoint: &Path, log: &Path, home: &Path, art: bool) -> Seat {
        let play = play(art);
        let skin = Rc::new(Skin::of(Some(home), !art));
        let (checkpoint, log) = (checkpoint.to_path_buf(), log.to_path_buf());
        let opened = watch::open(checkpoint, log, Some(home.to_path_buf()), skin, play);
        let (chrome, host, watch) = opened.expect("it opens");
        Seat {
            chrome,
            host,
            clock: SessionClock::new(TICK_MS, false),
            watch,
            now: 1_000,
        }
    }

    fn poll(&mut self, pointer: PointerState, keys: Vec<HostKey>) {
        self.now += 16;
        let t_ms = self.now;
        let poll = Poll {
            pointer,
            keys,
            t_ms,
        };
        let state = watch::poll(
            &mut self.chrome,
            &mut self.host,
            &mut self.clock,
            &mut self.watch,
            &poll,
            false,
        );
        assert_eq!(state.message, None);
    }

    fn wait(&mut self, polls: usize) {
        for _ in 0..polls {
            self.poll(PointerState::default(), Vec::new());
        }
    }

    fn press(&mut self, (x, y): (f64, f64)) {
        let position = Some((x as f32, y as f32));
        for primary in [false, true, false] {
            let pointer = PointerState {
                position,
                primary,
                ..PointerState::default()
            };
            self.poll(pointer, Vec::new());
        }
    }

    fn click(&mut self, control: Control) {
        let place = self.chrome.rect_of(control);
        self.press(place.expect("it is there").centre());
    }

    fn finish(&mut self) {
        for _ in 0..2_000_000 {
            self.wait(1);
            if self.watch.over() || self.watch.failure().is_some() {
                break;
            }
        }
        assert_eq!(self.watch.failure(), None);
        assert!(self.watch.over());
    }

    fn picture(&mut self, name: &str) {
        let Some(folder) = std::env::var_os("RT3_WATCH_PICTURES").map(PathBuf::from) else {
            return;
        };
        self.now += 16;
        let poll = Poll {
            t_ms: self.now,
            ..Poll::default()
        };
        let state = watch::poll(
            &mut self.chrome,
            &mut self.host,
            &mut self.clock,
            &mut self.watch,
            &poll,
            false,
        );
        let frame = self
            .chrome
            .compose(&self.host.frame().expect("the world"), &state);
        fs::write(folder.join(name), raster2d::png(&frame)).expect("a picture");
    }
}

const PAIR: [(&str, &[u8]); 2] = [
    (
        "session.json",
        include_bytes!("../../../tools/fixtures/session-bridges-1/checkpoint.json"),
    ),
    (
        "orders.jsonl",
        include_bytes!("../../../tools/fixtures/session-bridges-1/orders.jsonl"),
    ),
];

/// A copy of the short game, and the installation.
fn kept(tag: &str) -> Option<(Temp, [PathBuf; 2], PathBuf)> {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping");
        return None;
    };
    let name = format!("rt3play-watch-{}-{tag}", std::process::id());
    let folder = Temp(std::env::temp_dir().join(name));
    fs::create_dir_all(&folder.0).expect("a folder");
    let pair = PAIR.map(|(name, bytes)| {
        // The log is found by the name the checkpoint keeps for it.
        let path = folder.0.join(name);
        fs::write(&path, bytes).expect("written");
        path
    });
    Some((folder, pair, home))
}

#[test]
fn a_watched_game_comes_to_the_state_it_was_kept_in_and_is_only_read() {
    let Some((folder, [checkpoint, log], home)) = kept("end") else {
        return;
    };
    let mut seat = Seat::at(&checkpoint, &log, &home, false);
    seat.wait(10);
    assert_eq!(seat.host.orders().len(), 0, "the map is seen first");
    seat.finish();
    assert_eq!(seat.host.orders().len(), 4);
    for (name, bytes) in PAIR {
        assert_eq!(fs::read(folder.0.join(name)).expect("it"), bytes);
    }
    let files = fs::read_dir(&folder.0).expect("it").count();
    assert_eq!(files, 2, "no lock is left");
}

#[test]
fn nothing_a_watcher_clicks_gives_an_order() {
    let Some((_folder, [checkpoint, log], home)) = kept("clicks") else {
        return;
    };
    let mut seat = Seat::at(&checkpoint, &log, &home, false);
    seat.wait(200);
    // Every control there is, with whatever each opens, and every key of a tool.
    for _ in 0..3 {
        for (control, _) in seat.chrome.controls() {
            if control == Control::Quit || seat.chrome.rect_of(control).is_none() {
                continue;
            }
            seat.click(control);
        }
    }
    for list in [List::Stations, List::Trains, List::Industry] {
        if seat.chrome.rect_of(Control::List(list)).is_some() {
            seat.click(Control::List(list));
        }
        for (control, _) in seat.chrome.controls() {
            if control != Control::Quit && seat.chrome.rect_of(control).is_some() {
                seat.click(control);
            }
        }
    }
    let keys = [
        HostKey::Undo,
        HostKey::Tool(Tool::Track),
        HostKey::Tool(Tool::Station),
        HostKey::RouteObjective,
        HostKey::TurnStation(1),
        HostKey::Enter,
    ];
    seat.poll(PointerState::default(), keys.to_vec());
    assert_eq!(seat.host.core().tool(), Tool::Select);
    let v = seat.chrome.viewport();
    for (x, y) in [(0.3, 0.5), (0.5, 0.6), (0.7, 0.8)] {
        seat.press((v.x as f64 + x * v.w as f64, v.y as f64 + y * v.h as f64));
    }
    seat.clock.run(Speed::Normal, seat.now);
    seat.finish();
    assert_eq!(seat.host.orders().len(), 4);
}

#[test]
fn the_view_goes_along_until_it_is_taken_and_again_when_it_is_given_back() {
    let Some((_folder, [checkpoint, log], home)) = kept("view") else {
        return;
    };
    let mut seat = Seat::at(&checkpoint, &log, &home, false);
    let start = seat.host.view().centre();
    while seat.host.orders().is_empty() {
        seat.wait(1);
    }
    seat.wait(60);
    assert_ne!(seat.host.view().centre(), start, "it goes to what is built");
    assert_eq!(seat.chrome.rect_of(Control::Watch(Viewing::Along)), None);

    seat.poll(PointerState::default(), vec![HostKey::Left; 5]);
    assert!(seat.watch.by_hand());
    // It runs out after the hand.
    seat.wait(60);
    let mine = seat.host.view().centre();
    seat.wait(100);
    assert_eq!(seat.host.view().centre(), mine, "it stays where it was put");
    // A drag turns it with each pixel, as in a game of one's own.
    let mut last = seat.host.yaw_degrees();
    let before = last;
    let v = seat.chrome.viewport();
    let (x, y) = ((v.x + v.w / 3) as f32, (v.y + v.h / 2) as f32);
    for step in 0..60 {
        let held = PointerState {
            position: Some((x + step as f32, y)),
            secondary: step > 0,
            ..PointerState::default()
        };
        seat.poll(held, Vec::new());
        let now = seat.host.yaw_degrees();
        assert!((0.0..0.4).contains(&(last - now)), "{last} to {now}");
        last = now;
    }
    assert!(before - last > 10.0, "{before} to {last}");
    seat.wait(60);
    seat.click(Control::Watch(Viewing::Along));
    assert!(!seat.watch.by_hand());
    assert_ne!(seat.host.view().centre(), mine);
}

/// A window that is made another size shows the same game, laid out anew.
#[test]
fn a_watched_game_goes_on_in_a_window_of_any_size() {
    let Some((_folder, [checkpoint, log], home)) = kept("size") else {
        return;
    };
    let mut seat = Seat::at(&checkpoint, &log, &home, true);
    for size in [(1920, 1080), (640, 480), (2560, 1440), (1024, 768)] {
        seat.wait(60);
        rt3play::launch::resize(&mut seat.chrome, &mut seat.host, size);
        seat.wait(1);
        let world = seat.host.frame().expect("the world");
        let v = seat.chrome.viewport();
        assert_eq!(
            (i64::from(world.width), i64::from(world.height)),
            (v.w, v.h)
        );
        assert_eq!(v.w, i64::from(size.0));
        // The strip and its pane reach to the window's end, folded or not.
        let line = seat.chrome.rect_of(Control::Fold(false)).expect("a line");
        assert!(line.right() > v.w * 95 / 100, "{size:?}: {line:?}");
        let state = seat.host.chrome_state(false);
        let frame = seat.chrome.compose(&world, &state);
        assert_eq!((frame.width, frame.height), size);
        seat.click(Control::Fold(false));
        assert!(seat.chrome.viewport().h < v.h, "the pane takes room");
        let pane = seat.chrome.rect_of(Control::News).expect("a button");
        assert!(pane.right() > v.w * 95 / 100, "{size:?}: {pane:?}");
        for (control, rect) in seat.chrome.controls() {
            let inside = rect.x >= 0 && rect.right() <= v.w && rect.bottom() <= size.1 as i64;
            assert!(inside, "{size:?} {control:?} {rect:?}");
        }
        seat.click(Control::Fold(true));
        assert_eq!(seat.chrome.viewport(), v);
        assert_eq!(seat.chrome.rect_of(Control::News), None);
    }
    seat.finish();
}

/// What is built is seen from near: the view goes along the line, and the game waits.
#[test]
fn the_view_goes_near_to_what_is_built() {
    let Some((_folder, [checkpoint, log], home)) = kept("near") else {
        return;
    };
    let mut seat = Seat::at(&checkpoint, &log, &home, false);
    let far = seat.host.view().zoom_level();
    let (mut nearest, mut held, mut lenses) = (far, 0, 0);
    let mut before = seat.host.view().centre();
    while !seat.watch.over() {
        let tick = seat.host.session().tick();
        seat.wait(1);
        let view = *seat.host.view();
        let moved = view.centre() != before;
        before = view.centre();
        // It stands still, and the view moves along what was built.
        let near = view.zoom_level() > far;
        held += usize::from(near && moved && seat.host.session().tick() == tick);
        nearest = nearest.max(view.zoom_level());
        lenses += usize::from(seat.host.lens() > 1.0);
    }
    assert!(nearest >= ZoomLevel::Close, "{nearest:?}");
    assert!(held > 100, "{held}");
    assert!(lenses > 10, "it comes near by and by: {lenses}");
}

/// The corner does not run ahead of the view: a line stands there once it is told of, and
/// everything that the corner is for has stood in it, in its order.
#[test]
fn the_corner_waits_for_the_view() {
    let Some((_folder, [checkpoint, log], home)) = kept("corner") else {
        return;
    };
    let mut seat = Seat::at(&checkpoint, &log, &home, false);
    let track = "Track from Green Bay to Sheboygan";
    let (mut stood, mut held): (Vec<String>, usize) = (Vec::new(), 0);
    while !seat.watch.over() {
        seat.wait(1);
        let fresh = seat.chrome.latest().into_iter();
        let fresh: Vec<String> = fresh.filter(|words| !stood.contains(words)).collect();
        if fresh.iter().any(|words| words == track) {
            let told = seat.chrome.watching().expect("a bar").line.clone();
            assert!(told.starts_with(track), "the view is on {told:?}");
        }
        stood.extend(fresh);
        let log = seat.host.log();
        let built = log.borrow().events().iter().any(|one| one.words == track);
        held += usize::from(built && !stood.iter().any(|words| words == track));
    }
    assert!(held > 20, "it waited: {held}");
    let all = [
        "A station at Green Bay",
        "A station at Sheboygan",
        track,
        "New locomotive: Firefly 2-2-2 for $70K",
    ];
    assert_eq!(stood, all, "nothing is lost");
}

#[test]
fn a_watcher_pauses_and_changes_the_speed() {
    let Some((_folder, [checkpoint, log], home)) = kept("speed") else {
        return;
    };
    let mut seat = Seat::at(&checkpoint, &log, &home, false);
    seat.wait(30);
    seat.click(Control::Watch(Viewing::Pause));
    let tick = seat.host.session().tick();
    let orders = seat.host.orders().len();
    seat.wait(500);
    assert_eq!(seat.host.session().tick(), tick);
    assert_eq!(seat.host.orders().len(), orders, "orders wait too");
    assert!(seat.chrome.watching().expect("a bar").paused);

    seat.click(Control::Watch(Viewing::Faster));
    assert!(!seat.clock.paused());
    assert_eq!(seat.clock.speed(), Speed::Fast);
    seat.click(Control::Watch(Viewing::Faster));
    seat.click(Control::Watch(Viewing::Faster));
    assert_eq!(seat.clock.speed(), Speed::VeryFast);
    seat.click(Control::Watch(Viewing::Slower));
    assert_eq!(seat.clock.speed(), Speed::Fast);
}

/// A game that somebody shared is watched from its one file, and taken over.
#[test]
fn a_shared_file_is_watched_and_nothing_is_left_of_it() {
    let Some((folder, [checkpoint, _], home)) = kept("shared") else {
        return;
    };
    let game = rt3ctl::share::Shared::read(&checkpoint).expect("it can be shared");
    let file = folder.0.join("win.rt3game");
    fs::write(&file, game.to_bytes()).expect("written");
    let open = |home: &Path| {
        let skin = Rc::new(Skin::plain());
        watch::open_any(&file, Some(home.to_path_buf()), skin, play(false))
    };
    let (chrome, host, watch) = open(&home).expect("it opens");
    let mut seat = Seat {
        chrome,
        host,
        clock: SessionClock::new(TICK_MS, false),
        watch,
        now: 1_000,
    };
    seat.finish();
    let shelf = Shelf::new(folder.0.join("saves"), "the folder".to_string());
    let digest = seat.host.session().state_digest();
    let mut shown = Shown {
        chrome: seat.chrome,
        host: seat.host,
        watch: seat.watch,
        pair: None,
    };
    let mine = shelf.hand_over(&home, &mut shown).expect("a new game");
    drop(shown);
    let view = rt3play::window::opening_view;
    let files = (mine.checkpoint.clone(), mine.log.clone());
    let again = store::open_declared(files.0, files.1, Some(home), view, 640, 480);
    assert_eq!(again.expect("it opens").session().state_digest(), digest);

    // Another installation: its maps are not those the game was played on.
    let other = folder.0.join("other");
    fs::create_dir_all(other.join("maps")).expect("a folder");
    let refused = open(&other).expect_err("no such map");
    assert!(
        refused.contains("Your installation does not have this game's map"),
        "{refused}"
    );
    let session: String = fs::read_to_string(&checkpoint).expect("it");
    let name = session
        .split("\"map\": \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next());
    let map = format!("{}.gmp", name.expect("a map"));
    fs::write(other.join("maps").join(map), b"another map").expect("written");
    let refused = open(&other).expect_err("another map");
    assert!(
        refused.contains("Your installation has other maps"),
        "{refused}"
    );
}

/// A shared game of another edition or another version is refused in plain words, before any
/// installation is read.
#[test]
fn a_shared_file_of_another_edition_or_version_says_so() {
    const SESSION: &str = include_str!("../../../tools/fixtures/session-bridges-1/checkpoint.json");
    const ORDERS: &str = include_str!("../../../tools/fixtures/session-bridges-1/orders.jsonl");
    let folder = std::env::temp_dir().join(format!("rt3play-editions-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a folder");
    let refused = |name: &str, session: &str, profile: Profile| {
        let game = folder.join(format!("{name}.json"));
        fs::write(&game, session).expect("written");
        fs::write(folder.join(format!("{name}.orders.jsonl")), ORDERS).expect("written");
        let how = Play {
            profile,
            ..play(false)
        };
        watch::open_any(&game, None, Rc::new(Skin::plain()), how).expect_err("it is refused")
    };
    let words = refused("edition", SESSION, Profile::Community106);
    assert!(
        words.starts_with("This game was played with RT3 1.05."),
        "{words}"
    );
    assert!(words.contains("--profile"), "{words}");
    let other = SESSION.replace("\"version\": 1\n", "\"version\": 99\n");
    assert_ne!(other, SESSION);
    let words = refused("version", &other, Profile::Vanilla105);
    assert!(
        words.starts_with("This game was played with another version of rt3engine."),
        "{words}"
    );
    fs::remove_dir_all(&folder).expect("removed");
}

/// Taken over while the view flies to a line that is not shown yet, the game is seen as it is.
#[test]
fn a_game_that_is_taken_over_is_seen_whole() {
    let Some((folder, [checkpoint, log], home)) = kept("whole") else {
        return;
    };
    let mut seat = Seat::at(&checkpoint, &log, &home, false);
    while !(seat.host.lens() > 1.0 && seat.host.leaves_out()) {
        seat.wait(1);
        assert!(!seat.watch.over(), "it flies to a line");
    }
    let shelf = Shelf::new(folder.0.join("saves"), "the folder".to_string());
    let mut shown = Shown {
        chrome: seat.chrome,
        host: seat.host,
        watch: seat.watch,
        pair: None,
    };
    shelf.hand_over(&home, &mut shown).expect("a new game");
    assert_eq!(shown.host.lens(), 1.0);
    assert!(!shown.host.leaves_out());
    let next = shown.host.guide().next;
    assert!(!next.is_empty(), "who plays is told what to do next");
}

/// Taken over in the middle: a recording is played on as a game of its own, by hand.
#[test]
fn a_recording_is_taken_over_as_a_new_game_and_stays_as_it_was() {
    let Some((folder, [checkpoint, log], home)) = kept("over") else {
        return;
    };
    let shelf = Shelf::new(folder.0.join("saves"), "the folder".to_string());
    let mut seat = Seat::at(&checkpoint, &log, &home, false);
    while seat.host.orders().len() < 2 {
        seat.wait(1);
    }
    assert!(!seat.watch.asks_for_it());
    seat.click(Control::Watch(Viewing::TakeOver));
    assert!(seat.watch.asks_for_it());
    assert!(!seat.watch.asks_for_it(), "once");
    let (orders, digest) = (
        seat.host.orders().to_vec(),
        seat.host.session().state_digest(),
    );
    assert!(!seat.watch.over(), "in the middle");
    let Seat {
        chrome,
        host,
        watch,
        ..
    } = seat;
    let mut shown = Shown {
        chrome,
        host,
        watch,
        pair: None,
    };
    let pair = shelf.hand_over(&home, &mut shown).expect("a new game");
    let Shown {
        mut chrome,
        mut host,
        ..
    } = shown;
    assert_eq!(host.session().state_digest(), digest);
    assert!(chrome.watching().is_none());

    // It is the player's: an order is given in the window, and it is kept.
    let mut clock = SessionClock::new(500, true);
    let mut poll = |chrome: &mut Chrome, host: &mut SessionHost, keys: Vec<HostKey>| {
        let poll = Poll {
            keys,
            ..Poll::default()
        };
        rt3play::window::poll(chrome, host, &mut clock, &poll, &mut |_| false)
    };
    poll(&mut chrome, &mut host, vec![HostKey::Tool(Tool::Station)]);
    assert_eq!(host.core().tool(), Tool::Station);
    host.advance(3);
    let before = host.orders().len();
    host.undo().expect("the last build is taken back");
    assert_eq!(host.orders().len(), before + 1);
    host.save().expect("kept");
    let mine = host.session().state_digest();
    drop(host);
    let view = rt3play::window::opening_view;
    let files = (pair.checkpoint.clone(), pair.log.clone());
    let again = store::open_declared(files.0, files.1, Some(home.clone()), view, 640, 480);
    let again = again.expect("it opens");
    assert_eq!(again.session().state_digest(), mine);
    assert_eq!(again.orders()[..orders.len()], orders[..]);
    for (name, bytes) in PAIR {
        assert_eq!(fs::read(folder.0.join(name)).expect("it"), bytes);
    }
}

/// The bot plays while it is watched, to the very state it comes to alone, and what was
/// watched is a kept game.
/// What the log of a game says.
fn logged(host: &SessionHost) -> Vec<String> {
    let log = host.log();
    let log = log.borrow();
    let words = log.events().iter().map(|one| {
        let when = one.when();
        format!(
            "{} {when}: {}. {} {:?}",
            one.tick, one.words, one.why, one.at
        )
    });
    words.collect()
}

fn the_bot_plays(map: &'static str, seed: u64, months: Option<u32>) -> Option<Vec<String>> {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping");
        return None;
    };
    let name = format!("rt3play-live-{}-{seed}", std::process::id());
    let folder = Temp(std::env::temp_dir().join(name));
    let shelf = Shelf::new(folder.0.clone(), "the folder".to_string());
    let setup = Setup {
        map,
        level: Default::default(),
        computer_players: 0,
        start_year: None,
        seed,
    };
    let skin = Rc::new(Skin::plain());
    let shown = shelf.let_the_bot_play(&home, setup, skin, play(false));
    let Shown {
        chrome,
        host,
        watch,
        pair,
    } = shown.expect("a game of the bot's");
    let pair = pair.expect("it is kept");
    let start = host.session().clone();
    let mut seat = Seat {
        chrome,
        host,
        clock: SessionClock::new(TICK_MS, false),
        watch,
        now: 1_000,
    };
    seat.clock.run(Speed::VeryFast, seat.now);
    let until = |host: &SessionHost| months.is_some_and(|last| host.session().month() >= last);
    while !seat.watch.over() && !until(&seat.host) {
        let before = seat.host.session().tick();
        seat.wait(1);
        assert_eq!(seat.watch.failure(), None);
        if seat.host.session().tick() == before {
            // The window has come up to the bot, or shows a new line.
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    if months.is_some() {
        // Taken over, the same game goes on without the bot.
        let mut shown = Shown {
            chrome: seat.chrome,
            host: seat.host,
            watch: seat.watch,
            pair: Some(pair.clone()),
        };
        let mine = shelf.hand_over(&home, &mut shown).expect("it is mine");
        assert_eq!(mine, pair);
        (seat.chrome, seat.host, seat.watch) = (shown.chrome, shown.host, shown.watch);
    }
    seat.watch.keep(&mut seat.host).expect("kept");
    let watched = seat.host.session().state_digest();
    let orders = seat.host.orders().to_vec();
    assert!(!orders.is_empty(), "the bot builds");
    let logged = logged(&seat.host);
    assert!(logged.len() > 5, "{logged:?}");
    drop(seat);

    // The same start without a window.
    let last = months.unwrap_or(u32::MAX);
    let mut listen =
        |session: &engine::session::Session, _: &rt3ctl::diary::Diary| session.month() <= last;
    let (alone, _) = rt3ctl::player::bot(start, map, seed, &mut listen).expect("it plays");
    assert_eq!(orders[..], alone.orders()[..orders.len()]);
    if months.is_none() {
        assert_eq!(watched, alone.state_digest());
        assert_eq!(orders.len(), alone.orders().len());
        // One of the list is the game that the list means.
        let list = include_str!("../../../docs/evidence/bot-trials/worth-watching.tsv");
        let begins = format!("{map}\t{seed}\t");
        if let Some(line) = list.lines().find(|line| line.starts_with(&begins)) {
            let hex = watched.iter().map(|byte| format!("{byte:02x}"));
            assert_eq!(line.rsplit('\t').next(), Some(&*hex.collect::<String>()));
        }
    }

    // It is there again, and can be watched again with what the bot wrote.
    let (checkpoint, log) = (pair.checkpoint.clone(), pair.log.clone());
    assert!(!rt3ctl::diary::beside(&checkpoint).is_empty());
    let view = rt3play::window::opening_view;
    let (files, root) = ((checkpoint.clone(), log.clone()), Some(home.clone()));
    let again = store::open_declared(files.0, files.1, root, view, 640, 480);
    let again = again.expect("it opens");
    assert_eq!(again.session().state_digest(), watched);
    // Its log goes back to the beginning, and says the same with the same reasons.
    assert_eq!(self::logged(&again), logged);
    drop(again);
    let mut seat = Seat::at(&checkpoint, &log, &home, false);
    seat.wait(1);
    assert_eq!(seat.watch.failure(), None);
    assert_eq!(shelf.games(None).len(), 1, "the diary is no game");
    Some(logged)
}

#[test]
fn the_bot_is_watched_and_the_window_closed_in_the_middle() {
    the_bot_plays("Italy", 11, Some(8));
}

/// Storms and breakdowns come within a month. The log has them on their day while one watches,
/// and on the same day after the game was opened again.
#[test]
fn a_storm_has_the_same_day_in_a_game_that_is_opened_again() {
    let Some(logged) = the_bot_plays("South East USA", 301, Some(21)) else {
        return;
    };
    for words in ["A storm", "The storm is over", "has broken down"] {
        let mut told = logged.iter().filter(|line| line.contains(words));
        let within = told.any(|line| {
            let tick = line.split(' ').next().and_then(|tick| tick.parse().ok());
            tick.is_some_and(|tick: u64| !tick.is_multiple_of(30))
        });
        assert!(within, "{words}: {logged:?}");
    }
}

/// A whole game, where `RT3_WATCH_BOT` names a scenario of the launcher's list, and
/// `RT3_WATCH_SEED` its number if it is not 12.
#[test]
fn a_whole_game_of_the_bots_ends_as_it_does_alone() {
    let Ok(map) = std::env::var("RT3_WATCH_BOT") else {
        eprintln!("RT3_WATCH_BOT unset; skipping");
        return;
    };
    let offer = OFFERS.iter().find(|offer| offer.map == map);
    let seed = std::env::var("RT3_WATCH_SEED").map_or(12, |seed| seed.parse().expect("a number"));
    the_bot_plays(offer.expect("a scenario").map, seed, None);
}

/// A whole game of the bot's, with its diary, where one is named.
#[test]
fn a_whole_recording_comes_to_its_end() {
    let (Some(home), Some(folder)) = (
        std::env::var_os("RT3_HOME").map(PathBuf::from),
        std::env::var_os("RT3_WATCH").map(PathBuf::from),
    ) else {
        eprintln!("RT3_HOME or RT3_WATCH unset; skipping");
        return;
    };
    let (checkpoint, log) = (folder.join("session.json"), folder.join("orders.jsonl"));
    let mut seat = Seat::at(&checkpoint, &log, &home, true);
    seat.wait(150);
    seat.picture("1-begins.png");
    seat.wait(900);
    seat.picture("2-watching.png");
    while seat.host.session().month() < 48 {
        seat.wait(1);
    }
    seat.picture("3-later.png");
    seat.poll(PointerState::default(), vec![HostKey::Left; 5]);
    seat.click(Control::Watch(Viewing::Faster));
    seat.click(Control::List(List::Trains));
    seat.wait(60);
    seat.picture("4-by-hand.png");
    seat.click(Control::Tool(Tool::Select));
    seat.click(Control::Watch(Viewing::Along));
    seat.click(Control::Watch(Viewing::Faster));
    seat.finish();
    seat.wait(100);
    seat.picture("5-end.png");
}

/// A train that was just bought is ridden beside from near as it leaves, slower than the game
/// goes, and what was done is told in one line.
#[test]
fn the_view_rides_beside_a_new_train_as_it_leaves() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping");
        return;
    };
    let name = format!("rt3play-watch-{}-ride", std::process::id());
    let folder = Temp(std::env::temp_dir().join(name));
    let shelf = Shelf::new(folder.0.clone(), "the folder".to_string());
    let setup = Setup {
        map: "Britain",
        level: Default::default(),
        computer_players: 0,
        start_year: None,
        seed: 7,
    };
    let skin = Rc::new(Skin::plain());
    let shown = shelf.let_the_bot_play(&home, setup, skin, play(false));
    let mut shown = shown.expect("a game of the bot's");
    let mut clock = SessionClock::new(TICK_MS, false);
    let (mut now, mut said, mut rides) = (1_000, Vec::new(), Vec::new());
    while rides.len() < 60 {
        now += 16;
        assert!(now < 600_000, "no train leaves: {said:?}");
        let poll = Poll {
            t_ms: now,
            ..Poll::default()
        };
        shown.poll(&mut clock, &poll, false);
        assert_eq!(shown.watch.failure(), None);
        if shown.host.orders().is_empty() {
            // The bot thinks.
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let line = shown.chrome.watching().expect("a line").line.clone();
        if line.contains(" leaves ") {
            let tick = shown.host.session().tick();
            rides.push((shown.host.view().centre(), tick));
            assert_eq!(shown.host.view().zoom_level(), ZoomLevel::Street);
        }
        if said.last() != Some(&line) {
            said.push(line);
        }
    }
    let (first, last) = (rides[0], rides[rides.len() - 1]);
    assert_ne!(first.0, last.0, "the view goes with the train");
    let ticks = last.1 - first.1;
    assert!(ticks < 60 * 16 / TICK_MS, "{ticks} ticks in a second");
    // Whatever else it buys, its train is told after the line it is for, and then leaves.
    let place = |is: &dyn Fn(&str) -> bool| said.iter().position(|line| is(line));
    let line = place(&|line| line.starts_with("A new line from "));
    let bought = place(&|line| line.starts_with("Buys ") && line.contains(" train"));
    let leaves = place(&|line| line.contains(" leaves "));
    assert!(
        line.is_some() && line < bought && bought < leaves,
        "{said:?}"
    );
}

/// A watcher goes on at once to the next thing or the next year; at the end the railway is
/// seen whole, and then its sheet says what it came to.
#[test]
fn a_watcher_jumps_ahead_and_the_end_has_its_moment() {
    let Some((_folder, [checkpoint, log], home)) = kept("jump") else {
        return;
    };
    let mut seat = Seat::at(&checkpoint, &log, &home, false);
    seat.wait(1);
    seat.click(Control::Watch(Viewing::Next));
    seat.wait(130);
    assert!(!seat.host.orders().is_empty(), "the first thing is there");
    assert_eq!(seat.host.session().tick(), 0, "and is looked at");
    let line = |seat: &Seat| seat.chrome.watching().expect("a line").line.clone();
    let said = line(&seat);
    assert!(said.starts_with("Track from "), "{said}");

    // The recording ends within its first year: that is as far as a year goes.
    seat.click(Control::Watch(Viewing::Year));
    seat.wait(5);
    assert!(seat.watch.over());
    assert_eq!(seat.host.orders().len(), 4);
    assert_eq!(seat.watch.failure(), None);
    assert!(!seat.chrome.result_open(), "the railway is seen first");
    let before = *seat.host.view();
    seat.wait(100);
    assert_ne!(*seat.host.view(), before, "the view goes to all of it");
    seat.wait(200);
    assert_eq!(
        seat.chrome.result_open(),
        seat.host.chrome_state(false).outcome_title.is_some()
    );
}
