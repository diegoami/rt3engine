//! The other companies on a map, in the window (#429), by mouse at 800 × 600: their trains
//! run and are told apart, the original's button for companies lists them, a page says what
//! each has, and the end of one is told. Over an authored map; and over *East Coast, USA*
//! with the installation's art, a test that skips itself without `RT3_HOME`.

mod common;
use std::path::PathBuf;

use client_core::session_scene::{rivals_train, rivals_train_id};
use client_core::view::ZoomLevel;
use common::old_line::said_at;
use common::*;
use engine::money::{Bars, Opening};
use engine::prices::{LocomotivePrice, Prices};
use engine::rivals::Rivals;
use engine::session::{CompanyNews, Session, SessionOrder, Voice};
use engine::standing::{Building, Cargo, Line, Piece, Railway, Railways, Service, Train};
use rt3_kit::companies::{Finance, Founding, Line as Ledger, MONTH_MINUTES};
use rt3_kit::rivals::{self as kit, Company, Rival};
use rt3play::chrome::{Camera, Control, List, Rect};
use rt3play::railway::BankPage;

const LIST: Control = Control::List(List::Companies);
const OTHER: u32 = 2;
const Z: f64 = 1_200.0;

/// The railway of Rival & Sons, with a train between its two stations.
fn railway() -> Railway {
    let x = |index: usize| 600.0 + 40.0 * index as f64;
    let line = Line::new(
        (0..=40).map(|index| [x(index), Z]).collect(),
        vec![14.5; 41],
        vec![Piece::plain(); 40],
        [None, None],
    );
    let building = |name: &str, x: f64, slot| Building {
        name: name.to_string(),
        service: Service::Station(0),
        slot,
        at: [x, Z - 50.0],
        heading: 0.0,
        on: Some((0, [x, Z])),
        built: 1_830,
    };
    Railway {
        company: OTHER,
        name: "Rival & Sons".to_string(),
        lines: vec![line.expect("a line")],
        buildings: vec![
            building("Westville Yard", 1_000.0, 91),
            building("Eastburg Yard", 1_880.0, 92),
        ],
        trains: vec![Train {
            locomotive: "Planet Loco".to_string(),
            cars: 3,
            cargo: vec![Cargo::Any; 2],
            stops: vec![0, 1],
            next: None,
            bought: 1_836,
            water: 1.0,
            sand: 1.0,
            oil: 1.0,
            at: None,
            paid: 10_000.0,
        }],
        ..Railway::default()
    }
}

fn game(chairman: bool, cash: f64) -> Session {
    let minutes = 1836 * 12 * MONTH_MINUTES;
    let mut books = Finance::founded(OTHER, 1836, minutes, &Founding::of(100_000));
    for (line, sum) in [
        (Ledger::Cash, cash),
        (Ledger::Track, 300_000.0),
        (Ledger::Stations, 100_000.0),
        (Ledger::Trains, 10_000.0),
    ] {
        books.set_balance(line, sum);
    }
    let rivals = kit::Rivals {
        player_company: 1,
        companies: vec![Company {
            id: OTHER,
            name: "Rival & Sons".to_string(),
            books,
            chairman: chairman.then_some(2),
        }],
        players: vec![Rival {
            id: 2,
            name: "Jay Doe".to_string(),
            cash: 10_000,
            held: vec![(OTHER, 2_000)],
            character: 0,
        }],
        bars: kit::Bars::default(),
        building: kit::Building::default(),
    };
    let engine = LocomotivePrice {
        name: "Planet Loco".to_string(),
        price: 10_000.0,
        upkeep: 6_000.0,
    };
    let opening = Opening {
        railway: false,
        cash: 100_000,
        company: None,
        bars: Bars::default(),
    };
    session()
        .with_prices(Prices::new(50_000.0, vec![engine]))
        .and_then(|session| session.with_freight(ore()))
        .and_then(Session::with_trains)
        .and_then(Session::with_events)
        .and_then(|session| session.with_money(opening))
        .and_then(|session| {
            session.with_railways(Railways {
                others: vec![railway()],
                ..Railways::default()
            })
        })
        .and_then(|session| session.with_rivals(Rivals::new(rivals).expect("one is there")))
        .expect("a game with a rival")
}

/// Started, and the first card read.
fn opened(session: Session) -> Window {
    let mut window = over(session);
    window.click_control(Control::Start, 10);
    window.read_on(60);
    settle(&mut window, 100);
    window
}

