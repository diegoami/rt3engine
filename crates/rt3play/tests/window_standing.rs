//! The railway a game starts with, in the window (#420), by mouse at 800 × 600: the start
//! says what the player takes over, the pointer says what track is and whose, trains that
//! stood are sent elsewhere and track is laid on. Over an authored map, and over the
//! installation's; those tests skip themselves without `RT3_HOME`.

mod common;
use std::path::PathBuf;

use client_core::view::ZoomLevel;
use client_core::Tool;
use common::old_line::{game, said_at, Z};
use common::*;
use engine::bridge::BridgeKind;
use engine::effects::EVENTS_VERSION;
use engine::session::{Session, SessionOrder, BUILT_STATION_BASE};
use engine::standing::{Carrier, Line, Railway};
use rt3play::chrome::{Camera, Control};

/// No key is named to a player who has a mouse.
fn no_keys(words: &str) {
    for key in ["Esc", "Enter", "Space", "press", "key"] {
        assert!(!words.contains(key), "{key}: {words}");
    }
}

#[test]
fn the_start_says_what_is_taken_over_and_whose_the_rest_is() {
    assert_eq!(EVENTS_VERSION, 3);
    let mut window = over(game());
    window.click_control(Control::Start, 50);
    settle(&mut window, 60);
    let news = window.host.news(false);
    let card = &news.cards[0];
    assert_eq!(card.title.as_deref(), Some("You take over Old Line"));
    for words in [
        "20 miles of track, all double, all under a wire, 1 mile on bridges and 2 miles in tunnels",
        "2 stations, 1 service building and 2 trains",
        "One of the trains has no stops yet",
        "Rival & Sons has 20 miles of track on this map too",
        "nobody runs them",
    ] {
        assert!(card.words.contains(words), "{words}: {}", card.words);
    }
    no_keys(&card.words);
    assert!(window.chrome.news_sheet().is_some(), "it is open");
    window.read_on(100);
    assert!(window.chrome.news_sheet().is_none());
    // It is drawn otherwise than an empty map.
    let with = window.frame();
    let mut empty = over(session());
    empty.click_control(Control::Start, 50);
    assert!(!changed(&with, &empty.frame()).is_empty());
}

#[test]
fn the_pointer_says_what_track_is_and_whose() {
    let mut window = over(game());
    window.click_control(Control::Start, 50);
    window.read_on(60);
    let own = said_at(&mut window, [1_200.0, Z], 100);
    let words = [
        "Your track, from before you took over",
        "Double track with a wire, on the ground",
    ];
    assert_eq!(own, words);
    let tunnel = said_at(&mut window, [1_620.0, Z], 200);
    assert_eq!(tunnel[1], "Double track with a wire, in a tunnel");
    let tower = said_at(&mut window, [1_480.0, Z - 50.0], 300);
    assert_eq!(
        tower,
        ["Middle Tower", "Your trains take on water and sand here"]
    );
    let other = said_at(&mut window, [1_200.0, Z - 400.0], 400);
    assert_eq!(other[0], "The track of Rival & Sons");
    assert_eq!(other[2], "Nobody runs it in this version");
    assert!(said_at(&mut window, [1_200.0, Z + 500.0], 500).is_empty());
    for words in own.iter().chain(&tunnel).chain(&tower).chain(&other) {
        no_keys(words);
    }
}

#[test]
fn it_is_built_on_and_its_idle_train_is_sent() {
    let mut window = over(game());
    window.click_control(Control::Start, 50);
    window.read_on(60);
    // Nothing can be taken back yet.
    window.click_control(Control::Tool(Tool::Track), 100);
    window.click_control(Control::Undo, 150);
    assert!(window.host.orders().is_empty());
    let notice = window.host.notice().expect("it says so");
    assert!(notice.contains("nothing to undo"), "{notice}");
    // From the west end of the line, by a drag.
    window.host.look_at([600.0, Z + 100.0]);
    let from = pixel_in(&window, [600.0, Z]);
    let to = pixel_in(&window, [420.0, Z + 20.0]);
    window.poll(&pointer(Some(from), false, 0.0, 400));
    window.poll(&pointer(Some(from), true, 0.0, 440));
    window.poll(&pointer(Some(to), true, 0.0, 480));
    window.poll(&pointer(Some(to), true, 0.0, 520));
    window.poll(&pointer(Some(to), false, 0.0, 560));
    assert_eq!(window.host.session().network().paths().len(), 2);
    window.click_control(Control::Undo, 700);
    assert_eq!(window.host.session().network().paths().len(), 1);
    let guide = window.host.guide().next;
    assert_eq!(guide, "Next: give train 2 its stops (the train hammer).");
    window.click_control(Control::Tool(Tool::Train), 800);
    settle(&mut window, 850);
    for (index, station) in [0, 1].iter().enumerate() {
        let stop = Control::AddStop(BUILT_STATION_BASE + station);
        window.click_control(stop, 900 + 60 * index as u64);
    }
    window.click_control(Control::Dispatch, 1_100);
    let orders = window.host.orders();
    let sent = matches!(
        orders.last().expect("one").order,
        SessionOrder::AssignSchedule { train: 2, .. }
    );
    assert!(sent, "{orders:?}");
}

