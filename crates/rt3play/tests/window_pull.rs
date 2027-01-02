//! What a locomotive pulls, in the window (#413), by mouse at 800 × 600: before the
//! purchase, for the number of cars, on a draft of track, and of a train that runs. Over
//! an authored map, and over the installation's art; those tests skip themselves without
//! `RT3_HOME`.

mod common;
use engine::session::StationSize;
use std::collections::BTreeMap;
use std::path::PathBuf;

use client_core::Tool;
use common::*;
use engine::market::{Market, Model};
use engine::prices::{LocomotivePrice, Prices};
use engine::pull::{Car, Engine, Stock};
use engine::session::{Session, SessionOrder};
use rt3_kit::trees::Trees;
use rt3_kit::typed::Power;
use rt3play::chrome::{Control, List};
use rt3play::railway::Going;

/// Two locomotives over the shared map of two towns: a quick one for a few cars and a
/// strong one.
fn game() -> Session {
    let kinds = [("Quick", 60.0, 20.0, 0), ("Strong", 30.0, 150.0, 1)];
    let model = |(name, top_speed, _, year): (&str, f64, f64, u32)| Model {
        name: format!("{name} Loco"),
        title: format!("{name} 2-2-0"),
        id: format!("{name}L"),
        years: [1830 + year, 1980],
        power: Power::Steam,
        top_speed,
        price: 20_000.0,
        upkeep: 6_000.0,
        allowed: true,
        in_region: true,
    };
    let engine = |(name, top_speed, free, _): (&str, f64, f64, u32)| Engine {
        name: format!("{name} Loco"),
        id: format!("{name}L"),
        power: Power::Steam,
        top_speed,
        weight: 40.0,
        free,
        fiftieth: 4.0,
        gathers: 4,
        reliability: 1,
        fuel: 6.0,
    };
    let models: Vec<Model> = kinds.map(model).into();
    let price = |model: &Model| LocomotivePrice {
        name: model.name.clone(),
        price: model.price,
        upkeep: model.upkeep,
    };
    let prices = Prices::new(50_000.0, models.iter().map(price).collect());
    let trees = Trees {
        counts: vec![0; 1_600],
        cols: 40,
    };
    let stock = Stock {
        extras: Default::default(),
        engines: kinds.map(engine).into(),
        cars: vec![Car {
            kind: "BOX".to_string(),
            years: [1800, 9999],
            weight: 10.0,
        }],
        cargo: BTreeMap::new(),
    };
    let shared = session();
    let mut rules = *shared.rules();
    (rules.company.initial_cash, rules.months) = (1e6, 900);
    Session::from_map(shared.world().clone(), 1840, rules)
        .and_then(|session| session.with_track_site(shared.track_site().clone()))
        .and_then(|session| session.with_places(shared.places().to_vec()))
        .and_then(|session| {
            // A goal that leaves time for a breakdown.
            let mut goal = shared.objective().expect("one").clone();
            goal.bronze = 1_900;
            session.with_objective(goal)
        })
        .and_then(|session| session.with_prices(prices))
        .and_then(|session| session.with_freight(ore()))
        .and_then(Session::with_trains)
        .and_then(|session| session.with_pull(stock))
        .and_then(|session| {
            session.with_market(Market {
                models,
                any_time: false,
                trees,
            })
        })
        .expect("a game with pull")
}

/// The table of the locomotive that is chosen.
fn table(window: &Window) -> Vec<[String; 5]> {
    let engines = window.host.railway().engines;
    let chosen = engines.into_iter().find(|engine| engine.chosen);
    chosen.expect("one is chosen").pulls
}

fn choose(window: &mut Window, title: &str, t_ms: u64) {
    let engines = window.host.railway().engines;
    let index = engines.iter().position(|one| one.title.starts_with(title));
    window.click_control(Control::Engine(index.expect(title)), t_ms);
    settle(window, t_ms + 40);
}

