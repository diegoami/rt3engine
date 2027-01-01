//! The session behind the window (milestone 9 claims C5 and C6, #197): the
//! client core over a live [`Session`], with no window, graphics or clock
//! of its own, so it is driven by [`Poll`]s in a test with no display.
//!
//! One poll goes through [`Translator`] to the core's [`InputEvent`]s; the
//! core drafts against the session's own track world (so a draft is one the
//! session accepts); the host applies each draft to the session as a
//! session order, in the order produced and as the session's only writer,
//! which is the core's host contract. The session keeps the order log
//! ([`Session::orders`]): replaying it over the boot session reproduces the
//! digest (C5).
//!
//! Time is the host's: [`SessionHost::advance`] steps the session, so every
//! order carries the tick it was applied at.
//!
//! **Persistence** is an [`OrderSink`] the host calls around each order:
//! `before` makes the current tick durable, the order is applied to a *copy*
//! of the session, the sink commits it, and only then does the copy become
//! the session. So the session never holds an order the files do not, and a
//! write that fails leaves the session as it was, with the failure in the
//! message area. `rt3play::store` is the sink over a joined checkpoint and
//! log pair (`rt3ctl`'s `SessionStore`).

mod aiming;
mod alone;
mod bank;
mod cargo;
mod cargomap;
pub(crate) mod countries;
pub(crate) use cargomap::colour as on_scale;
mod book;
mod bursts;
mod clearing;
mod exchange;
mod founding;
mod in_the_way;
mod laying;
mod motion;
mod news;
mod next;
mod novelty;
mod overlook;
pub mod planned;
mod rivals;
mod services;
mod signs;
mod standing;
pub(crate) use standing::left_out;
mod takedown;
mod trains;
mod views;
mod works;

use std::cell::RefCell;

use client_core::input::{ClickRecogniser, InputEvent, Key, Mods};
use client_core::scene::{self, ModelInput, PlayerPathInput, Scene, SceneInput};
use client_core::session_scene::{
    draft_input, drawn_trains, scene_input, segment_grades, standing_input, train_input,
    DrawnTrain, SavedTrack,
};
use client_core::view::ViewState;
use client_core::{ClientCore, Tool, WorldPoint};
use engine::carriage::{CargoChoice, Extras, Goods, MOST_CARS};
use engine::industry::{IndustryRefusal, BUILT_WORKS_BASE};
use engine::market;
use engine::money::Deal;
use engine::services::Serves;
use engine::session::{
    Place, Priority, Refusal as SessionRefusal, Session, SessionOrder, StationReach, StationSize,
    TimedOrder, TrainStatus, Work,
};
use engine::track::{
    distance, grade_band, shown_grade, station_polygon, station_track, End, GradeBand, Join,
    Network, Refusal as TrackRefusal, StationRefusal, TargetKind, TrackWorld, SHOWN_GRADE,
    STATION_CATCHMENT, TERRAIN_CELL_UNITS,
};

use engine::schedule::Consist;
use rt3_kit::profile::Profile;
use rt3_kit::typed::plain_name;
use rt3_kit::typed::Power;
use rt3ctl::session_cmd::SessionStore;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use crate::chrome::Named;
use crate::clock::Speed;
use crate::goal::{self, Goal};
use crate::landmarks::Style;
use crate::level;
use crate::on_card::{self, Near, OnCard};
pub(crate) use bank::{cents, count, done, shortened};
pub(crate) use book::dollars;
pub(crate) use exchange::MANY;

use crate::railway::{
    BankPage, CargoSheet, EngineView, Larger, LedgerPage, Railway, RightsView, StationView,
    StopView,
};
use crate::skin::Skin;
use crate::sounds::nature::Land;
use crate::store::StoreSink;
use crate::{
    assets::{Assets, VehicleModel, STATIONS},
    chrome::{Activity, Camera, ChromeState, Files, Guide, Town},
    draw_in, ground, ground_through, key_event, overlay, words, world, Ground, HostKey, Poll,
    Projection, Translator, ViewError,
};
use client_core::scene::TerrainLayer;
use client_core::view::ZoomLevel;
use raster2d::Frame;

/// How large a thing is drawn, beside one in the middle, that has a name or a
/// mark over it in perspective.
const LEAST_NEARNESS: f64 = 0.3;

/// Half the length of what is seen of a train from afar, in world units.
const TRAIN_SIZE: f64 = 40.0;

/// Where the host keeps what it does: called around each order, and when
/// saving. An error is worded for the player.
pub trait OrderSink {
    /// Before an order is applied: make the session's current tick durable.
    fn before(&mut self, session: &Session) -> Result<(), String>;
    /// An order `session` has just applied at its tick: commit it.
    fn committed(&mut self, session: &Session, order: &SessionOrder) -> Result<(), String>;
    /// Save and quit: make the session's current tick durable.
    fn save(&mut self, session: &Session) -> Result<(), String>;

    /// Where the session is kept, in a few words for the window (#314).
    fn kept_in(&self) -> String {
        String::new()
    }

    /// The installation profile the session is played under (#458).
    fn profile(&self) -> Profile {
        Profile::default()
    }

    /// Opens the session again as it was last kept (#314): the session,
    /// and the save's pieces to draw. The sink lets go of where it is
    /// kept first, and takes it back with [`OrderSink::lock_again`] when
    /// it cannot reopen.
    fn reopen(&mut self) -> Result<(Session, SavedTrack), String> {
        Err("this session is not kept in a file".to_string())
    }

    /// Takes back the hold on where the session is kept, after a
    /// [`OrderSink::reopen`] that failed. An error means another program
    /// has it: the sink writes nothing more.
    fn lock_again(&mut self) -> Result<(), String> {
        Ok(())
    }

    /// Keeps a copy of the session as it is now under a name of the player's. The session goes
    /// on where it is kept.
    fn keep_state(&mut self, _session: &Session, _title: &str) -> Result<(), String> {
        Err("this session is not kept in a file".to_string())
    }

    /// The states of the scenario that have such names already, and the date of each.
    fn states(&self, _session: &Session) -> Vec<(String, String)> {
        Vec::new()
    }

    /// The original's models the session is drawn with, when the sink read
    /// them: a reopened session draws with the same.
    fn models(&self) -> Option<Rc<Assets>> {
        None
    }
}

/// A client action that was refused or could not be saved.
#[derive(Debug, Clone, PartialEq)]
pub enum ActionError {
    Refused(SessionRefusal),
    NotSaved(String),
    /// The pair could not be reopened; the session in the window stays.
    NotReopened(String),
}

/// What the last save or reopen did, as the window's message bar shows it
/// (#314).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// Nothing has been saved or reopened yet.
    Untried,
    /// The session was saved at this tick.
    Saved(u64),
    /// The last save failed.
    NotSaved,
    /// The session was reopened at this tick.
    Reopened(u64),
    /// The last reopen failed; the session in the window stayed.
    NotReopened,
}

impl Kept {
    /// The few words the message bar shows beside Save and Reopen, if any.
    pub fn label(&self) -> Option<String> {
        match self {
            Kept::Untried => None,
            Kept::Saved(tick) => Some(format!("Saved at tick {tick}")),
            Kept::NotSaved => Some("Not saved".to_string()),
            Kept::Reopened(tick) => Some(format!("Loaded at tick {tick}")),
            Kept::NotReopened => Some("Not loaded".to_string()),
        }
    }

    /// Whether the last save or reopen succeeded.
    pub fn ok(&self) -> bool {
        matches!(self, Kept::Saved(_) | Kept::Reopened(_))
    }
}

/// What the Station tool would build where the pointer is (#312).
#[derive(Debug, Clone, PartialEq)]
pub struct StationPreview {
    /// The picked site: the world point under the pointer.
    pub at: WorldPoint,
    /// The heading a station there would have, in radians.
    pub heading: f64,
    /// The footprint's corners, in order.
    pub polygon: Vec<WorldPoint>,
    /// The track it would bring along: both ends, where the player's track
    /// can join, and the middle, where trains stop.
    pub track: [WorldPoint; 3],
    /// On track that is there: where its trains would stop. Then it brings
    /// none along.
    pub stands_at: Option<WorldPoint>,
    /// The towns it would serve, nearest first.
    pub serves: Vec<String>,
    /// What it would take passengers and mail from, in a game with freight.
    pub reach: Option<StationReach>,
    /// Why the session would refuse it, if it would.
    pub refusal: Option<StationRefusal>,
}

/// What the Track tool's next click would do where the pointer is (#312).
#[derive(Debug, Clone, PartialEq)]
pub struct TrackPreview {
    /// The point the click would take.
    pub at: WorldPoint,
    /// What the draft's end would be there.
    pub end: End,
    /// Why a draft ending at the pointer would be refused now, if it
    /// would.
    pub refusal: Option<TrackRefusal>,
    /// The steepest grade of the draft up to the pointer, in percent as the original
    /// shows it, and its band.
    pub grade: Option<(f64, GradeBand)>,
}

/// What one poll comes to, applied in the order the poll reported it.
enum Pending {
    /// A key the host answers itself.
    Key(HostKey),
    /// An input event for the core.
    Event(InputEvent),
}

/// The client core over a session, shown in one of two views over the same
/// view state: the 2D view (as in milestone 9) or the 3D view.
pub struct SessionHost {
    session: Session,
    saved: SavedTrack,
    core: ClientCore,
    translator: Translator,
    width: u32,
    height: u32,
    projection: Projection,
    /// How much larger the picture is drawn than the view's zoom.
    lens: f64,
    /// Track that is there and is not shown yet to one who watches; and from near the train
    /// that alone has its name, if any.
    unlaid: Vec<Vec<WorldPoint>>,
    near: Option<Option<usize>>,
    /// The game is watched: nobody has to be told what to do next.
    watched: bool,
    /// The session's terrain as the scene draws it, for the 3D view's ray
    /// cast. A session's terrain does not change, so it is read once; the ground under
    /// buildings is made flat in it.
    terrain: Option<TerrainLayer>,
    levelled: level::Levelled,
    levelled_for: Option<(usize, usize)>,
    /// The original's models the 3D view draws over the session's trains
    /// and stations (milestone 10 claim C3), read once from the
    /// installation. `None` keeps the declared geometry.
    assets: Option<Rc<Assets>>,
    /// The lettering of the towns' names, when the window has the
    /// original's.
    skin: Option<Rc<Skin>>,
    /// The authored houses that mark a town the map holds no dwellings for.
    town_houses: world::TownHouses,
    /// Whether the view follows the chosen train (V6).
    following: bool,
    /// The train the player chose, in a game with several.
    chosen: Option<usize>,
    /// How far the clock is from the last tick to the next, from 0 to 1. The
    /// trains are drawn that far on their way of the last tick.
    between: f64,
    /// The last step of the clock found the session at its end.
    over: bool,
    /// The ground, the track and the buildings as they were last drawn, which
    /// stay while only trains move.
    behind: RefCell<Option<Behind>>,
    /// The condition of the goal whose places are being shown, and which of them
    /// was shown last.
    found: Option<(usize, usize)>,
    /// The station being inspected, whose coverage stays drawn (P6).
    inspected: Option<usize>,
    /// How many of the core's drafts the session has been given.
    applied: usize,
    /// The last order the session refused after the core drafted it, until
    /// the next order it accepts.
    session_refusal: Option<SessionRefusal>,
    /// Where orders are kept, if anywhere.
    sink: Option<Box<dyn OrderSink>>,
    /// The last failure to keep an order or a save, until the next success.
    storage_error: Option<String>,
    /// Why the last reopen failed, until the next save or reopen succeeds.
    reopen_error: Option<String>,
    /// What the last save or reopen did (#314).
    kept: Kept,
    /// The drag that lays track, from its press to its release.
    grab: Option<Grab>,
    /// Whether the last poll had the primary button down.
    pressed: bool,
    /// What happened on the last objective-route attempt in the Track tool.
    route_notice: Option<String>,
    /// How many stations there were and what the line cost when Route last
    /// found one the company could not pay for.
    unpaid_route: Option<(usize, i64)>,
    /// Which way the Station tool's dial turned by itself.
    aim: aiming::Aim,
    /// The world point under the pointer as of the last poll, for the
    /// rubber band of a draft.
    pointer: Option<WorldPoint>,
    /// Where the pointer was when a click built the last station, until it leaves
    /// that place or presses again: nothing is refused there meanwhile.
    built_at: Option<WorldPoint>,
    /// The outline of the ground the viewport shows, as it was last read, and
    /// the view it was read for ([`SessionHost::read_outline`]).
    outline: Vec<WorldPoint>,
    outline_read: Vec<WorldPoint>,
    outline_key: Option<(ViewState, Projection, [f64; 2])>,
    /// What the scenario asks for, as it was last read.
    goal: RefCell<Option<ReadGoal>>,
    /// What the radar shows of everybody's railways, and what it was read for.
    holdings: RefCell<Option<(signs::HoldingsKey, Rc<crate::chrome::Holdings>)>>,
    /// The company's track as lines, by how many orders and how many pieces of track there
    /// were, where it has a wire.
    wired: RefCell<Option<([usize; 2], Vec<engine::standing::Line>)>>,
    /// The territory the chosen tool was refused in for want of rights.
    wanted: Option<i32>,
    /// The page at which the ledger is open in the window.
    ledger: Option<LedgerPage>,
    /// The company that its page is of.
    ledger_of: Option<u32>,
    /// The page of the cargoes, and the month it was worked out in.
    cargo_book: RefCell<Option<(u32, crate::railway::LedgerLists)>>,
    /// The map of a cargo, while it is open, and how many there were.
    cargo_map: Option<cargomap::CargoMap>,
    /// What lies at each station, while they are listed.
    station_loads: trains::StationLoads,
    cargo_maps: u64,
    /// Another overview that is open, as it was worked out.
    overlook: Option<overlook::Open>,
    /// How many overviews were worked out.
    overlooked: u64,
    /// The page of the company's or the player's money that is open, and the deal asked
    /// about.
    bank: (Option<BankPage>, Option<Deal>),
    /// What the plan of the month would build, and which of it is in hand.
    planned: (Vec<planned::Planned>, Option<usize>),
    /// The part of the picture that the plan leaves free.
    planned_room: Option<[f64; 4]>,
    /// How the company is to be founded, while the window for it is open.
    drafted: Option<crate::railway::Draft>,
    /// Whether the window lists the companies.
    companies: bool,
    /// The borders on the ground: the map's, which do not change.
    borders: Vec<[WorldPoint; 2]>,
    /// What the player does with industry, and the clicks that are for it.
    dealing: works::Dealing,
    /// What happened so far. The window's panel shows it.
    log: Rc<std::cell::RefCell<crate::log::Log>>,
    /// The tower or the shed the station pane places beside the track.
    placing: Option<Serves>,
    /// What a train runs short of, by the orders and the month it was looked for at.
    advice: RefCell<services::Advice>,
    works_clicks: ClickRecogniser,
    /// What the player takes down, while the Track tool does that.
    taking: takedown::Taking,
    /// How the Track tool lays: what its pane's buttons chose.
    laid_as: engine::laying::Laying,
    /// The locomotive the player chose for the next purchase, by its catalogue
    /// name, and those that were on sale in the month they were looked at last.
    engine: Option<String>,
    /// The train that the train window finds another locomotive for.
    replacing: Option<usize>,
    /// How many cars it is to have, once the player chose, and the last train that broke
    /// down when that was told last.
    cars: Option<usize>,
    mishap: Option<Option<(u64, usize)>>,
    known: Option<novelty::Known>,
    /// The views the player kept.
    views: [Option<views::KeptView>; views::VIEWS],
    /// What the map said, in words.
    written: news::Written,
    /// Whether the choice of a train's cargo is open in the window.
    choosing: bool,
    /// What the line still wanted costs, as it was last worked out.
    line: RefCell<next::Line>,
    /// The coins on the frame that was drawn last: the industry and the pixels.
    hung: RefCell<Vec<(usize, [i64; 4])>>,
    ends: RefCell<signs::Ends>,
    towers: RefCell<signs::Towers>,
    bursts: RefCell<bursts::Bursts>,
    /// What the map says of its cells, for the ear, once it was asked for.
    land: std::cell::OnceCell<Land>,
    /// The graphics card, where the 3D view is drawn on it.
    card: OnCard,
    /// Shown in the world's corner: how long the pictures take.
    corner: Option<String>,
    /// What the panels need to the right of it.
    corner_room: i64,
    /// How the view leans beyond its steps ([`SessionHost::lean`]).
    lean: [f64; 2],
    /// What it has still to go, by hand.
    motion: motion::Motion,
    /// The buildings that can stand before what the view goes to.
    solids: RefCell<Option<clearing::Solids>>,
    /// Where the window's own words stand over the world.
    captions: Vec<[i64; 4]>,
    /// The host's clock at the last poll, which the sea goes by.
    now_ms: u64,
    /// The clock that smoke goes by.
    wind: on_card::Wind,
    shift: on_card::Shift,
    glow: on_card::Glow,
    trees_aside: bool,
    /// How far the next poll moves the view's content, in pixels.
    slide: Option<(f64, f64)>,
}

/// What stands still in the view, drawn, and what it was drawn for.
struct Behind {
    key: BehindKey,
    /// The track the trains run on.
    track: Vec<PlayerPathInput>,
    scene: Scene,
    backdrop: raster3d::Backdrop,
}

/// All that changes what stands still: the view, the orders, the month (which
/// bridges there are), and the track being drawn.
type BehindKey = (
    ViewState,
    (usize, u32),
    usize,
    Option<Vec<WorldPoint>>,
    Vec<Vec<WorldPoint>>,
    (u64, bool),
);

/// A goal, and the orders, the month and what others had built when it was read: nothing else
/// changes it.
type ReadGoal = ((usize, u32, usize, engine::session::Outcome), Option<Goal>);

/// A press on an end of track in the Track tool, and what became of it.
#[derive(Debug, Clone)]
struct Grab {
    /// The pixel and the ground pressed.
    at: (f32, f32),
    world: WorldPoint,
    state: Press,
    /// When it was last seen.
    t_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Press {
    /// Not moved yet: a click, if it is let go now.
    Pressed,
    Drag,
    /// Given up while the button is still down.
    Dropped,
}

/// Declared: a press that moves farther than this lays track.
const LAY_SLOP_PX: f64 = 8.0;
/// Declared: the frame's edge that moves the view under a drag, and how fast.
const EDGE_PX: f64 = 28.0;
const SCROLL_PX_PER_MS: f64 = 0.5;

/// Declared: how far a view that follows a train goes, in world units, before
/// the ground it shows is read again.
const OUTLINE_KEPT_FOR: f64 = 500.0;

/// A grade as shown in words, which go with the colours of the line: dark green, brighter
/// green, yellow and beyond, and all red.
fn steepness(percent: f64) -> &'static str {
    match percent {
        ..0.8 => "level",
        ..3.0 => "gentle",
        ..6.0 => "steep",
        _ => "very steep",
    }
}

/// Every town is named from this many pixels a cell.
const NAMES_FROM: u32 = 16;
/// And from this many those that have room beside the ones already written.
const SOME_NAMES_FROM: u32 = 8;

/// The words for what a Track tool's click would snap to.
fn end_name(end: End, network: &Network) -> &'static str {
    match end {
        End::Join(Join::CommittedEnd { path, .. }) if network.station_of(path).is_some() => {
            "a station"
        }
        End::Free => "free ground",
        End::Join(Join::Station { .. }) => "a station",
        End::Join(Join::ChainEnd { .. } | Join::CommittedEnd { .. }) => "a track end",
        End::Join(Join::Branch { .. }) => "a branch off your track",
        End::Join(Join::Another { .. }) => "another company's track",
        End::Interior(_) => "track, not its end",
    }
}

/// A sum of money as the radar shows it: `$2,720K` from ten thousand on.
pub(crate) use rt3ctl::goal::money;

/// A refusal's reason and remedy as the panel takes them.
/// Where goods lie once and are fetched against the clock: how many of those that are asked
/// for have come, and how many months are left.
fn loads_left(session: &Session, goal: &Goal) -> String {
    let (mut there, mut wanted) = (0, 0);
    for want in &goal.wants {
        if let goal::What::Loads { count, now, .. } = &want.what {
            (there, wanted) = (there + (*now).min(*count), wanted + count);
        }
    }
    let left = goal.lost.zip(session.date()).map(|(year, date)| {
        let months = (i64::from(year) - i64::from(date.year)) * 12 + 1 - i64::from(date.month);
        format!(" {months} months are left.")
    });
    format!(
        "{there} of {wanted} loads are there.{}",
        left.unwrap_or_default()
    )
}

fn spoken(words: Option<words::Words>) -> (Option<String>, Option<String>) {
    words.unzip()
}

/// The borders between a session's territories and round the regions its goal
/// asks about, but not out at sea.
fn borders(session: &Session) -> Vec<[WorldPoint; 2]> {
    let Some(map) = session.territories() else {
        return Vec::new();
    };
    let world = session.track_world();
    let asked = goal::goal(session).map_or(Vec::new(), |goal| goal.regions);
    map.borders(&asked, |col, row| {
        let middle = [col, row].map(|cell| (cell as f64 + 0.5) * TERRAIN_CELL_UNITS);
        world.is_water(middle) && world.is_open_water(middle)
    })
}

/// `words` with their first letter small, or large.
fn lower(words: &str) -> String {
    let mut letters = words.chars();
    letters
        .next()
        .map(|first| first.to_lowercase().chain(letters).collect())
        .unwrap_or_default()
}

pub(crate) use rt3ctl::goal::capital;

/// A station's label as the Train tool's panel shows it: without the
/// word "Station".
fn short_label(label: &str) -> String {
    label.strip_suffix(" Station").unwrap_or(label).to_string()
}

impl std::fmt::Debug for SessionHost {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionHost")
            .field("tick", &self.session.tick())
            .field("orders", &self.session.orders().len())
            .field("kept", &self.sink.is_some())
            .field("projection", &self.projection)
            .finish()
    }
}

/// What a train is doing, in a few words after its name.
fn train_state(session: &Session, train: &TrainStatus) -> String {
    let called = |label: &str| session.called(label).to_string();
    let Some((_, schedule)) = train.route else {
        return "has no stops yet".to_string();
    };
    if train.stopped {
        return "stopped by you".to_string();
    }
    if train.waiting {
        return "waiting for the track to clear".to_string();
    }
    let end = || match schedule.stops.last() {
        Some(stop) => format!("at {}", called(&stop.station.label)),
        None => "running".to_string(),
    };
    // Between two trips, for the tick after one ends, it is where that ended.
    let Some(trip) = train.trip else {
        return end();
    };
    if train.waits_for_cars {
        if let Some(at) = trip.stops.last() {
            let stops = trip.schedule.stops.iter();
            let slot = stops.map(|stop| &stop.station);
            let mut slot = slot.filter(|station| station.label == at.station);
            let slot = slot.next().map(|station| station.slot);
            let least = slot
                .zip(train.least)
                .map_or(0, |(slot, least)| least.at(slot));
            let loaded = train.loaded;
            let at = called(&at.station);
            return format!("waiting for cars at {at}, {loaded} of {least}");
        }
    }
    // Dwelling at the stop it reached last, or on its way to the one after the
    // stops it has reached.
    match trip.stops.last() {
        Some(last) if last.departure.is_none() => {
            let at = called(&last.station);
            match train.work {
                Some(Work::Unloading) => format!("unloading at {at}"),
                Some(Work::Loading) => format!("loading at {at}"),
                None => format!("at {at}"),
            }
        }
        _ => match trip.schedule.stops.get(trip.stops.len()) {
            Some(next) => format!("next stop {}", called(&next.station.label)),
            None => end(),
        },
    }
}

/// The grades the train window tells speeds for, in percent as they are shown.
const CLIMBS: [u32; 4] = [0, 2, 4, 6];

/// The train the one-key buy gives a session that has none (a map start):
/// the catalogue's *Planet* locomotive with two boxcars, by catalogue names,
/// so the 3D view draws the original's models (declared). Where a train carries
/// goods it has four cars, the most the original's new trains take. In a game that
/// sells the locomotives of the date it is a sensible one of those
/// ([`Session::sensible`]).
pub use rt3ctl::player::first_train;

/// The car that sows barren land, by its record: the *Bio-Accelerator*.
const SEEDER: &str = "ParticleCar";

impl SessionHost {
    /// A host over `session`, drawing `saved` (the save's pieces) into a
    /// frame of `width` × `height` pixels at `view`. The core adopts the
    /// session's history (a resumed session has paths), so it is in step
    /// with it from the first event.
    pub fn new(
        session: Session,
        saved: SavedTrack,
        view: ViewState,
        width: u32,
        height: u32,
    ) -> SessionHost {
        let mut core = ClientCore::new(view);
        core.set_flexible(true);
        // As the original's pane opens (`docs/evidence/station-sizes-v1.md`). In a game of
        // before towers were built the towns are close enough for a small one.
        if session.has_services() {
            core.set_station_size(StationSize::Medium);
        }
        core.adopt_session(&session);
        SessionHost::with_core(session, saved, core, width, height)
    }