/// A directory of its own for a pair, gone with it.
struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let name = format!("rt3play-standing-{tag}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        Dir(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A viewing aid when a directory is named; never committed.
fn dump(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_FRAME_DUMP") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("the dump directory");
        let png = raster2d::png(&window.frame());
        std::fs::write(dir.join(format!("{name}.png")), png).expect("png");
    }
}

/// The middles of the pieces of a kind in the player's railway, or in the others'.
fn all(session: &Session, own: bool, wanted: impl Fn(Carrier) -> bool) -> Vec<[f64; 2]> {
    let all = session.railways().expect("some stand");
    let terrain = &session.world().terrain;
    let size = 92.0 * terrain.cols.min(terrain.rows) as f64;
    let railways: Vec<&Railway> = match own {
        true => all.own.iter().collect(),
        false => all.others.iter().collect(),
    };
    let lines = railways.into_iter().flat_map(|one| &one.lines);
    lines
        .flat_map(Line::whole_pieces)
        .filter(|(piece, _)| wanted(piece.carrier))
        // The view can be centred on it.
        .filter(|(_, at)| {
            at.iter()
                .all(|value| (3_000.0..size - 3_000.0).contains(value))
        })
        .map(|(_, middle)| middle)
        .collect()
}

fn look(window: &mut Window, at: [f64; 2], zoom: ZoomLevel, name: &str, t_ms: u64) {
    while window.host.view().zoom_level() != zoom {
        let nearer = window.host.view().zoom_level() < zoom;
        window.host.move_camera(match nearer {
            true => Camera::ZoomIn,
            false => Camera::ZoomOut,
        });
    }
    window.host.look_at(at);
    settle(window, t_ms);
    dump(window, name);
}

/// Maps of the installation with a railway, with its own art.
#[test]
fn the_maps_own_railways_stand_in_the_window() {
    for (map, name, title) in [
        ("Japan Trembles", "japan", Some("You take over Honshu Fire")),
        (
            "Poland",
            "poland",
            Some("You take over Polish National Railway"),
        ),
        (
            "War Effort",
            "war-effort",
            Some("You take over Gateway Eastern"),
        ),
        ("East Coast, USA", "east-coast", None),
    ] {
        let dir = Dir::new(name);
        let Some(mut window) = Installed::open_map(&dir.0, map, (WIDTH, HEIGHT), true) else {
            eprintln!("RT3_HOME unset; skipping the maps' own railways");
            return;
        };
        window.click_control(Control::Start, 50);
        settle(&mut window, 60);
        let news = window.host.news(false);
        assert_eq!(news.cards[0].title.as_deref(), title, "{map}");
        no_keys(&news.cards[0].words);
        dump(&mut window, &format!("{name}-start"));
        window.read_on(100);
        let own = title.is_some();
        let tunnel = |carrier| carrier == Carrier::Built(BridgeKind::Tunnel);
        let bridge = |carrier| matches!(carrier, Carrier::Built(_)) && !tunnel(carrier);
        let ground = |carrier| carrier == Carrier::Ground;
        let mut t_ms = 200;
        for (what, wanted) in [
            ("ground", &ground as &dyn Fn(Carrier) -> bool),
            ("bridge", &bridge),
            ("tunnel", &tunnel),
        ] {
            let places = all(window.host.session(), own, wanted);
            // One that no hill hides from this side.
            let mut said = Vec::new();
            let seen = places.iter().skip(3).step_by(5).find(|at| {
                t_ms += 100;
                said = said_at(&mut window, **at, t_ms);
                said.len() >= 2
            });
            let Some(at) = seen.copied() else {
                // All of the tunnels of *War Effort* lie behind its mountains.
                let hidden = (map, what) == ("War Effort", "tunnel");
                assert!(places.is_empty() || hidden, "{map}: {what}");
                continue;
            };
            dump(&mut window, &format!("{name}-{what}-said"));
            for (zoom, far) in [(ZoomLevel::Detail, "near"), (ZoomLevel::Game, "game")] {
                t_ms += 100;
                look(&mut window, at, zoom, &format!("{name}-{what}-{far}"), t_ms);
            }
        }
        let at = all(window.host.session(), own, ground)[40];
        let name = format!("{name}-far");
        look(&mut window, at, ZoomLevel::Overview, &name, t_ms);
        // The game goes on as it was after it is opened again: the start is read.
        window.host.save().expect("saved");
        drop(window);
        let again = Installed::resume(&dir.0, WIDTH, HEIGHT).expect("it opens");
        let news = again.host.news(false);
        assert_eq!(news.cards[0].title.as_deref(), title);
    }
}

