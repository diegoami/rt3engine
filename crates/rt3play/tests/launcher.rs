//! The launcher's screen (P1, #337), driven by polls and read from its
//! frames: New and Continue are shown and clicked, a new game never writes
//! over another, a saved session comes back with its digest and orders, and
//! a pair that cannot be opened says why and stays as it is. What opens a
//! map needs the installation (`RT3_HOME`) and skips without it; the
//! program itself needs a display and skips without one.

mod common;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use common::{pointer, HEIGHT, WIDTH};
use engine::session::{Outcome, SessionOrder};
use rt3ctl::session_cmd::{run, Action, SessionCommand};
use rt3play::drawing::Renderer;
use rt3play::launch::{
    explain, Choice, Launcher, Pair, Play, Shelf, Started, Target, OFFERS, REMEMBERED,
};
use rt3play::skin::Skin;
use rt3play::sounds::effects::{Button, Effect, StartEar};
use rt3play::{PointerState, Poll, Projection};

const PLAY: Play = Play {
    width: WIDTH,
    height: HEIGHT,
    projection: Projection::ThreeD,
    boxes: false,
    profile: rt3_kit::profile::Profile::Vanilla105,
};

struct Temp(PathBuf);

impl Temp {
    fn new(tag: &str) -> Temp {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "rt3play-launcher-{}-{}-{tag}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("temp dir");
        Temp(path)
    }

    fn shelf(&self) -> Shelf {
        Shelf::new(self.0.join("saves"), "the saves folder".to_string())
    }

    /// A folder that looks like an installation and holds no real map.
    fn stub(&self) -> PathBuf {
        let root = self.0.join("game");
        fs::create_dir_all(root.join("maps")).expect("maps");
        fs::write(root.join("maps/Go West!.gmp"), b"no map").expect("a stub");
        root
    }

    /// A pair of made-up files, with a note of the synthetic session,
    /// saved `age` seconds ago.
    fn noted(&self, name: &str, age: u64) {
        let saves = self.0.join("saves");
        fs::create_dir_all(&saves).expect("saves");
        for (ending, text) in [(".json", "a checkpoint"), (".orders.jsonl", "a log")] {
            fs::write(saves.join(format!("{name}{ending}")), text).expect("a file");
        }
        self.pair(name).note(&common::session()).expect("a note");
        self.age(name, age);
    }

    fn age(&self, name: &str, age: u64) {
        let file = fs::File::options()
            .write(true)
            .open(self.0.join("saves").join(format!("{name}.json")))
            .expect("the checkpoint");
        file.set_modified(SystemTime::now() - Duration::from_secs(age))
            .expect("a time");
    }

    fn pair(&self, name: &str) -> Pair {
        self.shelf()
            .games(None)
            .into_iter()
            .map(|game| game.pair)
            .find(|pair| pair.name == name)
            .expect("the pair")
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn launcher(shelf: Shelf, root: Result<PathBuf, String>) -> Launcher {
    let skin = match &root {
        Ok(root) => Skin::load(root).unwrap_or_else(|_| Skin::plain()),
        Err(_) => Skin::plain(),
    };
    Launcher::new((WIDTH, HEIGHT), Rc::new(skin), Some(shelf), root)
}

/// The installation, or `None` with the reason said.
fn home() -> Option<PathBuf> {
    let Some(home) = std::env::var_os("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping");
        return None;
    };
    Some(PathBuf::from(home))
}

/// A click in two polls over a pixel, whatever is there.
fn click_at(launcher: &mut Launcher, (x, y): (f64, f64)) {
    let at = Some((x as f32, y as f32));
    launcher.route(&pointer(at, true, 0.0, 0));
    assert_eq!(launcher.opening(), None, "a press is not a click");
    launcher.route(&pointer(at, false, 0.0, 40));
}

fn click(launcher: &mut Launcher, target: Target) {
    let rect = launcher.rect_of(target).expect("the target is shown");
    click_at(launcher, rect.centre());
}

/// Chooses the scenario after the one that is offered, from the list of all.
#[test]
fn a_button_of_the_start_screen_is_heard_going_down_and_up_and_a_line_once() {
    let temp = Temp::new("heard");
    temp.noted("go-west-001", 60);
    let mut launcher = launcher(temp.shelf(), Ok(temp.stub()));
    let mut ear = StartEar::default();
    let mut press = |launcher: &mut Launcher, target: Target| {
        let (x, y) = launcher.rect_of(target).expect("a target").centre();
        let at = Some((x as f32, y as f32));
        [true, false].map(|down| {
            launcher.route(&pointer(at, down, 0.0, 0));
            let heard = ear.hear(launcher, WIDTH);
            heard.iter().map(|one| one.effect).collect::<Vec<_>>()
        })
    };
    let (down, up) = (Effect::Down, Effect::Up);
    let big = [vec![down(Button::Start)], vec![up(Button::Start)]];
    assert_eq!(press(&mut launcher, Target::Drawing), big);
    let line = [vec![down(Button::StartRow)], vec![]];
    assert_eq!(press(&mut launcher, Target::Game(0)), line);
}

fn another(launcher: &mut Launcher) {
    let next = (launcher.offered() + 1) % rt3play::launch::OFFERS.len();
    click(launcher, Target::Another);
    click(launcher, Target::Offer(next));
}

fn placed(launcher: &Launcher, target: Target) -> rt3play::launch::Placed {
    launcher
        .targets()
        .into_iter()
        .find(|placed| placed.target == target)
        .expect("the target is shown")
}

/// Every pair file's bytes, notes and lock files left out.
fn pair_files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fs::read_dir(dir)
        .expect("saves")
        .map(|entry| entry.expect("an entry"))
        .map(|entry| (entry.file_name().into_string().unwrap(), entry.path()))
        .filter(|(name, _)| !name.starts_with('.'))
        .filter(|(name, _)| name.ends_with(".json") || name.ends_with(".jsonl"))
        .map(|(name, path)| (name, fs::read(path).expect("bytes")))
        .collect()
}

/// How many pixels of a rectangle have a colour.
fn inked(frame: &raster2d::Frame, r: rt3play::chrome::Rect, colour: [u8; 3]) -> usize {
    (r.y..r.bottom())
        .flat_map(|y| (r.x..r.right()).map(move |x| (x, y)))
        .filter(|(x, y)| frame.pixel(*x as u32, *y as u32) == colour)
        .count()
}

const DARK: [u8; 3] = [38, 28, 12];
const REFUSED: [u8; 3] = [255, 132, 116];
const NOTE: [u8; 3] = [255, 222, 130];

#[test]
fn the_first_start_shows_new_continue_and_quit() {
    let temp = Temp::new("first");
    let mut screen = launcher(temp.shelf(), Ok(temp.stub()));
    let targets = screen.targets();
    let shown: Vec<(Target, &str, bool)> = targets
        .iter()
        .map(|placed| (placed.target, placed.label.as_str(), placed.enabled))
        .collect();
    assert_eq!(
        shown,
        [
            (Target::New, "Play Go West!", true),
            (Target::Another, "Other", true),
            (Target::Sandbox, "Play sandbox", true),
            (Target::Bot, "Watch the bot", false),
            (Target::Number, "any", false),
            (Target::Continue, "Continue", false),
            (Target::Watch, "Watch", false),
            (
                Target::WithTheBot,
                "You play alone: the bot cannot play this map",
                false,
            ),
            (Target::Drawing, "Graphics", true),
            (Target::Edition, "RT3 1.05", true),
            (Target::Quit, "Quit", true),
            (Target::Campaign, "Campaign: 16 scenarios", true),
            (Target::Wins, "Recorded", true),
        ]
    );
    let frame = screen.draw();
    assert_eq!((frame.width, frame.height), (WIDTH, HEIGHT));
    for (index, a) in targets.iter().enumerate() {
        let r = a.rect;
        assert!(r.x >= 0 && r.y >= 0 && r.right() <= 800 && r.bottom() <= 600);
        assert!(
            r.w >= 60 && r.h >= 20,
            "{:?} is large enough to hit",
            a.target
        );
        for b in &targets[index + 1..] {
            let clear = r.right() <= b.rect.x
                || b.rect.right() <= r.x
                || r.bottom() <= b.rect.y
                || b.rect.bottom() <= r.y;
            assert!(clear, "{:?} and {:?} overlap", a.target, b.target);
        }
        if a.enabled {
            assert!(inked(&frame, r, DARK) > 40, "{:?} is lettered", a.target);
        }
    }
    // Continue has nothing to open: it is shown, and does nothing.
    click(&mut screen, Target::Continue);
    assert_eq!(screen.opening(), None);
    // A press that is let go elsewhere is no click.
    let (x, y) = screen.rect_of(Target::New).unwrap().centre();
    screen.route(&pointer(Some((x as f32, y as f32)), true, 0.0, 0));
    screen.route(&pointer(Some((5.0, 5.0)), true, 0.0, 10));
    screen.route(&pointer(Some((5.0, 5.0)), false, 0.0, 20));
    assert_eq!(screen.opening(), None);
    let (qx, qy) = screen.rect_of(Target::Quit).unwrap().centre();
    screen.route(&pointer(Some((x as f32, y as f32)), true, 0.0, 30));
    screen.route(&pointer(Some((qx as f32, qy as f32)), false, 0.0, 40));
    assert!(screen.opening().is_none() && !screen.quitting());
    click(&mut screen, Target::Quit);
    assert!(screen.quitting());
}

