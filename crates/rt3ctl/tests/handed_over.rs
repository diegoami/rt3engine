//! The bot goes on with a railway that a person began (#653), from a day in the middle of a
//! month: a station alone; two lines with trains, one without stops and one that was stopped;
//! and a company in debt whose line is half done.

use std::path::PathBuf;

use engine::money::Deal;
use engine::session::{Priority, Session, SessionOrder};
use engine::track::distance;
use rt3ctl::diary::{Diary, BOT_PLAYS, YOU_PLAY};
use rt3ctl::player;
use rt3ctl::session_cmd::new_map_session;

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping");
    }
    home
}

fn begun(home: &std::path::Path, map: &str) -> Session {
    let mut session = new_map_session(home, map, 1_200, 7, true).expect("a game");
    answer(&mut session);
    session
}

fn answer(session: &mut Session) {
    while let Some(event) = session.asked().map(|asked| asked.event.id) {
        let order = SessionOrder::AnswerChoice { event, answer: 1 };
        session.apply(order).expect("an answer");
    }
}

fn order(session: &mut Session, order: SessionOrder) {
    let text = order.canonical();
    let done = session.apply(order);
    done.unwrap_or_else(|no| panic!("{text}: {no:?}"));
}

/// A station near a place, by the first site of a search.
fn station(session: &mut Session, at: [f64; 2]) -> usize {
    let site = (0..600).find_map(|nth| {
        let (far, way) = (
            40.0 + f64::from(nth / 12) * 20.0,
            f64::from(nth % 12) * std::f64::consts::FRAC_PI_6,
        );
        let built = SessionOrder::BuildTracksideStation {
            at: [at[0] + far * way.cos(), at[1] + far * way.sin()],
            heading: way,
            size: Default::default(),
        };
        let mut tried = session.clone();
        tried.apply(built).ok().map(|()| tried)
    });
    *session = site.expect("a site");
    session.built_stations().last().expect("it was built").id
}

/// The towns in pairs, the nearest to each other first; no town twice.
fn pairs(session: &Session) -> Vec<[[f64; 2]; 2]> {
    let places = session.places();
    let mut all: Vec<[usize; 2]> = Vec::new();
    for a in 0..places.len() {
        all.extend((a + 1..places.len()).map(|b| [a, b]));
    }
    let far = |[a, b]: &[usize; 2]| distance(places[*a].at, places[*b].at);
    all.retain(|pair| far(pair) > 1_000.0);
    all.sort_by(|a, b| far(a).total_cmp(&far(b)));
    let mut used = Vec::new();
    let mut found = Vec::new();
    for [a, b] in all {
        if !used.contains(&a) && !used.contains(&b) {
            used.extend([a, b]);
            found.push([places[a].at, places[b].at]);
        }
    }
    found
}

fn line(session: &mut Session, ends: [[f64; 2]; 2]) -> [usize; 2] {
    let ids = ends.map(|at| station(session, at));
    let way = session.way_between(ids[0], ids[1], Default::default());
    order(session, SessionOrder::BuildTrackPath(way.expect("a way")));
    ids
}

fn train(session: &mut Session, stops: Option<[usize; 2]>) -> usize {
    let consist = player::first_train(session);
    let buy = SessionOrder::BuyTrain {
        locomotive: consist.locomotive,
        cars: consist.cars,
    };
    order(session, buy);
    let train = session.trains().iter().map(|one| one.id).max().unwrap();
    if let Some(stops) = stops {
        let sent = SessionOrder::AssignSchedule {
            train,
            stops: stops.to_vec(),
            dwell_ticks: 5,
        };
        order(session, sent);
    }
    train
}

/// The bot's play from there for so many months, which a replay comes to as well.
fn goes_on(home: &std::path::Path, map: &str, session: Session, months: usize) -> Session {
    assert_eq!(player::why_not(&session), None);
    let (before, month) = (session.orders().to_vec(), session.month());
    let mut turns = Vec::new();
    let mut told = |session: &Session, _: &Diary| {
        // Its months end with the game's.
        turns.push((session.month(), session.date()));
        turns.len() < months
    };
    let (played, diary) = player::bot(session, map, 7, &mut told).expect("it plays");
    assert_eq!(turns.len(), months);
    for (nth, (at, _)) in turns.iter().enumerate() {
        assert_eq!(*at, month + 1 + nth as u32);
    }
    assert!(!diary.is_empty());
    assert_eq!(played.orders()[..before.len()], before);
    assert!(played.orders().len() > before.len(), "it did something");
    let again = new_map_session(home, map, 1_200, 7, true).expect("the same game");
    let again = Session::replay(again, played.orders(), played.tick()).expect("it replays");
    assert_eq!(again.state_digest(), played.state_digest());
    played
}

#[test]
fn it_goes_on_from_a_station_alone() {
    let Some(home) = home() else { return };
    let map = "Ireland";
    let mut session = begun(&home, map);
    let [at, _] = pairs(&session)[0];
    let own = station(&mut session, at);
    session.step_ticks(13);
    answer(&mut session);
    let played = goes_on(&home, map, session, 18);
    assert!(played.built_stations().iter().any(|one| one.id == own));
    // As in a game of its own it buys industry before it lays a line here.
    assert!(played.player().revenue > 0.0);
    assert!(played.assets().industry > 500_000.0);
}

