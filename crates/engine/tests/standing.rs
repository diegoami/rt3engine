//! The railway a game starts with (#420), made up over the mine and the town of the other
//! train tests: it stands, earns, is counted, built on and never undone; another's is in
//! the way.

mod old_line;
mod ore;

use std::collections::BTreeMap;

use engine::market::{Market, Model};
use engine::session::{
    BuyRefusal, DispatchRefusal, Refusal, ReplaceRefusal, Session, SessionOrder, UndoRefusal,
};
use engine::standing::{Goods, Layout, LeftOut, Memory, Piece, Railway, Railways, Train};
use engine::territory::{Territories, Territory};
use engine::track::{
    BuildTrackPath, Join, OpenWater, Refusal as TrackRefusal, StationRefusal, Stretch, WorldPoint,
};
use old_line::*;
use ore::*;
use rt3_kit::trees::Trees;
use rt3_kit::typed::Power;

#[test]
fn it_stands_where_the_map_has_it_and_hangs_together() {
    let session = standing();
    let own = old_line();
    let network = session.network();
    for (path, line) in own.lines.iter().enumerate() {
        assert_eq!(network.paths()[path], line.points(), "to the bit");
        assert_eq!(network.standing_pieces(path).unwrap(), line.pieces());
    }
    assert_eq!(session.chains().len(), 1);
    let free = network.all_free_ends();
    assert_eq!(free, [[WEST, Z], EAST_END, [1_240.0, Z + 400.0]]);
    // The two stations and not the tower; a larger one reaches further.
    let stations = session.built_stations();
    let found: Vec<(&str, usize)> = (stations.iter())
        .map(|one| (one.label.as_str(), one.size))
        .collect();
    assert_eq!(found, [("Pit", 1), ("Market", 2)]);
    assert_eq!(stations[0].serves, ["Pit"]);
    assert_eq!(session.station_places().len(), 2);
    assert_eq!(session.cities_connected(), 2, "from the first day");
    assert!(session.stood(EAST) && !session.stood(EAST + 1));
    assert!(session.not_taken_over().is_empty());
}

#[test]
fn it_is_counted_as_the_original_counts_it() {
    let of = |x: f64| {
        let layout = match along(x) {
            10..=13 => Layout::Double,
            9 | 14 => Layout::Transition,
            _ => Layout::Single,
        };
        Piece::of(carrier(x), layout, x < 1_000.0)
    };
    let mut own = old_line();
    own.lines[0] = line(of, Z);
    let whole = own.count();
    assert_eq!((whole.pieces, whole.double, whole.transition), (65, 4, 2));
    assert_eq!((whole.electric, whole.bridge, whole.tunnel), (10, 2, 3));
    // Two pieces to a mile, a double one twice.
    assert_eq!(whole.miles(), 34);
    // Two lands with their border at x = 1,840.
    let land = |id, name: &str| Territory {
        id,
        name: name.to_string(),
        restricted: false,
        price: 0,
        drawn_as: id,
    };
    let cells = (0..ROWS * COLS).map(|cell| if cell % COLS < 20 { 1 } else { 2 });
    let map = Territories::new(
        vec![land(1, "West"), land(2, "East")],
        cells.collect(),
        COLS,
    );
    let mut session = boot()
        .with_territories(map.expect("two lands"))
        .and_then(|session| session.with_railways(railways(own)))
        .expect("it stands");
    assert_eq!(session.track_pieces(None), 69);
    let parts = [1, 2].map(|id| session.standing_count(Some(id)));
    assert_eq!(parts[0].pieces + parts[1].pieces, 65);
    assert_eq!(
        (parts[0].pieces, parts[0].bridge, parts[1].tunnel),
        (41, 2, 3)
    );
    assert_eq!(session.territories_connected(), Some(2));
    // What is built is added to it.
    order(&mut session, SessionOrder::BuildTrackPath(onward()));
    assert_eq!(session.track_pieces(None), 69 + 13);
}