#[test]
fn without_an_installation_the_screen_says_how_to_name_one() {
    let temp = Temp::new("nowhere");
    temp.noted("go-west-001", 0);
    let shelf = temp.shelf();
    let root = shelf.installation(None, None);
    let mut screen = launcher(shelf, root);
    assert!(!placed(&screen, Target::New).enabled);
    assert!(!placed(&screen, Target::Continue).enabled);
    let (words, _) = screen.words();
    for part in ["was not found", "folder", REMEMBERED, "RT3_HOME"] {
        assert!(words.contains(part), "{part} in {words}");
    }
    // The saved game is still named, and the words are drawn.
    assert_eq!(
        placed(&screen, Target::Continue).detail,
        "synthetic sandbox, January 1840, medal pending"
    );
    let frame = screen.draw();
    let panel = rt3play::chrome::Rect {
        x: 222,
        y: 292,
        w: 356,
        h: 240,
    };
    assert!(inked(&frame, panel, NOTE) > 300, "the explanation is drawn");
    click(&mut screen, Target::New);
    assert_eq!(screen.opening(), None);
    assert!(screen.open(PLAY).is_none());
    assert_eq!(
        pair_files(&temp.0.join("saves")).len(),
        2,
        "nothing is made"
    );
}

#[test]
fn the_games_are_listed_newest_first_and_a_row_chooses_what_continue_opens() {
    let temp = Temp::new("list");
    for number in 1..=7 {
        // The higher the number the older, so that names do not order them.
        temp.noted(&format!("go-west-{number:03}"), 100 * number);
    }
    let mut screen = launcher(temp.shelf(), Ok(temp.stub()));
    let names: Vec<&str> = screen
        .games()
        .iter()
        .map(|g| g.pair.name.as_str())
        .collect();
    assert_eq!(names[0], "go-west-001");
    assert_eq!(names[6], "go-west-007");
    assert_eq!(screen.chosen().unwrap().pair.name, "go-west-001");
    let row = placed(&screen, Target::Game(2));
    assert_eq!(
        (row.label.as_str(), row.detail.as_str()),
        ("synthetic sandbox, January 1840", "medal pending")
    );
    assert!(screen.rect_of(Target::Game(5)).is_none(), "five show");
    assert!(screen.rect_of(Target::Newer).is_none());
    click(&mut screen, Target::Older);
    click(&mut screen, Target::Older);
    click(&mut screen, Target::Game(5));
    assert_eq!(screen.chosen().unwrap().pair.name, "go-west-006");
    assert!(screen.words().0.contains("go-west-006"));
    assert!(
        screen.rect_of(Target::Older).is_none(),
        "the last game shows"
    );
    click(&mut screen, Target::Newer);
    click(&mut screen, Target::Newer);
    assert!(screen.rect_of(Target::Game(0)).is_some());
    click(&mut screen, Target::Continue);
    assert_eq!(screen.opening(), Some(Choice::Continue(5)));
}

/// The list's bar says where one is, and its plate can be dragged to the last game and back.
#[test]
fn the_saved_games_have_a_bar_that_is_dragged() {
    let temp = Temp::new("bar");
    for number in 1..=17 {
        temp.noted(&format!("go-west-{number:03}"), 100 * number);
    }
    let mut screen = launcher(temp.shelf(), Ok(temp.stub()));
    let bar = |screen: &Launcher| screen.scrollbar().expect("a bar");
    let start = bar(&screen);
    assert_eq!((start.first, start.shown, start.all), (0, 5, 17));
    let row = screen.rect_of(Target::Game(0)).expect("a row");
    assert!(row.right() <= start.place.x, "it lies on no row");
    let press = |screen: &mut Launcher, (x, y): (f64, f64), down: bool, wheel: f32| {
        let pointer = PointerState {
            position: Some((x as f32, y as f32)),
            primary: down,
            wheel,
            ..PointerState::default()
        };
        screen.route(&Poll {
            pointer,
            ..Poll::default()
        });
    };
    let (x, y) = start.plate().centre();
    let track = start.track();
    press(&mut screen, (x, y), true, 0.0);
    assert_eq!(bar(&screen).first, 0);
    press(&mut screen, (x, track.centre().1), true, 0.0);
    assert_eq!(bar(&screen).first, 6);
    press(&mut screen, (x - 200.0, 5_000.0), true, 0.0);
    assert_eq!(bar(&screen).first, 12);
    assert!(screen.rect_of(Target::Game(16)).is_some(), "the last game");
    assert_eq!(bar(&screen).plate().bottom(), track.bottom());
    press(&mut screen, (x - 200.0, 5_000.0), false, 0.0);
    assert_eq!(
        screen.chosen().unwrap().pair.name,
        "go-west-001",
        "nothing was chosen"
    );
    // Beside the plate a page back, and the wheel a game on.
    let over = (x, track.y as f64 + 1.0);
    press(&mut screen, over, true, 0.0);
    press(&mut screen, over, false, 0.0);
    assert_eq!(bar(&screen).first, 8);
    press(&mut screen, over, false, -1.0);
    assert_eq!(bar(&screen).first, 9);
    click(&mut screen, Target::Newer);
    assert_eq!(bar(&screen).first, 8);
}

#[test]
fn a_damaged_game_says_so_and_the_others_stay_usable() {
    let temp = Temp::new("damaged");
    temp.noted("go-west-001", 100);
    // The newest: its checkpoint changed after its note was written.
    temp.noted("go-west-002", 0);
    let saves = temp.0.join("saves");
    fs::write(saves.join("go-west-002.json"), "{ broken").expect("a file");
    let before = pair_files(&saves);

    let mut screen = launcher(temp.shelf(), Ok(temp.stub()));
    assert_eq!(screen.games()[0].pair.name, "go-west-002");
    assert_eq!(placed(&screen, Target::Game(0)).detail, "cannot be opened");
    assert_eq!(
        screen.chosen().unwrap().pair.name,
        "go-west-001",
        "Continue offers the newest that can be opened"
    );
    click(&mut screen, Target::Game(0));
    click(&mut screen, Target::Continue);
    assert_eq!(screen.opening(), Some(Choice::Continue(0)));
    assert!(screen.open(PLAY).is_none());
    let (words, _) = screen.words();
    assert!(words.contains("is damaged"), "{words}");
    assert!(words.contains("left as they are"), "{words}");
    let frame = screen.draw();
    let panel = rt3play::chrome::Rect {
        x: 222,
        y: 292,
        w: 356,
        h: 240,
    };
    assert!(inked(&frame, panel, REFUSED) > 100, "the reason is drawn");
    assert_eq!(pair_files(&saves), before);
    // The other is one click away.
    click(&mut screen, Target::Game(1));
    assert!(placed(&screen, Target::Continue).enabled);
    assert!(screen.words().0.contains("go-west-001"));
}

/// Each scenario's note says which medals there are and what a script came to, in
/// words that fit the button.
#[test]
fn the_notes_say_what_was_reached() {
    let temp = Temp::new("notes");
    let mut screen = launcher(temp.shelf(), Ok(temp.stub()));
    let mut notes = BTreeMap::new();
    for offer in rt3play::launch::OFFERS {
        let new = placed(&screen, Target::New);
        assert_eq!(new.label, format!("Play {}", offer.map));
        // The body's letters are some 6 pixels wide.
        let room = new.rect.w as usize / 6;
        assert!(new.detail.len() <= room, "{}: {}", offer.map, new.detail);
        notes.insert(offer.map, new.detail);
        another(&mut screen);
    }
    for (map, words) in [
        ("Go West!", "Track, stations and trains cost money"),
        ("Eastern Canada", "A test won gold, on an easier level"),
        ("Eastern China", "Test: gold in 5/6, easier level"),
        ("Dutchlantis", "Test: bronze in 2/6, easier level"),
        ("Coast to Coast", "A test won gold, on an easier level"),
        ("Chicago to New York", "Test: gold in 4/6, easier level"),
        ("Pacific NW", "Our test player won no medal here"),
        ("Central Pacific", "A test won silver, on an easier level"),
        ("South East Australia", "Our test player won no medal here"),
        ("Texas Tea", "A test won gold, on an easier level"),
        ("Germantown", "A test won gold, on an easier level"),
        ("Orient Express", "A test won silver, on an easier level"),
        ("Germany", "A test won silver, on an easier level"),
        (
            "East of Mississippi",
            "A test won silver, on an easier level",
        ),
        ("South East USA", "A test won gold, on an easier level"),
        ("Britain", "A test won gold, on an easier level"),
        ("Poland", "Our test player won no medal here"),
    ] {
        assert_eq!(notes[map], words, "{map}");
    }
}

