//! A map on which all track of a company joins its own but for the first
//! (`docs/evidence/build-bars-v1.md`).

mod old_line;
mod ore;

use engine::session::{
    build_bars_version, BuyRefusal, DoubleRefusal, Priority, Refusal, ReplaceRefusal,
    RetireRefusal, Session, SessionOrder, TakeDown,
};
use engine::track::{
    station_track, BuildTrackPath, Refusal as TrackRefusal, StationRefusal, WorldPoint,
};
use old_line::*;
use ore::*;
use rt3_kit::trade::BuildBars;

const APART: BuildBars = BuildBars {
    apart: true,
    track: false,
    stations: false,
    trains: false,
    replacing: false,
    retiring: false,
};

fn beside(at: WorldPoint) -> SessionOrder {
    SessionOrder::BuildTracksideStation {
        at,
        heading: 0.0,
        size: Default::default(),
    }
}

fn joined() -> Session {
    plain().with_build_bars(APART).expect("before any order")
}

fn refuses(session: &mut Session, order: SessionOrder) -> Refusal {
    let before = session.state_digest();
    let refusal = session.apply(order).expect_err("refused");
    assert_eq!(session.state_digest(), before, "untouched");
    refusal
}

#[test]
fn a_second_station_off_the_track_is_refused_where_the_map_wants_all_track_to_join() {
    let mut free = plain();
    order(&mut free, beside(MINE_AT));
    order(&mut free, beside(TOWN_AT));

    let mut session = joined();
    assert!(session.check_trackside_station(TOWN_AT, 0.0).is_ok());
    order(&mut session, beside(MINE_AT));
    let must = Refusal::Station(StationRefusal::MustJoin);
    assert_eq!(refuses(&mut session, beside(TOWN_AT)), must);
    let older = SessionOrder::BuildStation {
        at: TOWN_AT,
        heading: 0.0,
    };
    assert_eq!(refuses(&mut session, older), must);
}

#[test]
fn track_leads_there_and_the_station_stands_on_it() {
    let mut session = joined();
    order(&mut session, beside(MINE_AT));
    let [.., east] = station_track(MINE_AT, 0.0);
    let far = [TOWN_AT[0] + 400.0, east[1]];
    // Off its own track it lays none.
    let apart = BuildTrackPath {
        points: vec![[east[0] + 300.0, east[1]], far],
        joins: [None, None],
    };
    let refusal = refuses(&mut session, SessionOrder::BuildTrackPath(apart));
    assert_eq!(refusal, Refusal::Track(TrackRefusal::Unconnected));
    let way = session.line_ends(session.built_stations()[0].id);
    let (from, join, _) = *way
        .iter()
        .find(|(at, ..)| at[0] > MINE_AT[0])
        .expect("a way out to the east");
    let path = BuildTrackPath {
        points: vec![from, far],
        joins: [Some(join), None],
    };
    order(&mut session, SessionOrder::BuildTrackPath(path));
    let last = session.network().paths().len() - 1;
    let on = SessionOrder::BuildStationOnTrack {
        path: last,
        at: [TOWN_AT[0], east[1]],
        flipped: false,
        size: Default::default(),
    };
    order(&mut session, on);
    assert_eq!(session.built_stations().len(), 2);
    let again = Session::replay(joined(), session.orders(), session.tick()).expect("replays");
    assert_eq!(again.state_digest(), session.state_digest());
}

#[test]
fn a_company_without_any_track_left_begins_anywhere_again() {
    let mut session = joined();
    order(&mut session, beside(MINE_AT));
    let station = session.built_stations()[0].id;
    order(&mut session, TakeDown::Station(station).order());
    order(&mut session, beside(TOWN_AT));
    order(&mut session, SessionOrder::RemoveLastBuild);
    order(&mut session, beside(MINE_AT));
}

#[test]
fn a_railway_that_stood_as_the_game_began_binds_from_the_first_day() {
    let away: WorldPoint = [2_000.0, 900.0];
    let session = boot_with(48.0).with_railways(railways(old_line()));
    let session = session.expect("it stands");
    assert!(session.check_trackside_station(away, 0.0).is_ok());
    let bound = session.with_build_bars(APART).expect("before any order");
    let refusal = bound.check_trackside_station(away, 0.0).expect_err("bound");
    assert_eq!(refusal, StationRefusal::MustJoin);
}

/// Its own version, and no other game's.
#[test]
fn a_map_can_bar_other_locomotives_and_the_retiring_of_trains() {
    let game = |bars: BuildBars| {
        let railway = boot_with(48.0).with_railways(railways(old_line()));
        let session = railway.and_then(|session| session.with_build_bars(bars));
        session.expect("before any order")
    };
    let trains = BuildBars {
        trains: true,
        ..BuildBars::default()
    };
    let both = BuildBars {
        replacing: true,
        retiring: true,
        ..trains
    };
    assert_eq!([trains, both].map(build_bars_version), [1, 2]);
    assert_ne!(game(trains).state_digest(), game(both).state_digest());
    let replace = |session: &Session| {
        let train = session.trains()[0];
        SessionOrder::ReplaceLocomotive {
            train: train.id,
            locomotive: train.consist.locomotive.clone(),
        }
    };
    let mut session = game(both);
    let another = replace(&session);
    let refusal = refuses(&mut session, another);
    assert_eq!(refusal, Refusal::Replace(ReplaceRefusal::Barred));
    let train = session.trains()[0].id;
    let retire = SessionOrder::RetireTrain { train };
    let refusal = refuses(&mut session, retire.clone());
    assert_eq!(refusal, Refusal::Retire(RetireRefusal::Barred));
    // Its priority and its name are the player's all the same.
    let priority = Priority::High;
    order(&mut session, SessionOrder::SetPriority { train, priority });
    let name = "Old Faithful".to_string();
    order(&mut session, SessionOrder::NameTrain { train, name });
    let mut session = game(trains);
    let other = replace(&session);
    let other = session.apply(other);
    assert_ne!(other, Err(Refusal::Replace(ReplaceRefusal::Barred)));
    order(&mut session, retire);
}

#[test]
fn a_map_can_bar_track_stations_and_trains() {
    let barred = |track, stations, trains| {
        let bars = BuildBars {
            apart: false,
            track,
            stations,
            trains,
            replacing: false,
            retiring: false,
        };
        let railway = boot_with(48.0).with_railways(railways(old_line()));
        let session = railway.and_then(|session| session.with_build_bars(bars));
        session.expect("before any order")
    };
    let buy = SessionOrder::BuyTrain {
        locomotive: "Quick".to_string(),
        cars: vec!["Boxcar".to_string()],
    };
    let mut session = barred(true, true, true);
    let away = BuildTrackPath {
        points: vec![[1_240.0, 1_200.0], [1_240.0, 1_500.0]],
        joins: [None, None],
    };
    let track = refuses(&mut session, SessionOrder::BuildTrackPath(away));
    assert_eq!(track, Refusal::Track(TrackRefusal::Barred));
    let double = SessionOrder::DoubleTrack {
        stretches: Vec::new(),
    };
    let double = refuses(&mut session, double);
    assert_eq!(double, Refusal::Double(DoubleRefusal::Barred));
    let station = refuses(&mut session, beside([2_000.0, 900.0]));
    assert_eq!(station, Refusal::Station(StationRefusal::Barred));
    let train = refuses(&mut session, buy.clone());
    assert_eq!(train, Refusal::Buy(BuyRefusal::Barred));

    let mut session = barred(false, false, false);
    order(&mut session, beside([2_000.0, 900.0]));
    order(&mut session, buy);
}