#[test]
fn its_trains_go_on_from_where_they_were_and_earn() {
    let mut own = old_line();
    own.trains.push(train_to_town(Some([1_700.0, Z + 5.0])));
    // One without stops, and one whose stops nothing joins.
    own.trains.push(Train {
        stops: Vec::new(),
        cargo: Vec::new(),
        next: None,
        ..train_to_town(None)
    });
    let mut session = boot().with_railways(railways(own)).expect("it stands");
    let trains = session.trains();
    let ids: Vec<usize> = trains.iter().map(|train| train.id).collect();
    assert_eq!(ids, [1, 2, 3]);
    let head = |session: &Session, index: usize| {
        let trip = session.trains()[index].trip.expect("a trip").clone();
        trip.movement.distance
    };
    assert_eq!(head(&session, 0), 0.0, "at its first stop");
    assert_eq!(head(&session, 1), 700.0, "on its way from the pit");
    assert!(trains[2].route.is_none());
    let left = BTreeMap::from([(LeftOut::TrainWithoutStops, 1)]);
    assert_eq!(session.not_taken_over(), left);
    session.step_ticks(20 * TPM);
    assert!(session.player().revenue > 0.0);
    let brought = session
        .trains()
        .iter()
        .filter(|one| one.last.is_some())
        .count();
    assert_eq!(brought, 2);
    // It is sent elsewhere, and given up like any other.
    order(
        &mut session,
        SessionOrder::AssignSchedule {
            train: 3,
            stops: vec![EAST, MINE],
            dwell_ticks: 5,
        },
    );
    let before = session.assets();
    assert_eq!(before.trains, 90_000.0);
    order(&mut session, SessionOrder::RetireTrain { train: 1 });
    assert_eq!(session.assets().trains, 60_000.0);
    assert_eq!(session.assets().cash, before.cash);
}

/// The old line with one train that holds a car of ore worth $10,000, of which it has lost a
/// tenth, by the rules of a version.
fn loaded(train: Train, version: u32) -> Session {
    let mut own = old_line();
    own.trains = vec![Train {
        goods: vec![Goods {
            cargo: "Ore".to_string(),
            loads: 1.0,
            value: 10_000.0,
            kept: 0.9,
            cost: 0.0,
        }],
        ..train
    }];
    boot_of(version)
        .with_railways(railways(own))
        .expect("it stands")
}

/// Steps until the company is paid; how far the train had come, and the dollars.
fn first_pay(session: &mut Session) -> (usize, f64) {
    for _ in 0..TPM * 12 {
        session.step();
        if session.player().revenue > 0.0 {
            let trip = session.trains()[0].trip.expect("a trip").clone();
            let last = trip.stops.last().expect("a stop").station.clone();
            let west = usize::from(last == "Market");
            return (west, session.player().revenue);
        }
    }
    panic!("no pay in a year");
}

/// A train that was on its way when the game was saved (`trains` 7) goes on at its speed, and
/// its goods pay what was settled as they were loaded, less what they lost and lose.
#[test]
fn a_train_on_its_way_brings_what_it_had() {
    let moving = Train {
        speed: 15.0,
        run: 17.5,
        ..train_to_town(Some([1_700.0, Z]))
    };
    let mut session = loaded(moving.clone(), 7);
    assert_eq!(session.aboard()[0].loads, 1.0);
    let trip = session.trains()[0].trip.expect("a trip").clone();
    assert!(trip.movement.speed > 0.0);
    assert_eq!(trip.movement.distance, 700.0);
    // Nothing is in its way, and before the clock runs nobody has looked: it does not wait.
    assert!(!session.trains()[0].waiting);
    let (at, paid) = first_pay(&mut session);
    assert_eq!(at, 1);
    assert!(paid > 8_900.0 && paid <= 9_000.0, "{paid}");
    // Before, they were gone, and it set off again from a stand.
    let before = loaded(moving, 6);
    assert!(before.aboard().is_empty());
    let trip = before.trains()[0].trip.expect("a trip").clone();
    assert_eq!(trip.movement.speed, 0.0);
}

