//! A railway that stands as a game begins, made up over the mine and the town of
//! [`crate::ore`]: a line with a bridge and a tunnel, one that branches off it, two stations,
//! a tower and a train. No one file of tests uses all of it.
#![allow(dead_code)]

use engine::bridge::BridgeKind;
use engine::prices::{LocomotivePrice, Prices};
use engine::session::{Session, BUILT_STATION_BASE, TRAINS_VERSION};
use engine::standing::{
    Building, Cargo, Carrier, Layout, Line, Piece, Railway, Railways, Service, Train,
};
use engine::track::{BuildTrackPath, Join, WorldPoint};

use crate::ore::{opening, plain};

/// A piece of the line is so long, and there are so many from its west end at `WEST`.
pub const LONG: f64 = 40.0;
pub const WEST: f64 = 600.0;
pub const PIECES: usize = 55;
pub const Z: f64 = 1500.0;

pub fn along(x: f64) -> usize {
    ((x - WEST) / LONG).round() as usize
}

/// Ground, but for a steel bridge with its ramps and a tunnel.
pub fn carrier(x: f64) -> Carrier {
    match x {
        x if (1_400.0..1_480.0).contains(&x) => Carrier::Ramp,
        x if (1_480.0..1_560.0).contains(&x) => Carrier::Built(BridgeKind::Steel),
        x if (1_560.0..1_640.0).contains(&x) => Carrier::Ramp,
        x if (2_000.0..2_120.0).contains(&x) => Carrier::Built(BridgeKind::Tunnel),
        _ => Carrier::Ground,
    }
}

pub fn line(of: impl Fn(f64) -> Piece, z: f64) -> Line {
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
pub fn old_line() -> Railway {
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
        memories: Vec::new(),
        track_value: 400_000.0,
        station_value: 180_000.0,
        works: Vec::new(),
        building_paid: Vec::new(),
        building_moved: Vec::new(),
        record: 0.0,
    }
}

pub fn train_to_town(at: Option<WorldPoint>) -> Train {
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
        least: vec![0; 2],
        paid: 30_000.0,
        speed: 0.0,
        run: 0.0,
        extras: Vec::new(),
        along: Default::default(),
        goods: Vec::new(),
        priority: Default::default(),
        trouble: None,
        famous: None,
        mean: 0.0,
        books: Default::default(),
    }
}

pub fn railways(own: Railway) -> Railways {
    Railways {
        own: Some(own),
        ..Railways::default()
    }
}

pub fn boot() -> Session {
    boot_with(48.0)
}

/// [`boot`], where the mine makes so many loads a year.
pub fn boot_with(mines: f64) -> Session {
    boot_by(mines, TRAINS_VERSION)
}

/// [`boot`], with the trains of a version.
pub fn boot_of(version: u32) -> Session {
    boot_by(48.0, version)
}

fn boot_by(mines: f64, version: u32) -> Session {
    boot_on(plain(), mines, version)
}

/// [`boot`] in a year.
pub fn boot_in(year: u32) -> Session {
    boot_on(crate::ore::over_in(year, |_| 10.0), 48.0, TRAINS_VERSION)
}

fn boot_on(ground: Session, mines: f64, version: u32) -> Session {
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
    ground
        .with_prices(prices)
        .and_then(|session| session.with_freight(opening(mines)))
        .and_then(|session| session.with_trains_of(version))
        .expect("a game with several trains")
}

pub fn standing() -> Session {
    boot()
        .with_railways(railways(old_line()))
        .expect("it stands")
}

pub const EAST_END: WorldPoint = [WEST + LONG * PIECES as f64, Z];
pub const EAST: usize = BUILT_STATION_BASE + 1;

/// More track from the east end of the line.
pub fn onward() -> BuildTrackPath {
    let [x, z] = EAST_END;
    BuildTrackPath {
        points: vec![EAST_END, [x + 200.0, z], [x + 400.0, z + 60.0]],
        joins: [Some(Join::CommittedEnd { path: 0, end: 1 }), None],
    }
}
