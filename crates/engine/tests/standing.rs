//! The railway a game starts with (#420), made up over the mine and the town of the other
//! train tests: it stands, earns, is counted, built on and never undone; another's is in
//! the way.

mod ore;

use std::collections::BTreeMap;

use engine::bridge::BridgeKind;
use engine::market::{Market, Model};
use engine::prices::{LocomotivePrice, Prices};
use engine::session::{
    BuyRefusal, DispatchRefusal, Refusal, Session, SessionOrder, UndoRefusal, BUILT_STATION_BASE,
};
use engine::standing::{
    Building, Cargo, Carrier, Layout, LeftOut, Line, Piece, Railway, Railways, Service, Train,
};
use engine::territory::{Territories, Territory};
use engine::track::{BuildTrackPath, Join, Refusal as TrackRefusal, StationRefusal, WorldPoint};
use ore::*;
use rt3_kit::trees::Trees;
use rt3_kit::typed::Power;

/// A piece of the line is so long, and there are so many from its west end at `WEST`.
const LONG: f64 = 40.0;
const WEST: f64 = 600.0;
const PIECES: usize = 55;
const Z: f64 = 1500.0;

fn along(x: f64) -> usize {
    ((x - WEST) / LONG).round() as usize
}

/// Ground, but for a steel bridge with its ramps and a tunnel.
fn carrier(x: f64) -> Carrier {
    match x {
        x if (1_400.0..1_480.0).contains(&x) => Carrier::Ramp,
        x if (1_480.0..1_560.0).contains(&x) => Carrier::Built(BridgeKind::Steel),
        x if (1_560.0..1_640.0).contains(&x) => Carrier::Ramp,
        x if (2_000.0..2_120.0).contains(&x) => Carrier::Built(BridgeKind::Tunnel),
        _ => Carrier::Ground,
    }
}

fn line(of: impl Fn(f64) -> Piece, z: f64) -> Line {
    let x = |index: usize| WEST + LONG * index as f64;
    let height = |x: f64| match carrier(x) {
        Carrier::Built(BridgeKind::Steel) => 54.5,
        _ => 14.5,
    };
    Line::new(
        (0..=PIECES).map(|index| [x(index), z]).collect(),
        (0..=PIECES).map(|index| height(x(index))).collect(),
        (0..PIECES).map(|index| of(x(index))).collect(),
        [None, None],
    )
    .expect("a line")
}

/// The line by the mine and the town, and one that branches off it to the north.
fn railway() -> Railway {
    let of = |x: f64| Piece::of(carrier(x), Layout::Single, false);
    let branch = Line::new(
        (0..=10)
            .map(|n| [1_240.0, Z + 40.0 * f64::from(n)])
            .collect(),
        vec![14.5; 11],
        vec![Piece::plain(); 10],
        [Some(0), None],
    )
    .expect("a branch");
    let building = |name: &str, service, x: f64, slot| Building {
        name: name.to_string(),
        service,
        slot,
        at: [x, Z - 50.0],
        heading: 0.0,
        on: Some((0, [x, Z])),
        built: 1_830,
    };
    Railway {
        company: 1,
        name: "Old Line".to_string(),
        wound_up: false,
        lines: vec![line(of, Z), branch],
        buildings: vec![
            building("Pit", Service::Station(1), 1_000.0, 1),
            building("Pit Tower", Service::Tower, 1_800.0, 2),
            building("Market", Service::Station(2), 2_400.0, 3),
        ],
        trains: vec![train_to_town(None)],
        track_value: 400_000.0,
        station_value: 180_000.0,
        works: Vec::new(),
    }
}

fn train_to_town(at: Option<WorldPoint>) -> Train {
    Train {
        locomotive: "Quick".to_string(),
        cars: 4,
        stops: vec![0, 2],
        next: Some(1),
        bought: 1_835,
        water: 0.5,
        sand: 0.75,
        oil: 0.25,
        at,
        cargo: vec![Cargo::Any; 2],
        paid: 30_000.0,
    }
}

fn railways(own: Railway) -> Railways {
    Railways {
        own: Some(own),
        ..Railways::default()
    }
}

fn boot() -> Session {
    let engine = |name: &str, price, upkeep| LocomotivePrice {
        name: name.to_string(),
        price,
        upkeep,
    };
    let prices = Prices {
        station: 50_000.0,
        track_per_unit: 10.0,
        fare_per_car_unit: 20.0,
        upkeep_per_year: 0.05,
        locomotives: vec![
            engine("Quick", 30_000.0, 6_000.0),
            engine("Spark", 50_000.0, 6_000.0),
        ],
    };
    plain()
        .with_prices(prices)
        .and_then(|session| session.with_freight(opening(48.0)))
        .and_then(|session| session.with_trains())
        .expect("a game with several trains")
}

fn standing() -> Session {
    boot()
        .with_railways(railways(railway()))
        .expect("it stands")
}

const EAST_END: WorldPoint = [WEST + LONG * PIECES as f64, Z];
const EAST: usize = BUILT_STATION_BASE + 1;

/// More track from the east end of the line.
fn onward() -> BuildTrackPath {
    let [x, z] = EAST_END;
    BuildTrackPath {
        points: vec![EAST_END, [x + 200.0, z], [x + 400.0, z + 60.0]],
        joins: [Some(Join::CommittedEnd { path: 0, end: 1 }), None],
    }
}

#[test]
fn it_stands_where_the_map_has_it_and_hangs_together() {
    let session = standing();
    let own = railway();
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
    let mut own = railway();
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
    let mut own = railway();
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

#[test]
fn a_train_without_a_way_waits_and_is_counted() {
    let mut own = railway();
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
        let mut own = railway();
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
    let mut whole = wired(1e6);
    assert!(whole.is_wired([MINE, EAST]));
    order(&mut whole, spark);
    order(&mut whole, send);
    // Track the player lays has none.
    order(&mut whole, SessionOrder::BuildTrackPath(onward()));
    let at = [EAST_END[0] + 200.0, Z];
    let flipped = true;
    let path = 2;
    order(
        &mut whole,
        SessionOrder::BuildStationOnTrack { path, at, flipped },
    );
    let beyond = SessionOrder::AssignSchedule {
        train: 2,
        stops: vec![MINE, EAST + 1],
        dwell_ticks: 5,
    };
    let refused = Err(Refusal::Dispatch(DispatchRefusal::NoElectricTrack));
    assert_eq!(whole.apply(beyond), refused);
}

#[test]
fn on_double_track_each_way_has_its_own_rails() {
    let waits = |layout: Layout| {
        let of = move |x: f64| Piece::of(carrier(x), layout, false);
        let mut own = railway();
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
    let mut other = railway();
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
        own: Some(railway()),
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