/// The rows of the list and of an open page, as they are written.
fn rows(window: &Window) -> Vec<[String; 2]> {
    window.host.railway().bank.expect("a page").rows
}

fn row(window: &Window, what: &str) -> String {
    let rows = rows(window);
    let row = rows.iter().find(|row| row[0].starts_with(what));
    row.unwrap_or_else(|| panic!("{what}: {rows:?}"))[1].clone()
}

/// The sheet and its buttons are whole in the window and lie on nothing of each other, and
/// every row of the page has room.
fn tidy(window: &Window) {
    let sheet = window.chrome.bank_rect().expect("a sheet");
    assert!(sheet.x >= 0 && sheet.right() <= i64::from(WIDTH));
    assert!(sheet.y >= 0 && sheet.bottom() <= i64::from(HEIGHT));
    let controls = window.chrome.controls().into_iter();
    let own = |control: &Control| matches!(control, Control::CloseBank | Control::FindCompany(_));
    let placed: Vec<(Control, Rect)> = controls.filter(|(one, _)| own(one)).collect();
    assert_eq!(placed.len(), 2, "{placed:?}");
    let (a, b) = (placed[0].1, placed[1].1);
    assert!(a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y);
    let (shown, all) = window.chrome.bank_rows();
    assert_eq!(shown, all, "every row is seen");
}

#[test]
fn its_trains_run_and_are_no_trains_of_the_players() {
    let mut window = opened(game(false, 100_000.0));
    let ends = |window: &Window| window.host.motion();
    let before = ends(&window);
    let id = rivals_train_id(OTHER, 1);
    assert_eq!(rivals_train(id), Some((OTHER, 1)));
    assert!(before.iter().any(|(one, _)| *one == id), "{before:?}");
    let mut t_ms = 1_000;
    window.click_control(Control::Clock { paused: false }, t_ms);
    for _ in 0..200 {
        t_ms += 100;
        window.poll(&pointer(None, false, 0.0, t_ms));
    }
    assert_ne!(ends(&window), before, "it moved");
    // It is on nothing of the player's: not in their list, and not to be followed.
    assert!(window.host.railway().trains.is_empty());
    assert!(window.host.train_at().is_none());
    // On the radar it is marked apart.
    let state = window.host.chrome_state(false);
    assert_eq!((state.trains.len(), state.rivals.len()), (0, 1));
}

#[test]
fn the_pointer_says_whose_train_and_track_it_is() {
    let mut window = opened(game(false, 100_000.0));
    let note = said_at(&mut window, [1_000.0, Z], 200);
    assert_eq!(note[0], "A train of Rival & Sons");
    assert_eq!(note[1], "At Westville Yard");
    assert!(note[2].starts_with("It carries"), "{note:?}");
    let track = said_at(&mut window, [1_500.0, Z], 300);
    let words = ["The track of Rival & Sons", "Single track, on the ground"];
    assert_eq!(track[..2], words);
    assert_eq!(track[2], "1 train on it");
}

#[test]
fn every_company_is_listed_and_its_page_says_what_it_has() {
    let mut window = opened(game(true, 100_000.0));
    window.click_control(LIST, 200);
    settle(&mut window, 260);
    let listed = window.host.railway().companies;
    let names: Vec<&str> = listed.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names, ["Your company", "Rival & Sons"]);
    assert!(listed[1]
        .about
        .starts_with("1 train, 2 stations, 20 miles; $"));
    // The player's own row opens their company's money, as the button does.
    window.click_control(Control::Firm(None), 300);
    assert_eq!(window.chrome.wants_bank().0, Some(BankPage::Company));
    window.click_control(Control::CloseBank, 400);
    window.click_control(Control::Firm(Some(OTHER)), 500);
    settle(&mut window, 560);
    tidy(&window);
    assert_eq!(row(&window, "Run by"), "Jay Doe");
    assert_eq!(row(&window, "Trains, stations"), "1, 2, 20");
    assert_eq!(row(&window, "Cash"), "$100K");
    assert_eq!(row(&window, "Worth"), "$510K");
    // Its button leads there, and nothing was ordered by any of it.
    window.host.look_at([3_000.0, 3_000.0]);
    window.click_control(Control::FindCompany(OTHER), 700);
    settle(&mut window, 760);
    assert!(window.chrome.bank_rect().is_none());
    assert!(!said_at(&mut window, [1_100.0, Z], 800).is_empty());
    assert!(window.host.orders().is_empty());
}

