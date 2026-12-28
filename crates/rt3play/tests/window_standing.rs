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
use engine::track::distance;
use rt3play::chrome::{Camera, Control};
use rt3play::log::Log;
use rt3play::railway::LedgerPage;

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

/// Over a rival's line in the installed *Britain*: whose a station is stands beside it, the
/// train window says before a train is sent how much of a trip is theirs, and that one between
/// two of their stations brings nothing; and so it comes.
#[test]
fn the_train_window_says_what_another_companys_track_takes() {
    use engine::track::{BuildTrackPath, Join};
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping what another's track takes");
        return;
    };
    let made = rt3ctl::session_cmd::new_map_session(&home, "Britain", 400, 7, true);
    let mut session = made.expect("a new game");
    let step = |session: &mut Session| {
        if let Some(event) = session.asked().map(|asked| asked.event.id) {
            let order = SessionOrder::AnswerChoice { event, answer: 1 };
            session.apply(order).expect("an answer");
        }
        session.step();
    };
    while session.rivals().is_empty() {
        step(&mut session);
    }
    // A station of one's own with a straight line into the middle of theirs.
    let rival = session.rivals()[0].id;
    let mut theirs: Vec<usize> = session.rivals()[0]
        .stations
        .iter()
        .map(|one| one.id)
        .collect();
    let line = session.others().iter().find(|one| one.company == rival);
    let points = line.expect("its line").lines[0].points().to_vec();
    let onto = points[points.len() / 2];
    // The one farther from there first: more of the way to it is theirs.
    let far = |id: &usize| distance(session.any_station(*id).expect("it stands").at, onto);
    theirs.sort_by(|a, b| far(b).total_cmp(&far(a)));
    let joined = (0..72).flat_map(|turn| (6..14).map(move |far| (turn, far)));
    let joined = joined.into_iter().find_map(|(turn, far)| {
        let angle = f64::from(turn) * std::f64::consts::TAU / 72.0;
        let away = f64::from(far) * 92.0;
        let at = [onto[0] + away * angle.cos(), onto[1] + away * angle.sin()];
        let mut tried = session.clone();
        let station = SessionOrder::BuildTracksideStation {
            at,
            heading: -angle,
            size: Default::default(),
        };
        tried.apply(station).ok()?;
        let own = tried.built_stations().last()?.id;
        let ends = tried.line_ends(own).into_iter();
        let near = |at: [f64; 2]| distance(at, onto);
        let (end, join, _) = ends.min_by(|a, b| near(a.0).total_cmp(&near(b.0)))?;
        let path = BuildTrackPath {
            points: vec![end, onto],
            joins: [Some(join), Some(Join::Another { company: rival })],
        };
        tried.apply(SessionOrder::BuildTrackPath(path)).ok()?;
        Some((tried, own))
    });
    let (mut session, own) = joined.expect("a way in");
    let train = SessionOrder::BuyTrain {
        locomotive: "Adler  2-2-2 Loco".to_string(),
        cars: vec!["Boxcar".to_string(); 2],
    };
    session.apply(train).expect("a train");
    let id = session.trains()[0].id;
    let both = session.share_of_others(id, &theirs).expect("a way");
    assert!(both.iter().all(|part| *part > 0.995), "{both:?}");
    let some = session
        .share_of_others(id, &[own, theirs[0]])
        .expect("a way");
    assert!(
        some.iter().all(|part| (0.05..0.95).contains(part)),
        "{some:?}"
    );

    let mut window = over(session.clone());
    window.click_control(Control::Start, 50);
    settle(&mut window, 60);
    window.read_on(70);
    window.click_control(Control::Tool(Tool::Train), 100);
    settle(&mut window, 150);
    let railway = window.host.railway();
    assert_eq!(railway.owner(own), None);
    assert!(railway
        .owner(theirs[0])
        .expect("an owner")
        .ends_with("Railway"));
    assert!(!railway.name(theirs[0]).starts_with("Station "));
    let mut told = |stops: [usize; 2], t_ms: u64| {
        for stop in stops {
            window.click_control(Control::AddStop(stop), t_ms);
            settle(&mut window, t_ms + 20);
        }
        let shared = window.host.railway().shared.expect("it is told");
        window.click_control(Control::ClearStops, t_ms + 50);
        settle(&mut window, t_ms + 70);
        shared
    };
    let (words, nothing) = told([theirs[0], theirs[1]], 200);
    assert!(nothing && words.contains("and you nothing"), "{words}");
    let (words, nothing) = told([own, theirs[0]], 400);
    assert!(
        !nothing && words.contains("% of what a trip brings"),
        "{words}"
    );

    // It is as it says: what is told is what is paid.
    let order = SessionOrder::AssignSchedule {
        train: id,
        stops: vec![own, theirs[0]],
        dwell_ticks: 1,
    };
    session.apply(order).expect("sent");
    let paid = loop {
        step(&mut session);
        let trains = session.trains();
        let last = trains[0].last.map(|trip| (trip.fare, trip.others));
        if let Some((fare, others)) = last.filter(|(fare, _)| *fare > 0.0) {
            break others / (fare + others);
        }
        assert!(session.month() < 60, "a trip that brings something");
    };
    assert!(
        some.iter().any(|part| (part - paid).abs() < 0.02),
        "{some:?}: {paid}"
    );

    // The ledger has what went to them, and adds up.
    let mut window = over(session);
    window.host.read_ledger(Some(LedgerPage::Accounts));
    let rows = window.host.railway().ledger;
    let from = rows.iter().position(|row| row.head).expect("a year");
    let year = rows[from + 1..].iter().take_while(|row| !row.head);
    let year: Vec<_> = year.filter(|row| row.loads.is_empty()).collect();
    let given = year
        .iter()
        .find(|row| row.name == "To others, for their track");
    assert!(dollars(&given.expect("what they got").dollars) < 0.0);
    let (left, others) = year.split_last().expect("what is left");
    let others = others.iter().map(|row| dollars(&row.dollars));
    let sum = dollars(&rows[from].dollars) + others.sum::<f64>();
    let short = (sum - dollars(&left.dollars)).abs();
    assert!(left.name == "Left over" && short < 4_000.0, "{year:?}");
}

