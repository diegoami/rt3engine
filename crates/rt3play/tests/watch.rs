//! A kept game is watched in the window (#653): played from its first order to the very
//! state it was kept in, with the view on what is built, and only read. It needs `RT3_HOME`
//! and skips without; `RT3_WATCH` names a recording's folder for a whole game, and
//! `RT3_WATCH_PICTURES` a folder for pictures of it.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use client_core::Tool;
use rt3play::chrome::{Chrome, Control, List, Viewing};
use rt3play::clock::{SessionClock, Speed};
use rt3play::launch::Play;
use rt3play::skin::Skin;
use rt3play::watch::{self, Watch, TICK_MS};
use rt3play::{HostKey, PointerState, Poll, Projection, SessionHost};

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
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
        let play = Play {
            width: 1024,
            height: 768,
            projection: Projection::ThreeD,
            boxes: !art,
            profile: Default::default(),
        };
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
    let mine = seat.host.view().centre();
    seat.wait(100);
    assert_eq!(seat.host.view().centre(), mine, "it stays where it was put");
    seat.click(Control::Watch(Viewing::Along));
    assert!(!seat.watch.by_hand());
    assert_ne!(seat.host.view().centre(), mine);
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
