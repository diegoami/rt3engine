//! A live headless session for the observer (milestone 7, claims C1–C4).
//!
//! One session joins the declared world and economy with the released rail
//! scenario: two companies (player and competitor v0), one train each, the
//! fixed-tick movement/schedule model and the monthly economy; a map start can
//! have several ([`Session::with_trains`]). It advances one
//! tick at a time; the observer server drives it and exposes a snapshot. The
//! rules and divergences are recorded in `docs/evidence/observer-v1.md`.

use rt3_kit::trade::BuildBars;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::{Arc, OnceLock};

use rt3_kit::calendar::Calendar;
use rt3_kit::companies::{Line, MONTH_MINUTES};
use rt3_kit::events::kind::{Action, Haul, Measure, Period, TrackOwner, TrackPart, TrainClass};
use rt3_kit::events::scenario::Trigger;
use rt3_kit::rail::{
    resolved_train_routes, station_links, station_name, ResolvedTrainDestination, TrackGraph,
};
use rt3_kit::save::SaveGame;
use rt3_kit::typed::CargoType;

use crate::carriage::{
    Aboard, CargoChoice, CargoChoices, CargoLine, Carriage, Extras, Goods, Leg, Opening, Takings,
    Traffic, Travellers, EXPRESS_VERSION,
};
use crate::company::{Company, CompanyRules, CompetitorPolicy};
use crate::economy::{CargoState, Economy, ModelRules};
use crate::exact::Angles;
use crate::freight::Unhashed;
use crate::industry::IndustryRefusal;
use crate::level::Level;
use crate::market::{Dealings, Effects, Market, Offer};
use crate::money::{Deal, Loss, MoneyRefusal};
use crate::movement::Path;
use crate::orders::clean_name;
use crate::prices::{afford, Funds, Prices, Shortfall};
use crate::rules::{self, Facts, Party, Question, Rules, Standing, Verdict};
use crate::schedule::{Consist, Schedule, Station, Stop, Train, DEFAULT_DWELL_TICKS};
use crate::territory::{
    piece_middles, AccessRefusal, NoRights, Rights, Territories, Territory, Way,
};
use crate::track::{
    check_station, check_station_on_track, check_trackside_station, station_points_by,
    station_polygon_by, BuildTrackPath, Chain, ChainPoint, Footprint, Join, Laid, Network,
    OpenWater, Provenance, Refusal as TrackRefusal, Rivers, SessionTrackWorld, SnapTarget,
    StationRefusal, Stretch, TargetKind, TrackSite, WorldPoint, STATION_CATCHMENT, STATION_TYPE,
};
use crate::weather::{Spell, Weather, WEATHER_VERSION};
use crate::world::World;

mod bonus;
mod builders;
mod confiscate;
mod counts;
mod destroy;
mod double;
mod ending;
mod events;
mod famous;
mod fleet;
mod haulage;
mod industry;
mod level;
mod money;
mod names;
mod overview;
mod progress;
mod pull;
mod quick;
mod rivals;
mod sandbox;
mod seats;
mod seeding;
mod services;
mod shared;
mod standing;
mod straight;
mod takedown;
mod towns;
use towns::Obstacles;
pub use towns::{Building, DrawnBuilding};
mod ways;

pub use bonus::{CityNews, Start as CityOffers, CITY_BONUS_VERSION};
use confiscate::Aside;
pub use counts::{COUNTS_VERSION, TOWNS_COUNT_SINCE};
pub use double::{
    build_bars_version, DoubleRefusal, Doubled, WireRefusal, Wired, BUILD_BARS_VERSION,
    TRACK_LIMIT_VERSION,
};
pub use ending::WithoutCompany;
pub use events::{Asked, ChoiceRefusal, Said, Voice};
pub use famous::Fame;
pub use fleet::{
    CargoRefusal, LeastCars, Priority, TrainOperating, TrainStatus, Work, KEEPS_ITS_GOODS,
    TRAINS_VERSION, VEHICLE_SPACE,
};
pub use haulage::Haulage;
pub use industry::{BuiltIndustry, IndustryView, Trade};
pub use money::{FoundingRefusal, EMBLEMS};
use names::Names;
pub use names::{NameRefusal, LONGEST_NAME};
pub use overview::{train_share, works_share, Overlook, Overlooked};
pub use progress::{named, Before};
pub use pull::{Mishap, Pace};
pub use rivals::{ChairOutlook, CompanyNews, Outlook, RivalView, ShareDeals, Vote, Wealth};
pub use sandbox::{
    Sandbox, SandboxRefusal, SANDBOX_VERSION, SANDBOX_YEAR, SANDBOX_YEARS, YEAR_STEP,
};
pub use seats::Seat;
pub use seeding::Barren;
pub use shared::{Together, SHARED_TRACK_VERSION};
pub use standing::{others_track, OthersTrack};
pub use takedown::{Fate, TakeDown, TakeDownRefusal, TakenDown, Worth, A_BUILDING, A_PIECE};
pub use ways::{Look, NoWay, Onto, OverOthers, OverOwn, WayEnd};

use crate::laying::Laying;
use crate::standing::Railways;
use events::{Happenings, Moment};
use fleet::{Fleet, Rails};
use industry::Industry;
use money::Money;

/// Declared live-session version.
pub const SESSION_VERSION: u32 = 5;

/// Session-level declared rules.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionRules {
    /// Ticks per simulated economy month.
    pub ticks_per_month: u32,
    /// The boot horizon in months: the session's clock and economy both stop
    /// there until a [`SessionOrder::SetHorizon`] raises it.
    pub months: u32,
    /// Economy seed.
    pub seed: u64,
    /// Company revenue/cost rules.
    pub company: CompanyRules,
    /// Competitor v0 policy.
    pub policy: CompetitorPolicy,
}

impl Default for SessionRules {
    fn default() -> SessionRules {
        SessionRules {
            ticks_per_month: 30,
            months: 24,
            seed: 0,
            company: CompanyRules::default(),
            policy: CompetitorPolicy::default(),
        }
    }
}

/// The player's starting cash at a map start (declared, milestone 10, claim
/// C4): the private capital the scenario guide gives for *Go West!*. The map
/// does not decode a start cash, and no investor capital is modelled.
pub const SCENARIO_START_CASH: f64 = 250_000.0;

/// World units to a terrain cell (`docs/evidence/track-piece-accessors-v1.md`).
const WORLD_UNITS_PER_CELL: f64 = 92.0;

/// Maximum horizontal distance, in terrain cells, from a saved placement
/// to the run's path. A track piece is about a third of a cell long.
pub const SAVED_TRAIN_TOLERANCE: f64 = 0.2;

/// Which saved coordinates supplied the placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedPositionBasis {
    LeadCar,
    TrainAnchor,
}

/// Where the boot trip started from the save.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SavedPlacement {
    pub basis: SavedPositionBasis,
    /// The graph piece index of the nearest endpoint of the selected path segment.
    pub piece: usize,
    /// That point's index along the path.
    pub point: usize,
    /// The distance along the path the trip starts at.
    pub distance: f64,
    /// The saved position `(x, z)` in terrain cells.
    pub position: [f32; 2],
    /// How far the saved position is from the piece, in terrain cells.
    pub gap_cells: f64,
}

/// What a save-backed run took from the save, and what it declared
/// (milestone 8, claim C2).
///
/// The counts are read from the `SaveGame`'s own proven collections; the
/// `declared` block names every input the engine supplied because the save's
/// field is not decoded.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveStart {
    /// The save's source-map basename, as recorded in the save.
    pub source_map: String,
    /// Coarse-terrain rows from the save.
    pub terrain_rows: usize,
    /// Coarse-terrain columns from the save.
    pub terrain_cols: usize,
    /// City records in the save.
    pub cities: usize,
    /// Placed building records in the save.
    pub buildings: usize,
    /// Company records in the save.
    pub companies: usize,
    /// Player records in the save.
    pub players: usize,
    /// Station records in the save.
    pub stations: usize,
    /// Car records in the save.
    pub cars: usize,
    /// Train records in the save.
    pub trains: usize,
    /// Track pieces in the declared graph.
    pub track_pieces: usize,
    /// Track edges in the declared graph.
    pub track_edges: usize,
    /// Inputs declared by the command rather than read from the save.
    pub declared: DeclaredStart,
    /// Saved attachment metadata when the run uses the saved route.
    pub saved_route: Option<SavedRouteStart>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedRouteStart {
    pub track_slots: Vec<u32>,
    pub track_waypoints: Vec<SavedTrackWaypoint>,
    pub current_destination: Option<usize>,
}

/// A track waypoint and its index in the complete saved destination list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedTrackWaypoint {
    pub destination_index: usize,
    pub track_slot: u32,
}

/// Consist count rule used by a saved-route run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveConsistMode {
    Declared,
    Resolved { has_tender: bool },
}

/// The declared inputs of a save-backed run.
#[derive(Debug, Clone, PartialEq)]
pub struct DeclaredStart {
    /// The two station-DB slots used as the origin and destination.
    pub station_slots: [usize; 2],
    /// Their declared labels.
    pub station_labels: [String; 2],
    /// The declared locomotive name.
    pub locomotive: String,
    /// The declared car names, in train order.
    pub cars: Vec<String>,
    /// The economy seed.
    pub seed: u64,
    /// Ticks per simulated month.
    pub ticks_per_month: u32,
    /// Simulated months in the bounded run.
    pub months: u32,
    /// Starting cash for both companies.
    pub initial_cash: f64,
    /// The competitor's first trip tick.
    pub competitor_start: u64,
    /// The competitor's trip interval.
    pub competitor_interval: u64,
}

/// True when the save's car and train records match the declared consist: the
/// declared scenario boots one train carrying exactly the consist's cars.
///
/// The consist itself is declared, not decoded, so a save with a different
/// number of car or train records is refused rather than reinterpreted.
pub fn save_matches_consist(save: &SaveGame, consist: &Consist) -> bool {
    save.cars.records.len() == consist.car_count() && save.trains.records.len() == 1
}

/// One live headless run over a loaded world and a declared rail line.
///
/// Every field is private: the state changes only by stepping
/// ([`Session::step`]), by orders ([`Session::apply`]) and by
/// [`Session::reset`], so a replayed order log always reproduces it.
/// Accessors read it. None of it can be assigned from outside:
///
/// ```compile_fail
/// fn extend(session: &mut engine::session::Session) {
///     session.rules.ticks_per_month = 100;
/// }
/// ```
///
/// ```compile_fail
/// fn extend(session: &mut engine::session::Session) {
///     session.horizon_months = None;
/// }
/// ```
///
/// ```compile_fail
/// fn forget(session: &mut engine::session::Session) {
///     session.orders.clear();
/// }
/// ```
///
/// ```compile_fail
/// fn rewind(session: &mut engine::session::Session) {
///     session.tick = 0;
/// }
/// ```
///
/// ```compile_fail
/// fn delay(session: &mut engine::session::Session) {
///     session.competitor_next_start += 1;
/// }
/// ```
///
/// ```compile_fail
/// fn enrich(session: &mut engine::session::Session) {
///     session.player.cash += 1.0;
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Session {
    world: World,
    /// The boot rail line: `None` for a session that starts from a map, which
    /// has no track, station or train (milestone 10, claim C4).
    path: Option<Path>,
    schedule: Option<Schedule>,
    consist: Option<Consist>,
    /// What a map start declared; `None` for a save-backed session.
    start: Option<ScenarioStart>,
    /// The clock restored by the explicit save-state import.
    saved_calendar: Option<Calendar>,
    /// How the economy of the save it begins from is driven, and what is felt of it yet.
    saved_economy: [i32; 2],
    /// The scenario's objective: a boot input; `None` without one.
    objective: Option<Objective>,
    /// The map's own rules, for a session judged by them: a boot input;
    /// `None` with an objective or without either.
    scenario: Option<Box<ScenarioRules>>,
    /// What those rules have done so far.
    rules_state: rules::State,
    /// How the objective or the rules stand; `Pending` without either.
    outcome: Outcome,
    /// The boot rules; private, because the clock's cadence and bound and
    /// the reset horizon derive from them. Read them with [`Session::rules`].
    rules: SessionRules,
    economy: Economy,
    player: Company,
    competitor: Company,
    /// The player's current trip, if one is under way.
    player_train: Option<Train>,
    /// The competitor's current trip, if one is under way.
    competitor_train: Option<Train>,
    player_next_start: u64,
    competitor_next_start: u64,
    tick: u64,
    /// The one horizon, in months, bounding the clock and the economy
    /// together; `None` is unbounded. It starts at `rules.months` and changes
    /// only through [`Session::apply`], so it is private.
    horizon_months: Option<u32>,
    /// How much was placed since the map's rules looked last, less what was taken back. It
    /// follows from the orders.
    placed: usize,
    /// The orders applied since boot, each with the tick it was applied at;
    /// private so the list cannot disagree with the state it produced.
    orders: Vec<TimedOrder>,
    /// Derived: the orders' text in the digest, which a long game has a lot of.
    orders_text: String,
    /// The declared footprints and station points track is validated
    /// against: a boot input, like the save.
    site: TrackSite,
    /// The boot site and the stations the applied `BuildStation` orders
    /// built: what track and stations are validated against and what the
    /// client draws. Derived, so not in the digest.
    live_site: TrackSite,
    /// The cities a station may serve: a boot input.
    places: Vec<Place>,
    /// The stations the applied `BuildStation` orders built, in order.
    stations: Vec<BuiltStation>,
    /// What the player calls trains and stations.
    names: Names,
    /// Where the boot trip starts along the path: 0 unless
    /// [`Session::start_at_saved_train`] placed it at the saved train.
    start_distance: f64,
    /// The saved chain's pieces with their world points: the whole saved
    /// graph's path, also when the train runs a saved route over part of it.
    chain: Vec<(usize, WorldPoint)>,
    /// The track topology the applied `BuildTrackPath` orders built.
    network: Network,
    /// Saved stations on the saved chain: a boot input.
    attachments: Vec<StationAttachment>,
    /// Boot inputs are immutable during play. Hash the terrain and site once
    /// per boot configuration, rather than at every snapshot.
    boot_digest: OnceLock<[u8; 32]>,
    /// The version by which it goes on from what a save has counted ([`counts`]).
    goes_on: Option<u32>,
    /// How far the scenario had come in the save it goes on from.
    before: Option<Arc<Before>>,
    /// The player's train's path and schedule: the boot ones, none after a
    /// build, a chain's after an `AssignSchedule`.
    player_route: Option<(Path, Schedule)>,
    /// The stops of the player's dispatched route; `None` for the boot route
    /// (on the saved chain) and without a route.
    player_stops: Option<Vec<usize>>,
    /// What building costs and trains earn: a boot input; `None` in a
    /// sandbox, where building is free.
    prices: Option<Prices>,
    /// The map's open water, in a game with bridges: a boot input; `None` in
    /// one where track lies on the water.
    open_water: Option<OpenWater>,
    /// Where the map's own table has water, for the track of rivals that go by it.
    rivers: Option<Rivers>,
    /// Whether that table is what water is for everybody (`bridges` 2).
    water_by_table: bool,
    /// Whether plain track lies on no ground that is too steep.
    steep_ground: bool,
    /// The ground of the buildings the game drew, where it is in the way of track.
    obstacles: Option<Obstacles>,
    /// Whether track may join another company's.
    shared_track: bool,
    /// Whose sines and angles it goes by.
    angles: Angles,
    /// What cities offer to who connects them, in a game where they do.
    offers: Option<Box<bonus::Offers>>,
    /// The weather now and as the game began, in a game where it slows trains.
    weather: Option<Box<Weather>>,
    first_weather: Option<Box<Weather>>,
    /// How often the others' railways had changed when this one's trains last looked for
    /// their ways over them. It follows from the orders.
    others_seen: usize,
    /// Which thousand thousands its company's stations have their ids from: the first, until
    /// the player runs another company.
    numbers: usize,
    /// Whether trains are served at towers and sheds alone ([`crate::services`]).
    serviced: bool,
    /// Whether a train leaves a stop as soon as its work is done there (`trains` 6).
    trains_leave: bool,
    /// By the version of its trains: one that came in empty has nothing to unload.
    empties_go_on: bool,
    /// What each path in the network cleared when it was built, by commit
    /// index: the player's route, trip and stops, for `RemoveLastBuild`.
    cleared: Vec<ClearedRoute>,
    /// The player's train's consist: the boot one until a `BuyTrain`, and
    /// none at a map start. The competitor keeps the boot consist.
    player_consist: Option<Consist>,
    /// The player's train's id: 0 at boot, the next after each `BuyTrain`.
    player_train_id: usize,
    /// The player's most recent completed trips, oldest first, at most
    /// [`RECEIPT_LIMIT`]. A view of what was credited, derived from the
    /// run: it is not in the digest, and a reset or a replay rebuilds it.
    receipts: Vec<TripReceipt>,
    /// The latest arrivals of the player's trains, and how many there were in all. A view, not
    /// in the digest.
    arrivals: (Vec<Arrival>, u64),
    /// The map's freight and what the train carries of it: a boot input and the
    /// state that follows from it. `None` in a game with declared fares.
    carriage: Option<Box<Carriage>>,
    /// The player's trains, in a game with several: a boot input and the state
    /// that follows. `None` where a purchase replaces the one train, whose state
    /// is then in the `player_` fields.
    fleet: Option<Fleet>,
    /// The map's territories and where the company may build, in a game that has
    /// them: a boot input and the state that follows. `None` where anybody
    /// builds anywhere.
    land: Option<Land>,
    /// The industry the company may own and what it has of it, in a game with
    /// the map's freight: a boot input and the state that follows. `None` where
    /// nobody can own any.
    industry: Option<Box<Industry>>,
    /// The electricity that was made, in a game that counts it.
    power: industry::Power,
    /// Land that trains sow, on the map that has some.
    seeding: Option<Box<seeding::Seeding>>,
    /// The companies the map lets the player choose from.
    seats: Option<Box<seats::Seats>>,
    /// The original's prices and the locomotives on sale, in a game that has them:
    /// a boot input and what the scenario's events make of it. `None` where track
    /// has one price a unit and every locomotive is sold.
    trade: Option<Box<Dealings>>,
    /// The map's news, choices and effects, in a game that has them: the state that
    /// follows from its rules. `None` where a choice is never asked and most effects
    /// pass.
    events: Option<Box<Happenings>>,
    /// The company's bonds and shares, its ledger and the player's own money, in a game
    /// that has them: a boot input and the state that follows. `None` where nothing is
    /// borrowed and nobody owns the company.
    money: Option<Box<Money>>,
    /// The locomotives and cars of the installation, in a game where they differ in pull:
    /// a boot input and what follows from it. `None` where every train gathers speed
    /// alike and no slope slows it.
    pulling: Option<Box<pull::Pulling>>,
    /// How far the player's one train and the competitor's came in the last
    /// tick, and the player's trip that ended in it: views for a client that
    /// draws between the ticks. Not in the digest.
    moved: [f64; 2],
    ended: Option<Train>,
    /// What stood on the map as the game began, in a game that takes it over: a boot
    /// input. `None` where nothing did, and in every game made before.
    standing: Option<Arc<Railways>>,
    /// The railway the company began with and the buildings of those it bought since; `None`
    /// before it bought any.
    grown: Option<Arc<crate::standing::Railway>>,
    /// Its trains that no way joins to their stops, and industry of its company's that is
    /// not among the map's. A view.
    without_way: usize,
    without_works: usize,
    /// How many pieces of track the scenario still lets the company lay, in a game that has
    /// that rule: whether it does is a boot input. `None` where nothing limits it.
    track_left: Option<usize>,
    /// How far under nothing that was before the first event gave any.
    track_owed: i32,
    /// What the scenario keeps the player's company from building.
    build_bars: BuildBars,
    /// What everything stood at in the books when something was taken down last. `None`
    /// where nothing was.
    kept: Option<Box<takedown::Kept>>,
    /// What its books have more, or less, than what it has: track, stations and trains.
    aside: Aside,
    /// The other companies, in a game where they do business: a boot input and the state
    /// that follows. `None` where there is none, and in every game made before.
    rivals: Option<Box<rivals::Rivals>>,
    /// The level of difficulty: a boot input; `None` in a sandbox and in older games.
    level: Option<Level>,
    /// What is chosen of a sandbox: a boot input, which an order changes.
    sandbox: Option<sandbox::Chosen>,
    /// The company in whose place the session works just now, which is another's than the
    /// player's: its trains, track and books are then where the player's are else. Never
    /// outside a step.
    guest: Option<Box<rivals::Guest>>,
    /// How and when the player lost their company, in a game where that can happen.
    lost: Option<(ScenarioDate, Loss)>,
}

/// The map's territories, and the company's rights by their ids.
#[derive(Debug, Clone)]
struct Land {
    map: Arc<Territories>,
    access: Vec<bool>,
}

/// What a session started from a map declares (milestone 10, claim C4,
/// `docs/evidence/m10-scenario-start-v1.md`): the start year read from the
/// map record's year words. The month is January, as the fresh native game
/// the year was checked against showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScenarioStart {
    pub year: u32,
}

/// A city a station may serve (milestone 10, claim C5): its name and its
/// marker's position in world units. A boot input, with the map.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub name: String,
    pub at: WorldPoint,
}

/// Declared: the id of the first built station; the next ones follow. Saved
/// stations keep their small station-record slots.
pub const BUILT_STATION_BASE: usize = 1_000_000;

/// A station a `BuildStation` order built.
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltStation {
    /// The station's id: [`BUILT_STATION_BASE`] for the first, then one more
    /// than the last station's.
    pub id: usize,
    pub at: WorldPoint,
    pub heading: f64,
    /// Its label: the nearest place served and "Station", else "Station n".
    pub label: String,
    /// The places served: those within [`STATION_CATCHMENT`] of the centre,
    /// nearest first.
    pub serves: Vec<String>,
    /// 0 small, 1 medium, 2 large. A larger one reaches further.
    pub size: usize,
    /// The year it was built in, in a game with dates.
    pub built: Option<i32>,
}

/// What a station sells from: a ring on the map, and the buildings in the cells within it,
/// which are the ones it takes passengers and mail from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StationReach {
    pub middle: WorldPoint,
    pub radius: f64,
    pub houses: usize,
    pub others: usize,
}

/// How large a station is: what it costs and how far it reaches, and nothing else
/// (`docs/evidence/station-sizes-v1.md`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StationSize {
    #[default]
    Small,
    Medium,
    Large,
}

impl StationSize {
    pub const ALL: [StationSize; 3] = [Self::Small, Self::Medium, Self::Large];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        ["small", "medium", "large"][self.index()]
    }

    pub fn named(name: &str) -> Option<StationSize> {
        Self::ALL.into_iter().find(|size| size.name() == name)
    }

    /// What the original's companies give a town, by the sizes of its houses added up
    /// (`0x00401000`).
    pub fn for_houses(houses: u32) -> StationSize {
        Self::ALL[crate::builders::station_size(houses)]
    }

    /// The end of an order's text: nothing for a small one, as before there were others.
    fn after(self) -> String {
        match self {
            StationSize::Small => String::new(),
            _ => format!(" {}", self.name()),
        }
    }
}

/// A medal (milestone 10, claim C7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Medal {
    Gold,
    Silver,
    Bronze,
}

impl From<rt3_kit::events::kind::Medal> for Medal {
    fn from(medal: rt3_kit::events::kind::Medal) -> Medal {
        use rt3_kit::events::kind::Medal as Kind;
        match medal {
            Kind::Gold => Medal::Gold,
            Kind::Silver => Medal::Silver,
            Kind::Bronze => Medal::Bronze,
        }
    }
}

impl Medal {
    /// The medal's name as the log and the client write it.
    pub fn name(self) -> &'static str {
        match self {
            Medal::Gold => "gold",
            Medal::Silver => "silver",
            Medal::Bronze => "bronze",
        }
    }
}

/// A scenario's objective (milestone 10, claim C7,
/// `docs/evidence/m10-objective-v1.md`): connect two cities, by the end of
/// the year each medal names. A boot input, with the map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Objective {
    /// The two cities to connect, by the names of the session's places.
    pub cities: [String; 2],
    /// The last year a connection earns gold, silver and bronze.
    pub gold: u32,
    pub silver: u32,
    pub bronze: u32,
}

/// A date of the scenario's calendar: the start year's January plus the
/// session's months.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScenarioDate {
    pub year: u32,
    /// 1 for January to 12 for December.
    pub month: u8,
}

impl std::fmt::Display for ScenarioDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        const NAMES: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        write!(f, "{} {}", NAMES[usize::from(self.month - 1)], self.year)
    }
}

/// How a scenario with an objective stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// No connection yet, and the last deadline has not passed.
    Pending,
    /// The first connection earned `medal`, on `date`; the best outcome is
    /// kept, and a connection is only ever made once.
    Medal { medal: Medal, date: ScenarioDate },
    /// The date passed the end of the last deadline's year with no
    /// connection.
    Lost { date: ScenarioDate },
}

impl Objective {
    /// The objective in words, for the client's status line.
    pub fn describe(&self) -> String {
        format!(
            "connect {} and {}: gold by {}, silver by {}, bronze by {}",
            self.cities[0], self.cities[1], self.gold, self.silver, self.bronze
        )
    }
}

impl Outcome {
    /// The outcome in words: `pending`, `gold in March 1850`,
    /// `lost in January 1867`.
    pub fn describe(&self) -> String {
        match self {
            Outcome::Pending => "pending".to_string(),
            Outcome::Medal { medal, date } => format!("{} in {date}", medal.name()),
            Outcome::Lost { date } => format!("lost in {date}"),
        }
    }

    fn canonical(&self) -> String {
        match self {
            Outcome::Pending => "pending".to_string(),
            Outcome::Medal { medal, date } => {
                format!("{} {} {}", medal.name(), date.year, date.month)
            }
            Outcome::Lost { date } => format!("lost {} {}", date.year, date.month),
        }
    }
}

/// A map's own rules with the names their numbers stand for: a boot input of a
/// session (`docs/evidence/scenario-rules-v1.md`).
#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioRules {
    /// Which facts the game was started with ([`RULES_VERSION`]): a game keeps
    /// them, so that it replays the same when a later version knows more.
    pub version: u32,
    pub rules: Rules,
    /// The city names by the ids the rules use.
    pub cities: BTreeMap<i32, String>,
    /// The ids of the territories that hold land.
    pub territories: Vec<i32>,
}

