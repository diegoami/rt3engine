//! *War Effort* played by orders alone, with the goods its map gives once (`first_loads` 1,
//! `docs/evidence/standing-railways-v1.md`): no track, no station and no train is bought there.
//! Needs `RT3_HOME`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use engine::carriage::CargoChoice;
use engine::session::{Medal, Outcome, Session, SessionOrder};
use engine::territory::Way;
use rt3_kit::events::kind::Period;
use rt3ctl::session_cmd::new_map_session;

/// What gold asks for at the two ports, and a little more of it is fetched than needed.
const WANTED: [(&str, f64); 6] = [
    ("Ammunition", 15.0),
    ("Weapons", 15.0),
    ("Diesel", 15.0),
    ("Meat", 10.0),
    ("Clothing", 10.0),
    ("Cheese", 10.0),
];
const PORTS: [&str; 2] = ["New York Crossing", "Norfolk"];

fn new_game(seed: u64) -> Option<Session> {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping War Effort");
        return None;
    };
    Some(new_map_session(&home, "War Effort", 100, seed, true).expect("a new game"))
}

/// The loads of each cargo that a station has.
fn stock(session: &Session, station: usize) -> BTreeMap<String, f64> {
    let goods = session.goods(station).into_iter();
    let goods = goods.filter(|one| one.loads >= 0.5);
    goods.map(|one| (one.cargo, one.loads)).collect()
}