/// The original's train is bound for the stop it stands at until it leaves. What it holds
/// there is loaded for the next: it is not paid where it stands.
#[test]
fn a_loaded_train_at_a_stop_takes_its_goods_to_the_next() {
    let stands = train_to_town(Some([2_380.0, Z]));
    let mut session = loaded(stands.clone(), 7);
    let trip = session.trains()[0].trip.expect("a trip").clone();
    assert!(trip.dwelling());
    assert_eq!(trip.stops.last().expect("a stop").station, "Market");
    assert!(session.aboard().iter().any(|line| line.cargo == "Ore"));
    let (at, paid) = first_pay(&mut session);
    assert_eq!(at, 0, "paid at the pit");
    assert!(paid > 8_800.0 && paid <= 9_000.0, "{paid}");
    // Before, it came to the stop it stood at once more.
    let trip = loaded(stands, 6).trains()[0].trip.expect("a trip").clone();
    assert!(!trip.dwelling() && trip.movement.distance < 1_400.0);
}

/// What a station remembers of a cargo is taken over too, or its price does not rise to where
/// goods come to it.
#[test]
fn a_train_goes_on_waiting_for_the_cars_it_was_told_to_have() {
    let told = |version: u32| {
        let mut train = train_to_town(None);
        train.least = vec![2, 9];
        loaded(train, version)
    };
    let session = told(9);
    let least = session.trains()[0].least.expect("it can be told").clone();
    let stops: Vec<usize> = session.built_stations().iter().map(|one| one.id).collect();
    // No more than its cars.
    let whole = BTreeMap::from([(stops[0], 2), (stops[1], 4)]);
    assert_eq!((least.all, least.at), (0, whole));
    assert!(session.state_line().contains(" least 0 at "));
    // A game that was begun before leaves it out, and is what it was.
    let before = told(8);
    assert!(before.trains()[0].least.is_none());
    let same = loaded(train_to_town(None), 8);
    assert_eq!(before.state_line(), same.state_line());
}

#[test]
fn a_station_remembers_what_its_trains_asked_for() {
    let drawn = |version| {
        let mut own = old_line();
        own.memories = vec![Memory {
            station: 0,
            cargo: "Ore".to_string(),
            draw: 2.0,
            fetch: 50_000.0,
            asked: 10_000,
            sent: Some((2, 10_000)),
        }];
        let mut session = boot_of(version)
            .with_railways(railways(own))
            .expect("it stands");
        session.step();
        let drawn = session.freight().expect("freight").drawn(MINE, ORE);
        drawn
    };
    let (draw, fetch) = drawn(7).expect("the mine's station");
    assert!(draw >= 2.0 && fetch > 0.0, "{draw} at {fetch}");
    let (before, _) = drawn(6).expect("the mine's station");
    assert!((draw - before - 2.0).abs() < 1e-3, "{draw} and {before}");
}

#[test]
fn a_train_without_a_way_waits_and_is_counted() {
    let mut own = old_line();
    // The town's station on a line by itself.
    let of = |x: f64| Piece::of(carrier(x), Layout::Single, false);
    own.lines.push(line(of, Z + 700.0));
    own.buildings[2].on = Some((2, [2_400.0, Z + 700.0]));
    let session = boot().with_railways(railways(own)).expect("it stands");
    assert!(session.trains()[0].route.is_none());
    let left = BTreeMap::from([(LeftOut::TrainWithoutWay, 1)]);
    assert_eq!(session.not_taken_over(), left);
}

#[test]
fn an_undo_never_reaches_it() {
    let mut session = standing();
    let before = session.network().clone();
    let undo = SessionOrder::RemoveLastBuild;
    let nothing = Err(Refusal::Undo(UndoRefusal::NothingToRemove));
    assert_eq!(session.apply(undo.clone()), nothing);
    let cash = session.player().cash;
    order(&mut session, SessionOrder::BuildTrackPath(onward()));
    // A station on the old line, which gives it no point it did not have.
    let on_track = SessionOrder::BuildStationOnTrack {
        path: 0,
        at: [1_310.0, Z],
        flipped: false,
        size: Default::default(),
    };
    order(&mut session, on_track);
    assert_eq!(session.network().paths()[0].len(), PIECES + 2);
    // What lay there is known on either side of the new point.
    let pieces = session.network().standing_pieces(0).unwrap();
    assert_eq!(pieces.len(), PIECES + 1);
    order(&mut session, undo.clone());
    order(&mut session, undo.clone());
    assert_eq!(*session.network(), before);
    assert_eq!(session.player().cash, cash);
    assert_eq!(session.apply(undo), nothing);
    assert_eq!(session.built_stations().len(), 2);
}