#[test]
fn the_computer_player_row_keeps_the_logo_clear_at_800_by_600() {
    let Some(home) = home() else { return };
    let temp = Temp::new("computer-players-logo");
    let mut screen = launcher(temp.shelf(), Ok(home));
    let logo = screen.draw();
    for _ in OFFERS {
        if screen.rect_of(Target::MoreComputerPlayers).is_some() {
            break;
        }
        another(&mut screen);
    }
    let screen_with_seats = screen.draw();
    for y in 90..124 {
        for x in 222..578 {
            assert_eq!(
                screen_with_seats.pixel(x, y),
                logo.pixel(x, y),
                "logo pixel ({x}, {y})"
            );
        }
    }
    let fewer = screen.rect_of(Target::FewerComputerPlayers).unwrap();
    let more = screen.rect_of(Target::MoreComputerPlayers).unwrap();
    let new = screen.rect_of(Target::New).unwrap();
    assert!(fewer.y >= 124 && more.y >= 124);
    assert!(fewer.bottom() <= new.y && more.bottom() <= new.y);
}

#[test]
fn the_computer_player_choice_follows_the_map_and_is_kept_in_the_game() {
    let Some(home) = home() else { return };
    let temp = Temp::new("computer-players");
    let mut screen = launcher(temp.shelf(), Ok(home));
    let choose = |screen: &mut Launcher, map: &str| {
        let label = format!("Play {map}");
        for _ in OFFERS {
            if placed(screen, Target::New).label == label {
                return;
            }
            another(screen);
        }
        panic!("the launcher does not offer {map}");
    };
    let fewer = Target::FewerComputerPlayers;
    let more = Target::MoreComputerPlayers;

    assert!(
        screen.rect_of(more).is_none(),
        "Go West! has no optional seats"
    );
    choose(&mut screen, "Eastern China");
    assert!(!placed(&screen, fewer).enabled);
    assert!(placed(&screen, more).enabled);
    click(&mut screen, fewer);
    assert!(!placed(&screen, fewer).enabled, "none is the minimum");
    let none = screen.draw();
    for _ in 0..3 {
        assert!(placed(&screen, more).enabled);
        click(&mut screen, more);
    }
    assert!(!placed(&screen, more).enabled, "three optional seats");
    click(&mut screen, more);
    assert!(!placed(&screen, more).enabled);
    let three = screen.draw();
    let left = screen.rect_of(fewer).unwrap();
    let right = screen.rect_of(more).unwrap();
    assert!(
        (left.y..left.bottom()).any(|y| {
            (left.right()..right.x)
                .any(|x| none.pixel(x as u32, y as u32) != three.pixel(x as u32, y as u32))
        }),
        "the label shows the chosen number"
    );
    for _ in 0..3 {
        assert!(placed(&screen, fewer).enabled);
        click(&mut screen, fewer);
    }
    assert!(!placed(&screen, fewer).enabled);
    click(&mut screen, more);

    let started = start(&mut screen, Target::New).expect("a game with a computer player");
    assert!(started.host.session().has_rivals());
    let checkpoint = fs::read_to_string(&started.pair.checkpoint).expect("the checkpoint");
    assert!(checkpoint
        .lines()
        .any(|line| line.trim().trim_end_matches(',') == "\"computer_players\": 1"));

    choose(&mut screen, "Orient Express");
    assert!(screen.rect_of(Target::Level).is_some());
    assert!(screen.rect_of(fewer).is_none());
    assert!(screen.rect_of(more).is_none(), "campaign seats are filled");
    choose(&mut screen, "Eastern China");
    assert!(
        !placed(&screen, fewer).enabled,
        "changing maps resets the choice"
    );
}

/// A new game stands on *Normal*, as in the original, until another level is chosen; the
/// choice is kept in the game. A sandbox has none, and neither has *Go West!*.
#[test]
fn a_new_game_is_on_the_chosen_level() {
    let Some(home) = home() else { return };
    let temp = Temp::new("level");
    let played = home.clone();
    let mut screen = launcher(temp.shelf(), Ok(home));
    assert!(screen.rect_of(Target::Level).is_none(), "Go West!");
    another(&mut screen);
    let begin = |screen: &mut Launcher, target| {
        let started = start(screen, target).expect("a game");
        let text = fs::read_to_string(&started.pair.checkpoint).expect("the checkpoint");
        let level = text.lines().find_map(|line| {
            let number = line.trim().strip_prefix("\"level\": ")?;
            number.trim_end_matches(',').parse::<u32>().ok()
        });
        let told = started.host.session().level();
        assert_eq!(told.map(|level| level.number()), level);
        level
    };
    assert_eq!(placed(&screen, Target::Level).label, "Level: Normal");
    assert_eq!(begin(&mut screen, Target::New), Some(1));
    for (name, number) in [("Hard", 2), ("Expert", 3), ("Easy", 0)] {
        click(&mut screen, Target::Level);
        assert_eq!(
            placed(&screen, Target::Level).label,
            format!("Level: {name}")
        );
        assert_eq!(begin(&mut screen, Target::New), Some(number));
    }
    assert_eq!(begin(&mut screen, Target::Sandbox), None);
    another(&mut screen);
    assert_eq!(placed(&screen, Target::Level).label, "Level: Easy");
    click(&mut screen, Target::Level);
    assert_eq!(placed(&screen, Target::Level).label, "Level: Normal");
    // The next start offers the scenario that was played last.
    let search = rt3play::launch::Search {
        path: Some(played),
        ..rt3play::launch::Search::default()
    };
    let screen = Launcher::start((WIDTH, HEIGHT), Some(temp.shelf()), search, true);
    assert_eq!(placed(&screen, Target::New).label, "Play Eastern Canada");
}

/// The seed-7 notes agree with the recorded result for each scenario.
#[test]
fn the_notes_are_those_of_the_record() {
    let record = include_str!("../../../docs/evidence/scenario-plays-trains-3-v1.csv");
    let mut last = BTreeMap::new();
    for line in record.lines().skip(1) {
        let (map, rest) = line[1..].split_once("\",").expect("a map's name");
        if let Some(year) = rest.strip_prefix("7,") {
            last.insert(map, year.rsplit(',').next().expect("an outcome"));
        }
    }
    for offer in rt3play::launch::OFFERS {
        // Go West! has its own proof and no row.
        let Some(outcome) = last.remove(offer.map) else {
            // The bot plays the first two not at all; the others came after the record.
            let later = [
                "Mexico",
                "Southern Pacific",
                rt3play::launch::GOLD_OR_NOTHING,
                "France",
                "Greenland Growing",
                "Pacific Coastal",
                "State of Germany",
            ];
            let without = ["Go West!", rt3play::launch::BY_ORDERS];
            assert!(without.contains(&offer.map) || later.contains(&offer.map));
            continue;
        };
        let reached = offer.reached.map_or("lost", |medal| medal.name());
        assert_eq!(outcome.split(' ').next(), Some(reached), "{}", offer.map);
    }
    assert!(last.is_empty(), "{last:?}");
}

#[test]
fn a_new_game_takes_a_number_no_file_has() {
    let temp = Temp::new("number");
    assert_eq!(temp.shelf().next_pair("Go West!").name, "go-west-001");
    temp.noted("go-west-004", 0);
    // A log left without its checkpoint is no game, and keeps its number.
    fs::write(temp.0.join("saves/go-west-009.orders.jsonl"), "left").expect("a file");
    assert_eq!(temp.shelf().next_pair("Go West!").name, "go-west-010");
    assert_eq!(temp.shelf().games(None).len(), 1);
    // A map that is no map makes no game, and the screen says so.
    let mut screen = launcher(temp.shelf(), Ok(temp.stub()));
    click(&mut screen, Target::New);
    assert!(screen.open(PLAY).is_none());
    assert!(screen.words().0.contains("could not be made"));
    assert_eq!(screen.games().len(), 1);
}

#[test]
fn the_saves_and_the_installation_are_found_where_they_are_named() {
    let find = |windows, set: &[(&str, &str)]| {
        let set: Vec<(String, OsString)> = set
            .iter()
            .map(|(name, value)| (name.to_string(), value.into()))
            .collect();
        Shelf::find(windows, |name| {
            set.iter()
                .find(|(set, _)| set == name)
                .map(|(_, value)| value.clone())
        })
        .map(|shelf| shelf.dir().to_path_buf())
    };
    let home = ("HOME", "/h");
    // A whole path begins with a drive on Windows.
    let whole = if cfg!(windows) { "C:\\x" } else { "/x" };
    assert_eq!(find(false, &[]), None);
    assert_eq!(
        find(false, &[home]),
        Some("/h/.local/share/rt3engine/saves".into())
    );
    assert_eq!(
        find(false, &[home, ("XDG_DATA_HOME", whole)]),
        Some(Path::new(whole).join("rt3engine").join("saves"))
    );
    assert_eq!(
        find(false, &[home, ("XDG_DATA_HOME", "x")]),
        Some("/h/.local/share/rt3engine/saves".into()),
        "a relative one is ignored"
    );
    assert_eq!(
        find(true, &[home, ("APPDATA", "/a")]),
        Some("/a/rt3engine/saves".into())
    );
    assert_eq!(
        find(true, &[("APPDATA", "/a"), ("RT3_SAVES", "/s")]),
        Some("/s".into())
    );

    let temp = Temp::new("found");
    let (shelf, root) = (temp.shelf(), temp.stub());
    let wrong = shelf.installation(Some(&temp.0), None);
    assert!(wrong.unwrap_err().contains("--path has no map"));
    assert!(
        shelf.installation(None, None).is_err(),
        "a wrong folder is not remembered"
    );
    assert_eq!(shelf.installation(Some(&root), None), Ok(root.clone()));
    assert_eq!(
        shelf.installation(None, None),
        Ok(root.clone()),
        "the next start from an icon finds it"
    );
    // As a player's editor may leave it.
    let file = temp.0.join("saves").join(REMEMBERED);
    fs::write(&file, format!("\u{feff}\"{}\"\r\n", root.display())).expect("a file");
    assert_eq!(shelf.installation(None, None), Ok(root));
}