    /// A host over `session` with the caller's `core`, as it is: the host
    /// contract (the core and session start together) is the caller's. For
    /// a core restored some other way, and for testing how the host treats
    /// a draft the session refuses. It opens in the 2D view, as in
    /// milestone 9; the window opens it in the 3D view
    /// ([`SessionHost::with_projection`]).
    pub fn with_core(
        session: Session,
        saved: SavedTrack,
        core: ClientCore,
        width: u32,
        height: u32,
    ) -> SessionHost {
        // The terrain the scene draws, read once for the 3D view's cast.
        let terrain = scene::build(&scene_input(&session, &saved)).terrain;
        let borders = borders(&session);
        let mut host = SessionHost {
            replacing: None,
            session,
            saved,
            core,
            translator: Translator::new(),
            width,
            height,
            projection: Projection::Planar,
            lens: 1.0,
            unlaid: Vec::new(),
            near: None,
            watched: false,
            terrain,
            levelled: level::Levelled::default(),
            levelled_for: None,
            assets: None,
            skin: None,
            town_houses: world::TownHouses::new(),
            following: false,
            chosen: None,
            between: 1.0,
            over: false,
            behind: RefCell::new(None),
            found: None,
            inspected: None,
            applied: 0,
            session_refusal: None,
            sink: None,
            storage_error: None,
            reopen_error: None,
            kept: Kept::Untried,
            grab: None,
            pressed: false,
            route_notice: None,
            unpaid_route: None,
            aim: Default::default(),
            pointer: None,
            built_at: None,
            outline: Vec::new(),
            outline_read: Vec::new(),
            outline_key: None,
            goal: RefCell::new(None),
            holdings: RefCell::new(None),
            wired: RefCell::new(None),
            wanted: None,
            ledger: None,
            ledger_of: None,
            cargo_book: Default::default(),
            cargo_map: None,
            station_loads: trains::StationLoads::default(),
            cargo_maps: 0,
            overlook: None,
            overlooked: 0,
            bank: (None, None),
            planned: (Vec::new(), None),
            planned_room: None,
            drafted: None,
            companies: false,
            borders,
            dealing: works::Dealing::default(),
            log: Rc::default(),
            placing: None,
            advice: RefCell::default(),
            works_clicks: ClickRecogniser::default(),
            taking: takedown::Taking::default(),
            laid_as: laying::first(),
            engine: None,
            cars: None,
            mishap: None,
            known: None,
            views: [None; views::VIEWS],
            written: news::Written::default(),
            choosing: false,
            line: RefCell::default(),
            hung: RefCell::default(),
            ends: RefCell::default(),
            towers: RefCell::default(),
            bursts: RefCell::default(),
            land: std::cell::OnceCell::new(),
            card: OnCard::default(),
            corner: None,
            corner_room: 0,
            captions: Vec::new(),
            lean: [0.0; 2],
            motion: Default::default(),
            solids: RefCell::default(),
            now_ms: 0,
            wind: on_card::Wind::default(),
            shift: on_card::Shift::default(),
            glow: on_card::Glow::default(),
            trees_aside: false,
            slide: None,
        };
        host.glow.spell = host.spell();
        host.glow.own = host.grade();
        host.news_read();
        host.read_industries();
        host
    }

    /// Keeps every order, and saves, through `sink` from now on.
    pub fn with_sink(mut self, sink: Box<dyn OrderSink>) -> SessionHost {
        self.sink = Some(sink);
        self
    }

    /// Opens in the given view instead of the 2D view.
    /// Hands a game that was watched to the player: from here on it is kept in `sink`, or
    /// where it was, and what the map asks is the player's to answer.
    pub(crate) fn hand_over(&mut self, sink: Option<SessionStore>) {
        if let Some(store) = sink {
            self.keep_in(store);
        }
        self.following = false;
        self.between = 1.0;
        // What a watcher was shown in a way of its own is seen as it is.
        self.watched = false;
        self.drop_lens();
        self.leave_out(Vec::new(), None);
        self.news_read();
        // What came on sale and what broke down while one watched is no news now.
        self.new_things();
        self.new_mishaps();
    }

    /// Keeps the session in `store` from here on.
    pub(crate) fn keep_in(&mut self, store: SessionStore) {
        let sink = StoreSink::new(store).with_assets(self.assets.clone());
        self.sink = Some(Box::new(sink));
    }

    /// Keeps the game as it is now under a name, beside the game itself.
    fn save_as(&mut self, title: &str) -> Result<(), ActionError> {
        if title.is_empty() {
            return Err(ActionError::NotSaved("it needs a name".to_string()));
        }
        self.save().map_err(ActionError::NotSaved)?;
        let Some(sink) = self.sink.as_mut() else {
            return Err(ActionError::NotSaved(
                "this session is not kept in a file".to_string(),
            ));
        };
        let kept = sink.keep_state(&self.session, title);
        kept.map_err(ActionError::NotSaved)
    }

    /// The names under which states of this scenario are kept, and the date of each.
    pub fn states(&self) -> Vec<(String, String)> {
        let sink = self.sink.as_ref();
        sink.map_or(Vec::new(), |sink| sink.states(&self.session))
    }

    pub fn with_projection(mut self, projection: Projection) -> SessionHost {
        self.projection = projection;
        self
    }

    /// Draws the session's trains and stations with the original's models
    /// in the 3D view (milestone 10 claim C3), from `assets`.
    pub fn with_assets(mut self, assets: Rc<Assets>) -> SessionHost {
        self.assets = Some(assets);
        self.land = std::cell::OnceCell::new();
        self.level();
        self
    }

    /// Writes the towns' names over the world with `skin`'s lettering.
    pub fn with_skin(mut self, skin: Rc<Skin>) -> SessionHost {
        self.skin = Some(skin);
        // The news is told in the original's own words where it has them.
        self.written.forget_words();
        self.log.borrow_mut().forget_words();
        self
    }

    /// Whether the 3D view draws the original's models.
    pub fn models_loaded(&self) -> bool {
        self.assets.is_some()
    }

    /// The installation that the models were loaded from.
    pub fn installation(&self) -> Option<&std::path::Path> {
        self.assets.as_ref().map(|all| all.root())
    }

    /// The models that stand still in the scene ([`crate::world`]): the
    /// original's over the stations and the map's buildings, and in the 3D
    /// view the marker of each town the map holds no dwellings for.
    fn placed(&self, input: &SceneInput) -> Vec<ModelInput> {
        let sight = match self.projection {
            Projection::ThreeD => self.camera().ok(),
            Projection::Planar => None,
        }
        .map(|camera| world::Sight::new(camera, self.core.view().px_per_cell()));
        let [mut models, towns] = self.buildings(input, sight.as_ref());
        models.extend(self.bridges(input, sight.as_ref()));
        models.extend(towns);
        models
    }

    /// The bridges of the tracks that a sight has.
    fn bridges(&self, input: &SceneInput, sight: Option<&world::Sight>) -> Vec<ModelInput> {
        match (&self.assets, sight) {
            (Some(assets), Some(_)) => {
                // The calendar has years of twelve months of 28 days.
                let year = self.session.calendar_minute().unwrap_or(0) / (12 * 28 * 1440);
                world::bridges(&input.player_track, &assets.bridges, year as i32, sight)
            }
            _ => Vec::new(),
        }
    }