#[test]
fn track_joins_it_on_the_ground_alone() {
    let session = standing();
    let branch = |x: f64| {
        SessionOrder::BuildTrackPath(BuildTrackPath {
            points: vec![
                [x, Z],
                [x + 150.0, Z - 40.0],
                [x + 250.0, Z - 140.0],
                [x + 280.0, Z - 340.0],
            ],
            joins: [Some(Join::Branch { path: 0 }), None],
        })
    };
    let mut open = session.clone();
    order(&mut open, branch(1_120.0));
    assert_eq!(open.chains().len(), 1);
    for (x, what) in [
        (1_440.0, "a ramp"),
        (1_520.0, "the bridge"),
        (2_060.0, "the tunnel"),
    ] {
        let refused = session.clone().apply(branch(x));
        let named = matches!(
            refused,
            Err(Refusal::Track(TrackRefusal::JunctionUnsupported { .. }))
        );
        assert!(named, "{what}: {refused:?}");
    }
    // A station: beside the ground, not on what is raised. The place it is offered is on
    // the ground too.
    let on = |x: f64| session.check_station_on_track(0, [x, Z], false).err();
    assert_eq!(on(1_240.0 + 200.0), Some(StationRefusal::TrackRaised));
    assert_eq!(on(2_060.0), Some(StationRefusal::TrackRaised));
    assert_eq!(on(1_320.0), None);
    let spot = session
        .network()
        .spot_near([1_500.0, Z + 10.0])
        .expect("a place");
    assert!(spot.at[0] <= 1_400.0 || spot.at[0] >= 1_640.0, "{spot:?}");
    // One with its own track may stand over the tunnel, and not over the line.
    let over = |x: f64| session.check_trackside_station([x, Z - 20.0], 0.0).err();
    assert_eq!(
        over(1_800.0),
        Some(StationRefusal::OverlapsTrack { path: 0 })
    );
    let across = session.check_trackside_station([2_060.0, Z - 20.0], std::f64::consts::FRAC_PI_2);
    assert_eq!(across, Ok(()));
}

#[test]
fn it_is_worth_and_costs_what_the_books_say() {
    let session = standing();
    let assets = session.assets();
    assert_eq!(
        (assets.track, assets.stations, assets.trains),
        (400_000.0, 180_000.0, 30_000.0)
    );
    assert_eq!(assets.book_value(), 1_000_000.0 + 610_000.0);
    assert_eq!(session.yearly_upkeep(), 580_000.0 * 0.05 + 6_000.0);
}

/// Locomotives on sale: one for coal and one for a wire.
fn market() -> Market {
    let model = |name: &str, power| Model {
        name: name.to_string(),
        title: name.to_string(),
        id: name.to_string(),
        years: [1_800, 1_990],
        power,
        top_speed: 40.0,
        price: 30_000.0,
        upkeep: 6_000.0,
        allowed: true,
        in_region: true,
    };
    Market {
        models: vec![
            model("Quick", Power::Steam),
            model("Spark", Power::Electric),
        ],
        any_time: false,
        trees: Trees {
            counts: vec![0; ROWS * COLS],
            cols: COLS,
        },
    }
}