#[test]
fn it_takes_over_two_lines_and_sends_who_stands() {
    let Some(home) = home() else { return };
    let map = "Ireland";
    let mut session = begun(&home, map);
    let towns = pairs(&session);
    let first = line(&mut session, towns[0]);
    let runs = train(&mut session, Some(first));
    session.step_ticks(100);
    answer(&mut session);
    let second = line(&mut session, towns[1]);
    let stopped = train(&mut session, Some(second));
    let stop = SessionOrder::SetPriority {
        train: stopped,
        priority: Priority::Stopped,
    };
    order(&mut session, stop);
    let idle = train(&mut session, None);
    session.step_ticks(7);
    answer(&mut session);
    let known = session.orders().len();
    // On its first day already, before it has looked at anything else.
    let played = goes_on(&home, map, session, 1);
    let trains = played.trains();
    for id in [runs, stopped, idle] {
        let one = trains.iter().find(|one| one.id == id).expect("it is there");
        assert!(one.route.is_some() && !one.stopped, "train {id}");
    }
    assert!(played.orders().len() > known);
}

#[test]
fn it_goes_on_with_a_company_in_debt() {
    let Some(home) = home() else { return };
    let map = "Ireland";
    let mut session = begun(&home, map);
    while session.quote(Deal::IssueBond).is_ok() {
        order(&mut session, SessionOrder::Deal(Deal::IssueBond));
    }
    let debt = session.assets().bonds;
    assert!(debt >= 500_000.0, "{debt}");
    // It spends most of it: a line with a train, one that has none, and stations that nothing
    // joins.
    let town = |session: &Session, name: &str| {
        let mut places = session.places().iter();
        places.find(|place| place.name == name).expect("a town").at
    };
    let ends = ["Belfast", "Ballymena"].map(|name| town(&session, name));
    let stops = line(&mut session, ends);
    train(&mut session, Some(stops));
    let ends = ["Dublin", "Naas"].map(|name| town(&session, name));
    line(&mut session, ends);
    for name in ["Limavady", "Ennis"] {
        let at = town(&session, name);
        station(&mut session, at);
    }
    while session.player().cash > 250_000.0 {
        let works = session.industries().into_iter();
        let works = works.filter_map(|one| {
            let mut tried = session.clone();
            let bought = tried.apply(SessionOrder::BuyIndustry { works: one.works });
            bought.ok().map(|()| (tried.player().cash, one.works))
        });
        let dearest = works.filter(|(left, _)| *left > 100_000.0);
        let dearest = dearest.min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, works)) = dearest else { break };
        order(&mut session, SessionOrder::BuyIndustry { works });
    }
    session.step_ticks(41);
    answer(&mut session);
    let played = goes_on(&home, map, session, 24);
    // Whether it keeps the trains is its own affair; it lives, and makes no more debt.
    assert!(played.player().cash > 0.0, "{}", played.player().cash);
    assert_eq!(played.company_lost(), None);
    assert!(played.assets().bonds <= debt);
}

/// A line that a person laid and bought no train for gets one, where that should pay: between its
/// two stations, or from one of them to a station that the bot puts at an industry by that line
/// (since its version 14, from the meat packing plant near Dublin).
#[test]
fn a_line_that_waits_for_its_train_gets_one() {
    let Some(home) = home() else { return };
    // By Dublin the station serves no town, and the middle of Dublin lies in the water.
    for ends in [["Limerick", "Ennis"], ["Dublin", "Dundalk"]] {
        let map = "Ireland";
        let mut session = begun(&home, map);
        let ends = ends.map(|name| {
            let mut places = session.places().iter();
            places.find(|place| place.name == name).expect("a town").at
        });
        let own = line(&mut session, ends);
        session.step_ticks(41);
        answer(&mut session);
        let known = session.orders().len();
        let played = goes_on(&home, map, session, 12);
        // Until the bot lays track of its own there is none but this line to run on.
        let lays = |one: &engine::session::TimedOrder| {
            let order = &one.order;
            matches!(
                order,
                SessionOrder::BuildTrackPath(_) | SessionOrder::LayTrack { .. }
            )
        };
        let given = &played.orders()[known..];
        let laid = given.iter().position(lays).unwrap_or(given.len());
        let sent = |(nth, one): &(usize, &engine::session::TimedOrder)| {
            matches!(&one.order, SessionOrder::AssignSchedule { stops, .. }
            if stops.iter().all(|stop| own.contains(stop))
                || *nth < laid && stops.iter().any(|stop| own.contains(stop)))
        };
        let sent = given.iter().enumerate().filter(sent).count();
        assert!(sent > 0);
    }
}

#[test]
fn it_says_why_it_cannot() {
    let Some(home) = home() else { return };
    let reason = |map: &str, costs: bool| {
        let session = new_map_session(&home, map, 400, 7, costs).expect("a game");
        player::why_not(&session)
    };
    assert!(reason("Go West!", true).is_some());
    assert!(reason("War Effort", true).is_some());
    assert!(reason("Ireland", false).is_some());
    assert_eq!(reason("Ireland", true), None);
}

#[test]
fn the_diary_says_whose_game_it_was() {
    let Some(home) = home() else { return };
    let session = begun(&home, "Ireland");
    let mut own = Diary::default();
    assert!(own.is_of_the_bots_own());
    own.hand(&session, YOU_PLAY);
    assert!(own.is_of_the_bots_own(), "the bot's, taken over");
    let mut persons = Diary::default();
    persons.hand(&session, BOT_PLAYS);
    persons.hand(&session, YOU_PLAY);
    assert!(!persons.is_of_the_bots_own());
    let words: Vec<String> = persons.entries().into_iter().map(|one| one.words).collect();
    assert_eq!(words, ["The bot plays from here.", "You play from here."]);
}