#[test]
fn refusals_are_said_in_plain_words() {
    for (refusal, words) in [
        (
            "another rt3ctl command is updating x or its log",
            "open in another window",
        ),
        ("CheckpointVersion: 9", "another version"),
        (
            "LogMismatch: Run `rt3ctl sim session recover x`",
            "recover finishes it",
        ),
        ("LogMismatch: changed", "was changed"),
        ("MapMismatch: x", "has changed since"),
        ("InstallMissing: x", "does not have this game's map"),
    ] {
        assert!(explain(refusal).contains(words), "{refusal}");
    }
}

fn order(pair: &Pair, home: &Path, action: Action) {
    let code = run(SessionCommand {
        checkpoint: pair.checkpoint.clone(),
        log: pair.log.clone(),
        path: Some(home.to_path_buf()),
        json: false,
        action,
    });
    assert_eq!(
        format!("{code:?}"),
        format!("{:?}", std::process::ExitCode::SUCCESS)
    );
}

/// Starts what is clicked, as the window does: the frame that says it is
/// being opened, then the opening.
fn start(screen: &mut Launcher, target: Target) -> Option<Started> {
    let before = screen.draw();
    click(screen, target);
    assert!(screen.opening().is_some(), "{target:?} starts something");
    let shown = screen.draw();
    assert_ne!(shown.rgba, before.rgba);
    // The lower half of the large word, where the list's heading is not.
    let word = rt3play::chrome::Rect {
        x: 330,
        y: 266,
        w: 140,
        h: 16,
    };
    assert!(inked(&shown, word, NOTE) > 20, "Opening is shown first");
    // A kept game can be long, and the player may go back. Nothing else is clicked.
    let shown: Vec<_> = screen.targets().iter().map(|one| one.target).collect();
    match target {
        Target::Continue => assert_eq!(shown, [Target::Back]),
        _ => assert_eq!(shown, []),
    }
    screen.open(PLAY)
}

/// The two stations and the route between them, ordered into a pair.
fn three_orders(started: Started, home: &Path) -> Pair {
    let Started { host, pair, .. } = started;
    let mut session = host.session().clone();
    // The window lets go of the pair, and the orders go in by the CLI.
    drop(host);
    for town in ["Boston", "Buffalo"] {
        let centre = session
            .places()
            .iter()
            .find(|place| place.name == town)
            .expect("the town")
            .at;
        let site = (0..400)
            .map(|step| {
                let (ring, turn) = (f64::from(step / 16), f64::from(step % 16));
                let angle = turn * std::f64::consts::TAU / 16.0;
                let far = 80.0 + 40.0 * ring;
                [centre[0] + far * angle.cos(), centre[1] + far * angle.sin()]
            })
            .map(|at| SessionOrder::BuildStation { at, heading: 0.0 })
            .find(|order| session.clone().apply(order.clone()).is_ok())
            .expect("a site");
        session.apply(site.clone()).expect("built");
        order(&pair, home, Action::Order { order: site });
    }
    order(&pair, home, Action::Route { from: 1, to: 2 });
    pair
}

#[test]
fn new_starts_paused_in_3d_beside_the_saved_games() {
    let Some(home) = home() else { return };
    let temp = Temp::new("new");
    let saves = temp.0.join("saves");
    let mut screen = launcher(temp.shelf(), Ok(home.clone()));
    let first = start(&mut screen, Target::New).expect("a new game");
    assert_eq!(first.pair.name, "go-west-001");
    assert_eq!(first.host.projection(), Projection::ThreeD);
    assert_eq!(first.host.session().tick(), 0);
    let prices = first.host.session().prices().expect("a game with costs");
    assert_eq!(prices.station, 50_000.0);
    let planet = prices.locomotive("Planet Loco").expect("the first engine");
    assert_eq!((planet.price, planet.upkeep), (10_000.0, 6_000.0));
    assert_eq!(first.host.session().player().cash, 2_720_000.0);
    assert_eq!(first.host.session().outcome(), Outcome::Pending);
    // The end of 1866 is 27 years of months from January 1840.
    assert!(first.host.session().horizon_months() >= Some(27 * 12));
    assert!(first.chrome.briefing_open(), "it opens with its briefing");
    drop(first);
    let before = pair_files(&saves);
    assert_eq!(before.len(), 2);

    let mut screen = launcher(temp.shelf(), Ok(home.clone()));
    assert_eq!(
        placed(&screen, Target::Continue).detail,
        "Go West!, January 1840, medal pending"
    );
    let second = start(&mut screen, Target::Sandbox).expect("a sandbox");
    assert_eq!(second.pair.name, "go-west-002");
    assert!(second.host.session().prices().is_none());
    assert_eq!(second.host.session().outcome(), Outcome::Pending);
    let after = pair_files(&saves);
    assert_eq!(after.len(), 4);
    for (name, bytes) in &before {
        assert_eq!(after.get(name), Some(bytes), "{name} is as it was");
    }
    drop(second);
    // The list tells a sandbox from a game with costs, and each opens as
    // what it is.
    let mut screen = launcher(temp.shelf(), Ok(home));
    let mut listed: Vec<String> = screen
        .games()
        .iter()
        .map(|game| game.about.as_ref().unwrap().scenario.clone())
        .collect();
    listed.sort();
    assert_eq!(listed, ["Go West!", "Go West! sandbox"]);
    for index in 0..2 {
        click(&mut screen, Target::Game(index));
        let sandbox = screen.chosen().unwrap().about.as_ref().unwrap().scenario != "Go West!";
        let opened = start(&mut screen, Target::Continue).expect("it opens");
        assert_eq!(opened.host.session().prices().is_none(), sandbox);
    }
}

#[test]
fn continue_brings_back_the_digest_and_the_three_orders() {
    let Some(home) = home() else { return };
    let temp = Temp::new("resume");
    let saves = temp.0.join("saves");
    let mut screen = launcher(temp.shelf(), Ok(home.clone()));
    let started = start(&mut screen, Target::Sandbox).expect("a new game");
    let pair = three_orders(started, &home);
    order(&pair, &home, Action::Step { ticks: 20 });
    let kept = rt3ctl::session_cmd::SessionStore::open(
        pair.checkpoint.clone(),
        pair.log.clone(),
        Some(home.clone()),
    )
    .expect("the pair opens")
    .session;
    let before = pair_files(&saves);

    // The note is of the game before the orders: the pair says what it is.
    let mut screen = launcher(temp.shelf(), Ok(home.clone()));
    assert_eq!(screen.chosen().unwrap().about.as_ref().unwrap().orders, 3);
    assert!(screen.words().0.contains("3 orders"));
    let resumed = start(&mut screen, Target::Continue).expect("the saved game");
    let session = resumed.host.session();
    assert_eq!(session.state_digest(), kept.state_digest());
    assert_eq!(session.tick(), 20);
    assert_eq!(session.orders(), kept.orders());
    assert_eq!(session.orders().len(), 3);
    assert_eq!(session.built_stations().len(), 2);
    assert_eq!(session.outcome(), Outcome::Pending);
    assert!(
        !resumed.chrome.briefing_open(),
        "a resumed game has no briefing"
    );
    assert_eq!(pair_files(&saves), before, "opening writes nothing");

    // While that window has the game, another start cannot open it.
    let mut other = launcher(temp.shelf(), Ok(home.clone()));
    assert!(start(&mut other, Target::Continue).is_none());
    let (words, _) = other.words();
    assert!(words.contains("open in another window"), "{words}");
    assert_eq!(pair_files(&saves), before);
    // It can still start a new one, and open this one when it is free.
    drop(resumed);
    let again = start(&mut other, Target::Continue).expect("it is free now");
    assert_eq!(again.host.session().state_digest(), kept.state_digest());
    drop(again);

    // A changed log is refused, said, and left as it is.
    let log = fs::read(&pair.log).expect("the log");
    fs::write(&pair.log, &log[..log.len() / 2]).expect("cut the log");
    let cut = pair_files(&saves);
    let mut screen = launcher(temp.shelf(), Ok(home));
    assert!(start(&mut screen, Target::Continue).is_none());
    let (words, _) = screen.words();
    assert!(words.contains("list of orders"), "{words}");
    assert_eq!(pair_files(&saves), cut);
    assert!(start(&mut screen, Target::New).is_some());
}