    /// The player's lines, if any track of theirs has a wire, with how many orders and how
    /// many pieces of track there were.
    fn own_wired(&self) -> std::cell::Ref<'_, Option<([usize; 2], Vec<engine::standing::Line>)>> {
        // What an event takes away is no order.
        let pieces = self.session.track_pieces(None);
        let now = [self.session.orders().len(), pieces];
        let known = self.wired.borrow().as_ref().map(|(at, _)| *at);
        if known != Some(now) {
            let lines = match self.session.has_wire() {
                true => self.session.own_lines(),
                false => Vec::new(),
            };
            *self.wired.borrow_mut() = Some((now, lines));
        }
        self.wired.borrow()
    }

    /// Where the track that stands has a wire.
    fn wired_at(&self) -> world::WiredAt {
        let own = self.own_wired();
        let own = own.iter().flat_map(|(_, lines)| lines);
        let others = self.session.others().iter().flat_map(|one| &one.lines);
        let mut all = world::WiredAt::default();
        for line in own.chain(others) {
            for (ends, piece) in line.points().windows(2).zip(line.pieces()) {
                all.add(ends[0], ends[1], piece.electric);
            }
        }
        all
    }

    /// The masts and the wire over electric track, and over what is being drawn with a wire.
    fn overhead(&self, sight: &world::Sight) -> (Vec<ModelInput>, Vec<raster3d::Strip>) {
        use engine::bridge::BridgeKind;
        use engine::standing::Carrier;
        /// So high are the rails over a deck in a line of standing track.
        const RAILS_AT: f64 = 4.5;
        let Some(assets) = &self.assets else {
            return Default::default();
        };
        let own = self.own_wired();
        let own = own.iter().flat_map(|(_, lines)| lines);
        let others = self.session.others().iter().flat_map(|one| &one.lines);
        let terrain = self.terrain.as_ref();
        let hung = |line: world::Wired| {
            let masts = world::masts(&line, &assets.saved_pieces, &assets.bridges, Some(sight));
            (masts, world::wires(&line, Some(sight)))
        };
        let of = |line: &engine::standing::Line| {
            let leg = |one: &engine::standing::Piece| world::WiredLeg {
                electric: one.electric,
                on: match one.carrier {
                    Carrier::Ground => world::Under::Ground,
                    Carrier::Built(BridgeKind::Tunnel) => world::Under::Tunnel,
                    Carrier::Ramp | Carrier::Built(_) => world::Under::Bridge,
                },
                double: one.double,
                begins: one.begins,
            };
            let legs: Vec<_> = line.pieces().iter().map(leg).collect();
            if !legs.iter().any(|leg| leg.electric) {
                return Default::default();
            }
            // Track lies on the ground as it is drawn, and a bridge is as high as it is.
            let raised = |at: usize| {
                let beside = [at.checked_sub(1), Some(at)].map(|leg| legs.get(leg?));
                beside
                    .iter()
                    .flatten()
                    .any(|leg| leg.on == world::Under::Bridge)
            };
            let points = line.points();
            let mut along = vec![0.0];
            for pair in points.windows(2) {
                along.push(along[along.len() - 1] + distance(pair[0], pair[1]));
            }
            let height = |at: usize| match raised(at) {
                true => line.height_at(along[at]) - RAILS_AT,
                false => world::ground(terrain, points[at]),
            };
            hung(world::Wired {
                points,
                heights: (0..points.len()).map(height).collect(),
                legs,
            })
        };
        // What is being drawn shows its wire at once, as in the original.
        let draft = self.drawn_draft().filter(|_| self.laid_as.electric);
        let draft = draft.map(|points| {
            let path = draft_input(usize::MAX, points, &self.world_to_lay());
            let (points, heights, legs) = world::drafted(&path, terrain);
            hung(world::Wired {
                points: &points,
                heights,
                legs,
            })
        });
        let standing = own.chain(others).map(of);
        let (masts, wires): (Vec<_>, Vec<_>) = standing.chain(draft).unzip();
        (masts.concat(), wires.concat())
    }

    /// The types or models of the buildings that stand, by the slots of their footprints.
    fn building_types(&self) -> HashMap<usize, &str> {
        let of_a_save = |id: usize| {
            let site = &self.session.track_site().footprints;
            site.iter()
                .any(|one| one.slot == id && !STATIONS.contains(&one.building_type.as_str()))
        };
        self.session
            .track_site()
            .footprints
            .iter()
            .map(|footprint| (footprint.slot, footprint.building_type.as_str()))
            .chain(
                self.industry_footprints()
                    .into_iter()
                    .chain(self.house_footprints())
                    .map(|(footprint, model)| (footprint.slot, model)),
            )
            // What the player built is drawn by its size; a station of a save has
            // a type of its own.
            .chain(
                (self.session.built_stations().iter())
                    .filter(|station| station.size > 0 && !of_a_save(station.id))
                    .map(|station| (station.id, STATIONS[station.size])),
            )
            .collect()
    }

    /// Makes the ground flat under what was built since the last time. A map's or a save's
    /// own buildings have it so already.
    fn level(&mut self) {
        let key = (self.session.buildings_moved(), self.session.orders().len());
        if self.levelled_for == Some(key) {
            return;
        }
        // Without the models there are no bodies to go by.
        let Some(assets) = self.assets.clone() else {
            return;
        };
        let Some(mut terrain) = self.terrain.take() else {
            return;
        };
        let first = self.levelled_for.replace(key).is_none();
        let mut levelled = std::mem::take(&mut self.levelled);
        let there: HashSet<usize> = (self.session.track_site().footprints.iter())
            .map(|one| one.slot)
            .collect();
        let types = self.building_types();
        let buildings = self.whole_input().footprints.into_iter().filter_map(|one| {
            let model = types
                .get(&one.slot)
                .filter(|_| !there.contains(&one.slot))?;
            Some(level::Building {
                model: model.to_string(),
                at: one.centre,
                heading: one.heading,
            })
        });
        match assets.flat && first {
            true => levelled.know(buildings),
            false => levelled.build(&mut terrain, &assets.bodies, buildings),
        }
        (self.levelled, self.terrain) = (levelled, Some(terrain));
    }

    /// The buildings that a sight has, and the dwellings of the towns.
    fn buildings(&self, input: &SceneInput, sight: Option<&world::Sight>) -> [Vec<ModelInput>; 2] {
        let terrain = self.terrain.as_ref();
        let types = self.building_types();
        let (mut models, mut towns) = (Vec::new(), Vec::new());
        if let Some(assets) = &self.assets {
            models = world::buildings(&input.footprints, &types, &assets.buildings, terrain, sight);
        }
        if let (Some(terrain), Some(sight)) = (terrain, sight) {
            // No house stands on anybody's track.
            let mut track = self.session.network().paths().to_vec();
            let others = self.session.others().iter().flat_map(|one| &one.lines);
            track.extend(others.map(|line| line.points().to_vec()));
            towns = self.town_houses.stand(
                self.session.places(),
                &input.footprints,
                &types,
                &track,
                terrain,
                sight,
            );
        }
        [models, towns]
    }

    /// The view the frame is drawn in.
    pub fn projection(&self) -> Projection {
        self.projection
    }

    /// Switches between the 2D and the 3D view. The session, the orders,
    /// the tool and the view's centre, zoom and turn stay: only the
    /// projection changes. The recogniser is told the view changed, as a
    /// click cannot span two projections.
    pub fn toggle_view(&mut self) -> Projection {
        self.projection = match self.projection {
            Projection::Planar => Projection::ThreeD,
            Projection::ThreeD => Projection::Planar,
        };
        self.lens = 1.0;
        self.core.view_changed();
        self.projection
    }

    /// The session's terrain as the scene draws it, which the 3D view's
    /// ray cast reads.
    pub fn terrain(&self) -> Option<&TerrainLayer> {
        self.terrain.as_ref()
    }

    /// The 3D view's camera over the view state, turned as it says.
    pub fn camera(&self) -> Result<raster3d::Camera3, raster2d::CameraError> {
        let camera = raster3d::Camera3::of(self.core.view(), self.width, self.height)?;
        let camera = camera.leaning(self.lean);
        Ok(match self.in_perspective() {
            true => camera.with_lens(self.lens, self.terrain.as_ref()),
            false => camera,
        })
    }

    /// Draws the 3D view on a graphics card from now on, in perspective.
    pub fn draw_on(&mut self, card: gpu3d::Card) {
        self.card = OnCard::with(card);
    }

    /// Draws it with the processor again.
    pub fn draw_by_processor(&mut self) {
        (self.card, self.lens) = (OnCard::default(), 1.0);
    }

    /// The card the 3D view is drawn on.
    pub fn card_name(&self) -> Option<String> {
        self.card.name()
    }

    /// How long laying out the last picture took, and what the card did for it.
    pub fn card_parts(&self) -> (std::time::Duration, gpu3d::Spent) {
        self.card.parts()
    }

    /// Why the card is not drawn on any more, once.
    pub fn card_failure(&mut self) -> Option<String> {
        let why = self.card.failure()?;
        // What only the card draws at any size.
        self.lens = 1.0;
        Some(why)
    }

    /// A step of the sea on the card, ten in a second, and thirty while it rains: with
    /// another one there is another picture, in a game that stands still too.
    pub fn sea(&self) -> u64 {
        match self.in_perspective() {
            true if self.rains() => self.now_ms / 33,
            true => self.now_ms / 100,
            false => 0,
        }
    }

    fn rains(&self) -> bool {
        let light = self
            .months_run()
            .map(|months| self.glow.light(months, false));
        light.is_some_and(|light| light.rain > 0.0)
    }

    /// Keeps the names in the world from under words that the window shows over it.
    pub fn set_captions(&mut self, captions: Vec<[i64; 4]>) {
        self.captions = captions;
    }

    /// Keeps so many pixels free to the right of the lines in the corner.
    pub fn set_corner_room(&mut self, room: i64) {
        self.corner_room = room;
    }

    /// Writes lines into the world's upper right corner, or none.
    pub fn set_corner(&mut self, line: Option<String>) {
        self.corner = line;
    }

    /// Whether the picture is in perspective: then it is drawn at any zoom, and
    /// not made larger afterwards.
    fn in_perspective(&self) -> bool {
        self.projection == Projection::ThreeD && self.card.draws()
    }

    /// The ground of the current view: how its pixels map to the world.
    pub fn ground(&self) -> Result<crate::AnyGround<'_>, ViewError> {
        if self.projection == Projection::ThreeD {
            let camera = self.camera().map_err(ViewError::Camera)?;
            let terrain = self.terrain.as_ref();
            return Ok(ground_through(camera, self.core.view().centre(), terrain));
        }
        ground(
            self.projection,
            self.core.view(),
            self.terrain.as_ref(),
            self.width,
            self.height,
        )
    }

    /// Makes the session's current tick durable (the Save button, `S`,
    /// and the save when the window closes). Without a sink there is
    /// nothing to save to and it succeeds. The message area says what
    /// was done, and [`Kept`] what the window shows beside Save.
    pub fn save(&mut self) -> Result<(), String> {
        let Some(sink) = self.sink.as_mut() else {
            return Ok(());
        };
        match sink.save(&self.session) {
            Ok(()) => {
                self.storage_error = None;
                self.reopen_error = None;
                self.kept = Kept::Saved(self.session.tick());
                Ok(())
            }
            Err(error) => {
                self.storage_error = Some(error.clone());
                self.kept = Kept::NotSaved;
                Err(error)
            }
        }
    }

    /// The Reopen button (#314): opens the session again as it was last
    /// kept, in place. The date, the railway, the train and the outcome
    /// are the kept ones; the view stays where the player left it. On
    /// refusal the session in the window stays as it is, the reason is in
    /// the message area, and the hold on the pair is taken back — or, when
    /// another program has the pair, nothing more is written.
    pub fn reopen(&mut self) -> Result<(), ActionError> {
        let view = *self.core.view();
        let (projection, width, height) = (self.projection, self.width, self.height);
        let opened = match self.sink.as_mut() {
            Some(sink) => sink.reopen(),
            None => Err("this session is not kept in a file".to_string()),
        };
        let (session, saved) = match opened {
            Ok(reopened) => reopened,
            Err(reason) => {
                let lost = self
                    .sink
                    .as_mut()
                    .is_some_and(|sink| sink.lock_again().is_err());
                let reason = if lost {
                    format!("{reason}; the pair is locked by another program, so nothing more is written")
                } else {
                    reason
                };
                self.reopen_error = Some(reason.clone());
                self.kept = Kept::NotReopened;
                return Err(ActionError::NotReopened(reason));
            }
        };
        let models = self.sink.as_ref().and_then(|sink| sink.models());
        let skin = self.skin.take();
        let (card, corner) = (std::mem::take(&mut self.card), self.corner.take());
        let mut host =
            SessionHost::new(session, saved, view, width, height).with_projection(projection);
        if let Some(sink) = self.sink.take() {
            host = host.with_sink(sink);
        }
        if let Some(models) = models {
            host = host.with_assets(models);
        }
        host.skin = skin;
        (host.card, host.corner) = (card.for_another_map(), corner);
        host.log = Rc::clone(&self.log);
        host.read_log();
        *self = host;
        self.kept = Kept::Reopened(self.session.tick());
        Ok(())
    }

    /// The installation profile the session is played under.
    pub fn profile(&self) -> Profile {
        self.sink
            .as_ref()
            .map_or_else(Profile::default, |sink| sink.profile())
    }

    /// What the last save or reopen did (#314).
    pub fn kept(&self) -> &Kept {
        &self.kept
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn core(&self) -> &ClientCore {
        &self.core
    }

    pub fn view(&self) -> &ViewState {
        self.core.view()
    }

    /// The orders the session applied, with their ticks: the log.
    pub fn orders(&self) -> &[TimedOrder] {
        self.session.orders()
    }

    /// Steps the session `ticks` ticks (stopping at its horizon).
    pub fn advance(&mut self, ticks: u64) {
        let before = self.session.tick();
        if self.session.has_events() {
            // It stops where the map has something to say, as the original's clock
            // does.
            let told = self.session.news().len();
            for _ in 0..ticks {
                self.session.step();
                self.read_log();
                if self.session.news().len() > told {
                    break;
                }
            }
        } else {
            for _ in 0..ticks {
                self.session.step();
                self.read_log();
            }
        }
        self.read_industries();
        let waits = self.session.asked().is_some();
        self.over = ticks > 0 && !waits && self.session.tick() == before;
        // The map's freight is worked out when it is asked for. A little at
        // each step is not noticed; the months between two stops would be.
        drop(self.session.freight());
    }

    /// Applies keys in the order reported by the poll, then pointer events.
    /// All input positions use the view at the start of the poll, through
    /// the current view's ground: the 2D view's affine inverse, or the 3D
    /// view's ray cast. `V` switches the view and `Q`, `E`, `R` and `F`
    /// turn the camera; a drag with the secondary button turns it too.
    ///
    /// In the Track tool a press on a free end of track or a station begins
    /// a stretch laid with one drag (P7): the gesture is the host's until it
    /// ends, and the core sees neither the press nor a pan.
    pub fn poll(&mut self, poll: &Poll) {
        self.level();
        let moment = (self.session.tick(), self.between.to_bits());
        let passed = poll.t_ms.saturating_sub(self.now_ms);
        self.wind.pass(passed, moment);
        if let Some(months) = self.months_run() {
            self.glow.own = self.grade();
            self.glow.pass(passed, months);
            self.shift.pass(passed, months * 28.0 * 1440.0);
        }
        self.now_ms = poll.t_ms;
        let mut rest = poll.clone();
        self.take(&mut rest);
        self.lay(&mut rest);
        let before = self.session.orders().len();
        self.poll_core(&rest);
        self.move_on(passed);
        self.note_built(before, poll.pointer.primary);
        self.aim_station();
        self.pressed = poll.pointer.primary;
        if let Some(territory) = self.lacking_at_pointer() {
            self.wanted = Some(territory);
        }
    }

    /// Keeps where a station, a tower or a shed was just built by a click, when this poll
    /// built one.
    fn note_built(&mut self, before: usize, pressed: bool) {
        let orders = self.session.orders();
        let built = orders.len() > before
            && matches!(
                orders.last().map(|logged| &logged.order),
                Some(
                    SessionOrder::BuildStation { .. }
                        | SessionOrder::BuildTracksideStation { .. }
                        | SessionOrder::BuildStationOnTrack { .. }
                        | SessionOrder::BuildService { .. }
                )
            );
        if built {
            self.built_at = self.pointer;
        } else if pressed || !self.on_built() {
            self.built_at = None;
        }
    }

    /// Whether the pointer still rests where it built the last station.
    fn on_built(&self) -> bool {
        let near = 6.0 * self.core.view().world_per_px();
        let (Some(built), Some(at)) = (self.built_at, self.pointer) else {
            return false;
        };
        distance(built, at) <= near
    }

    /// The territory whose rights the chosen tool lacks where the pointer is, if
    /// they are for sale.
    fn lacking_at_pointer(&self) -> Option<i32> {
        self.session
            .rights()
            .filter(|rights| !rights.everywhere())?;
        let refused = match self.core.tool() {
            Tool::Station if self.siting().is_some() => self.site_lacks()?,
            Tool::Station => match self.station_preview()?.refusal? {
                StationRefusal::NoRights(none) => none,
                _ => return None,
            },
            Tool::Track => match self.track_preview()?.refusal? {
                TrackRefusal::NoRights(none) => none,
                _ => return None,
            },
            _ => return None,
        };
        refused.price.map(|_| refused.territory)
    }

    /// The Buy button of the rights' sheet: buys the right to build and run
    /// trains in a territory.
    pub fn buy_rights(&mut self, territory: i32) -> Result<(), ActionError> {
        self.flush()?;
        self.apply(SessionOrder::BuyAccess { territory })?;
        self.core.forget_refusal();
        (self.wanted, self.route_notice) = (None, None);
        Ok(())
    }

    /// The rights the company lacks and can buy, by the map's own order.
    fn rights_for_sale(&self) -> Vec<RightsView> {
        let Some(rights) = self.session.rights() else {
            return Vec::new();
        };
        let cash = self.session.player().cash;
        let view = |one: &engine::territory::Territory| {
            let price = rights.price(one)?;
            Some(RightsView {
                id: one.id,
                name: one.name.clone(),
                price: (price > 0).then(|| money(price as f64)),
                payable: price == 0 || price as f64 <= cash,
            })
        };
        rights.map.shown().into_iter().filter_map(view).collect()
    }

    /// The territory under the pointer, on a map with more than one: its name,
    /// and whether the company may build there; or the region of it that the goal
    /// asks about.
    fn territory_under(&self) -> Option<String> {
        let rights = self.session.rights()?;
        let at = self.pointer?;
        let one = rights.map.at(at)?;
        let own = rights.map.counted_at(at).filter(|own| *own != one.id);
        let asked = own.filter(|own| self.goal().is_some_and(|goal| goal.regions.contains(own)));
        if let Some(region) = asked.and_then(|own| rights.map.get(own)) {
            return Some(format!("{}, in {}", region.name, one.name));
        }
        if rights.map.shown().len() < 2 {
            return None;
        }
        Some(if rights.has(one.id) {
            one.name.clone()
        } else {
            format!("{}, where you have no rights", one.name)
        })
    }

    /// Sets how far the clock is from the last tick to the next, for drawing
    /// the trains between the two. It is 1 where a clock says nothing. Nothing
    /// of the session changes.
    pub fn set_between(&mut self, between: f64) {
        // A session at its end runs no further: its trains have arrived.
        self.between = if self.over {
            1.0
        } else {
            between.clamp(0.0, 1.0)
        };
    }

    /// How far between the last two ticks the trains are drawn, from 0 to 1.
    pub fn between(&self) -> f64 {
        self.between
    }

    /// Where in the frame the trains are drawn now, in quarters of a pixel:
    /// while it stays the same, and the rest too, the frame does. Trains far
    /// outside the frame are left out.
    pub fn motion(&self) -> Vec<(usize, [i64; 2])> {
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        self.train_ends()
            .into_iter()
            .filter_map(|(id, [head, _])| {
                let (x, y) = self.screen(head)?;
                // A train reaches this far behind its head on the screen.
                let far = 0.5 * w.max(h);
                let near = x > -far && x < w + far && y > -far && y < h + far;
                near.then(|| (id, [x, y].map(|at| (at * 4.0).round() as i64)))
            })
            .collect()
    }

    /// Every train on the map, those of other companies too.
    fn drawn_trains(&self) -> Vec<DrawnTrain<'_>> {
        drawn_trains(&self.session, self.between)
    }

    fn in_frame(&self, (x, y): (f32, f32)) -> bool {
        (0.0..self.width as f32).contains(&x) && (0.0..self.height as f32).contains(&y)
    }

    /// Where a pointer in the world's frame points at the ground; `None` off
    /// the frame or the map.
    fn under(&self, (x, y): (f32, f32)) -> Option<WorldPoint> {
        let inside = self.in_frame((x, y));
        let (x, y) = (f64::from(x), f64::from(y));
        self.ground().ok().filter(|_| inside)?.world(x, y)
    }

    /// Follows a drag that lays track, and takes its button out of `poll`.
    fn lay(&mut self, poll: &mut Poll) {
        let now = poll.pointer;
        let began = now.primary && !self.pressed && !now.middle && !now.secondary;
        let lays = self.core.tool() == Tool::Track && !self.taking_down();
        if began && self.grab.is_none() && lays {
            let end = now.position.and_then(|at| {
                let world = self.under(at)?;
                let mut trial = self.core.clone();
                trial
                    .lay_from(world, &self.world_to_lay())
                    .then_some((at, world))
            });
            self.grab = end.map(|(at, world)| Grab {
                at,
                world,
                state: Press::Pressed,
                t_ms: poll.t_ms,
            });
        }
        let Some(grab) = self.grab.clone() else {
            return;
        };
        poll.pointer.primary = false;
        let given_up = now.secondary || poll.keys.contains(&HostKey::Escape);
        match (grab.state, now.primary) {
            // Given up: the rest of the gesture is nothing.
            (Press::Dropped, held) => {
                poll.pointer.secondary = false;
                if !held && !now.secondary {
                    self.grab = None;
                }
            }
            _ if given_up || self.core.tool() != Tool::Track => {
                poll.pointer.secondary = false;
                self.core.cancel_draft();
                self.taking.second = None;
                self.set_grab(Press::Dropped, poll.t_ms);
            }
            (Press::Pressed, true) => {
                let far = now.position.is_none_or(|(x, y)| {
                    f64::from((x - grab.at.0).hypot(y - grab.at.1)) > LAY_SLOP_PX
                });
                if far {
                    self.route_notice = None;
                    self.leave_chosen();
                    let world = self.session.track_world_for(self.laid_as);
                    self.core.lay_from(grab.world, &world);
                    self.set_grab(Press::Drag, poll.t_ms);
                }
            }
            // Let go over a control or off the frame: no click.
            (Press::Pressed, false) if now.position.is_none_or(|at| !self.in_frame(at)) => {
                self.grab = None;
            }
            // It never moved: a click, which the core is still to see.
            (Press::Pressed, false) => {
                self.grab = None;
                if let Some(line) = self.second_at(grab.world) {
                    self.choose(line);
                    self.clear_the_middle(grab.at);
                    return;
                }
                let mut press = Poll {
                    t_ms: grab.t_ms,
                    ..Poll::default()
                };
                press.pointer.position = Some(grab.at);
                press.pointer.primary = true;
                self.poll_core(&press);
                poll.pointer.position = Some(grab.at);
            }
            (Press::Drag, true) => {
                self.scroll_at_edge(now.position, poll.t_ms.saturating_sub(grab.t_ms));
                let to = now.position.and_then(|at| self.under(at));
                self.taking.second = to.and_then(|to| self.second_to(grab.world, to));
                self.set_grab(Press::Drag, poll.t_ms);
            }
            (Press::Drag, false) => {
                self.grab = None;
                self.taking.second = None;
                let to = now.position.and_then(|at| self.under(at));
                if let Some(line) = to.and_then(|to| self.second_to(grab.world, to)) {
                    self.core.cancel_draft();
                    self.choose(line);
                    return;
                }
                match now.position.and_then(|at| self.under(at)) {
                    Some(at) => {
                        let world = self.session.track_world_for(self.laid_as);
                        self.core.lay_to(at, &world);
                        let _ = self.flush();
                    }
                    None => self.core.cancel_draft(),
                }
            }
        }
    }

    fn set_grab(&mut self, state: Press, t_ms: u64) {
        if let Some(grab) = self.grab.as_mut() {
            (grab.state, grab.t_ms) = (state, t_ms);
        }
    }

    /// Whether something is being drawn that `Esc` gives up.
    pub fn drafts(&self) -> bool {
        let track = self.core.track().draft().is_some();
        track || self.grab.is_some() || self.taking.holds()
    }

    /// Whether a drag is laying track now.
    pub fn laying(&self) -> bool {
        self.grab
            .as_ref()
            .is_some_and(|grab| grab.state == Press::Drag)
    }

    /// Moves the view on while track is dragged to the frame's edge, so that
    /// a stretch can be longer than the view.
    fn scroll_at_edge(&mut self, position: Option<(f32, f32)>, ms: u64) {
        let Some((x, y)) = position else {
            return;
        };
        let step = ms.min(50) as f64 * SCROLL_PX_PER_MS;
        let toward = |at: f32, size: u32| {
            let at = f64::from(at);
            if at < EDGE_PX {
                step
            } else if at > f64::from(size) - EDGE_PX {
                -step
            } else {
                0.0
            }
        };
        let (dx, dy) = (toward(x, self.width), toward(y, self.height));
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        let Ok((dx_world, dz_world)) = self.ground().map(|ground| ground.drag(dx, dy)) else {
            return;
        };
        self.following = false;
        self.input(InputEvent::Pan { dx_world, dz_world });
    }

    fn poll_core(&mut self, poll: &Poll) {
        self.translator.turn_freely(true);
        // What the poll comes to, applied below in order, since each item
        // needs the session alone while the ground borrows the view.
        let mut pending = Vec::new();
        {
            // The free functions borrow only the view and the terrain, so
            // the pointer and the translator stay free to change.
            let lens = match self.projection {
                Projection::ThreeD => self.camera().ok(),
                Projection::Planar => None,
            };
            let ground = match lens {
                Some(camera) => {
                    let centre = self.core.view().centre();
                    Ok(ground_through(camera, centre, self.terrain.as_ref()))
                }
                None => ground(
                    self.projection,
                    self.core.view(),
                    self.terrain.as_ref(),
                    self.width,
                    self.height,
                ),
            };
            let Ok(ground) = ground else {
                return;
            };
            let ground: &dyn crate::Ground = &ground;
            if let Some((dx, dy)) = self.slide.take() {
                let (dx_world, dz_world) = ground.drag(dx, dy);
                let pan = InputEvent::Pan { dx_world, dz_world };
                pending.push(Pending::Event(pan));
            }
            self.pointer = poll
                .pointer
                .position
                .and_then(|(x, y)| ground.world(f64::from(x), f64::from(y)));
            for &key in &poll.keys {
                match key {
                    HostKey::Undo
                    | HostKey::Tool(_)
                    | HostKey::ToggleView
                    | HostKey::RouteObjective
                    | HostKey::TurnStation(_)
                    | HostKey::Left
                    | HostKey::Right
                    | HostKey::Up
                    | HostKey::Down
                    | HostKey::TurnLeft
                    | HostKey::TurnRight
                    | HostKey::TiltUp
                    | HostKey::TiltDown
                    | HostKey::Plus
                    | HostKey::Minus => pending.push(Pending::Key(key)),
                    other => {
                        if let Some(event) = key_event(other, ground) {
                            pending.push(Pending::Event(event));
                        }
                    }
                }
            }
            let pointer_poll = Poll {
                pointer: poll.pointer,
                keys: Vec::new(),
                t_ms: poll.t_ms,
            };
            pending.extend(
                self.translator
                    .poll_on(ground, &pointer_poll)
                    .into_iter()
                    .map(Pending::Event),
            );
        }
        // A drag or an arrow key takes the view from the train.
        if pending
            .iter()
            .any(|item| matches!(item, Pending::Event(InputEvent::Pan { .. })))
        {
            self.following = false;
        }
        if let Some([across, down]) = self.translator.turned() {
            self.drag_turning(f64::from(across), f64::from(down));
        }
        for item in pending {
            match item {
                Pending::Key(HostKey::Undo) => {
                    let _ = self.undo();
                }
                Pending::Key(HostKey::Tool(tool)) => self.select_tool(tool),
                Pending::Key(HostKey::RouteObjective) => self.route_objective(),
                Pending::Key(HostKey::ToggleView) => {
                    self.toggle_view();
                }
                Pending::Key(HostKey::TurnStation(steps)) => self.turn_station(steps),
                Pending::Key(key) => {
                    if !self.send_by(key) {
                        let event = self.ground().ok().and_then(|on| key_event(key, &on));
                        event.into_iter().for_each(|event| self.input(event));
                    }
                }
                Pending::Event(InputEvent::Zoom {
                    steps,
                    anchor_world,
                }) if self.in_perspective() => {
                    self.send_zoom(f64::from(steps) * raster3d::WHEEL_STEP.log2(), anchor_world);
                }
                Pending::Event(event) => self.input(event),
            }
        }
    }

    /// Feeds one input event to the core over the session's track world and
    /// applies what it drafts.
    pub fn input(&mut self, event: InputEvent) {
        if matches!(
            event,
            InputEvent::PointerDown { .. } | InputEvent::Key { .. } | InputEvent::Cancel
        ) {
            self.route_notice = None;
        }
        if self.serve(&event) || self.deal(&event) || self.keeps_from_core(&event) {
            return;
        }
        if let InputEvent::Zoom {
            steps,
            anchor_world,
        } = event
        {
            if self.in_perspective() {
                let by = f64::from(steps) * raster3d::WHEEL_STEP.log2();
                let hit = self.kept_by(anchor_world).map(|(_, hit)| hit);
                self.zoom_through_lens(by, anchor_world, hit);
                return;
            }
        }
        let world = self.session.track_world_for(self.laid_as);
        self.core.input(event, &world);
        let _ = self.flush();
    }

    /// Moves the view in perspective nearer or farther by powers of two, as
    /// far as the original's goes, about `anchor`, and keeps a point of the ground on its pixel.
    fn zoom_through_lens(&mut self, by: f64, anchor: WorldPoint, hit: Option<raster3d::Hit>) {
        let kept = hit.zip(self.camera().ok()).map(|(hit, camera)| {
            let at = [hit.x, hit.y, hit.z].map(scene::to_fixed);
            (camera.pixel(at), hit)
        });
        let [most, least] = self.zoom_ends();
        let wanted = self.zoom() + by;
        self.set_zoom(wanted.clamp(least, most), anchor);
        let world = self.session.track_world_for(self.laid_as);
        // The height the view turns about is another after a zoom.
        for _ in 0..3 {
            let (Some((pixel, hit)), Ok(camera)) = (kept, self.camera()) else {
                break;
            };
            let [x, z] = camera.ground(pixel.0, pixel.1, hit.y);
            let (dx_world, dz_world) = (x - hit.x, z - hit.z);
            let pan = InputEvent::Pan { dx_world, dz_world };
            self.core.input(pan, &world);
        }
        let _ = self.flush();
    }

    /// Sets the zoom in powers of two of a cell's pixels: the next level under it,
    /// and the lens for the rest.
    fn set_zoom(&mut self, zoom: f64, anchor: WorldPoint) {
        let levels = [
            (8.0, ZoomLevel::Street),
            (7.0, ZoomLevel::Detail),
            (6.0, ZoomLevel::Close),
            (5.0, ZoomLevel::Game),
            (3.0, ZoomLevel::Region),
        ];
        let level = levels.into_iter().find(|(from, _)| *from <= zoom + 1e-6);
        self.bring_to(
            level.map_or(ZoomLevel::Overview, |(_, level)| level),
            anchor,
        );
        self.lens = (zoom - f64::from(self.view().px_per_cell()).log2()).exp2();
    }

    /// Brings the view state to a level of the zoom.
    fn bring_to(&mut self, level: ZoomLevel, anchor_world: WorldPoint) {
        let world = self.session.track_world_for(self.laid_as);
        for _ in 0..8 {
            let now = self.core.view().zoom_level();
            if now == level {
                break;
            }
            let steps = if now < level { 1 } else { -1 };
            let zoom = InputEvent::Zoom {
                steps,
                anchor_world,
            };
            self.core.input(zoom, &world);
        }
        let _ = self.flush();
    }

    /// The ground a zoom about `anchor` keeps on its pixel in perspective, and
    /// the pixel.
    fn kept_by(&self, anchor: WorldPoint) -> Option<((f64, f64), raster3d::Hit)> {
        let camera = self.camera().ok()?;
        let [x, z] = scene::fixed_point(anchor);
        let height = camera.turns_at() * scene::HEIGHT_FIXED_PER_UNIT as f64;
        let pixel = camera.pixel([x, height.round() as i64, z]);
        let hit = camera.pick(self.terrain.as_ref()?, pixel.0, pixel.1)?;
        Some((pixel, hit))
    }

    pub fn select_tool(&mut self, tool: Tool) {
        self.route_notice = None;
        self.wanted = None;
        self.leave_siting();
        (self.placing, self.replacing) = (None, None);
        self.stop_taking_down();
        self.look_at_industry(None);
        self.works_clicks = ClickRecogniser::default();
        self.aim = Default::default();
        self.core.select_tool(tool);
    }

    /// The Station tool's heading buttons (`T` and `G`): turns the heading
    /// by `steps` of 45 degrees. Ignored in another tool.
    pub fn turn_station(&mut self, steps: i32) {
        self.aim.own = true;
        self.core.turn_station(steps);
    }

    /// The Station tool's *Flexible* and *Locked*: whether a station looks for a place that
    /// fits near the pointer, or stands exactly as it is pointed and turned.
    pub fn place_flexibly(&mut self, flexible: bool) {
        self.core.set_flexible(flexible);
        self.core.forget_refusal();
    }

    /// The Track tool's Commit button (`Enter`): finishes the draft where
    /// it stands, if the session accepts it.
    pub fn commit_draft(&mut self) {
        self.input(InputEvent::Key {
            key: Key::Enter,
            mods: Mods::default(),
        });
    }

    /// The Cancel button (`Esc`): drops the Track tool's draft. Nothing
    /// is ordered and nothing is removed.
    pub fn cancel(&mut self) {
        self.input(InputEvent::Cancel);
    }

    /// The Track tool's Route button (`L`): the shortcut between the
    /// stations serving the objective towns. The same planner serves the
    /// CLI. This host commits its order using the sink that already holds
    /// the pair's locks. What it says is in the message area.
    pub fn route_objective(&mut self) {
        if self.core.tool() != Tool::Track || self.taking_down() {
            return;
        }
        if !self.plays_a_map() {
            return;
        }
        let pair = self.goal().map_or_else(Vec::new, |goal| goal.pair);
        self.route_notice = None;
        if self.core.track().draft().is_some() {
            self.route_notice =
                Some("Finish or cancel the track draft before routing towns".into());
            return;
        }
        // A new station joins the one nearest to it; once every station has
        // track, the objective's towns are what is left to join.
        if let Some([from, to]) = self.unjoined_pair() {
            self.lay_route(from, to);
            return;
        }
        // A scenario that asks for goods or money names no towns to join.
        if pair.len() != 2 {
            self.route_notice = Some(match self.session.built_stations().len() {
                0 | 1 => "Build two stations first, then Route joins them".to_string(),
                _ => "Every station has its track".to_string(),
            });
            return;
        }
        let mut endpoints = [0; 2];
        for (number, name) in endpoints.iter_mut().zip(&pair) {
            let Some(index) = self
                .session
                .built_stations()
                .iter()
                .position(|station| station.serves.contains(name))
            else {
                self.route_notice = Some(format!("Build a station serving {name} first"));
                return;
            };
            *number = index + 1;
        }
        self.lay_route(endpoints[0], endpoints[1]);
    }

    /// The newest station no track joins yet and the station nearest to it,
    /// by their numbers from 1, the older first.
    fn unjoined_pair(&self) -> Option<[usize; 2]> {
        let stations = self.session.built_stations();
        let places = self.session.station_places();
        let newest = stations
            .iter()
            .rposition(|station| places.iter().all(|place| place.station != station.id))?;
        let away = |index: usize| distance(stations[index].at, stations[newest].at);
        let nearest = (0..stations.len())
            .filter(|index| *index != newest)
            .min_by(|a, b| away(*a).total_cmp(&away(*b)))?;
        Some([newest.min(nearest) + 1, newest.max(nearest) + 1])
    }

    fn lay_route(&mut self, from: usize, to: usize) {
        // The shortcut's way keeps to the ground: what it finds would be no cheaper through
        // a hill, over a valley or over a line.
        let laying = engine::laying::Laying {
            tunnels: engine::laying::Tunnels::Never,
            valleys: engine::laying::Tunnels::Never,
            overpasses: false,
            ..self.laid_as
        };
        let look = engine::session::Look::Cheapest;
        let stations = self.session.built_stations();
        let ends = [stations[from - 1].id, stations[to - 1].id];
        if self.joined_over_others(&self.session, ends) {
            let words = "These stations are joined already, over the track of another company";
            self.route_notice = Some(words.to_string());
            return;
        }
        let found = rt3ctl::session_cmd::route_order_by(&self.session, from, to, laying, look);
        // One's own line first: another's gets its part of every trip for ever.
        let own = found.as_ref().map(|order| {
            let mut tried = self.session.clone();
            tried.apply(order.clone())
        });
        let own = match own {
            Ok(Ok(())) => None,
            Ok(Err(SessionRefusal::Track(TrackRefusal::TooExpensive(short)))) => Some(format!(
                "A line of your own costs {}. ",
                money(short.cost as f64)
            )),
            _ => Some(String::new()),
        };
        if let Some(own) = own {
            if self.lay_over_others(ends, laying, &own) {
                return;
            }
        }
        match found {
            Ok(order) => {
                let round = self.goes_round(&order, from, to);
                self.lay_found(order, round);
            }
            Err(error) => self.route_notice = Some(error),
        }
    }

    /// Whether two stations hang together, but not over the company's own track alone.
    fn joined_over_others(&self, session: &Session, ends: [usize; 2]) -> bool {
        let parts = session.station_parts();
        let part = |id: usize| parts.iter().find(|one| one.0 == id).map(|one| one.1);
        let places = session.station_places();
        let chain = |id: usize| places.iter().find(|p| p.station == id).map(|p| p.chain);
        let [a, b] = ends;
        part(a).is_some() && part(a) == part(b) && chain(a) != chain(b)
    }

    /// Joins two stations over another company's line, where the company can pay for that.
    fn lay_over_others(
        &mut self,
        ends: [usize; 2],
        laying: engine::laying::Laying,
        own: &str,
    ) -> bool {
        let Some(over) = self.session.way_over_others(ends, laying) else {
            return false;
        };
        let mut tried = self.session.clone();
        let mut orders = Vec::new();
        for path in over.paths {
            let order = tried.order_for(path, laying);
            if tried.apply(order.clone()).is_err() {
                return false;
            }
            orders.push(order);
        }
        if !self.joined_over_others(&tried, ends) {
            return false;
        }
        for order in orders {
            if self.apply(order).is_err() {
                break;
            }
        }
        self.core.adopt_session(&self.session);
        let whose = self.company_called(over.company);
        self.route_notice = Some(format!(
            "Route laid over the track of the {}, for {}. {own}It gets a part \
             of each trip",
            whose.as_deref().unwrap_or("other company"),
            money(over.cost)
        ));
        true
    }

    /// Whether a way between two stations is far longer than a straight line.
    fn goes_round(&self, order: &SessionOrder, from: usize, to: usize) -> bool {
        const FAR: f64 = 1.35;
        let points = match order {
            SessionOrder::BuildTrackPath(path) | SessionOrder::LayTrack { path, .. } => {
                &path.points
            }
            _ => return false,
        };
        let stations = self.session.built_stations();
        let straight = distance(stations[from - 1].at, stations[to - 1].at);
        engine::track::path_length(points) > FAR * straight
    }

    fn lay_found(&mut self, order: SessionOrder, round: bool) {
        match self.apply(order) {
            Ok(()) => {
                self.core.adopt_session(&self.session);
                let words = match round {
                    true => {
                        "Route laid, a long way round. For a shorter one undo it and the last station, \
                             and turn that along the line"
                    }
                    false => "Route laid. Buy a train with the train hammer",
                };
                self.route_notice = Some(words.into());
            }
            Err(ActionError::Refused(SessionRefusal::Track(TrackRefusal::TooExpensive(short)))) => {
                self.unpaid_route = Some((self.session.built_stations().len(), short.cost));
                self.route_notice = Some(format!(
                        "That line costs {} and you have {}. Join nearer towns first and let a train earn",
                        money(short.cost as f64),
                        money(short.cash as f64)
                    ));
            }
            Err(_) => {}
        }
    }

    /// The Undo button and `Ctrl+Z`: the core's `undo` over the session.
    pub fn undo(&mut self) -> Result<(), ActionError> {
        let mut staged = self.core.clone();
        let result = staged.undo(&self.session);
        self.finish_action(staged, result)
    }

    /// The Dispatch button (S10).
    pub fn dispatch(&mut self) -> Option<Result<(), ActionError>> {
        let mut staged = self.core.clone();
        let result = staged.dispatch(&self.session)?;
        Some(self.finish_action(staged, result))
    }

    /// The confirm button of S11.
    pub fn buy(&mut self, locomotive: &str, cars: &[String]) -> Option<Result<(), ActionError>> {
        let mut staged = self.core.clone();
        let result = staged.buy(locomotive, cars, &self.session)?;
        let bought = self.finish_action(staged, result);
        if bought.is_ok() {
            self.chosen = Some(self.session.player_train_id());
        }
        Some(bought)
    }

    /// Opens the train window to choose another locomotive for the train it is on.
    pub fn choose_replacement(&mut self) -> bool {
        let train = self.player_train().filter(|_| self.several_trains());
        let Some(train) = train else {
            return false;
        };
        self.select_tool(Tool::Train);
        (self.replacing, self.engine, self.cars) = (Some(train), None, None);
        true
    }

    /// Puts the chosen locomotive before the train that the window is open for.
    pub fn replace_locomotive(&mut self) -> Option<Result<usize, ActionError>> {
        let train = self.replacing?;
        let locomotive = self.next_train().locomotive;
        let done = self
            .flush()
            .and_then(|()| self.apply(SessionOrder::ReplaceLocomotive { train, locomotive }));
        Some(done.map(|()| train))
    }

    /// What the window says of the train that gets another locomotive, and why the chosen one
    /// cannot be had.
    fn replacement(&self) -> Option<(String, Option<(String, String)>)> {
        let id = self.replacing?;
        let trains = self.session.trains();
        let train = trains.iter().find(|train| train.id == id)?;
        let old = self.engine_title(&train.consist.locomotive);
        let age = match (train.haul, self.session.date()) {
            (Some(haul), Some(date)) => match date.year as i32 - haul.bought {
                0 => ", bought this year,".to_string(),
                1 => ", a year old,".to_string(),
                age => format!(", {age} years old,"),
            },
            _ => String::new(),
        };
        let words = format!(
            "For {}. The {old}{age} goes, and nothing is paid for it. The train keeps its stops, \
             its cars and what it carries.",
            self.train_called(id)
        );
        let chosen = self.next_train().locomotive;
        let refused = self.session.check_replace(id, &chosen).err();
        let refused = refused.map(|why| words::refusal(&SessionRefusal::Replace(why)));
        Some((words, refused))
    }

    /// Buys a train like another: the same locomotive and cars, with its stops, what it takes
    /// on and its priority.
    pub fn copy_train(&mut self, id: usize) -> Result<usize, ActionError> {
        self.flush()?;
        let trains = self.session.trains();
        let Some(train) = trains.iter().find(|train| train.id == id) else {
            return Ok(id);
        };
        let bought = SessionOrder::BuyTrain {
            locomotive: train.consist.locomotive.clone(),
            cars: train.consist.cars.clone(),
        };
        let (choices, least) = (train.choices.cloned(), train.least.cloned());
        let priority = train.priority.filter(|one| *one != Priority::Stopped);
        let stops = self.session.stops_of(id);
        let stops = stops.map(|(stops, dwell)| (stops.to_vec(), dwell));
        self.apply(bought)?;
        let train = self.session.player_train_id();
        self.chosen = Some(train);
        // What it does not have to be told: every order stands in the game's log.
        let usual = self.session.trains();
        let usual = usual.iter().find(|one| one.id == train);
        let usual = (
            usual.and_then(|one| one.choices.cloned()),
            usual.and_then(|one| one.least.cloned()),
            usual.and_then(|one| one.priority),
        );
        if let Some((stops, dwell_ticks)) = stops {
            self.apply(SessionOrder::AssignSchedule {
                train,
                stops,
                dwell_ticks,
            })?;
        }
        if let (Some(told), Some(usual)) = (choices, usual.0) {
            let all = (told.all != usual.all).then_some((None, told.all));
            let at = told.at.into_iter();
            let at = at.map(|(station, cargo)| (Some(station), cargo));
            for (station, cargo) in all.into_iter().chain(at) {
                self.apply(SessionOrder::ChooseCargo {
                    train,
                    station,
                    cargo,
                })?;
            }
            let all = told.most.all.map(|cars| (None, cars)).into_iter();
            let at = told.most.at.into_iter();
            for (station, cars) in all.chain(at.map(|(station, cars)| (Some(station), cars))) {
                self.apply(SessionOrder::TakeCars {
                    train,
                    station,
                    cars,
                })?;
            }
            let all = (told.extra.all != usual.extra.all).then_some((None, told.extra.all));
            let at = told.extra.at.into_iter();
            for (station, extras) in all
                .into_iter()
                .chain(at.map(|(station, extras)| (Some(station), extras)))
            {
                self.apply(SessionOrder::AddCars {
                    train,
                    station,
                    extras,
                })?;
            }
        }
        if let (Some(told), Some(usual)) = (least, usual.1) {
            let all = (told.all != usual.all).then_some((None, told.all));
            let at = told.at.into_iter();
            for (station, cars) in all
                .into_iter()
                .chain(at.map(|(station, cars)| (Some(station), cars)))
            {
                self.apply(SessionOrder::WaitForCars {
                    train,
                    station,
                    cars,
                })?;
            }
        }
        if let Some(priority) = priority.filter(|one| Some(*one) != usual.2) {
            self.apply(SessionOrder::SetPriority { train, priority })?;
        }
        Ok(train)
    }

    /// The question before another train like the chosen one, and whether it can be had.
    fn copy_words(&self) -> Option<(Vec<String>, bool)> {
        let train = self.train().filter(|_| self.several_trains())?;
        let consist = train.consist;
        let title = format!(
            "{} with {} cars",
            self.engine_title(&consist.locomotive),
            consist.cars.len()
        );
        let price = match self
            .session
            .price_of_train(&consist.locomotive, &consist.cars)
        {
            Ok(price) => price,
            Err(why) => {
                let (what, how) = words::refusal(&SessionRefusal::Buy(why));
                return Some((vec![title, format!("{what}. {how}")], false));
            }
        };
        let costs = match self.session.prices() {
            Some(_) => format!(" It costs {}.", money(price)),
            None => String::new(),
        };
        let keeps = match self.session.stops_of(train.id) {
            Some((stops, _)) => {
                let names = stops.iter().map(|id| short_label(&self.station_label(*id)));
                let names: Vec<String> = names.collect();
                format!(
                    "It goes to {} as this one does, with the same cargo and priority.",
                    standing::row(names)
                )
            }
            None => "It has no stops yet, as this one.".to_string(),
        };
        Some((vec![format!("{title}.{costs}"), keeps], true))
    }

    /// The Retire button: the chosen train goes, in a game with several.
    pub fn retire_train(&mut self, train: usize) -> Result<(), ActionError> {
        self.flush()?;
        self.apply(SessionOrder::RetireTrain { train })?;
        // A draft of new stops for it has no train any more.
        if self.core.train().picked() == Some(train) {
            self.core.adopt_session(&self.session);
        }
        (self.chosen, self.following) = (None, false);
        Ok(())
    }

    /// Says what a train takes on, at all of its stops or at one of its stations.
    pub fn choose_cargo(
        &mut self,
        train: usize,
        station: Option<usize>,
        cargo: CargoChoice,
    ) -> Result<(), ActionError> {
        self.flush()?;
        self.apply(SessionOrder::ChooseCargo {
            train,
            station,
            cargo,
        })
    }

    /// Says with how many cars that hold something a train leaves, all of its stops or one of
    /// its stations, at the least.
    pub fn wait_for_cars(
        &mut self,
        train: usize,
        station: Option<usize>,
        cars: usize,
    ) -> Result<(), ActionError> {
        self.flush()?;
        self.apply(SessionOrder::WaitForCars {
            train,
            station,
            cars,
        })
    }

    /// Says how many cars a train leaves with at the most, all of its stops or one of its
    /// stations.
    pub fn take_cars(
        &mut self,
        train: usize,
        station: Option<usize>,
        cars: usize,
    ) -> Result<(), ActionError> {
        self.flush()?;
        self.apply(SessionOrder::TakeCars {
            train,
            station,
            cars,
        })
    }

    /// Says which cars that carry nothing a train leaves with, all of its stops or one of its
    /// stations.
    pub fn add_cars(
        &mut self,
        train: usize,
        station: Option<usize>,
        extras: Extras,
    ) -> Result<(), ActionError> {
        self.flush()?;
        self.apply(SessionOrder::AddCars {
            train,
            station,
            extras,
        })
    }

    /// Sends a train at once to another of its stops, by its place among them.
    pub fn send_to(&mut self, train: usize, stop: usize) -> Result<(), ActionError> {
        self.flush()?;
        self.apply(SessionOrder::HeadFor { train, stop })
    }

    /// The button before a train of the list: the next priority for it, as in the original.
    pub fn next_priority(&mut self, train: usize) -> Result<(), ActionError> {
        let trains = self.session.trains();
        let one = trains.iter().find(|one| one.id == train);
        let Some(priority) = one.and_then(|one| one.priority) else {
            return Ok(());
        };
        let priority = priority.next();
        self.flush()?;
        self.apply(SessionOrder::SetPriority { train, priority })
    }

    /// The name the player gave a train or a station; empty where none was given.
    pub fn given_name(&self, what: Named) -> String {
        let name = match what {
            Named::Train(train) => self.session.train_name(train),
            Named::Station(station) => self.session.station_name(station),
            Named::State | Named::Town => None,
        };
        name.unwrap_or_default().to_string()
    }

    /// Gives it one, or with an empty one takes it back. The same again is no order.
    pub fn give_name(&mut self, what: Named, name: &str) -> Result<(), ActionError> {
        let name = name.trim().to_string();
        if what == Named::State {
            return self.save_as(&name);
        }
        if name == self.given_name(what) {
            return Ok(());
        }
        self.flush()?;
        self.apply(match what {
            Named::Train(train) => SessionOrder::NameTrain { train, name },
            Named::Station(station) => SessionOrder::NameStation { station, name },
            Named::State | Named::Town => return Ok(()),
        })
    }

    /// The towns of the map from A on, for the search. The second of each is for the kept games.
    pub fn town_names(&self) -> Vec<(String, String)> {
        let places = self.session.places().iter();
        let mut all: Vec<_> = places
            .map(|one| (one.name.clone(), String::new()))
            .collect();
        all.sort();
        all
    }

    /// What a train is called: the name the player gave it, or its number.
    pub fn train_called(&self, train: usize) -> String {
        let name = self.session.train_name(train);
        name.map_or_else(|| format!("Train {train}"), str::to_string)
    }

    /// What a station is called, by its label and in short.
    fn short_name(&self, label: &str) -> String {
        short_label(self.session.called(label))
    }

    /// Whether the company can own several trains in this game.
    pub fn several_trains(&self) -> bool {
        self.session.has_several_trains()
    }

    /// The train the window is on: the one chosen, else the one bought last.
    fn train(&self) -> Option<TrainStatus<'_>> {
        let trains = self.session.trains();
        let chosen = trains.iter().find(|train| Some(train.id) == self.chosen);
        chosen.or(trains.last()).copied()
    }

    /// Chooses a train of the list: the pane, the view and the buttons are then
    /// about it. The view goes to it where there is a train to see. `false`, and
    /// nothing changes, for no such train.
    pub fn choose_train(&mut self, id: usize) -> bool {
        if self.session.trains().iter().all(|train| train.id != id) {
            return false;
        }
        (self.chosen, self.inspected) = (Some(id), None);
        self.focus_train();
        true
    }

    /// The confirm button of S11 with the player's current consist: buys
    /// another train like the one the player has (the host's one-key buy).
    pub fn buy_like_player(&mut self) -> Option<Result<(), ActionError>> {
        let consist = self.next_train();
        self.buy(&consist.locomotive, &consist.cars)
    }

    /// What the next purchase is made of: like the train the window is on, or the
    /// first train of a map start, which has none to copy. Where locomotives come
    /// and go it has the one the player chose, then that train's, then a sensible
    /// one, the first of these that is on sale.
    fn next_train(&self) -> Consist {
        let like = self.consist();
        let Some(offers) = self.session.on_sale() else {
            return like;
        };
        let sold = |name: &String| offers.iter().any(|offer| offer.name == *name);
        let own = self.train().map(|_| like.locomotive.clone());
        let chosen = self.engine.clone().filter(sold).or(own.filter(sold));
        let cars = match self.cars.filter(|_| self.session.has_pull()) {
            Some(count) => vec![like.cars[0].clone(); count],
            None => like.cars,
        };
        Consist {
            locomotive: chosen.unwrap_or_else(|| first_train(&self.session).locomotive),
            cars,
        }
    }

    /// Gives the next train so many cars more or less, from 1 to 8, in a game where that
    /// makes it slower.
    pub fn change_cars(&mut self, by: i32) {
        if self.session.has_pull() {
            let cars = self.next_train().cars.len() as i32 + by;
            self.cars = Some(cars.clamp(1, MOST_CARS as i32) as usize);
        }
    }

    /// How often a locomotive breaks down, in a game where they do.
    fn breaks_down(&self, name: &str) -> Option<String> {
        let engine = self.session.stock()?.engine(name)?;
        let often = match engine.reliability {
            0..=3 => "often",
            4..=6 => "at times",
            _ => "seldom",
        };
        Some(format!("It breaks down {often}."))
    }

    /// How fast a locomotive pulls trains, as the train window shows it before the
    /// purchase. Empty in a game where every train gathers speed alike.
    fn pulls(&self, name: &str) -> Vec<[String; 5]> {
        const CARS: [usize; 4] = [2, 4, 6, 8];
        let Some([car, _]) = self.session.usual_cars() else {
            return Vec::new();
        };
        let row = |words: String, of: &dyn Fn(usize) -> String| {
            let [a, b, c, d] = CARS.map(of);
            [words, a, b, c, d]
        };
        let climb = |percent: u32| {
            let words = match percent {
                0 => "Level".to_string(),
                _ => format!("{percent}% uphill"),
            };
            let speed = |cars: usize| {
                let grade = f64::from(percent) / SHOWN_GRADE;
                let reach = self.session.would_reach(name, car * cars as f64, grade);
                reach.map_or(String::new(), |reach| format!("{reach:.0}"))
            };
            row(words, &speed)
        };
        let head = row("Cars".to_string(), &|cars| cars.to_string());
        [head].into_iter().chain(CLIMBS.map(climb)).collect()
    }

    /// Chooses the locomotive of the next purchase, by its catalogue name.
    pub fn choose_engine(&mut self, name: &str) {
        self.engine = Some(name.to_string());
    }

    /// What a locomotive is called in the window.
    pub(crate) fn engine_title(&self, name: &str) -> String {
        let models = self.session.market().map(|market| market.models.iter());
        let named = models.and_then(|mut models| models.find(|model| model.name == name));
        named.map_or_else(|| name.to_string(), |model| model.title.clone())
    }

    /// The locomotives on sale as the train window lists them.
    fn engine_views(&self) -> Vec<EngineView> {
        if !self.buying() {
            return Vec::new();
        }
        let chosen = self.next_train().locomotive;
        let cash = self.session.player().cash;
        let costs = self.session.prices().is_some();
        let offers = self.session.on_sale().unwrap_or_default().into_iter();
        let view = |offer: market::Offer| {
            let kind = match offer.power {
                Power::Steam => "Steam",
                Power::Diesel => "Diesel",
                Power::Electric => "Electric",
            };
            let speed = format!("{kind}, top speed {:.0} miles an hour.", offer.top_speed);
            let mut facts = Vec::new();
            if costs {
                // Each a line of its own: the table of its speeds stands below.
                let [price, keeps] = [offer.price, offer.upkeep].map(money);
                facts.push(format!("It costs {price}, then {keeps} a year."));
                // Of an electric one there is more to say, and no room for this.
                if self.session.has_pull() && offer.power != Power::Electric {
                    facts.push("It costs more a year as it ages.".to_string());
                }
            }
            facts.push(speed);
            // Else it is found out after it is paid for.
            if offer.power == Power::Electric {
                facts.push("It needs a wire all of its way.".to_string());
            }
            facts.extend(self.breaks_down(&offer.name));
            EngineView {
                pulls: match offer.name == chosen {
                    true => self.pulls(&offer.name),
                    false => Vec::new(),
                },
                chosen: offer.name == chosen,
                name: offer.name,
                title: offer.title,
                price: costs.then(|| money(offer.price)),
                payable: !costs || offer.price <= cash,
                facts,
            }
        };
        offers.map(view).collect()
    }

    /// The trains that broke down or crashed since this was asked last, in words for a
    /// banner. The first time there is nothing new.
    pub fn new_mishaps(&mut self) -> Option<String> {
        let last = self
            .session
            .mishaps()
            .first()
            .map(|one| (one.tick, one.train));
        let known = self.mishap.replace(last)?;
        let fresh = self.session.mishaps().iter();
        let fresh = fresh.take_while(|one| Some((one.tick, one.train)) != known);
        let words: Vec<String> = fresh.map(words::mishap).collect();
        (!words.is_empty()).then(|| words.join(" "))
    }

    /// What a train like the one the window is on is made of.
    fn consist(&self) -> Consist {
        self.train()
            .map(|train| train.consist.clone())
            .unwrap_or_else(|| first_train(&self.session))
    }

    /// The stations S10 offers as the next stop (the Train tool's).
    pub fn offered_stops(&self) -> Vec<usize> {
        self.core.offered_stops(&self.session)
    }

    /// Picks a train for the Train tool.
    pub fn pick_train(&mut self, train: usize) {
        self.core.pick_train(train);
    }

    pub fn add_stop(&mut self, station: usize) {
        self.core.add_stop(station);
    }

    pub fn remove_last_stop(&mut self) {
        self.core.remove_last_stop();
    }

    pub fn set_dwell(&mut self, ticks: u64) {
        self.core.set_dwell(ticks);
    }

    /// Keep a successful button action before updating the live tool state.
    fn finish_action(
        &mut self,
        staged: ClientCore,
        result: Result<(), SessionRefusal>,
    ) -> Result<(), ActionError> {
        if let Err(refusal) = result {
            self.core = staged;
            return Err(ActionError::Refused(refusal));
        }
        self.flush()?;
        // Each successful button action drafts exactly one order.
        let order = staged.orders()[self.applied].to_session_order();
        self.apply(order)?;
        self.core = staged;
        self.applied += 1;
        Ok(())
    }

    /// Gives the session each draft it has not seen, in order. A draft the
    /// session refuses, or that cannot be kept, changes nothing; the host
    /// keeps the reason for the message area and puts the core back in step.
    fn flush(&mut self) -> Result<(), ActionError> {
        while self.applied < self.core.orders().len() {
            let order = self.core.orders()[self.applied].to_session_order();
            self.applied += 1;
            if let Err(error) = self.apply(order) {
                self.core.adopt_session(&self.session);
                return Err(error);
            }
        }
        Ok(())
    }

    /// One order: the sink's `before`, the order on a copy, the sink's
    /// commit, and then the copy is the session.
    fn apply(&mut self, order: SessionOrder) -> Result<(), ActionError> {
        if let Some(sink) = self.sink.as_mut() {
            if let Err(error) = sink.before(&self.session) {
                return Err(self.fail_to_keep(error));
            }
        }
        let mut next = self.session.clone();
        if let Err(refusal) = next.apply(order.clone()) {
            self.session_refusal = Some(refusal.clone());
            if let SessionRefusal::Track(TrackRefusal::NoRights(none))
            | SessionRefusal::Station(StationRefusal::NoRights(none))
            | SessionRefusal::Industry(IndustryRefusal::NoRights(none)) = &refusal
            {
                self.wanted = none.price.map(|_| none.territory);
            }
            return Err(ActionError::Refused(refusal));
        }
        if let Some(sink) = self.sink.as_mut() {
            if let Err(error) = sink.committed(&next, &order) {
                return Err(self.fail_to_keep(error));
            }
        }
        self.session = next;
        self.session_refusal = None;
        self.storage_error = None;
        self.reopen_error = None;
        Ok(())
    }

    /// Carries out an order that comes from a recording or from the bot and not from the
    /// player's hand. It is kept where the game is kept, and a recording is not.
    pub(crate) fn show_order(&mut self, order: SessionOrder) -> Result<(), String> {
        if self.sink.is_some() {
            self.apply(order).map_err(|why| match why {
                ActionError::NotSaved(why) => format!("The game cannot be kept: {why}"),
                why => format!("an order of the bot's is refused: {why:?}"),
            })?;
        } else {
            let refused =
                |refusal: SessionRefusal| format!("a recorded order is refused: {refusal:?}");
            self.session.apply(order).map_err(refused)?;
        }
        self.core.adopt_session(&self.session);
        self.news_read();
        self.read_industries();
        Ok(())
    }

    fn fail_to_keep(&mut self, error: String) -> ActionError {
        self.storage_error = Some(error.clone());
        ActionError::NotSaved(error)
    }

    /// What was refused last, while it stands.
    pub fn refused(&self) -> Option<String> {
        let by_session = self.session_refusal.as_ref().map(|why| format!("{why:?}"));
        by_session.or_else(|| Some(format!("{:?}", self.core.last_refusal()?)))
    }

    /// The message area (S12): a failure to keep the session, else why the
    /// last reopen failed, else why the last action was refused, by the
    /// session if it refused a draft the core made, else by the core.
    /// Declared wording until the original's strings are mapped (M9 gap
    /// G10).
    pub fn message(&self) -> Option<String> {
        if let Some(notice) = &self.route_notice {
            return Some(notice.clone());
        }
        if let Some(error) = &self.storage_error {
            return Some(format!("Not saved: {error}"));
        }
        if let Some(error) = &self.reopen_error {
            return Some(format!("Not reopened: {error}"));
        }
        if let Some(refusal) = &self.session_refusal {
            return Some(format!("The session refused the order: {refusal:?}"));
        }
        self.core
            .last_refusal()
            .map(|refusal| format!("Refused: {refusal:?}"))
    }

    /// What the scenario asks for, as it stands.
    pub fn goal(&self) -> Option<Goal> {
        let key = (
            self.session.orders().len(),
            self.session.month(),
            self.session.changes_by_others(),
            // A medal can come on any day (#576).
            self.session.outcome(),
        );
        let mut kept = self.goal.borrow_mut();
        match &*kept {
            Some((at, goal)) if *at == key => goal.clone(),
            _ => {
                let goal = goal::goal(&self.session);
                *kept = Some((key, goal.clone()));
                goal
            }
        }
    }

    /// The two towns the scenario asks to join, or to join next, in its order,
    /// with their places: what the window's panel and overview show
    /// (#311). Empty for a session with no objective.
    pub fn objective_towns(&self) -> Vec<Town> {
        let Some(goal) = self.goal() else {
            return Vec::new();
        };
        goal.pair
            .iter()
            .filter_map(|name| {
                self.session
                    .places()
                    .iter()
                    .find(|place| &place.name == name)
                    .map(|place| Town {
                        name: place.name.clone(),
                        at: place.at,
                    })
            })
            .collect()
    }

    /// The outline of the ground the viewport shows: points along its
    /// border, in world units, through the current view's ground. Where
    /// the 3D view's border is over no map, the point is the one on the
    /// plane at height zero, so the outline still runs round the view.
    pub fn view_outline(&self) -> Vec<WorldPoint> {
        let Ok(ground) = self.ground() else {
            return Vec::new();
        };
        let camera = self.camera().ok();
        // In perspective the view ends at the horizon: the outline goes only as
        // far as things have names.
        let (centre, far) = match camera.filter(|_| self.in_perspective()) {
            Some(camera) => {
                let away = raster3d::FOCAL_HEIGHTS * f64::from(self.height) / camera.scale();
                (self.core.view().centre(), away / LEAST_NEARNESS)
            }
            None => ([0.0; 2], f64::INFINITY),
        };
        let at = |x: f64, y: f64| {
            let there = ground
                .world(x, y)
                .or_else(|| camera.map(|camera| camera.ground(x, y, 0.0)))?;
            let by = [0, 1].map(|axis| there[axis] - centre[axis]);
            let long = by[0].hypot(by[1]);
            Some(match long > far {
                true => [0, 1].map(|axis| centre[axis] + by[axis] * far / long),
                false => there,
            })
        };
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        const STEPS: usize = 16;
        let mut points = Vec::with_capacity(4 * STEPS);
        // Round the border in order, a side after another.
        for side in 0..4 {
            for step in 0..STEPS {
                let t = step as f64 / STEPS as f64;
                points.extend(match side {
                    0 => at(t * w, 0.0),
                    1 => at(w, t * h),
                    2 => at((1.0 - t) * w, h),
                    _ => at(0.0, (1.0 - t) * h),
                });
            }
        }
        points
    }

    /// Moves the view's centre to a world point, keeping the zoom and the
    /// camera's turn. Nothing but the view changes.
    pub fn look_at(&mut self, at: WorldPoint) {
        let centre = self.core.view().centre();
        self.input(InputEvent::Pan {
            dx_world: centre[0] - at[0],
            dz_world: centre[1] - at[1],
        });
    }

    /// What the message area says to the player: [`SessionHost::message`]
    /// with a refusal in the window's own words.
    pub fn notice(&self) -> Option<String> {
        let first = self.route_notice.is_some()
            || self.storage_error.is_some()
            || self.reopen_error.is_some();
        let refused = self
            .session_refusal
            .as_ref()
            .or_else(|| self.core.last_refusal());
        match refused {
            _ if first => self.message(),
            // The train window says what its draft wants as it stands now,
            // so a dispatch refused earlier is not repeated beside it.
            None | Some(SessionRefusal::Dispatch(_)) => None,
            Some(refusal) => {
                let (reason, remedy) = words::refusal(refusal);
                Some(format!("{reason}. {remedy}").trim_end().to_string())
            }
        }
    }

    /// Gives the game an order that the bot decided, as one of the player's.
    pub(crate) fn obey(&mut self, order: SessionOrder) -> Result<(), String> {
        let done = self.flush().and_then(|()| self.apply(order));
        self.core.adopt_session(&self.session);
        self.applied = self.core.orders().len();
        self.read_industries();
        done.map_err(|error| match error {
            ActionError::Refused(refusal) => words::refusal(&refusal).0,
            ActionError::NotSaved(why) | ActionError::NotReopened(why) => why,
        })
    }

    /// The model of the industry that stands there, and what it is called.
    pub(crate) fn works_named(&self, at: WorldPoint) -> Option<[String; 2]> {
        let all = self.session.industries().into_iter();
        let near = all.min_by(|a, b| distance(a.at, at).total_cmp(&distance(b.at, at)))?;
        (distance(near.at, at) < 50.0).then_some([near.kind, near.label])
    }

    /// How many ticks the month still has.
    pub(crate) fn left_of_the_month(&self) -> u64 {
        let month = u64::from(self.session.rules().ticks_per_month);
        month - self.session.tick() % month
    }

    /// How far the player is with the scenario's objective, and what to do
    /// next (P2): read from the stations built, the towns they serve, the
    /// chains of track that join them and the player's train, so a resumed
    /// session says what a played one does.
    pub fn guide(&self) -> Guide {
        let trains = self.session.trains();
        let train = !trains.is_empty();
        let running = trains.iter().any(|train| train.route.is_some());
        let idle = trains.iter().find(|train| train.route.is_none());
        let idle = idle.filter(|_| running).map(|train| train.id);
        let lost = matches!(
            self.session.outcome(),
            engine::session::Outcome::Lost { .. }
        );
        if !lost && self.session.company_lost().is_some() {
            let Guide { served, joined, .. } = self.guide_to(train, running);
            let ends = countries::lost_without_one(&self.session);
            let next = match (self.session.may_found(), ends) {
                (true, None) => {
                    "You run no company any more, and can found another: click Company \
                                 detail."
                        .to_string()
                }
                (true, Some(when)) => format!(
                    "You run no company any more, and can found another. Without one this map is \
                     lost {when}."
                ),
                (false, None) => {
                    "You run no company any more. Company detail says what you can do.".to_string()
                }
                (false, Some(when)) => {
                    format!("You run no company any more. Without one this map is lost {when}.")
                }
            };
            return Guide {
                town: None,
                served,
                joined,
                train,
                running,
                next,
                meanwhile: Vec::new(),
            };
        }
        if let Some(idle) = idle.filter(|_| !lost) {
            // One is at work and another waits for its stops.
            let Guide { served, joined, .. } = self.guide_to(train, running);
            return Guide {
                town: None,
                served,
                joined,
                train,
                running,
                next: format!("Next: give train {idle} its stops (the train hammer)."),
                meanwhile: Vec::new(),
            };
        }
        let guide = self.guide_to(train, running);
        let ended = lost || guide.next.starts_with("You have won");
        // A train that stands without stops is seen by nobody, and loses most time of all.
        let idle = self.idle_train().filter(|_| running && !ended);
        let idle = idle.map(|id| {
            let name = self.train_called(id);
            format!("Next: {name} needs its stops (the train hammer).")
        });
        match idle.or_else(|| self.next_service().filter(|_| running && !ended)) {
            Some(next) => Guide { next, ..guide },
            None if guide.next.starts_with("Next: save ") => Guide {
                meanwhile: self.meanwhile(),
                ..guide
            },
            None => guide,
        }
    }

    /// What there is to do once the scenario is lost.
    fn lost_words(&self) -> String {
        let why = match self.session.company_lost() {
            None => "The time is over.",
            Some(engine::money::Loss::WoundUp) => "Your company is wound up.",
            Some(engine::money::Loss::Dismissed) => "You run no company any more.",
        };
        format!("{why} Load goes back to your last save.")
    }

    /// [`SessionHost::guide`] for a company with a train, or one at work.
    fn guide_to(&self, train: bool, running: bool) -> Guide {
        let rights = self.rights_next(running);
        let Some(goal) = self.goal().filter(|goal| goal.pair.len() == 2) else {
            // Goods or money are asked for and no line.
            let next = match (self.goal(), self.session.outcome()) {
                (None, _) => String::new(),
                (_, engine::session::Outcome::Medal { .. }) => {
                    "You have won. Play on, or start another scenario.".to_string()
                }
                (_, engine::session::Outcome::Lost { .. }) => self.lost_words(),
                _ if running && rights.is_some() => rights.unwrap_or_default(),
                (Some(goal), _) if running && self.goods_lie_once() => {
                    let left = || loads_left(&self.session, &goal);
                    self.short_train().unwrap_or_else(left)
                }
                _ if running && self.session.seeded().is_some() => {
                    "Send your train where it has not been yet (the train hammer), and lay track \
                     to get there."
                        .to_string()
                }
                _ if running && self.session.trains().len() > 1 => {
                    "Your trains are at work. See in the stations' list what pays where."
                        .to_string()
                }
                _ if running => {
                    "Your train is at work. See in the stations' list what pays where.".to_string()
                }
                _ => self.next_with_costs(None, false),
            };
            return Guide {
                train,
                running,
                next,
                ..Guide::default()
            };
        };
        let stations = self.session.built_stations();
        let served: Vec<bool> = goal
            .pair
            .iter()
            .map(|city| stations.iter().any(|station| station.serves.contains(city)))
            .collect();
        // The chains that hold a station serving each town.
        let parts = self.session.station_parts();
        let chains = |city: &String| -> Vec<usize> {
            stations
                .iter()
                .filter(|station| station.serves.contains(city))
                .flat_map(|station| parts.iter().filter(|(id, _)| *id == station.id))
                .map(|(_, part)| *part)
                .collect()
        };
        let [from, to] = [&goal.pair[0], &goal.pair[1]].map(chains);
        let joined = from.iter().any(|chain| to.contains(chain));
        let tool = self.core.tool();
        let missing = goal
            .pair
            .iter()
            .zip(&served)
            .find(|(_, served)| !**served)
            .map(|(city, _)| city);
        let costs = self.session.prices().is_some();
        let next = match (missing, self.session.outcome()) {
            (_, engine::session::Outcome::Medal { .. }) if !goal.steps.is_empty() => {
                "You have won. Play on, or start another scenario.".to_string()
            }
            (None, _) if joined && goal.steps.iter().any(|(_, done)| !done) && running => {
                "Every line is there. Now let them earn.".to_string()
            }
            (None, _)
                if joined && goal.steps.iter().all(|(_, done)| *done) && !goal.steps.is_empty() =>
            {
                let last = "Every line is there. Run the clock to the day it counts";
                if train {
                    format!("{last}.")
                } else {
                    format!("{last}, and buy a train to earn.")
                }
            }
            (_, engine::session::Outcome::Pending)
                if !joined && rights.is_some() && (running || !costs) =>
            {
                rights.unwrap_or_default()
            }
            (_, engine::session::Outcome::Pending) if costs && !joined => {
                self.next_with_costs(missing.map(String::as_str), running)
            }
            (_, engine::session::Outcome::Lost { .. }) => self.lost_words(),
            (Some(city), _) if tool == Tool::Station => {
                format!("Next: find {city} and click dry ground beside it.")
            }
            (Some(city), _) => format!("Next: build a station at {city} (the station hammer)."),
            (None, _) if !joined && tool == Tool::Track => {
                "Next: click Route to join the two stations.".to_string()
            }
            (None, _) if !joined => "Next: join the two stations (the track hammer).".to_string(),
            (None, _) if !train && tool == Tool::Train => "Next: click Buy.".to_string(),
            (None, _) if !train => "Next: buy a train (the train hammer).".to_string(),
            (None, _) if !running && tool == Tool::Train => {
                "Next: add both stations as stops, then Dispatch.".to_string()
            }
            (None, _) if !running => {
                "Next: give your train its stops (the train hammer).".to_string()
            }
            (None, _) => "Your line is open. Run the clock and follow your train.".to_string(),
        };
        Guide {
            town: None,
            served,
            joined,
            train,
            running,
            next,
            meanwhile: Vec::new(),
        }
    }

    /// The rights to buy next for what the scenario asks, or to earn for: the
    /// cheapest first. In a game with costs a train has to earn something before.
    fn rights_next(&self, running: bool) -> Option<String> {
        let goal = self.goal()?;
        let priced = goal
            .rights
            .iter()
            .filter_map(|none| Some((none.price?, none)));
        let (price, none) = priced.min_by_key(|(price, _)| *price)?;
        let cost = money(price as f64);
        Some(match price {
            0 => format!(
                "Next: take the rights in {} (the Rights button).",
                none.name
            ),
            _ if price as f64 <= self.session.player().cash => format!(
                "Next: buy the rights in {} for {cost} (the Rights button).",
                none.name
            ),
            _ if running => format!("Next: earn {cost} for the rights in {}.", none.name),
            _ => return None,
        })
    }

    /// What to do next in a game with costs until the objective's towns are
    /// joined: the whole line costs more than the company starts with, so a
    /// short one has to earn first.
    fn next_with_costs(&self, missing: Option<&str>, running: bool) -> String {
        // To look for the next line takes long, and one who watches is not told.
        if self.watched {
            return String::new();
        }
        // Those of a company whose track is joined are as good to go to.
        let parts = self.session.stops();
        let tool = self.core.tool();
        if running {
            return self.losing().unwrap_or_else(|| self.next_line(missing));
        }
        let line = parts
            .iter()
            .enumerate()
            .any(|(index, a)| parts[index + 1..].iter().any(|b| a.1 == b.1));
        match self.session.built_stations().len() {
            0 => return self.two_towns(),
            1 if !line => return self.second_town(),
            _ if !line && self.too_far() => {
                "Next: these stations are too far apart for your money. Build a nearer one."
            }
            _ if !line && tool == Tool::Track => "Next: click Route to join the nearest stations.",
            _ if !line => "Next: join two near stations (the track hammer).",
            _ if self.session.trains().is_empty() => "Next: buy a train (the train hammer).",
            _ if self.session.build_bars().trains => {
                "Next: give a train its stops (the train hammer). Click a goal to find it."
            }
            _ => "Next: give your train its stops, and earn.",
        }
        .to_string()
    }

    /// Two years in a row that ended with a loss, where the company has little left for more of
    /// them: nothing else says that the railway does not pay.
    fn losing(&self) -> Option<String> {
        const YEARS_LEFT: f64 = 10.0;
        let books = self.session.books()?;
        let [last, before] = [1, 2].map(|ago| books.profit(ago));
        let (last, before) = (last?, before?);
        let short = self.session.player().cash < -last * YEARS_LEFT;
        // The years before the game began had no railway.
        let ran = self.session.month() >= 24;
        if !ran || !short || last >= 0.0 || before >= 0.0 {
            return None;
        }
        use rt3_kit::companies::Line;
        let costs = [
            (Line::TrackMaintenance, "keeping track"),
            (Line::StationMaintenance, "keeping stations"),
            (Line::TrainMaintenance, "keeping trains"),
            (Line::Fuel, "running trains"),
            (Line::Interest, "interest"),
            (Line::Overhead, "the office"),
            (Line::Salaries, "salaries"),
            (Line::IndustryProfits, "industry"),
        ];
        let cost = |line| books.line(line, 1).unwrap_or(0.0);
        let most = costs.iter().min_by(|a, b| cost(a.0).total_cmp(&cost(b.0)));
        Some(format!(
            "Next: stop the losses, {} last year. Most went for {}.",
            money(-last),
            most?.1
        ))
    }

    /// Whether the line the Route button last found, between the stations
    /// that stand now, is still more than the company can pay.
    fn too_far(&self) -> bool {
        self.unpaid_route.is_some_and(|(stations, cost)| {
            stations == self.session.built_stations().len()
                && cost as f64 > self.session.player().cash
        })
    }

    /// What the train earned and what it costs to keep, in a game with costs.
    fn earnings(&self) -> Vec<String> {
        if self.session.prices().is_none() {
            return Vec::new();
        }
        let train = self.train();
        let last = (train.as_ref().and_then(|train| train.last))
            .map(|trip| format!("Last trip earned {}", money(trip.fare)));
        // What the whole railway costs is told where no train is shown.
        let own = train.and_then(|train| self.session.train_upkeep(train.id));
        let upkeep = match own {
            Some(own) => format!("Upkeep {} a year, without fuel", money(own)),
            None => format!(
                "Upkeep of the railway {} a year",
                money(self.session.yearly_upkeep())
            ),
        };
        last.into_iter().chain([upkeep]).collect()
    }

    /// The Track tool's draft run on to where a click or a release would end
    /// it now: what is drawn, measured, priced and laid.
    fn drawn_draft(&self) -> Option<Vec<WorldPoint>> {
        let track = self.core.track();
        // A drag along track lays none of its own.
        let draft = track.draft().filter(|_| self.taking.second.is_none())?;
        let Some(pointer) = self.pointer else {
            return Some(draft.points.clone());
        };
        let per_px = self.core.view().world_per_px();
        let world = self.world_to_lay();
        let (at, end) = track.reach(pointer, &world, per_px);
        Some(track.laid(at, end, &world))
    }

    /// What the draft up to the pointer comes to, for the note beside it.
    fn draft_hint(&self) -> Option<String> {
        self.core.track().draft()?;
        if let Some(second) = &self.taking.second {
            return Some(self.second_hint(second));
        }
        let grade = self
            .draft_grade()
            .map(|(percent, _)| format!("grade {percent:.1}%, {}", steepness(percent)));
        let bridges = self.draft_bridges();
        let double = self.laid_as.double.then(|| "double track".to_string());
        let shore = self.ends_at_shore().then(|| "up to the shore".to_string());
        let parts: Vec<String> = self
            .draft_cost()
            .into_iter()
            .chain(double)
            .chain(bridges)
            .chain(grade)
            .chain(shore)
            .chain(
                self.joined_at_pointer()
                    .map(|name| format!("into the track of the {name}")),
            )
            .collect();
        (!parts.is_empty()).then(|| capital(&parts.join(", ")))
    }

    /// The name of another company, by its number.
    fn company_called(&self, company: u32) -> Option<String> {
        let others = self.session.others().iter();
        let mut others = others.filter(|one| one.company == company);
        others.next().map(|one| one.name.clone())
    }

    /// The company whose line the track tool would join where the pointer is.
    fn joined_at_pointer(&self) -> Option<String> {
        match self.track_preview()?.end {
            End::Join(Join::Another { company }) => self.company_called(company),
            _ => None,
        }
    }

    /// What the stops that are chosen will cost where the way leads over another company's
    /// line, and whether a whole trip between two of them brings nothing.
    fn shared_way(&self) -> Option<(String, bool)> {
        let tool = self.core.train();
        let parts = self.session.share_of_others(tool.picked()?, tool.stops())?;
        let whole = |part: &f64| *part > 0.995;
        let most = parts.iter().copied().fold(0.0, f64::max);
        if most < 0.005 {
            return None;
        }
        if parts.iter().all(whole) {
            let words = "All of this way is another company's track: it gets all that the train \
                         brings, and you nothing. Add a stop on your own track.";
            return Some((words.to_string(), true));
        }
        if let Some(at) = parts.iter().position(whole) {
            let stops = tool.stops();
            let name = |at: usize| short_label(&self.station_label(stops[at % stops.len()]));
            let (from, to) = (name(at), name(at + 1));
            let words = format!(
                "From {from} to {to} all is another company's track: what that trip brings goes \
                 to it, and you get nothing."
            );
            return Some((words, true));
        }
        let least = parts.iter().copied().fold(1.0, f64::min);
        let [least, most] = [least, most].map(|part| (part * 100.0).round() as i64);
        let part = match least == most {
            true => format!("{most}%"),
            false => format!("{least}% to {most}%"),
        };
        let words = format!(
            "{part} of what a trip brings goes to the company whose track it uses. Its trains go \
             first there."
        );
        Some((words, false))
    }

    /// Whether water keeps the drag from the pointer: it would end at the shore.
    fn ends_at_shore(&self) -> bool {
        let (Some(pointer), world) = (self.pointer, self.world_to_lay()) else {
            return false;
        };
        let (track, per_px) = (self.core.track(), self.core.view().world_per_px());
        track.draft().is_some()
            && track.reach(pointer, &world, per_px) != track.snap_at(pointer, &world, per_px)
    }

    /// Why the drag ends at the shore, if it does.
    fn why_the_shore(&self) -> Option<String> {
        let pointer = self.pointer.filter(|_| self.ends_at_shore())?;
        let world = self.world_to_lay();
        let since = engine::bridge::SUSPENSION_YEAR;
        // On the far bank it is open water that keeps the track from getting there.
        let open = !world.is_water(pointer) || world.is_open_water(pointer);
        let early = world.bridge_year().is_some_and(|year| year < since);
        Some(match open && early {
            true => format!("Up to the shore: no bridge crosses open water before {since}"),
            false => {
                "Up to the shore: track cannot end in water. Go on to the far bank".to_string()
            }
        })
    }

    /// What the Track tool's draft up to the pointer would cost, in a game
    /// with costs.
    fn draft_cost(&self) -> Option<String> {
        self.session.prices()?;
        let points = self.drawn_draft()?;
        Some(money(self.session.track_cost_for(&points, self.laid_as)))
    }

    /// What the steepest part of the Track tool's draft means for a train the player would
    /// be offered now, in a game where slopes slow one.
    fn draft_pull(&self) -> Option<String> {
        let (percent, _) = self.draft_grade()?;
        let train = self.next_train();
        let [car, _] = self.session.usual_cars()?;
        let cars = train.cars.len();
        let speed = |grade: f64| {
            let weight = car * cars as f64;
            self.session.would_reach(&train.locomotive, weight, grade)
        };
        Some(format!(
            "{} with {cars} cars: {:.0} miles an hour up it, {:.0} on the level",
            self.engine_title(&train.locomotive),
            speed(percent / SHOWN_GRADE)?,
            speed(0.0)?,
        ))
    }

    /// The bridges of the Track tool's draft up to the pointer, and its tunnels and
    /// overpasses, in words.
    fn draft_bridges(&self) -> Option<String> {
        let words = self.draft_structures();
        (!words.is_empty()).then(|| standing::row(words))
    }

    /// The railway as the window's lists and its route map show it.
    pub fn railway(&self) -> Railway {
        let session = &self.session;
        let places = session.station_places();
        let chains = session.chains();
        let joined = |id: usize| places.iter().any(|place| place.station == id);
        let mut stations: Vec<StationView> = session
            .built_stations()
            .iter()
            .map(|station| StationView {
                id: station.id,
                name: self.short_name(&station.label),
                at: station.at,
                serves: station.serves.clone(),
                joined: joined(station.id),
                size: station.size,
                owner: None,
                loads: self.station_loads(station.id),
                goods: self.station_goods(station.id),
                waits: self.station_waits(station.id),
            })
            .collect();
        // A saved station stands where its track does.
        for saved in session.station_attachments() {
            let at = places
                .iter()
                .find(|place| place.station == saved.slot)
                .and_then(|place| Some(chains.get(place.chain)?.points.get(place.point)?.1));
            if let Some(at) = at {
                stations.push(StationView {
                    id: saved.slot,
                    name: self.short_name(&saved.label),
                    at,
                    serves: Vec::new(),
                    joined: true,
                    ..StationView::default()
                });
            }
        }
        let consist = self.shown_train();
        let tool = self.core.train();
        let blocked = tool.picked().and_then(|train| {
            session
                .check_schedule(train, tool.stops(), tool.dwell_ticks())
                .err()
                .map(|refusal| words::dispatch(&refusal))
        });
        let several = self.several_trains();
        let route = self
            .train()
            .and_then(|train| train.route.zip(Some(train.trip)))
            .map(|((_, schedule), trip)| {
                let stops = &schedule.stops;
                // Dwelling at the stop reached last, else bound for the next.
                let current = match trip {
                    Some(train) => match train.stops.last() {
                        Some(last) if last.departure.is_none() => train.stops.len() - 1,
                        _ => train.stops.len(),
                    },
                    None => stops.len(),
                }
                .min(stops.len().saturating_sub(1));
                // Which of them the train goes to, or goes to next from where it stands.
                let bound = self.player_train().and_then(|id| session.bound_for(id));
                let current = bound.unwrap_or(current);
                // A train of several goes round its stops: the way back to the
                // first is no stop of its own.
                let ends = [stops.first(), stops.last()].map(|stop| stop.map(|s| s.station.slot));
                let round = several && stops.len() > 2 && ends[0] == ends[1];
                let count = stops.len() - usize::from(round);
                let current = if round { current % count } else { current };
                stops[..count]
                    .iter()
                    .enumerate()
                    .map(|(index, stop)| StopView {
                        name: self.short_name(&stop.station.label),
                        current: index == current,
                    })
                    .collect()
            })
            .unwrap_or_default();
        Railway {
            stations,
            // Each line by itself: one that branches off begins at the branch.
            track: chains
                .iter()
                .flat_map(|chain| {
                    let place = |index: &usize| chain.points[*index].1;
                    let lines = chain.lines.iter();
                    lines.map(move |line| line.points.iter().map(place).collect())
                })
                .collect(),
            theirs: {
                let theirs = session.stations_of_others().into_iter();
                let view = |station: &engine::session::BuiltStation| StationView {
                    id: station.id,
                    name: self.short_name(&station.label),
                    at: station.at,
                    serves: station.serves.clone(),
                    joined: true,
                    size: station.size,
                    ..StationView::default()
                };
                let of = |owner: u32| self.company_called(owner);
                let named = theirs.map(|(owner, station, _)| StationView {
                    owner: of(owner),
                    ..view(station)
                });
                named.collect()
            },
            others: {
                let lines = session.others().iter().flat_map(|one| &one.lines);
                lines.map(|line| line.points().to_vec()).collect()
            },
            several,
            trains: self.train_views(),
            year: session
                .date()
                .and_then(|date| i32::try_from(date.year).ok()),
            owned: self.player_train(),
            worth: self.train().and_then(|train| {
                session.prices()?;
                Some(money(session.paid_for(train.id)?))
            }),
            consist: format!(
                "{} with {} cars",
                self.engine_title(&consist.locomotive),
                consist.cars.len()
            ),
            engines: self.engine_views(),
            cars: (session.has_pull() && self.buying()).then_some(consist.cars.len()),
            pace: self.train().and_then(|train| {
                let pace = words::pace(&session.pace(train.id)?, &train)?;
                Some(match self.wants(train.id) {
                    Some(wants) => format!("{pace} {wants}"),
                    None => pace,
                })
            }),
            price: session.prices().and_then(|prices| {
                let engine = prices.locomotive(&consist.locomotive)?;
                Some(format!(
                    "It costs {}, and {} a year to keep.",
                    money(engine.price),
                    money(engine.upkeep)
                ))
            }),
            drafting: tool.picked().is_some(),
            draft: tool.stops().to_vec(),
            shared: self.shared_way(),
            replacing: self.replacement(),
            copy: self.copy_words(),
            replaceable: !session.bars_now().replacing,
            holders: self.holders(),
            retirable: !session.bars_now().retiring,
            blocked,
            route,
            status: self.roster(),
            following: self.following,
            earnings: self.earnings(),
            goods: self.inspected.and_then(|id| self.goods_sheet(id)),
            aboard: self.aboard_sheet(),
            way: self.way_of_train(),
            express: session.has_express(),
            choice: self.choice_view(),
            takes: self.takes(),
            ledger: self.ledger_rows(),
            lists: self.ledger_lists(),
            cargo_names: self.cargo_names(),
            money: session.has_money(),
            companies: self.company_rows(),
            bank: self.bank_view(),
            exchange: self.open_market(),
            founding: self.founding_view(),
            may_found: self.may_found(),
            emblem: session.emblem(),
            deal: self.deal_card(),
            rights: self.rights_for_sale(),
            wanted: self.wanted,
            cash: money(session.player().cash),
            sandbox: session.sandbox(),
            countries: self.countries(),
            industry: session.industry_rules().is_some(),
            siting: self.siting().is_some(),
            services: session.has_services(),
            placing: self.placing(),
            station_size: self.core.station_size(),
            industries: self.industry_rows(),
            market: self.lists_industry(),
            for_sale: self.works_rows(),
            own_works: self.own_works(),
            all_works: self.all_works(),
            no_industries: self.no_industries(),
            works: self.industry_card(),
            site: self.industry_question(),
            taking: self.taking_down(),
            take: self.take_card().or_else(|| self.second_card()),
            laying: self.laying_view(),
            flexible: self.core.is_flexible(),
        }
    }

    /// What a station has, what each cargo is worth there, and the player's
    /// station that pays most for it. `None` in a game with declared fares.
    fn goods_sheet(&self, id: usize) -> Option<CargoSheet> {
        let session = &self.session;
        if !session.has_freight() {
            return None;
        }
        let stations = session.built_stations();
        let name = stations.iter().find(|station| station.id == id)?;
        let mut goods = session.goods(id);
        // The most of it first, and then what is dearest here.
        goods.sort_by(|a, b| {
            let there = |goods: &Goods| (goods.loads * 10.0) as i64;
            (there(b), b.price).cmp(&(there(a), a.price))
        });
        let others: Vec<(String, Vec<Goods>)> = stations
            .iter()
            .filter(|station| station.id != id)
            .map(|station| (self.short_name(&station.label), session.goods(station.id)))
            .collect();
        let best = |cargo: &str| {
            let priced = others.iter().filter_map(|(name, goods)| {
                let found = goods.iter().find(|goods| goods.cargo == cargo)?;
                Some((found.price, name))
            });
            priced.max_by_key(|(price, _)| *price)
        };
        let (here, gone): (Vec<&Goods>, Vec<&Goods>) =
            goods.iter().partition(|goods| goods.loads >= 0.1);
        let (mut rows, others) = self.traveller_rows(name);
        rows.extend(here.iter().map(|goods| {
            let more = match best(&goods.cargo) {
                Some((price, name)) if price > goods.price => {
                    format!("{} at {name}", money(f64::from(price)))
                }
                Some(_) => "pays best here".to_string(),
                None => String::new(),
            };
            [
                plain_name(&goods.cargo).to_string(),
                format!("{:.1}", goods.loads),
                money(f64::from(goods.price)),
                more,
            ]
        }));
        let gone: Vec<String> = gone
            .iter()
            .map(|goods| {
                format!(
                    "{} {}",
                    plain_name(&goods.cargo),
                    money(f64::from(goods.price))
                )
            })
            .collect();
        Some(CargoSheet {
            title: format!(
                "{}: loads, and what one is worth",
                self.short_name(&name.label)
            ),
            rows,
            larger: self.larger(id),
            station: Some(id),
            foot: if gone.is_empty() {
                others
            } else {
                let gone = gone.join(", ");
                let gone = format!("It has none of these, but pays for them: {gone}.");
                format!("{others} {gone}").trim_start().to_string()
            },
            record: None,
        })
    }

    /// The way of the train looked at, for the small map.
    fn way_of_train(&self) -> Vec<WorldPoint> {
        let route = self.train().and_then(|train| train.route);
        let points = route.map_or(&[][..], |(path, _)| &path.points);
        points.iter().map(|[x, z, _]| [*x, *z]).collect()
    }

    /// What the player's train carries and what its last trip was paid for.
    /// `None` without a route or in a game with declared fares.
    fn aboard_sheet(&self) -> Option<CargoSheet> {
        let session = &self.session;
        let train = self.train()?;
        let (_, schedule) = train.route?;
        if !session.has_freight() {
            return None;
        }
        let aboard = session.aboard_train(train.id);
        let next = train.trip.and_then(|train| {
            let stop = schedule.stops.get(train.stops.len())?;
            Some(self.short_name(&stop.station.label))
        });
        let title = match (aboard.is_empty(), next) {
            (true, _) => "The train carries nothing now".to_string(),
            (false, Some(next)) => format!("The train carries, for {next}"),
            (false, None) => "The train carries".to_string(),
        };
        let rows = aboard
            .iter()
            .map(|line| {
                [
                    plain_name(&line.cargo).to_string(),
                    format!("{:.1}", line.loads),
                    money(line.dollars),
                    "on arrival".to_string(),
                ]
            })
            .collect();
        let foot = match train.last {
            _ if self.goods_lie_once() => {
                "Nothing is paid for goods here: what counts is what comes to the port.".to_string()
            }
            None if session.has_express() => {
                "It is paid as it arrives: goods what they are worth more there than here, \
                 passengers and mail by their way."
                    .to_string()
            }
            None => "It is paid as it arrives: what the goods are worth more there than here."
                .to_string(),
            Some(trip) if trip.cargo.is_empty() => "The last trip carried nothing.".to_string(),
            Some(trip) => {
                let paid = trip.cargo.iter().map(|line| {
                    let loads = format!("{:.1}", line.loads);
                    format!(
                        "{loads} {} {}",
                        plain_name(&line.cargo),
                        money(line.dollars)
                    )
                });
                let paid = paid.collect::<Vec<_>>().join(", ");
                match trip.others != 0.0 {
                    true => format!(
                        "The last trip: {paid}. Of that {} went to those whose track it used.",
                        money(trip.others)
                    ),
                    false => format!("The last trip: {paid}."),
                }
            }
        };
        Some(CargoSheet {
            title,
            rows,
            foot,
            larger: Vec::new(),
            station: None,
            record: Some(self.record_of(&train)),
        })
    }

    /// Inspects a station (P6): the view goes to it at the play zoom, and
    /// its coverage stays drawn while no tool is chosen. `false`, and
    /// nothing changes, for no such station. Nothing is ordered.
    pub fn inspect_station(&mut self, id: usize) -> bool {
        let railway = self.railway();
        let Some(station) = railway.stations.iter().find(|station| station.id == id) else {
            return false;
        };
        self.following = false;
        self.look_closely(station.at, ZoomLevel::Game);
        self.inspected = Some(id);
        true
    }

    /// The station being inspected, if any.
    pub fn inspected(&self) -> Option<usize> {
        self.inspected
    }

    /// Stops inspecting a station.
    pub fn leave_station(&mut self) {
        self.inspected = None;
    }

    /// The size of the world's picture from now on.
    pub fn resize(&mut self, width: u32, height: u32) {
        if (self.width, self.height) != (width, height) {
            (self.width, self.height) = (width, height);
            self.behind.replace(None);
            self.outline_key = None;
        }
    }

    pub(crate) fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub(crate) fn wide(&self) -> f64 {
        f64::from(self.width)
    }

    /// Moves the view over a point at any zoom, in powers of two of a cell's pixels: the
    /// picture of the next zoom that shows as much is drawn larger.
    pub fn look_from(&mut self, at: WorldPoint, zoom: f64) {
        self.stop_moving();
        if self.in_perspective() {
            let [near, far] = self.zoom_ends();
            self.set_zoom(zoom.clamp(far, near), at);
            self.look_at_ground(at);
            return;
        }
        let levels = [
            (8.0, ZoomLevel::Street),
            (7.0, ZoomLevel::Detail),
            (6.0, ZoomLevel::Close),
            (5.0, ZoomLevel::Game),
        ];
        let level = levels.into_iter().find(|(from, _)| *from <= zoom + 1e-6);
        let (from, level) = level.unwrap_or((3.0, ZoomLevel::Region));
        self.look_closely(at, level);
        self.lens = (zoom - from).exp2().max(1.0);
    }

    /// The nearest and the farthest zoom of [`SessionHost::look_from`]: in
    /// perspective those of the original's camera, for a world of this height.
    pub fn zoom_ends(&self) -> [f64; 2] {
        if !self.in_perspective() {
            return [10.0, 3.0];
        }
        let focal = raster3d::FOCAL_HEIGHTS * f64::from(self.height);
        let cell = client_core::scene::CELL_UNITS as f64;
        raster3d::DISTANCES.map(|away| (focal / away * cell).log2())
    }

    /// Moves the view to a place of the log, near enough to see what is there.
    pub(crate) fn show_place(&mut self, at: WorldPoint) {
        let zoom = self.zoom().clamp(5.0, 7.0);
        self.look_from(at, zoom);
        self.drop_lens();
    }

    /// The ground in the middle of the picture.
    pub(crate) fn middle(&self) -> WorldPoint {
        self.ground()
            .map_or_else(|_| self.view().centre(), |ground| ground.centre())
    }

    /// The view's zoom, as [`SessionHost::look_from`] takes it.
    pub(crate) fn zoom(&self) -> f64 {
        f64::from(self.view().px_per_cell()).log2() + self.lens.log2()
    }

    /// How much larger the picture is drawn than its zoom says, while the view flies.
    pub fn lens(&self) -> f64 {
        self.lens
    }

    /// Says whether the game is watched, and not played by hand.
    pub(crate) fn set_watched(&mut self, watched: bool) {
        self.watched = watched;
    }

    /// Leaves track out of the picture, and the names of all but one train and the towns.
    pub(crate) fn leave_out(&mut self, unlaid: Vec<Vec<WorldPoint>>, near: Option<Option<usize>>) {
        (self.unlaid, self.near) = (unlaid, near);
    }

    /// Whether the picture leaves out something that is there.
    pub fn leaves_out(&self) -> bool {
        !self.unlaid.is_empty() || self.near.is_some()
    }

    /// Takes the picture at its own size again. In perspective every size is its own.
    pub(crate) fn drop_lens(&mut self) {
        if !self.in_perspective() {
            self.lens = 1.0;
        }
    }

    /// Moves the view over a point at a zoom.
    pub(crate) fn look_closely(&mut self, at: WorldPoint, zoom: ZoomLevel) {
        self.stop_moving();
        self.bring_to(zoom, at);
        self.lens = 1.0;
        self.look_at_ground(at);
    }

    /// Moves the view so that the ground at `at` is in its middle: in the
    /// 3D view a point on high ground is drawn above the plane the view's
    /// centre lies in.
    pub(crate) fn look_at_ground(&mut self, at: WorldPoint) {
        let over = match self.projection {
            Projection::Planar => at,
            Projection::ThreeD => self
                .terrain
                .as_ref()
                .and_then(|terrain| raster3d::ground_at(terrain, at[0], at[1]))
                .zip(self.camera().ok())
                .map_or(at, |(height, camera)| {
                    camera.centred_on(&raster3d::Hit {
                        x: at[0],
                        z: at[1],
                        y: height,
                    })
                }),
        };
        self.look_at(over);
    }

    /// Whether the view follows the player's train.
    pub fn following(&self) -> bool {
        self.following
    }

    /// Follows the player's train, or stops (V6). There is nothing to
    /// follow before the train has a route.
    pub fn set_following(&mut self, following: bool) {
        let route = self.train().is_some_and(|train| train.route.is_some());
        self.following = following && route && self.focus_train();
    }

    /// Keeps a followed train in the middle of the view. For the tick
    /// between two trips no train is drawn, and the view waits.
    pub fn follow(&mut self) {
        if self.following {
            if let Some(at) = self.train_at() {
                self.look_at_ground(at);
            }
        }
    }

    /// The player moved the view by hand: it no longer follows.
    pub fn stop_following(&mut self) {
        self.following = false;
    }

    /// Moves the camera by a button of the window (V3): the ground at the
    /// middle of the view stays there. Nothing but the view changes, and
    /// the camera stops at its lowest and highest preset.
    pub fn move_camera(&mut self, camera: Camera) {
        let middle = match self.ground() {
            Ok(ground) => ground.centre(),
            Err(_) => return,
        };
        match camera {
            Camera::MapRight => self.send_a_step(-1, 0),
            Camera::MapLeft => self.send_a_step(1, 0),
            Camera::Lower => self.send_a_step(0, -1),
            Camera::Raise => self.send_a_step(0, 1),
            Camera::ZoomIn | Camera::ZoomOut => {
                let steps = if camera == Camera::ZoomIn { 1 } else { -1 };
                if self.in_perspective() {
                    self.send_zoom(f64::from(steps) * raster3d::WHEEL_STEP.log2(), middle);
                } else {
                    let anchor_world = middle;
                    self.input(InputEvent::Zoom {
                        steps,
                        anchor_world,
                    });
                }
            }
            Camera::Reset => {}
        }
    }

    /// Puts the camera back (V3): over the town given, else the first of
    /// the objective's, at the play zoom, the usual turn and the usual
    /// height. It says which town it went to.
    pub fn reset_view(&mut self, town: Option<usize>) -> Option<usize> {
        self.set_upright();
        let town = town.unwrap_or(0);
        self.focus_town(town).then_some(town)
    }

    /// Which way the Station tool's station faces on the screen, across
    /// and down.
    fn needle(&self) -> Option<(f64, f64)> {
        if self.core.tool() != Tool::Station {
            return None;
        }
        let at = self.core.view().centre();
        let [behind, _, ahead] = station_track(at, self.core.station_heading());
        let pixel = |at: WorldPoint| match self.projection {
            Projection::Planar => {
                let (x, y) = crate::world_to_screen(self.core.view(), self.width, self.height, at);
                Some((f64::from(x), f64::from(y)))
            }
            Projection::ThreeD => {
                let [x, z] = scene::fixed_point(at);
                Some(self.camera().ok()?.pixel([x, 0, z]))
            }
        };
        let (from, to) = (pixel(behind)?, pixel(ahead)?);
        Some((to.0 - from.0, to.1 - from.1))
    }

    /// Focuses the nth town of the scenario's objective: the view's centre
    /// becomes the town, at the play zoom. `false`, and nothing changes,
    /// when the session has no such town. Nothing but the view changes.
    pub fn focus_town(&mut self, index: usize) -> bool {
        let goal = self.goal();
        let name = goal.as_ref().and_then(|goal| goal.pair.get(index));
        name.is_some_and(|name| self.find_town(name))
    }

    /// Moves the view to a town by its name; `false` where there is none.
    pub fn find_town(&mut self, name: &str) -> bool {
        let mut places = self.session.places().iter();
        let place = places.find(|place| place.name == name);
        let Some(at) = place.map(|place| place.at) else {
            return false;
        };
        self.following = false;
        self.look_closely(at, ZoomLevel::Game);
        true
    }

    /// Which conditions of the goal have places to show on the map, in its order.
    pub fn findable(&self) -> Vec<bool> {
        let goal = self.goal();
        goal.map_or_else(Vec::new, |goal| {
            goal.wants
                .iter()
                .map(|want| want.what.has_places())
                .collect()
        })
    }

    /// Moves the view to a place that a condition of the goal is about, and to
    /// the next one when it is asked again. What there is to say of it. Nothing
    /// but the view changes.
    pub fn find_for_goal(&mut self, index: usize) -> Option<String> {
        let goal = self.goal()?;
        let places = goal::places(&self.session, &goal.wants.get(index)?.what);
        let next = match self.found {
            Some((last, nth)) if last == index => nth + 1,
            _ => 0,
        };
        if places.is_empty() {
            return None;
        }
        let nth = next % places.len();
        self.found = Some((index, nth));
        self.following = false;
        let (at, words) = &places[nth];
        self.look_closely(*at, ZoomLevel::Game);
        Some(words.clone())
    }

    /// The towns a station at `at` would serve, nearest first: the
    /// session's own rule, read from its places.
    fn serves(&self, at: WorldPoint) -> Vec<String> {
        let mut near: Vec<(f64, &str)> = self
            .session
            .places()
            .iter()
            .map(|place| (distance(at, place.at), place.name.as_str()))
            .filter(|(distance, _)| *distance <= STATION_CATCHMENT)
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(b.1)));
        near.into_iter().map(|(_, name)| name.to_string()).collect()
    }

    /// Beside the pointer, which town a station there would serve. Houses can lie in its ring
    /// while their town is too far off to be served, so that town is named.
    fn who_it_serves(&self, preview: &StationPreview) -> Vec<String> {
        /// So many times farther than a station serves, a town is still the one that is meant.
        const MEANT: f64 = 4.0;
        if !preview.serves.is_empty() {
            return vec![format!("Serves {}", preview.serves.join(", "))];
        }
        let places = self.session.places().iter();
        let near = places
            .map(|place| (distance(preview.at, place.at), place))
            .filter(|(away, _)| *away <= MEANT * STATION_CATCHMENT)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match near {
            Some((_, town)) => vec![
                format!("Too far from {} to serve it", town.name),
                "Go nearer to the mark under its name.".to_string(),
            ],
            None => vec!["Serves no town".to_string()],
        }
    }

    /// The ring a station's customers are in, on the screen: its reach, and in a game without
    /// freight how far off a town can be that it serves.
    fn ring(&self, at: WorldPoint, reach: Option<StationReach>) -> Vec<(f64, f64)> {
        let (middle, radius) =
            reach.map_or((at, STATION_CATCHMENT), |one| (one.middle, one.radius));
        let points = (0..32).filter_map(|step| {
            let angle = step as f64 / 32.0 * std::f64::consts::TAU;
            self.screen([
                middle[0] + radius * angle.cos(),
                middle[1] + radius * angle.sin(),
            ])
        });
        points.collect()
    }

    /// The Station tool places stations of this size from now on.
    pub fn place_stations_of(&mut self, size: StationSize) {
        self.place_stations();
        self.core.set_station_size(size);
    }

    /// Makes a station of the player's larger, at the full price of the new size.
    pub fn enlarge(&mut self, station: usize, size: StationSize) -> Result<(), ActionError> {
        self.flush()?;
        self.apply(SessionOrder::EnlargeStation { station, size })?;
        self.core.adopt_session(&self.session);
        Ok(())
    }

    /// The sizes a station can be made that the company can pay for.
    fn larger(&self, station: usize) -> Vec<Larger> {
        let sizes = StationSize::ALL.into_iter();
        let open = sizes.filter(|size| self.session.check_enlarge(station, *size).is_ok());
        open.map(|size| Larger {
            station,
            size,
            label: match self.session.station_price(size) {
                Some(price) => format!("Make {} {}", size.name(), money(price)),
                None => format!("Make {}", size.name()),
            },
        })
        .collect()
    }

    /// The Station tool's preview where the pointer is (#312): the picked
    /// site, the heading, the footprint, the track, the towns
    /// it would serve and the refusal the session would give. `None` in
    /// another tool, with the pointer over no world, and where it has just built
    /// a station: that one would only be in the way of another.
    pub fn station_preview(&self) -> Option<StationPreview> {
        let other = self.siting().is_some() || self.placing().is_some();
        if self.core.tool() != Tool::Station || other || self.on_built() {
            return None;
        }
        let site = (self.core).station_fit(self.pointer?, &self.session.track_world());
        let (at, heading) = (site.at, site.heading);
        let refusal = match site.on_track {
            Some((spot, flipped)) => self
                .session
                .check_station_on_track(spot.path, spot.at, flipped)
                .err(),
            None => self.session.check_trackside_station(at, heading).err(),
        };
        let size = self.core.station_size();
        let refusal = refusal.or_else(|| self.session.check_station_price(size).err());
        Some(StationPreview {
            at,
            heading,
            polygon: station_polygon(at, heading),
            track: station_track(at, heading),
            stands_at: site.on_track.map(|(spot, _)| spot.at),
            serves: self.serves(at),
            reach: self.session.station_reach(at, size),
            refusal,
        })
    }

    /// The Track tool's preview where the pointer is (#312): the point a
    /// click would take and what the draft's end would be there, the
    /// refusal a draft ending at the pointer would get now, and the
    /// draft's steepest grade up to the pointer. `None` in another tool,
    /// or with the pointer over no world.
    pub fn track_preview(&self) -> Option<TrackPreview> {
        if self.core.tool() != Tool::Track || self.taking_down() {
            return None;
        }
        if self.taking.second.is_some() {
            return None;
        }
        let pointer = self.pointer?;
        let world = self.world_to_lay();
        let per_px = self.core.view().world_per_px();
        let (at, end) = self.core.track().reach(pointer, &world, per_px);
        Some(TrackPreview {
            at,
            end,
            refusal: self.core.track().preview(pointer, &world, per_px),
            grade: self.draft_grade(),
        })
    }

    /// The points a track can join where the session offers them: the
    /// free ends of track, the stations' own among it, the connection points of older
    /// stations with no track, and the ends of the saved chain.
    pub fn join_points(&self) -> Vec<WorldPoint> {
        self.session
            .track_world()
            .targets()
            .into_iter()
            .filter(|target| {
                matches!(
                    target.kind,
                    TargetKind::StationPoint { .. } | TargetKind::ChainEnd { .. }
                )
            })
            .map(|target| target.at)
            .chain(self.session.network().all_free_ends())
            .collect()
    }

    /// The frame pixel over a world point on the ground, in the current
    /// view: `None` where the 3D view's ray leaves the map.
    fn screen(&self, at: WorldPoint) -> Option<(f64, f64)> {
        match self.projection {
            Projection::Planar => {
                let (x, y) = crate::world_to_screen(self.core.view(), self.width, self.height, at);
                Some((f64::from(x), f64::from(y)))
            }
            Projection::ThreeD => {
                let height = raster3d::ground_at(self.terrain.as_ref()?, at[0], at[1])?;
                let [x, z] = scene::fixed_point(at);
                let height = (height * scene::HEIGHT_FIXED_PER_UNIT as f64).round() as i64;
                let camera = self.camera().ok()?;
                camera.nearness([x, height, z])?;
                Some(camera.pixel([x, height, z]))
            }
        }
    }

    /// The banks of a river about the pointer, for one who builds. The card draws a stream as
    /// narrow as the original's, and the rules keep out of the whole band that the map marks:
    /// without a line nobody sees why grass is water.
    fn draw_banks(&self, frame: &mut Frame) {
        /// So many cells from the pointer the line has faded away.
        const ABOUT: i64 = 9;
        let builds = matches!(self.core.tool(), Tool::Track | Tool::Station);
        let Some(pointer) = self.pointer.filter(|_| builds && self.in_perspective()) else {
            return;
        };
        let world = self.session.track_world();
        let cell = engine::track::TERRAIN_CELL_UNITS;
        let near = pointer.map(|at| (at / cell).floor() as i64);
        let river = |[x, z]: [i64; 2]| {
            let at = [x, z].map(|at| (at as f64 + 0.5) * cell);
            world.is_water(at) && !world.is_open_water(at)
        };
        for dx in -ABOUT..=ABOUT {
            for dz in -ABOUT..=ABOUT {
                let [x, z] = [near[0] + dx, near[1] + dz];
                let wet = river([x, z]);
                // The edge to the cell on the one side and to that on the other.
                for (other, to) in [([x + 1, z], [x + 1, z + 1]), ([x, z + 1], [x + 1, z + 1])] {
                    if river(other) == wet {
                        continue;
                    }
                    let ends = [other, to].map(|at| self.screen(at.map(|at| at as f64 * cell)));
                    let [Some(from), Some(to)] = ends else {
                        continue;
                    };
                    let away = dx.abs().max(dz.abs()) as f64 / ABOUT as f64;
                    let share = (230.0 * (1.0 - away)) as u32;
                    overlay::faint(frame, from, to, overlay::BANK, share);
                }
            }
        }
    }

    /// How large a thing on the ground at a place is drawn beside one in the middle
    /// ([`raster3d::Camera3::nearness`]).
    fn nearness(&self, at: WorldPoint) -> Option<f64> {
        let height = raster3d::ground_at(self.terrain.as_ref()?, at[0], at[1])?;
        let [x, z] = scene::fixed_point(at);
        let height = (height * scene::HEIGHT_FIXED_PER_UNIT as f64).round() as i64;
        self.camera().ok()?.nearness([x, height, z])
    }

    /// Where a mark over a place goes. In perspective those of the far
    /// country, which would stand one over the other, have none.
    fn sign_at(&self, at: WorldPoint) -> Option<(f64, f64)> {
        if self.in_perspective() && self.nearness(at)? < LEAST_NEARNESS {
            return None;
        }
        self.screen(at)
    }

    /// Draws the tools' previews over the world's frame: the Station
    /// tool's catchment, footprint, track and the towns it
    /// would serve; the Track tool's join points and the point a click
    /// would snap to.
    fn draw_previews(&self, frame: &mut Frame) {
        self.draw_planned(frame);
        self.draw_banks(frame);
        self.draw_in_the_way(frame);
        self.draw_industry(frame);
        self.draw_service(frame);
        self.draw_taking(frame);
        let inspected = self
            .inspected
            .filter(|_| self.core.tool() == Tool::Select)
            .and_then(|id| {
                self.session
                    .built_stations()
                    .iter()
                    .find(|station| station.id == id)
            });
        if let Some(station) = inspected {
            let size = StationSize::ALL[station.size];
            let ring = self.ring(station.at, self.session.station_reach(station.at, size));
            overlay::outline(frame, &ring, overlay::JOIN);
            let corners: Vec<(f64, f64)> = station_polygon(station.at, station.heading)
                .iter()
                .filter_map(|at| self.screen(*at))
                .collect();
            overlay::outline(frame, &corners, overlay::JOIN);
        }
        if let Some(preview) = self.station_preview() {
            let colour = if preview.refusal.is_some() {
                overlay::REFUSED
            } else {
                overlay::OK
            };
            let ring = self.ring(preview.at, preview.reach);
            overlay::outline(frame, &ring, colour);
            let corners: Vec<(f64, f64)> = preview
                .polygon
                .iter()
                .filter_map(|at| self.screen(*at))
                .collect();
            overlay::outline(frame, &corners, colour);
            // The track the station brings along, marked where it can be
            // joined.
            let [behind, _, ahead] = preview.track;
            let ends = match preview.stands_at {
                Some(at) => [self.screen(at), None],
                None => [behind, ahead].map(|end| self.screen(end)),
            };
            if let [Some(from), Some(to)] = ends {
                overlay::outline(frame, &[from, to], colour);
            }
            for at in ends.into_iter().flatten() {
                overlay::mark(frame, at, colour);
            }
            for name in &preview.serves {
                let served = self
                    .session
                    .places()
                    .iter()
                    .find(|place| &place.name == name)
                    .and_then(|place| self.screen(place.at));
                if let Some(at) = served {
                    overlay::ring(frame, at, colour);
                }
            }
        }
        if let Some(preview) = self.track_preview() {
            for point in self.join_points() {
                if let Some(at) = self.screen(point) {
                    overlay::mark(frame, at, overlay::JOIN);
                }
            }
            if let Some(at) = self.screen(preview.at) {
                overlay::mark(frame, at, overlay::SNAP);
            }
        }
    }

    /// The Train tool's Clear button (#313): drops the stops chosen so
    /// far and keeps the picked train. It is a local draft: nothing is
    /// ordered.
    pub fn clear_stops(&mut self) {
        self.core.clear_stops();
    }

    /// The id of the train the window is on, when the company has one: `None`
    /// at a map start until a train is bought.
    pub fn player_train(&self) -> Option<usize> {
        self.train().map(|train| train.id)
    }

    /// What the Train tool and the trains' pane are about: the next purchase where
    /// the tool buys, else the train the window is on.
    fn shown_train(&self) -> Consist {
        if self.core.tool() == Tool::Train && self.buying() {
            self.next_train()
        } else {
            self.consist()
        }
    }

    /// Whether the train window buys: a game with several trains always takes
    /// another, one with one only the first.
    fn buying(&self) -> bool {
        self.core.train().picked().is_none()
            && (self.several_trains() || self.player_train().is_none())
    }

    /// The Train tool's Pick button (#313): picks the player's train, so
    /// that a new schedule can be chosen for it. `false`, and nothing
    /// changes, when the session has no train or one is already picked.
    pub fn pick_player_train(&mut self) -> bool {
        let Some(train) = self.train_to_pick() else {
            return false;
        };
        self.core.pick_train(train);
        true
    }

    /// The first of the player's trains that has no stops.
    fn idle_train(&self) -> Option<usize> {
        let trains = self.session.trains();
        trains
            .iter()
            .find(|train| train.route.is_none())
            .map(|train| train.id)
    }

    /// Where only what is hauled counts: a train that nobody has told how many cars to take,
    /// which takes as many as it was given and could take twice as many.
    fn short_train(&self) -> Option<String> {
        use engine::carriage::MOST_CARS;
        let trains = self.session.trains();
        let short = trains.iter().find(|train| {
            let told = |stop: &engine::schedule::Stop| {
                let most = train.choices.map(|choices| &choices.most);
                most.is_some_and(|most| (0..=1).any(|own| most.at(stop.station.slot, own) != own))
            };
            let stops = train.route.map_or(&[][..], |(_, schedule)| &schedule.stops);
            train.consist.cars.len() < MOST_CARS && !stops.is_empty() && !stops.iter().any(told)
        })?;
        let (name, cars) = (self.train_called(short.id), short.consist.cars.len());
        Some(format!(
            "Next: let {name} take {MOST_CARS} cars, not {cars} (its Cargo button)."
        ))
    }

    /// Whether the map's goods lie there from the first day and none are made or paid for.
    fn goods_lie_once(&self) -> bool {
        let freight = self.session.freight();
        freight.is_some_and(|freight| freight.is_made_once())
    }

    /// Picks a train that was bought and has no stops yet, for the Train tool, or the only one
    /// of a map on which none can be bought.
    /// `false`, and nothing changes, when there is none.
    pub fn pick_idle_train(&mut self) -> bool {
        // Where none can be bought, the only one there is.
        let barred = self.session.build_bars().trains && self.session.trains().len() == 1;
        let only = || self.player_train().filter(|_| barred);
        let Some(id) = self.idle_train().or_else(only) else {
            return false;
        };
        self.chosen = Some(id);
        self.pick_player_train()
    }

    /// The train the Train tool's Pick button offers (#313): the
    /// player's train while the tool holds no draft, else `None`.
    pub fn train_to_pick(&self) -> Option<usize> {
        self.player_train()
            .filter(|_| self.core.train().picked().is_none())
    }

    /// The label of a station of the session: a built station's, a saved
    /// one's, else its number.
    fn station_label(&self, station: usize) -> String {
        self.session
            .any_station(station)
            .map(|built| self.session.called(&built.label).to_string())
            .or_else(|| {
                self.session
                    .station_attachments()
                    .iter()
                    .find(|attachment| attachment.slot == station)
                    .map(|attachment| attachment.label.clone())
            })
            .unwrap_or_else(|| format!("Station {station}"))
    }

    /// The Train tool's station chooser (#313): the stations offered as
    /// the next stop, each with the short label its button shows.
    pub fn offers(&self) -> Vec<(usize, String)> {
        self.offered_stops()
            .into_iter()
            .map(|station| (station, short_label(&self.station_label(station))))
            .collect()
    }

    /// Where the player's train is, for the roster's Focus button
    /// (#313): the head of the train the scene draws. `None` while no
    /// train is drawn: with no route, and for the tick between two trips.
    pub fn train_at(&self) -> Option<WorldPoint> {
        self.place_of_train(self.player_train()?)
    }

    /// The same of any train of the player's.
    pub(crate) fn place_of_train(&self, id: usize) -> Option<WorldPoint> {
        let mut ends = self.train_ends().into_iter();
        ends.find(|(own, _)| *own == id).map(|(_, [head, _])| head)
    }

    /// The roster's Focus button: moves the view's centre to the player's
    /// train, near enough to watch its wheels: at the closest zoom, unless the player is
    /// close already. `false`, and nothing changes, when there is no train to follow.
    pub fn focus_train(&mut self) -> bool {
        let Some(at) = self.train_at() else {
            return false;
        };
        if self.core.view().zoom_level() < ZoomLevel::Detail {
            self.look_closely(at, ZoomLevel::Street);
        } else {
            self.look_at_ground(at);
        }
        true
    }

    /// The roster row (#313): the player's train and the stop it is at or
    /// going to. `None` while it has no route.
    pub fn roster(&self) -> Option<String> {
        let train = self.train().filter(|train| train.route.is_some())?;
        let name = self.train_called(train.id);
        Some(format!("{name}: {}", train_state(&self.session, &train)))
    }

    /// The last order the session applied, in the panel's words (#313).
    fn last_order(&self) -> String {
        let orders = self.session.orders();
        let Some(last) = orders.last() else {
            return "Last: nothing yet".to_string();
        };
        let text = match &last.order {
            SessionOrder::BuildStation { .. }
            | SessionOrder::BuildTracksideStation { .. }
            | SessionOrder::BuildStationOnTrack { .. } => "built a station".to_string(),
            SessionOrder::BuildTrackPath(_) | SessionOrder::LayTrack { .. } => {
                "laid track".to_string()
            }
            SessionOrder::DoubleTrack { .. } => "laid a second track".to_string(),
            SessionOrder::Electrify { .. } => "hung a wire over track".to_string(),
            SessionOrder::BuyTrain { .. } => {
                format!("bought train {}", self.session.player_train_id())
            }
            SessionOrder::AssignSchedule { train, stops, .. } => {
                format!("dispatched train {train} ({} stops)", stops.len())
            }
            SessionOrder::RetireTrain { train } => format!("retired train {train}"),
            SessionOrder::ReplaceLocomotive { train, .. } => {
                format!("gave train {train} another locomotive")
            }
            SessionOrder::SetPriority { train, priority } => match priority {
                Priority::Stopped => format!("stopped train {train}"),
                _ => format!("gave train {train} a {} priority", priority.word()),
            },
            SessionOrder::SetSandbox(_) => "changed the sandbox".to_string(),
            SessionOrder::FoundCompany { .. } => "founded your company".to_string(),
            SessionOrder::HeadFor { train, .. } => format!("sent train {train} to another stop"),
            SessionOrder::NameTrain { train, .. } => format!("named train {train}"),
            SessionOrder::NameStation { .. } => "named a station".to_string(),
            SessionOrder::TakeDownTrack { .. } => "took down track".to_string(),
            SessionOrder::TakeDownStation { .. } => "took down a station".to_string(),
            SessionOrder::EnlargeStation { size, .. } => {
                format!("made a station {}", size.name())
            }
            SessionOrder::TakeDownService { .. } | SessionOrder::TakeDownBuilding { .. } => {
                "took down a building".to_string()
            }
            SessionOrder::BuildService { serves, .. } => match serves {
                Serves::Tower => "built a service tower".to_string(),
                Serves::Shed => "built a maintenance shed".to_string(),
            },
            SessionOrder::ChooseCargo { train, .. } => format!("chose train {train}'s cargo"),
            SessionOrder::WaitForCars { train, .. } => {
                format!("set how many cars train {train} waits for")
            }
            SessionOrder::TakeCars { train, .. } => {
                format!("set how many cars train {train} takes")
            }
            SessionOrder::AddCars { train, .. } => {
                format!("set the caboose and the dining car of train {train}")
            }
            SessionOrder::BuyAccess { .. } => "bought rights".to_string(),
            SessionOrder::BuyIndustry { .. } => "bought an industry".to_string(),
            SessionOrder::BuildIndustry { .. } => "built an industry".to_string(),
            SessionOrder::SellIndustry { .. } => "sold an industry".to_string(),
            SessionOrder::UpgradeIndustry { .. } => "upgraded an industry".to_string(),
            SessionOrder::AnswerChoice { .. } => "answered a question".to_string(),
            SessionOrder::Deal(deal) => lower(bank::done(*deal)),
            SessionOrder::RemoveLastBuild => "undid the last build".to_string(),
            SessionOrder::SetHorizon { .. } => "set the horizon".to_string(),
        };
        format!("Last: {text}")
    }

    /// What the selected tool's panel shows (#312, #313): its lines, what
    /// it would refuse, what to do about it and a cost when the engine
    /// computes one. The window hands it to the chrome, which lays the
    /// panel out for its text.
    pub fn tool_panel(&self) -> Activity {
        self.activity()
    }

    /// What the selected tool's panel shows (#312): its lines, what it
    /// would refuse and what to do about it. The cost is a line only when
    /// the engine computes a cost; it computes none for stations or track
    /// yet.
    fn activity(&self) -> Activity {
        match self.core.tool() {
            Tool::Select => Activity {
                note: self.note_at_pointer(),
                ..Activity::default()
            },
            Tool::Train => {
                let consist = self.shown_train();
                let mut lines = vec![format!(
                    "{} with {} cars",
                    self.engine_title(&consist.locomotive),
                    consist.cars.len()
                )];
                let picked = self.core.train().picked();
                let owned = self.player_train();
                lines.push(match (picked, owned) {
                    (Some(train), _) => format!("Train {train} is yours"),
                    (None, _) if self.buying() && owned.is_some() => {
                        "Another train beside yours".to_string()
                    }
                    (None, Some(train)) => format!("Train {train} is yours"),
                    (None, None) => "You have no train".to_string(),
                });
                let stops: Vec<String> = self
                    .core
                    .train()
                    .stops()
                    .iter()
                    .map(|station| short_label(&self.station_label(*station)))
                    .collect();
                lines.push(if stops.is_empty() {
                    "New stops: none".to_string()
                } else {
                    format!("New stops: {}", stops.join(" > "))
                });
                // What a dispatch would do now, by the session's own check.
                let mut next = None;
                match picked {
                    Some(train) => {
                        let tool = self.core.train();
                        match self
                            .session
                            .check_schedule(train, tool.stops(), tool.dwell_ticks())
                        {
                            Ok(()) => lines.push("Ready to dispatch".to_string()),
                            Err(refusal) => {
                                let (reason, remedy) = words::dispatch(&refusal);
                                lines.push(format!("Not ready: {}", lower(&reason)));
                                next = Some(remedy);
                            }
                        }
                    }
                    None => match owned.filter(|_| !self.buying()) {
                        Some(train) => lines.push(format!("Pick gives train {train} new stops")),
                        None => lines.push("Buy keeps the train, routed or not".to_string()),
                    },
                }
                lines.push(self.last_order());
                if let Some(row) = self.roster() {
                    lines.push(row);
                }
                Activity {
                    lines,
                    notice: None,
                    next,
                    cost: match (self.buying(), self.session.prices()) {
                        (true, Some(_)) if self.session.market().is_some() => {
                            let offers = self.session.on_sale().unwrap_or_default();
                            let mut offers = offers.into_iter();
                            offers
                                .find(|offer| offer.name == consist.locomotive)
                                .map(|offer| money(offer.price))
                        }
                        (true, Some(prices)) => prices
                            .locomotive(&consist.locomotive)
                            .map(|engine| money(engine.price)),
                        _ => None,
                    },
                    hint: None,
                    note: Vec::new(),
                }
            }
            Tool::Station if self.siting().is_some() => self.siting_panel().unwrap_or_default(),
            Tool::Station if self.placing().is_some() => self.service_panel().unwrap_or_default(),
            Tool::Station => {
                // The dial shows how it is turned.
                let mut lines = vec![match self.core.station_size() {
                    StationSize::Small => "Small station".to_string(),
                    StationSize::Medium => "Medium station".to_string(),
                    StationSize::Large => "Large station".to_string(),
                }];
                let mut note = Vec::new();
                let (notice, next) = match self.station_preview() {
                    Some(preview) => {
                        note = self.who_it_serves(&preview);
                        if preview.stands_at.is_some() {
                            lines[0].push_str(" on your track");
                        }
                        lines.push(if preview.serves.is_empty() {
                            "Serves no town".to_string()
                        } else {
                            format!("Serves {}", preview.serves.join(", "))
                        });
                        lines.extend(preview.reach.as_ref().map(in_reach));
                        let (notice, next) = spoken(preview.refusal.as_ref().map(words::station));
                        let remedy = match self.core.is_flexible() {
                            true => "Choose a site beside it",
                            false => "Move or turn yours, click Flexible",
                        };
                        match self.way_words(remedy) {
                            Some((what, remedy)) => (Some(what), Some(remedy)),
                            None => (notice, next),
                        }
                    }
                    None if self.on_built() => {
                        lines.push("The station is built".to_string());
                        (None, None)
                    }
                    None => {
                        lines.push("Point at the map".to_string());
                        (None, None)
                    }
                };
                Activity {
                    lines,
                    notice,
                    next,
                    cost: (self.session.station_price(self.core.station_size())).map(money),
                    hint: None,
                    note,
                }
            }
            Tool::Track if self.taking_down() => self.taking_panel(),
            Tool::Track => {
                let mut lines = vec![match self.core.track().draft() {
                    Some(_) if self.laying() => "Let go to lay it, Esc to give up".to_string(),
                    Some(draft) => match draft.points.len() {
                        1 => "1 point drafted".to_string(),
                        count => format!("{count} points drafted"),
                    },
                    None if self.join_points().is_empty() => {
                        "Drag on the map to lay your first track".to_string()
                    }
                    None => "Drag from your track or a station".to_string(),
                }];
                if self.doubling() && self.core.track().draft().is_none() {
                    let gets = match self.laid_as.double {
                        true => "a second track",
                        false => "a wire",
                    };
                    lines.push(format!("Click a line of yours to give it {gets}"));
                }
                if self.session.bars_now().apart {
                    lines.extend(crate::words::bars(self.session.build_bars()));
                }
                if let Some(left) = self.session.track_left() {
                    lines.push(format!("This map lets you lay {left} more pieces of track"));
                }
                let (notice, next) = match self.track_preview() {
                    // What the Route button just said, until something else
                    // is done: its own help hides the message bar.
                    _ if self.route_notice.is_some() => {
                        lines.clear();
                        lines.extend(self.route_notice.clone());
                        (None, None)
                    }
                    Some(preview) => {
                        lines.push(format!(
                            "Pointer on {}",
                            end_name(preview.end, self.session.network())
                        ));
                        if let Some(name) = self.joined_at_pointer() {
                            lines.pop();
                            lines.push(format!(
                                "Into the track of the {name}: you may. It gets a part of what \
                                 each trip over it brings."
                            ));
                        }
                        if let Some((percent, _)) = preview.grade {
                            lines.push(format!("Grade {percent:.1}%, {}", steepness(percent)));
                        }
                        if let Some(bridges) = self.draft_bridges() {
                            lines.push(format!("Takes: {bridges}"));
                        }
                        lines.extend(self.draft_pull());
                        lines.extend(self.why_the_shore());
                        let refused = preview.refusal.as_ref().map(words::track);
                        spoken(self.way_words("Go round it").or(refused))
                    }
                    None => {
                        // A drag along track says beside the pointer what it does.
                        if self.taking.second.is_none() {
                            lines.push("Pointer off the map".to_string());
                        }
                        (None, None)
                    }
                };
                Activity {
                    lines,
                    notice,
                    next,
                    cost: self.draft_cost(),
                    hint: self.draft_hint(),
                    note: Vec::new(),
                }
            }
        }
    }

    /// Reads the outline of the ground in view again when the view has changed.
    /// Its 64 rays are slow next to a frame, so that of a view that follows a
    /// train moves along with it, and is only read again after some way.
    fn read_outline(&mut self) {
        let view = *self.core.view();
        if self.outline_key == Some((view, self.projection, self.lean)) {
            return;
        }
        if let Some((read, projection, _)) =
            self.outline_key.filter(|_| self.following || self.watched)
        {
            let turned = |view: ViewState| (view.zoom_level(), view.yaw(), view.pitch());
            let by = [0, 1].map(|axis| view.centre()[axis] - read.centre()[axis]);
            let near = by[0].hypot(by[1]) < OUTLINE_KEPT_FOR;
            if near && projection == self.projection && turned(read) == turned(view) {
                let from = &self.outline_read;
                self.outline = from
                    .iter()
                    .map(|at| [at[0] + by[0], at[1] + by[1]])
                    .collect();
                return;
            }
        }
        self.outline_read = self.view_outline();
        self.outline = self.outline_read.clone();
        self.outline_key = Some((view, self.projection, self.lean));
    }

    /// What the window's controls show about the session (#310, #311):
    /// the selected tool, the view, the date (or the tick and month of a
    /// session with no calendar), the scenario's name, the objective, the
    /// outcome, the message and the outline of the ground the viewport
    /// shows. `paused` is the window's clock.
    pub fn chrome_state(&mut self, paused: bool) -> ChromeState {
        self.read_outline();
        let session = &self.session;
        let goal = self.goal();
        let mut guide = self.guide();
        // Everything stands ready and nothing moves: a new player looks for a fault.
        let pending = session.outcome() == engine::session::Outcome::Pending;
        if paused
            && guide.running
            && pending
            && session.player().trips == 0
            && self.idle_train().is_none()
        {
            guide.next = "Next: start the clock (the yellow lamp).".to_string();
        }
        guide.town = self.town_named_in(&guide.next);
        ChromeState {
            tool: self.core.tool(),
            projection: self.projection,
            paused,
            date: Some(match session.date() {
                Some(date) => date.to_string(),
                None => format!("tick {} month {}", session.tick(), session.month()),
            }),
            // A sandbox has no use for money, and a save's is not decoded. The original shows
            // the time of day in its place.
            cash: Some(match (session.prices(), session.scenario_start()) {
                (None, Some(_)) if session.sandbox().is_some() => self.time_of_day(),
                (None, Some(_)) => "Sandbox".to_string(),
                // Who has no company has their own money left.
                _ if session.without_a_company().is_some() => {
                    money(session.purse().map_or(0.0, |purse| purse.cash as f64))
                }
                _ => money(session.player().cash),
            }),
            costs: session.prices().is_some(),
            speed: Speed::Normal,
            guide,
            scenario: goal.as_ref().map(|_| session.world().map_name.clone()),
            objective: goal.as_ref().map(|goal| goal.objective.clone()),
            medals: goal.as_ref().map_or(Vec::new(), |goal| goal.medals.clone()),
            unjudged: goal.as_ref().and_then(|goal| goal.unjudged.clone()),
            bars: crate::words::bars(session.build_bars()),
            sows: session.seeded().is_some(),
            lost: goal.as_ref().filter(|_| pending).and_then(|goal| goal.lost),
            losses: goal
                .as_ref()
                .filter(|_| pending)
                .map_or(Vec::new(), |goal| {
                    ways_to_lose(goal, session.goes_on_without_a_company())
                }),
            steps: goal.as_ref().map_or(Vec::new(), |goal| goal.steps.clone()),
            outcome: goal.as_ref().map(|_| session.outcome().describe()),
            outcome_title: goal.as_ref().and_then(|_| match session.outcome() {
                engine::session::Outcome::Pending => None,
                engine::session::Outcome::Medal { medal, .. } => {
                    Some(capital(&format!("{} medal", medal.name())))
                }
                engine::session::Outcome::Lost { .. } => Some("The scenario is lost".to_string()),
            }),
            files: self.sink.as_ref().map(|sink| Files {
                kept_in: sink.kept_in(),
                profile: sink.profile(),
                community: session.community(),
                status: self.kept.label(),
                ok: self.kept.ok(),
            }),
            message: self.notice(),
            territory: self.territory_under(),
            cargo_here: self.cargo_here().or_else(|| self.overlooked_here()),
            footprint: self.outline.clone(),
            places: session.places().iter().map(|place| place.at).collect(),
            stations: session
                .built_stations()
                .iter()
                .map(|station| station.at)
                .collect(),
            trains: self.train_marks(false),
            rivals: self.train_marks(true),
            works: self.works_marks(),
            holdings: self.holdings(),
            needle: self.needle(),
            activity: self.activity(),
        }
    }

    /// One line for the window's title: the clock, the tool and the message.
    pub fn status(&self) -> String {
        let session = &self.session;
        // The 2D view's line is as milestone 9 wrote it; the 3D view names
        // itself and the camera's turn.
        let view = match self.projection {
            Projection::Planar => String::new(),
            Projection::ThreeD => format!(
                "3D view (yaw {} deg, pitch {} deg) | ",
                self.yaw_degrees().round(),
                self.pitch_degrees().round()
            ),
        };
        let mut text = format!(
            "{view}tick {} month {}{} | {:?} tool | {} order(s)",
            session.tick(),
            session.month(),
            if session.finished() {
                " (finished)"
            } else {
                ""
            },
            self.core.tool(),
            session.orders().len()
        );
        if let Some(date) = session.date() {
            text = format!("{date} | {text}");
        }
        if let Some(goal) = session.scenario_rules().and_then(|_| self.goal()) {
            // What Route last said comes first, as in an older game.
            if let (Tool::Track, Some(notice)) = (self.core.tool(), &self.route_notice) {
                text = format!("{notice} | {text}");
            }
            text.push_str(&format!(
                " | objective: {} | outcome: {}",
                goal.objective,
                session.outcome().describe()
            ));
        }
        if let Some(objective) = session.objective() {
            if self.core.tool() == Tool::Track {
                let hint = self
                    .route_notice
                    .as_deref()
                    .unwrap_or("L lays the objective route");
                text = format!("{hint} | {text}");
            }
            text.push_str(&format!(
                " | objective: {} | outcome: {}",
                objective.describe(),
                session.outcome().describe()
            ));
        }
        if self.core.tool() == Tool::Station {
            text.push_str(&format!(
                " | station heading {} deg",
                f64::from(self.core.station_step()) * client_core::STATION_HEADING_STEP_DEGREES
            ));
        }
        if let Some(message) = self.message().filter(|_| self.route_notice.is_none()) {
            text.push_str(" | ");
            text.push_str(&message);
        }
        if let Some((percent, band)) = self.draft_grade() {
            text.push_str(&format!(" | draft grade {percent:.1}% ({band:?})"));
        }
        text
    }

    /// The scene of the session as it is now, with the Track tool's draft
    /// drawn as a path in the player's style: its points, and a rubber band
    /// to the pointer (declared, as the paths are).
    pub fn scene(&self) -> Scene {
        let mut input = self.still_input();
        input.models = self.placed(&input);
        let trains = self.trains_input(&input.player_track);
        (input.trains, input.aside) = (trains.trains, trains.aside);
        input.models.extend(trains.models);
        self.built(&input)
    }

    /// The scene of an input over the session's terrain, which never changes and
    /// is not made anew for each picture.
    fn built(&self, input: &SceneInput) -> Scene {
        // The colours of the land belong to a terrain, which the input does not have.
        let cells = self.terrain.as_ref().map_or(0, |one| one.heights.len());
        let whole = cells > 0 && cells == input.tints.len();
        Scene {
            terrain: self.terrain.clone(),
            tints: if whole {
                input.tints.clone()
            } else {
                Vec::new()
            },
            ..scene::build(input)
        }
    }

    /// All that stands still in the world, the track a watcher is not shown yet
    /// among it, but for one that is only being drawn.
    fn whole_input(&self) -> SceneInput {
        let mut input = standing_input(&self.session, &self.saved);
        input.tints = self.cargo_tints();
        let industries = self.industry_footprints().into_iter();
        let industries = industries.chain(self.house_footprints());
        input
            .footprints
            .extend(industries.map(|(footprint, _)| footprint));
        input
    }

    /// All that stands still in the scene.
    fn still_input(&self) -> SceneInput {
        let mut input = self.whole_input();
        if !self.unlaid.is_empty() {
            let lines = std::mem::take(&mut input.player_track).into_iter();
            let laid = lines.flat_map(|line| without(line, &self.unlaid));
            input.player_track = laid.collect();
        }
        if let Some(points) = self.drawn_draft() {
            if points.len() >= 2 {
                input.draft_track.push(draft_input(
                    self.session.network().paths().len(),
                    points,
                    &self.world_to_lay(),
                ));
            }
        }
        input
    }

    /// The trains where they are now between two ticks, over the `track`.
    fn trains_input(&self, track: &[PlayerPathInput]) -> SceneInput {
        SceneInput {
            player_track: track.to_vec(),
            ..self.trains_on(track, None)
        }
    }

    /// The same without the track, which is only read; of trains that would show, where a
    /// sight is given.
    fn trains_on(&self, track: &[PlayerPathInput], sight: Option<&world::Sight>) -> SceneInput {
        let mut drawn = self.drawn_trains();
        if let Some(sight) = sight {
            // Where a train is was found for its name already.
            let near: std::collections::HashSet<usize> = (self.train_ends().into_iter())
                .filter(|(_, [head, _])| sight.shows(*head, 0.0, TRAIN_SIZE))
                .map(|(id, _)| id)
                .collect();
            drawn.retain(|one| near.contains(&one.id));
        }
        let trains = drawn.iter().filter_map(|one| train_input(one, &self.saved));
        let aside = drawn.iter().filter(|one| one.aside).map(|one| one.id);
        let mut input = SceneInput {
            trains: trains.collect(),
            aside: aside.collect(),
            ..SceneInput::default()
        };
        if sight.is_some() {
            // Each vehicle looks for its place along the line: only that about the train.
            input.trains.iter_mut().for_each(world::cut_to_the_train);
        }
        // The trains the models cover in full take the original's own
        // lengths, coupled; then every model is placed.
        let covered = self.covered(&drawn);
        for train in &mut input.trains {
            if let Some((_, models)) = covered.iter().find(|(id, _)| *id == train.id) {
                train.lengths = models.iter().filter_map(|model| model.length()).collect();
            }
        }
        input.models = world::trains(&input.trains, track, &covered, self.terrain.as_ref());
        input
    }

    /// The world in the 3D view. What stands still is only drawn when the view
    /// or the railway changes, and the trains over it.
    fn world_frame(&self) -> Result<Frame, ViewError> {
        if self.card.draws() {
            if let Some(frame) = self.frame_on_card() {
                return Ok(frame);
            }
            // The card is let go of, and the picture is drawn without it.
        }
        let camera = self.camera().map_err(ViewError::Camera)?;
        let key = (
            *self.core.view(),
            (self.session.orders().len(), self.session.month()),
            self.session.changes_by_others(),
            self.drawn_draft(),
            self.unlaid.clone(),
            (self.cargo_turn(), self.hides_trees()),
        );
        let mut kept = self.behind.borrow_mut();
        if kept.as_ref().is_none_or(|behind| behind.key != key) {
            let mut input = self.still_input();
            self.leave_out_the_far(&mut input, camera);
            input.models = self.placed(&input);
            let scene = self.built(&input);
            // The map of a cargo has colours for its ground, and nothing in their way.
            let assets = self.assets.as_ref().filter(|_| self.cargo_map.is_none());
            let ground = assets.and_then(|all| all.ground.as_ref());
            let mut backdrop = raster3d::backdrop_on(&scene, &camera, ground);
            let grove = assets.and_then(|all| self.grove(all));
            if let (Some(grove), Some(terrain)) = (grove, &scene.terrain) {
                let cleared = world::Cleared::of(&input);
                let wet = |at| ground.is_some_and(|ground| ground.wet_at(at));
                backdrop.plant(&camera, terrain, grove, &|at| wet(at) || cleared.has(at));
                let seeded = grove.of(self.seeded_trees());
                if !seeded.is_empty() {
                    backdrop.plant(&camera, terrain, &seeded, &|at| cleared.has(at));
                }
            }
            self.draw_borders(&mut backdrop, &camera);
            *kept = Some(Behind {
                key,
                backdrop,
                track: input.player_track,
                scene,
            });
        }
        let behind = kept.as_ref().expect("just drawn");
        let trains = scene::build_trains(&self.trains_input(&behind.track));
        let terrain = behind.scene.terrain.as_ref();
        Ok(raster3d::render_over(
            &behind.backdrop,
            terrain,
            &trains,
            &camera,
        ))
    }

    /// Moves the view's content by so many pixels with the next poll, as a drag does.
    pub fn slide(&mut self, dx: f64, dy: f64) {
        self.slide = Some((dx, dy));
    }

    /// Lets trees be gone while track is laid, or stand always.
    pub fn set_trees_aside(&mut self, aside: bool) {
        self.trees_aside = aside;
    }

    /// Whether the trees are out of the way now: with the Track tool, where that is wanted.
    fn hides_trees(&self) -> bool {
        self.trees_aside && self.core.tool() == Tool::Track
    }

    /// The trees that are seen.
    fn grove<'a>(&self, assets: &'a Assets) -> Option<&'a raster3d::Grove> {
        assets.grove.as_ref().filter(|_| !self.hides_trees())
    }

    /// The trees that grew where trains sowed barren land.
    fn seeded_trees(&self) -> Vec<raster3d::Planted> {
        let known = self.assets.as_ref().zip(self.terrain.as_ref());
        let sown = known.zip(self.session.sown_cells());
        sown.map_or_else(Vec::new, |((all, terrain), sown)| all.seeded(sown, terrain))
    }

    /// Leaves the buildings out that are far beside the frame: a map has thousands.
    fn leave_out_the_far(&self, input: &mut SceneInput, camera: raster3d::Camera3) {
        // Higher than any building, and farther than one keeps a house of a town away.
        const REACH: f64 = 1500.0;
        let sight = world::Sight::new(camera, self.core.view().px_per_cell());
        let terrain = self.terrain.as_ref();
        input.footprints.retain(|one| {
            let [x, z] = one.centre;
            let base = terrain.and_then(|terrain| raster3d::ground_at(terrain, x, z));
            sight.may_show(one.centre, base.unwrap_or_default(), REACH)
        });
    }

    /// The fields of the farms that stand.
    fn fields(&self) -> Vec<world::Sown> {
        let fields = self.session.fields().into_iter();
        let field = fields.map(|(_, crop, field)| {
            let first = field.first.map(|cell| usize::try_from(cell).ok());
            let [Some(col), Some(row)] = first else {
                return None;
            };
            let first = [col, row];
            let rows = field.rows;
            Some(world::Sown { first, rows, crop })
        });
        field.flatten().collect()
    }

    /// When the game's spell of storms begins, in months of its round: by the size of its map
    /// and the year that it begins in, so that a game has it where it had it before.
    fn spell(&self) -> f64 {
        let year = self.session.scenario_start().map_or(0, |start| start.year);
        let sides = self.terrain().map_or([0, 0], |land| [land.cols, land.rows]);
        let odd = year as usize * 7 + sides[0] * 3 + sides[1] * 5;
        (odd % gpu3d::daylight::MONTHS) as f64
    }

    /// The grade of the weather now, 0 clear to 8 storms, in a game where it slows trains.
    fn grade(&self) -> Option<f64> {
        let strength = self.session.weather()?.strength();
        Some(f64::from(strength) / 255.0 * gpu3d::daylight::STORM)
    }

    /// The time of day that the light is of, in steps of ten minutes: `07:10`.
    fn time_of_day(&self) -> String {
        let hour = self.glow.hour(self.months_run().unwrap_or(0.0));
        let tens = (hour * 6.0).round() as u32 % (24 * 6);
        format!("{:02}:{}0", tens / 6, tens % 6)
    }

    /// Whether a scenario is played, or a sandbox on its map, which asks for nothing.
    fn plays_a_map(&self) -> bool {
        self.session.sandbox().is_some() || self.goal().is_some()
    }

    /// Changes the rules of a sandbox.
    pub fn set_sandbox(&mut self, chosen: engine::session::Sandbox) -> Result<(), ActionError> {
        self.flush()?;
        self.apply(SessionOrder::SetSandbox(chosen))
    }

    /// How many months the game has run, between two ticks too.
    fn months_run(&self) -> Option<f64> {
        let month = 28.0 * 1440.0;
        let began = f64::from(self.session.scenario_start()?.year) * 12.0 * month;
        let run = self.session.calendar_minute()? as f64 - began;
        let tick = month / f64::from(self.session.rules().ticks_per_month);
        Some((run - tick * (1.0 - self.between)).max(0.0) / month)
    }

    /// How far the light still has to glide: with another step there is another picture, in
    /// a window that is not in front too.
    pub fn light_behind(&self) -> i64 {
        let months = self.months_run().filter(|_| self.in_perspective());
        months.map_or(0, |months| self.glow.behind(months))
    }

    /// Holds the light at noon, or lets it go by from dawn to night and on; and has nights
    /// so many percent brighter. A grade of weather, 0 clear to 8 storms, may be held too.
    pub fn set_light(&mut self, hour: Option<u32>, brighter: u32, weather: Option<u32>) {
        let held = weather.map(f64::from);
        self.glow.set(hour, f64::from(brighter) / 100.0, held);
    }

    /// The world as the graphics card draws it; `None` where it does not.
    fn frame_on_card(&self) -> Option<Frame> {
        let camera = self.camera().ok()?;
        let near = Near::of(self.core.view(), &camera);
        let built = (
            self.session.orders().len(),
            self.session.month(),
            self.session.changes_by_others(),
        );
        let lays = self.core.tool() == Tool::Track;
        let laid = (
            self.drawn_draft(),
            self.unlaid.clone(),
            lays,
            self.overlook_turn(),
        );
        let terrain = self.terrain.as_ref();
        let country = || {
            let assets = self.assets.as_ref().zip(terrain);
            assets.map_or_else(Default::default, |(all, terrain)| all.country(terrain))
        };
        let things = |models: &[ModelInput], aside: &[usize]| {
            let of = |one: &ModelInput| match one.beside {
                scene::Beside::Train { id } => gpu3d::Thing {
                    tint: self.colour_of_train(id),
                    ..gpu3d::Thing::of(one, aside.contains(&id))
                },
                scene::Beside::Footprint { .. } => gpu3d::Thing {
                    tint: self.colour_of_place(one.at),
                    ..gpu3d::Thing::of(one, false)
                },
                _ => gpu3d::Thing::of(one, false),
            };
            models.iter().map(of).collect::<Vec<_>>()
        };
        let still = |sight| {
            let mut input = self.whole_input();
            let whole = input.clone();
            let [mut models, towns] = self.buildings(&input, Some(&sight));
            // An overview has no dwellings.
            match self.overlook_turn() {
                0 => models.extend(towns),
                _ => {
                    let dwelling =
                        |slot: usize| (engine::track::DRAWN_BASE..BUILT_WORKS_BASE).contains(&slot);
                    input.footprints.retain(|one| !dwelling(one.slot));
                }
            }
            let slots: std::collections::HashSet<usize> = (models.iter())
                .filter_map(|one| match one.beside {
                    scene::Beside::Footprint { slot } => Some(slot),
                    _ => None,
                })
                .collect();
            // What a model stands for has no box, and the track is laid apart.
            input.footprints.retain(|one| !slots.contains(&one.slot));
            (input.player_track, input.saved_track) = (Vec::new(), Vec::new());
            let known = self.assets.as_ref().map(|assets| &assets.buildings);
            let upgraded = |slot: usize| {
                let works = slot.checked_sub(BUILT_WORKS_BASE);
                let one = works.and_then(|works| self.session.industry(works));
                one.is_some_and(|one| one.upgraded)
            };
            let about = known.map(|known| world::About::of(&models, known, &upgraded));
            let mut about = about.unwrap_or_default();
            about.tint(&|at| self.colour_of_place(at));
            let mut things = things(&models, &input.aside);
            things.extend(about.things);
            on_card::Made {
                scene: self.built(&input),
                things,
                rest: on_card::Standing {
                    built: whole,
                    parts: about.parts,
                    smoke: about.smoke,
                    lamps: about.lamps,
                },
            }
        };
        let worn = || world::worn(&self.buildings(&self.whole_input(), None).concat());
        let track = |sight| {
            let mut input = self.still_input();
            input.models = self.bridges(&input, Some(&sight));
            let (masts, wires) = self.overhead(&sight);
            input.models.extend(masts);
            let scene = self.built(&input);
            let things = things(&input.models, &input.aside);
            // Trains ask only how high raised track is, a stretch at a time.
            let raised = input.player_track.into_iter().flat_map(|line| {
                let PlayerPathInput {
                    path,
                    raised,
                    double,
                    ..
                } = line;
                raised.into_iter().map(move |stretch| PlayerPathInput {
                    path,
                    points: Vec::new(),
                    grades: Vec::new(),
                    raised: vec![stretch],
                    double: double.clone(),
                })
            });
            on_card::Made {
                scene,
                things,
                rest: (raised.collect(), wires),
            }
        };
        let tints = || -> on_card::Tinted<'_> {
            if let Some(tints) = self.track_overlooked() {
                return tints;
            }
            let wired = self.wired_at();
            Box::new(move |part| Some(world::tint(part, &wired)))
        };
        let trains = |track: &[PlayerPathInput], sight| {
            let mut input = self.trains_on(track, Some(&sight));
            let models = std::mem::take(&mut input.models);
            let things = things(&models, &input.aside);
            let ids: std::collections::HashSet<usize> = (models.iter())
                .filter_map(|one| match one.beside {
                    scene::Beside::Train { id } => Some(id),
                    _ => None,
                })
                .collect();
            let mishaps = self.mishaps();
            let smoke = models.iter().filter_map(|one| {
                let scene::Beside::Train { id } = one.beside else {
                    return None;
                };
                if mishaps.contains_key(&id) {
                    // Nothing comes from its chimney.
                    return None;
                }
                let vehicle = self.assets.as_ref()?.vehicle_of(&one.model)?;
                let all = world::smoke_over(one, &vehicle.chimneys);
                Some(all.into_iter().map(move |smoke| (id, smoke)))
            });
            let mut smoke: on_card::TrainSmoke = smoke.flatten().collect();
            smoke.extend(self.smoke_of_mishaps(&models, &mishaps));
            smoke.extend(self.bursts(built));
            let lamps = models.iter().filter_map(|one| {
                let vehicle = self.assets.as_ref()?.vehicle_of(&one.model)?;
                Some(world::lamps_on(one, &vehicle.lamps))
            });
            let lamps = lamps.flatten().collect();
            // What models stand for has no boxes.
            input.trains.retain(|train| !ids.contains(&train.id));
            input.player_track = track.to_vec();
            on_card::Made {
                scene: scene::build_trains(&input),
                things,
                rest: (smoke, lamps),
            }
        };
        // The map of a cargo has colours for its ground, and nothing in their way.
        let crops = || {
            let known = self.assets.as_ref().zip(terrain);
            known.map_or_else(Vec::new, |(all, terrain)| {
                let fields = self.fields();
                fields
                    .iter()
                    .flat_map(|field| all.sown(field, terrain))
                    .chain(self.seeded_trees())
                    .collect()
            })
        };
        let plain = self.overlook_turn();
        let natural = self.assets.as_ref();
        let natural = natural.filter(|_| self.cargo_map.is_none() && plain == 0);
        let of = on_card::World {
            terrain,
            levelled: &self.levelled.corners,
            track_art: self.assets.as_ref().and_then(|all| all.track.as_ref()),
            country: &country,
            grove: natural.and_then(|all| self.grove(all)),
            crops: &crops,
            seconds: self.now_ms as f64 / 1000.0,
            blown: self.wind.seconds(),
            worked: self.shift.minutes(),
            light: self.months_run().map(|months| {
                let builds = matches!(self.core.tool(), Tool::Track | Tool::Station);
                self.glow.light(months, builds)
            }),
            colours: (&|| self.cargo_tints(), self.cargo_turn()),
            borders: &self.borders,
            still: &still,
            tints: (lays || plain != 0).then_some(&tints),
            plain,
            track: &track,
            worn: &worn,
            trains: &trains,
            served: &|| match plain {
                0 => self.towers_that_serve(built),
                _ => Vec::new(),
            },
            when: (self.session.tick(), self.between.to_bits()),
        };
        self.card.frame(&of, (built, laid), near, &camera)
    }

    /// How the name of a place is written in perspective, where a cell in the middle is so
    /// many pixels wide.
    fn name_style(&self, at: WorldPoint, detail: f64, goal: bool) -> Option<Style> {
        let near = self.nearness(at)?;
        // So wide is a cell there, and so far off is it.
        let focal = raster3d::FOCAL_HEIGHTS * f64::from(self.height);
        let away = focal * scene::CELL_UNITS as f64 / (detail * near);
        Style::at(near, away, goal)
    }

    /// Writes the map's names of its rivers, seas and mountains, where there is room beside
    /// those of its towns.
    fn draw_names_of_the_land(&self, frame: &mut Frame, taken: &mut Vec<[i64; 4]>) {
        let detail = f64::from(self.core.view().px_per_cell()) * self.lens;
        for label in self.assets.iter().flat_map(|all| &all.labels) {
            let at = label.at.map(f64::from);
            let style = self.name_style(at, detail, false);
            let (Some(style), Some((x, y))) = (style, self.screen(at)) else {
                continue;
            };
            let at = (x.round() as i64, y.round() as i64);
            let skin = self.skin.as_deref();
            let mark = crate::landmarks::Mark::of(frame, skin, &label.name, at, style);
            let Some(mark) = mark.map(|mark| mark.of_land()) else {
                continue;
            };
            if mark.has_room(taken) {
                mark.draw(frame);
                taken.extend(mark.rects());
            }
        }
    }

    /// Draws the borders on the ground, under everything that moves.
    fn draw_borders(&self, backdrop: &mut raster3d::Backdrop, camera: &raster3d::Camera3) {
        let Some(terrain) = self.terrain.as_ref() else {
            return;
        };
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        for [from, to] in &self.borders {
            // Hills lift a line on the screen, by no more than this.
            let [x, z] = scene::fixed_point(*from);
            let (sx, sy) = camera.pixel([x, 0, z]);
            if !(-w..2.0 * w).contains(&sx) || !(-h..3.0 * h).contains(&sy) {
                continue;
            }
            // In parts, so that each lies on the ground.
            const PARTS: usize = 3;
            let at = |part: usize| {
                let share = part as f64 / PARTS as f64;
                let at = [0, 1].map(|axis| from[axis] + (to[axis] - from[axis]) * share);
                let height = raster3d::ground_at(terrain, at[0], at[1])?;
                let [x, z] = scene::fixed_point(at);
                let height = (height * scene::HEIGHT_FIXED_PER_UNIT as f64).round() as i64;
                Some([x, height, z])
            };
            for part in 0..PARTS {
                if let (Some(a), Some(b)) = (at(part), at(part + 1)) {
                    let share = overlay::BORDER_SHARE;
                    backdrop.ground_line(camera, [a, b], overlay::BORDER, share);
                }
            }
        }
    }

    /// The borders of the map's territories, for the radar.
    pub fn borders(&self) -> &[[WorldPoint; 2]] {
        &self.borders
    }

    /// The model of every vehicle of each drawn train that the
    /// assets cover in full — the locomotive by its name, each car by its
    /// display name, each with its couplers — beside the train's id. A
    /// train with a vehicle the installation has no model for is left out
    /// and keeps the declared geometry. None without assets.
    fn covered(&self, drawn: &[DrawnTrain]) -> Vec<(usize, Vec<Rc<VehicleModel>>)> {
        let Some(assets) = &self.assets else {
            return Vec::new();
        };
        let mut trains = Vec::new();
        for one in drawn {
            let (id, train) = (one.id, one.train);
            let found = (|| {
                let mut models = vec![assets.vehicle(&train.consist.locomotive)?];
                for car in &train.consist.cars {
                    models.push(assets.vehicle(car)?);
                }
                for _ in 0..one.seeders {
                    models.push(assets.vehicle(SEEDER)?);
                }
                models
                    .iter()
                    .all(|model| model.length().is_some())
                    .then_some(models)
            })();
            if let Some(models) = found {
                trains.push((id, models));
            }
        }
        trains
    }

    /// The steepest grade of the Track tool's draft up to the pointer, as a
    /// percentage of the original's scale and its band, for the title: the number is the
    /// channel that is not colour.
    pub fn draft_grade(&self) -> Option<(f64, GradeBand)> {
        let points = self.drawn_draft()?;
        let steepest = segment_grades(&points, &self.world_to_lay())
            .into_iter()
            .fold(None, |most: Option<f64>, grade| {
                Some(most.map_or(grade, |m| m.max(grade)))
            })?;
        Some((shown_grade(steepest), grade_band(steepest)))
    }

    /// The frame the window shows now, through the one drawing path of
    /// the current view.
    pub fn frame(&self) -> Result<Frame, ViewError> {
        let view = self.core.view();
        let mut frame = match self.projection {
            Projection::ThreeD => self.world_frame()?,
            Projection::Planar => {
                let mut frame = draw_in(
                    &self.scene(),
                    view,
                    self.projection,
                    self.width,
                    self.height,
                )?;
                for line in &self.borders {
                    let [from, to] = line.map(|at| {
                        let (x, y) = crate::world_to_screen(view, self.width, self.height, at);
                        (f64::from(x), f64::from(y))
                    });
                    overlay::faint(&mut frame, from, to, overlay::BORDER, overlay::BORDER_SHARE);
                }
                frame
            }
        };
        self.draw_cargo_map(&mut frame);
        self.draw_overlook(&mut frame);
        let mut taken = self.captions.clone();
        // Names would grow with the picture while the view flies.
        let flies = self.lens > 1.05 && !self.in_perspective();
        if self.plays_a_map() && !flies {
            let cities = self.goal().map_or_else(Vec::new, |goal| goal.cities);
            // Every town has its name, the objective's in large letters: a
            // line that has to earn starts between two near ones. From far
            // away the objective's come first and the others have what room
            // there is.
            let detail = f64::from(view.px_per_cell()) * self.lens;
            let near = view.px_per_cell() >= NAMES_FROM;
            let some = view.px_per_cell() >= SOME_NAMES_FROM;
            let of_goal = |place: &&Place| cities.contains(&place.name);
            // Nor is one far to seek that pays who connects it.
            let offers: BTreeMap<&str, i64> = self
                .session
                .city_offers()
                .map(|(city, sum)| (self.session.places()[city].name.as_str(), sum))
                .collect();
            let of_offer = |place: &&Place| offers.contains_key(place.name.as_str());
            let places = self.session.places().iter();
            let (mut first, others): (Vec<&Place>, Vec<&Place>) = places.partition(of_goal);
            let (paying, others): (Vec<&Place>, Vec<&Place>) =
                others.into_iter().partition(of_offer);
            first.extend(paying);
            let order = if self.in_perspective() {
                // The objective's first, and the nearest of each.
                let (mut first, mut others) = (first, others);
                let far = |place: &&Place| -self.nearness(place.at).unwrap_or(0.0);
                first.sort_by(|a, b| far(a).total_cmp(&far(b)));
                others.sort_by(|a, b| far(a).total_cmp(&far(b)));
                [first, others].concat()
            } else if near {
                self.session.places().iter().collect()
            } else if some {
                [first, others].concat()
            } else {
                first
            };
            for place in order {
                let named = of_goal(&place);
                // What it pays who connects it stands behind its name, as in the original.
                let name = &match offers.get(place.name.as_str()) {
                    Some(sum) => format!("{} (${}K)", place.name, sum / 1_000),
                    None => place.name.clone(),
                };
                let style = match self.in_perspective() {
                    true => self.name_style(place.at, detail, named),
                    false => Some(Style::flat(named)),
                };
                let (Some(style), Some((x, y))) = (style, self.screen(place.at)) else {
                    continue;
                };
                let at = (x.round() as i64, y.round() as i64);
                let skin = self.skin.as_deref();
                let mark = crate::landmarks::Mark::of(&frame, skin, name, at, style);
                let Some(mut mark) = mark else {
                    continue;
                };
                if self.in_perspective() {
                    mark = mark.starred(self.session.town_stars(place.at));
                }
                let always = match self.in_perspective() {
                    true => named && !mark.gives_way(),
                    false => near || named,
                };
                let taken_from = if always { &self.captions } else { &taken };
                if !mark.has_room(taken_from) {
                    continue;
                }
                mark.draw(&mut frame);
                taken.extend(mark.rects());
            }
        }
        if self.in_perspective() {
            self.draw_names_of_the_land(&mut frame, &mut taken);
        }
        if !flies {
            self.draw_signs(&mut frame, taken);
        }
        self.draw_previews(&mut frame);
        if self.lens > 1.0 + 1e-6 && !self.in_perspective() {
            frame = larger(&frame, self.lens);
        }
        if let Some(line) = &self.corner {
            on_card::write_corner(&mut frame, line, self.corner_room);
        }
        Ok(frame)
    }
}

