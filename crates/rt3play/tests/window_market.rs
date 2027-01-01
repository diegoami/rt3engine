//! Choosing a locomotive in the train window (#394), by mouse at 800 × 600: what
//! each on sale costs before it is bought, which is chosen, the word when a new
//! one comes, and the price of a draft of track. Over an authored map, and over
//! the installation's art and models; those tests skip themselves without
//! `RT3_HOME`.

mod common;
use std::path::PathBuf;

use client_core::Tool;
use common::*;
use engine::market::{Market, Model};
use engine::prices::{LocomotivePrice, Prices};
use engine::session::{Session, SessionOrder};
use rt3_kit::trees::Trees;
use rt3_kit::typed::Power;
use rt3ctl::session_cmd::{self, Action, SessionCommand, SessionStore};
use rt3play::chrome::{Control, Rect};
use rt3play::railway::EngineView;
use rt3play::Projection;

fn model(name: &str, years: [u32; 2], price: f64) -> Model {
    Model {
        name: format!("{name} Loco"),
        title: format!("{name} 2-2-0"),
        id: format!("{name}L"),
        years,
        power: Power::Steam,
        top_speed: 30.0,
        price,
        upkeep: 6_000.0,
        allowed: true,
        in_region: true,
    }
}

/// Nine locomotives in 1840 and one more in June 1841, of the shared map of two
/// towns.
fn game(cash: f64) -> Session {
    let mut models: Vec<Model> = (0..9)
        .map(|nth: u32| {
            let dear = 20_000.0 + 5_000.0 * f64::from(nth);
            model(&format!("Kind{nth}"), [1830 + nth, 1880], dear)
        })
        .collect();
    models[4].price = 12_000.0;
    models.push(model("Newest", [1841, 1880], 60_000.0));
    let price = |model: &Model| LocomotivePrice {
        name: model.name.clone(),
        price: model.price,
        upkeep: model.upkeep,
    };
    let prices = Prices::new(50_000.0, models.iter().map(price).collect());
    let market = Market {
        models,
        any_time: false,
        trees: Trees {
            counts: vec![0; 1_600],
            cols: 40,
        },
    };
    let shared = session();
    let mut rules = *shared.rules();
    rules.company.initial_cash = cash;
    Session::from_map(shared.world().clone(), 1840, rules)
        .and_then(|session| session.with_track_site(shared.track_site().clone()))
        .and_then(|session| session.with_places(shared.places().to_vec()))
        .and_then(|session| session.with_objective(shared.objective().expect("one").clone()))
        .and_then(|session| session.with_prices(prices))
        .and_then(|session| session.with_freight(ore()))
        .and_then(Session::with_trains)
        .and_then(|session| session.with_market(market))
        .expect("a game with a market")
}

fn chosen(window: &Window) -> EngineView {
    let engines = window.host.railway().engines;
    let mut chosen = engines.iter().filter(|engine| engine.chosen);
    let one = chosen.next().expect("one is chosen").clone();
    assert!(chosen.next().is_none(), "and only one");
    one
}

/// The places in the list of the locomotives that show.
fn shown(window: &Window) -> Vec<usize> {
    let all = 0..window.host.railway().engines.len();
    all.filter(|index| window.chrome.rect_of(Control::Engine(*index)).is_some())
        .collect()
}