/// The version of the facts a new game is judged by: 2 since the company's
/// accounts, 3 since the loads it hauls, 4 since territories, 5 since industry, 6
/// since the rules draw numbers and the economy moves, 7 since passengers, mail and
/// troops travel and count among the loads, 8 since the company owes, its shares have a
/// price and the player has money, 9 since the company's speed, its miles of track and the
/// territories it joins are counted, 10 since the rules look at what the player placed when
/// time goes on, and no more at what was taken back by then (#576), 11 since a map is
/// corrected as the original corrects it ([`rt3_kit::corrections`], #604).
pub const RULES_VERSION: u32 = 11;
/// Since this one electricity is counted too, and the land that trains sow, and a map can let
/// the player choose a company. A new game has it only where its map asks for one of these
/// ([`rules_for`]).
pub const RULES_COUNTING_POWER: u32 = 12;

/// The version of the facts that a new game of a map with these rules is judged by.
pub fn rules_for(rules: &Rules) -> u32 {
    let conditions = rules.events().iter().flat_map(|event| &event.conditions);
    let asks = conditions.map(|one| one.measure).any(of_power);
    let effects = rules.events().iter().flat_map(|event| &event.effects);
    let mut effects = effects.flat_map(|list| &list.effects);
    let seats = effects.any(|one| one.action == Action::HumanControl);
    match asks || seats {
        true => RULES_COUNTING_POWER,
        false => RULES_VERSION,
    }
}

/// Whether a measure is of the electricity that power plants make, or of the land that trains
/// sow and the stations they have been to.
fn of_power(measure: Measure) -> bool {
    matches!(
        measure,
        Measure::GameElectricity(_)
            | Measure::CompanyElectricity(_)
            | Measure::SeededArea
            | Measure::StationsVisited
    )
}
/// The first version whose maps are corrected.
pub const CORRECTED_SINCE: u32 = 11;
/// The first version that looks at what was placed as time goes on. The original does as
/// the track pane is left, from when on no undo reaches it (`0x004a3db0`).
const PLACED_SINCE: u32 = 10;

/// The rules of the community patch 1.06 that a game can be played by, for a game's boot
/// record (#455, `docs/evidence/rules-106-v1.md`). A game keeps its number; without one
/// it is played by the rules of 1.05 alone. **1:** a station's price is not held to where
/// its cargo last went (A), and goods that lose cost the company what they lose (B).
/// **2:** those, and what an event sets for a time goes back to what it was (C), and an
/// economy set below nothing is a depression (G). **3:** those, and a train that another
/// company gives stops waits for a car at the first of them (D). **4:** those, and a train
/// told to take one cargo alone, by its name, takes it whatever it gains or loses (F).
/// **5:** those, and other companies look for industry to buy every month (E).
pub const COMMUNITY_VERSION: u32 = 5;

/// Whether a game started with a version's facts can give a measure. A rule
/// that needs another cannot be answered, and says so.
fn measured(measure: Measure, version: u32) -> bool {
    match measure {
        Measure::CityToCity { .. }
        | Measure::CompanyCash
        | Measure::HumanPlayers
        | Measure::PlayerControlsAnyCompany
        | Measure::PlayerControlsThisCompany => version >= 1,
        Measure::CompanyBookValue
        | Measure::CompanyDebt
        | Measure::CompanyRevenue(Period::LifeToDate)
        | Measure::CompanyProfit(Period::LifeToDate) => version >= 2,
        Measure::CompanyCitiesConnected => version >= 3,
        Measure::Loads(Haul::Game | Haul::Company, _)
        | Measure::CargoLoads(Haul::Game | Haul::Company, _, _) => version >= 3,
        // The rest of the loads are by territory.
        Measure::Loads(..)
        | Measure::CargoLoads(..)
        | Measure::TerritoryRevenue(..)
        | Measure::CompanyHasAccess
        | Measure::TerritoryToTerritory { .. }
        | Measure::TerritoryToCity { .. } => version >= 4,
        Measure::CompanyIndustryProfit(_) => version >= 5,
        _ if of_money(measure) => version >= 8,
        Measure::CompanySpeed(..)
        | Measure::CompanyTrackMiles
        | Measure::CompanyTerritoriesConnected => version >= SPEEDS_SINCE,
        Measure::TrackPieces(_, part) => version >= SPEEDS_SINCE && of_our_track(part),
        _ if events::drawn_or_felt(measure) => version >= 6,
        _ if of_power(measure) => version >= RULES_COUNTING_POWER,
        _ => false,
    }
}

/// The first version that judges speeds, track and joined territories.
const SPEEDS_SINCE: u32 = 9;

/// Whether the track of this engine tells a part of a company's track. What is built has no
/// wire, and its bridges are not told apart; the railway a map starts with is counted as
/// the map has it.
fn of_our_track(part: TrackPart) -> bool {
    !matches!(part, TrackPart::Bridge | TrackPart::Ordinary)
}

/// Whether a game's facts have a measure since it has bonds, shares and a purse.
fn of_money(measure: Measure) -> bool {
    matches!(
        measure,
        Measure::PlayerCash
            | Measure::PlayerStockValue
            | Measure::PlayerNetWorth
            | Measure::CompanyTotalAssets
            | Measure::CompanyRevenue(Period::YearToDate)
            | Measure::CompanyProfit(Period::YearToDate)
    )
}

/// The end of a haul that a measure by territory counts at; `None` for one of
/// the whole game or company.
fn way(haul: Haul) -> Option<Way> {
    match haul {
        Haul::Game | Haul::Company => None,
        Haul::ToTerritory | Haul::ToTerritoryByCompany => Some(Way::To),
        Haul::FromTerritory | Haul::FromTerritoryByCompany => Some(Way::From),
    }
}

/// The human player and the company they run.
const PLAYER: Party = Party { id: 1, human: true };

/// A session's facts at a date: its own, or the one a period ends with.
struct At<'a> {
    session: &'a Session,
    version: u32,
    cities: &'a BTreeMap<i32, String>,
    territories: &'a [i32],
    start: u32,
    date: ScenarioDate,
    /// Where a rule that asks for a number at random gets it; `None` where one only
    /// looks.
    draws: Option<&'a std::cell::RefCell<crate::rng::SplitMix64>>,
}

impl Facts for At<'_> {
    fn start_year(&self) -> i32 {
        self.start as i32
    }

    fn date(&self) -> (i32, i32) {
        (self.date.year as i32, i32::from(self.date.month))
    }

    fn companies(&self) -> Vec<Party> {
        self.session.parties()
    }

    fn players(&self) -> Vec<Party> {
        self.session.player_parties()
    }

    fn chairman(&self, company: i32) -> Option<Party> {
        self.session.chairman_of(company)
    }

    fn knows_everybody(&self) -> bool {
        self.session.knows_everybody()
    }

    fn territories(&self) -> Vec<i32> {
        self.territories.to_vec()
    }

    fn value(&self, question: &Question) -> Option<i64> {
        if let Some(of_another) = self.session.of_a_rival(question) {
            return of_another;
        }
        if question.measure == Measure::Companies && self.session.knows_everybody() {
            return Some(self.session.parties().len() as i64);
        }
        if question.measure == Measure::Difficulty {
            return self.session.level.map(|level| i64::from(level.number()));
        }
        if question.measure == Measure::CompanyTrackPiecesBuildable {
            return Some(self.session.track_left? as i64);
        }
        if !measured(question.measure, self.version) {
            return None;
        }
        Some(match question.measure {
            Measure::CityToCity { by_company } => {
                let [from, to] = question.places.map(|id| self.cities.get(&id));
                let (from, to) = (from?, to?);
                let others = || !by_company && self.session.joined_by_others(from, to);
                i64::from(self.session.cities_joined(from, to) || others())
            }
            Measure::CompanyCitiesConnected => self.session.cities_connected() as i64,
            Measure::CompanyCash => self.session.player.cash as i64,
            Measure::CompanyBookValue => self.session.assets().book_value() as i64,
            // The bonds, and what the cash is overdrawn (`0x0042e821`).
            Measure::CompanyDebt => {
                let assets = self.session.assets();
                let overdrawn = self.session.has_money() && assets.cash < 0.0;
                (assets.bonds - if overdrawn { assets.cash } else { 0.0 }) as i64
            }
            Measure::CompanyTotalAssets => {
                let books = self.session.books()?;
                (books.assets(0)? - books.cash()) as i64
            }
            Measure::CompanyRevenue(Period::YearToDate) => self.session.books()?.revenue(0)? as i64,
            Measure::CompanyProfit(Period::YearToDate) => self.session.books()?.profit(0)? as i64,
            Measure::PlayerCash => self.session.purse()?.cash,
            Measure::PlayerStockValue => {
                let price = self.session.share_price_on(self.date)?;
                let others = self.session.stakes_worth(PLAYER.id);
                self.session.purse()?.stock(price) + others
            }
            Measure::PlayerNetWorth => {
                let price = self.session.share_price_on(self.date)?;
                let others = self.session.stakes_worth(PLAYER.id);
                self.session.purse()?.net_worth(price) + others
            }
            Measure::CompanyRevenue(_) => self.session.player.revenue as i64,
            Measure::CompanyProfit(_) => {
                (self.session.player.revenue - self.session.player.costs) as i64
            }
            Measure::Loads(haul, period) => self.loads(question, haul, None, period)?,
            Measure::CargoLoads(haul, period, _) => {
                self.loads(question, haul, Some(question.cargo?), period)?
            }
            Measure::TerritoryRevenue(haul, period) => {
                let territory = question.subject.territory?;
                self.session.paid_by(territory, way(haul)?, period)? as i64
            }
            Measure::CompanyIndustryProfit(period) => {
                self.session.industry_profit(period == Period::YearToDate)? as i64
            }
            Measure::GameElectricity(period) => self.session.power.of(None, period),
            Measure::CompanyElectricity(period) => self.session.power.of(Some(0), period),
            Measure::SeededArea => self.session.seeded()? as i64,
            Measure::StationsVisited => self.session.stations_visited()? as i64,
            Measure::Random(most) => {
                let mut draws = self.draws?.borrow_mut();
                i64::from(draws.between(1, i32::from(most)))
            }
            Measure::EconomyState => self.session.economy_state()? as i64,
            Measure::CompanySpeed(class, period) => self.session.speed(class, period)? as i64,
            // Two pieces to a mile, cut to whole ones (`0x0042a250`).
            Measure::CompanyTrackMiles => (self.session.track_pieces(None) / 2) as i64,
            Measure::CompanyTerritoriesConnected => self.session.territories_connected()? as i64,
            Measure::TrackPieces(owner, part) => {
                let land = match owner {
                    TrackOwner::Game | TrackOwner::Company => None,
                    TrackOwner::Territory | TrackOwner::CompanyInTerritory => {
                        self.session.land.as_ref()?;
                        Some(question.subject.territory?)
                    }
                };
                let stood = self.session.pieces_counted(owner, land);
                let all = stood.pieces;
                (match part {
                    TrackPart::All => all,
                    TrackPart::Single => all - stood.double - stood.transition,
                    TrackPart::NonElectric => all - stood.electric,
                    TrackPart::Double => stood.double,
                    TrackPart::Transition => stood.transition,
                    TrackPart::Electric => stood.electric,
                    TrackPart::Tunnel => stood.tunnel,
                    TrackPart::Overpass => stood.overpass,
                    _ => 0,
                }) as i64
            }
            Measure::CompanyHasAccess => {
                i64::from(self.session.has_access(question.subject.territory?)?)
            }
            // One end is the territory tested, the other the first place.
            Measure::TerritoryToTerritory { .. } => {
                let (one, other) = (question.subject.territory?, question.places[0]);
                let session = self.session;
                session.land.as_ref()?;
                // Not with itself, whatever is built in it.
                let joined = one != other
                    && session.stations_joined(
                        |station| session.stands_in(station, one),
                        |station| session.stands_in(station, other),
                    );
                i64::from(joined)
            }
            Measure::TerritoryToCity { .. } => {
                let (territory, city) = (question.subject.territory?, question.places[0]);
                let city = self.cities.get(&city)?;
                let session = self.session;
                session.land.as_ref()?;
                i64::from(session.stations_joined(
                    |station| session.stands_in(station, territory),
                    |station| station.serves.contains(city),
                ))
            }
            Measure::PlayerControlsAnyCompany | Measure::PlayerControlsThisCompany => {
                i64::from(self.session.company_lost().is_none())
            }
            _ => 1,
        })
    }
}

impl At<'_> {
    /// Loads as a measure counts them, whole ones.
    fn loads(
        &self,
        question: &Question,
        haul: Haul,
        cargo: Option<&[u8]>,
        period: Period,
    ) -> Option<i64> {
        let (place, loads) = match way(haul) {
            None => (None, self.session.hauled(cargo, period)?),
            Some(way) => {
                let territory = question.subject.territory?;
                let loads = self.session.hauled_by(territory, way, cargo, period)?;
                (Some((territory, way)), loads)
            }
        };
        let everybodys = matches!(haul, Haul::Game | Haul::ToTerritory | Haul::FromTerritory);
        let others = match everybodys {
            true => self.session.hauled_by_others(place, cargo, period),
            false => 0.0,
        };
        Some((loads + others) as i64)
    }
}

/// What a company owns, in dollars, and what it owes on its bonds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Assets {
    pub cash: f64,
    pub stations: f64,
    pub track: f64,
    pub trains: f64,
    pub industry: f64,
    pub bonds: f64,
}

impl Assets {
    /// Cash and assets less bonds, as the original's ledger adds them up
    /// (`0x00429c70`).
    pub fn book_value(&self) -> f64 {
        self.cash + self.stations + self.track + self.trains + self.industry - self.bonds
    }
}

/// How many of the player's latest trip receipts a session keeps.
pub const RECEIPT_LIMIT: usize = 64;

/// How many of the player's latest arrivals a session keeps, at the least.
pub const ARRIVALS_KEPT: usize = 1_024;

/// One of the player's trains came to a stop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arrival {
    pub tick: u64,
    pub train: usize,
    /// The station, by the number of [`Session::built_stations`].
    pub station: usize,
    /// What it was paid there for what it brought.
    pub dollars: f64,
}

/// What one completed player trip earned and cost: the same figures the
/// company was credited with, split into their parts (design: the trip
/// receipt, `docs/m9-client-ui.md`).
#[derive(Debug, Clone, PartialEq)]
pub struct TripReceipt {
    /// The train that made it.
    pub train: usize,
    /// The company's trip count after this trip: 1 for the first.
    pub trip: u64,
    /// The tick the trip arrived at.
    pub arrived_tick: u64,
    /// Ticks the trip took, dwell included.
    pub elapsed_ticks: u64,
    /// The first and last stops' labels.
    pub from: String,
    pub to: String,
    /// Ticks the train dwelt at the first stop.
    pub dwell_ticks: u64,
    /// Cars the fare was paid for.
    pub cars: usize,
    /// Track-world units travelled.
    pub distance: f64,
    /// Revenue credited: the fare per car times the cars, or what the goods
    /// brought, without what is for others.
    pub fare: f64,
    /// What of it went to the companies over whose track the train ran.
    pub others: f64,
    /// Operating cost of the elapsed ticks.
    pub tick_cost: f64,
    /// Operating cost of the distance.
    pub distance_cost: f64,
    /// The company's cash before and after the credit.
    pub cash_before: f64,
    pub cash_after: f64,
    /// What it carried to all of its stops, by cargo, and was paid for each. Empty
    /// for a trip with nothing aboard and in a game with declared fares.
    pub cargo: Vec<CargoLine>,
}

impl TripReceipt {
    /// Takes out what other companies had of it at its stops.
    fn without(&mut self, others: f64) {
        (self.others, self.fare) = (others, self.fare - others);
        self.cash_before += others;
    }

    /// Fare less both operating costs: the cash the trip changed.
    pub fn net(&self) -> f64 {
        self.fare - self.tick_cost - self.distance_cost
    }
}

/// The player's route, trip and stops as a build found them.
#[derive(Debug, Clone, PartialEq)]
struct ClearedRoute {
    /// What the build cost, which `RemoveLastBuild` pays back.
    paid: f64,
    route: Option<(Path, Schedule)>,
    train: Option<Train>,
    stops: Option<Vec<usize>>,
    /// What the train carried.
    aboard: Aboard,
}

/// A change to session state made during play, applied at the session's
/// current tick and kept with that tick (`docs/m9-client-ui.md`, section 5).
#[derive(Debug, Clone, PartialEq)]
pub enum SessionOrder {
    /// Raises the horizon to `months`, or removes it with `None`. Both the
    /// clock and the economy bounds move at once.
    SetHorizon { months: Option<u32> },
    /// Lays one declared track path (design section 4): validated against
    /// the session's terrain, site and network, then recorded. It clears
    /// the player's schedule: the train runs no further trip until an
    /// `AssignSchedule`. The trains of a game with several run on.
    BuildTrackPath(BuildTrackPath),
    /// Lays one declared track path as `BuildTrackPath` does, double, on another kind of
    /// bridge than wood, or with the tunnels and overpasses its way takes
    /// ([`crate::laying`]).
    LayTrack {
        path: BuildTrackPath,
        laying: Laying,
    },
    /// Lays a second track beside pieces of some stretches of the network as it is now,
    /// with the whole of every stone or steel bridge, tunnel and overpass they are on. What
    /// lies on wooden bridges stays single. `RemoveLastBuild` takes it back.
    DoubleTrack { stretches: Vec<Stretch> },
    /// Hangs a wire over the pieces of some stretches of the network as it is now that have
    /// none, with the whole of every bridge, tunnel and overpass they are on.
    /// `RemoveLastBuild` takes it back.
    Electrify { stretches: Vec<Stretch> },
    /// Binds a train to the chain its stops are on and runs it through the
    /// stops in order, each by the shortest way (design section 4, *Dispatch*). `stops` are station
    /// slots; the train dwells `dwell_ticks` at every stop but the last.
    AssignSchedule {
        train: usize,
        stops: Vec<usize>,
        dwell_ticks: u64,
    },
    /// Buys a train under the next id. In a game with several it joins the
    /// others and waits for its stops. Otherwise it replaces the player's one
    /// train (owner decision on #173): the current trip ends and the route is
    /// cleared, as a build clears it.
    BuyTrain {
        locomotive: String,
        cars: Vec<String>,
    },
    /// Retires a train, in a game with several: it goes with what it carries,
    /// and its value leaves the books. Nothing is paid back for it.
    RetireTrain { train: usize },
    /// Puts another locomotive before a train, in a game with several, wherever it is. It costs
    /// its whole price; the old one brings nothing. The stops and what is aboard stay.
    ReplaceLocomotive { train: usize, locomotive: String },
    /// Says what a train takes on, in a game with passengers, mail and troops: at all
    /// of its stops, or at one of its stations. It holds from its next loading on.
    ChooseCargo {
        train: usize,
        station: Option<usize>,
        cargo: CargoChoice,
    },
    /// Says how many cars a train leaves its stops with at the least, or one of its stations:
    /// it stands there until it has them. It holds from now on, also where it stands.
    WaitForCars {
        train: usize,
        station: Option<usize>,
        cars: usize,
    },
    /// Says how many cars a train leaves its stops with at the most, or one of its stations: 0
    /// to 8, whatever it was bought with. It holds from its next loading on.
    TakeCars {
        train: usize,
        station: Option<usize>,
        cars: usize,
    },
    /// Says with which cars that carry nothing a train leaves its stops, or one of its
    /// stations: a caboose and a dining car. Each takes the place of a loaded one. It holds
    /// from its next loading on.
    AddCars {
        train: usize,
        station: Option<usize>,
        extras: Extras,
    },
    /// Says who goes first where a train meets another, or stops it where it is, in a game
    /// with several trains. It holds from the next tick on.
    SetPriority { train: usize, priority: Priority },
    /// Chooses anew in a sandbox what is on sale, whether trains break down and whether towns
    /// change by themselves.
    SetSandbox(Sandbox),
    /// Founds the player's company before anything else, in place of the one that is proposed:
    /// what they put in and what the public does, its name or an empty one, and its emblem.
    FoundCompany {
        own: i64,
        outside: i64,
        name: String,
        emblem: u8,
    },
    /// Sends a train at once to another of its stops, by its place among them. What it has
    /// aboard loses by it ([`crate::carriage::Carriage::send_elsewhere`]).
    HeadFor { train: usize, stop: usize },
    /// Gives a train of its own a name, or with an empty one its number back. No rule asks
    /// for it.
    NameTrain { train: usize, name: String },
    /// Gives a station of the company's a name, or with an empty one that of its town back.
    /// No rule asks for it.
    NameStation { station: usize, name: String },
    /// Buys the right to build and run trains in a territory, for good.
    BuyAccess { territory: i32 },
    /// Buys an industry that stands on the map, by its number
    /// ([`IndustryView::works`]), at the price it has now.
    BuyIndustry { works: usize },
    /// Builds an industry of a type at a place. It is no build that
    /// `RemoveLastBuild` takes back: as in the original it can only be sold.
    BuildIndustry {
        kind: String,
        at: WorldPoint,
        heading: f64,
    },
    /// Sells an industry of the company's for half of what was paid.
    SellIndustry { works: usize },
    /// Upgrades an industry of the company's for money: it makes twice as much from then on.
    UpgradeIndustry { works: usize },
    /// Answers the choice that is open ([`Session::asked`]), with the number of an
    /// answer from 1. The game goes on where the choice stopped it.
    AnswerChoice { event: usize, answer: usize },
    /// Borrows, repays, issues or buys back stock, sets the dividend, goes bankrupt, or
    /// buys or sells shares for the player ([`crate::money`]).
    Deal(Deal),
    /// Takes down track of the company's, whoever laid it: the pieces of some stretches of
    /// the network as it is now, and the whole of every bridge and tunnel they are on. It
    /// costs money and nothing is paid back. No undo takes it back, nor anything built
    /// before it.
    TakeDownTrack { stretches: Vec<Stretch> },
    /// Takes down a station, whoever built it. Its track stays.
    TakeDownStation { station: usize },
    /// Takes down a service tower or a maintenance shed, by its place among the company's
    /// buildings: those of the railway the game began with, and those built or bought since.
    TakeDownService { building: usize },
    /// Takes down a building that nobody owns, by its number, for what it would cost to buy.
    TakeDownBuilding { building: usize },
    /// Builds a service tower or a maintenance shed beside track that is there: at the
    /// point `at` of path `path`, where trains that lack what it has stop for it. The
    /// building stands on one side of the line or, `flipped`, on the other.
    /// `RemoveLastBuild` takes it back.
    BuildService {
        serves: crate::services::Serves,
        path: usize,
        at: WorldPoint,
        flipped: bool,
    },
    /// Removes the last path still in the network (design section 4,
    /// *Laying track*, item 5): an order, not a truncation of the log. If
    /// the player has no route, the route and trip the build cleared come
    /// back as the build found them.
    RemoveLastBuild,
    /// Builds a station of the declared type at `at` turned by `heading`
    /// (milestone 10, claim C5): validated against the map, water and the
    /// footprints, then recorded. It costs nothing (declared) and clears no
    /// route.
    BuildStation { at: WorldPoint, heading: f64 },
    /// Builds a station as `BuildStation` does, but with its own track beside
    /// the building ([`crate::track::station_track`]), as the original's
    /// stations have. The player's track joins either end of it, and
    /// `RemoveLastBuild` takes the station back while nothing was built since.
    /// A larger one than small reaches further and costs more.
    BuildTracksideStation {
        at: WorldPoint,
        heading: f64,
        size: StationSize,
    },
    /// Makes a station of the company's larger, at the full price of the size it gets
    /// (`0x0040dc40`). It stays where it is, and an undo does not make it smaller again.
    EnlargeStation { station: usize, size: StationSize },
    /// Builds a station beside track that is there: at the point `at` of path
    /// `path`, the `path`-th built, where its trains will stop. The building
    /// stands on one side of the line or, `flipped`, on the other. The line
    /// stays as it is, and `RemoveLastBuild` takes the station back.
    BuildStationOnTrack {
        path: usize,
        at: WorldPoint,
        flipped: bool,
        size: StationSize,
    },
}