/// A state kept under a name lies beside the game and stays as it is, whatever comes after: in
/// the game it was made in, and in the one that is begun from it.
#[test]
fn a_state_with_a_name_stays_and_a_game_begins_from_it() {
    use rt3play::chrome::Named;
    let Some(home) = home() else { return };
    let temp = Temp::new("states");
    let saves = temp.0.join("saves");
    let mut screen = launcher(temp.shelf(), Ok(home.clone()));
    let started = start(&mut screen, Target::Sandbox).expect("a new game");
    let pair = three_orders(started, &home);
    order(&pair, &home, Action::Step { ticks: 20 });
    let mut screen = launcher(temp.shelf(), Ok(home.clone()));
    let mut playing = start(&mut screen, Target::Continue).expect("the game");
    assert!(playing.host.states().is_empty());
    let before = pair_files(&saves);
    assert!(
        playing.host.give_name(Named::State, "  ").is_err(),
        "no name"
    );
    let title = "Before the \"bridge\"";
    playing.host.give_name(Named::State, title).expect("kept");
    let kept = playing.host.session().state_digest();
    let date = playing.host.session().date().expect("a date").to_string();
    assert_eq!(playing.host.states(), [(title.to_string(), date)]);
    let states = saves.join("states");
    let state = pair_files(&states);
    assert_eq!(state.len(), 2, "{:?}", state.keys());

    // The game goes on where it was kept, and the state does not.
    playing.host.advance(40);
    playing.host.save().expect("saved");
    assert_ne!(playing.host.session().state_digest(), kept);
    assert_ne!(pair_files(&saves), before);
    assert_eq!(pair_files(&states), state);
    let later = playing.host.session().state_digest();
    drop(playing);

    // Both are in the list. Continue offers the game, though the state may be as new.
    let mut screen = launcher(temp.shelf(), Ok(home.clone()));
    assert_eq!(screen.games().len(), 2);
    assert_eq!(screen.chosen().expect("one").state, None);
    let index = screen.games().iter().position(|one| one.state.is_some());
    let index = index.expect("the state");
    let row = placed(&screen, Target::Game(index)).label;
    assert!(row.starts_with(&format!("\"{title}\", Go West!")), "{row}");
    click(&mut screen, Target::Game(index));
    assert!(screen.words().0.contains("it stays as it is"));
    let mut from = start(&mut screen, Target::Continue).expect("a game from it");
    assert_eq!(from.pair.name, "go-west-002");
    assert_eq!(from.host.session().state_digest(), kept);
    from.host.advance(10);
    from.host.save().expect("saved");
    assert_eq!(pair_files(&states), state, "it stays as it is");
    // The same name again: the older one gives way.
    from.host
        .give_name(Named::State, title)
        .expect("kept again");
    assert_eq!(from.host.states().len(), 1);
    let now = pair_files(&states);
    assert_eq!(now.len(), 2);
    assert!(now.keys().all(|name| !state.contains_key(name)));
    drop(from);
    let mut screen = launcher(temp.shelf(), Ok(home));
    assert_eq!(screen.games().len(), 3);
    let first = screen
        .games()
        .iter()
        .position(|one| one.pair.name == pair.name);
    click(&mut screen, Target::Game(first.expect("the first game")));
    let first = start(&mut screen, Target::Continue).expect("it opens");
    assert_eq!(first.host.session().state_digest(), later);
}

/// The program as an icon starts it: no arguments that say what to show.
/// The number is typed, and the game of that number is listed with it.
#[test]
fn a_game_of_the_bots_is_chosen_by_its_number_and_listed_with_it() {
    let Some(home) = home() else { return };
    let temp = Temp::new("number");
    let mut screen = launcher(temp.shelf(), Ok(home.clone()));
    another(&mut screen);
    assert_eq!(placed(&screen, Target::Number).label, "any");
    for figure in [4, 8, 2, 1, 7] {
        screen.type_number(Some(figure));
    }
    screen.type_number(None);
    screen.type_number(Some(3));
    assert_eq!(placed(&screen, Target::Number).label, "48213");
    click(&mut screen, Target::Number);
    assert_eq!(placed(&screen, Target::Number).label, "any");
    for _ in 0..9 {
        screen.type_number(Some(1));
    }
    assert_eq!(placed(&screen, Target::Number).label, "111111");
    click(&mut screen, Target::Bot);
    assert_eq!(screen.opening(), Some(Choice::Bot { seed: 111_111 }));
    assert!(screen.open(PLAY).is_none());
    let mut shown = screen.take_shown().expect("the bot's game");
    shown.watch.keep(&mut shown.host).expect("kept");
    drop(shown);

    let screen = launcher(temp.shelf(), Ok(home));
    assert_eq!(screen.games()[0].bot, Some(111_111));
    let row = placed(&screen, Target::Game(0)).label;
    assert!(row.contains(", bot 111111, "), "{row}");
    assert!(screen.words().0.contains("as its game 111111"));
    if let Some(folder) = std::env::var_os("RT3_WATCH_PICTURES") {
        let mut screen = screen;
        another(&mut screen);
        for figure in [4, 8, 2, 1, 3] {
            screen.type_number(Some(figure));
        }
        let path = Path::new(&folder).join("0-number.png");
        fs::write(path, raster2d::png(&screen.draw())).expect("written");
    }
}

#[test]
fn watch_shows_a_kept_game_from_its_beginning_and_only_reads_it() {
    let Some(home) = home() else { return };
    let temp = Temp::new("watch");
    let saves = temp.0.join("saves");
    let mut screen = launcher(temp.shelf(), Ok(home.clone()));
    let first = start(&mut screen, Target::Sandbox).expect("a new game");
    let pair = three_orders(first, &home);
    let before = pair_files(&saves);

    let mut screen = launcher(temp.shelf(), Ok(home));
    assert!(placed(&screen, Target::Watch).enabled);
    if let Some(folder) = std::env::var_os("RT3_WATCH_PICTURES") {
        let path = Path::new(&folder).join("0-launcher.png");
        fs::write(path, raster2d::png(&screen.draw())).expect("written");
    }
    assert!(start(&mut screen, Target::Watch).is_none(), "nobody plays");
    let shown = screen.take_shown().expect("a game to watch");
    assert!(screen.take_shown().is_none(), "once");
    assert_eq!(shown.host.session().tick(), 0);
    assert!(shown.host.orders().is_empty(), "it begins anew");
    // Nothing holds the pair, and it can be gone on with beside it.
    let again = start(&mut screen, Target::Continue).expect("the same game");
    assert_eq!(again.pair, pair);
    assert_eq!(again.host.orders().len(), 3);
    drop(again);
    assert_eq!(pair_files(&saves), before);
}

#[test]
fn experiment_maps_follow_the_freight_launcher() {
    // But for the one that the bot cannot play.
    let offered = rt3play::launch::OFFERS[1..].iter().map(|offer| offer.map);
    let offered = offered.filter(|map| *map != rt3play::launch::BY_ORDERS);
    assert!(offered.eq(include_str!("../../rt3ctl/src/experiment/scenarios.txt").lines()));
}

/// Who draws the 3D view is chosen beside Quit, and the next start finds it chosen.
#[test]
fn who_draws_is_changed_with_a_click_and_remembered() {
    let temp = Temp::new("drawing");
    let begun = |renderer| {
        let search = rt3play::launch::Search {
            path: Some(temp.stub()),
            renderer,
            ..rt3play::launch::Search::default()
        };
        Launcher::start((WIDTH, HEIGHT), Some(temp.shelf()), search, true)
    };
    let label = |screen: &Launcher| placed(screen, Target::Drawing).detail;
    let mut screen = begun(None);
    assert_eq!(
        (label(&screen).as_str(), screen.renderer()),
        ("automatic", None)
    );
    click(&mut screen, Target::Drawing);
    let cpu = Some(Renderer::Cpu);
    assert_eq!(
        (label(&screen).as_str(), screen.renderer()),
        ("processor", cpu)
    );
    assert_eq!(begun(None).renderer(), cpu);
    // What is said at a start holds for that start.
    assert_eq!(begun(Some(Renderer::Gpu)).renderer(), Some(Renderer::Gpu));
    let mut again = begun(None);
    click(&mut again, Target::Drawing);
    assert_eq!(again.renderer(), None);
    assert_eq!(begun(None).renderer(), Some(Renderer::Auto));
    assert_eq!(label(&begun(None)), "automatic");
}