/// A sum as the ledger has it: `$5,903`, `-$13K`.
fn dollars(words: &str) -> f64 {
    let plain: String = words.chars().filter(|c| !"$,KM".contains(*c)).collect();
    let by = match words.chars().last() {
        Some('K') => 1_000.0,
        Some('M') => 1_000_000.0,
        _ => 1.0,
    };
    by * plain.parse::<f64>().unwrap_or_else(|_| panic!("{words}"))
}

/// What a city offers in the installed *Britain* stands with how the game stands, and a click
/// on it in the log leads to the city; and the log has when a storm came and went.
#[test]
fn the_offer_of_a_city_is_found() {
    use engine::session::{CityNews, Voice};
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the offer of a city");
        return;
    };
    let made = rt3ctl::session_cmd::new_map_session(&home, "Britain", 400, 7, true);
    let mut session = made.expect("a new game");
    let mut log = Log::default();
    let (mut stormy, mut storms) = (false, 0);
    let city = loop {
        if let Some(event) = session.asked().map(|asked| asked.event.id) {
            let order = SessionOrder::AnswerChoice { event, answer: 1 };
            session.apply(order).expect("an answer");
        }
        session.step();
        log.read(&session);
        let bad = session.weather().is_some_and(|weather| weather.is_bad());
        storms += usize::from(bad && !stormy);
        stormy = bad;
        let offer = session.news().iter().find_map(|said| match said.voice {
            Voice::City(CityNews::Offers { city, .. }) => Some(city),
            _ => None,
        });
        if let Some(city) = offer {
            break session.places()[city].clone();
        }
        assert!(session.month() < 200, "an offer");
    };
    let told = |words: &str| {
        let all = log.events().iter();
        all.filter(|event| event.words.starts_with(words)).count()
    };
    assert!(storms > 0 && told("A storm") == storms, "{storms}");
    assert_eq!(told("The storm is over"), storms - usize::from(stormy));

    let mut window = over(session);
    window.click_control(Control::Start, 50);
    settle(&mut window, 60);
    window.read_on(70);
    let stands = window.host.news(true).status;
    let offered = format!("another: {} $", city.name);
    assert!(stands.last().is_some_and(|line| line.contains(&offered)));
    window.click_control(Control::Log, 100);
    settle(&mut window, 150);
    let rows = window.chrome.controls().into_iter();
    let row = rows.map(|(control, _)| control).find(|control| {
        let Control::LogRow(index) = control else {
            return false;
        };
        let log = window.host.log();
        let log = log.borrow();
        log.events()[*index].words.starts_with(&city.name)
    });
    window.click_control(row.expect("the offer in the log"), 200);
    settle(&mut window, 400);
    let away = distance(window.host.view().centre(), city.at);
    assert!(away < 400.0, "{away}");
}

