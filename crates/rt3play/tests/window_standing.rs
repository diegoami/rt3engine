//! The railway a game starts with, in the window (#420), by mouse at 800 × 600: the start
//! says what the player takes over, the pointer says what track is and whose, trains that
//! stood are sent elsewhere and track is laid on. Over an authored map, and over the
//! installation's; those tests skip themselves without `RT3_HOME`.

mod common;
use std::path::PathBuf;

use client_core::view::ZoomLevel;
use client_core::Tool;
use common::*;
use engine::bridge::BridgeKind;
use engine::effects::EVENTS_VERSION;
use engine::session::{Session, SessionOrder, BUILT_STATION_BASE};
use engine::standing::{
    Building, Cargo, Carrier, Layout, Line, Piece, Railway, Railways, Service, Train,
};
use rt3play::chrome::{Camera, Control};

const Z: f64 = 1_500.0;

fn line(z: f64, of: impl Fn(f64) -> Carrier) -> Line {
    let x = |index: usize| 600.0 + 40.0 * index as f64;
    let kind = |index: usize| Piece::of(of(x(index)), Layout::Double, true);
    Line::new(
        (0..=40).map(|index| [x(index), z]).collect(),
        (0..=40)
            .map(|index| match of(x(index)) {
                Carrier::Built(BridgeKind::Steel) => 54.5,
                _ => 14.5,
            })
            .collect(),
        (0..40).map(kind).collect(),
        [None, None],
    )
    .expect("a line")
}

/// The two towns of the shared map on a line with a bridge and a tunnel, a train between
/// them and another without stops; and another company's line to the south.
fn game() -> Session {
    let of = |x: f64| match x {
        x if (1_280.0..1_360.0).contains(&x) => Carrier::Built(BridgeKind::Steel),
        x if (1_560.0..1_680.0).contains(&x) => Carrier::Built(BridgeKind::Tunnel),
        _ => Carrier::Ground,
    };
    let building = |name: &str, service, x: f64| Building {
        name: name.to_string(),
        service,
        slot: 90,
        at: [x, Z - 50.0],
        heading: 0.0,
        on: Some((0, [x, Z])),
        built: 1_830,
    };
    let train = |stops: Vec<usize>| Train {
        locomotive: "Planet Loco".to_string(),
        cars: 3,
        cargo: vec![Cargo::Any; stops.len()],
        stops,
        next: None,
        bought: 1_836,
        water: 1.0,
        sand: 1.0,
        oil: 1.0,
        at: None,
        paid: 0.0,
    };
    let own = Railway {
        company: 1,
        name: "Old Line".to_string(),
        lines: vec![line(Z, of)],
        buildings: vec![
            building("Westville", Service::Station(1), 1_000.0),
            building("Eastburg", Service::Station(0), 1_880.0),
            building("Middle Tower", Service::Tower, 1_480.0),
        ],
        trains: vec![train(vec![0, 1]), train(Vec::new())],
        ..Railway::default()
    };
    let other = Railway {
        company: 2,
        name: "Rival & Sons".to_string(),
        lines: vec![line(Z - 400.0, |_| Carrier::Ground)],
        ..Railway::default()
    };
    session()
        .with_freight(ore())
        .and_then(|session| session.with_trains())
        .and_then(|session| session.with_events())
        .and_then(|session| {
            session.with_railways(Railways {
                own: Some(own),
                others: vec![other],
                ..Railways::default()
            })
        })
        .expect("a game with a railway")
}

/// What stands beside the pointer over a place.
fn said_at(window: &mut Window, at: [f64; 2], t_ms: u64) -> Vec<String> {
    let spot = pixel(window, at);
    window.poll(&pointer(Some(spot), false, 0.0, t_ms));
    window.host.tool_panel().note
}

/// No key is named to a player who has a mouse.
fn no_keys(words: &str) {
    for key in ["Esc", "Enter", "Space", "press", "key"] {
        assert!(!words.contains(key), "{key}: {words}");
    }
}

#[test]
fn the_start_says_what_is_taken_over_and_whose_the_rest_is() {
    assert_eq!(EVENTS_VERSION, 1);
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