impl SessionOrder {
    /// The order's canonical text, as hashed in [`Session::state_line`].
    pub fn canonical(&self) -> String {
        match self {
            SessionOrder::SetHorizon { months } => {
                format!("set-horizon {}", horizon_text(*months))
            }
            SessionOrder::RemoveLastBuild => "remove-last-build".to_string(),
            SessionOrder::RetireTrain { train } => format!("retire-train {train}"),
            SessionOrder::ReplaceLocomotive { train, locomotive } => {
                format!("replace-locomotive {train} {locomotive}")
            }
            SessionOrder::TakeDownTrack { stretches } => {
                let mut text = format!("take-down-track {}", stretches.len());
                for Stretch { path, from, to } in stretches {
                    text.push_str(&format!(" {path}:{from}:{to}"));
                }
                text
            }
            SessionOrder::DoubleTrack { stretches } => {
                let mut text = format!("double-track {}", stretches.len());
                for Stretch { path, from, to } in stretches {
                    text.push_str(&format!(" {path}:{from}:{to}"));
                }
                text
            }
            SessionOrder::Electrify { stretches } => {
                let mut text = format!("electrify {}", stretches.len());
                for Stretch { path, from, to } in stretches {
                    text.push_str(&format!(" {path}:{from}:{to}"));
                }
                text
            }
            SessionOrder::LayTrack { path, laying } => {
                format!("lay-track {} {}", laying.canonical(), path_text(path))
            }
            SessionOrder::TakeDownStation { station } => format!("take-down-station {station}"),
            SessionOrder::TakeDownService { building } => {
                format!("take-down-service {building}")
            }
            SessionOrder::TakeDownBuilding { building } => {
                format!("take-down-building {building}")
            }
            SessionOrder::ChooseCargo {
                train,
                station,
                cargo,
            } => {
                let station = station.map_or("all".to_string(), |id| id.to_string());
                format!("choose-cargo {train} {station} {}", choice_text(cargo))
            }
            SessionOrder::WaitForCars {
                train,
                station,
                cars,
            } => {
                let station = station.map_or("all".to_string(), |id| id.to_string());
                format!("wait-for-cars {train} {station} {cars}")
            }
            SessionOrder::TakeCars {
                train,
                station,
                cars,
            } => {
                let station = station.map_or("all".to_string(), |id| id.to_string());
                format!("take-cars {train} {station} {cars}")
            }
            SessionOrder::AddCars {
                train,
                station,
                extras,
            } => {
                let station = station.map_or("all".to_string(), |id| id.to_string());
                format!("add-cars {train} {station} {}", extras.text())
            }
            SessionOrder::SetPriority { train, priority } => {
                format!("set-priority {train} {}", priority.word())
            }
            SessionOrder::SetSandbox(chosen) => SessionOrder::sandbox_text(chosen),
            SessionOrder::FoundCompany {
                own,
                outside,
                name,
                emblem,
            } => format!("found-company {own} {outside} {emblem} {}", escape(name)),
            SessionOrder::HeadFor { train, stop } => format!("head-for {train} {stop}"),
            SessionOrder::NameTrain { train, name } => {
                format!("name-train {train} {}", escape(name))
            }
            SessionOrder::NameStation { station, name } => {
                format!("name-station {station} {}", escape(name))
            }
            SessionOrder::BuyAccess { territory } => format!("buy-access {territory}"),
            SessionOrder::Deal(deal) => match deal {
                Deal::IssueBond => "issue-bond".to_string(),
                Deal::RepayBond(index) => format!("repay-bond {index}"),
                Deal::IssueShares => "issue-shares".to_string(),
                Deal::BuyBackShares => "buy-back-shares".to_string(),
                Deal::SetDividend(cents) => format!("set-dividend {cents}"),
                Deal::Bankruptcy => "declare-bankruptcy".to_string(),
                Deal::BuyShares(shares) => format!("buy-shares {shares}"),
                Deal::SellShares(shares) => format!("sell-shares {shares}"),
                Deal::BuySharesOf { company, shares } => {
                    format!("buy-shares-of {company} {shares}")
                }
                Deal::SellSharesOf { company, shares } => {
                    format!("sell-shares-of {company} {shares}")
                }
                Deal::OfferMerger { company, price } => format!("offer-merger {company} {price}"),
                Deal::BuyRailway { company } => format!("buy-railway {company}"),
                Deal::TakeOver { company } => format!("take-over {company}"),
            },
            SessionOrder::BuyIndustry { works } => format!("buy-industry {works}"),
            SessionOrder::SellIndustry { works } => format!("sell-industry {works}"),
            SessionOrder::UpgradeIndustry { works } => format!("upgrade-industry {works}"),
            SessionOrder::AnswerChoice { event, answer } => {
                format!("answer-choice {event} {answer}")
            }
            SessionOrder::BuildIndustry { kind, at, heading } => {
                let kind = escape(kind);
                format!("build-industry {kind} {} {} {heading}", at[0], at[1])
            }
            SessionOrder::BuildStationOnTrack {
                path,
                at,
                flipped,
                size,
            } => {
                let size = size.after();
                format!(
                    "build-station-on-track {path} {} {} {flipped}{size}",
                    at[0], at[1]
                )
            }
            SessionOrder::BuildService {
                serves,
                path,
                at,
                flipped,
            } => {
                let name = serves.name();
                format!("build-service {name} {path} {} {} {flipped}", at[0], at[1])
            }
            SessionOrder::EnlargeStation { station, size } => {
                format!("enlarge-station {station} {}", size.name())
            }
            SessionOrder::BuildTracksideStation { at, heading, size } => {
                let size = size.after();
                format!(
                    "build-trackside-station {} {} {heading}{size}",
                    at[0], at[1]
                )
            }
            SessionOrder::BuildStation { at, heading } => {
                format!("build-station {} {} {}", at[0], at[1], heading)
            }
            SessionOrder::BuyTrain { locomotive, cars } => {
                let mut text = format!("buy-train {} {}", escape(locomotive), cars.len());
                for car in cars {
                    text.push_str(&format!(" {}", escape(car)));
                }
                text
            }
            SessionOrder::AssignSchedule {
                train,
                stops,
                dwell_ticks,
            } => {
                let mut text = format!("assign-schedule {train} {}", stops.len());
                for stop in stops {
                    text.push_str(&format!(" {stop}"));
                }
                text.push_str(&format!(" {dwell_ticks}"));
                text
            }
            SessionOrder::BuildTrackPath(path) => format!("build-track-path {}", path_text(path)),
        }
    }
}

/// A path as the digest has it: coordinates in Rust's shortest round-trip form, which is
/// exact, so two paths that differ at all differ in the text.
fn path_text(path: &BuildTrackPath) -> String {
    let mut text = path.points.len().to_string();
    for point in &path.points {
        text.push_str(&format!(" {} {}", point[0], point[1]));
    }
    for join in path.joins {
        text.push(' ');
        text.push_str(&join_text(join));
    }
    text
}

/// A choice of cargo as the digest has it.
fn choice_text(choice: &CargoChoice) -> String {
    match choice {
        CargoChoice::AsItComes => "any".to_string(),
        CargoChoice::Goods => "goods".to_string(),
        CargoChoice::Express => "express".to_string(),
        CargoChoice::Named(names) => {
            let names: Vec<String> = names.iter().map(|name| escape(name)).collect();
            format!("named {} {}", names.len(), names.join(" "))
        }
        CargoChoice::Cars(cars) => {
            let cars = cars.iter().map(|car| choice_text(&car.for_all()));
            let cars: Vec<String> = cars.collect();
            format!("cars {} {}", cars.len(), cars.join(" "))
        }
    }
}

/// The saved chain's pieces in travel order with their world points: the
/// piece anchor `(+12, +16)`, which the path keeps as its first two values,
/// read as world `(x, z)` (`docs/m9-client-ui.md` section 2, item 7).
fn chain_points(path: &Path) -> Vec<(usize, WorldPoint)> {
    path.pieces
        .iter()
        .zip(&path.points)
        .map(|(piece, point)| (*piece, [point[0], point[1]]))
        .collect()
}

/// The movement path (declared) through the points `anchors` of a chain in
/// turn, each by the shortest way, and the anchors' offsets in it. Its points
/// are in world space as `[x, z, 0]`, so distance is 2D world distance. Saved
/// pieces keep their graph indices; a built vertex is `BUILT_PIECE_BASE` plus
/// its index among all committed vertices.
fn route_path(
    chain: &Chain,
    paths: &[Vec<WorldPoint>],
    anchors: &[usize],
    way_of: &dyn Fn(usize, usize) -> Option<Vec<usize>>,
) -> (Path, Vec<usize>) {
    let mut way = vec![anchors[0]];
    let mut stops = vec![0];
    for pair in anchors.windows(2) {
        let leg = way_of(pair[0], pair[1]).expect("a chain hangs together");
        way.extend(&leg[1..]);
        stops.push(way.len() - 1);
    }
    let (pieces, points) = way_points(chain, paths, &way);
    let path = Path::from_points(pieces, points).expect("a way has points");
    (path, stops)
}

/// The piece ids and the points of a way over a chain.
fn way_points(
    chain: &Chain,
    paths: &[Vec<WorldPoint>],
    way: &[usize],
) -> (Vec<usize>, Vec<[f64; 3]>) {
    let offsets: Vec<usize> = paths
        .iter()
        .scan(0, |total, points| {
            let offset = *total;
            *total += points.len();
            Some(offset)
        })
        .collect();
    let pieces = way
        .iter()
        .map(|&index| match &chain.points[index].0 {
            ChainPoint::Saved { piece } => *piece,
            ChainPoint::Built { path, vertex } => BUILT_PIECE_BASE + offsets[*path] + vertex,
        })
        .collect();
    let points = way
        .iter()
        .map(|&index| chain.points[index].1)
        .map(|at| [at[0], at[1], 0.0])
        .collect();
    (pieces, points)
}

/// A join's canonical text.
fn join_text(join: Option<Join>) -> String {
    match join {
        None => "free".to_string(),
        Some(Join::ChainEnd { piece, chain }) => format!("chain-end:{piece}:{chain}"),
        Some(Join::Station { station, point }) => format!("station:{station}:{point}"),
        Some(Join::CommittedEnd { path, end }) => format!("committed:{path}:{end}"),
        Some(Join::Branch { path }) => format!("branch:{path}"),
        Some(Join::Another { company }) => format!("another:{company}"),
    }
}

/// An applied order and the session tick it was applied at.
#[derive(Debug, Clone, PartialEq)]
pub struct TimedOrder {
    pub at_tick: u64,
    pub order: SessionOrder,
}

/// Why a session order was refused. A refused order changes nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum Refusal {
    /// `SetHorizon` must raise the months the session may run: a month count
    /// above the current one, or none (unbounded, up to `u32::MAX` months)
    /// while a lower bound is in force.
    HorizonNotRaised {
        current: Option<u32>,
        requested: Option<u32>,
    },
    /// `BuildTrackPath` was refused by the track model, for the named reason.
    Track(TrackRefusal),
    /// `AssignSchedule` was refused, for the named reason.
    Dispatch(DispatchRefusal),
    /// `RemoveLastBuild` was refused, for the named reason.
    Undo(UndoRefusal),
    /// `BuyTrain` was refused, for the named reason.
    Buy(BuyRefusal),
    /// `BuildStation` was refused, for the named reason.
    Station(StationRefusal),
    /// `RetireTrain` or `SetPriority` was refused, for the named reason.
    Retire(RetireRefusal),
    /// `ReplaceLocomotive` was refused, for the named reason.
    Replace(ReplaceRefusal),
    /// `SetSandbox` was refused, for the named reason.
    Sandbox(SandboxRefusal),
    /// `FoundCompany` was refused, for the named reason.
    Founding(FoundingRefusal),
    /// `HeadFor` was refused, for the named reason.
    Head(HeadRefusal),
    /// `NameTrain` or `NameStation` was refused, for the named reason.
    Name(NameRefusal),
    /// Something was not taken down, for the named reason.
    TakeDown(TakeDownRefusal),
    /// No second track was laid, for the named reason.
    Double(DoubleRefusal),
    /// No wire was hung, for the named reason.
    Wire(WireRefusal),
    /// `ChooseCargo`, `WaitForCars`, `TakeCars` or `AddCars` was refused, for the named reason.
    Cargo(CargoRefusal),
    /// `BuyAccess` was refused, for the named reason.
    Access(AccessRefusal),
    /// An order for an industry was refused, for the named reason.
    Industry(IndustryRefusal),
    /// A choice is open and the order was not its answer, or the answer was refused.
    Choice(ChoiceRefusal),
    /// A deal with bonds or shares was refused, for the named reason.
    Money(MoneyRefusal),
    /// The player runs no company any more, and nobody takes their orders for one.
    NoCompany,
}

impl Refusal {
    /// The reason's name, as the message area shows it: the track model's
    /// own for a refused build, otherwise the order's reason.
    pub fn name(&self) -> &'static str {
        match self {
            Refusal::HorizonNotRaised { .. } => "HorizonNotRaised",
            Refusal::NoCompany => "NoCompany",
            Refusal::Track(reason) => reason.name(),
            Refusal::Dispatch(reason) => reason.name(),
            Refusal::Undo(reason) => reason.name(),
            Refusal::Buy(reason) => reason.name(),
            Refusal::Station(reason) => reason.name(),
            Refusal::Retire(reason) => reason.name(),
            Refusal::Replace(reason) => reason.name(),
            Refusal::Sandbox(reason) => reason.name(),
            Refusal::Founding(reason) => reason.name(),
            Refusal::Head(reason) => reason.name(),
            Refusal::Name(reason) => reason.name(),
            Refusal::TakeDown(reason) => reason.name(),
            Refusal::Double(reason) => reason.name(),
            Refusal::Wire(reason) => reason.name(),
            Refusal::Cargo(reason) => reason.name(),
            Refusal::Access(reason) => reason.name(),
            Refusal::Industry(reason) => reason.name(),
            Refusal::Choice(reason) => reason.name(),
            Refusal::Money(reason) => reason.name(),
        }
    }
}

/// Checks a `BuyTrain` as [`Session::apply`] would: the M6 name rules
/// (`orders-v1.md`), the locomotive first, then the cars in order. It
/// depends on nothing in the session.
pub fn check_purchase(locomotive: &str, cars: &[String]) -> Result<(), BuyRefusal> {
    if !clean_name(locomotive) {
        return Err(BuyRefusal::BadLocomotiveName);
    }
    if let Some(index) = cars.iter().position(|car| !clean_name(car)) {
        return Err(BuyRefusal::BadCarName { index });
    }
    Ok(())
}

/// Why a `BuyTrain` was refused: the M6 name rules (`orders-v1.md`), in the
/// order the session checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuyRefusal {
    /// The locomotive's name is empty or has a control character.
    BadLocomotiveName,
    /// Car `index`'s name is empty or has a control character.
    BadCarName { index: usize },
    /// The installation names no price for the locomotive. Only in a game
    /// with costs, as the next.
    NoPrice,
    /// The company cannot pay for the train.
    TooExpensive(Shortfall),
    /// The locomotive is not sold at this date, or not on this map. Only in a game
    /// with a market, as the next.
    NotOnSale,
    /// It needs electric track, and no track here is.
    NoElectricTrack,
    /// The scenario lets nobody buy trains.
    Barred,
}

impl BuyRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            BuyRefusal::BadLocomotiveName => "BadLocomotiveName",
            BuyRefusal::BadCarName { .. } => "BadCarName",
            BuyRefusal::NoPrice => "NoPrice",
            BuyRefusal::TooExpensive(_) => "TrainTooExpensive",
            BuyRefusal::NotOnSale => "NotOnSale",
            BuyRefusal::NoElectricTrack => "NoElectricTrack",
            BuyRefusal::Barred => "TrainsBarred",
        }
    }
}

/// Why a `RetireTrain` was refused, in the order the session checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RetireRefusal {
    /// The game has one train at a time, which a purchase replaces.
    OneTrain,
    /// The company has no such train.
    UnknownTrain { train: usize },
    /// The scenario lets nobody retire trains (`RT3.lng` 2571).
    Barred,
}

impl RetireRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            RetireRefusal::OneTrain => "OneTrain",
            RetireRefusal::UnknownTrain { .. } => "UnknownTrain",
            RetireRefusal::Barred => "RetiringBarred",
        }
    }
}

/// Why a `HeadFor` was refused, in the order the session checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeadRefusal {
    /// The game has one train at a time.
    OneTrain,
    /// The company has no such train.
    UnknownTrain { train: usize },
    /// It has no stops, or no way to them.
    NoStops,
    /// It has only so many.
    UnknownStop { stop: usize, count: usize },
    /// It goes there already.
    BoundForIt,
    /// It stands there.
    StandsThere,
    /// No track leads there from where it is, or no wire hangs over it.
    NoWay,
}

impl HeadRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            HeadRefusal::OneTrain => "OneTrain",
            HeadRefusal::UnknownTrain { .. } => "UnknownTrain",
            HeadRefusal::NoStops => "NoStops",
            HeadRefusal::UnknownStop { .. } => "UnknownStop",
            HeadRefusal::BoundForIt => "BoundForIt",
            HeadRefusal::StandsThere => "StandsThere",
            HeadRefusal::NoWay => "NoWay",
        }
    }
}

/// Why a `ReplaceLocomotive` was refused, in the order the session checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplaceRefusal {
    /// The game has one train at a time, which a purchase replaces.
    OneTrain,
    /// The company has no such train.
    UnknownTrain { train: usize },
    /// The scenario lets nobody replace locomotives (`RT3.lng` 2570).
    Barred,
    /// It has broken down or crashed (`RT3.lng` 594).
    BrokenDown { train: usize },
    /// The new one cannot be bought.
    Buy(BuyRefusal),
    /// It needs electric track, and the train's way is not all of it. Declared: the
    /// original's would stand without a way.
    NoElectricTrack,
}

impl ReplaceRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            ReplaceRefusal::OneTrain => "OneTrain",
            ReplaceRefusal::UnknownTrain { .. } => "UnknownTrain",
            ReplaceRefusal::Barred => "ReplacingBarred",
            ReplaceRefusal::BrokenDown { .. } => "BrokenDown",
            ReplaceRefusal::Buy(reason) => reason.name(),
            ReplaceRefusal::NoElectricTrack => "NoElectricTrack",
        }
    }
}

/// Why a `RemoveLastBuild` was refused, in the order the session checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoRefusal {
    /// No path is left in the network. Added to the design's reasons.
    NothingToRemove,
    /// The train's dispatched route runs along the last path (design
    /// section 4, `RT3.lng` 423).
    TrainOnTrack { train: usize },
}

impl UndoRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            UndoRefusal::NothingToRemove => "NothingToRemove",
            UndoRefusal::TrainOnTrack { .. } => "TrainOnTrack",
        }
    }
}

/// Why an `AssignSchedule` was refused (design section 4, *Dispatch*), in
/// the order the session checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchRefusal {
    /// The player's one train has another id: 0 at boot, the next after
    /// each `BuyTrain`.
    UnknownTrain { train: usize },
    /// A schedule needs at least two stops.
    TooFewStops { count: usize },
    /// The station is on no chain of the session's track.
    StopNotOnChain { station: usize },
    /// The station is on another chain than the first stop's.
    StopsOnDifferentChains { station: usize },
    /// Stop `index` is at the same point as the stop before it.
    RepeatedStop { index: usize },
    /// The way runs through a territory the company has no rights in.
    NoRights(NoRights),
    /// The locomotive is electric, and a part of the way has no wire.
    NoElectricTrack,
}

impl DispatchRefusal {
    /// The reason's name, as the message area shows it.
    pub fn name(&self) -> &'static str {
        match self {
            DispatchRefusal::UnknownTrain { .. } => "UnknownTrain",
            DispatchRefusal::TooFewStops { .. } => "TooFewStops",
            DispatchRefusal::StopNotOnChain { .. } => "StopNotOnChain",
            DispatchRefusal::StopsOnDifferentChains { .. } => "StopsOnDifferentChains",
            DispatchRefusal::RepeatedStop { .. } => "RepeatedStop",
            DispatchRefusal::NoRights(_) => "TrainNoRights",
            DispatchRefusal::NoElectricTrack => "TrainNoElectricTrack",
        }
    }
}

/// Declared: the movement-path id of a built vertex is this base plus the
/// vertex's index among all committed vertices, in commit order. Saved
/// pieces keep their graph indices, which are far below it.
pub const BUILT_PIECE_BASE: usize = 1_000_000;

/// A saved station on the saved chain: its station-record slot, a label,
/// and the graph piece its decoded track link names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StationAttachment {
    pub slot: usize,
    pub label: String,
    pub piece: usize,
}

/// Where a station is on the session's chains: chain index and point index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StationPlace {
    pub station: usize,
    pub chain: usize,
    pub point: usize,
}

/// Why a replay failed. `index` names the order (`None`: the end tick).
#[derive(Debug, Clone, PartialEq)]
pub enum ReplayError {
    /// The tick is before the session's tick: replay only steps forward.
    Backwards {
        index: Option<usize>,
        at_tick: u64,
        tick: u64,
    },
    /// The horizon stopped the clock at `tick`, before `at_tick`.
    HorizonReached {
        index: Option<usize>,
        at_tick: u64,
        tick: u64,
    },
    /// A choice stopped the clock before `at_tick`, and no order answers it.
    ChoiceOpen {
        index: Option<usize>,
        at_tick: u64,
        event: usize,
    },
    /// The order was refused at its tick.
    Refused { index: usize, refusal: Refusal },
}

impl Session {
    /// Builds the session and starts the player's first trip at tick 0.
    pub fn new(
        world: World,
        path: Path,
        schedule: Schedule,
        consist: Consist,
        rules: SessionRules,
    ) -> Option<Session> {
        if rules.ticks_per_month == 0
            || rules.months == 0
            || rules.policy.interval_ticks == 0
            || !rules.company.valid()
        {
            return None;
        }
        let economy_rules = ModelRules {
            ticks_per_month: rules.ticks_per_month,
            ..ModelRules::default()
        };
        let economy = Economy::new(&world, economy_rules, rules.seed);
        let player = Company::new("player", rules.company.initial_cash);
        let competitor = Company::new("competitor", rules.company.initial_cash);
        let player_train = Train::new(consist.clone(), schedule.clone(), path.clone())?;
        let chain = chain_points(&path);
        let player_route = Some((path.clone(), schedule.clone()));
        let player_consist = Some(consist.clone());
        Some(Session {
            world,
            path: Some(path),
            schedule: Some(schedule),
            consist: Some(consist),
            start: None,
            saved_calendar: None,
            saved_economy: [0; 2],
            objective: None,
            scenario: None,
            rules_state: rules::State::default(),
            outcome: Outcome::Pending,
            rules,
            economy,
            player,
            competitor,
            player_train: Some(player_train),
            competitor_train: None,
            player_next_start: 0,
            competitor_next_start: rules.policy.start_tick,
            tick: 0,
            horizon_months: Some(rules.months),
            placed: 0,
            orders: Vec::new(),
            orders_text: String::new(),
            site: TrackSite::default(),
            live_site: TrackSite::default(),
            places: Vec::new(),
            stations: Vec::new(),
            names: Names::default(),
            start_distance: 0.0,
            chain,
            network: Network::default(),
            attachments: Vec::new(),
            boot_digest: OnceLock::new(),
            goes_on: None,
            before: None,
            player_route,
            player_stops: None,
            cleared: Vec::new(),
            prices: None,
            open_water: None,
            rivers: None,
            water_by_table: false,
            steep_ground: false,
            obstacles: None,
            shared_track: false,
            angles: Angles::default(),
            offers: None,
            weather: None,
            first_weather: None,
            others_seen: 0,
            numbers: 0,
            serviced: false,
            trains_leave: false,
            empties_go_on: false,
            player_consist,
            player_train_id: 0,
            receipts: Vec::new(),
            arrivals: Default::default(),
            carriage: None,
            fleet: None,
            land: None,
            industry: None,
            power: Default::default(),
            seeding: None,
            seats: None,
            trade: None,
            events: None,
            money: None,
            pulling: None,
            track_left: None,
            track_owed: 0,
            build_bars: BuildBars::default(),
            moved: [0.0; 2],
            ended: None,
            standing: None,
            without_way: 0,
            without_works: 0,
            kept: None,
            aside: Aside::default(),
            rivals: None,
            level: None,
            sandbox: None,
            guest: None,
            grown: None,
            lost: None,
        })
    }

    /// Starts a session from a map with no save (milestone 10, claim C4):
    /// the world and the economy as the map gives them, the calendar at the
    /// scenario's start year, the player's company with `rules`' cash, and no
    /// track, station or train. The player has no route and no consist until
    /// a `BuyTrain`; no competitor runs, as it has no path.
    pub fn from_map(world: World, start_year: u32, rules: SessionRules) -> Option<Session> {
        if rules.ticks_per_month == 0
            || rules.months == 0
            || rules.policy.interval_ticks == 0
            || !rules.company.valid()
            || !(1..=9999).contains(&start_year)
        {
            return None;
        }
        let economy_rules = ModelRules {
            ticks_per_month: rules.ticks_per_month,
            ..ModelRules::default()
        };
        let economy = Economy::new(&world, economy_rules, rules.seed);
        Some(Session {
            world,
            path: None,
            schedule: None,
            consist: None,
            start: Some(ScenarioStart { year: start_year }),
            saved_calendar: None,
            saved_economy: [0; 2],
            objective: None,
            scenario: None,
            rules_state: rules::State::default(),
            outcome: Outcome::Pending,
            rules,
            economy,
            player: Company::new("player", rules.company.initial_cash),
            competitor: Company::new("competitor", rules.company.initial_cash),
            player_train: None,
            competitor_train: None,
            player_next_start: 0,
            competitor_next_start: rules.policy.start_tick,
            tick: 0,
            horizon_months: Some(rules.months),
            placed: 0,
            orders: Vec::new(),
            orders_text: String::new(),
            site: TrackSite::default(),
            live_site: TrackSite::default(),
            places: Vec::new(),
            stations: Vec::new(),
            names: Names::default(),
            start_distance: 0.0,
            chain: Vec::new(),
            network: Network::default(),
            attachments: Vec::new(),
            boot_digest: OnceLock::new(),
            goes_on: None,
            before: None,
            player_route: None,
            player_stops: None,
            cleared: Vec::new(),
            prices: None,
            open_water: None,
            rivers: None,
            water_by_table: false,
            steep_ground: false,
            obstacles: None,
            shared_track: false,
            angles: Angles::default(),
            offers: None,
            weather: None,
            first_weather: None,
            others_seen: 0,
            numbers: 0,
            serviced: false,
            trains_leave: false,
            empties_go_on: false,
            player_consist: None,
            player_train_id: 0,
            receipts: Vec::new(),
            arrivals: Default::default(),
            carriage: None,
            fleet: None,
            land: None,
            industry: None,
            power: Default::default(),
            seeding: None,
            seats: None,
            trade: None,
            events: None,
            money: None,
            pulling: None,
            track_left: None,
            track_owed: 0,
            build_bars: BuildBars::default(),
            moved: [0.0; 2],
            ended: None,
            standing: None,
            without_way: 0,
            without_works: 0,
            kept: None,
            aside: Aside::default(),
            rivals: None,
            level: None,
            sandbox: None,
            guest: None,
            grown: None,
            lost: None,
        })
    }

    /// What a map start declared, or `None` for a save-backed session.
    pub fn scenario_start(&self) -> Option<ScenarioStart> {
        self.start
    }

    /// Declares the scenario's objective, a boot input like the places: on a
    /// map start, before any order, with deadlines that do not run backwards
    /// and fall after the start year. The scenario ends with the bronze
    /// year, and the session finishes there.
    pub fn with_objective(mut self, objective: Objective) -> Option<Session> {
        let start = self.start?;
        if !self.orders.is_empty()
            || !(start.year <= objective.gold
                && objective.gold <= objective.silver
                && objective.silver <= objective.bronze)
            || objective.bronze >= 9999
        {
            return None;
        }
        self.objective = Some(objective);
        self.boot_digest.take();
        Some(self)
    }

    /// The scenario's objective, if it has one.
    pub fn objective(&self) -> Option<&Objective> {
        self.objective.as_ref()
    }