/// *Route* in the installed *Britain* between two stations whose own line the company cannot
/// pay: it joins them over the line of a rival that lies between, and says whose it is.
#[test]
fn route_goes_over_anothers_track_where_ones_own_costs_too_much() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping a route over another's track");
        return;
    };
    // Since `opening` 2 the rival of start 7 joins Manchester to Liverpool, too short a line to
    // be of use to anybody. That of 29 joins Birmingham to Liverpool.
    let made = rt3ctl::session_cmd::new_map_session(&home, "Britain", 400, 29, true);
    let mut session = made.expect("a new game");
    while session.rivals().is_empty() {
        if let Some(event) = session.asked().map(|asked| asked.event.id) {
            let order = SessionOrder::AnswerChoice { event, answer: 1 };
            session.apply(order).expect("an answer");
        }
        session.step();
    }
    let rival = session.rivals()[0].name.to_string();
    for town in ["Northampton", "Liverpool"] {
        let mut places = session.places().iter();
        let place = places.find(|place| place.name == town);
        let at = place.expect("the town").at;
        let built = (0..400).find_map(|nth| {
            let (far, way) = (
                f64::from(nth / 12) * 20.0,
                f64::from(nth % 12) * std::f64::consts::FRAC_PI_6,
            );
            let mut tried = session.clone();
            let station = SessionOrder::BuildTracksideStation {
                at: [at[0] + far * way.cos(), at[1] + far * way.sin()],
                heading: way,
                size: Default::default(),
            };
            tried.apply(station).ok().map(|()| tried)
        });
        session = built.expect("a station");
    }
    let ends = [0, 1].map(|nth| session.built_stations()[nth].id);
    let laying = Default::default();
    let own = session.way_between_by(ends, laying, engine::session::Look::Cheapest);
    let own = session.track_cost_for(&own.expect("a way").points, laying);
    let theirs = session.way_over_others(ends, laying).expect("over theirs");
    assert!(theirs.cost < own / 2.0, "{} {own}", theirs.cost);

    let route = |session: &Session| {
        let mut window = over(session.clone());
        window.click_control(Control::Start, 50);
        settle(&mut window, 60);
        window.read_on(70);
        window.click_control(Control::Tool(Tool::Track), 100);
        settle(&mut window, 150);
        window.click_control(Control::Route, 200);
        settle(&mut window, 250);
        window
    };
    // While there is money enough it is a line of one's own.
    let window = route(&session);
    assert_eq!(window.host.orders().len(), session.orders().len() + 1);
    assert!(window.host.session().share_of_others(1, &ends).is_none());

    while session.player().cash > own {
        let train = SessionOrder::BuyTrain {
            locomotive: "Adler  2-2-2 Loco".to_string(),
            cars: vec!["Boxcar".to_string()],
        };
        session.apply(train).expect("a train");
    }
    let mut window = route(&session);
    let laid = window.host.orders().len() - session.orders().len();
    assert_eq!(laid, theirs.paths.len());
    let said = window.host.tool_panel().lines.join(" ");
    assert!(
        said.contains(&format!("over the track of the {rival}")),
        "{said}"
    );
    let train = window.host.session().trains()[0].id;
    let share = window.host.session().share_of_others(train, &ends);
    let share = share.expect("they hang together");
    assert!(
        share.iter().all(|part| (0.05..0.95).contains(part)),
        "{share:?}"
    );
    // They are joined: another click lays nothing.
    window.click_control(Control::Route, 300);
    settle(&mut window, 350);
    assert_eq!(window.host.orders().len(), session.orders().len() + laid);
}