/// The goods of the original's own first day, by its save: station by station and to the load.
#[test]
fn the_goods_of_the_first_day_are_the_originals() {
    let Some(mut session) = new_game(1) else {
        return;
    };
    let at = |session: &Session, name: &str| {
        let stations = session.built_stations();
        let one = stations.iter().find(|one| one.label == name).expect(name);
        let stock = stock(session, one.id).into_iter();
        stock
            .map(|(name, loads)| format!("{name} {loads}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let look = |session: &Session| {
        assert_eq!(
            at(session, "Pittsburgh"),
            "Ammunition 6, Cheese 4, Diesel 2, Meat 6, Weapons 6"
        );
        assert_eq!(
            at(session, "Roanoke Junction"),
            "Cheese 4, Clothing 2, Meat 6"
        );
        assert_eq!(at(session, "Lynchburg Crossing"), "Clothing 8");
        assert_eq!(at(session, "Salisbury"), "Diesel 6");
        assert_eq!(at(session, "Harrisburg"), "");
        let freight = session.freight().expect("a game with goods");
        let map = freight.map();
        for (name, loads) in [
            ("Ammunition", 30.0),
            ("Weapons", 26.0),
            ("Diesel", 20.0),
            ("Cheese", 20.0),
            ("Meat", 18.0),
            ("Clothing", 16.0),
        ] {
            let cargo = map.cargo.iter().position(|one| one.name == name);
            let cargo = cargo.expect(name);
            let all = (0..map.ground.cells()).map(|cell| freight.stock(cell, cargo));
            assert_eq!(all.sum::<f64>(), loads, "{name}");
        }
    };
    look(&session);
    // None is made and none moves by itself, or is wasted.
    let order = SessionOrder::AnswerChoice {
        event: 2,
        answer: 1,
    };
    session.apply(order).expect("an answer");
    session.step_ticks(360);
    look(&session);
}

/// One who plays: each train that carries nothing is sent for the goods that are still wanted
/// and bring most for the way there, by the track, and to the nearer port.
#[derive(Default)]
struct Player {
    ports: Vec<usize>,
    /// What each train was sent for.
    sent: BTreeMap<usize, Vec<(String, f64)>>,
    /// How many it had aboard when it was last looked at.
    aboard: BTreeMap<usize, usize>,
}

/// Goods that a train could fetch, and to which port.
struct Errand {
    /// The loads that count, by the length of the way.
    worth: f64,
    station: usize,
    port: usize,
    takes: Vec<(String, f64)>,
}

fn brought(session: &Session, cargo: &str) -> f64 {
    let cargo = Some(cargo.as_bytes());
    let loads = session.hauled_by(5, Way::To, cargo, Period::LifeToDate);
    loads.expect("a game with territories")
}

/// How far a train has to go from where it is over two stops: tried on a copy of the game.
fn way(session: &Session, train: usize, stops: [usize; 2]) -> Option<f64> {
    let mut tried = session.clone();
    let order = SessionOrder::AssignSchedule {
        train,
        stops: stops.to_vec(),
        dwell_ticks: 1,
    };
    tried.apply(order).ok()?;
    let trains = tried.trains();
    let trip = trains.iter().find(|one| one.id == train)?.trip?;
    Some(trip.schedule.stops.get(1)?.distance - trip.movement.distance)
}

impl Player {
    fn plan(&mut self, session: &mut Session) {
        let trains: Vec<(usize, usize)> = (session.trains().iter())
            .map(|train| (train.id, train.loaded))
            .collect();
        for (train, loaded) in trains {
            let had = self.aboard.insert(train, loaded).unwrap_or(0);
            if loaded == 0 && had > 0 {
                self.sent.remove(&train);
            }
            if !self.sent.contains_key(&train) {
                self.send(session, train);
            }
        }
    }

    /// The loads of each cargo that nobody was sent for yet.
    fn lacks(&self, session: &Session) -> BTreeMap<&'static str, f64> {
        let lack = |(cargo, wanted): (&'static str, f64)| {
            let sent = self.sent.values().flatten();
            let sent = sent.filter(|one| one.0 == cargo).map(|one| one.1);
            (cargo, wanted - brought(session, cargo) - sent.sum::<f64>())
        };
        WANTED.into_iter().map(lack).collect()
    }

    fn send(&mut self, session: &mut Session, train: usize) {
        let lacks = self.lacks(session);
        let mut best: Option<Errand> = None;
        for station in session.built_stations() {
            let mut takes: Vec<(String, f64)> = Vec::new();
            let (mut room, mut counts) = (8.0, 0.0);
            let stock = stock(session, station.id);
            // The first three of the list board before the others.
            for (cargo, _) in WANTED {
                let lack = lacks[cargo];
                let there = stock.get(cargo).copied().unwrap_or(0.0);
                let loads = there.min(room);
                if lack > 0.0 && loads > 0.0 {
                    room -= loads;
                    counts += loads.min(lack);
                    takes.push((cargo.to_string(), loads));
                }
            }
            if self.ports.contains(&station.id) || takes.is_empty() {
                continue;
            }
            let ways = self
                .ports
                .iter()
                .filter_map(|port| Some((*port, way(session, train, [station.id, *port])?)));
            let Some((port, way)) = ways.min_by(|a, b| a.1.total_cmp(&b.1)) else {
                continue;
            };
            // To load and unload takes as long as this way.
            let worth = counts / (way + 4_500.0);
            if best.as_ref().is_none_or(|one| worth > one.worth) {
                best = Some(Errand {
                    worth,
                    station: station.id,
                    port,
                    takes,
                });
            }
        }
        let Some(Errand {
            station,
            port,
            takes,
            ..
        }) = best
        else {
            return;
        };
        let names = takes.iter().map(|one| one.0.clone()).collect();
        let orders = [
            SessionOrder::AssignSchedule {
                train,
                stops: vec![station, port],
                dwell_ticks: 1,
            },
            SessionOrder::ChooseCargo {
                train,
                station: Some(station),
                cargo: CargoChoice::Named(names),
            },
            SessionOrder::TakeCars {
                train,
                station: Some(station),
                cars: 8,
            },
        ];
        for order in orders {
            session.apply(order).expect("an order");
        }
        self.sent.insert(train, takes);
    }
}

fn play(session: &mut Session, answers: &[(usize, usize)]) {
    let ports = session.built_stations().iter();
    let ports = ports.filter(|one| PORTS.contains(&one.label.as_str()));
    let mut player = Player {
        ports: ports.map(|one| one.id).collect(),
        ..Player::default()
    };
    while session.outcome() == Outcome::Pending && !session.finished() {
        if let Some(event) = session.asked().map(|asked| asked.event.id) {
            let answer = answers.iter().find(|one| one.0 == event);
            let answer = answer.map_or(1, |one| one.1);
            let order = SessionOrder::AnswerChoice { event, answer };
            session.apply(order).expect("an answer");
            continue;
        }
        player.plan(session);
        session.step();
    }
}

/// The map's questions: the electric locomotive, then the one near Pittsburgh, and at last a
/// third one. Its storms slow the trains like any other's.
#[test]
fn gold_is_won_by_orders_alone() {
    for seed in 1..=3 {
        let Some(mut session) = new_game(seed) else {
            return;
        };
        let begun = session.clone();
        let stands = |session: &Session| {
            let pieces = session.track_count(None).pieces;
            (session.built_stations().len(), pieces)
        };
        let stood = stands(&session);
        play(&mut session, &[(2, 2), (10, 2), (11, 1)]);
        let Outcome::Medal { medal, date } = session.outcome() else {
            panic!("{:?} on {:?}", session.outcome(), session.date());
        };
        // It is given in the sixth of the eight years.
        assert_eq!((medal, date.year), (Medal::Gold, 1946), "{date:?}");
        // Nothing was built or bought for it.
        assert_eq!(stands(&session), stood);
        assert_eq!(session.trains().len(), 3);
        let again = Session::replay(begun, session.orders(), session.tick()).expect("again");
        assert_eq!(again.state_digest(), session.state_digest());
    }
}

/// The first trip as it was given in the original (1.05): the train that stands at Richmond
/// is sent to Petersburg for its ammunition and on to Norfolk.
/// There it loaded from 7:25 to 8:01 and came in at 10:06, 2.7 hours after it began to load, and
/// the map's page counted four loads. An hour of that clock is a month of the map's eight years.
/// The way to Petersburg before that took 1.4.
#[test]
fn the_first_trip_takes_as_long_as_in_the_original() {
    let Some(mut session) = new_game(1) else {
        return;
    };
    let id = |name: &str| {
        let mut stations = session.built_stations().iter();
        stations.find(|one| one.label == name).expect(name).id
    };
    let [from, port] = ["Petersburg", "Norfolk"].map(id);
    for order in [
        SessionOrder::AnswerChoice {
            event: 2,
            answer: 1,
        },
        SessionOrder::AssignSchedule {
            train: 1,
            stops: vec![from, port],
            dwell_ticks: 1,
        },
    ] {
        session.apply(order).expect("an order");
    }
    let mut left = None;
    while brought(&session, "Ammunition") == 0.0 {
        assert!(session.month() < 12, "it never came");
        session.step();
        let train = session.trains()[0];
        let leaves = train.loaded == 4 && train.trip.is_some_and(|trip| !trip.dwelling());
        left = left.or(leaves.then(|| session.tick()));
    }
    assert_eq!(brought(&session, "Ammunition"), 4.0);
    // Eight and ten past ten o'clock there, two and a little more than four hours after six.
    let months = |tick: u64| tick as f64 / 30.0;
    let (left, came) = (months(left.expect("it left")), months(session.tick()));
    assert!((1.8..=2.2).contains(&left), "{left}");
    assert!((3.8..=4.3).contains(&came), "{came}");
    // Nothing goes back with it, though what it brought lies there: the map has the ports so.
    session.step_ticks(60);
    assert_eq!(session.trains()[0].loaded, 0);
    assert_eq!(stock(&session, port)["Ammunition"], 4.0);
}
