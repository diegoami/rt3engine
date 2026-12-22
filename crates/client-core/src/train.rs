//! The Train tool: picking a train, buying one, choosing its stops and
//! dispatching it (design section 4, *Tool state machine* and *Dispatch*;
//! panels S10 and S11).
//!
//! Everything here is the engine's **declared** model: the core judges a
//! schedule, a purchase and an undo with the engine's own checks, through
//! [`DispatchWorld`], so a draft it emits is one the session accepts.

pub use engine::schedule::DEFAULT_DWELL_TICKS;
pub use engine::session::{BuyRefusal, DispatchRefusal, StationPlace, UndoRefusal};

use engine::session::Session;

/// What the Train tool and undo need from the host's session, beside the
/// track world: the player's train, the stations on its chains, and the
/// session's own checks for a schedule and an undo.
pub trait DispatchWorld {
    /// The id of the player's one train (0 at boot, the next after each
    /// purchase).
    fn player_train(&self) -> usize;
    /// Every station on a chain, with its chain and point.
    fn station_places(&self) -> Vec<StationPlace>;
    /// The session's check of an `AssignSchedule`.
    fn check_schedule(
        &self,
        train: usize,
        stops: &[usize],
        dwell_ticks: u64,
    ) -> Result<(), DispatchRefusal>;
    /// The session's check of a `RemoveLastBuild`.
    fn check_undo(&self) -> Result<(), UndoRefusal>;
    /// The session's check of a `BuyTrain`: the names, unless it has prices.
    fn check_buy(&self, locomotive: &str, cars: &[String]) -> Result<(), BuyRefusal> {
        engine::session::check_purchase(locomotive, cars)
    }
}

impl DispatchWorld for Session {
    fn player_train(&self) -> usize {
        self.player_train_id()
    }

    fn station_places(&self) -> Vec<StationPlace> {
        Session::station_places(self)
    }

    fn check_schedule(
        &self,
        train: usize,
        stops: &[usize],
        dwell_ticks: u64,
    ) -> Result<(), DispatchRefusal> {
        Session::check_schedule(self, train, stops, dwell_ticks)
    }

    fn check_undo(&self) -> Result<(), UndoRefusal> {
        Session::check_undo(self)
    }

    fn check_buy(&self, locomotive: &str, cars: &[String]) -> Result<(), BuyRefusal> {
        Session::check_buy(self, locomotive, cars)
    }
}

/// The Train tool's state: no train picked (`TrainPick`), or a picked train
/// with the schedule being chosen (`Schedule`, panel S10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrainTool {
    picked: Option<usize>,
    stops: Vec<usize>,
    dwell_ticks: u64,
}

impl Default for TrainTool {
    fn default() -> Self {
        TrainTool {
            picked: None,
            stops: Vec::new(),
            dwell_ticks: DEFAULT_DWELL_TICKS,
        }
    }
}

impl TrainTool {
    /// The picked train, if the tool is in Schedule.
    pub fn picked(&self) -> Option<usize> {
        self.picked
    }

    /// The stops chosen so far, in order.
    pub fn stops(&self) -> &[usize] {
        &self.stops
    }

    /// The dwell the schedule will carry.
    pub fn dwell_ticks(&self) -> u64 {
        self.dwell_ticks
    }

    /// Picks a train: the tool enters Schedule with no stops.
    pub(crate) fn pick(&mut self, train: usize) {
        self.picked = Some(train);
        self.stops.clear();
    }

    /// Back to `TrainPick`: no train, no stops; the dwell is kept.
    pub(crate) fn reset(&mut self) {
        self.picked = None;
        self.stops.clear();
    }

    pub(crate) fn add_stop(&mut self, station: usize) {
        self.stops.push(station);
    }

    pub(crate) fn remove_last_stop(&mut self) {
        self.stops.pop();
    }

    /// Drops the stops chosen so far and keeps the picked train: the
    /// Clear button of the schedule panel. It is a local draft, so
    /// nothing is ordered.
    pub(crate) fn clear_stops(&mut self) {
        self.stops.clear();
    }

    pub(crate) fn set_dwell(&mut self, ticks: u64) {
        self.dwell_ticks = ticks;
    }

    /// The stations S10 offers: every station on a chain until a first stop
    /// is chosen, then only the stations on that stop's chain, so the
    /// schedule stays on one chain. If the first stop is on no chain any
    /// more (an undo removed its track), nothing is offered: no next stop
    /// can make the schedule valid while it stays first.
    pub fn offered_stops(&self, world: &dyn DispatchWorld) -> Vec<StationPlace> {
        let places = world.station_places();
        let Some(first) = self.stops.first() else {
            return places;
        };
        let Some(chain) = places
            .iter()
            .find(|place| place.station == *first)
            .map(|place| place.chain)
        else {
            return Vec::new();
        };
        places
            .into_iter()
            .filter(|place| place.chain == chain)
            .collect()
    }
}