/// *War Effort* is played by orders to its trains alone. By the mouse: the first question, the
/// stops of the train that has none, how many cars it takes at each, and then its goods come to
/// the port and stay there.
#[test]
fn war_efforts_train_is_given_all_it_needs_by_mouse() {
    let dir = Dir::new("war-effort-orders");
    let map = "War Effort";
    let Some(mut window) = Installed::open_map(&dir.0, map, (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping War Effort's orders");
        return;
    };
    window.click_control(Control::Start, 50);
    settle(&mut window, 60);
    window.read_on(100);
    assert_eq!(window.host.session().trains().len(), 1);
    let id = |window: &Window, name: &str| {
        let session = window.host.session();
        let mut stations = session.built_stations().iter();
        stations.find(|one| one.label == name).expect(name).id
    };
    let [from, port] = ["Petersburg", "Norfolk"].map(|name| id(&window, name));
    window.click_control(Control::Tool(Tool::Train), 200);
    settle(&mut window, 250);
    dump(&mut window, "war-effort-train");
    for (nth, station) in [from, port].into_iter().enumerate() {
        let t_ms = 300 + 100 * nth as u64;
        window.click_control(Control::AddStop(station), t_ms);
        settle(&mut window, t_ms + 50);
    }
    window.click_control(Control::Dispatch, 600);
    settle(&mut window, 650);
    window.click_control(Control::TakesOn, 700);
    settle(&mut window, 750);
    window.click_control(Control::TakeAtMost(8), 800);
    // The second stop.
    window.click_control(Control::TurnChoice(-1), 900);
    window.click_control(Control::TakeAtMost(0), 1_000);
    settle(&mut window, 1_050);
    dump(&mut window, "war-effort-cars");
    let choices = |window: &Window| {
        let trains = window.host.session().trains();
        trains[0].choices.expect("it is told what to take").clone()
    };
    let most = choices(&window).most;
    assert_eq!([most.at(from, 4), most.at(port, 4)], [8, 0]);
    window.click_control(Control::LeaveCargo, 1_100);
    window.host.advance(180);
    settle(&mut window, 1_200);
    dump(&mut window, "war-effort-hauled");
    let there = window.host.session().goods(port).into_iter();
    let there: Vec<(String, f64)> = there
        .filter(|one| one.loads > 0.0)
        .map(|one| (one.cargo, one.loads))
        .collect();
    assert_eq!(there, [("Ammunition".to_string(), 4.0)]);
}

/// Where companies share track a drag begins and ends on another's line as on one's own, and
/// the stations that hang together over it are offered for one train. In a game without that
/// the same drag ends beside the line, on nothing.
#[test]
fn a_drag_joins_another_companys_line() {
    use engine::track::{Join, TrackWorld};
    let theirs = Z - 400.0;
    let shared = game().with_shared_track().expect("before any order");
    for (session, joins) in [(shared, true), (game(), false)] {
        let mut window = over(session);
        window.click_control(Control::Start, 50);
        window.read_on(60);
        window.click_control(Control::Tool(Tool::Track), 100);
        assert_eq!(window.host.session().track_world().shares_track(), joins);
        let mut t_ms = 200;
        let mut drag = |window: &mut Window, from: [f64; 2], to: [f64; 2]| {
            window.host.look_at([from[0], (from[1] + to[1]) / 2.0]);
            let [from, to] = [from, to].map(|at| pixel_in(window, at));
            for (at, down) in [(from, false), (from, true), (to, true), (to, true)] {
                window.poll(&pointer(Some(at), down, 0.0, t_ms));
                t_ms += 40;
            }
            let said = window.host.track_preview().map(|one| one.end);
            window.poll(&pointer(Some(to), false, 0.0, t_ms));
            t_ms += 400;
            said
        };
        let laid = |window: &Window| {
            let network = window.host.session().network();
            (network.paths().len(), network.joins().last().copied())
        };
        // From the west end of one's own line to the other's, a few units beside it.
        drag(&mut window, [600.0, Z], [604.0, theirs + 6.0]);
        let there = Join::Another { company: 2 };
        let (count, last) = laid(&window);
        println!("{joins}: {count} {last:?} {:?}", window.host.message());
        if joins {
            assert_eq!(count, 2);
            assert_eq!(last.expect("laid")[1], Some(there));
        } else {
            assert!(count == 1 || last.expect("laid")[1].is_none());
        }
        // And from the other's line to nowhere.
        let before = laid(&window).0;
        drag(&mut window, [1_800.0, theirs], [2_000.0, theirs - 200.0]);
        let (count, last) = laid(&window);
        println!("{joins}: {count} {last:?} {:?}", window.host.message());
        assert_eq!(count, before + usize::from(joins));
        if joins {
            assert_eq!(last.expect("laid")[0], Some(there));
        }
    }
}

/// *War Effort* from its briefing to gold, by the mouse alone: each of three trains is given
/// one chain of stops and all its cars, as soon as the map has given it. The guide names a
/// train that stands without stops, and says how much has come and how long is left.
#[test]
fn war_effort_is_won_by_mouse() {
    use engine::session::Outcome;
    const PLAN: [&[&str]; 3] = [
        &[
            "Roanoke Junction",
            "Norfolk",
            "Philadephia",
            "New York Crossing",
            "Baltimore",
            "Norfolk",
            "Petersburg",
            "Norfolk",
            "Danville Junction",
            "Lynchburg Crossing",
            "Norfolk",
        ],
        &[
            "Winchester",
            "Washington D.C.",
            "New York Crossing",
            "Lynchburg Crossing",
            "Norfolk",
            "Salisbury",
            "New York Crossing",
        ],
        &[
            "Washington D.C.",
            "Norfolk",
            "Baltimore",
            "Dale City",
            "New York Crossing",
            "Harrisonburg",
        ],
    ];
    let dir = Dir::new("war-effort-won");
    let Some(mut window) = Installed::open_map(&dir.0, "War Effort", (1280, 960), true) else {
        eprintln!("RT3_HOME unset; skipping War Effort's gold");
        return;
    };
    let mut t_ms = 1_000;
    settle(&mut window, t_ms);
    let state = window.host.chrome_state(true);
    assert!(window.chrome.briefing_spare(&state) >= 0, "it is whole");
    let words = window.chrome.briefing_text(&state);
    assert!(
        words.contains("Without a medal it is lost in 1949."),
        "{words}"
    );
    window.click_control(Control::Start, t_ms);
    settle(&mut window, t_ms + 50);
    // The electric locomotive, the one near Charlottsville, and a third.
    let mut answers = [1, 0, 0].into_iter();
    let mut plan = PLAN.iter();
    while window.host.session().outcome() == Outcome::Pending {
        t_ms += 1_000;
        assert!(t_ms < 10_000_000, "it ends");
        if window.chrome.news_sheet().is_some() {
            if window.chrome.rect_of(Control::Answer(0)).is_none() {
                window.click_control(Control::CloseNews, t_ms);
                continue;
            }
            // A click too many where Close stood gives no answer.
            let close = window.chrome.news_rect().expect("a sheet");
            let (x, y) = (
                close.centre().0 as f32,
                (close.y + close.h * 13 / 16) as f32,
            );
            let answer = answers.next().expect("three questions");
            assert_eq!(window.click((x, y), t_ms).clicks, []);
            window.click_control(Control::Answer(answer), t_ms + 100);
            settle(&mut window, t_ms + 200);
            window.click_control(Control::Tool(Tool::Train), t_ms + 300);
            settle(&mut window, t_ms + 350);
            let stops = plan.next().expect("three trains");
            for name in *stops {
                let session = window.host.session();
                let mut stations = session.built_stations().iter();
                let id = stations.find(|one| one.label == *name).expect(name).id;
                window.click_control(Control::AddStop(id), t_ms + 400);
                settle(&mut window, t_ms + 420);
            }
            window.click_control(Control::Dispatch, t_ms + 440);
            settle(&mut window, t_ms + 460);
            let next = window.host.guide().next;
            assert!(
                next.ends_with("take 8 cars, not 4 (its Cargo button)."),
                "{next}"
            );
            window.click_control(Control::TakesOn, t_ms + 500);
            settle(&mut window, t_ms + 550);
            window.click_control(Control::TakeAtMost(8), t_ms + 600);
            window.click_control(Control::LeaveCargo, t_ms + 700);
            continue;
        }
        window.host.advance(1);
        settle(&mut window, t_ms);
        let next = window.host.guide().next;
        let news = window.chrome.news_sheet().is_some();
        let pending = window.host.session().outcome() == Outcome::Pending;
        assert!(
            news || !pending || next.contains("of 75 loads are there. "),
            "{next}"
        );
    }
    let outcome = window.host.session().outcome().describe();
    assert_eq!(outcome, "gold in August 1948");
}