#[test]
fn a_company_that_fails_is_told_of_and_stays_on_the_list() {
    let minutes = 1836 * 12 * MONTH_MINUTES;
    let mut books = Finance::founded(OTHER, 1836, minutes, &Founding::of(100_000));
    books.set_balance(Ledger::Cash, -50_000_000.0);
    books.bankruptcy_year = 1_839;
    let rivals = kit::Rivals {
        player_company: 1,
        companies: vec![Company {
            id: OTHER,
            name: "Rival & Sons".to_string(),
            books,
            chairman: None,
        }],
        ..kit::Rivals::default()
    };
    let mut railway = railway();
    railway.buildings.clear();
    railway.trains.clear();
    let engine = LocomotivePrice {
        name: "Planet Loco".to_string(),
        price: 10_000.0,
        upkeep: 6_000.0,
    };
    let opening = Opening {
        railway: false,
        cash: 100_000,
        company: None,
        bars: Bars::default(),
    };
    let mut session = plain_start()
        .with_prices(Prices::new(50_000.0, vec![engine]))
        .and_then(|session| session.with_freight(ore()))
        .and_then(Session::with_trains)
        .and_then(Session::with_events)
        .and_then(|session| session.with_money(opening))
        .and_then(|session| {
            session.with_railways(Railways {
                others: vec![railway],
                ..Railways::default()
            })
        })
        .and_then(|session| session.with_rivals(Rivals::new(rivals).expect("one is there")))
        .expect("a game with a rival");
    while session.rivals()[0].ended.is_none() {
        session.step();
        assert!(!session.finished(), "it never ends");
    }
    let mut window = over(session);
    settle(&mut window, 60);
    let cards = window.host.news(false).cards;
    let card = cards.last().expect("it is told");
    assert_eq!(card.title.as_deref(), Some("Rival & Sons is no more"));
    assert!(card.words.contains("its creditors wind it up"));
    assert!(card.words.contains("stands idle"), "{}", card.words);
    window.read_on(100);
    window.click_control(LIST, 400);
    settle(&mut window, 460);
    let about = window.host.railway().companies[1].about.clone();
    assert!(about.starts_with("Wound up in December"), "{about}");
    window.click_control(Control::Firm(Some(OTHER)), 500);
    settle(&mut window, 560);
    tidy(&window);
    let words = window.host.railway().bank.expect("a page").words.join(" ");
    assert!(words.contains("20 miles of track"), "{words}");
    let track = said_at(&mut window, [1_500.0, Z], 700);
    assert!(track.is_empty() || track[2].starts_with("Wound up in December"));
}

