//! What building and running a railway costs, for a game played with money
//! (#356). A session without [`Prices`] is a sandbox: building is free, as
//! in the original's sandbox mode. The basis of every number is in
//! `docs/evidence/costs-v1.md`.

use crate::bridge::BridgeKind;

/// Declared: a company's cash at the start of a game with costs. The original
/// shows it in *Go West!* on Easy once the company is founded with the $250K
/// and $2,500K offered.
pub const START_CASH: f64 = 2_720_000.0;

/// Declared: a world unit of single track. Estimated from one recorded
/// Boston to Lowell line of the original.
pub const TRACK_PER_UNIT: f64 = 70.0;

/// A world unit of a wooden bridge and of a suspension bridge, in place of
/// the track's: the original's $5,000 and $20,000 a piece of 33.3 units.
pub const WOODEN_BRIDGE_PER_UNIT: f64 = 150.0;
pub const SUSPENSION_BRIDGE_PER_UNIT: f64 = 601.0;

impl BridgeKind {
    /// What a world unit of the bridge costs, its track included.
    pub fn per_unit(self) -> f64 {
        match self {
            BridgeKind::Wood => WOODEN_BRIDGE_PER_UNIT,
            BridgeKind::Suspension => SUSPENSION_BRIDGE_PER_UNIT,
            // Nobody builds the others.
            _ => f64::from(self.times_track()) * 1_000.0 / crate::bridge::PIECE,
        }
    }
}

/// Declared for play: what a car earns for a world unit it is carried. The
/// engine loads no cargo yet, so the original's prices do not apply.
pub const FARE_PER_CAR_UNIT: f64 = 20.0;

/// Upkeep of track and stations a year, as a part of what they cost to build.
/// The original's own help text gives 5%.
pub const UPKEEP_PER_YEAR: f64 = 0.05;

/// A locomotive's price and its upkeep for a year.
#[derive(Debug, Clone, PartialEq)]
pub struct LocomotivePrice {
    /// The catalogue name a `BuyTrain` order uses.
    pub name: String,
    pub price: f64,
    pub upkeep: f64,
}

/// The prices of a game with costs: a boot input of the session.
#[derive(Debug, Clone, PartialEq)]
pub struct Prices {
    pub station: f64,
    pub track_per_unit: f64,
    pub fare_per_car_unit: f64,
    pub upkeep_per_year: f64,
    pub locomotives: Vec<LocomotivePrice>,
}

impl Prices {
    /// The declared rates, with the prices read from the installation.
    pub fn new(station: f64, locomotives: Vec<LocomotivePrice>) -> Prices {
        Prices {
            station,
            track_per_unit: TRACK_PER_UNIT,
            fare_per_car_unit: FARE_PER_CAR_UNIT,
            upkeep_per_year: UPKEEP_PER_YEAR,
            locomotives,
        }
    }

    /// True when every price is finite and not negative.
    pub fn valid(&self) -> bool {
        let good = |value: f64| value.is_finite() && value >= 0.0;
        [
            self.station,
            self.track_per_unit,
            self.fare_per_car_unit,
            self.upkeep_per_year,
        ]
        .into_iter()
        .all(good)
            && self
                .locomotives
                .iter()
                .all(|engine| good(engine.price) && good(engine.upkeep))
    }

    pub fn locomotive(&self, name: &str) -> Option<&LocomotivePrice> {
        self.locomotives.iter().find(|engine| engine.name == name)
    }
}

/// What the company has and what building costs it, for the checks a host and
/// the session share.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Funds {
    pub cash: f64,
    pub station: f64,
    pub track_per_unit: f64,
}

/// A price the company cannot pay, in whole dollars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortfall {
    pub cost: i64,
    pub cash: i64,
}

/// `Err` when `cost` is more than `cash`. The cost is rounded up and the cash
/// down, so a refusal never shows two equal sums.
pub fn afford(cost: f64, cash: f64) -> Result<(), Shortfall> {
    if cost <= cash {
        return Ok(());
    }
    Err(Shortfall {
        cost: cost.ceil() as i64,
        cash: cash.floor() as i64,
    })
}