/// The parts of a line that are not among the ways left out.
fn without(line: PlayerPathInput, unlaid: &[Vec<WorldPoint>]) -> Vec<PlayerPathInput> {
    let parts = crate::shots::laid(&line.points, unlaid);
    if parts == [[0, line.points.len() - 1]] {
        return vec![line];
    }
    let part = |[a, b]: [usize; 2]| {
        let from = crate::shots::length(&line.points[..=a]);
        let to = from + crate::shots::length(&line.points[a..=b]);
        let raised = line.raised.iter().filter(|raised| {
            let ends = [raised.points.first(), raised.points.last()];
            let within = |end: Option<&engine::bridge::RailPoint>| {
                end.is_some_and(|end| (from - 0.1..=to + 0.1).contains(&end.along))
            };
            ends.into_iter().all(within)
        });
        PlayerPathInput {
            path: line.path,
            points: line.points[a..=b].to_vec(),
            grades: match line.grades.is_empty() {
                true => Vec::new(),
                false => line.grades[a..b].to_vec(),
            },
            raised: raised
                .map(|raised| {
                    let mut raised = raised.clone();
                    for point in &mut raised.points {
                        point.along -= from;
                    }
                    raised
                })
                .collect(),
            double: line
                .double
                .iter()
                .map(|double| double.map(|at| at.clamp(from, to) - from))
                .filter(|[a, b]| b > a)
                .collect(),
        }
    };
    parts.into_iter().map(part).collect()
}