/// The recorded games that lie beside the player's, in the folder for them, are a click away,
/// and are watched without being written to.
#[test]
fn a_recorded_game_is_found_and_watched_without_typing() {
    let Some(home) = home() else {
        eprintln!("RT3_HOME unset; skipping");
        return;
    };
    let temp = Temp::new("wins");
    let lab = temp.shelf().dir().join(rt3ctl::share::LAB);
    let folder = lab.join("a-win");
    fs::create_dir_all(&folder).expect("a folder");
    let pair = [
        (
            "session.json",
            &include_bytes!("../../../tools/fixtures/session-bridges-1/checkpoint.json")[..],
        ),
        (
            "orders.jsonl",
            &include_bytes!("../../../tools/fixtures/session-bridges-1/orders.jsonl")[..],
        ),
    ];
    for (name, bytes) in pair {
        fs::write(folder.join(name), bytes).expect("written");
    }
    let shared = rt3ctl::share::Shared::read(&folder).expect("it can be shared");
    let file = lab.join("again.rt3game");
    fs::write(&file, shared.to_bytes()).expect("written");

    let names = |screen: &Launcher| -> Vec<String> {
        let found = screen.wins().expect("the page").found().iter();
        let name = |one: &rt3ctl::share::Found| one.path.file_name().map(PathBuf::from);
        let names = found.filter_map(name);
        names.map(|name| name.display().to_string()).collect()
    };
    let mut screen = launcher(temp.shelf(), Ok(home));
    click(&mut screen, Target::Wins);
    // The file and the folder that it was made of are one game.
    assert_eq!(names(&screen), ["again.rt3game"]);
    assert_eq!(placed(&screen, Target::Win(0)).label, "Germantown");
    // All of the page is in the window, and its rows do not lie on its buttons.
    let foot = placed(&screen, Target::WatchWin).rect.y;
    for one in screen.targets() {
        let r = one.rect;
        assert!(r.x >= 0 && r.right() <= i64::from(WIDTH), "{one:?}");
        assert!(r.bottom() <= i64::from(HEIGHT), "{one:?}");
        let row = matches!(one.target, Target::Win(_));
        assert!(!row || r.bottom() <= foot, "{one:?}");
    }
    for name in ["again.rt3game", "a-win"] {
        assert_eq!(names(&screen), [name]);
        click(&mut screen, Target::Win(0));
        click(&mut screen, Target::WatchWin);
        assert_eq!(screen.opening(), Some(Choice::Win));
        assert!(screen.open(PLAY).is_none(), "it is not played");
        let shown = screen.take_shown().expect("it is shown");
        assert_eq!(shown.host.orders().len(), 0, "from its beginning");
        assert!(shown.pair.is_none(), "and kept nowhere");
        // Without the file the folder is there.
        let _ = fs::remove_file(&file);
        click(&mut screen, Target::Back);
        click(&mut screen, Target::Wins);
    }
    for (name, bytes) in pair {
        assert_eq!(fs::read(folder.join(name)).expect("it"), bytes);
    }

    click(&mut screen, Target::Back);
    assert!(screen.wins().is_none());
    assert!(screen.rect_of(Target::New).is_some());
}

/// The page of the campaign: sixteen maps in four rooms, all open, with what is said of each
/// in the smallest window; what was reached is shown, and nothing else counts.
#[test]
fn the_campaign_shows_its_maps_and_what_was_reached() {
    use rt3ctl::whose::Played;
    use rt3play::launch::campaign::{Mark, Record, STAGES};
    for home in [None, home()] {
        let temp = Temp::new("campaign-page");
        let root = home.clone().unwrap_or_else(|| temp.stub());
        let saves = temp.0.join("saves");
        fs::create_dir_all(&saves).expect("saves");
        // A game of the list's that was won says nothing of the campaign.
        temp.noted("britain-001", 0);
        let mut screen = launcher(temp.shelf(), Ok(root.clone()));
        assert_eq!(
            placed(&screen, Target::Campaign).label,
            "Campaign: 16 scenarios"
        );
        click(&mut screen, Target::Campaign);
        assert_eq!(screen.stage().expect("the first").map, "Go West!");
        let none = screen.draw();
        click(&mut screen, Target::Back);
        assert!(screen.stage().is_none());

        let mut record = Record::beside(&saves);
        let reached = [Mark::Gold, Mark::Silver, Mark::Bronze, Mark::Lost];
        for (stage, mark) in STAGES.iter().zip(reached) {
            record
                .note(stage.map, mark, Played::Alone)
                .expect("written");
        }
        let words = "Campaign: medals on 3 of 16";
        assert_eq!(placed(&screen, Target::Campaign).label, words);
        click(&mut screen, Target::Campaign);
        // The lost one is proposed again.
        assert_eq!(screen.stage().expect("the fourth").map, "Texas Tea");
        let shown = screen.draw();
        let mark = |index: usize| {
            let r = screen.rect_of(Target::Stage(index)).expect("a row");
            let end = rt3play::chrome::Rect {
                x: r.right() - 20,
                w: 18,
                ..r
            };
            let pixels = |frame: &raster2d::Frame| -> Vec<[u8; 3]> {
                let rows = end.y..end.bottom();
                rows.flat_map(|y| (end.x..end.right()).map(move |x| (x, y)))
                    .map(|(x, y)| frame.pixel(x as u32, y as u32))
                    .collect()
            };
            (pixels(&shown), pixels(&none))
        };
        for index in 0..3 {
            let (now, before) = mark(index);
            assert_ne!(now, before, "{index}");
            let coins: Vec<_> = (0..3).filter(|one| *one != index).map(mark).collect();
            assert!(coins.iter().all(|(other, _)| *other != now), "{index}");
        }
        let (now, before) = mark(5);
        assert_eq!(now, before, "nothing was played there");

        // Every row can be hit, lies on no other and holds its words, and all that is said
        // stands over the buttons.
        let targets = screen.targets();
        for (index, a) in targets.iter().enumerate() {
            let r = a.rect;
            assert!(r.x >= 0 && r.right() <= 800 && r.bottom() <= 600);
            for b in &targets[index + 1..] {
                let clear = r.right() <= b.rect.x
                    || b.rect.right() <= r.x
                    || r.bottom() <= b.rect.y
                    || b.rect.bottom() <= r.y;
                assert!(clear, "{:?} and {:?} overlap", a.target, b.target);
            }
        }
        for (index, stage) in STAGES.iter().enumerate() {
            click(&mut screen, Target::Stage(index));
            assert_eq!(screen.stage().expect("a map").map, stage.map);
            assert!(screen.has_room_for_the_campaign(), "{}", stage.map);
            let named = &screen.words_of_the_campaign()[0].0;
            assert!(named.contains(stage.map), "{named}");
            assert!(placed(&screen, Target::Play).enabled, "{}", stage.map);
        }
        // No Expert here.
        let mut levels = Vec::new();
        for _ in 0..4 {
            levels.push(placed(&screen, Target::Level).label);
            click(&mut screen, Target::Level);
        }
        let level = |name: &str| format!("Level: {name}");
        assert_eq!(levels, ["Normal", "Hard", "Easy", "Normal"].map(level));
        // Who plays is said here too, and where the bot cannot.
        for (index, stage) in STAGES.iter().enumerate() {
            click(&mut screen, Target::Stage(index));
            let who = placed(&screen, Target::WithTheBot);
            let can = !["Go West!", "War Effort"].contains(&stage.map);
            assert_eq!(who.enabled, can, "{}", stage.map);
            assert_eq!(who.label.ends_with("bot: no"), can, "{}", who.label);
        }
        if let Some(dir) = std::env::var_os("RT3_SCENARIO_SHOTS") {
            click(&mut screen, Target::Stage(3));
            let path = PathBuf::from(dir).join("campaign.png");
            fs::write(path, raster2d::png(&screen.draw())).expect("written");
        }
    }
}

/// A medal won together with the bot has its word beside it, on each map and at each size, and
/// the page says what was won alone. `RT3_SCENARIO_SHOTS` names a folder for pictures.
#[test]
fn a_medal_won_together_is_marked_on_the_page() {
    use rt3ctl::whose::Played;
    use rt3play::launch::campaign::{Mark, Record, STAGES};
    let home = home();
    let temp = Temp::new("campaign-marked");
    let root = home.clone().unwrap_or_else(|| temp.stub());
    let saves = temp.0.join("saves");
    fs::create_dir_all(&saves).expect("saves");
    let mut record = Record::beside(&saves);
    for stage in &STAGES {
        for (mark, played) in [
            (Mark::Silver, Played::Alone),
            (Mark::Gold, Played::Together),
        ] {
            record.note(stage.map, mark, played).expect("written");
        }
    }
    let skins = [
        Some(Skin::plain()),
        home.as_ref().and_then(|home| Skin::load(home).ok()),
    ];
    for (art, skin) in skins.into_iter().flatten().map(Rc::new).enumerate() {
        for size in [(640, 480), (800, 600), (1280, 800), (2560, 1440)] {
            let root = Ok(root.clone());
            let mut screen = Launcher::new(size, Rc::clone(&skin), Some(temp.shelf()), root);
            let label = placed(&screen, Target::Campaign).label;
            assert_eq!(label, "Campaign: medals on 16 of 16");
            click(&mut screen, Target::Campaign);
            // A long title is shorter beside the word, and can still be told from the others.
            let titles = (0..STAGES.len()).map(|index| screen.title_in_its_row(index));
            let titles: std::collections::BTreeSet<String> = titles.collect();
            assert_eq!(titles.len(), STAGES.len(), "{size:?}: {titles:?}");
            let shortest = titles.iter().map(|title| title.len()).min();
            assert!(shortest >= Some(8), "{size:?}: {titles:?}");
            assert!(screen.draw().width == size.0);
            for (index, stage) in STAGES.iter().enumerate() {
                click(&mut screen, Target::Stage(index));
                let room = screen.has_room_for_the_campaign();
                assert!(room, "{size:?}: {}", stage.map);
                let words = &screen.words_of_the_campaign()[1].0;
                let both = "Won: gold, together; silver alone.";
                assert!(words.contains(both), "{words}");
            }
            let frame = screen.draw();
            if let Some(dir) = std::env::var_os("RT3_SCENARIO_SHOTS") {
                let path = PathBuf::from(dir).join(format!("marked-{art}-{}.png", size.0));
                fs::write(path, raster2d::png(&frame)).expect("written");
            }
        }
    }
}