    /// Goes by the platform's own sines and angles, a boot input: before any order, or `None`.
    /// So did every game that was begun before there were ours (#757).
    pub fn with_platform_angles(mut self) -> Option<Session> {
        if !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.angles = Angles::Platform;
        Some(self)
    }

    /// Whose sines and angles it goes by.
    pub fn angles(&self) -> Angles {
        self.angles
    }

    /// Judges the session by the map's own rules, a boot input like the places:
    /// on a map start, before any order, in place of an objective. The events
    /// of the scenario's start are evaluated at once.
    pub fn with_rules(mut self, scenario: ScenarioRules) -> Option<Session> {
        self.start?;
        if !self.orders.is_empty() || self.tick != 0 || self.objective.is_some() {
            return None;
        }
        self.scenario = Some(Box::new(scenario));
        self.count_speeds();
        self.boot_digest.take();
        self.start_rules();
        Some(self)
    }

    /// The map's own rules, for a session judged by them. A sandbox is not.
    pub fn scenario_rules(&self) -> Option<&ScenarioRules> {
        self.scenario.as_deref().filter(|_| self.looks_at_events())
    }

    /// The number of the game: the same one, with the same start and orders, is the same game.
    pub fn seed(&self) -> u64 {
        self.rules.seed
    }

    /// What the map's own rules have done so far.
    pub fn rules_state(&self) -> &rules::State {
        &self.rules_state
    }

    /// Whether the session can answer everything a verdict of its rules hangs
    /// on. A verdict that cannot be answered is never given.
    pub fn can_judge(&self, verdict: Verdict) -> bool {
        self.scenario_rules().is_some_and(|scenario| {
            let known = |measure, cargo: Option<&[u8]>| {
                let ever = Period::LifeToDate;
                measure == Measure::Difficulty && self.level.is_some()
                    || measured(measure, scenario.version)
                        && match measure {
                            Measure::Loads(haul, _) | Measure::CargoLoads(haul, ..) => {
                                match way(haul) {
                                    None => self.hauled(cargo, ever).is_some(),
                                    Some(way) => self.hauled_by(0, way, cargo, ever).is_some(),
                                }
                            }
                            Measure::TerritoryRevenue(..) => {
                                self.paid_by(0, Way::To, ever).is_some()
                            }
                            Measure::CompanyHasAccess
                            | Measure::TerritoryToTerritory { .. }
                            | Measure::TerritoryToCity { .. } => self.land.is_some(),
                            Measure::CompanyIndustryProfit(_) => self.industry.is_some(),
                            Measure::SeededArea | Measure::StationsVisited => {
                                self.seeding.is_some()
                            }
                            _ if of_power(measure) => self.industry.is_some(),
                            Measure::CompanySpeed(class, _) => self.speed(class, ever).is_some(),
                            Measure::CompanyTerritoriesConnected => self.land.is_some(),
                            Measure::TrackPieces(owner, _) => {
                                matches!(owner, TrackOwner::Game | TrackOwner::Company)
                                    || self.land.is_some()
                            }
                            _ if events::drawn_or_felt(measure) => self.has_events(),
                            _ if of_money(measure) => self.has_money(),
                            _ => true,
                        }
            };
            if self.has_events() {
                let everybody = self.knows_everybody();
                let known = |measure, cargo: Option<&[u8]>| {
                    known(measure, cargo) || (measure == Measure::Companies && everybody)
                };
                (scenario.rules).answerable_among(verdict, known, everybody)
            } else {
                scenario.rules.answerable(verdict, known)
            }
        })
    }

    /// The name of a city by the number the rules have for it.
    fn city(&self, id: i32) -> Option<&str> {
        let name = self.scenario.as_ref()?.cities.get(&id)?;
        Some(name.as_str())
    }