/// The middle of a frame, so many times as large.
fn larger(frame: &Frame, by: f64) -> Frame {
    let from = |size: u32| -> Vec<usize> {
        let middle = f64::from(size) / 2.0;
        let at = |to: u32| middle + (f64::from(to) + 0.5 - middle) / by;
        (0..size).map(|to| at(to) as usize).collect()
    };
    let (columns, rows) = (from(frame.width), from(frame.height));
    let mut large = Frame::new(frame.width, frame.height, [0; 3]);
    let wide = frame.width as usize * 4;
    for (to, row) in large.rgba.chunks_exact_mut(wide).zip(rows) {
        let row = &frame.rgba[row * wide..(row + 1) * wide];
        for (to, column) in to.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
            to.copy_from_slice(&row[column * 4..column * 4 + 4]);
        }
    }
    large
}

/// How many buildings are near enough to a station for their passengers and mail.
fn in_reach(reach: &StationReach) -> String {
    let count = |many: usize, one: &str| match many {
        1 => format!("1 {one}"),
        _ => format!("{many} {one}s"),
    };
    let others = count(reach.others, "other");
    format!("Reaches {}, {others}", count(reach.houses, "house"))
}

/// When a map is lost for one who runs no company, said in a year: some do not forgive it.
fn lost_without_a_company(goal: &goal::Goal, year: i32) -> Option<String> {
    let loss = (goal.losses.iter()).find(|loss| loss.words.ends_with(NO_COMPANY))?;
    let (when, _) = loss.words.split_once(", ")?;
    let begins = when.starts_with("as ");
    Some(match loss.first.filter(|first| *first > year) {
        Some(_) => when.to_string(),
        None if begins => "as the next year begins".to_string(),
        None => "as this month ends".to_string(),
    })
}

/// What the losses of a map end with where it does not forgive that the player runs no company.
const NO_COMPANY: &str = "if you run no company";

/// The ways to lose that a player is told of, the earliest first. All of them are without a
/// medal, which is won before. Where a game does not go on without a company, whoever loses
/// theirs has lost every scenario, so the maps that say so ask nothing more.
fn ways_to_lose(goal: &goal::Goal, goes_on: bool) -> Vec<String> {
    let company = [NO_COMPANY, "if no company is left"];
    let told = |loss: &&goal::Loss| goes_on || !company.iter().any(|one| loss.words.ends_with(one));
    let mut losses: Vec<&goal::Loss> = goal.losses.iter().filter(told).collect();
    losses.sort_by_key(|loss| loss.first);
    let words = losses.iter().map(|loss| loss.words.as_str());
    words
        .map(|words| words.strip_suffix(", without a medal").unwrap_or(words))
        .map(str::to_string)
        .collect()
}