fn bought(window: &Window) -> Vec<String> {
    let orders = window.host.orders().iter();
    orders
        .filter_map(|timed| match &timed.order {
            SessionOrder::BuyTrain { locomotive, .. } => Some(locomotive.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_locomotive_is_chosen_by_mouse_and_bought_at_the_price_shown() {
    let mut window = over(game(1e6));
    two_stations_and_route(&mut window);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    settle(&mut window, 1_050);
    let engines = window.host.railway().engines;
    assert_eq!(engines.len(), 9);
    assert_eq!(engines[0].title, "Kind8 2-2-0", "the newest first");
    // The cheapest to own is offered, and its row is in sight.
    let first = chosen(&window);
    assert_eq!(first.title, "Kind4 2-2-0");
    assert_eq!(first.price.as_deref(), Some("$12K"));
    let facts = [
        "It costs $12K, then $6,000 a year.",
        "Steam, top speed 30 miles an hour.",
    ];
    assert_eq!(first.facts, facts);
    assert!(shown(&window).contains(&4));
    // Every row is whole, in the window, and apart from the others.
    let mut rects: Vec<Rect> = Vec::new();
    for index in shown(&window) {
        let rect = rect_of(&window.chrome, Control::Engine(index));
        let room = window.chrome.train_rect().expect("the window");
        assert!(rect.h >= 16 && rect.w > 150, "{rect:?}");
        assert!(rect.x >= room.x && rect.bottom() <= room.bottom());
        assert!(rects.iter().all(|other| other.bottom() <= rect.y));
        rects.push(rect);
    }
    // The rest are a click away, and every one can be reached.
    let mut seen = shown(&window);
    for turn in 0..3 {
        window.click_control(Control::MoreEngines, 1_100 + 100 * turn);
        seen.extend(shown(&window));
    }
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen, (0..9).collect::<Vec<_>>());

    let before = window.frame();
    let other = *shown(&window)
        .iter()
        .find(|index| **index != 4)
        .expect("another");
    window.click_control(Control::Engine(other), 1_500);
    settle(&mut window, 1_550);
    let pick = chosen(&window);
    assert_eq!(pick.title, engines[other].title);
    assert!(bought(&window).is_empty(), "looking is no purchase");
    let row = rect_of(&window.chrome, Control::Engine(other));
    let marked = changed(&before, &window.frame());
    assert!(marked
        .iter()
        .any(|(x, y)| row.contains(*x as f64, *y as f64)));

    let cash = window.host.session().player().cash;
    window.click_control(Control::Buy, 1_600);
    settle(&mut window, 1_650);
    assert_eq!(bought(&window), [pick.name.as_str()]);
    let paid = cash - window.host.session().player().cash;
    assert_eq!(pick.price, Some(format!("${}K", paid / 1_000.0)));
    // It wants its stops now, and names itself.
    let railway = window.host.railway();
    assert!(railway.drafting && railway.engines.is_empty());
    assert_eq!(railway.consist, format!("{} with 4 cars", pick.title));
    assert!(window.chrome.rect_of(Control::Engine(0)).is_none());
}

#[test]
fn one_that_cannot_be_paid_says_so_and_a_new_one_is_announced() {
    let mut window = over(game(16_000.0));
    window.click_control(Control::Start, 50);
    settle(&mut window, 52);
    window.read_on(54);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    settle(&mut window, 1_050);
    assert_eq!(chosen(&window).title, "Kind4 2-2-0", "the one it can pay");
    let engines = window.host.railway().engines;
    assert!(engines
        .iter()
        .all(|one| one.payable == (one.title == "Kind4 2-2-0")));
    let dear = *shown(&window)
        .iter()
        .find(|index| **index != 4)
        .expect("another");
    window.click_control(Control::Engine(dear), 1_100);
    window.click_control(Control::Buy, 1_200);
    settle(&mut window, 1_250);
    assert!(bought(&window).is_empty());
    assert_eq!(
        window.host.notice().as_deref(),
        Some("You cannot pay for the train. Build less, or let a train earn first.")
    );
    window.click_control(Control::LeaveTrain, 1_300);

    // Months go by without a word; June 1841 has one, in the corner where no window is
    // wanted for it.
    window.chrome.set_options(rt3play::options::Options {
        new_engines: false,
        ..window.chrome.options()
    });
    let month = u64::from(window.host.session().rules().ticks_per_month);
    window.host.advance(month * 16);
    settle(&mut window, 9_000);
    assert_eq!(window.host.session().date().expect("a date").month, 5);
    assert_eq!(window.chrome.banner(), None);
    window.host.advance(month);
    settle(&mut window, 10_000);
    let news = window.chrome.banner().map(str::to_string);
    assert_eq!(news.as_deref(), Some("New locomotive: Newest 2-2-0, $60K"));
    settle(&mut window, 15_000);
    assert_eq!(window.chrome.banner().map(str::to_string), news);
    settle(&mut window, 16_100);
    assert_eq!(window.chrome.banner(), None);
    window.click_control(Control::Tool(Tool::Train), 16_200);
    assert_eq!(window.host.railway().engines[0].title, "Newest 2-2-0");
}

/// A directory of its own for a pair, gone with it.
struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let name = format!("rt3play-market-{tag}-{}", std::process::id());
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

#[test]
fn the_window_sells_the_locomotives_of_the_year_of_each_scenario() {
    // The first answer to *Germantown*'s question brings a third one early (#397).
    for (map, first, count) in [("Germantown", "Norris 4-2-0", 3), ("Pacific NW", "", 5)] {
        let dir = Dir::new(&map.replace(' ', "-"));
        let size = (WIDTH, HEIGHT);
        let Some(mut window) = Installed::open_map(&dir.0, map, size, true) else {
            eprintln!("RT3_HOME unset; skipping the locomotives of the year");
            return;
        };
        if window.chrome.rect_of(Control::Start).is_some() {
            window.click_control(Control::Start, 50);
            settle(&mut window, 52);
            window.read_on(54);
        }
        settle(&mut window, 60);
        window.read_on(70);
        window.click_control(Control::Tool(Tool::Train), 100);
        settle(&mut window, 150);
        let engines = window.host.railway().engines;
        println!("{map}: {engines:?}");
        assert_eq!(engines.len(), count, "{map}");
        assert!(engines.iter().any(|one| one.title.starts_with(first)));
        assert!(engines.iter().all(|one| one.title != "Planet 2-2-0"));
        assert_eq!(shown(&window).len(), count, "all in sight");
        dump(&mut window, &format!("choice-{}", map.replace(' ', "-")));
        let other = engines.iter().position(|one| !one.chosen).expect("another");
        window.click_control(Control::Engine(other), 200);
        settle(&mut window, 250);
        assert_eq!(chosen(&window).title, engines[other].title);
        dump(&mut window, &format!("chosen-{}", map.replace(' ', "-")));
    }
}

/// Builds stations at places with the Station tool.
fn build(window: &mut Window, places: &[[f64; 2]]) {
    window.click_control(Control::Tool(Tool::Station), 60);
    for (index, at) in places.iter().enumerate() {
        let spot = pixel_over(window, *at, true);
        window.click(spot, 61 + 100 * index as u64);
    }
    let built = window.host.session().built_stations().len();
    assert_eq!(built, places.len(), "{:?}", window.host.notice());
}

/// *Pacific NW*, where two stations may stand apart: a draft over a slope says what is then paid, Undo gives it
/// back, and a *Consolidation* of 1875 runs with its own model.
#[test]
fn a_draft_over_a_slope_costs_what_it_says() {
    let dir = Dir::new("slope");
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the draft over a slope");
        return;
    };
    let [checkpoint, log] = ["session.json", "orders.jsonl"].map(|name| dir.0.join(name));
    let _ = session_cmd::run(SessionCommand {
        checkpoint: checkpoint.clone(),
        log: log.clone(),
        path: Some(home),
        json: false,
        action: Action::InitMap {
            map: "Pacific NW".to_string(),
            months: 600,
            seed: 7,
            costs: true,
            computer_players: 0,
        },
    });
    let opened = SessionStore::open(checkpoint, log, None);
    let mut opened = opened.map_err(|why| why.to_string()).expect("opens");
    let session = &opened.session;
    // Two stations with a slope between them, by what the session allows.
    use engine::track::{distance, TrackWorld};
    let town = &session.places()[0];
    let near = |reach: std::ops::Range<f64>, from: [f64; 2]| {
        let steps = (-60..=60).flat_map(|x| (-60..=60).map(move |z| (x, z)));
        steps
            .map(|(x, z)| [from[0] + 46.0 * f64::from(x), from[1] + 46.0 * f64::from(z)])
            .filter(move |at| reach.contains(&distance(*at, from)))
            // A click is a little off, and no house stands so near.
            .filter(|at| {
                let around = [
                    [0.0, 0.0],
                    [12.0, 0.0],
                    [-12.0, 0.0],
                    [0.0, 12.0],
                    [0.0, -12.0],
                ];
                let mut around = around.iter().map(|by| [at[0] + by[0], at[1] + by[1]]);
                around.all(|at| session.check_trackside_station(at, 0.0).is_ok())
            })
            .collect::<Vec<_>>()
    };
    // The draft goes straight between the nearer ends: it climbs, and no house is in its way.
    let climb = |session: &Session, from: [f64; 2], to: [f64; 2]| -> Option<f64> {
        let world = session.track_world();
        let ends = |at: [f64; 2]| engine::track::station_track(at, 0.0);
        let (a, b) = (ends(from), ends(to));
        let pairs = a.iter().flat_map(|a| b.iter().map(move |b| (*a, *b)));
        let near = pairs.min_by(|x, y| distance(x.0, x.1).total_cmp(&distance(y.0, y.1)));
        // Track leaves a station the way it lies there: the two are about in a line.
        let ahead = |(a, b): &([f64; 2], [f64; 2])| (b[1] - a[1]).abs() < 0.3 * (b[0] - a[0]).abs();
        let near = near.filter(ahead);
        // A click puts a station a few dozen units off.
        let (a, b) = near.filter(|(a, b)| {
            [-40.0, 0.0, 40.0].iter().all(|by| {
                let [a, b] = [a, b].map(|at| [at[0], at[1] + by]);
                is_clear(session, a, b) && engine::bridge::too_steep(&[a, b], &world).is_none()
            })
        })?;
        Some((world.height(a) - world.height(b)).abs()).filter(|up| (60.0..140.0).contains(up))
    };
    let station = |at: [f64; 2]| SessionOrder::BuildTracksideStation {
        at,
        heading: 0.0,
        size: Default::default(),
    };
    let pair = near(0.0..700.0, town.at).into_iter().find_map(|from| {
        let there = near(1_000.0..1_500.0, from).into_iter();
        let there = there.filter_map(|to| Some((climb(session, from, to)?, to)));
        let mut there: Vec<(f64, [f64; 2])> = there.collect();
        there.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Stations level their ground, by which the slope beside them grows.
        let mut there = there.into_iter().map(|(_, to)| [from, to].map(station));
        there.find(|both| {
            let mut trial = session.clone();
            let stand = both.iter().all(|one| trial.apply(one.clone()).is_ok());
            stand && climb(&trial, from, trial.built_stations()[1].at).is_some()
        })
    });
    // By order: on a hillside a click lands up to 300 units off.
    for order in pair.expect("a slope by the town") {
        opened
            .session
            .apply(order.clone())
            .expect("as in the trial");
        let kept = opened.store.commit(&opened.session, &order);
        kept.map_err(|why| why.to_string()).expect("kept");
    }
    let saved = opened.store.save(&opened.session);
    saved.map_err(|why| why.to_string()).expect("saved");
    drop(opened);
    let mut window = Installed::resume(&dir.0, WIDTH, HEIGHT).expect("the installation");
    settle(&mut window, 52);
    window.read_on(54);
    let built = |nth: usize| window.host.session().built_stations()[nth].at;
    let (from, to) = (built(0), built(1));
    let cash = window.host.session().player().cash;
    window.click_control(Control::Tool(Tool::Track), 100);
    let ends = |at: [f64; 2]| engine::track::station_track(at, 0.0);
    let (a, b) = (ends(from), ends(to));
    // From the nearer ends of their own track.
    let pairs = a.iter().flat_map(|a| b.iter().map(move |b| (*a, *b)));
    let (start, end) = pairs
        .min_by(|x, y| distance(x.0, x.1).total_cmp(&distance(y.0, y.1)))
        .expect("ends");
    let middle = [(start[0] + end[0]) / 2.0, (start[1] + end[1]) / 2.0];
    window.host.look_at(middle);
    let (press, over) = (pixel_in(&window, start), pixel_in(&window, end));
    window.poll(&pointer(Some(press), false, 0.0, 200));
    window.poll(&pointer(Some(press), true, 0.0, 240));
    window.poll(&pointer(Some(over), true, 0.0, 280));
    window.poll(&pointer(Some(over), true, 0.0, 320));
    let hint = window.host.tool_panel().hint.expect("the draft's price");
    println!("{hint}");
    dump(&mut window, "draft-slope");
    window.poll(&pointer(Some(over), false, 0.0, 360));
    let paid = cash - window.host.session().player().cash;
    assert!(paid > 0.0, "{:?}", window.host.notice());
    let words = format!("${:.0}K", paid / 1_000.0);
    assert!(hint.starts_with(&words), "{hint} and {paid}");
    // More than level ground of that length: it climbs.
    let line = window
        .host
        .session()
        .network()
        .paths()
        .last()
        .expect("a line");
    let level = window.host.session().track_per_unit() * engine::track::path_length(line);
    assert!(paid > 1.5 * level, "{paid} {level}");
    window.click_control(Control::Undo, 500);
    assert_eq!(window.host.session().player().cash, cash);
}

/// Every locomotive a map can sell has its own model in the 3D view.
#[test]
fn every_locomotive_that_can_be_bought_has_a_model() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the locomotives' models");
        return;
    };
    let assets = rt3play::assets::Assets::load(&home, &[]).expect("the installation");
    let session = rt3ctl::session_cmd::new_map_session(&home, "Germantown", 12, 7, true);
    let session = session.expect("a start");
    let models = &session.market().expect("a market").models;
    assert_eq!(models.len(), 66);
    for model in models {
        let drawn = assets.vehicle(&model.name);
        let length = drawn.and_then(|drawn| drawn.length());
        let length = length.unwrap_or_else(|| panic!("{} has a model", model.title));
        assert!((30.0..170.0).contains(&length), "{} {length}", model.title);
    }
}