/// Medals that were kept before they were marked: those of which a game that is still there
/// shows that it was won together are marked, and the others stand as they were.
#[test]
fn an_older_campaign_is_marked_as_far_as_its_games_show_it() {
    use rt3play::launch::campaign::{Record, RECORD};
    let temp = Temp::new("campaign-older");
    let saves = temp.0.join("saves");
    // A game of the campaign that ended so, and whether the bot sat there.
    let game = |name: &str, map: &str, outcome: &str, together: bool| {
        temp.noted(name, 0);
        let note = saves.join(format!("{name}.note"));
        let text = fs::read_to_string(&note).expect("a note");
        let mut lines: Vec<&str> = text.lines().collect();
        (lines[3], lines[5]) = (map, outcome);
        fs::write(&note, lines.join("\n") + "\n").expect("written");
        fs::write(saves.join(format!("{name}.campaign")), "of the campaign\n").expect("a sign");
        if together {
            let line = "{\"what\": \"gave\", \"first\": 0, \"by\": [], \"did\": [\"a tower\"]}\n";
            fs::write(saves.join(format!("{name}.record")), line).expect("a record");
        }
    };
    let (gold, silver) = ("gold medal won", "silver medal won");
    game("britain-001", "Britain", gold, true);
    game("britain-002", "Britain", silver, false);
    // The same medal was won alone too.
    game("texas-tea-001", "Texas Tea", gold, true);
    game("texas-tea-002", "Texas Tea", gold, false);
    // The one won together came to less than what is kept.
    game("dutchlantis-001", "Dutchlantis", silver, true);
    let before = "gold Britain\ngold Texas Tea\ngold Dutchlantis\nsilver Germantown\n";
    fs::write(saves.join(RECORD), before).expect("an older file");
    let check = || {
        let record = Record::beside(&saves);
        for (map, words) in [
            ("Britain", "gold, together; silver alone"),
            ("Texas Tea", "gold"),
            ("Dutchlantis", "gold"),
            ("Germantown", "silver"),
        ] {
            assert_eq!(record.best(map).words().as_deref(), Some(words), "{map}");
        }
    };
    // The start screen reads no games for it: the medals are there, and the marks not yet.
    let best = Record::beside(&saves).best("Britain");
    assert_eq!(best.words().as_deref(), Some("gold"));
    // The page finds the marks and writes them down, and they hold when the games are gone.
    let mut screen = launcher(temp.shelf(), Ok(temp.stub()));
    click(&mut screen, Target::Campaign);
    check();
    fs::remove_file(saves.join("britain-001.campaign")).expect("gone");
    check();
    let text = fs::read_to_string(saves.join(RECORD)).expect("it is there");
    assert_eq!(text, before, "the medals' own file stays as it was");
}

/// A map of the campaign is begun with the bot beside the player from its page, and the bot can
/// play each where the button says so.
#[test]
fn a_game_of_the_campaign_is_begun_together_with_the_bot() {
    use rt3play::launch::campaign::STAGES;
    let Some(home) = home() else { return };
    let temp = Temp::new("campaign-with-the-bot");
    for (index, stage) in STAGES.iter().enumerate() {
        let mut screen = launcher(temp.shelf(), Ok(home.clone()));
        click(&mut screen, Target::Campaign);
        click(&mut screen, Target::Stage(index));
        let can = placed(&screen, Target::WithTheBot).enabled;
        // It stays as it was set for the map before.
        if can && !screen.with_the_bot() {
            click(&mut screen, Target::WithTheBot);
        }
        let started = start(&mut screen, Target::Play).expect("a game");
        let beside = started.pair.beside();
        assert_eq!(beside.is_some(), can, "{}", stage.map);
        assert!(started.pair.is_of_the_campaign());
        let why = rt3ctl::player::why_not(started.host.session());
        assert_eq!(why.is_none(), can, "{}: {why:?}", stage.map);
    }
}

/// The sheet at the end of a game of the campaign says what is kept there, and has room for it.
#[test]
fn the_sheet_at_the_end_says_what_the_campaign_keeps() {
    let Some(home) = home() else { return };
    let temp = Temp::new("campaign-end");
    let mut screen = launcher(temp.shelf(), Ok(home));
    click(&mut screen, Target::Campaign);
    let mut started = start(&mut screen, Target::Play).expect("a game");
    let (chrome, host) = (&mut started.chrome, &mut started.host);
    chrome.close_briefing();
    chrome.tell_campaign(Some(true));
    let kept = "gold, together; silver alone";
    chrome.tell_medal(Some(kept.to_string()));
    for size in [(640, 480), (800, 600), (1280, 800), (2560, 1440)] {
        rt3play::launch::resize(chrome, host, size);
        let state = host.chrome_state(true);
        chrome.set_outcome(None, Some("pending"));
        chrome.set_outcome(Some("Gold medal"), Some("gold in January 1840"));
        let words = chrome.medal_words();
        let wanted = "In the campaign: gold, together; silver alone.";
        assert_eq!(words.as_deref(), Some(wanted));
        let spare = chrome.result_spare(&state).expect("the sheet is open");
        assert!(spare >= 0, "{size:?}: {spare}");
        let world = host.frame().expect("the world");
        let frame = chrome.compose(&world, &state);
        if let Some(dir) = std::env::var_os("RT3_SCENARIO_SHOTS") {
            let path = PathBuf::from(dir).join(format!("end-{}.png", size.0));
            fs::write(path, raster2d::png(&frame)).expect("written");
        }
    }
    // A game that is not of the campaign says nothing of it.
    chrome.tell_campaign(None);
    assert_eq!(chrome.medal_words(), None);
}

/// A game that is begun on the page is of the campaign, and so is one that goes on from its
/// state; one of the list is not. How it ends is noted, and the best stays.
#[test]
fn a_game_of_the_campaign_leaves_its_mark() {
    use rt3play::chrome::Named;
    use rt3play::launch::campaign::{Mark, Record};
    let Some(home) = home() else { return };
    let temp = Temp::new("campaign-game");
    let saves = temp.0.join("saves");
    let mut screen = launcher(temp.shelf(), Ok(home.clone()));
    click(&mut screen, Target::Campaign);
    let mut started = start(&mut screen, Target::Play).expect("a game");
    assert_eq!(started.pair.name, "go-west-001");
    assert!(started.pair.is_of_the_campaign());
    let session = started.host.session().clone();
    let note = |pair: &Pair, mark| {
        pair.note_for_the_campaign(&session, mark).expect("noted");
        Record::beside(&saves).mark("Go West!")
    };
    assert_eq!(note(&started.pair, Mark::Lost), Some(Mark::Lost));
    started.host.give_name(Named::State, "early").expect("kept");
    drop(started);

    let mut screen = launcher(temp.shelf(), Ok(home.clone()));
    let label = placed(&screen, Target::Game(1)).label;
    let other = placed(&screen, Target::Game(0)).label;
    let labels = [label, other];
    let named = |words: &str| labels.iter().any(|label| label.contains(words));
    assert!(named("Go West!, campaign, January 1840"), "{labels:?}");
    let index = screen.games().iter().position(|one| one.state.is_some());
    click(&mut screen, Target::Game(index.expect("the state")));
    let from = start(&mut screen, Target::Continue).expect("a game from it");
    assert_eq!(from.pair.name, "go-west-002");
    assert!(from.pair.is_of_the_campaign());
    assert_eq!(note(&from.pair, Mark::Silver), Some(Mark::Silver));
    assert_eq!(note(&from.pair, Mark::Bronze), Some(Mark::Silver));
    drop(from);

    let mut screen = launcher(temp.shelf(), Ok(home));
    let own = start(&mut screen, Target::New).expect("a game of the list's");
    assert!(!own.pair.is_of_the_campaign());
    assert_eq!(note(&own.pair, Mark::Gold), Some(Mark::Silver));
}

/// The start screen says that one can play together with the bot, and on which maps one cannot;
/// a game that is begun so has the bot beside it from the first day.
#[test]
fn a_game_is_begun_together_with_the_bot_from_the_start_screen() {
    use rt3play::launch::OFFERS;
    let Some(home) = home() else { return };
    let temp = Temp::new("with-the-bot");
    let mut screen = launcher(temp.shelf(), Ok(home.clone()));
    let choose = |screen: &mut Launcher, map: &str| {
        click(screen, Target::Another);
        let at = OFFERS.iter().position(|offer| offer.map == map);
        click(screen, Target::Offer(at.expect("offered")));
    };
    let says = |screen: &Launcher| placed(screen, Target::WithTheBot).label;
    for map in ["Go West!", "War Effort"] {
        choose(&mut screen, map);
        assert!(!placed(&screen, Target::WithTheBot).enabled, "{map}");
        assert!(!screen.with_the_bot(), "{map}");
        assert!(says(&screen).contains("bot"), "{map}: {}", says(&screen));
    }
    // Each map has the switch whole, and over no other button.
    for offer in OFFERS {
        choose(&mut screen, offer.map);
        let own = placed(&screen, Target::WithTheBot).rect;
        let others = screen.targets().into_iter();
        for other in others.filter(|one| one.target != Target::WithTheBot) {
            let apart = own.right() <= other.rect.x
                || other.rect.right() <= own.x
                || own.bottom() <= other.rect.y
                || other.rect.bottom() <= own.y;
            assert!(apart, "{}: {:?}", offer.map, other.target);
        }
    }
    choose(&mut screen, "Ireland");
    let started = start(&mut screen, Target::New).expect("a game");
    assert_eq!(started.pair.beside(), None, "alone, as it stands at first");
    drop(started);
    let mut screen = launcher(temp.shelf(), Ok(home));
    choose(&mut screen, "Ireland");
    click(&mut screen, Target::WithTheBot);
    assert!(says(&screen).ends_with("bot: yes"));
    let started = start(&mut screen, Target::New).expect("a game");
    assert_eq!(started.pair.beside().as_deref(), Some(""));
}