    /// How each condition of a verdict of the rules stands now.
    pub fn standing(&self, verdict: Verdict) -> Vec<Standing<'_>> {
        let (Some(scenario), Some(start), Some(date)) =
            (self.scenario_rules(), self.start, self.date())
        else {
            return Vec::new();
        };
        let facts = At {
            session: self,
            version: scenario.version,
            cities: &scenario.cities,
            territories: &scenario.territories,
            start: start.year,
            date,
            draws: None,
        };
        scenario.rules.standing(verdict, &facts, &self.rules_state)
    }

    /// How each condition of one of the map's events stands now, for everybody and every place
    /// it is tested for ([`rules::Rules::standing_of`]).
    pub fn standing_of(&self, event: usize) -> Vec<Vec<Standing<'_>>> {
        let (Some(scenario), Some(start), Some(date)) =
            (self.scenario_rules(), self.start, self.date())
        else {
            return Vec::new();
        };
        let facts = At {
            session: self,
            version: scenario.version,
            cities: &scenario.cities,
            territories: &scenario.territories,
            start: start.year,
            date,
            draws: None,
        };
        let rules = &scenario.rules;
        rules.standing_of(event, &facts, &self.rules_state)
    }

    /// Whether two different stations, one serving each city, hang together
    /// by track (`0x004815d0`): no train is needed.
    pub fn cities_joined(&self, from: &str, to: &str) -> bool {
        let serves = |station: &BuiltStation, city: &str| station.serves.iter().any(|s| s == city);
        self.stations_joined(
            |station| serves(station, from),
            |station| serves(station, to),
        )
    }

    /// Whether a station of the one kind hangs together by track with another
    /// one, of the other kind.
    fn stations_joined(
        &self,
        from: impl Fn(&BuiltStation) -> bool,
        to: impl Fn(&BuiltStation) -> bool,
    ) -> bool {
        if self.shared_track {
            return self.joined_over_all(shared::Asked::Own, from, to);
        }
        self.rails().joined(from, to)
    }

    /// How many cities have a station that hangs together by track with one
    /// that serves another city and not this one (`0x00422850`).
    pub fn cities_connected(&self) -> usize {
        self.connected_cities().len()
    }

    /// Their names, in the map's order.
    pub fn connected_cities(&self) -> Vec<String> {
        if self.shared_track {
            return self.connected_over_all(None);
        }
        self.rails().connected(&self.places)
    }

    fn start_rules(&mut self) {
        self.rules_state = rules::State::default();
        (self.grown, self.lost) = (None, None);
        if let Some(land) = &mut self.land {
            land.access = land.map.at_the_founding();
        }
        self.seat_the_first();
        if let Some(trade) = &mut self.trade {
            trade.effects = Effects::default();
        }
        self.restart_events();
        self.restart_money();
        self.restart_seeding();
        self.restart_track_limit();
        self.restart_offers();
        self.weather = self.first_weather.clone();
        self.take_up_counts();
        self.stand_railway();
        self.restart_rivals();
        let goes_on = self.go_on_with_the_scenario();
        let date = self.date();
        let triggers = [Trigger::ScenarioStart, Trigger::CompanyStarted].into_iter();
        // Those of the start came before the save, and so did the company's where it has one.
        let triggers = triggers.skip(match (goes_on, self.founds_a_company()) {
            (false, _) => 0,
            (true, Some(_)) => 1,
            (true, None) => 2,
        });
        self.go_through(triggers.map(|trigger| Moment::Judge {
            trigger,
            date,
            day: 1,
        }));
    }

    /// Evaluates the rules of a moment, whose date is `date`, in a game made before
    /// the maps' news and choices ([`Session::go_through`] has the others). Of what an event
    /// changes beyond the rules' own variables, the right to a territory is
    /// given or taken once the moment is over (`0x00431b20`, effect 3), in a game
    /// that has territories, and what it does to the market in a game that has one.
    /// The rest is not applied yet.
    fn judge(&mut self, trigger: Trigger, date: Option<ScenarioDate>) {
        if self.outcome != Outcome::Pending {
            return;
        }
        let (Some(scenario), Some(start), Some(date)) = (self.scenario.take(), self.start, date)
        else {
            return;
        };
        let mut state = std::mem::take(&mut self.rules_state);
        let facts = At {
            session: self,
            version: scenario.version,
            cities: &scenario.cities,
            territories: &scenario.territories,
            start: start.year,
            date,
            draws: None,
        };
        let fired = scenario.rules.evaluate(trigger, &facts, &mut state);
        if let Some(land) = self.land.as_mut().filter(|_| scenario.version >= 4) {
            for change in fired.iter().flat_map(|event| &event.changes) {
                let ends = change.lasts.is_some();
                let (Action::TerritoryAccess, Some(_), Some(territory), false) = (
                    change.action,
                    change.subject.company,
                    change.subject.territory,
                    ends,
                ) else {
                    continue;
                };
                // Declared: a right that only a choice would give back is not
                // taken, or the scenario could not be won.
                if change.value == 0 && scenario.rules.given_by_choice(territory) {
                    continue;
                }
                let held = usize::try_from(territory).ok();
                if let Some(held) = held.and_then(|id| land.access.get_mut(id)) {
                    *held = change.value != 0;
                }
            }
        }
        if let Some(trade) = &mut self.trade {
            for change in fired.iter().flat_map(|event| &event.changes) {
                trade.effects.take(change);
            }
        }
        self.rules_state = state;
        self.settle_outcome(date);
        self.scenario = Some(scenario);
    }

    /// How the objective or the rules stand.
    pub fn outcome(&self) -> Outcome {
        self.outcome
    }

    /// Has the economy go on as it is driven in the save, and as it is still felt
    /// ([`rt3_kit::trade::economy_driven`]): a boot input, before the events.
    pub fn with_saved_economy(mut self, driven: [i32; 2]) -> Option<Session> {
        self.saved_calendar.filter(|_| self.events.is_none())?;
        self.saved_economy = driven;
        Some(self)
    }

    /// Uses an original save's clock as the starting point for the session.
    pub fn with_saved_calendar(mut self, calendar: Calendar) -> Option<Session> {
        let start = self.start?;
        if self.tick != 0
            || !self.orders.is_empty()
            || self.saved_calendar.is_some()
            || start.year != u32::from(calendar.start.year)
            || calendar.current.absolute_minute()? != calendar.minutes
        {
            return None;
        }
        self.saved_calendar = Some(calendar);
        self.boot_digest.take();
        Some(self)
    }

    /// The original calendar minute, where the game has a scenario clock.
    pub fn calendar_minute(&self) -> Option<u64> {
        let start = self.start?;
        let began = self.saved_calendar.map_or(
            u64::from(start.year) * 12 * MONTH_MINUTES as u64,
            |calendar| u64::from(calendar.minutes),
        );
        let ticks_per_month = u64::from(self.rules.ticks_per_month);
        let elapsed = self.tick / ticks_per_month * MONTH_MINUTES as u64
            + self.tick % ticks_per_month * MONTH_MINUTES as u64 / ticks_per_month;
        Some(began + elapsed)
    }

    /// The tick phase of the saved clock in its first month.
    fn saved_month_phase(&self) -> u64 {
        self.saved_calendar.map_or(0, |calendar| {
            let minute = u64::from(calendar.minutes) % MONTH_MINUTES as u64;
            minute * u64::from(self.rules.ticks_per_month) / MONTH_MINUTES as u64
        })
    }

    /// Gives the game weather, a boot input: with a calendar, before any order, or `None`.
    /// A save's goes on from the spell it has; that of a new game has gone on for the years
    /// that ran before it.
    pub fn with_weather(mut self, saved: Option<Spell>) -> Option<Session> {
        /// Of the seed's streams, the weather's.
        const STREAM: u64 = 0x7765_6174_6865_7231;
        let started = !self.orders.is_empty() || self.tick != 0;
        let now = self.calendar_minute().filter(|_| !started)?;
        let seed = self.rules.seed ^ STREAM;
        let freight = self.freight();
        let slow = freight.as_ref().is_some_and(|one| one.has_slow_date());
        let once = freight.as_ref().is_some_and(|one| one.is_made_once());
        drop(freight);
        let year = i32::try_from(self.start?.year).ok()?;
        let weather = match saved {
            Some(spell) => Weather::from_save(seed, year, slow, now as i64, spell),
            // Where cargo is made once a year runs before the game, and else three.
            None => Weather::new(seed, year, if once { 1 } else { 3 }, slow),
        };
        self.first_weather = Some(Box::new(weather));
        self.weather = self.first_weather.clone();
        self.boot_digest.take();
        Some(self)
    }

    /// The weather, in a game where it slows trains.
    pub fn weather(&self) -> Option<&Weather> {
        self.weather.as_deref()
    }

    fn pass_the_weather(&mut self) {
        let Some(now) = self.calendar_minute() else {
            return;
        };
        if let Some(weather) = &mut self.weather {
            let passed = now as i64 - weather.now();
            weather.pass(passed);
        }
    }

    /// The scenario's date at the completed month boundary.
    pub fn date(&self) -> Option<ScenarioDate> {
        let start = self.start?;
        let (year, month) = self.saved_calendar.map_or((start.year, 1), |calendar| {
            (u32::from(calendar.current.year), calendar.current.month)
        });
        let months = self.economy.month().saturating_add(u32::from(month - 1));
        Some(ScenarioDate {
            year: year.saturating_add(months / 12),
            month: (months % 12) as u8 + 1,
        })
    }

    /// The months from the start to the end of the scenario: the end of the
    /// bronze year. `None` without an objective.
    fn scenario_end_months(&self) -> Option<u32> {
        let (start, objective) = (self.start?, self.objective.as_ref()?);
        Some((objective.bronze + 1 - start.year) * 12)
    }

    /// Settles the objective after a schedule is assigned: a running
    /// schedule that calls at a station serving each of the two cities is
    /// the connection (declared rule), and the first one earns its medal by
    /// the date. Called only with a route assigned, for its `stops`.
    fn check_connection(&mut self, stops: &[usize]) {
        let (Some(objective), Some(date), Outcome::Pending) =
            (self.objective.as_ref(), self.date(), self.outcome)
        else {
            return;
        };
        let serves = |city: &String| {
            stops.iter().any(|stop| {
                self.stations
                    .iter()
                    .any(|station| station.id == *stop && station.serves.contains(city))
            })
        };
        if !objective.cities.iter().all(serves) {
            return;
        }
        let medal = if date.year <= objective.gold {
            Medal::Gold
        } else if date.year <= objective.silver {
            Medal::Silver
        } else if date.year <= objective.bronze {
            Medal::Bronze
        } else {
            return;
        };
        self.outcome = Outcome::Medal { medal, date };
    }

    /// Loses the scenario when the date has passed the end of the last
    /// deadline's year without a connection.
    fn check_deadline(&mut self) {
        let (Some(objective), Some(date), Outcome::Pending) =
            (self.objective.as_ref(), self.date(), self.outcome)
        else {
            return;
        };
        if date.year > objective.bronze {
            self.outcome = Outcome::Lost { date };
        }
    }

    /// Declares the saved stations on the saved chain, a boot input like
    /// the site: before any order, or `None`. A save session derives them
    /// from the save; a replay must boot with the same ones.
    pub fn with_station_attachments(
        mut self,
        attachments: Vec<StationAttachment>,
    ) -> Option<Session> {
        if !self.orders.is_empty() {
            return None;
        }
        self.attachments = attachments;
        self.boot_digest.take();
        Some(self)
    }

    /// The saved stations on the saved chain.
    pub fn station_attachments(&self) -> &[StationAttachment] {
        &self.attachments
    }

    /// The connected parts of the saved chain and the committed paths
    /// (`Network::chains`).
    pub fn chains(&self) -> Vec<Chain> {
        self.rails().chains()
    }

    /// Where each station is on the chains: a saved station at its piece,
    /// a station a committed path joined at that end. The first place wins
    /// if a station has two.
    pub fn station_places(&self) -> Vec<StationPlace> {
        let rails = self.rails();
        rails.places(&rails.chains())
    }

    /// The track trains run on, as it is now.
    fn rails(&self) -> Rails<'_> {
        Rails {
            chain: &self.chain,
            network: &self.network,
            attachments: &self.attachments,
            stations: &self.stations,
        }
    }

    /// Checks an `AssignSchedule` as [`Session::apply`] would, without
    /// applying it: the dispatch refusals in the session's order. A host
    /// (the client core's Train tool) judges a schedule with it.
    pub fn check_schedule(
        &self,
        train: usize,
        stops: &[usize],
        dwell_ticks: u64,
    ) -> Result<(), DispatchRefusal> {
        self.way_of(train, stops, dwell_ticks).map(|_| ())
    }

    /// Checks a `RemoveLastBuild` as [`Session::apply`] would, without
    /// applying it: `NothingToRemove`, then `TrainOnTrack`.
    pub fn check_undo(&self) -> Result<(), UndoRefusal> {
        if !self.network.has_builds() {
            return Err(UndoRefusal::NothingToRemove);
        }
        if self.fleet.is_some() {
            return self.ways_without_last().map(|_| ());
        }
        if self.route_uses_last_path() {
            return Err(UndoRefusal::TrainOnTrack {
                train: self.player_train_id,
            });
        }
        Ok(())
    }

    /// The player's latest completed trips, oldest first.
    pub fn trip_receipts(&self) -> &[TripReceipt] {
        &self.receipts
    }

    /// The player's train's current path and schedule; `None` after a build
    /// until a schedule is assigned. In a game with several, this and the other
    /// accessors of the player's train are the one's that was bought last;
    /// [`Session::trains`] has them all.
    pub fn player_route(&self) -> Option<&(Path, Schedule)> {
        let newest = self.newest().and_then(|(train, _)| train.route);
        newest.or(self.player_route.as_ref())
    }

    /// After an undo that keeps a dispatched route: a point the route shares
    /// with the removed path may carry that path's id (the chain walk keeps
    /// the id of the part walked first). The route runs on surviving track,
    /// so dispatching its stops again on the reduced network gives the same
    /// points; their ids replace the route's and the trip's, keeping the
    /// trip's progress.
    fn relabel_kept_route(&mut self) {
        let Some(stops) = self.player_stops.clone() else {
            return;
        };
        let Some((path, schedule)) = &self.player_route else {
            return;
        };
        let dwell = schedule.stops[0].dwell_ticks;
        let Ok((fresh, _)) = self.dispatch(self.player_train_id, &stops, dwell) else {
            return;
        };
        // They differ when a station on the line gave it a point, or took one
        // back, under the route. The line is the same, so the route keeps
        // its own points.
        if fresh.points != path.points {
            return;
        }
        if let Some((path, _)) = &mut self.player_route {
            path.pieces = fresh.pieces.clone();
        }
        if let Some(train) = &mut self.player_train {
            if train.movement.path.points == fresh.points {
                train.movement.path.pieces = fresh.pieces;
            }
        }
    }

    /// True if the player's dispatched route runs along the network's last
    /// path: its way between two of its stops shares a segment with the path.
    /// A route touching the
    /// path at one point does not run along it. The boot route runs on the
    /// saved chain only. Every build clears the route, so a route was
    /// dispatched on the current network or kept by an earlier undo from a
    /// larger one; either way it runs on the current track, and its stops
    /// are placed on the current chains.
    /// With a station on track built last, it is whether the route calls there.
    fn route_uses_last_path(&self) -> bool {
        // No train needs the second of two tracks.
        if self.network.ends_with_a_second() {
            return false;
        }
        if let (Some(stops), Some(station)) = (&self.player_stops, self.network.last_station()) {
            if self.network.stand_of(station).is_some() {
                return stops.contains(&station);
            }
        }
        let (Some(stops), Some(last)) = (
            &self.player_stops,
            self.network.paths().len().checked_sub(1),
        ) else {
            return false;
        };
        let places = self.station_places();
        let found: Vec<&StationPlace> = stops
            .iter()
            .filter_map(|stop| places.iter().find(|place| place.station == *stop))
            .collect();
        if found.len() != stops.len() {
            // Unreachable: a route's stops resolve on the current track,
            // whether it was dispatched on this network or kept by an
            // earlier undo. Keep the track rather than remove it under a
            // train.
            return true;
        }
        let chain = &self.chains()[found[0].chain];
        let vertices = 0..self.network.paths()[last].len();
        let along: Vec<Option<usize>> = vertices
            .map(|vertex| chain.position(ChainPoint::Built { path: last, vertex }))
            .collect();
        found.windows(2).any(|pair| {
            let way = chain.way(pair[0].point, pair[1].point).expect("one chain");
            way.windows(2).any(|leg| {
                let leg = [Some(leg[0]), Some(leg[1])];
                along
                    .windows(2)
                    .any(|own| own == leg || own == [leg[1], leg[0]])
            })
        })
    }

    fn dispatch(
        &self,
        train: usize,
        stops: &[usize],
        dwell_ticks: u64,
    ) -> Result<(Path, Schedule), DispatchRefusal> {
        self.way_of(train, stops, dwell_ticks)
            .map(|route| route.way)
    }

    /// Sets the declared track site, a boot input: before any order, or
    /// `None`. A replay must boot with the same site.
    pub fn with_track_site(mut self, site: TrackSite) -> Option<Session> {
        if !self.orders.is_empty() {
            return None;
        }
        self.live_site = site.clone();
        self.site = site;
        self.boot_digest.take();
        Some(self)
    }

    /// Declares the cities stations may serve, a boot input like the site:
    /// before any order, or `None`.
    pub fn with_places(mut self, places: Vec<Place>) -> Option<Session> {
        if !self.orders.is_empty() {
            return None;
        }
        self.places = places;
        self.boot_digest.take();
        Some(self)
    }

    /// The cities stations may serve.
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// The stations the applied orders built, in order.
    pub fn built_stations(&self) -> &[BuiltStation] {
        &self.stations
    }

    /// Checks a `BuildStation` as [`Session::apply`] would, without applying
    /// it. A host (the client core's Station tool) judges a placement with it.
    pub fn check_station(&self, at: WorldPoint, heading: f64) -> Result<(), StationRefusal> {
        check_station(&self.track_world(), at, heading)
    }

    /// Checks a `BuildTracksideStation` as [`Session::apply`] would, without
    /// applying it.
    pub fn check_trackside_station(
        &self,
        at: WorldPoint,
        heading: f64,
    ) -> Result<(), StationRefusal> {
        check_trackside_station(&self.track_world(), &self.network, at, heading)
    }

    /// Checks a `BuildStationOnTrack` as [`Session::apply`] would, without
    /// applying it; the building's centre and heading.
    pub fn check_station_on_track(
        &self,
        path: usize,
        at: WorldPoint,
        flipped: bool,
    ) -> Result<(WorldPoint, f64), StationRefusal> {
        check_station_on_track(&self.track_world(), &self.network, path, at, flipped)
    }

    /// Where track can go on from station `id`: the free ends of the line it
    /// is on, or of its own track where nothing joins that. Each is the
    /// point, the join a path there names, and the unit direction out of it.
    /// Empty for a station that takes track at its connection points.
    pub fn line_ends(&self, id: usize) -> Vec<(WorldPoint, Join, WorldPoint)> {
        let places = self.station_places();
        let chain = places
            .iter()
            .find(|place| place.station == id)
            .and_then(|place| self.chains().into_iter().nth(place.chain));
        let Some(chain) = chain else {
            let own = self.network.track_of(id);
            return own.map_or_else(Vec::new, |path| self.network.free_ends(path));
        };
        let ends = chain
            .lines
            .iter()
            .flat_map(|line| [line.points.first(), line.points.last()])
            .flatten();
        ends.filter_map(|index| match chain.points[*index] {
            (ChainPoint::Built { path, .. }, at) => self
                .network
                .free_ends(path)
                .into_iter()
                .find(|end| end.0 == at),
            (ChainPoint::Saved { .. }, _) => None,
        })
        .collect()
    }

    /// Where the line station `id` is on comes nearest to `toward`, if track
    /// can branch off there: the point, the join, and the unit direction the
    /// branch leaves in, once for each way along the line. The way that leads
    /// on from the station comes first.
    pub fn branch_toward(
        &self,
        id: usize,
        toward: WorldPoint,
    ) -> Vec<(WorldPoint, Join, WorldPoint)> {
        let places = self.station_places();
        let Some(place) = places.iter().find(|place| place.station == id) else {
            return Vec::new();
        };
        let chain = &self.chains()[place.chain];
        let paths = chain.lines.iter().flat_map(|line| &line.paths).copied();
        let Some((at, Join::Branch { path })) = self.network.branch_nearest(paths, toward) else {
            return Vec::new();
        };
        let station = chain.points[place.point].1;
        let mut ways = self.network.branch_ways(path, at);
        let onward =
            |way: WorldPoint| way[0] * (at[0] - station[0]) + way[1] * (at[1] - station[1]);
        if onward(ways[1]) > onward(ways[0]) {
            ways.reverse();
        }
        ways.map(|way| (at, Join::Branch { path }, way)).to_vec()
    }

    /// The world the session's track is validated against, for a host that
    /// drafts paths (the client core's `TrackWorld`).
    pub fn track_world(&self) -> SessionTrackWorld<'_> {
        SessionTrackWorld {
            angles: self.angles,
            terrain: &self.world.terrain,
            chain: &self.chain,
            site: &self.live_site,
            funds: self.prices.as_ref().map(|prices| Funds {
                cash: self.player.cash,
                station: self.station_cost().unwrap_or(prices.station),
                track_per_unit: prices.track_per_unit,
            }),
            bridges: self
                .open_water
                .as_ref()
                .zip(self.date())
                .map(|(open, date)| (open, date.year)),
            rivers: self.rivers.as_ref(),
            by_table: self.water_by_table,
            rights: self.rights(),
            others: self.others(),
            shares: self.shared_track,
            laying: Laying::default(),
            network: Some(&self.network),
            track_left: self.track_left,
            build_bars: self.bars_now(),
            steepest: self.steep_ground.then_some(crate::bridge::STEEPEST),
            covered: self.obstacles.as_ref().map(|one| &*one.covered),
            pieces: self
                .track_factors()
                .zip(self.trade.as_ref().map(|trade| &trade.market.trees)),
        }
    }

    /// Makes the session a game with the original's prices of track and with the
    /// locomotives of the date ([`crate::market`]), a boot input: on a map start,
    /// before any order, or `None`.
    pub fn with_market(mut self, market: Market) -> Option<Session> {
        self.start?;
        if !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.trade = Some(Box::new(Dealings {
            market: Arc::new(market),
            effects: Effects::default(),
        }));
        self.boot_digest.take();
        if self.scenario.is_some() {
            // An event of the founding can change it.
            self.outcome = Outcome::Pending;
            self.start_rules();
        }
        Some(self)
    }

    /// The locomotives on sale now, the newest first; `None` in a game that sells
    /// all of them at any time. In a sandbox they have prices too, which nobody
    /// pays.
    pub fn on_sale(&self) -> Option<Vec<Offer>> {
        self.on_sale_with(self.has_wire())
    }

    /// The same as if the company had electric track, or had none.
    pub fn on_sale_with(&self, wire: bool) -> Option<Vec<Offer>> {
        let (trade, date) = (self.trade.as_ref()?, self.date()?);
        let when = (date.year, date.month);
        let whenever = self.sandbox().is_some_and(|chosen| chosen.any_locomotive);
        let mut offers = match whenever {
            true => trade.market.on_sale_whenever(wire, &trade.effects),
            false => trade.market.on_sale_to(wire, when, &trade.effects),
        };
        if self.has_events() {
            for offer in &mut offers {
                offer.upkeep *= self.dearness_of("maintenance", &offer.name) * self.kept_at();
                offer.top_speed *= self.dearness_of("speed", &offer.name);
            }
        }
        Some(offers)
    }

    /// The types of locomotive the installation has, in a game with a market.
    pub fn market(&self) -> Option<&Market> {
        self.trade.as_ref().map(|trade| &*trade.market)
    }

    /// Roughly what a unit of track costs: on level ground, where that is not the
    /// same everywhere. 0 in a sandbox.
    pub fn track_per_unit(&self) -> f64 {
        match (&self.prices, self.track_factors()) {
            (None, _) => 0.0,
            (Some(_), Some(factors)) => factors.level_per_unit(),
            (Some(prices), None) => prices.track_per_unit,
        }
    }

    /// Gives the game its map's territories ([`crate::territory`]), a boot
    /// input: on a map start, before any order, or `None`. The company starts
    /// with the rights in every open one, and what it hauls is counted by them.
    pub fn with_territories(mut self, map: Territories) -> Option<Session> {
        self.start?;
        if !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        let map = Arc::new(map);
        self.land = Some(Land {
            access: map.at_the_founding(),
            map,
        });
        self.count_by_territory();
        self.boot_digest.take();
        if self.scenario.is_some() {
            // An event of the founding can give rights.
            self.outcome = Outcome::Pending;
            self.start_rules();
        }
        Some(self)
    }

    fn count_by_territory(&mut self) {
        if let (Some(land), Some(carriage)) = (&self.land, &mut self.carriage) {
            carriage.count_by(Arc::clone(&land.map));
        }
    }

    /// The map's territories, in a game that has them.
    pub fn territories(&self) -> Option<&Territories> {
        self.land.as_ref().map(|land| &*land.map)
    }

    /// The company's rights over the map; `None` where it may build anywhere.
    pub fn rights(&self) -> Option<Rights<'_>> {
        self.land.as_ref().map(|land| Rights {
            map: &land.map,
            access: &land.access,
            free: self.prices.is_none(),
            dear: self.events.as_ref().map(|events| &events.standing),
        })
    }

    /// Whether the company may build and run trains in a territory. `None` in a
    /// game without territories.
    pub fn has_access(&self, territory: i32) -> Option<bool> {
        self.rights().map(|rights| rights.has(territory))
    }

    /// The territory a station stands in, as its loads are counted.
    fn stands_in(&self, station: &BuiltStation, territory: i32) -> bool {
        let map = self.territories();
        map.and_then(|map| map.counted_at(station.at)) == Some(territory)
    }

    /// Checks a `BuyAccess` as [`Session::apply`] would, without applying it:
    /// what it costs.
    pub fn check_access(&self, territory: i32) -> Result<i64, AccessRefusal> {
        let unknown = AccessRefusal::UnknownTerritory { territory };
        let rights = self.rights().ok_or(unknown.clone())?;
        let one: &Territory = rights.map.get(territory).ok_or(unknown)?;
        let name = one.name.clone();
        if rights.has(territory) {
            return Err(AccessRefusal::HasAccess { name });
        }
        let Some(price) = rights.price(one) else {
            return Err(AccessRefusal::NotForSale { name });
        };
        match afford(price as f64, self.player.cash) {
            // Nothing is paid in a sandbox, whatever the cash there.
            Err(short) if price > 0 => Err(AccessRefusal::TooExpensive { name, short }),
            _ => Ok(price),
        }
    }

    /// Loads hauled to or from a territory, as [`Session::hauled`] counts them:
    /// from where the train stopped last and to where it arrived.
    pub fn hauled_by(
        &self,
        territory: i32,
        way: Way,
        cargo: Option<&[u8]>,
        period: Period,
    ) -> Option<f64> {
        let carriage = self.carriage.as_ref()?;
        carriage.hauled_by(territory, way, cargo, period == Period::YearToDate)
    }

    /// What those loads were paid.
    pub fn paid_by(&self, territory: i32, way: Way, period: Period) -> Option<f64> {
        let carriage = self.carriage.as_ref()?;
        carriage.revenue_by(territory, way, period == Period::YearToDate)
    }

    /// Makes the session a game with bridges ([`crate::bridge`]), a boot
    /// input: on a map start, before any order, or `None`. `open` says which
    /// of the map's water is open.
    pub fn with_bridges(mut self, open: OpenWater) -> Option<Session> {
        self.start?;
        if !self.orders.is_empty() {
            return None;
        }
        self.open_water = Some(open);
        self.boot_digest.take();
        Some(self)
    }

    /// Gives rivals the map's own table of water, a boot input: on a map start, before any
    /// order, or `None`.
    pub fn with_rivers(mut self, rivers: Rivers) -> Option<Session> {
        self.start?;
        if !self.orders.is_empty() {
            return None;
        }
        self.rivers = Some(rivers);
        self.boot_digest.take();
        Some(self)
    }

    /// Makes the map's own table what water is for everybody, a boot input: in a game with
    /// bridges, before any order, or `None`.
    pub fn with_water_by_table(mut self, rivers: Rivers) -> Option<Session> {
        self.open_water.as_ref()?;
        self.water_by_table = true;
        self.with_rivers(rivers)
    }

    /// Lets plain track lie on no ground that is steeper than the original lays it on, a boot
    /// input: in a game with the map's own table of water, before any order, or `None`.
    pub fn with_steep_ground(mut self) -> Option<Session> {
        if !self.water_by_table || !self.orders.is_empty() {
            return None;
        }
        self.steep_ground = true;
        self.boot_digest.take();
        Some(self)
    }

    /// The map's own table of water, in a game where it is what water is for everybody.
    pub fn water_table(&self) -> Option<&Rivers> {
        self.rivers.as_ref().filter(|_| self.water_by_table)
    }

    /// Whether track that crosses water is a bridge in this game.
    pub fn has_bridges(&self) -> bool {
        self.open_water.is_some()
    }

    /// What a path costs the company: 0 in a sandbox.
    pub fn track_cost(&self, points: &[WorldPoint]) -> f64 {
        let world = self.track_world();
        world
            .funds
            .map_or(0.0, |funds| crate::bridge::cost(points, &funds, &world))
    }

    /// The declared track site, for a host that draws it: the boot site and
    /// the stations built since.
    pub fn track_site(&self) -> &TrackSite {
        &self.live_site
    }

    /// Pays for a station that is among the builds `RemoveLastBuild` takes
    /// back. It changes no line a train runs on, so it clears no route.
    fn pay_for_station(&mut self, id: usize, price: Option<f64>) {
        let paid = price.unwrap_or_else(|| self.station_cost().unwrap_or(0.0));
        self.note_station(id, paid);
        self.player.cash -= paid;
        self.cleared.push(ClearedRoute {
            paid,
            route: None,
            train: None,
            stops: None,
            aboard: Aboard::default(),
        });
    }

    /// The id the next station gets: one more than the last station's. An
    /// undo gives a station's id back.
    pub fn next_station_id(&self) -> usize {
        // Those of a company it bought keep the numbers they had, far from its own.
        let first = self.first_station();
        let own = first..first + rivals::STATION_IDS;
        let last = self.stations.iter().rfind(|one| own.contains(&one.id));
        let next = last.map_or(self.first_station(), |station| station.id + 1);
        // One that was taken down keeps its id for good.
        self.kept
            .as_ref()
            .map_or(next, |kept| next.max(kept.next_station()))
    }

    /// The places within `reach` of a point, the nearest first.
    fn served_from(&self, at: WorldPoint, reach: f64) -> Vec<String> {
        let mut near: Vec<(f64, &Place)> = self
            .places
            .iter()
            .map(|place| (crate::track::distance(at, place.at), place))
            .filter(|(distance, _)| *distance <= reach)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
        near.iter().map(|(_, place)| place.name.clone()).collect()
    }

    /// Records a station the order was checked for, with its footprint, and
    /// returns its id.
    fn build_station(&mut self, at: WorldPoint, heading: f64, size: usize) -> usize {
        let id = self.next_station_id();
        let serves = self.served_from(at, STATION_CATCHMENT);
        let base = match serves.first() {
            Some(name) => format!("{name} Station"),
            None => format!("Station {}", self.stations.len() + 1),
        };
        let same = self
            .stations
            .iter()
            .filter(|station| {
                station.label == base || station.label.starts_with(&format!("{base} "))
            })
            .count();
        let label = if same == 0 {
            base
        } else {
            format!("{base} {}", same + 1)
        };
        self.live_site.footprints.push(Footprint {
            slot: id,
            building_type: STATION_TYPE.to_string(),
            provenance: Provenance::Declared,
            polygon: station_polygon_by(self.angles, at, heading),
        });
        self.stations.push(BuiltStation {
            id,
            at,
            heading,
            label,
            serves,
            size,
            built: self.date().map(|date| date.year as i32),
        });
        let year = self.date().map_or(0, |date| date.year as i32);
        if let Some(carriage) = &mut self.carriage {
            carriage.open_station(self.tick, (id, size), at, year);
        }
        id
    }

    /// Lets the train of a map start carry the map's freight, a boot input:
    /// before any order, or `None`. What a trip is paid is then the goods', and
    /// no longer a declared fare.
    pub fn with_freight(mut self, opening: Opening) -> Option<Session> {
        self.start?;
        if !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.carriage = Some(Box::new(Carriage::new(opening, self.rules.ticks_per_month)));
        self.count_by_territory();
        self.count_speeds();
        self.boot_digest.take();
        Some(self)
    }

    /// Plays the freight by a version of its rules, a boot input: in a game with freight,
    /// before the first tick, or `None`. Without it they are the first ones.
    pub fn with_freight_of(mut self, version: u32) -> Option<Session> {
        let known = (1..=crate::carriage::FREIGHT_VERSION).contains(&version);
        if !known || !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.carriage.as_mut()?.play_freight(version);
        self.boot_digest.take();
        Some(self)
    }

    /// Has the company's speed kept in a game whose rules can ask for it.
    fn count_speeds(&mut self) {
        let judged = self.scenario.as_ref().map_or(0, |rules| rules.version);
        if let Some(carriage) = self.carriage.as_mut().filter(|_| judged >= SPEEDS_SINCE) {
            carriage.count_speeds();
        }
    }

    /// The company's mean speed in miles an hour, by what its loads were hauled:
    /// of this year, or since the founding, which leaves the running year out as the
    /// original does. `None` in a game that does not judge it.
    pub fn speed(&self, class: TrainClass, period: Period) -> Option<f64> {
        let kept = self.fleet.as_ref().and(self.carriage.as_ref())?;
        kept.speed(class, period == Period::YearToDate)
    }

    /// The pieces of track of the company, some 33 units each and a double one twice: all,
    /// or those whose middle lies in a territory (`0x00426c20`, `0x0042a250`).
    pub fn track_pieces(&self, territory: Option<i32>) -> usize {
        if territory.is_some() && self.land.is_none() {
            return 0;
        }
        let count = self.track_count(territory);
        count.pieces + count.double
    }

    /// How many territories the company has a station in that hangs together by track
    /// with another of its stations, wherever that is (`0x00488110`). A region without a
    /// border of its own counts as the one it is drawn as. `None` in a game without
    /// territories. Where companies share track that other station lies in another territory,
    /// as in the original (`0x00487b31`); before, one of the same did as well.
    pub fn territories_connected(&self) -> Option<usize> {
        let map = self.territories()?;
        let parts = self.station_parts();
        let chains = |id: usize| -> BTreeSet<usize> {
            let own = parts.iter().filter(|(station, _)| *station == id);
            own.map(|(_, part)| *part).collect()
        };
        let land = |station: &BuiltStation| map.at(station.at).map(|land| land.id);
        let stations: Vec<(usize, Option<i32>, BTreeSet<usize>)> = self
            .stations
            .iter()
            .map(|station| (station.id, land(station), chains(station.id)))
            .collect();
        let joined = |id: usize, here: Option<i32>, own: &BTreeSet<usize>| {
            stations.iter().any(|(other, there, chains)| {
                let counts = !self.shared_track || *there != here;
                *other != id && counts && !own.is_disjoint(chains)
            })
        };
        let lands = stations.iter();
        let lands = lands.filter(|(id, here, own)| joined(*id, *here, own));
        let lands = lands.filter_map(|(_, land, _)| *land);
        Some(lands.collect::<BTreeSet<i32>>().len())
    }

    /// Whether the train carries the map's freight in this game.
    pub fn has_freight(&self) -> bool {
        self.carriage.is_some()
    }

    /// The map's freight as it is now. It is worked out as far as it is needed;
    /// a host that asks for it at each tick spreads the work. Let go of it before
    /// asking the session anything else about goods: that waits for it.
    ///
    /// **It brings the goods up to this tick.** Between two ticks that changes nothing. *In* a
    /// step it does: what the step does to the goods after it would come later in their day
    /// than in the games that were kept. So a step asks for it where it changes something, as
    /// it always did, and no more often; a question on every tick is put to what stands there
    /// already, as `Carriage::was_visited` does. The play that goes on with a kept game
    /// (`a_game_without_a_level_is_played_as_it_was`) holds this.
    pub fn freight(&self) -> Option<std::sync::MutexGuard<'_, crate::freight::Freight>> {
        let carriage = self.carriage.as_ref()?;
        Some(carriage.freight(self.tick))
    }

    /// What the player's train carries, by cargo.
    pub fn aboard(&self) -> Vec<CargoLine> {
        self.aboard_train(self.player_train_id)
    }

    /// What a built station has of each cargo, and what a load is worth there.
    pub fn goods(&self, station: usize) -> Vec<Goods> {
        let carriage = self.carriage.as_ref();
        carriage.map_or_else(Vec::new, |carriage| carriage.goods(self.tick, station))
    }

    /// Whether passengers, mail and troops travel in this game.
    pub fn has_express(&self) -> bool {
        let carriage = self.carriage.as_ref();
        carriage.is_some_and(|carriage| carriage.has_express())
    }

    /// The passengers, mail and troops that wait at a station for a place further off,
    /// by kind and town, those that pay most first.
    pub fn travellers(&self, station: usize) -> Vec<Travellers> {
        let year = self.date().map_or(0, |date| date.year as i32);
        self.carriage.as_ref().map_or_else(Vec::new, |carriage| {
            carriage.travellers(self.tick, year, station)
        })
    }

    /// What each year's cargo was paid, by cargo, the present year first.
    pub fn takings(&self) -> Vec<Takings> {
        let carriage = self.carriage.as_ref();
        carriage.map_or_else(Vec::new, |carriage| carriage.takings())
    }

    /// What left a station and came to it with the company's trains in the last twelve months.
    pub fn traffic(&self, station: usize) -> Option<Traffic> {
        let carriage = self.carriage.as_ref()?;
        Some(carriage.traffic(self.tick, station))
    }

    /// The loads of each cargo that left a station and that came to it with the company's trains
    /// since the game began.
    pub fn hauls(&self, station: usize) -> Vec<(String, [f64; 2])> {
        let carriage = self.carriage.as_ref();
        carriage.map_or_else(Vec::new, |carriage| carriage.hauls(station))
    }

    /// Whether a cargo is one of passengers, mail and troops.
    pub fn is_express(&self, cargo: &str) -> bool {
        let carriage = self.carriage.as_ref();
        carriage.is_some_and(|carriage| carriage.is_express(cargo))
    }

    /// The map of a cargo, given by its name, or of all that lies anywhere: what a load is
    /// worth and how much lies in every cell. `None` for a cargo the map does not trade and
    /// in a game without goods.
    pub fn cargo_map(&self, cargo: Option<&str>) -> Option<crate::freight::Overview> {
        let freight = self.freight()?;
        let all = &freight.map().cargo;
        let index = match cargo {
            Some(cargo) => Some(all.iter().position(|one| one.name == cargo)?),
            None => None,
        };
        Some(freight.overview(index))
    }

    /// What a station at a place would have of a cargo, given by its name, and
    /// what a load is worth there. `None` off the map, for a cargo the map does not
    /// trade and in a game without goods.
    pub fn goods_at(&self, at: WorldPoint, cargo: &str) -> Option<Goods> {
        let freight = self.freight()?;
        let index = freight
            .map()
            .cargo
            .iter()
            .position(|one| one.name == cargo)?;
        let [x, z] = at.map(|at| at / crate::track::TERRAIN_CELL_UNITS);
        let offer = freight.would_offer(x, z, index)?;
        Some(Goods {
            cargo: cargo.to_string(),
            loads: f64::from(offer.loads),
            price: offer.price,
        })
    }

    /// What a station of a size at a place would have of each cargo, and what a load is
    /// worth there, as [`Self::goods`] gives it for one that is built. Empty off the map and
    /// in a game without goods.
    pub fn goods_round(&self, at: WorldPoint, size: StationSize) -> Vec<Goods> {
        let Some(freight) = self.freight() else {
            return Vec::new();
        };
        let [x, z] = at.map(|at| at / crate::track::TERRAIN_CELL_UNITS);
        let offers = freight.would_offers(x, z, size.index()).into_iter();
        let goods = offers.map(|offer| Goods {
            cargo: freight.map().cargo[offer.cargo].name.clone(),
            loads: f64::from(offer.loads),
            price: offer.price,
        });
        goods.collect()
    }

    /// Up to `count` places that have most of a cargo now, among those `wanted`
    /// holds for. Empty for a cargo the map does not trade.
    pub fn richest(
        &self,
        cargo: &str,
        count: usize,
        wanted: impl Fn(WorldPoint) -> bool,
    ) -> Vec<WorldPoint> {
        let world = |x: f64, z: f64| [x, z].map(|at| at * crate::track::TERRAIN_CELL_UNITS);
        let Some(freight) = self.freight() else {
            return Vec::new();
        };
        let index = freight.map().cargo.iter().position(|one| one.name == cargo);
        let found = index.map(|index| freight.richest(index, count, &|x, z| wanted(world(x, z))));
        let found = found.unwrap_or_default().into_iter();
        found.map(|(x, z)| world(x, z)).collect()
    }

    /// Loads the company has hauled, counted as they arrive: of one cargo by its
    /// name or of all, this year or since the start. Where passengers, mail and troops
    /// do not travel, `None` for them.
    pub fn hauled(&self, cargo: Option<&[u8]>, period: Period) -> Option<f64> {
        let carriage = self.carriage.as_ref()?;
        carriage.hauled(cargo, period == Period::YearToDate)
    }

    /// Takes the goods off a train whose trip ends on the way.
    fn set_goods_aside(&mut self) -> Aboard {
        let carriage = self.carriage.as_mut();
        carriage.map_or_else(Aboard::default, |carriage| carriage.set_aside())
    }

    /// Lets the player's train run as fast as its locomotive can, in a game with
    /// freight.
    fn set_cruise(&mut self) {
        if let (Some(carriage), Some(train)) = (&self.carriage, &mut self.player_train) {
            if let Some(cruise) = carriage.cruise(&train.consist.locomotive) {
                train.movement.cruise = cruise;
            }
        }
        if self.has_events() {
            self.set_speeds();
        }
    }

    /// How fast a locomotive runs now: its top speed, as events have it.
    fn speed_of(&self, locomotive: &str) -> Option<f64> {
        let cruise = self.carriage.as_ref()?.cruise(locomotive)?;
        Some(cruise * self.dearness_of("speed", locomotive))
    }

    /// Lets the trains that run have the speed their locomotives have now.
    fn set_speeds(&mut self) {
        if let Some(mut train) = self.player_train.take() {
            if let Some(speed) = self.speed_of(&train.consist.locomotive) {
                train.movement.cruise = speed;
            }
            self.player_train = Some(train);
        }
        if let Some(mut fleet) = self.fleet.take() {
            fleet.set_speeds(|locomotive| self.speed_of(locomotive));
            self.fleet = Some(fleet);
        }
    }

    /// Loads the player's train at a stop of its schedule for the next, or tops
    /// it up as it leaves.
    fn load_goods(&mut self, train: &Train, stop: usize, leaving: bool, choices: &CargoChoices) {
        let year = self.date().map_or(0, |date| date.year as i32);
        let stops = &train.schedule.stops;
        let (Some(carriage), Some(from), Some(to)) =
            (&mut self.carriage, stops.get(stop), stops.get(stop + 1))
        else {
            return;
        };
        let (from, to) = (from.station.slot, to.station.slot);
        let leg = Leg {
            from,
            to,
            cars: choices.cars_at(from, train.consist.car_count()),
            locomotive: &train.consist.locomotive,
            choice: choices.at(from),
            extras: choices.extra.at(from),
        };
        if leaving {
            carriage.top_up(self.tick, year, leg);
            let stops: Vec<usize> = stops.iter().map(|stop| stop.station.slot).collect();
            carriage.announce(self.tick, &stops, choices);
        } else {
            carriage.load(self.tick, year, leg);
        }
    }

    /// Unloads and loads the player's train after a tick in which it may have
    /// reached or left a stop. `before` are the
    /// stops it had reached and left.
    /// Of what the goods bring, `theirs` is the part that owners of other track have. Returns
    /// what the company keeps, and all of it.
    fn work_stops(
        &mut self,
        train: &Train,
        before: (usize, usize),
        choices: &CargoChoices,
        theirs: f64,
    ) -> [f64; 2] {
        if self.carriage.is_none() || calls(train) == before {
            return [0.0; 2];
        }
        let Some(last) = train.stops.last() else {
            return [0.0; 2];
        };
        if calls(train).0 == before.0 {
            self.load_goods(train, last.stop, true, choices);
            return [0.0; 2];
        }
        let mut fare = [0.0; 2];
        if let Some(carriage) = &mut self.carriage {
            let (paid, express) = carriage.unload(self.tick, last.slot);
            let own = |sum: f64| {
                if theirs > 0.0 {
                    sum * (1.0 - theirs)
                } else {
                    sum
                }
            };
            let kept = own(paid);
            self.player.cash += kept;
            self.player.revenue += kept;
            self.note_line(Line::ExpressRevenue, own(express));
            self.note_line(Line::FreightRevenue, own(paid - express));
            fare = [kept, paid];
        }
        self.load_goods(train, last.stop, false, choices);
        fare
    }

    /// Makes the session a game with costs, a boot input: before any order,
    /// or `None`. The company starts with the cash its rules give.
    pub fn with_prices(mut self, prices: Prices) -> Option<Session> {
        if !self.orders.is_empty() || !prices.valid() {
            return None;
        }
        self.prices = Some(prices);
        self.boot_digest.take();
        Some(self)
    }

    /// Plays the game by a version of 1.06's own rules ([`COMMUNITY_VERSION`]), a boot
    /// input: in a game with the map's freight, before any order, or `None`.
    pub fn with_community(mut self, version: u32) -> Option<Session> {
        let known = (1..=COMMUNITY_VERSION).contains(&version);
        if !known || !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.carriage.as_mut()?.play_community(version);
        self.boot_digest.take();
        Some(self)
    }

    /// What a load of the one cargo a choice names would cost the company from a station
    /// to another, as prices are now; `None` where it does not lose, where the choice names
    /// no cargo alone, and in a game whose trains leave such a cargo.
    pub fn would_lose(&self, choice: &CargoChoice, from: usize, to: usize) -> Option<f64> {
        let name = choice.only().filter(|_| self.takes_at_a_loss(choice))?;
        let carriage = self.carriage.as_ref()?;
        // The year as the loading takes it.
        let year = self.date().map_or(0, |date| date.year as i32);
        carriage.would_lose((self.tick, year), name, [from, to])
    }

    /// Whether a train with such a choice takes on what it loses by (rule F of
    /// `docs/evidence/rules-106-v1.md`).
    pub fn takes_at_a_loss(&self, choice: &CargoChoice) -> bool {
        let carriage = self.carriage.as_ref();
        carriage.is_some_and(|carriage| carriage.takes_at_a_loss(choice))
    }

    /// The version of 1.06's own rules the game is played by; `None` for those of 1.05.
    pub fn community(&self) -> Option<u32> {
        self.carriage.as_ref()?.community()
    }

    /// The prices of a game with costs; `None` in a sandbox.
    pub fn prices(&self) -> Option<&Prices> {
        self.prices.as_ref()
    }

    /// Checks a `BuyTrain` as [`Session::apply`] would: the names, whether the
    /// locomotive is on sale, then the price.
    pub fn check_buy(&self, locomotive: &str, cars: &[String]) -> Result<(), BuyRefusal> {
        self.price_of(locomotive, cars).map(|_| ())
    }

    /// What a train costs, or why it cannot be bought.
    pub fn price_of_train(&self, locomotive: &str, cars: &[String]) -> Result<f64, BuyRefusal> {
        self.price_of(locomotive, cars)
    }

    /// What a train costs that may be bought now; 0 in a sandbox.
    fn price_of(&self, locomotive: &str, cars: &[String]) -> Result<f64, BuyRefusal> {
        if self.bars_now().trains {
            return Err(BuyRefusal::Barred);
        }
        check_purchase(locomotive, cars)?;
        self.engine_price(locomotive)
    }

    /// What a locomotive costs that is sold now; 0 in a sandbox.
    fn engine_price(&self, locomotive: &str) -> Result<f64, BuyRefusal> {
        check_purchase(locomotive, &[])?;
        let offered = match self.on_sale() {
            None => None,
            Some(offers) => {
                let found = offers.into_iter().find(|offer| offer.name == locomotive);
                let electric = self
                    .market()
                    .is_some_and(|market| market.is_electric(locomotive));
                Some(found.ok_or(if electric {
                    BuyRefusal::NoElectricTrack
                } else {
                    BuyRefusal::NotOnSale
                })?)
            }
        };
        let Some(prices) = &self.prices else {
            return Ok(0.0);
        };
        let price = match offered {
            Some(offer) => offer.price,
            None => {
                let engine = prices.locomotive(locomotive);
                engine.ok_or(BuyRefusal::NoPrice)?.price
            }
        };
        afford(price, self.player.cash).map_err(BuyRefusal::TooExpensive)?;
        Ok(price)
    }

    /// What the company's railway costs to keep for a year: a part of what
    /// its track and stations cost to build, and its locomotives' upkeep. 0
    /// in a sandbox.
    pub fn yearly_upkeep(&self) -> f64 {
        let Some(prices) = &self.prices else {
            return 0.0;
        };
        // A station with its own track or on track is among the builds; an
        // older one is not.
        let apart = self
            .stations
            .iter()
            .filter(|station| {
                self.network.track_of(station.id).is_none()
                    && self.network.stand_of(station.id).is_none()
                    && !self.is_settled(station.id)
            })
            .count();
        let stood: f64 = self.settled().iter().sum();
        let built: f64 = self.cleared.iter().map(|build| build.paid).sum::<f64>()
            + apart as f64 * prices.station
            + stood;
        if self.has_events() {
            let assets = self.assets();
            let kept = assets.track * self.dearness("track-maintenance")
                + assets.stations * self.dearness("station-maintenance");
            return kept * self.kept_at() * prices.upkeep_per_year + self.engines_upkeep(prices);
        }
        if self.has_pull() {
            return built * prices.upkeep_per_year + self.engines_upkeep(prices);
        }
        let engines: f64 = self
            .consists()
            .iter()
            .filter_map(|consist| prices.locomotive(&consist.locomotive))
            .map(|engine| engine.upkeep)
            .sum();
        built * prices.upkeep_per_year + engines
    }

    /// One locomotive's annual upkeep at today's age, oil level and events.
    fn locomotive_upkeep(&self, prices: &Prices, train: &TrainStatus<'_>) -> Option<f64> {
        let locomotive = &train.consist.locomotive;
        let upkeep = prices.locomotive(locomotive)?.upkeep
            * self.dearness_of("maintenance", locomotive)
            * self.kept_at();
        if !self.has_pull() {
            return Some(upkeep);
        }
        let haul = train.haul?;
        let year = self.date().map_or(0, |date| date.year as i32);
        Some(upkeep * crate::pull::older(year - haul.bought, haul.oil))
    }

    /// What one of the company's trains costs to keep for a year as it is today, without its
    /// fuel. `None` in a sandbox.
    pub fn train_upkeep(&self, id: usize) -> Option<f64> {
        let trains = self.trains();
        let train = trains.iter().find(|train| train.id == id)?;
        self.locomotive_upkeep(self.prices.as_ref()?, train)
    }

    /// The locomotives' upkeep for a year, with what events do to it.
    fn engines_upkeep(&self, prices: &Prices) -> f64 {
        self.trains()
            .iter()
            .filter_map(|train| self.locomotive_upkeep(prices, train))
            .sum()
    }

    /// Attributes the month's locomotive maintenance to the trains that incurred it.
    fn record_train_upkeep(&mut self) {
        let Some(prices) = self.prices.as_ref().filter(|_| self.fleet.is_some()) else {
            return;
        };
        let charges: Vec<_> = self
            .trains()
            .iter()
            .map(|train| self.locomotive_upkeep(prices, train).unwrap_or_default() / 12.0)
            .collect();
        if let Some(fleet) = &mut self.fleet {
            for (train, charge) in fleet.all_mut().iter_mut().zip(charges) {
                train.operating.upkeep += charge;
            }
        }
    }

    /// The upkeep of a year by what it is of: track, stations and trains.
    fn upkeep_by_kind(&self) -> [f64; 3] {
        let Some(prices) = &self.prices else {
            return [0.0; 3];
        };
        let (assets, part) = (self.assets(), prices.upkeep_per_year);
        [
            assets.track * self.dearness("track-maintenance") * self.kept_at() * part,
            assets.stations * self.dearness("station-maintenance") * self.kept_at() * part,
            self.engines_upkeep(prices),
        ]
    }

    /// What the company owns, at what it paid: the original keeps track,
    /// stations and trains at their price, and a train that is replaced or
    /// retired goes from the books (`docs/evidence/company-accounts-v1.md`).
    pub fn assets(&self) -> Assets {
        let mut assets = Assets {
            cash: self.player.cash,
            ..Assets::default()
        };
        let Some(prices) = &self.prices else {
            return assets;
        };
        let [track, stations] = self.settled();
        assets.track += track;
        assets.stations += stations;
        let since = |one: &&BuiltStation| !self.is_settled(one.id);
        for station in self.stations.iter().filter(since) {
            let paid = self.station_paid(station.id, prices.station);
            assets.stations += paid;
            // A station with its own track or on track is among the builds; an
            // older one is not.
            let kept = self.network.track_of(station.id).is_some()
                || self.network.stand_of(station.id).is_some();
            if kept {
                assets.track -= paid;
            }
        }
        assets.industry = self.industry_value();
        assets.bonds = self.bonds_owed();
        assets.track += self.cleared.iter().map(|build| build.paid).sum::<f64>();
        let services = self.paid_for_services();
        assets.track -= services;
        assets.stations += services;
        assets.trains = match &self.fleet {
            Some(fleet) => fleet.paid(),
            None => self
                .consists()
                .iter()
                .filter_map(|consist| prices.locomotive(&consist.locomotive))
                .map(|engine| engine.price)
                .sum(),
        };
        self.aside.add_to(&mut assets);
        assets
    }

    /// What one of the company's trains stands in the books for: what was paid for
    /// it. `None` in a sandbox and for no such train.
    pub fn paid_for(&self, train: usize) -> Option<f64> {
        let prices = self.prices.as_ref()?;
        if let Some(fleet) = &self.fleet {
            return fleet.paid_for(train);
        }
        let consist = self.player_consist.as_ref();
        let engine = prices.locomotive(&consist?.locomotive)?;
        (train == self.player_train_id).then_some(engine.price)
    }

    /// The track topology the applied paths built.
    pub fn network(&self) -> &Network {
        &self.network
    }

    /// Starts a run from an original save (milestone 8, claim C2).
    ///
    /// The world's terrain and city and building counts come from the save, the
    /// path from the save's track graph, and the two-stop schedule from the
    /// save's station records. The station slots and labels, the consist, the
    /// cargo catalogue, the seed, the companies' cash and the competitor policy
    /// are declared by the caller; the save's car and train records must match
    /// the declared consist by count (see [`save_matches_consist`]) or the
    /// start is refused. Returns the session and its start report.
    pub fn from_save(
        save: &SaveGame,
        cargo: Vec<CargoType>,
        consist: Consist,
        stops: [(usize, &str); 2],
        rules: SessionRules,
    ) -> Option<(Session, SaveStart)> {
        if !save_matches_consist(save, &consist) {
            return None;
        }
        Self::start_from_save(save, cargo, consist, Some(stops), rules)
    }

    /// Starts with the caller's resolved saved locomotive and ordinary cars.
    ///
    /// The caller resolves the saved chain against the installed catalogue.
    /// The locomotive and optional tender have vehicle records but do not
    /// count as ordinary cars in the fare calculation.
    pub fn from_save_with_resolved_consist(
        save: &SaveGame,
        cargo: Vec<CargoType>,
        consist: Consist,
        has_tender: bool,
        stops: [(usize, &str); 2],
        rules: SessionRules,
    ) -> Option<(Session, SaveStart)> {
        if !matches_resolved_consist(save, &consist, has_tender) {
            return None;
        }
        Self::start_from_save(save, cargo, consist, Some(stops), rules)
    }

    /// Starts at the first saved station and runs through the remaining stops.
    ///
    /// The route begins and ends at attached stations. Any intermediate
    /// track waypoints constrain travel order within a station-to-station leg.
    /// The train can reverse at a station.
    /// The current destination is report data.
    pub fn from_save_with_saved_route(
        save: &SaveGame,
        cargo: Vec<CargoType>,
        consist: Consist,
        mode: SaveConsistMode,
        rules: SessionRules,
    ) -> Option<(Session, SaveStart)> {
        let valid = match mode {
            SaveConsistMode::Declared => save_matches_consist(save, &consist),
            SaveConsistMode::Resolved { has_tender } => {
                matches_resolved_consist(save, &consist, has_tender)
            }
        };
        if !valid {
            return None;
        }
        Self::start_from_save(save, cargo, consist, None, rules)
    }

    fn start_from_save(
        save: &SaveGame,
        cargo: Vec<CargoType>,
        consist: Consist,
        stops: Option<[(usize, &str); 2]>,
        rules: SessionRules,
    ) -> Option<(Session, SaveStart)> {
        let graph = TrackGraph::from_collection(&save.track)?;
        let path = Path::from_graph(&graph)?;
        // Track is laid against the saved graph's chain, whatever part of it
        // the train runs: a saved route's itinerary can start and end inside
        // the chain.
        let chain = chain_points(&path);
        let (path, schedule, saved_route) = if let Some([from, to]) = stops {
            let schedule =
                Schedule::between(&save.stations, from.0, from.1, to.0, to.1, path.length())?;
            (path, schedule, None)
        } else {
            let (path, schedule, route) = saved_route_path(save, &path)?;
            (path, schedule, Some(route))
        };
        let first = &schedule.stops.first()?.station;
        let last = &schedule.stops.last()?.station;
        let start = SaveStart {
            source_map: save.source_map.clone(),
            terrain_rows: save.terrain.rows,
            terrain_cols: save.terrain.cols,
            cities: save.cities.records.len(),
            buildings: save.buildings.records.len(),
            companies: save.companies.records.len(),
            players: save.players.records.len(),
            stations: save.stations.records.len(),
            cars: save.cars.records.len(),
            trains: save.trains.records.len(),
            track_pieces: graph.pieces.len(),
            track_edges: graph.edges().len(),
            saved_route,
            declared: DeclaredStart {
                station_slots: [first.slot, last.slot],
                station_labels: [first.label.clone(), last.label.clone()],
                locomotive: consist.locomotive.clone(),
                cars: consist.cars.clone(),
                seed: rules.seed,
                ticks_per_month: rules.ticks_per_month,
                months: rules.months,
                initial_cash: rules.company.initial_cash,
                competitor_start: rules.policy.start_tick,
                competitor_interval: rules.policy.interval_ticks,
            },
        };
        let attachments = save_attachments(save, &chain);
        let mut session = Session::new(
            crate::world::from_save(save, cargo),
            path,
            schedule,
            consist,
            rules,
        )?;
        session.chain = chain;
        session.attachments = attachments;
        Some((session, start))
    }

    /// Resets to tick 0 with the same world, scenario, seed and rules, the
    /// boot horizon and no orders.
    pub fn reset(&mut self) {
        let economy_rules = ModelRules {
            ticks_per_month: self.rules.ticks_per_month,
            ..ModelRules::default()
        };
        self.economy = Economy::new(&self.world, economy_rules, self.rules.seed);
        self.player = Company::new("player", self.rules.company.initial_cash);
        self.competitor = Company::new("competitor", self.rules.company.initial_cash);
        self.player_train = match (&self.consist, &self.schedule, &self.path) {
            (Some(consist), Some(schedule), Some(path)) => Train::starting_at(
                consist.clone(),
                schedule.clone(),
                path.clone(),
                self.start_distance,
            ),
            _ => None,
        };
        self.competitor_train = None;
        self.player_next_start = 0;
        self.competitor_next_start = self.rules.policy.start_tick;
        self.tick = 0;
        self.horizon_months = Some(self.rules.months);
        self.orders.clear();
        self.orders_text.clear();
        self.placed = 0;
        self.network = Network::default();
        self.kept = None;
        self.aside = Aside::default();
        self.live_site = self.site.clone();
        self.stations.clear();
        self.outcome = Outcome::Pending;
        self.player_route = match (&self.path, &self.schedule) {
            (Some(path), Some(schedule)) => Some((path.clone(), schedule.clone())),
            _ => None,
        };
        self.player_stops = None;
        self.cleared.clear();
        self.player_consist = self.consist.clone();
        self.player_train_id = 0;
        self.receipts.clear();
        self.arrivals = Default::default();
        self.names = Names::default();
        self.fleet = self.fleet.take().map(|fleet| Fleet::of(fleet.version()));
        (self.moved, self.ended) = ([0.0; 2], None);
        self.carriage = self
            .carriage
            .take()
            .map(|carriage| Box::new(carriage.restarted()));
        if let Some(pulling) = self.pulling.take() {
            self.pulling = Some(Box::new(pulling.restarted(self.rules.seed)));
        }
        self.restart_industry();
        self.start_rules();
    }

    /// Reproduces the train-anchor placement used by existing checkpoints.
    /// The placement persists across [`Session::reset`].
    ///
    /// The save must carry exactly one train. Its position (terrain cells,
    /// `rt3_kit::rail::train_run`) is matched to the nearest piece of the
    /// run's path, which must be within [`SAVED_TRAIN_TOLERANCE`] cells; the
    /// trip then starts at that piece's distance, at rest, heading for the
    /// next stop beyond it (a mid-route start is not a station stop, and
    /// costs only the part run). The saved speed and the saved destination
    /// index are not applied: the declared movement and schedule drive the
    /// trip. Call before the first step.
    pub fn start_at_saved_train(&mut self, save: &SaveGame) -> Result<SavedPlacement, String> {
        let [record] = save.trains.records.as_slice() else {
            return Err(format!(
                "the save carries {} train records; the saved position needs exactly one",
                save.trains.records.len()
            ));
        };
        self.start_at_train_anchor(record)
    }

    fn start_at_train_anchor(
        &mut self,
        record: &rt3_kit::fixed::FixedBlobRecord,
    ) -> Result<SavedPlacement, String> {
        let run = rt3_kit::rail::train_run(record)
            .ok_or_else(|| "the saved train's position and speed do not read".to_string())?;
        let target = [
            f64::from(run.position[0]) * WORLD_UNITS_PER_CELL,
            f64::from(run.position[1]) * WORLD_UNITS_PER_CELL,
        ];
        let path = self.path.as_ref().ok_or("the session has no path")?;
        let (index, gap) = path
            .points
            .iter()
            .enumerate()
            .map(|(index, point)| {
                (
                    index,
                    crate::exact::hypot(point[0] - target[0], point[1] - target[1]),
                )
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .ok_or_else(|| "the path has no points".to_string())?;
        self.place_saved_train(SavedPlacement {
            basis: SavedPositionBasis::TrainAnchor,
            piece: path.pieces[index],
            point: index,
            distance: path.cumulative[index],
            position: run.position,
            gap_cells: gap / WORLD_UNITS_PER_CELL,
        })
    }

    /// Places the boot trip at the saved lead car projected onto the path.
    /// Falls back to the old train anchor when the lead car's position is unavailable.
    /// Call before the first step.
    pub fn start_at_saved_lead_car(&mut self, save: &SaveGame) -> Result<SavedPlacement, String> {
        let [record] = save.trains.records.as_slice() else {
            return self.start_at_saved_train(save);
        };
        let Some(position) = rt3_kit::rail::lead_car_position(record, &save.cars) else {
            return self.start_at_train_anchor(record);
        };
        let target = position.map(|value| f64::from(value) * WORLD_UNITS_PER_CELL);
        let path = self.path.as_ref().ok_or("the session has no path")?;
        let (index, fraction, gap) = path
            .points
            .windows(2)
            .enumerate()
            .map(|(index, pair)| {
                let [x, z] = [pair[0][0], pair[0][1]];
                let [dx, dz] = [pair[1][0] - x, pair[1][1] - z];
                let [tx, tz] = [target[0] - x, target[1] - z];
                let square = dx * dx + dz * dz;
                let fraction = if square == 0.0 {
                    0.0
                } else {
                    ((tx * dx + tz * dz) / square).clamp(0.0, 1.0)
                };
                (
                    index,
                    fraction,
                    crate::exact::hypot(tx - fraction * dx, tz - fraction * dz),
                )
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .ok_or_else(|| "the path has no segments".to_string())?;
        let start = path.cumulative[index];
        let end = path.cumulative[index + 1];
        let point = index + usize::from(fraction > 0.5);
        let piece = path.pieces[point];
        self.place_saved_train(SavedPlacement {
            basis: SavedPositionBasis::LeadCar,
            piece,
            point,
            distance: start + fraction * (end - start),
            position,
            gap_cells: gap / WORLD_UNITS_PER_CELL,
        })
    }

    fn place_saved_train(&mut self, placement: SavedPlacement) -> Result<SavedPlacement, String> {
        let SavedPlacement {
            position,
            gap_cells,
            distance,
            ..
        } = placement;
        if gap_cells > SAVED_TRAIN_TOLERANCE {
            return Err(format!(
                "the saved train at ({:.2}, {:.2}) is {gap_cells:.2} cells from the nearest piece of the run's path",
                position[0], position[1]
            ));
        }
        let (Some(consist), Some(schedule), Some(path)) =
            (&self.consist, &self.schedule, &self.path)
        else {
            return Err("the session has no route".to_string());
        };
        let train = Train::starting_at(consist.clone(), schedule.clone(), path.clone(), distance)
            .ok_or_else(|| {
            format!(
                "the saved train stands at distance {distance:.1}, past the schedule's last stop"
            )
        })?;
        self.start_distance = distance;
        self.boot_digest.take();
        self.player_train = Some(train);
        Ok(placement)
    }

    /// The loaded world.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// The boot rail line's path; `None` for a session started from a map.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_ref()
    }

    /// The boot rail line's schedule; `None` for a session started from a map.
    pub fn schedule(&self) -> Option<&Schedule> {
        self.schedule.as_ref()
    }

    /// The declared consist: the boot one, the competitor's throughout;
    /// `None` for a session started from a map.
    pub fn consist(&self) -> Option<&Consist> {
        self.consist.as_ref()
    }

    /// The player's train's consist: the boot one until a `BuyTrain`; `None`
    /// at a map start until one is bought.
    pub fn player_consist(&self) -> Option<&Consist> {
        let newest = self.newest().map(|(train, _)| train.consist);
        newest.or(self.player_consist.as_ref())
    }

    /// The player's train's id: 0 at boot, the next after each `BuyTrain`.
    pub fn player_train_id(&self) -> usize {
        self.player_train_id
    }

    /// The economy.
    pub fn economy(&self) -> &Economy {
        &self.economy
    }

    /// The player company.
    pub fn player(&self) -> &Company {
        &self.player
    }

    /// The competitor company.
    pub fn competitor(&self) -> &Company {
        &self.competitor
    }

    /// The player's current trip, if one is under way.
    pub fn player_train(&self) -> &Option<Train> {
        self.newest().map_or(&self.player_train, |(_, trip)| trip)
    }

    /// The competitor's current trip, if one is under way.
    pub fn competitor_train(&self) -> &Option<Train> {
        &self.competitor_train
    }

    /// The tick at which the player's next trip may start.
    pub fn player_next_start(&self) -> u64 {
        self.player_next_start
    }

    /// The tick at which the competitor's next trip may start.
    pub fn competitor_next_start(&self) -> u64 {
        self.competitor_next_start
    }

    /// The session tick.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// The boot rules.
    pub fn rules(&self) -> &SessionRules {
        &self.rules
    }

    /// The horizon in force, in months; `None` is unbounded.
    pub fn horizon_months(&self) -> Option<u32> {
        self.horizon_months
    }

    /// The orders applied since boot, in order, with their ticks.
    pub fn orders(&self) -> &[TimedOrder] {
        &self.orders
    }

    /// The months the session may run: the horizon, or for an unbounded
    /// session the most the economy's month counter holds.
    fn month_limit(&self) -> u32 {
        let horizon = self.horizon_months.unwrap_or(u32::MAX);
        self.scenario_end_months()
            .map_or(horizon, |end| horizon.min(end))
    }

    /// The clock's bound in ticks: the horizon in months times ticks per
    /// month, or `None` when unbounded.
    pub fn horizon_ticks(&self) -> Option<u64> {
        self.horizon_months.map(|months| self.ticks_through(months))
    }

    fn ticks_through(&self, months: u32) -> u64 {
        (u64::from(months) * u64::from(self.rules.ticks_per_month))
            .saturating_sub(self.saved_month_phase())
    }

    /// Applies `order` at the current tick and records it with that tick.
    pub fn apply(&mut self, order: SessionOrder) -> Result<(), Refusal> {
        let places = matches!(
            order,
            SessionOrder::BuildTrackPath(_)
                | SessionOrder::LayTrack { .. }
                | SessionOrder::DoubleTrack { .. }
                | SessionOrder::Electrify { .. }
                | SessionOrder::BuildStation { .. }
                | SessionOrder::BuildStationOnTrack { .. }
                | SessionOrder::BuildTracksideStation { .. }
        );
        // The original's clock and player wait before a choice. Raising the horizon
        // is no move of the game, and a company is founded before the game asks.
        let waits = !matches!(
            order,
            SessionOrder::AnswerChoice { .. }
                | SessionOrder::SetHorizon { .. }
                | SessionOrder::FoundCompany { .. }
        );
        if let Some(asked) = self.asked().filter(|_| waits) {
            let event = asked.event.id;
            return Err(Refusal::Choice(ChoiceRefusal::Open { event }));
        }
        if self.lost.is_some() && !self.is_open_to_anybody(&order) {
            return Err(Refusal::NoCompany);
        }
        self.ended = None;
        let laid = self.track_left.map(|_| self.track_pieces(None));
        match order {
            SessionOrder::AnswerChoice { event, answer } => {
                self.check_answer(event, answer).map_err(Refusal::Choice)?;
                // The order is in the log before what it leads to.
                self.log(order, false);
                self.take_answer(answer);
                return Ok(());
            }
            SessionOrder::SetHorizon { months } => {
                // It must raise the months the session may run; removing a
                // bound of `u32::MAX` months raises nothing and is refused.
                let raised = months.unwrap_or(u32::MAX) > self.month_limit();
                if !raised {
                    return Err(Refusal::HorizonNotRaised {
                        current: self.horizon_months,
                        requested: months,
                    });
                }
                self.horizon_months = months;
            }
            SessionOrder::DoubleTrack { ref stretches } => {
                self.double(stretches).map_err(Refusal::Double)?;
            }
            SessionOrder::Electrify { ref stretches } => {
                self.electrify(stretches).map_err(Refusal::Wire)?;
            }
            SessionOrder::BuildTrackPath(ref path) | SessionOrder::LayTrack { ref path, .. } => {
                let laying = match order {
                    SessionOrder::LayTrack { laying, .. } => laying,
                    _ => Laying::default(),
                };
                self.lay_path(path, laying).map_err(Refusal::Track)?;
            }
            SessionOrder::AssignSchedule {
                train,
                ref stops,
                dwell_ticks,
            } => {
                let route = self
                    .way_of(train, stops, dwell_ticks)
                    .map_err(Refusal::Dispatch)?;
                if self.fleet.is_some() {
                    self.send_train(train, stops, dwell_ticks, route);
                    self.check_connection(stops);
                    self.log(order, false);
                    return Ok(());
                }
                let route = route.way;
                // The new trip starts at the order's tick, at the first stop,
                // as the boot trip starts at tick 0.
                self.player_train = self
                    .player_consist
                    .clone()
                    .and_then(|consist| Train::new(consist, route.1.clone(), route.0.clone()));
                self.set_cruise();
                self.player_route = Some(route);
                self.player_stops = Some(stops.clone());
                self.player_next_start = self.tick;
                self.set_goods_aside();
                if let Some(train) = self.player_train.take() {
                    self.load_goods(&train, 0, false, &CargoChoices::default());
                    self.player_train = Some(train);
                }
                self.check_connection(stops);
            }
            SessionOrder::RemoveLastBuild => {
                // As [`Session::check_undo`], whose ways are then taken.
                let ways = match self.fleet {
                    Some(_) => Some(self.ways_without_last().map_err(Refusal::Undo)?),
                    None => {
                        self.check_undo().map_err(Refusal::Undo)?;
                        None
                    }
                };
                if let Some(station) = self.network.last_station() {
                    // The last thing built is a station: it goes with its own
                    // track, or leaves the track it stands on.
                    self.stations.retain(|built| built.id != station);
                    self.live_site
                        .footprints
                        .retain(|footprint| footprint.slot != station);
                    if let Some(carriage) = &mut self.carriage {
                        carriage.close_station(self.tick, station);
                    }
                    self.forget_station(station);
                }
                if let Some(building) = self.network.last_service() {
                    self.forget_service(building);
                }
                self.network = self.network.without_last().expect("checked");
                self.placed = self.placed.saturating_sub(1);
                let cleared = self.cleared.pop().expect("one cleared route per build");
                self.player.cash += cleared.paid;
                if let Some(ways) = ways {
                    self.take_ways(ways);
                } else if self.player_route.is_none() {
                    self.player_route = cleared.route;
                    self.player_train = cleared.train;
                    self.player_stops = cleared.stops;
                    if let Some(carriage) = &mut self.carriage {
                        carriage.take_up(self.tick, cleared.aboard);
                    }
                } else {
                    self.relabel_kept_route();
                }
                self.count_track();
            }
            SessionOrder::BuildStation { at, heading } => {
                self.check_station(at, heading).map_err(Refusal::Station)?;
                let id = self.build_station(at, heading, 0);
                let paid = self.station_cost().unwrap_or(0.0);
                self.note_station(id, paid);
                self.player.cash -= paid;
                for (point, target) in station_points_by(self.angles, at, heading)
                    .into_iter()
                    .enumerate()
                {
                    self.live_site.stations.push(SnapTarget {
                        at: target,
                        kind: TargetKind::StationPoint {
                            station: id,
                            point: point as u8,
                        },
                    });
                }
            }
            SessionOrder::BuildStationOnTrack {
                path,
                at,
                flipped,
                size,
            } => {
                let (centre, heading) = self
                    .check_station_on_track(path, at, flipped)
                    .map_err(Refusal::Station)?;
                let price = self.price_of_larger(size).map_err(Refusal::Station)?;
                let id = self.build_station(centre, heading, size.index());
                self.network.record_stand(id, path, at);
                self.trains_run_on();
                self.pay_for_station(id, price);
            }
            SessionOrder::BuildService {
                serves,
                path,
                at,
                flipped,
            } => {
                self.build_service(serves, (path, at), flipped)
                    .map_err(Refusal::Station)?;
            }
            SessionOrder::BuildTracksideStation { at, heading, size } => {
                self.build_trackside(at, heading, size)
                    .map_err(Refusal::Station)?;
            }
            SessionOrder::EnlargeStation { station, size } => {
                self.enlarge_station(station, size)
                    .map_err(Refusal::Station)?;
            }
            SessionOrder::BuyAccess { territory } => {
                // Cash alone pays for it: it is no asset, and no cost of the
                // year (`0x004c6a00`).
                let price = self.check_access(territory).map_err(Refusal::Access)?;
                self.player.cash -= price as f64;
                if let (Some(land), Ok(id)) = (&mut self.land, usize::try_from(territory)) {
                    land.access[id] = true;
                }
            }
            SessionOrder::BuyIndustry { works } => {
                self.buy_industry(works).map_err(Refusal::Industry)?;
            }
            SessionOrder::BuildIndustry {
                ref kind,
                at,
                heading,
            } => {
                self.build_industry(kind, at, heading)
                    .map_err(Refusal::Industry)?;
            }
            SessionOrder::SellIndustry { works } => {
                self.sell_industry(works).map_err(Refusal::Industry)?;
            }
            SessionOrder::UpgradeIndustry { works } => {
                self.upgrade_industry(works).map_err(Refusal::Industry)?;
            }
            SessionOrder::ChooseCargo {
                train,
                station,
                ref cargo,
            } => {
                let choice = self
                    .check_cargo(train, station, cargo)
                    .map_err(Refusal::Cargo)?;
                self.choose_cargo(train, station, choice);
            }
            SessionOrder::WaitForCars {
                train,
                station,
                cars,
            } => {
                self.check_least(train, station, cars)
                    .map_err(Refusal::Cargo)?;
                self.wait_for(train, station, cars);
            }
            SessionOrder::TakeCars {
                train,
                station,
                cars,
            } => {
                self.check_most(train, station, cars)
                    .map_err(Refusal::Cargo)?;
                self.take_cars(train, station, cars);
            }
            SessionOrder::AddCars {
                train,
                station,
                extras,
            } => {
                // The same trains can be told so, and the same of their stops.
                self.check_most(train, station, 0).map_err(Refusal::Cargo)?;
                self.add_cars(train, station, extras);
            }
            SessionOrder::Deal(deal @ (Deal::OfferMerger { .. } | Deal::BuyRailway { .. })) => {
                let before = self.changes_by_others();
                self.deal(deal).map_err(Refusal::Money)?;
                self.log(order, false);
                // No track was laid, and the map's rules look at a railway that grew, at
                // once (`0x00427e20`): no undo reaches it.
                if self.changes_by_others() != before {
                    self.count_track();
                    self.go_through([self.placing()]);
                }
                return Ok(());
            }
            SessionOrder::Deal(deal @ Deal::TakeOver { .. }) => {
                self.deal(deal).map_err(Refusal::Money)?;
                self.log(order, false);
                return Ok(());
            }
            SessionOrder::Deal(deal) => {
                self.deal(deal).map_err(Refusal::Money)?;
            }
            SessionOrder::TakeDownTrack { ref stretches } => {
                self.take_down(&TakeDown::Track(stretches.clone()))
                    .map_err(Refusal::TakeDown)?;
            }
            SessionOrder::TakeDownStation { station } => {
                self.take_down(&TakeDown::Station(station))
                    .map_err(Refusal::TakeDown)?;
            }
            SessionOrder::TakeDownService { building } => {
                self.take_down(&TakeDown::Service(building))
                    .map_err(Refusal::TakeDown)?;
            }
            SessionOrder::TakeDownBuilding { building } => {
                self.take_down(&TakeDown::Building(building))
                    .map_err(Refusal::TakeDown)?;
            }
            SessionOrder::SetPriority { train, priority } => {
                self.has_train(train).map_err(Refusal::Retire)?;
                self.set_priority(train, priority);
            }
            SessionOrder::SetSandbox(chosen) => {
                self.set_sandbox(chosen).map_err(Refusal::Sandbox)?;
            }
            SessionOrder::FoundCompany {
                own,
                outside,
                ref name,
                emblem,
            } => {
                let (founding, name) = self
                    .check_founding((own, outside), name, emblem)
                    .map_err(Refusal::Founding)?;
                self.found_company(founding, name, emblem);
            }
            SessionOrder::HeadFor { train, stop } => {
                self.head_for(train, stop).map_err(Refusal::Head)?;
            }
            SessionOrder::NameTrain { train, ref name } => {
                let name = self.check_train_name(train, name).map_err(Refusal::Name)?;
                self.names.trains.set(train, name);
            }
            SessionOrder::NameStation { station, ref name } => {
                let name = self
                    .check_station_name(station, name)
                    .map_err(Refusal::Name)?;
                self.names.stations.set(station, name);
            }
            SessionOrder::RetireTrain { train } => {
                self.check_retire(train).map_err(Refusal::Retire)?;
                self.retire_at_a_loss(train);
            }
            SessionOrder::ReplaceLocomotive {
                train,
                ref locomotive,
            } => {
                let price = self.check_replace(train, locomotive);
                let price = price.map_err(Refusal::Replace)?;
                self.replace_locomotive(train, locomotive, price);
            }
            SessionOrder::BuyTrain {
                ref locomotive,
                ref cars,
            } => {
                let paid = self.price_of(locomotive, cars).map_err(Refusal::Buy)?;
                self.player.cash -= paid;
                let consist = Consist {
                    locomotive: locomotive.clone(),
                    cars: cars.clone(),
                };
                self.player_train_id += 1;
                if self.fleet.is_some() {
                    self.add_train(consist, paid);
                    self.log(order, false);
                    return Ok(());
                }
                self.player_consist = Some(consist);
                // The old train is retired: its trip ends without credit and
                // its route is cleared. Nothing an earlier build kept can
                // come back, since it was the old train's.
                self.player_route = None;
                self.player_train = None;
                self.player_stops = None;
                self.set_goods_aside();
                for build in &mut self.cleared {
                    *build = ClearedRoute {
                        paid: build.paid,
                        route: None,
                        train: None,
                        stops: None,
                        aboard: Aboard::default(),
                    };
                }
            }
        }
        self.count_what_is_laid(laid);
        self.log(order, places);
        Ok(())
    }

    /// Lays a path that the rules of track allow, and pays for it.
    fn lay_path(&mut self, path: &BuildTrackPath, laying: Laying) -> Result<(), TrackRefusal> {
        let world = self.track_world_for(laying);
        self.network.check_order(path, &world)?;
        let how = Laid::of(&path.points, &world);
        let paid = self.track_cost_for(&path.points, laying);
        self.network.record_laid(path, how);
        self.player.cash -= paid;
        self.trains_run_on();
        // Building clears the schedule (orders-v1.md): the current
        // trip ends and no other starts until one is assigned. The
        // build keeps what it cleared, for `RemoveLastBuild`. The
        // trains of a game with several run on instead.
        let aboard = self.set_goods_aside();
        self.cleared.push(ClearedRoute {
            paid,
            route: self.player_route.take(),
            train: self.player_train.take(),
            stops: self.player_stops.take(),
            aboard,
        });
        Ok(())
    }

    /// Builds a station with its own track where one may stand, and pays for it.
    fn build_trackside(
        &mut self,
        at: WorldPoint,
        heading: f64,
        size: StationSize,
    ) -> Result<(), StationRefusal> {
        self.check_trackside_station(at, heading)?;
        let price = self.price_of_larger(size)?;
        let id = self.build_station(at, heading, size.index());
        self.network.record_station_by(self.angles, id, at, heading);
        self.pay_for_station(id, price);
        Ok(())
    }

    /// What a station of a size costs now; `None` in a sandbox.
    pub fn station_price(&self, size: StationSize) -> Option<f64> {
        let small = self.station_cost()?;
        Some(match size {
            StationSize::Small => small,
            _ => (self.price_of_size(size.index()) + 1e-6).trunc(),
        })
    }

    /// The size of station the original's companies give the town with its marker there, by
    /// its houses; `None` where no town stands or the map has no freight.
    pub fn size_for_town(&self, at: WorldPoint) -> Option<StationSize> {
        let at = at.map(|part| part / crate::freight::CELL_UNITS);
        let (houses, _) = self.freight()?.town_houses(at)?;
        Some(StationSize::for_houses(houses))
    }

    /// What a station of a size would sell from at a place; `None` in a game without freight.
    pub fn station_reach(&self, at: WorldPoint, size: StationSize) -> Option<StationReach> {
        let units = crate::freight::CELL_UNITS;
        let freight = self.freight()?;
        let (middle, radius, [houses, others]) =
            freight.reach_of(at.map(|part| part / units), size.index());
        Some(StationReach {
            middle: middle.map(|part| part * units),
            radius: radius * units,
            houses,
            others,
        })
    }

    /// Checks whether a station of a size can be paid for, wherever it is.
    pub fn check_station_price(&self, size: StationSize) -> Result<(), StationRefusal> {
        self.price_of_larger(size).map(|_| ())
    }

    /// The price of a medium or a large station the company can pay for. A small one's is
    /// asked with its place.
    fn price_of_larger(&self, size: StationSize) -> Result<Option<f64>, StationRefusal> {
        let price = self.station_price(size);
        let price = price.filter(|_| size != StationSize::Small);
        if let Some(price) = price {
            afford(price, self.player.cash).map_err(StationRefusal::TooExpensive)?;
        }
        Ok(price)
    }

    /// Checks a [`SessionOrder::EnlargeStation`] as [`Session::apply`] would, without
    /// applying it. Declared: the ground around it is not asked, since a larger station
    /// stands in the way as a small one does here.
    pub fn check_enlarge(&self, station: usize, size: StationSize) -> Result<(), StationRefusal> {
        let there = self.stations.iter().find(|one| one.id == station);
        let there = there.ok_or(StationRefusal::NoSuchStation { station })?;
        if self.bars_now().stations {
            return Err(StationRefusal::Barred);
        }
        if size.index() <= there.size {
            return Err(StationRefusal::NotLarger);
        }
        self.price_of_larger(size).map(|_| ())
    }

    fn enlarge_station(&mut self, station: usize, size: StationSize) -> Result<(), StationRefusal> {
        self.check_enlarge(station, size)?;
        let price = self.station_price(size).unwrap_or(0.0);
        if let Some(there) = self.stations.iter_mut().find(|one| one.id == station) {
            there.size = size.index();
        }
        if let Some(carriage) = &self.carriage {
            carriage.enlarge_station(self.tick, station, size.index());
        }
        self.note_enlarged(station, price);
        self.player.cash -= price;
        Ok(())
    }

    /// [`Session::build_trackside`] of a size, for a company that chooses one: it costs what
    /// that size does.
    fn build_trackside_of(
        &mut self,
        at: WorldPoint,
        heading: f64,
        size: Option<usize>,
    ) -> Result<(), StationRefusal> {
        self.check_trackside_station(at, heading)?;
        let id = self.build_station(at, heading, size.unwrap_or(0));
        self.network.record_station_by(self.angles, id, at, heading);
        let price = size.map(|size| self.price_of_size(size));
        self.pay_for_station(id, price);
        Ok(())
    }

    /// What a company that chooses the size pays for a station; nothing in a sandbox.
    fn price_of_size(&self, size: usize) -> f64 {
        let small = self.prices.as_ref().map(|prices| prices.station);
        let price = small.map(|small| small + crate::builders::LARGER[size]);
        price.map_or(0.0, |price| price * self.dearness("station-build-cost"))
    }

    /// Keeps an order that was applied. The map's rules look at one that
    /// `places` track or a station.
    fn log(&mut self, order: SessionOrder, places: bool) {
        let (tick, text) = (self.tick, order.canonical());
        writeln!(self.orders_text, "order {tick} {text}").unwrap();
        self.orders.push(TimedOrder {
            at_tick: self.tick,
            order,
        });
        if places {
            self.count_track();
            let scenario = self.scenario.as_ref();
            let waits = scenario.is_some_and(|rules| rules.version >= PLACED_SINCE);
            if waits || self.has_city_bonus() {
                self.placed += 1;
            } else {
                self.go_through([self.placing()]);
            }
        }
    }

    /// The map's rules look at what was placed now.
    fn placing(&self) -> Moment {
        Moment::Judge {
            trigger: Trigger::TrackOrStationPlaced,
            date: self.date(),
            day: self.day(),
        }
    }

    /// Tells passengers, mail and troops how much track there is, by which more or
    /// fewer of them travel: in the original's pieces.
    fn count_track(&mut self) {
        // A rival's track is counted with the player's.
        let own = self.guest.is_none() && self.has_express();
        let Some(carriage) = self.carriage.as_ref().filter(|_| own) else {
            return;
        };
        // The original counts all that is on the map, a double piece once (`0x004101e0`).
        let others: usize = self.others().iter().map(|one| one.count().pieces).sum();
        let count = self.track_count(None).pieces + others;
        carriage.freight(self.tick).count_track(count);
    }

    /// Replays `orders` over `boot`: steps to each order's `at_tick`, applies
    /// it, and finally steps to `to_tick`. The result equals the live session
    /// that applied the same orders at the same ticks and stopped at
    /// `to_tick`.
    pub fn replay(
        mut boot: Session,
        orders: &[TimedOrder],
        to_tick: u64,
    ) -> Result<Session, ReplayError> {
        for (index, timed) in orders.iter().enumerate() {
            boot.step_to(Some(index), timed.at_tick)?;
            boot.apply(timed.order.clone())
                .map_err(|refusal| ReplayError::Refused { index, refusal })?;
        }
        boot.step_to(None, to_tick)?;
        Ok(boot)
    }

    fn step_to(&mut self, index: Option<usize>, at_tick: u64) -> Result<(), ReplayError> {
        if at_tick < self.tick {
            return Err(ReplayError::Backwards {
                index,
                at_tick,
                tick: self.tick,
            });
        }
        self.step_ticks(at_tick - self.tick);
        if let Some(asked) = self.asked().filter(|_| self.tick != at_tick) {
            return Err(ReplayError::ChoiceOpen {
                index,
                at_tick,
                event: asked.event.id,
            });
        }
        if self.tick != at_tick {
            return Err(ReplayError::HorizonReached {
                index,
                at_tick,
                tick: self.tick,
            });
        }
        Ok(())
    }

    /// Whether a week ends with this tick: four to a month, as the original's.
    fn week_ends(&self) -> bool {
        let month = u64::from(self.rules.ticks_per_month);
        let clock = self.tick + self.saved_month_phase();
        (1..=4).any(|week| (clock - 1) % month + 1 == month * week / 4)
    }

    /// Advances the run by one fixed tick, if the horizon allows. Before a choice
    /// that is open the clock stands still.
    pub fn step(&mut self) {
        if self.finished() || self.asked().is_some() {
            return;
        }
        let placed = (std::mem::take(&mut self.placed) > 0).then(|| self.placing());
        self.tell_of_posts();
        self.tick += 1;
        self.pass_the_weather();
        self.step_company(true);
        self.step_company(false);
        self.step_fleet();
        self.take_profits();
        self.step_rivals();
        self.take_visits();
        self.step_builders();
        self.follow_others();
        // Four weeks to a month, as the original's. A period's end is judged
        // by the date that ends, its beginning by the next one.
        let of_month =
            (self.tick + self.saved_month_phase()) % u64::from(self.rules.ticks_per_month);
        // What was placed since the last tick comes first, on the day it was placed; before
        // the map's rules the cities look at it.
        self.pay_city_bonus(placed.is_some());
        self.go_through(placed);
        let judge = |trigger, date, day| Moment::Judge { trigger, date, day };
        let week = (1..4).find(|week| of_month == u64::from(self.rules.ticks_per_month) * week / 4);
        if let Some(week) = week.filter(|_| of_month != 0) {
            let (date, ends) = (self.date(), week as u32 * 7);
            let bills = self.bills_by_the_week().then_some(Moment::Trains);
            let ending = [judge(Trigger::WeekEnd, date, ends)].into_iter();
            let begins = [judge(Trigger::WeekBeginning, date, ends + 1)];
            self.go_through(ending.chain(bills).chain(begins));
        }
        if of_month == 0 && self.economy.month() < self.month_limit() {
            let ending = self.date();
            self.economy.step_month();
            // Upkeep is due at the end of each month. It can take the cash
            // below zero; then nothing more can be built. In a game with bonds and
            // shares it comes with the month's other charges.
            if !self.has_money() {
                let mut upkeep = self.yearly_upkeep();
                if self.bills_by_the_week() {
                    // The trains have bills of their own.
                    upkeep -= self
                        .prices
                        .as_ref()
                        .map_or(0.0, |all| self.engines_upkeep(all));
                } else {
                    self.record_train_upkeep();
                }
                self.player.cash -= upkeep / 12.0;
                self.player.costs += upkeep / 12.0;
            }
            self.check_deadline();
            let year_ends = ending.is_some_and(|date| date.month == 12);
            let begins = self.date();
            let mut moments = vec![judge(Trigger::WeekEnd, ending, 28)];
            // The original's economy moves at the ends of February and August.
            let half = ending.filter(|date| matches!(date.month, 2 | 8));
            moments.extend(half.map(|date| Moment::Economy { date }));
            moments.push(judge(Trigger::MonthEnd, ending, 28));
            let cities = ending.filter(|_| self.has_city_bonus());
            moments.extend(cities.map(|date| Moment::Cities { date }));
            if year_ends {
                moments.extend([
                    judge(Trigger::YearEnd, ending, 28),
                    Moment::EndYear,
                    judge(Trigger::YearBeginning, begins, 1),
                ]);
            }
            moments.push(judge(Trigger::MonthBeginning, begins, 1));
            moments.extend(self.towns_change().then_some(Moment::Towns));
            moments.extend(self.bills_by_the_week().then_some(Moment::Trains));
            moments.push(judge(Trigger::WeekBeginning, begins, 1));
            self.go_through(self.with_the_months_money(moments, ending, begins));
        }
    }

    /// Advances `ticks` ticks, stopping at the horizon.
    pub fn step_ticks(&mut self, ticks: u64) {
        for _ in 0..ticks {
            if self.finished() || self.asked().is_some() {
                break;
            }
            self.step();
        }
    }

    /// True once the horizon has been reached.
    /// An unbounded session finishes only at `u32::MAX` months, where the
    /// economy's month counter ends.
    pub fn finished(&self) -> bool {
        self.tick >= self.ticks_through(self.month_limit())
    }

    /// Completed economy months.
    pub fn month(&self) -> u32 {
        self.economy.month()
    }

    /// The live cargo states.
    pub fn cargo(&self) -> &[CargoState] {
        self.economy.cargo()
    }

    fn step_company(&mut self, player: bool) {
        self.moved[usize::from(!player)] = 0.0;
        if player {
            self.ended = None;
        }
        let (train, next_start) = if player {
            (self.player_train.take(), self.player_next_start)
        } else {
            (self.competitor_train.take(), self.competitor_next_start)
        };
        let mut train = match train {
            Some(train) => train,
            None => {
                if self.tick < next_start {
                    return;
                }
                let (path, schedule) = if player {
                    let Some((path, schedule)) = &self.player_route else {
                        return;
                    };
                    (path, schedule)
                } else {
                    // No boot route (a map start): no competitor runs.
                    let (Some(path), Some(schedule)) = (&self.path, &self.schedule) else {
                        return;
                    };
                    (path, schedule)
                };
                let consist = if player {
                    &self.player_consist
                } else {
                    &self.consist
                };
                let Some(consist) = consist else {
                    return;
                };
                let Some(created) = Train::new(consist.clone(), schedule.clone(), path.clone())
                else {
                    return;
                };
                if player {
                    self.player_train = Some(created);
                    self.set_cruise();
                    let created = self.player_train.take().expect("just put there");
                    self.load_goods(&created, 0, false, &CargoChoices::default());
                    created
                } else {
                    created
                }
            }
        };

        let before = calls(&train);
        let from = train.movement.distance;
        train.step();
        self.moved[usize::from(!player)] = train.movement.distance - from;
        if player {
            let [mut paid, _] = self.work_stops(&train, before, &CargoChoices::default(), 0.0);
            if calls(&train).0 != before.0 {
                if let Some(stop) = train.stops.last() {
                    if self.carriage.is_none() && train.finished() {
                        paid = self.declared_fare(&train);
                    }
                    self.note_arrival(self.player_train_id, stop.slot, paid);
                }
            }
        }
        if train.finished() {
            let cargo = match &mut self.carriage {
                Some(carriage) if player => Some(carriage.settle()),
                _ => None,
            };
            let Some(receipt) = self.settle_trip(player, self.player_train_id, &train, cargo)
            else {
                return;
            };
            if player {
                self.keep_receipt(receipt);
                self.player_next_start = self.tick.saturating_add(1);
                self.ended = Some(train);
            } else {
                self.competitor_next_start = next_start
                    .saturating_add(self.rules.policy.interval_ticks)
                    .max(self.tick.saturating_add(1));
            }
            return;
        }

        if player {
            self.player_train = Some(train);
        } else {
            self.competitor_train = Some(train);
        }
    }

    /// What a trip brings where no goods are paid for.
    fn declared_fare(&self, train: &Train) -> f64 {
        let distance = train.movement.path.length() - train.start_distance;
        // The train's own cars: the player's consist can be a bought one.
        let fare = match &self.prices {
            Some(prices) => prices.fare_per_car_unit * distance,
            None => self.rules.company.fare_per_car_trip,
        };
        fare * train.consist.car_count() as f64
    }

    /// Credits a company with a trip that has ended and says what it came to.
    /// `cargo` is what its goods were paid, stop by stop, where it carried the
    /// map's. `None` where the sums run out of numbers.
    fn settle_trip(
        &mut self,
        player: bool,
        id: usize,
        train: &Train,
        cargo: Option<Vec<CargoLine>>,
    ) -> Option<TripReceipt> {
        let ticks = train.movement.tick;
        // A trip placed mid-route is charged for the part it ran.
        let distance = train.movement.path.length() - train.start_distance;
        // Goods are paid for as they arrive, at every stop.
        let revenue = match cargo {
            Some(_) => 0.0,
            None => self.declared_fare(train),
        };
        // Where locomotives differ a train costs its fuel, billed each week.
        let rates = match self.has_pull() {
            true => [0.0; 2],
            false => [
                self.rules.company.cost_per_tick,
                self.rules.company.cost_per_unit,
            ],
        };
        let costs = rates[0] * ticks as f64 + rates[1] * distance;
        let company = if player {
            &mut self.player
        } else {
            &mut self.competitor
        };
        let cash_before = company.cash;
        if !company.credit(revenue, costs) {
            return None;
        }
        let cash_after = company.cash;
        let trips = company.trips;
        if player {
            // What it costs to run a train is declared; the original's line is its fuel.
            self.note_line(Line::Fuel, -costs);
            self.note_line(Line::FreightRevenue, revenue);
        }
        let cargo = cargo.unwrap_or_default();
        let goods: f64 = cargo.iter().map(|line| line.dollars).sum();
        let stops = &train.schedule.stops;
        let label =
            |stop: Option<&Stop>| stop.map_or_else(String::new, |s| s.station.label.clone());
        Some(TripReceipt {
            train: id,
            trip: trips,
            arrived_tick: self.tick,
            elapsed_ticks: ticks,
            from: label(stops.first()),
            to: label(stops.last()),
            dwell_ticks: stops.first().map_or(0, |stop| stop.dwell_ticks),
            cars: train.consist.car_count(),
            distance,
            fare: revenue + goods,
            others: 0.0,
            tick_cost: rates[0] * ticks as f64,
            distance_cost: rates[1] * distance,
            // As if the goods were paid for here too.
            cash_before: cash_before - goods,
            cash_after,
            cargo,
        })
    }

    fn note_arrival(&mut self, train: usize, station: usize, dollars: f64) {
        let (kept, all) = &mut self.arrivals;
        if kept.len() == 2 * ARRIVALS_KEPT {
            kept.drain(..ARRIVALS_KEPT);
        }
        kept.push(Arrival {
            tick: self.tick,
            train,
            station,
            dollars,
        });
        *all += 1;
    }

    /// How often the player's trains arrived somewhere, and the arrivals after the first
    /// `known` of them, as far as they are kept.
    pub fn arrivals_after(&self, known: u64) -> (u64, &[Arrival]) {
        let (kept, all) = &self.arrivals;
        let new = usize::try_from(all.saturating_sub(known)).unwrap_or(usize::MAX);
        (*all, &kept[kept.len() - new.min(kept.len())..])
    }

    fn keep_receipt(&mut self, receipt: TripReceipt) {
        if self.receipts.len() == RECEIPT_LIMIT {
            self.receipts.remove(0);
        }
        self.receipts.push(receipt);
    }

    /// Bind the effective boot inputs. The later network and routes are
    /// deterministic from these inputs and the exact timed order log.
    fn boot_input_digest(&self) -> &[u8; 32] {
        self.boot_digest.get_or_init(|| {
            let terrain = &self.world.terrain;
            let heights: Vec<u8> = terrain
                .heights
                .iter()
                .flat_map(|height| height.to_bits().to_le_bytes())
                .collect();
            let mut out = format!(
                "world {} {} {}\nterrain {} {} {}\n",
                escape(&self.world.map_name),
                self.world.city_records,
                self.world.building_records,
                terrain.rows,
                terrain.cols,
                digest_hex(&rt3_kit::save::sha256(&heights)),
            );
            if let (Some(path), Some(schedule), Some(consist)) =
                (&self.path, &self.schedule, &self.consist)
            {
                write!(out, "path-pieces {}", path.pieces.len()).unwrap();
                for piece in &path.pieces {
                    write!(out, " {piece}").unwrap();
                }
                writeln!(out, "\npath-points {}", path.points.len()).unwrap();
                for &[x, y, z] in &path.points {
                    writeln!(
                        out,
                        "{:016x} {:016x} {:016x}",
                        x.to_bits(),
                        y.to_bits(),
                        z.to_bits()
                    )
                    .unwrap();
                }
                write!(out, "path-distances {}", path.cumulative.len()).unwrap();
                for distance in &path.cumulative {
                    write!(out, " {:016x}", distance.to_bits()).unwrap();
                }
                writeln!(
                    out,
                    "\nstart-distance {:016x}",
                    self.start_distance.to_bits()
                )
                .unwrap();
                writeln!(out, "stops {}", schedule.stops.len()).unwrap();
                for stop in &schedule.stops {
                    writeln!(
                        out,
                        "{} {} {:016x} {}",
                        stop.station.slot,
                        escape(&stop.station.label),
                        stop.distance.to_bits(),
                        stop.dwell_ticks
                    )
                    .unwrap();
                }
                write!(
                    out,
                    "consist {} {}",
                    escape(&consist.locomotive),
                    consist.cars.len()
                )
                .unwrap();
                for car in &consist.cars {
                    write!(out, " {}", escape(car)).unwrap();
                }
            } else {
                out.push_str("route none\n");
            }
            if let Some(start) = &self.start {
                writeln!(out, "scenario-start {}", start.year).unwrap();
            }
            self.write_sandbox(true, &mut out);
            if let Some(calendar) = self.saved_calendar {
                writeln!(out, "saved-calendar {}", calendar.minutes).unwrap();
            }
            if let Some(version) = self.goes_on {
                writeln!(out, "counts {version}").unwrap();
            }
            if self.before.is_some() {
                out.push_str("scenario goes on\n");
            }
            writeln!(out, "\nchain {}", self.chain.len()).unwrap();
            for &(piece, [x, z]) in &self.chain {
                writeln!(out, "{piece} {:016x} {:016x}", x.to_bits(), z.to_bits()).unwrap();
            }
            writeln!(out, "attachments {}", self.attachments.len()).unwrap();
            for attachment in &self.attachments {
                writeln!(
                    out,
                    "{} {} {}",
                    attachment.slot,
                    escape(&attachment.label),
                    attachment.piece
                )
                .unwrap();
            }
            if let Some(objective) = &self.objective {
                writeln!(
                    out,
                    "objective {} {} {} {} {}",
                    escape(&objective.cities[0]),
                    escape(&objective.cities[1]),
                    objective.gold,
                    objective.silver,
                    objective.bronze
                )
                .unwrap();
            }
            if let Some(scenario) = &self.scenario {
                // The rules are the map's, whose digest the boot record has.
                let events = scenario.rules.events().len();
                match scenario.version {
                    // As the first version wrote it.
                    1 => writeln!(out, "rules {events}").unwrap(),
                    version => writeln!(out, "rules {version} {events}").unwrap(),
                }
            }
            if !self.places.is_empty() {
                writeln!(out, "places {}", self.places.len()).unwrap();
                for place in &self.places {
                    writeln!(
                        out,
                        "{} {:016x} {:016x}",
                        escape(&place.name),
                        place.at[0].to_bits(),
                        place.at[1].to_bits()
                    )
                    .unwrap();
                }
            }
            if let Some(prices) = &self.prices {
                write!(out, "prices").unwrap();
                for value in [
                    prices.station,
                    prices.track_per_unit,
                    prices.fare_per_car_unit,
                    prices.upkeep_per_year,
                ] {
                    write!(out, " {:016x}", value.to_bits()).unwrap();
                }
                writeln!(out, " {}", prices.locomotives.len()).unwrap();
                for engine in &prices.locomotives {
                    writeln!(
                        out,
                        "{} {:016x} {:016x}",
                        escape(&engine.name),
                        engine.price.to_bits(),
                        engine.upkeep.to_bits()
                    )
                    .unwrap();
                }
            }
            if let Some(open) = &self.open_water {
                let version = 1 + u32::from(self.water_by_table) + u32::from(self.steep_ground);
                writeln!(out, "bridges {version} {}", open.canonical()).unwrap();
            }
            if let Some(rivers) = &self.rivers {
                writeln!(out, "rivers {}", rivers.canonical()).unwrap();
            }
            if self.serviced {
                writeln!(out, "services {}", crate::services::SERVICES_VERSION).unwrap();
            }
            if let Some(carriage) = &self.carriage {
                writeln!(out, "{}", carriage.boot_line()).unwrap();
                if let Some(version) = carriage.towns_version() {
                    // The plan follows from the map and the seed, as the freight does.
                    writeln!(out, "towns {version}").unwrap();
                }
                if let Some(version) = carriage.community() {
                    writeln!(out, "community {version}").unwrap();
                }
            }
            if let Some(fleet) = &self.fleet {
                writeln!(out, "trains {}", fleet.version()).unwrap();
            }
            if let Some(land) = &self.land {
                writeln!(out, "territories {}", land.map.canonical()).unwrap();
            }
            if let Some(rules) = self.industry_rules() {
                writeln!(out, "industry {}", rules.canonical()).unwrap();
            }
            if let Some(trade) = &self.trade {
                out.push_str(&trade.market.canonical());
            }
            if self.has_express() {
                writeln!(out, "express {EXPRESS_VERSION}").unwrap();
            }
            if self.obstacles.is_some() {
                writeln!(out, "obstacles {}", crate::freight::OBSTACLES_VERSION).unwrap();
            }
            if self.shared_track {
                writeln!(out, "shared-track {SHARED_TRACK_VERSION}").unwrap();
            }
            self.write_offers_at_the_start(&mut out);
            if let Some(weather) = &self.first_weather {
                writeln!(out, "{WEATHER_VERSION} {}", weather.line()).unwrap();
            }
            if self.track_left.is_some() {
                writeln!(out, "track-limit {TRACK_LIMIT_VERSION}").unwrap();
            }
            if self.build_bars != BuildBars::default() {
                let BuildBars {
                    apart,
                    track,
                    stations,
                    trains,
                    replacing,
                    retiring,
                } = self.build_bars;
                let bars = [apart, track, stations, trains].map(u8::from);
                let mut bars = bars.to_vec();
                let version = build_bars_version(self.build_bars);
                if version >= 2 {
                    bars.extend([replacing, retiring].map(u8::from));
                }
                writeln!(out, "build-bars {version} {bars:?}").unwrap();
            }
            self.write_barren(&mut out);
            self.write_seats(true, &mut out);
            if let Some(version) = self.events_version() {
                writeln!(out, "events {version}").unwrap();
            }
            if let Some(line) = self.money_boot_line() {
                writeln!(out, "{line}").unwrap();
            }
            if let Some(stock) = self.stock() {
                out.push_str(&stock.canonical());
            }
            if let Some(standing) = &self.standing {
                let version = crate::standing::STANDING_VERSION;
                let all = rt3_kit::save::sha256(standing.canonical().as_bytes());
                writeln!(out, "standing {version} {}", digest_hex(&all)).unwrap();
            }
            if let Some(level) = self.level {
                writeln!(out, "level {}", level.number()).unwrap();
            }
            if let Some(line) = self.rivals_boot_line() {
                writeln!(out, "{line}").unwrap();
            }
            writeln!(out, "footprints {}", self.site.footprints.len()).unwrap();
            for footprint in &self.site.footprints {
                let provenance = match footprint.provenance {
                    Provenance::Corroborated => "corroborated",
                    Provenance::Declared => "declared",
                };
                write!(
                    out,
                    "{} {} {provenance} {}",
                    footprint.slot,
                    escape(&footprint.building_type),
                    footprint.polygon.len()
                )
                .unwrap();
                for &[x, z] in &footprint.polygon {
                    write!(out, " {:016x} {:016x}", x.to_bits(), z.to_bits()).unwrap();
                }
                out.push('\n');
            }
            writeln!(out, "station-targets {}", self.site.stations.len()).unwrap();
            for target in &self.site.stations {
                write!(
                    out,
                    "{:016x} {:016x} ",
                    target.at[0].to_bits(),
                    target.at[1].to_bits()
                )
                .unwrap();
                match target.kind {
                    TargetKind::ChainEnd { piece, chain } => writeln!(out, "end {piece} {chain}"),
                    TargetKind::InteriorPiece { piece, chain } => {
                        writeln!(out, "interior {piece} {chain}")
                    }
                    TargetKind::StationPoint { station, point } => {
                        writeln!(out, "station {station} {point}")
                    }
                }
                .unwrap();
            }
            rt3_kit::save::sha256(out.as_bytes())
        })
    }

    /// The canonical text hashed for the session snapshot.
    pub fn state_line(&self) -> String {
        self.unhashed_state().line()
    }

    /// The state's text before and after the hash of the freight, and what
    /// that hash is of. With no freight all the text is in the first.
    fn state_parts(&self) -> (String, Option<Unhashed>, String) {
        let (mut head, mut goods) = (String::new(), None);
        let mut out = format!("version {SESSION_VERSION}\n");
        writeln!(out, "boot {}", digest_hex(self.boot_input_digest())).unwrap();
        out.push_str(&format!(
            "rules {} {} {} {:016x} {:016x} {:016x} {:016x} {} {}\n",
            self.rules.ticks_per_month,
            self.rules.months,
            self.rules.seed,
            self.rules.company.fare_per_car_trip.to_bits(),
            self.rules.company.cost_per_tick.to_bits(),
            self.rules.company.cost_per_unit.to_bits(),
            self.rules.company.initial_cash.to_bits(),
            self.rules.policy.start_tick,
            self.rules.policy.interval_ticks
        ));
        out.push_str(&format!(
            "tick {} {} {}\n",
            self.tick,
            self.economy.month(),
            horizon_text(self.horizon_months)
        ));
        for (label, company, train) in [
            ("player", &self.player, &self.player_train),
            ("competitor", &self.competitor, &self.competitor_train),
        ] {
            out.push_str(&format!(
                "company {} {:016x} {:016x} {:016x} {} {}\n",
                label,
                company.cash.to_bits(),
                company.revenue.to_bits(),
                company.costs.to_bits(),
                company.trips,
                match company.first_profitable_trip {
                    Some(trip) => trip.to_string(),
                    None => "none".to_string(),
                }
            ));
            write_trip(&mut out, label, train.as_ref());
        }
        out.push_str(&format!(
            "schedule {} {}\n",
            self.player_next_start, self.competitor_next_start
        ));
        if self.objective.is_some() || self.scenario.is_some() {
            writeln!(out, "outcome {}", self.outcome.canonical()).unwrap();
        }
        out.push_str(&self.rules_state.canonical());
        self.economy.write_session_state(&mut out);
        if let Some(carriage) = &self.carriage {
            write!(out, "freight {}", carriage.state_line()).unwrap();
            goods = Some(carriage.unhashed(self.tick));
            head = std::mem::take(&mut out);
            out.push('\n');
        }
        self.write_fleet(&mut out);
        self.write_offers(&mut out);
        if let Some(weather) = &self.weather {
            writeln!(out, "{}", weather.line()).unwrap();
        }
        self.write_pull(&mut out);
        if let Some(land) = &self.land {
            out.push_str("access");
            for id in (0..land.access.len()).filter(|id| land.access[*id]) {
                write!(out, " {id}").unwrap();
            }
            out.push('\n');
        }
        self.write_industry(&mut out);
        self.power.write(&mut out);
        self.write_seeding(&mut out);
        self.write_seats(false, &mut out);
        if let Some(trade) = &self.trade {
            out.push_str(&trade.effects.canonical());
        }
        self.write_sandbox(false, &mut out);
        self.write_events(&mut out);
        self.write_money(&mut out);
        self.aside.write(&mut out, "player");
        self.write_rivals(&mut out);
        self.names.write(&mut out);
        if let Some(left) = self.track_left {
            writeln!(out, "track-left {left}").unwrap();
        }
        if let Some((date, loss)) = &self.lost {
            writeln!(out, "lost {} {} {loss:?}", date.year, date.month).unwrap();
        }
        out.push_str(&format!("orders {}\n", self.orders.len()));
        out.push_str(&self.orders_text);
        match goods {
            Some(goods) => (head, Some(goods), out),
            None => (out, None, head),
        }
    }

    /// SHA-256 of [`Session::state_line`].
    pub fn state_digest(&self) -> [u8; 32] {
        self.unhashed_state().digest()
    }

    /// The state as it is now, for its digest to be taken elsewhere: a map's
    /// freight is megabytes to hash, and the session can go on meanwhile.
    pub fn unhashed_state(&self) -> UnhashedState {
        let (head, goods, tail) = self.state_parts();
        UnhashedState { head, goods, tail }
    }
}

/// A session's state on its way to its digest ([`Session::unhashed_state`]).
pub struct UnhashedState {
    head: String,
    goods: Option<Unhashed>,
    tail: String,
}

impl UnhashedState {
    fn line(self) -> String {
        let mut line = self.head;
        for byte in self.goods.into_iter().flat_map(Unhashed::digest) {
            write!(line, "{byte:02x}").unwrap();
        }
        line + &self.tail
    }

    /// What [`Session::state_digest`] would have given.
    pub fn digest(self) -> [u8; 32] {
        rt3_kit::save::sha256(self.line().as_bytes())
    }
}

/// A train's line in the digest's text.
fn write_trip(out: &mut String, label: &str, train: Option<&Train>) {
    let Some(train) = train else {
        out.push_str(&format!("train {label} idle\n"));
        return;
    };
    let (piece, position) = train.movement.position();
    let (next_stop, dwell_remaining) = train.schedule_progress();
    out.push_str(&format!(
        "train {} {} {:016x} {:016x} {} {} {:016x} {:016x} {:016x} {} {} {:016x}\n",
        label,
        train.movement.tick,
        train.movement.distance.to_bits(),
        train.movement.speed.to_bits(),
        train.movement.stopped,
        piece,
        position[0].to_bits(),
        position[1].to_bits(),
        position[2].to_bits(),
        next_stop,
        dwell_remaining,
        train.start_distance.to_bits(),
    ));
}

/// How many stops a train has reached and how many it has left.
fn calls(train: &Train) -> (usize, usize) {
    let left = train.stops.iter().filter(|stop| stop.departure.is_some());
    (train.stops.len(), left.count())
}

fn matches_resolved_consist(save: &SaveGame, consist: &Consist, has_tender: bool) -> bool {
    let count = consist.car_count().checked_add(1 + usize::from(has_tender));
    save.trains.records.len() == 1 && count == Some(save.cars.records.len())
}

/// The save's stations whose decoded track link names a piece of the saved
/// chain, in station-record order.
fn save_attachments(save: &SaveGame, chain: &[(usize, WorldPoint)]) -> Vec<StationAttachment> {
    save.stations
        .records
        .iter()
        .filter_map(|record| {
            let links = station_links(record)?;
            let track_slot = usize::try_from(links.track_slot?).ok()?;
            let piece = chain.iter().map(|(piece, _)| *piece).find(|piece| {
                save.track
                    .records
                    .get(*piece)
                    .is_some_and(|track| track.slot == track_slot)
            })?;
            let label = station_name(record)
                .map(|name| String::from_utf8_lossy(name.name_bytes).into_owned())
                .unwrap_or_default();
            Some(StationAttachment {
                slot: usize::try_from(links.station_slot).ok()?,
                label,
                piece,
            })
        })
        .collect()
}

fn saved_route_path(save: &SaveGame, path: &Path) -> Option<(Path, Schedule, SavedRouteStart)> {
    let routes = resolved_train_routes(&save.trains, &save.stations, &save.track)?;
    let [route] = routes.as_slice() else {
        return None;
    };
    if route.destinations.len() < 2 {
        return None;
    }
    let mut stations = Vec::with_capacity(route.destinations.len());
    let mut track_slots = Vec::with_capacity(route.destinations.len());
    let mut track_waypoints = Vec::new();
    let mut points = Vec::with_capacity(route.destinations.len());
    for (destination_index, destination) in route.destinations.iter().enumerate() {
        let (station, track_slot) = match destination {
            ResolvedTrainDestination::Station {
                station,
                track_slot: Some(track_slot),
            } => {
                let station = Station {
                    slot: usize::try_from(station.station_slot).ok()?,
                    label: String::from_utf8_lossy(station.name_bytes).into_owned(),
                };
                (Some(station), *track_slot)
            }
            ResolvedTrainDestination::Track { track_slot }
                if destination_index > 0 && destination_index + 1 < route.destinations.len() =>
            {
                (None, *track_slot)
            }
            _ => return None,
        };
        let slot = usize::try_from(track_slot).ok()?;
        let point = path
            .pieces
            .iter()
            .position(|&piece| save.track.records[piece].slot == slot)?;
        if let Some(station) = station {
            stations.push((station, destination_index));
            track_slots.push(track_slot);
        } else {
            track_waypoints.push(SavedTrackWaypoint {
                destination_index,
                track_slot,
            });
        }
        points.push(point);
    }
    for pair in stations.windows(2) {
        let from = pair[0].1;
        let to = pair[1].1;
        let direction = points[from].cmp(&points[to]);
        if direction == std::cmp::Ordering::Equal
            || points[from..=to]
                .windows(2)
                .any(|pair| pair[0].cmp(&pair[1]) != direction)
        {
            return None;
        }
    }

    let anchors: Vec<_> = stations.iter().map(|(_, index)| points[*index]).collect();
    let (segment, offsets) = path.through_points(&anchors)?;
    let terminal = segment.points.len() - 1;
    let stops = stations
        .into_iter()
        .zip(offsets)
        .map(|((station, _), point)| Stop {
            station,
            distance: segment.cumulative[point],
            dwell_ticks: if point == terminal {
                0
            } else {
                DEFAULT_DWELL_TICKS
            },
        })
        .collect();
    let schedule = Schedule::new(stops, segment.length())?;
    Some((
        segment,
        schedule,
        SavedRouteStart {
            track_slots,
            track_waypoints,
            current_destination: route.current_destination,
        },
    ))
}

fn horizon_text(months: Option<u32>) -> String {
    match months {
        Some(months) => months.to_string(),
        None => "none".to_string(),
    }
}

fn digest_hex(digest: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for byte in digest {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\|"),
            ' ' => out.push_str("\\s"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::company::{CompanyRules, CompetitorPolicy};
    use rt3_kit::rail::TrackPiece;
    use rt3_kit::terrain::HeightGrid;

    /// #150: two sessions equal in every other field differ when only the
    /// next-start counters differ (M9 claim C3). The counters cannot be
    /// set from outside the session, so this test lives here.
    #[test]
    fn session_digest_covers_the_ai_schedule() {
        let base = one_month_session();
        let mut player = one_month_session();
        player.player_next_start += 1;
        let mut competitor = one_month_session();
        competitor.competitor_next_start += 1;
        assert_ne!(base.state_digest(), player.state_digest());
        assert_ne!(base.state_digest(), competitor.state_digest());
        assert_ne!(player.state_digest(), competitor.state_digest());
    }

    /// #147: an unbounded session stops where the economy's month counter
    /// ends instead of overflowing it.
    #[test]
    fn an_unbounded_session_stops_at_the_last_economy_month() {
        let mut session = one_month_session();
        session
            .apply(SessionOrder::SetHorizon { months: None })
            .unwrap();
        session.tick = u64::from(u32::MAX) - 1;
        session.economy.set_month_for_test(u32::MAX - 1);
        session.step();
        assert_eq!(
            (session.tick, session.month()),
            (u64::from(u32::MAX), u32::MAX)
        );
        assert!(session.finished());
        session.step();
        assert_eq!(
            (session.tick, session.month()),
            (u64::from(u32::MAX), u32::MAX)
        );
    }

    /// #160 (M9 C3): after a checkpoint, a change to the economy, a
    /// company, the AI trip schedule or a train's movement alone changes
    /// the session digest. The fields are private, so this test lives here.
    #[test]
    fn session_digest_covers_each_part_after_a_checkpoint() {
        let mut base = synthetic_session(
            6,
            vec![rt3_kit::typed::CargoType {
                name: "Coal".to_string(),
                price: 10.0,
                factor: 0.2,
                category: 0,
                icon: 0,
                car_type: "Hopper".to_string(),
                index: 0,
            }],
        );
        base.step_ticks(3);
        assert!(
            base.player_train.is_some(),
            "the player's trip is under way"
        );
        let checkpoint = base.state_digest();

        let mut economy = base.clone();
        economy.economy.cargo_mut_for_test()[0].price += 0.0000001;
        let mut company = base.clone();
        company.player.cash += 0.0000001;
        let mut schedule = base.clone();
        schedule.competitor_next_start += 1;
        let mut movement = base.clone();
        movement
            .player_train
            .as_mut()
            .expect("player train")
            .movement
            .distance += 0.0000001;

        let digests = [
            economy.state_digest(),
            company.state_digest(),
            schedule.state_digest(),
            movement.state_digest(),
        ];
        for (index, digest) in digests.iter().enumerate() {
            assert_ne!(*digest, checkpoint, "perturbation {index}");
            for other in &digests[index + 1..] {
                assert_ne!(digest, other, "perturbation {index}");
            }
        }
    }

    #[test]
    fn session_digest_covers_cargo_price_factors_at_boot() {
        let cargo = rt3_kit::typed::CargoType {
            name: "Coal".to_string(),
            price: 10.0,
            factor: 0.2,
            category: 0,
            icon: 0,
            car_type: "Hopper".to_string(),
            index: 0,
        };
        let mut low = synthetic_session(6, vec![cargo.clone()]);
        let mut high = synthetic_session(
            6,
            vec![rt3_kit::typed::CargoType {
                factor: 0.8,
                ..cargo
            }],
        );
        let low_boot = low.state_digest();
        let high_boot = high.state_digest();
        low.step();
        high.step();
        assert_ne!(low.cargo()[0].price, high.cargo()[0].price);
        assert_ne!(low_boot, high_boot);
    }

    #[test]
    fn session_digest_covers_the_boot_consist() {
        let mut empty = synthetic_session(400, Vec::new());
        let mut loaded = Session::new(
            empty.world.clone(),
            empty.path.clone().unwrap(),
            empty.schedule.clone().unwrap(),
            Consist {
                cars: vec!["Car".to_owned()],
                ..empty.consist.clone().unwrap()
            },
            empty.rules,
        )
        .unwrap();
        let empty_boot = empty.state_digest();
        let loaded_boot = loaded.state_digest();
        empty.step_ticks(400);
        loaded.step_ticks(400);
        assert_ne!(empty.player().revenue, loaded.player().revenue);
        assert_ne!(empty_boot, loaded_boot, "the consist changes revenue");
    }

    /// A one-month session of one tick per month on a two-piece line.
    #[test]
    fn a_trip_receipt_splits_what_the_company_was_credited() {
        let mut session = synthetic_session(40, Vec::new());
        assert!(session.trip_receipts().is_empty());
        let before = session.state_digest();
        session.step_ticks(40);
        let trips = session.player().trips;
        assert!(trips >= 2, "the run completes several trips: {trips}");
        let receipts = session.trip_receipts();
        assert_eq!(receipts.len() as u64, trips.min(RECEIPT_LIMIT as u64));
        // The receipts chain the company's cash and add up to its books.
        let mut cash = 0.0;
        for (index, receipt) in receipts.iter().enumerate() {
            assert_eq!(receipt.trip, index as u64 + 1);
            assert_eq!((receipt.from.as_str(), receipt.to.as_str()), ("A", "B"));
            assert_eq!(receipt.cash_before, cash);
            assert!((receipt.cash_after - cash - receipt.net()).abs() < 1e-9);
            assert_eq!(receipt.fare, 250.0 * receipt.cars as f64);
            assert_eq!(receipt.tick_cost, 0.5 * receipt.elapsed_ticks as f64);
            assert!((receipt.distance_cost - 0.05 * receipt.distance).abs() < 1e-12);
            cash = receipt.cash_after;
        }
        assert_eq!(cash, session.player().cash);
        let fares: f64 = receipts.iter().map(|receipt| receipt.fare).sum();
        assert_eq!(fares, session.player().revenue);
        // The log is a view: the digest has no part of it.
        assert_ne!(before, session.state_digest());
        session.reset();
        assert!(session.trip_receipts().is_empty());
        assert_eq!(session.state_digest(), before);
    }

    #[test]
    fn the_receipt_log_keeps_the_latest_trips() {
        let mut session = synthetic_session(400, Vec::new());
        session.step_ticks(400);
        let trips = session.player().trips;
        assert!(trips > RECEIPT_LIMIT as u64, "{trips} trips");
        let receipts = session.trip_receipts();
        assert_eq!(receipts.len(), RECEIPT_LIMIT);
        assert_eq!(receipts.last().unwrap().trip, trips);
        assert_eq!(receipts[0].trip, trips - RECEIPT_LIMIT as u64 + 1);
    }

    fn one_month_session() -> Session {
        synthetic_session(1, Vec::new())
    }

    /// A session of `months` months, one tick per month, on a two-piece
    /// line, over a world with `cargo`.
    fn synthetic_session(months: u32, cargo: Vec<rt3_kit::typed::CargoType>) -> Session {
        let world = World {
            map_name: "synthetic".to_string(),
            terrain: HeightGrid {
                offset: 0,
                rows: 1,
                cols: 1,
                heights: vec![0.0],
                nan_cells: 0,
                zero_cells: 1,
            },
            city_records: 0,
            building_records: 0,
            cargo,
        };
        let path = Path::from_graph(&TrackGraph::from_pieces(vec![
            TrackPiece {
                origin: [0.0, 0.0, 0.0],
            },
            TrackPiece {
                origin: [10.0, 0.0, 0.0],
            },
        ]))
        .unwrap();
        let station = |slot, label: &str| Station {
            slot,
            label: label.to_string(),
        };
        let schedule = Schedule::new(
            vec![
                Stop {
                    station: station(0, "A"),
                    distance: 0.0,
                    dwell_ticks: 0,
                },
                Stop {
                    station: station(1, "B"),
                    distance: path.length(),
                    dwell_ticks: 0,
                },
            ],
            path.length(),
        )
        .unwrap();
        let consist = Consist {
            locomotive: "L".to_string(),
            cars: Vec::new(),
        };
        let rules = SessionRules {
            ticks_per_month: 1,
            months,
            seed: 0,
            company: CompanyRules::default(),
            policy: CompetitorPolicy {
                start_tick: 1,
                interval_ticks: 1,
            },
        };
        Session::new(world, path, schedule, consist, rules).unwrap()
    }
}