/// The four overviews beside those of the cargoes, by mouse over a railway and another's: each
/// draws over the world, says what it shows, and gives way to a cargo's map.
#[test]
fn the_other_overviews_are_opened_beside_the_cargoes() {
    use engine::session::Overlook;
    use rt3play::chrome::List;
    let mut window = over(game());
    window.click_control(Control::Start, 50);
    settle(&mut window, 60);
    window.read_on(70);
    let digest = window.host.session().state_digest();
    let plain = window.frame();
    window.click_control(Control::List(List::Cargoes), 100);
    settle(&mut window, 110);
    let mut t_ms = 200;
    let mut open = |window: &mut Window, what: Overlook| {
        window.click_control(Control::Overlook(what), t_ms);
        settle(window, t_ms + 20);
        t_ms += 100;
        assert_eq!(window.chrome.overlooked(), Some(what));
        assert_eq!(window.chrome.mapped(), None);
        let (title, words) = window
            .host
            .chrome_state(true)
            .cargo_here
            .expect("it says what it shows");
        assert!(!words.is_empty());
        no_keys(&words);
        (title, words)
    };
    assert_eq!(open(&mut window, Overlook::Grade).0, "Track grade");
    let grade = window.frame();
    assert_ne!(grade, plain);
    assert_eq!(open(&mut window, Overlook::Traffic).0, "Traffic");
    // One's own first, and with another click the other company's.
    let (_, words) = open(&mut window, Overlook::Holdings(None));
    assert!(words.starts_with("Your company: "), "{words}");
    let own = window.frame();
    let (_, words) = open(&mut window, Overlook::Holdings(Some(2)));
    assert!(words.starts_with("Rival & Sons: "), "{words}");
    assert_eq!(window.chrome.banner(), Some("Rival & Sons"));
    assert_ne!(window.frame(), own);
    assert_eq!(open(&mut window, Overlook::Profit).0, "Profit");
    window.click_control(Control::MapCargo(None), 900);
    settle(&mut window, 920);
    assert_eq!(window.chrome.overlooked(), None);
    assert!(window.chrome.mapped().is_some());
    assert_eq!(window.host.session().state_digest(), digest);
}