#[test]
fn the_window_says_what_each_pulls_and_gives_a_train_its_cars() {
    let mut window = over(game());
    two_stations_and_route(&mut window);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    settle(&mut window, 1_050);
    choose(&mut window, "Quick", 1_100);
    let quick = table(&window);
    let words = |row: &[String; 5]| row.join(" ");
    assert_eq!(words(&quick[0]), "Cars 2 4 6 8");
    // 20 tons are free; 40, 60 and 80 are 5, 10 and 15 times 4 too many.
    assert_eq!(words(&quick[1]), "Level 60 54 49 44");
    assert!(quick[2][0].starts_with("2%") && quick[3][0].starts_with("4%"));
    let number = |row: usize, column: usize| quick[row][column].parse::<f64>().expect("mph");
    for column in 1..5 {
        assert!(number(2, column) >= number(3, column), "{quick:?}");
        assert!(number(3, column) > number(4, column), "{quick:?}");
    }
    let before = window.frame();
    choose(&mut window, "Strong", 1_200);
    assert_eq!(words(&table(&window)[1]), "Level 30 30 30 30");
    assert!(!changed(&before, &window.frame()).is_empty(), "it is drawn");

    // Its cars, by two buttons under the table, from one to eight.
    let consist = |window: &Window| window.host.railway().consist;
    assert_eq!(consist(&window), "Strong 2-2-0 with 4 cars");
    let room = window.chrome.train_rect().expect("the window");
    for by in [-1, 1] {
        let rect = rect_of(&window.chrome, Control::Cars(by));
        assert!(rect.h >= 16 && rect.w > 60, "{rect:?}");
        assert!(rect.x >= room.x && rect.bottom() <= room.bottom());
    }
    for turn in 0..6 {
        window.click_control(Control::Cars(1), 1_300 + 20 * turn);
    }
    assert_eq!(consist(&window), "Strong 2-2-0 with 8 cars");
    for turn in 0..2 {
        window.click_control(Control::Cars(-1), 1_500 + 20 * turn);
    }
    settle(&mut window, 1_600);
    assert_eq!(consist(&window), "Strong 2-2-0 with 6 cars");
    window.click_control(Control::Buy, 1_700);
    settle(&mut window, 1_750);
    let orders = window.host.orders();
    let SessionOrder::BuyTrain { locomotive, cars } = &orders.last().expect("one").order else {
        panic!("{orders:?}");
    };
    assert_eq!((locomotive.as_str(), cars.len()), ("Strong Loco", 6));
    assert!(window.chrome.rect_of(Control::Cars(1)).is_none());
}

/// Buys the chosen train and sends it between the two stations.
fn dispatch(window: &mut Window, t_ms: u64) {
    window.click_control(Control::Buy, t_ms);
    settle(window, t_ms + 20);
    let stations = window.host.railway().stations;
    for (index, station) in stations.iter().enumerate() {
        window.click_control(Control::AddStop(station.id), t_ms + 40 + 40 * index as u64);
    }
    window.click_control(Control::Dispatch, t_ms + 200);
    settle(window, t_ms + 240);
    // From a stop where nothing waits it goes at once.
    let pace = window.host.railway().pace.unwrap_or_default();
    assert!(pace.is_empty() || pace.starts_with("0 of "), "{pace}");
}

#[test]
fn a_train_says_how_fast_it_goes_and_when_it_breaks_down() {
    let mut window = over(game());
    two_stations_and_route(&mut window);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    settle(&mut window, 1_050);
    choose(&mut window, "Quick", 1_100);
    dispatch(&mut window, 1_200);
    let (mut said, mut does) = (Vec::new(), Vec::new());
    let mut now = 2_000;
    for _ in 0..200 {
        window.host.advance(1);
        let railway = window.host.railway();
        said.extend(railway.pace);
        let look = &railway.trains[0].look;
        does.extend(look.going);
        assert_eq!(look.stores, None, "nobody takes on water in this game");
    }
    // It gathers speed, and slows down before its stop.
    assert!(does.contains(&Going::Gathers) && does.contains(&Going::Loses));
    said.dedup();
    assert!(
        said.iter().any(|one| one.contains("it gathers speed")),
        "{said:?}"
    );
    assert!(said
        .iter()
        .all(|one| one.contains("miles an hour") || one.contains("water")));
    // It is drawn in the train's pane.
    let mut told = false;
    for _ in 0..60 * 12 {
        window.host.advance(30);
        now += 40;
        settle(&mut window, now);
        if let Some(last) = window.host.session().mishaps().first() {
            let words = format!("Train {} has ", last.train);
            told = window
                .chrome
                .banner()
                .is_some_and(|one| one.starts_with(&words));
            break;
        }
    }
    let session = window.host.session();
    let date = session.date().expect("a date");
    assert!(told, "{:?} {date}", session.mishaps());
}