#[test]
fn an_electric_locomotive_needs_a_wire_all_the_way() {
    let wired = |to: f64| {
        let of = move |x: f64| Piece::of(carrier(x), Layout::Single, x < to);
        let mut own = old_line();
        own.lines[0] = line(of, Z);
        boot()
            .with_market(market())
            .and_then(|session| session.with_railways(railways(own)))
            .expect("it stands")
    };
    let spark = SessionOrder::BuyTrain {
        locomotive: "Spark".to_string(),
        cars: vec!["Boxcar".to_string()],
    };
    let send = SessionOrder::AssignSchedule {
        train: 2,
        stops: vec![MINE, EAST],
        dwell_ticks: 5,
    };
    let mut none = wired(0.0);
    assert_eq!(none.on_sale().unwrap().len(), 1);
    let refused = Err(Refusal::Buy(BuyRefusal::NoElectricTrack));
    assert_eq!(none.apply(spark.clone()), refused);
    let mut part = wired(2_200.0);
    assert_eq!(part.on_sale().unwrap().len(), 2);
    order(&mut part, spark.clone());
    assert!(!part.is_wired([MINE, EAST]));
    let refused = Err(Refusal::Dispatch(DispatchRefusal::NoElectricTrack));
    assert_eq!(part.apply(send.clone()), refused);
    // Nor does a train get one in place of its own.
    let replace = SessionOrder::ReplaceLocomotive {
        train: 1,
        locomotive: "Spark".to_string(),
    };
    let refused = Err(Refusal::Replace(ReplaceRefusal::NoElectricTrack));
    assert_eq!(part.apply(replace.clone()), refused);
    let mut whole = wired(1e6);
    assert!(whole.is_wired([MINE, EAST]));
    order(&mut whole.clone(), replace);
    order(&mut whole, spark);
    order(&mut whole, send);
    // Track the player lays has none.
    order(&mut whole, SessionOrder::BuildTrackPath(onward()));
    let at = [EAST_END[0] + 200.0, Z];
    let flipped = true;
    let path = 2;
    order(
        &mut whole,
        SessionOrder::BuildStationOnTrack {
            path,
            at,
            flipped,
            size: Default::default(),
        },
    );
    let beyond = SessionOrder::AssignSchedule {
        train: 2,
        stops: vec![MINE, EAST + 1],
        dwell_ticks: 5,
    };
    let refused = Err(Refusal::Dispatch(DispatchRefusal::NoElectricTrack));
    assert_eq!(whole.apply(beyond), refused);
}

/// The same with the wire that the company hangs itself.
#[test]
fn a_wire_that_is_hung_later_takes_an_electric_train() {
    let water = OpenWater::new(vec![false; ROWS * COLS], COLS).expect("dry");
    let boot = boot_in(1910)
        .with_bridges(water)
        .and_then(|session| session.with_market(market()))
        .and_then(|session| session.with_railways(railways(old_line())))
        .expect("it stands");
    let spark = SessionOrder::BuyTrain {
        locomotive: "Spark".to_string(),
        cars: vec!["Boxcar".to_string()],
    };
    let send = SessionOrder::AssignSchedule {
        train: 2,
        stops: vec![MINE, EAST],
        dwell_ticks: 5,
    };
    let mut session = boot.clone();
    let refused = Err(Refusal::Buy(BuyRefusal::NoElectricTrack));
    assert_eq!(session.apply(spark.clone()), refused);
    // All of the line but its last piece before the market: it can be bought, and not sent.
    let part = vec![Stretch {
        path: 0,
        from: 0,
        to: along(2_400.0) - 2,
    }];
    order(&mut session, SessionOrder::Electrify { stretches: part });
    order(&mut session, spark);
    let refused = Err(Refusal::Dispatch(DispatchRefusal::NoElectricTrack));
    assert_eq!(session.apply(send.clone()), refused);
    assert!(!session.is_wired([MINE, EAST]));
    let stretches = session.all_track();
    order(&mut session, SessionOrder::Electrify { stretches });
    assert!(session.is_wired([MINE, EAST]));
    order(&mut session, send);
    session.step_ticks(TPM * 6);
    let on_its_way = |session: &Session| {
        let trains = session.trains();
        let own = trains.iter().find(|train| train.id == 2).expect("it");
        own.route.is_some()
    };
    assert!(on_its_way(&session));
    // An undo does not take the wire from over it, and it goes where it is sent elsewhere.
    let refused = Err(Refusal::Undo(UndoRefusal::TrainOnTrack { train: 2 }));
    assert_eq!(session.apply(SessionOrder::RemoveLastBuild), refused);
    let mut steam = session.clone();
    order(&mut steam, SessionOrder::RetireTrain { train: 2 });
    order(&mut steam, SessionOrder::RemoveLastBuild);
    assert!(!steam.is_wired([MINE, EAST]));
    let again = Session::replay(boot, session.orders(), session.tick()).expect("it replays");
    assert_eq!(again.state_digest(), session.state_digest());
}