/// In the installed *Italy*, from Rome to L'Aquila under a wire: a locomotive says what drives it,
/// an electric one is told to lack sand and not water, and a railway that has lost money for two
/// years and has little left is told so.
#[test]
fn an_electric_line_that_does_not_pay_is_told_so() {
    use engine::services::Serves;
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping a line that does not pay");
        return;
    };
    let made = rt3ctl::session_cmd::new_map_session(&home, "Italy", 400, 7, true);
    let mut session = made.expect("a new game");
    let answer = |session: &mut Session| {
        while let Some(event) = session.asked().map(|asked| asked.event.id) {
            let order = SessionOrder::AnswerChoice { event, answer: 1 };
            session.apply(order).expect("an answer");
        }
    };
    session.step();
    answer(&mut session);
    for town in ["Rome", "L'Aquila"] {
        let mut places = session.places().iter();
        let place = places.find(|place| place.name == town);
        let at = place.expect("the town").at;
        let built = (0..500).find_map(|nth| {
            let (far, way) = (
                f64::from(nth / 12) * 12.0,
                f64::from(nth % 12) * std::f64::consts::FRAC_PI_6,
            );
            let mut tried = session.clone();
            let station = SessionOrder::BuildTracksideStation {
                at: [at[0] + far * way.cos(), at[1] + far * way.sin()],
                heading: way,
                size: Default::default(),
            };
            tried.apply(station).ok().map(|()| tried)
        });
        session = built.expect("a station");
    }
    let line = rt3ctl::session_cmd::route_order(&session, 1, 2).expect("a way");
    session.apply(line).expect("the line");
    let stretches = session.all_track();
    let wire = SessionOrder::Electrify { stretches };
    session.apply(wire).expect("the wire");

    let mut window = over(session.clone());
    window.click_control(Control::Start, 50);
    settle(&mut window, 60);
    window.read_on(70);
    window.click_control(Control::Tool(Tool::Train), 100);
    settle(&mut window, 150);
    let engines = window.host.railway().engines;
    let says = |kind: &str| {
        let of = |one: &&rt3play::railway::EngineView| {
            one.facts.iter().any(|fact| fact.starts_with(kind))
        };
        engines.iter().filter(of).count()
    };
    let [steam, diesel, electric] = ["Steam, ", "Diesel, ", "Electric, "].map(says);
    assert_eq!(steam + diesel + electric, engines.len());
    assert!(steam > 0 && electric > 0, "{steam} {diesel} {electric}");
    assert_eq!(says("It needs a wire all of its way."), electric);
    let spark = engines
        .iter()
        .find(|one| one.facts.iter().any(|fact| fact.starts_with("Electric")));
    let spark = spark.expect("an electric one").name.clone();

    let stops: Vec<usize> = session.built_stations().iter().map(|one| one.id).collect();
    let send = |session: &mut Session| {
        let locomotive = spark.clone();
        let cars = vec!["Boxcar".to_string(); 4];
        session
            .apply(SessionOrder::BuyTrain { locomotive, cars })
            .expect("a train");
        let train = session.player_train_id();
        let stops = stops.clone();
        let send = SessionOrder::AssignSchedule {
            train,
            stops,
            dwell_ticks: 5,
        };
        session.apply(send).expect("it goes");
        train
    };
    let first = send(&mut session);
    let next = over(session.clone()).host.guide().next;
    match session.next_service(first, Serves::Tower) {
        Some(_) => assert!(next.ends_with("needs sand."), "{next}"),
        None => assert!(!next.contains("sand"), "{next}"),
    }
    assert!(!next.contains("water"), "{next}");

    // With all it wants the next line is too dear: what lies there could earn.
    let mut served = session.clone();
    while let Some((serves, (spot, flipped))) = Serves::ALL
        .into_iter()
        .find_map(|serves| Some((serves, served.next_service(first, serves)?)))
    {
        let (path, at) = (spot.path, spot.at);
        let post = SessionOrder::BuildService {
            serves,
            path,
            at,
            flipped,
        };
        served.apply(post).expect("a tower or a shed");
    }
    let cash = served.player().cash;
    let guide = over(served.clone()).host.guide();
    // The goal stays the first word, and what the money can do meanwhile comes after it.
    assert!(
        guide.next.starts_with("Next: save about $"),
        "{}",
        guide.next
    );
    let [next, short] = guide.meanwhile.try_into().expect("at length and in short");
    assert!(next.starts_with("Meanwhile: "), "{next}");
    assert!(next.ends_with(" last year (Industry)."), "{next}");
    assert!(short.len() < 50, "{short}");
    let dearest = served.industries().into_iter().filter(|one| {
        let named = next.contains(&format!(": {}", one.label));
        named && one.price.is_some_and(|price| price as f64 <= cash)
    });
    assert!(dearest.count() > 0, "{next} for {cash}");

    // More trains than the line has goods for, and nothing left over.
    while session.player().cash > 300_000.0 {
        send(&mut session);
    }
    while session.month() < 36 {
        answer(&mut session);
        for serves in Serves::ALL {
            if let Some((spot, flipped)) = session.next_service(first, serves) {
                let (path, at) = (spot.path, spot.at);
                let _ = session.apply(SessionOrder::BuildService {
                    serves,
                    path,
                    at,
                    flipped,
                });
            }
        }
        session.step();
    }
    let books = session.books().expect("books");
    assert!(books.profit(1) < Some(0.0) && books.profit(2) < Some(0.0));
    let next = over(session).host.guide().next;
    assert!(next.starts_with("Next: stop the losses, $"), "{next}");
    assert!(next.ends_with("Most went for keeping trains."), "{next}");
}