/// Who plays stays as the player set it last: on the start screen, on the campaign's page and
/// the next time alike, and the other options with it.
#[test]
fn who_plays_stays_as_it_was_set() {
    use rt3play::launch::{campaign::STAGES, OFFERS};
    use rt3play::options::{Kept, Options};
    let Some(home) = home() else { return };
    let temp = Temp::new("who-plays");
    fs::create_dir_all(temp.0.join("saves")).expect("saves");
    let kept = || Kept::beside(Some(&temp.shelf())).options();
    let other = Options {
        music: 15,
        ..Options::default()
    };
    Kept::beside(Some(&temp.shelf())).keep(other);
    let open = || {
        let mut screen = launcher(temp.shelf(), Ok(home.clone()));
        click(&mut screen, Target::Another);
        let at = OFFERS.iter().position(|offer| offer.map == "Ireland");
        click(&mut screen, Target::Offer(at.expect("offered")));
        screen
    };
    let campaign = |screen: &mut Launcher| {
        click(screen, Target::Campaign);
        let at = STAGES.iter().position(|stage| stage.map == "Britain");
        click(screen, Target::Stage(at.expect("a stage")));
    };
    let mut screen = open();
    assert!(!screen.with_the_bot(), "alone, until it is set");
    click(&mut screen, Target::WithTheBot);
    campaign(&mut screen);
    assert!(screen.with_the_bot(), "on the other page too");
    let mut screen = open();
    assert!(screen.with_the_bot(), "the next time");
    let set = Options {
        with_the_bot: true,
        ..other
    };
    assert_eq!(kept(), set);
    // A map that the bot cannot play does not change it.
    click(&mut screen, Target::Campaign);
    click(&mut screen, Target::Stage(0));
    assert!(!screen.with_the_bot());
    click(&mut screen, Target::Back);
    assert!(screen.with_the_bot());
    // And back again, from the campaign's page.
    campaign(&mut screen);
    click(&mut screen, Target::WithTheBot);
    assert!(!open().with_the_bot());
    assert_eq!(kept(), other);
}

/// The list keeps apart what one played alone, together with the bot, and what the bot played a
/// part of; a state that is kept of a game has its record too. One of the campaign that is
/// played together counts there, and one that the bot played in does not.
#[test]
fn the_list_says_who_played() {
    use rt3ctl::diary::{Diary, BOT_PLAYS};
    use rt3ctl::whose::{self, Whose};
    use rt3play::chrome::Named;
    use rt3play::launch::campaign::{Mark, Record};
    let Some(home) = home() else { return };
    let temp = Temp::new("who-played");
    let saves = temp.0.join("saves");
    let mut screen = launcher(temp.shelf(), Ok(home.clone()));
    click(&mut screen, Target::Campaign);
    let mut started = start(&mut screen, Target::Play).expect("a game");
    let session = started.host.session().clone();
    let labels = || {
        let screen = launcher(temp.shelf(), Ok(home.clone()));
        let all = 0..screen.games().len();
        all.map(|one| placed(&screen, Target::Game(one)).label)
            .collect::<Vec<_>>()
    };
    assert_eq!(labels(), ["Go West!, campaign, January 1840"]);
    let line = whose::gave(&session, &[], &["a tower".to_string()]);
    started.pair.write_down(&[line], &started.host);
    assert_eq!(labels(), ["Go West!, campaign, together, January 1840"]);
    started.host.give_name(Named::State, "early").expect("kept");
    let all = labels();
    let state = all.iter().find(|label| label.contains("early"));
    assert!(
        state.expect("the state").contains(", together, "),
        "{all:?}"
    );
    let pair = &started.pair;
    pair.note_for_the_campaign(&session, Mark::Silver)
        .expect("noted");
    let record = Record::beside(&saves);
    assert_eq!(record.mark("Go West!"), Some(Mark::Silver));
    // It counts, and is marked; the sheet at the end says the same.
    let words = record.best("Go West!").words();
    assert_eq!(words.as_deref(), Some("silver, together"));
    assert_eq!(pair.kept_by_the_campaign(&session), words);
    let mut diary = Diary::default();
    diary.hand(&session, BOT_PLAYS);
    diary.save(&pair.checkpoint, 0).expect("written");
    let all = labels();
    assert!(
        all.iter()
            .any(|label| label.contains(", partly the bot's, ")),
        "{all:?}"
    );
    pair.note_for_the_campaign(&session, Mark::Gold)
        .expect("passed by");
    assert_eq!(Record::beside(&saves).mark("Go West!"), Some(Mark::Silver));
    assert_eq!(Whose::Taken.words(), "Proposed by the bot, taken by you.");
}

/// The list of the scenarios stands whole on its board, however many there are and however
/// large the window is: no button lies over a name, and each can be hit.
/// The page of each scenario, and those of the campaign and of the recorded games, have room
/// for their words on their buttons.
#[test]
fn every_word_has_room_on_the_start_screens_buttons() {
    let temp = Temp::new("words");
    temp.noted("go-west-001", 100);
    let home = home();
    let skins = [
        Some(Skin::plain()),
        home.as_ref().and_then(|home| Skin::load(home).ok()),
    ];
    for skin in skins.into_iter().flatten().map(Rc::new) {
        for size in [
            (640, 480),
            (800, 600),
            (1024, 768),
            (1707, 960),
            (2560, 1440),
        ] {
            let root = Ok(home.clone().unwrap_or_else(|| temp.stub()));
            let mut screen = Launcher::new(size, Rc::clone(&skin), Some(temp.shelf()), root);
            screen.draw();
            // At two sizes all of them, and those with the longest names at each.
            let long = ["Chicago to New York", "Mississippi Valley", "Italy"];
            let offers = OFFERS.iter().enumerate();
            let offers =
                offers.filter(|(_, one)| [640, 1024].contains(&size.0) || long.contains(&one.map));
            for (offer, _) in offers {
                click(&mut screen, Target::Another);
                click(&mut screen, Target::Offer(offer));
                screen.draw();
            }
            for page in [
                Target::Drawing,
                Target::Campaign,
                Target::Back,
                Target::Wins,
            ] {
                click(&mut screen, page);
                screen.draw();
            }
            // What is said while something is opened or changed.
            for waits in [
                Target::New,
                Target::Sandbox,
                Target::Continue,
                Target::Edition,
            ] {
                let root = Ok(home.clone().unwrap_or_else(|| temp.stub()));
                let mut screen = Launcher::new(size, Rc::clone(&skin), Some(temp.shelf()), root);
                click(&mut screen, waits);
                screen.draw();
            }
            let cramped = skin.cramped();
            assert!(cramped.is_empty(), "{size:?}: no room: {cramped:?}");
            let cut = skin.cut();
            assert!(cut.is_empty(), "{size:?}: cut off: {cut:?}");
        }
    }
}

#[test]
fn every_scenario_stands_clear_of_the_buttons() {
    let temp = Temp::new("offers");
    // The list opens for an installation alone.
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        return;
    };
    for size in [
        (640, 480),
        (800, 600),
        (1024, 768),
        (1707, 960),
        (2560, 1440),
    ] {
        let search = rt3play::launch::Search {
            path: Some(home.clone()),
            ..rt3play::launch::Search::default()
        };
        let mut screen = Launcher::start(size, Some(temp.shelf()), search, true);
        click(&mut screen, Target::Another);
        let targets = screen.targets();
        let names = targets
            .iter()
            .filter(|one| matches!(one.target, Target::Offer(_)));
        assert_eq!(names.count(), OFFERS.len());
        for (index, a) in targets.iter().enumerate() {
            let r = a.rect;
            assert!(r.x >= 0 && r.right() <= size.0 as i64 && r.bottom() <= size.1 as i64);
            for b in &targets[index + 1..] {
                let clear = r.right() <= b.rect.x
                    || b.rect.right() <= r.x
                    || r.bottom() <= b.rect.y
                    || b.rect.bottom() <= r.y;
                assert!(clear, "{size:?}: {} and {} overlap", a.label, b.label);
            }
        }
        if let Some(dir) = std::env::var_os("RT3_SCENARIO_SHOTS") {
            let path = PathBuf::from(dir).join(format!("offers-{}.png", size.0));
            fs::write(path, raster2d::png(&screen.draw())).expect("written");
        }
    }
}