/// Towers and sheds by mouse (`docs/evidence/service-buildings-v1.md`): the guide asks for
/// what the train finds nowhere, the station pane's buttons place it on the line, and a
/// game of before has the buttons closed.
#[test]
fn a_tower_and_a_shed_are_placed_where_the_guide_asks_for_them() {
    use engine::services::Serves;
    use rt3play::chrome::Closed;

    let mut old = over(game());
    old.click_control(Control::Start, 50);
    old.click_control(Control::Tool(Tool::Station), 100);
    settle(&mut old, 150);
    let shown = |window: &Window, control| window.chrome.rect_of(control).is_some();
    assert!(shown(&old, Control::Closed(Closed::ServiceTower)));
    assert!(!shown(&old, Control::Serve(Serves::Tower)));

    let mut window = over(game().with_services().expect("with towers"));
    two_stations_and_route(&mut window);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    settle(&mut window, 1_050);
    choose(&mut window, "Quick", 1_100);
    dispatch(&mut window, 1_200);
    window.click_control(Control::Continue, 1_900);
    let next = window.host.guide().next;
    assert!(
        next.contains("a service tower (station hammer)") && next.contains("needs water"),
        "{next}"
    );
    // Out of water it says why it crawls, and what is missing.
    let mut said = Vec::new();
    for _ in 0..60 * 30 {
        window.host.advance(1);
        said.extend(window.host.railway().pace);
    }
    let railway = window.host.railway();
    let stores = railway.trains[0].look.stores.expect("it takes them on");
    assert_eq!(stores.water, Some(0.0));
    assert!(stores.oil < 1.0 && stores.least() == 0.0, "{stores:?}");
    // Its sheet has the same, and its accounts.
    let sheet = railway.aboard.expect("the sheet of the train");
    let record = sheet.record.expect("what it came to");
    assert_eq!(record.stores, Some(stores));
    let [revenue, upkeep, fuel, profit] = record.sums.expect("a game with costs");
    for year in 0..3 {
        if let Some(profit) = profit[year] {
            let sums = [revenue, upkeep, fuel].map(|sums| sums[year].expect("the same years"));
            assert!((sums[0] - sums[1] - sums[2] - profit).abs() < 1e-6);
        }
    }
    window.click_control(Control::List(List::Trains), 190_000);
    settle(&mut window, 190_050);
    // The list can be sorted by who lacks most.
    assert!(shown(&window, Control::SortRows(5)));
    assert!(said.iter().any(
        |one| one.contains("it is out of water") && one.contains("No service tower on its way")
    ));

    let line = window.host.session().network().paths().last().expect("one");
    let (first, last) = (line[0], line[line.len() - 1]);
    let part = |by: f64| [0, 1].map(|i| first[i] + (last[i] - first[i]) * by);
    let mut now = 200_000;
    for (serves, by, wants) in [
        (Serves::Tower, 0.5, "maintenance shed"),
        (Serves::Shed, 0.25, "Your line is open"),
    ] {
        window.click_control(Control::Tool(Tool::Station), now);
        settle(&mut window, now + 50);
        window.click_control(Control::Serve(serves), now + 100);
        settle(&mut window, now + 150);
        assert_eq!(window.host.placing(), Some(serves));
        window.host.look_at(part(by));
        settle(&mut window, now + 200);
        let at = pixel_in(&window, part(by));
        dump(&mut window, serves.name());
        window.poll(&pointer(Some(at), false, 0.0, now + 300));
        let panel = window.host.tool_panel();
        assert_eq!(panel.notice, None, "{panel:?}");
        assert_eq!(panel.lines[0], serves.title());
        assert!(panel.cost.is_some());
        let cash = window.host.session().player().cash;
        window.click(at, now + 400);
        let own = window.host.session().own_standing().expect("it stands");
        let built = own.buildings.last().expect("one");
        assert_eq!(built.service, serves.service());
        assert!(window.host.session().player().cash < cash);
        let next = window.host.guide().next;
        assert!(next.contains(wants), "{next}");
        // Under the resting pointer nothing is wrong. Beside it another is refused, with
        // the reason.
        window.poll(&pointer(Some(at), false, 0.0, now + 500));
        assert_eq!(window.host.tool_panel().notice, None);
        let beside = (at.0 + 10.0, at.1);
        window.poll(&pointer(Some(beside), false, 0.0, now + 600));
        let notice = window.host.tool_panel().notice.expect("a reason");
        assert!(notice.contains("Too close"), "{notice}");
        now += 1_000;
    }
    // The small station's button goes back to stations, and Undo takes the shed.
    window.click_control(Control::Size(StationSize::Small), now);
    assert_eq!(window.host.placing(), None);
    window.host.undo().expect("undone");
    assert_eq!(window.host.session().services().len(), 1);
}

/// A directory of its own for a pair, gone with it.
struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let name = format!("rt3play-pull-{tag}-{}", std::process::id());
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

