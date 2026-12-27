//! The goals that ask for a speed, for miles of track and for territories (#411), as the
//! window writes them: over games of the installation's maps that a pair of stations and a
//! train were played into. They skip themselves without `RT3_HOME`.

mod common;
use common::*;
use engine::session::{Session, SessionOrder};
use engine::track::STATION_CATCHMENT;
use rt3ctl::session_cmd::{route_order, SessionStore};
use rt3play::chrome::Control;
use rt3play::goal::What;
use std::path::{Path, PathBuf};

/// Writes a private picture when `RT3_GOAL_SHOTS` names a directory.
fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_GOAL_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

/// The place nearest a town where a station may stand.
fn site(session: &Session, town: &str) -> [f64; 2] {
    let mut places = session.places().iter();
    let at = places.find(|one| one.name == town).expect("a town").at;
    let reach = (STATION_CATCHMENT / 46.0) as i32;
    let mut points: Vec<[f64; 2]> = (-reach..=reach)
        .flat_map(|x| (-reach..=reach).map(move |z| [x, z].map(|way| f64::from(way) * 46.0)))
        .map(|[x, z]| [at[0] + x, at[1] + z])
        .collect();
    let away = |point: &[f64; 2]| engine::track::distance(*point, at);
    points.sort_by(|a, b| away(a).total_cmp(&away(b)));
    let stands = |point: &[f64; 2]| session.check_trackside_station(*point, 0.0).is_ok();
    points.into_iter().find(stands).expect("a site")
}

/// Plays a line between two towns and a train on it into the pair of a new game with
/// costs, runs it so many ticks and opens the window over it.
fn played(dir: &Path, map: &str, towns: [&str; 2], ticks: u64) -> Window {
    let home = PathBuf::from(std::env::var_os("RT3_HOME").expect("the installation"));
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).expect("a directory");
    drop(Installed::open_map(dir, map, (WIDTH, HEIGHT), true).expect("a game"));
    let files = ["session.json", "orders.jsonl"].map(|file| dir.join(file));
    let [checkpoint, log] = files;
    let opened = SessionStore::open(checkpoint, log, Some(home));
    let mut opened = opened.unwrap_or_else(|refusal| panic!("{refusal}"));
    let (session, store) = (&mut opened.session, &mut opened.store);
    let mut order = |session: &mut Session, order: SessionOrder| {
        store
            .save(session)
            .unwrap_or_else(|refusal| panic!("{refusal}"));
        session.apply(order.clone()).expect("an order");
        store
            .commit(session, &order)
            .unwrap_or_else(|refusal| panic!("{refusal}"));
    };
    while let Some(event) = session.asked().map(|asked| asked.event.id) {
        order(session, SessionOrder::AnswerChoice { event, answer: 1 });
    }
    for town in towns {
        let at = site(session, town);
        order(
            session,
            SessionOrder::BuildTracksideStation {
                at,
                heading: 0.0,
                size: Default::default(),
            },
        );
    }
    let route = route_order(session, 1, 2).expect("a way");
    order(session, route);
    let stops = session.built_stations().iter().map(|one| one.id).collect();
    let offers = session.on_sale().expect("a market");
    let cheap = offers.iter().min_by(|a, b| a.price.total_cmp(&b.price));
    let locomotive = cheap.expect("something on sale").name.clone();
    let cars = vec!["Boxcar".to_string(); 4];
    order(session, SessionOrder::BuyTrain { locomotive, cars });
    let train = session.trains()[0].id;
    order(
        session,
        SessionOrder::AssignSchedule {
            train,
            stops,
            dwell_ticks: 5,
        },
    );
    let end = session.tick() + ticks;
    while session.tick() < end {
        session.step_ticks(end - session.tick());
        while let Some(event) = session.asked().map(|asked| asked.event.id) {
            order(session, SessionOrder::AnswerChoice { event, answer: 1 });
        }
    }
    store
        .save(session)
        .unwrap_or_else(|refusal| panic!("{refusal}"));
    drop(opened);
    let mut window = Installed::resume(dir, WIDTH, HEIGHT).expect("opens");
    settle(&mut window, 10);
    if window.chrome.rect_of(Control::Start).is_some() {
        window.click_control(Control::Start, 50);
    }
    settle(&mut window, 200);
    window
}

/// The line of the goal's conditions that has a word, and whether the condition is of the
/// kind that is expected there.
fn step(window: &Window, word: &str, kind: fn(&What) -> bool) -> String {
    let goal = window.host.goal().expect("a goal");
    let index = goal
        .steps
        .iter()
        .position(|(words, _)| words.contains(word));
    let index = index.unwrap_or_else(|| panic!("{word}: {:?}", goal.steps));
    assert!(kind(&goal.wants[index].what), "{:?}", goal.wants[index]);
    goal.steps[index].0.clone()
}

#[test]
fn a_goal_says_how_fast_goods_went_and_how_many_miles_and_countries_are_missing() {
    if std::env::var_os("RT3_HOME").is_none() {
        eprintln!("RT3_HOME unset; skipping the goals of speed, track and territories");
        return;
    }
    let dir = std::env::temp_dir().join(format!("rt3play-goals-{}", std::process::id()));

    // Gold asks for 20 miles an hour of freight. Nothing is known of the first year.
    let speed = |what: &What| *what == What::Speed(20);
    let mut window = played(&dir, "Germany", ["Berlin", "Magdeburg"], 300);
    assert_eq!(
        step(&window, "speed", speed),
        "Average speed of freight 0 of 20 mph in past years"
    );
    drop(window);
    window = played(&dir, "Germany", ["Berlin", "Magdeburg"], 400);
    let said = step(&window, "speed", speed);
    let now = said.trim_start_matches("Average speed of freight ");
    let now = now
        .trim_end_matches(" of 20 mph in past years")
        .parse::<i64>();
    assert!(matches!(now, Ok(3..=19)), "{said}");
    let medals = window.host.goal().expect("a goal").medals;
    assert!(
        medals[0].contains("average speed of freight 20 mph"),
        "{medals:?}"
    );
    assert_eq!(medals.len(), 3);
    shot(&mut window, "goal-speed");
    drop(window);

    let miles = |what: &What| *what == What::Track(5_000);
    let mut window = played(&dir, "South East USA", ["Atlanta", "Macon"], 30);
    let said = step(&window, "miles", miles);
    let laid = window.host.session().track_pieces(None) / 2;
    assert!(laid > 20);
    assert_eq!(said, format!("{laid} of 5,000 miles of track"));
    shot(&mut window, "goal-miles");
    drop(window);

    // The map's three companies are not there, so this one is not offered; its goal reads.
    let made = Installed::open_map(&dir, "State of Germany", (WIDTH, HEIGHT), true);
    let mut window = made.expect("a game");
    let states = |what: &What| *what == What::Territories(13);
    assert_eq!(
        step(&window, "territories", states),
        "0 of 13 territories joined"
    );
    window.click_control(Control::Start, 50);
    settle(&mut window, 200);
    shot(&mut window, "goal-territories");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}