/// The shared map without an objective, whose last date would end the game first.
fn plain_start() -> Session {
    use engine::company::{CompanyRules, CompetitorPolicy};
    use engine::session::SessionRules;
    let rules = SessionRules {
        ticks_per_month: 50,
        months: 240,
        seed: 1,
        company: CompanyRules::default(),
        policy: CompetitorPolicy::default(),
    };
    let world = session().world().clone();
    Session::from_map(world, 1840, rules).expect("a map start")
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

#[test]
fn the_companies_of_a_map_are_shown_with_its_art() {
    let dir = std::env::temp_dir().join(format!("rt3play-rivals-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let map = "East Coast, USA";
    let Some(mut window) = Installed::open_map(&dir, map, (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping the companies of a map");
        return;
    };
    window.click_control(Control::Start, 50);
    settle(&mut window, 60);
    let first = window.host.news(false).cards[0].words.clone();
    assert!(first.contains("Their trains run beside yours"), "{first}");
    dump(&mut window, "1-start");
    window.read_on(100);
    window.click_control(Control::Clock { paused: false }, 200);
    let mut t_ms = 200;
    for _ in 0..600 {
        t_ms += 100;
        window.poll(&pointer(None, false, 0.0, t_ms));
    }
    window.click_control(Control::Clock { paused: true }, t_ms);
    t_ms += 100;
    window.click_control(LIST, t_ms);
    settle(&mut window, t_ms + 60);
    dump(&mut window, "2-list");
    let listed = window.host.railway().companies;
    assert_eq!(listed.len(), 3);
    let id = listed[1].id.expect("another's");
    t_ms += 200;
    window.click_control(Control::Firm(Some(id)), t_ms);
    settle(&mut window, t_ms + 60);
    tidy(&window);
    dump(&mut window, "3-page");
    t_ms += 200;
    window.click_control(Control::FindCompany(id), t_ms);
    settle(&mut window, t_ms + 60);
    dump(&mut window, "4-there");
    // One of its trains from near, and what the pointer says of it.
    let head = {
        let trains = window.host.session().rivals_trains();
        let trip = trains[0].1.drawn.expect("it runs");
        let [x, z, _] = trip.movement.position().1;
        [x, z]
    };
    while window.host.view().zoom_level() != ZoomLevel::Detail {
        window.host.move_camera(Camera::ZoomIn);
    }
    window.host.look_at(head);
    t_ms += 200;
    settle(&mut window, t_ms);
    let spot = pixel_in(&window, head);
    window.poll(&pointer(Some(spot), false, 0.0, t_ms + 100));
    let note = window.host.tool_panel().note;
    dump(&mut window, "5-train");
    assert!(note[0].starts_with("A train of "), "{note:?}");
    // Saved and opened again, they are where they were.
    let trains = |window: &Window| {
        let trains = window.host.session().rivals_trains();
        let at = trains.iter().map(|(id, train)| {
            let trip = train.trip.expect("a trip");
            (*id, trip.movement.distance.to_bits())
        });
        at.collect::<Vec<_>>()
    };
    let before = trains(&window);
    window.host.save().expect("saved");
    drop(window);
    let again = Installed::resume(&dir, WIDTH, HEIGHT).expect("it opens");
    assert_eq!(trains(&again), before);
    let _ = std::fs::remove_dir_all(&dir);
}

/// *Britain*, where two chairmen found companies in the first year: the paper that tells of
/// it, the line on the map, the list of companies, the page of the new one, and
/// what the pointer says of its track and station; and a line that is opened later is told in
/// the corner. Saved and opened again, all of it stands.
#[test]
fn a_company_that_is_founded_is_told_of_and_shown() {
    let dir = std::env::temp_dir().join(format!("rt3play-founded-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let Some(window) = Installed::open_map(&dir, "Britain", (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping the founding of a company");
        return;
    };
    // When the first is founded, and when a line is opened after that.
    let mut ahead = window.host.session().clone();
    let told = |session: &Session, wanted: fn(&CompanyNews) -> bool| {
        let news = session.news().iter();
        news.filter(|said| matches!(&said.voice, Voice::Company(news) if wanted(news)))
            .count()
    };
    let founded = |news: &CompanyNews| matches!(news, CompanyNews::Founded { .. });
    let opened = |news: &CompanyNews| matches!(news, CompanyNews::Opened { .. });
    let until = |ahead: &mut Session, wanted: fn(&CompanyNews) -> bool| {
        while told(ahead, wanted) == 0 {
            if let Some(event) = ahead.asked().map(|asked| asked.event.id) {
                let answer = SessionOrder::AnswerChoice { event, answer: 1 };
                ahead.apply(answer).expect("an answer");
            }
            ahead.step();
            assert!(ahead.tick() < 1_000, "nobody does");
        }
        ahead.tick()
    };
    let first = until(&mut ahead, founded);
    let later = until(&mut ahead, opened);
    drop(window);
    let step = |ticks: u64| {
        let made = rt3ctl::session_cmd::run(rt3ctl::session_cmd::SessionCommand {
            checkpoint: dir.join("session.json"),
            log: dir.join("orders.jsonl"),
            path: std::env::var_os("RT3_HOME").map(PathBuf::from),
            json: false,
            action: rt3ctl::session_cmd::Action::Step { ticks },
        });
        let good = std::process::ExitCode::SUCCESS;
        assert_eq!(format!("{made:?}"), format!("{good:?}"));
    };
    let run = |window: &mut Window, tick: u64, from_ms: u64| {
        let mut t_ms = from_ms;
        window.click_control(Control::Clock { paused: false }, t_ms);
        while window.host.session().tick() < tick {
            t_ms += 100;
            window.poll(&pointer(None, false, 0.0, t_ms));
            assert!(t_ms < from_ms + 60_000, "the clock stands");
        }
        t_ms
    };
    step(first - 2);
    let mut window = Installed::resume(&dir, WIDTH, HEIGHT).expect("it opens");
    settle(&mut window, 100);
    assert!(window.host.session().others().is_empty());
    let t_ms = run(&mut window, first, 200);
    settle(&mut window, t_ms + 60);
    dump(&mut window, "f1-founded");
    let cards = window.host.news(false).cards;
    let card = cards.last().expect("it is told");
    let title = card.title.clone().expect("a headline");
    assert!(title.ends_with(" founds a company"), "{title}");
    let one = window.host.session().rivals()[0].name.to_string();
    assert!(card.words.contains(&one), "{}", card.words);
    assert!(window.chrome.news_sheet().is_some(), "it is shown at once");
    window.read_on(t_ms + 200);
    let mut t_ms = t_ms + 1_000;
    window.click_control(Control::Clock { paused: true }, t_ms);
    t_ms += 200;
    window.click_control(LIST, t_ms);
    settle(&mut window, t_ms + 60);
    dump(&mut window, "f2-list");
    let id = window.host.railway().companies[1].id.expect("another's");
    t_ms += 200;
    window.click_control(Control::Firm(Some(id)), t_ms);
    settle(&mut window, t_ms + 60);
    tidy(&window);
    dump(&mut window, "f3-page");
    t_ms += 200;
    window.click_control(Control::FindCompany(id), t_ms);
    settle(&mut window, t_ms + 60);
    dump(&mut window, "f4-there");
    // Its track is on the map of the routes, and the pointer knows it and its station.
    assert!(!window.host.railway().others.is_empty());
    let (station, name) = {
        let session = window.host.session();
        // The second one: over the first the pointer is on an industry too, which comes first.
        let building = &session.others()[0].buildings[1];
        (building.at, building.name.clone())
    };
    window.host.look_at(station);
    settle(&mut window, t_ms + 100);
    let note = said_at(&mut window, station, t_ms + 200);
    assert_eq!(note[..2], [name, format!("Owned by {one}")]);
    let middle = {
        let lines = window.host.session().others()[0].lines.iter();
        let line = lines
            .max_by_key(|line| line.points().len())
            .expect("a line");
        line.points()[line.points().len() / 2]
    };
    window.host.look_at(middle);
    settle(&mut window, t_ms + 400);
    let note = said_at(&mut window, middle, t_ms + 500);
    assert_eq!(note[0], format!("The track of {one}"), "{note:?}");
    dump(&mut window, "f5-track");
    // The next line is told in the corner, and the clock runs on.
    window.host.save().expect("saved");
    drop(window);
    step(later - first - 2 - 40);
    let mut window = Installed::resume(&dir, WIDTH, HEIGHT).expect("it opens");
    let count = window.host.session().others().len();
    let ticks = window.host.session().tick();
    drop(window);
    step((later - 2).saturating_sub(ticks));
    window = Installed::resume(&dir, WIDTH, HEIGHT).expect("it opens");
    settle(&mut window, 100);
    let t_ms = run(&mut window, later, 200);
    settle(&mut window, t_ms + 60);
    dump(&mut window, "f6-opened");
    assert!(window.host.session().others().len() >= count);
    let cards = window.host.news(false).cards;
    let said = &cards.last().expect("it is told").words;
    assert!(said.contains(" opens a line from "), "{said}");
    assert!(window.chrome.news_sheet().is_none(), "it stops nothing");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The medals that compare the player with everybody else are judged where rivals found
/// companies (#431), and what they ask is said before the game: whole, in the briefing.
#[test]
fn medals_that_ask_about_the_others_are_judged_and_said() {
    let dir = std::env::temp_dir().join(format!("rt3play-others-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    for (map, asked, hint) in [
        ("Britain", "no other company", true),
        ("Germantown", "no other company", true),
        (
            "Third Republic",
            "the highest fortune of all players",
            false,
        ),
    ] {
        let Some(mut window) = Installed::open_map(&dir, map, (WIDTH, HEIGHT), true) else {
            eprintln!("RT3_HOME unset; skipping the medals about others");
            return;
        };
        let goal = window.host.goal().expect("a goal");
        assert_eq!(goal.medals.len(), 3, "{map}: {goal:?}");
        assert!(goal.medals[0].contains(asked), "{map}: {:?}", goal.medals);
        assert_eq!(goal.unjudged.is_some(), hint, "{map}: {goal:?}");
        assert!(window.chrome.briefing_open());
        settle(&mut window, 60);
        dump(&mut window, &format!("m-{map}"));
        let state = window.host.chrome_state(true);
        assert!(
            window.chrome.briefing_spare(&state) >= 0,
            "{map}: a line is cut"
        );
        window.click_control(Control::Start, 100);
        window.read_on(200);
        settle(&mut window, 300);
        dump(&mut window, &format!("n-{map}"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