#[test]
fn on_double_track_each_way_has_its_own_rails() {
    let waits = |layout: Layout| {
        let of = move |x: f64| Piece::of(carrier(x), layout, false);
        let mut own = old_line();
        own.lines[0] = line(of, Z);
        // One goes east as another comes west.
        own.trains = vec![
            train_to_town(Some([1_400.0, Z])),
            Train {
                next: Some(0),
                ..train_to_town(Some([2_000.0, Z]))
            },
        ];
        let mut session = boot().with_railways(railways(own)).expect("it stands");
        let mut waits = 0;
        for _ in 0..200 {
            session.step();
            waits += session
                .trains()
                .iter()
                .filter(|train| train.waiting)
                .count();
        }
        waits
    };
    assert!(waits(Layout::Single) > 0);
    assert_eq!(waits(Layout::Double), 0);
}

#[test]
fn it_is_saved_replayed_and_begun_again() {
    let boot = standing();
    let mut session = boot.clone();
    session.step_ticks(50);
    order(&mut session, SessionOrder::BuildTrackPath(onward()));
    session.step_ticks(300);
    order(&mut session, SessionOrder::RetireTrain { train: 1 });
    session.step_ticks(40);
    let replayed = Session::replay(boot.clone(), session.orders(), session.tick());
    assert_eq!(
        replayed.expect("it replays").state_digest(),
        session.state_digest()
    );
    let mut again = session.clone();
    again.reset();
    assert_eq!(again.state_digest(), boot.state_digest());
    // Every part of it is in the digest, and a map without one has the old digest.
    let mut other = old_line();
    other.trains[0].oil = 0.5;
    let other = self::boot().with_railways(railways(other)).unwrap();
    assert_ne!(other.state_digest(), boot.state_digest());
    let none = self::boot().with_railways(Railways::default()).unwrap();
    assert_eq!(none.state_digest(), self::boot().state_digest());
}

/// Another company's line crosses the way north of the player's.
fn beside() -> Session {
    let of = |_: f64| Piece::plain();
    let others = Railway {
        company: 2,
        name: "Rival & Sons".to_string(),
        lines: vec![line(of, Z + 600.0)],
        ..Railway::default()
    };
    let railways = Railways {
        own: Some(old_line()),
        others: vec![others],
        ..Railways::default()
    };
    boot().with_railways(railways).expect("they stand")
}

#[test]
fn anothers_railway_is_in_the_way_and_does_nothing() {
    let session = beside();
    assert_eq!(
        session.network().paths().len(),
        2,
        "it is not the company's"
    );
    assert_eq!(session.track_pieces(None), 65);
    assert_eq!(session.railways().unwrap().pieces_of_others(), PIECES);
    let found = session
        .others_track([1_300.0, Z + 606.0], 10.0)
        .expect("it is there");
    assert_eq!(found.owner.name, "Rival & Sons");
    assert!(session.others_track([1_300.0, Z + 650.0], 10.0).is_none());

    let from = [1_240.0, Z + 400.0];
    let lay = |points: &[WorldPoint]| {
        let mut all = vec![from];
        all.extend(points);
        session
            .clone()
            .apply(SessionOrder::BuildTrackPath(BuildTrackPath {
                points: all,
                joins: [Some(Join::CommittedEnd { path: 1, end: 1 }), None],
            }))
    };
    // Across it, but not onto it nor along it.
    assert_eq!(lay(&[[1_240.0, Z + 800.0]]), Ok(()));
    let named = |refused: Result<(), Refusal>| match refused {
        Err(Refusal::Track(TrackRefusal::OthersTrack { owner, length })) => (owner, length),
        other => panic!("{other:?}"),
    };
    let rival = "Rival & Sons".to_string();
    assert_eq!(named(lay(&[[1_240.0, Z + 600.0]])), (rival.clone(), 0.0));
    let along = [
        [1_240.0, Z + 480.0],
        [1_290.0, Z + 560.0],
        [1_390.0, Z + 600.0],
        [1_690.0, Z + 600.0],
        [1_890.0, Z + 700.0],
    ];
    assert_eq!(named(lay(&along)), (rival.clone(), 300.0));
    let station = session.check_trackside_station([1_500.0, Z + 590.0], 0.0);
    assert_eq!(
        station,
        Err(StationRefusal::OverlapsOthersTrack { owner: rival })
    );
}