/// *Crossing the Alps* with the original's art, as a sandbox, where two stations may stand
/// apart: a line over a slope is drafted and laid, a locomotive is chosen by what it pulls, and its train says what slows it.
#[test]
fn a_line_over_the_alps_says_what_its_grade_means() {
    let dir = Dir::new("alps");
    let size = (WIDTH, HEIGHT);
    let Some(mut window) = Installed::open_map(&dir.0, "Crossing the Alps", size, false) else {
        eprintln!("RT3_HOME unset; skipping the line over the Alps");
        return;
    };
    window.click_control(Control::Start, 50);
    let said = over_the_alps(window);
    assert!(said.iter().any(|one| one.contains("it climbs")), "{said:?}");
}

/// The same in the original's sandbox, which has no goal, no briefing and no events.
#[test]
fn a_line_is_laid_and_run_in_a_sandbox() {
    let dir = Dir::new("alps-sandbox");
    let size = (WIDTH, HEIGHT);
    let Some(window) = Installed::open_sandbox(&dir.0, "Crossing the Alps", size) else {
        eprintln!("RT3_HOME unset; skipping the sandbox in the Alps");
        return;
    };
    // An engine of 1930 has the strength for that slope.
    let said = over_the_alps(window);
    let fast = |one: &String| one.contains("that is all it can do");
    assert!(said.iter().any(fast), "{said:?}");
}

/// What is said of the train on its way.
fn over_the_alps(mut window: Window) -> Vec<String> {
    settle(&mut window, 52);
    window.read_on(54);
    use engine::track::{distance, TrackWorld};
    let session = window.host.session();
    let world = session.track_world();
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
    // As near the town as one can stand, for the train to have something to load: from an
    // empty stop it goes at once.
    let from = near(0.0..700.0, town.at)
        .into_iter()
        .min_by(|a, b| distance(*a, town.at).total_cmp(&distance(*b, town.at)))
        .expect("room by the town");
    let climb = |at: &[f64; 2]| (world.height(*at) - world.height(from)).abs();
    let to = near(1_000.0..1_500.0, from)
        .into_iter()
        .filter(|at| (120.0..320.0).contains(&climb(at)))
        .max_by(|a, b| climb(a).total_cmp(&climb(b)))
        .expect("a slope by the town");
    window.click_control(Control::Tool(Tool::Station), 60);
    // Locked: a flexible station would turn along its line, and the drag begins at its end.
    window.click_control(Control::Flexible(false), 60);
    for (index, at) in [from, to].iter().enumerate() {
        let spot = pixel_over(&mut window, *at, true);
        window.click(spot, 61 + 100 * index as u64);
    }
    assert_eq!(window.host.session().built_stations().len(), 2);
    let built = |nth: usize| window.host.session().built_stations()[nth].at;
    let ends = [built(0), built(1)].map(|at| engine::track::station_track(at, 0.0));
    let pairs = (ends[0].iter()).flat_map(|a| ends[1].iter().map(move |b| (*a, *b)));
    let (start, end) = pairs
        .min_by(|x, y| distance(x.0, x.1).total_cmp(&distance(y.0, y.1)))
        .expect("ends");
    window.click_control(Control::Tool(Tool::Track), 300);
    let middle = [(start[0] + end[0]) / 2.0, (start[1] + end[1]) / 2.0];
    window.host.look_at(middle);
    let (press, over) = (pixel_in(&window, start), pixel_in(&window, end));
    window.poll(&pointer(Some(press), false, 0.0, 400));
    window.poll(&pointer(Some(press), true, 0.0, 440));
    window.poll(&pointer(Some(over), true, 0.0, 480));
    window.poll(&pointer(Some(over), true, 0.0, 520));
    let lines = window.host.tool_panel().lines;
    let said = lines
        .iter()
        .find(|line| line.contains("miles an hour up it"));
    println!("{}", said.expect("what the grade means"));
    dump(&mut window, "alps-draft");
    window.poll(&pointer(Some(over), false, 0.0, 560));
    assert!(window.host.session().network().paths().len() > 2);

    window.click_control(Control::Tool(Tool::Train), 1_000);
    settle(&mut window, 1_050);
    let rows = table(&window);
    println!("{rows:?}");
    assert_eq!(rows.len(), 5);
    dump(&mut window, "alps-choice");
    for turn in 0..4 {
        window.click_control(Control::Cars(1), 1_100 + 20 * turn);
    }
    settle(&mut window, 1_200);
    dump(&mut window, "alps-eight-cars");
    dispatch(&mut window, 1_300);
    let mut said = Vec::new();
    for tick in 0..400 {
        window.host.advance(1);
        if let Some(words) = window.host.railway().pace {
            if words.contains("it climbs")
                && said.iter().all(|one: &String| !one.contains("climbs"))
            {
                settle(&mut window, 2_000 + 40 * tick);
                dump(&mut window, "alps-climbs");
            }
            said.push(words);
        }
    }
    said.sort();
    said.dedup();
    println!("{said:#?}");
    said
}