/// A train with a locomotive of a later year on its line, for the eye.
#[test]
fn a_later_locomotive_runs_with_its_own_model() {
    let dir = Dir::new("later");
    let size = (WIDTH, HEIGHT);
    let Some(mut window) = Installed::open_map(&dir.0, "Italy", size, true) else {
        eprintln!("RT3_HOME unset; skipping the later locomotive");
        return;
    };
    window.click_control(Control::Start, 50);
    settle(&mut window, 52);
    window.read_on(54);
    let site = |window: &Window, town: &str| {
        let session = window.host.session();
        let places = session.places().iter();
        let at = places.clone().find(|one| one.name == town).expect(town).at;
        let steps = (-15..=15).flat_map(|x| (-15..=15).map(move |z| (f64::from(x), f64::from(z))));
        let mut points: Vec<[f64; 2]> = steps
            .map(|(x, z)| [at[0] + 23.0 * x, at[1] + 23.0 * z])
            .collect();
        points.sort_by(|a, b| {
            let away = |point: &[f64; 2]| engine::track::distance(*point, at);
            away(a).total_cmp(&away(b))
        });
        let mut points = points.into_iter();
        points
            .find(|at| session.check_trackside_station(*at, 0.0).is_ok())
            .expect("a site")
    };
    let sites = ["Rome", "Naples"].map(|town| site(&window, town));
    build(&mut window, &sites);
    window.click_control(Control::Tool(Tool::Track), 60);
    window.click_control(Control::Route, 80);
    assert_eq!(window.host.session().network().paths().len(), 3);
    window.click_control(Control::Tool(Tool::Train), 100);
    let engines = window.host.railway().engines;
    println!("{engines:?}");
    let mallard = engines
        .iter()
        .position(|one| one.title.starts_with("Mallard"))
        .expect("on sale in 1946");
    window.click_control(Control::Engine(mallard), 200);
    dump(&mut window, "choice-Italy");
    window.click_control(Control::Buy, 300);
    let stops: Vec<usize> = window
        .host
        .railway()
        .stations
        .iter()
        .map(|s| s.id)
        .collect();
    for (index, stop) in stops.iter().enumerate() {
        window.click_control(Control::AddStop(*stop), 400 + 100 * index as u64);
    }
    window.click_control(Control::Dispatch, 700);
    window.host.advance(45);
    // On its way, and not at a stop.
    for _ in 0..30 {
        let trip = window.host.session().trains()[0].trip;
        if trip.is_some_and(|trip| trip.movement.speed > 0.0) {
            break;
        }
        window.host.advance(1);
    }
    window.click_control(Control::FocusTrain, 800);
    window.click_control(Control::Camera(rt3play::chrome::Camera::ZoomIn), 900);
    settle(&mut window, 1_000);
    let session = window.host.session();
    let trains = session.trains();
    let trip = trains[0].trip.expect("under way");
    assert!(trip.movement.speed > 0.0);
    assert_eq!(window.host.projection(), Projection::ThreeD);
    dump(&mut window, "mallard-runs");
}
