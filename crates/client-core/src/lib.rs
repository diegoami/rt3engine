//! The presentation-free core of the rt3engine client (milestone 9, claim
//! C2; design in `docs/m9-client-ui.md`).
//!
//! It owns every decision a player's input passes through, with no
//! graphics, window, threads, wall clock or file access: the host supplies
//! input events already turned into world points, and their timestamps.
//! It holds the click recogniser ([`input`]), the view state ([`view`]),
//! the track tool with its draft validation ([`track`]) and the Train tool
//! with undo ([`train`]), joined by [`ClientCore`]. Declared rules and
//! constants are recorded in `docs/evidence/client-core-v1.md`.

pub mod input;
pub mod messages;
pub mod roster;
pub mod scenario;
pub mod scene;
pub mod session_scene;
pub mod track;
pub mod train;
pub mod view;

use engine::exact::rounded;
use engine::laying::Laying;
use engine::session::{Refusal, Session, SessionOrder, StationSize, BUILT_STATION_BASE};
use engine::track::{
    check_station_on_track, check_trackside_station, distance, station_on_track, Network,
    StationRefusal, TrackSpot, STATION_TRACK_OFFSET, TERRAIN_CELL_UNITS,
};
use input::{ClickRecogniser, Gesture, InputEvent};
use track::{BuildTrackPath, Outcome, TrackTool, TrackWorld};
use train::{DispatchWorld, TrainTool};
use view::ViewState;

/// A point in world units on the ground plane: `[x, z]`.
pub use engine::track::WorldPoint;

/// The active tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Track,
    Train,
    /// Places stations (milestone 10, claim C5): a click is a
    /// `BuildTracksideStation` at the clicked point with the tool's heading.
    Station,
}

/// Declared: the Station tool's heading turns in steps of this many
/// degrees, so eight steps make a turn.
pub const STATION_HEADING_STEP_DEGREES: f64 = 45.0;

/// How many heading steps make a turn.
pub const STATION_HEADING_STEPS: u8 = 8;

/// One order the core has produced, in the order produced. Each is a
/// session order (C5); the host applies it to the session.
#[derive(Debug, Clone, PartialEq)]
pub enum OrderDraft {
    BuildTrackPath(BuildTrackPath),
    LayTrack {
        path: BuildTrackPath,
        laying: Laying,
    },
    BuyTrain {
        locomotive: String,
        cars: Vec<String>,
    },
    AssignSchedule {
        train: usize,
        stops: Vec<usize>,
        dwell_ticks: u64,
    },
    RemoveLastBuild,
    BuildStation {
        at: WorldPoint,
        heading: f64,
        size: StationSize,
    },
    BuildStationOnTrack {
        path: usize,
        at: WorldPoint,
        flipped: bool,
        size: StationSize,
    },
}

/// What the Station tool would build where the pointer is.
#[derive(Debug, Clone, PartialEq)]
pub struct StationSite {
    /// The building's centre and heading.
    pub at: WorldPoint,
    pub heading: f64,
    /// The track it would stand on, and whether on the other side of it;
    /// `None` for a station that brings its own.
    pub on_track: Option<(TrackSpot, bool)>,
}

impl StationSite {
    /// The session's check of the site.
    fn check(&self, network: &Network, world: &dyn TrackWorld) -> Result<(), StationRefusal> {
        match self.on_track {
            Some((spot, flipped)) => {
                check_station_on_track(world, network, spot.path, spot.at, flipped).map(|_| ())
            }
            None => check_trackside_station(world, network, self.at, self.heading),
        }
    }
}

/// Declared: the Station tool puts a station on track this near to the
/// pointer, in world units: a little farther than the building stands from
/// its line, so that pointing at either will do. From far away it is
/// [`track::SNAP_RADIUS_PX`] on the screen.
pub const STAND_REACH: f64 = STATION_TRACK_OFFSET + 25.0;

/// How a flexible building looks for its place, as the original does (`0x00508040`): the
/// pointer itself, then rings half a cell apart out to three cells, with so many places on
/// each; at every place it is turned from the player's own angle on, a full round.
pub const FIT_REACH: f64 = 3.0 * TERRAIN_CELL_UNITS;
const FIT_RINGS: i32 = 6;
const FIT_AROUND: i32 = 12;
const FIT_TURNS: i32 = 12;

impl OrderDraft {
    /// The session order the host applies for this draft.
    pub fn to_session_order(&self) -> SessionOrder {
        match self {
            OrderDraft::BuildTrackPath(path) => SessionOrder::BuildTrackPath(path.clone()),
            OrderDraft::LayTrack { path, laying } => SessionOrder::LayTrack {
                path: path.clone(),
                laying: *laying,
            },
            OrderDraft::BuyTrain { locomotive, cars } => SessionOrder::BuyTrain {
                locomotive: locomotive.clone(),
                cars: cars.clone(),
            },
            OrderDraft::AssignSchedule {
                train,
                stops,
                dwell_ticks,
            } => SessionOrder::AssignSchedule {
                train: *train,
                stops: stops.clone(),
                dwell_ticks: *dwell_ticks,
            },
            OrderDraft::RemoveLastBuild => SessionOrder::RemoveLastBuild,
            OrderDraft::BuildStationOnTrack {
                path,
                at,
                flipped,
                size,
            } => SessionOrder::BuildStationOnTrack {
                path: *path,
                at: *at,
                flipped: *flipped,
                size: *size,
            },
            OrderDraft::BuildStation { at, heading, size } => SessionOrder::BuildTracksideStation {
                at: *at,
                heading: *heading,
                size: *size,
            },
        }
    }
}

/// The client core: view state, the click recogniser, the tools and the
/// orders produced so far.
///
/// **Host contract.** The core keeps its own track network: the paths it
/// committed, less those it undid. It agrees with the session's network
/// only when the core and the session start together (no path built
/// before) and the host applies each draft to the session as it is
/// produced, in order, as the only writer of the session's track. A core
/// started over a session with earlier paths, or a session changed by
/// another writer, can disagree; the session still judges every order, so
/// a draft it refuses changes nothing there. For a session with history (a
/// resumed one) the host calls [`ClientCore::adopt_session`] first.
#[derive(Debug, Clone)]
pub struct ClientCore {
    view: ViewState,
    recogniser: ClickRecogniser,
    tool: Tool,
    track: TrackTool,
    train: TrainTool,
    orders: Vec<OrderDraft>,
    last_refusal: Option<Refusal>,
    /// The Station tool's heading, in steps of
    /// [`STATION_HEADING_STEP_DEGREES`].
    station_step: u8,
    /// Whether a station is turned, and moved a little, to where it can stand.
    flexible: bool,
    station_size: StationSize,
    /// The id the session gives the next station.
    next_station: usize,
}

impl ClientCore {
    /// A core in the Select tool with the given view.
    pub fn new(view: ViewState) -> ClientCore {
        ClientCore {
            view,
            recogniser: ClickRecogniser::default(),
            tool: Tool::Select,
            track: TrackTool::default(),
            train: TrainTool::default(),
            orders: Vec::new(),
            last_refusal: None,
            station_step: 0,
            flexible: false,
            station_size: StationSize::Small,
            next_station: BUILT_STATION_BASE,
        }
    }

    /// The heading a station placed now would have, in radians: local X is
    /// `(cos h, -sin h)`, so heading 0 puts the track axis along world +x.
    pub fn station_heading(&self) -> f64 {
        f64::from(self.station_step) * STATION_HEADING_STEP_DEGREES.to_radians()
    }

    /// The size of station the Station tool builds.
    pub fn station_size(&self) -> StationSize {
        self.station_size
    }

    pub fn set_station_size(&mut self, size: StationSize) {
        self.station_size = size;
    }

    /// The heading's step, 0 to 7.
    pub fn station_step(&self) -> u8 {
        self.station_step
    }

    /// Where the Station tool would build for a pointer at `pointer`: on
    /// track that is near, on the side of it the pointer is on, else there
    /// with the tool's heading and track of its own.
    pub fn station_site(&self, pointer: WorldPoint) -> StationSite {
        let reach = STAND_REACH.max(track::SNAP_RADIUS_PX * self.view.world_per_px());
        let near = self
            .track
            .network()
            .spot_near(pointer)
            .filter(|spot| distance(spot.at, pointer) <= reach);
        let Some(spot) = near else {
            return StationSite {
                at: pointer,
                heading: self.station_heading(),
                on_track: None,
            };
        };
        let sides = [false, true].map(|flipped| (flipped, station_on_track(&spot, flipped)));
        // On the line itself, the side whose heading is nearer the tool's.
        let turned = |heading: f64| -rounded::cos(heading - self.station_heading());
        let on_line = distance(spot.at, pointer) < 3.0;
        let (flipped, (at, heading)) = if on_line {
            sides
                .into_iter()
                .min_by(|a, b| turned(a.1 .1).total_cmp(&turned(b.1 .1)))
        } else {
            let away = |site: &(bool, (WorldPoint, f64))| distance(site.1 .0, pointer);
            sides.into_iter().min_by(|a, b| away(a).total_cmp(&away(b)))
        }
        .expect("two sides");
        StationSite {
            at,
            heading,
            on_track: Some((spot, flipped)),
        }
    }

    /// Whether the Station tool looks for a place that fits, as the original's *Flexible*
    /// does; otherwise a station stands exactly where and as it is pointed.
    pub fn is_flexible(&self) -> bool {
        self.flexible
    }

    pub fn set_flexible(&mut self, flexible: bool) {
        self.flexible = flexible;
    }

    /// The site a click at `pointer` would take. A flexible station that is not allowed there
    /// goes to the nearest place within [`FIT_REACH`] where it is, turned as little as the
    /// search finds. Where there is none, and where moving is no help, it is the site that is
    /// pointed at, for its refusal to be told. Declared: one that is pointed at a station does
    /// not go beside it, so that a second click builds no second one; and own track is taken
    /// from no farther than a locked station takes it, where the original looks eight cells
    /// about.
    pub fn station_fit(&self, pointer: WorldPoint, world: &dyn TrackWorld) -> StationSite {
        let site = self.station_site(pointer);
        if !self.flexible || site.on_track.is_some() {
            return site;
        }
        let network = self.track.network();
        let in_the_way = matches!(
            site.check(network, world),
            Err(StationRefusal::OverlapsBuilding { .. }
                | StationRefusal::OverlapsTrack { .. }
                | StationRefusal::OverlapsOthersTrack { .. }
                | StationRefusal::InWater)
        );
        if !in_the_way {
            return site;
        }
        let round = std::f64::consts::TAU;
        let turned = |turn: i32| {
            let by = f64::from(turn) / f64::from(FIT_TURNS) * round;
            (self.station_heading() + by).rem_euclid(round)
        };
        let at_turns = |at: WorldPoint| {
            (0..FIT_TURNS).map(move |turn| StationSite {
                at,
                heading: turned(turn),
                on_track: None,
            })
        };
        let on_a_station = |site: StationSite| {
            let checked = site.check(network, world);
            matches!(checked, Err(StationRefusal::OverlapsStation { .. }))
        };
        if at_turns(pointer).any(on_a_station) {
            return site;
        }
        let places = (0..=FIT_RINGS).flat_map(|ring| {
            let away = FIT_REACH * f64::from(ring) / f64::from(FIT_RINGS);
            let around = if ring == 0 { 1 } else { FIT_AROUND };
            (0..around).map(move |step| {
                let angle = f64::from(step) / f64::from(FIT_AROUND) * round;
                let (sine, cosine) = rounded::sin_cos(angle);
                [pointer[0] + away * cosine, pointer[1] + away * sine]
            })
        });
        let mut sites = places.flat_map(at_turns);
        let fit = sites.find(|site| site.check(network, world).is_ok());
        fit.unwrap_or(site)
    }

    /// Turns the Station tool's heading by `steps` (negative turns the
    /// other way). Ignored in another tool.
    pub fn turn_station(&mut self, steps: i32) {
        if self.tool == Tool::Station {
            self.station_step = (i32::from(self.station_step) + steps)
                .rem_euclid(i32::from(STATION_HEADING_STEPS)) as u8;
        }
    }

    /// Puts the core in step with a session that already has history, a
    /// resumed one: the core's track network becomes the session's, so its
    /// snapping, its refusals and its `undo` are those of the session's
    /// paths, not of an empty network. Any draft is dropped. It is for a core
    /// started over a session (see the host contract above); the core's
    /// later drafts still need the host to apply each to the session.
    pub fn adopt_session(&mut self, session: &Session) {
        self.track.adopt(session.network().clone());
        self.next_station = session.next_station_id();
        self.recogniser = ClickRecogniser::default();
    }

    pub fn view(&self) -> &ViewState {
        &self.view
    }

    /// Looks from somewhere else at once.
    pub fn set_view(&mut self, view: ViewState) {
        self.view = view;
        self.view_changed();
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// The orders produced so far, oldest first.
    pub fn orders(&self) -> &[OrderDraft] {
        &self.orders
    }

    /// The most recent refusal of any tool, for the message area (S13);
    /// cleared by the next order. A dispatch, purchase or undo refusal is the
    /// one the session gives, from the session's own checks. A `Track`
    /// refusal is the Track tool's, of a gesture, in the shared type: the
    /// tool judges the snapped path, so a click it refuses (for example one
    /// that snaps onto a saved leg) can differ from what the session would
    /// make of the raw point.
    pub fn last_refusal(&self) -> Option<&Refusal> {
        self.last_refusal.as_ref()
    }

    /// The track tool's state, for drawing the draft.
    pub fn track(&self) -> &TrackTool {
        &self.track
    }

    /// The Train tool's state, for panels S10 and S11.
    pub fn train(&self) -> &TrainTool {
        &self.train
    }

    /// Switches tool. Changing tool drops the Track tool's draft, the Train
    /// tool's pick and stops, and the recogniser's press and last click, so
    /// no gesture or schedule spans two tools.
    pub fn select_tool(&mut self, tool: Tool) {
        if tool != self.tool {
            self.track.cancel();
            self.train.reset();
            self.recogniser = ClickRecogniser::default();
        }
        self.tool = tool;
    }

    /// Train tool: picks a train; the tool enters Schedule (S10) with no
    /// stops. Ignored in another tool.
    pub fn pick_train(&mut self, train: usize) {
        if self.tool == Tool::Train {
            self.train.pick(train);
        }
    }

    /// The stations S10 offers as the next stop (see
    /// [`TrainTool::offered_stops`]); empty with no train picked.
    pub fn offered_stops(&self, world: &dyn DispatchWorld) -> Vec<usize> {
        if self.tool != Tool::Train || self.train.picked().is_none() {
            return Vec::new();
        }
        self.train.offered_stops(world)
    }

    /// Train tool, Schedule: appends a stop. The core does not refuse it
    /// here; `dispatch` judges the whole schedule.
    pub fn add_stop(&mut self, station: usize) {
        if self.tool == Tool::Train && self.train.picked().is_some() {
            self.train.add_stop(station);
        }
    }

    /// Train tool, Schedule: removes the last stop.
    pub fn remove_last_stop(&mut self) {
        if self.tool == Tool::Train {
            self.train.remove_last_stop();
        }
    }

    /// Train tool, Schedule: the Clear button. It drops the stops chosen
    /// so far and keeps the picked train; it is a local draft, so nothing
    /// is ordered.
    pub fn clear_stops(&mut self) {
        if self.tool == Tool::Train {
            self.train.clear_stops();
        }
    }

    /// Train tool: sets the dwell (default `DEFAULT_DWELL_TICKS`).
    pub fn set_dwell(&mut self, ticks: u64) {
        if self.tool == Tool::Train {
            self.train.set_dwell(ticks);
        }
    }

    /// The Dispatch button (S10): emits `AssignSchedule` for the picked
    /// train, its stops and dwell if the session would accept it, and
    /// returns to `TrainPick`; otherwise records the session's refusal and
    /// keeps the schedule. `None` (nothing to dispatch) without a picked
    /// train or in another tool.
    pub fn dispatch(&mut self, world: &dyn DispatchWorld) -> Option<Result<(), Refusal>> {
        if self.tool != Tool::Train {
            return None;
        }
        let train = self.train.picked()?;
        let stops = self.train.stops().to_vec();
        let dwell_ticks = self.train.dwell_ticks();
        if let Err(refusal) = world.check_schedule(train, &stops, dwell_ticks) {
            return Some(self.refuse(Refusal::Dispatch(refusal)));
        }
        self.emit(OrderDraft::AssignSchedule {
            train,
            stops,
            dwell_ticks,
        });
        self.train.reset();
        Some(Ok(()))
    }

    /// The confirm button of S11: emits `BuyTrain` if the names pass the
    /// session's rules, and enters Schedule for the bought train, which
    /// takes the next id (owner decision on #173); otherwise records the
    /// refusal. `None` in another tool.
    pub fn buy(
        &mut self,
        locomotive: &str,
        cars: &[String],
        world: &dyn DispatchWorld,
    ) -> Option<Result<(), Refusal>> {
        if self.tool != Tool::Train {
            return None;
        }
        if let Err(refusal) = world.check_buy(locomotive, cars) {
            return Some(self.refuse(Refusal::Buy(refusal)));
        }
        self.emit(OrderDraft::BuyTrain {
            locomotive: locomotive.to_string(),
            cars: cars.to_vec(),
        });
        self.train.pick(world.player_train() + 1);
        Some(Ok(()))
    }

    /// The Undo button, and `Ctrl+Z` as the host maps it, from any tool:
    /// emits `RemoveLastBuild` if the session would accept it, drops the
    /// track draft, the recogniser's press and last click (so the next
    /// click starts afresh, not as the second of a pair) and the core's
    /// last committed path. For a core and session kept in step (the host
    /// contract above), its snapping then agrees with the session again.
    /// Otherwise it records the refusal and changes nothing else: the
    /// draft, the recogniser and the network are kept.
    pub fn undo(&mut self, world: &dyn DispatchWorld) -> Result<(), Refusal> {
        if let Err(refusal) = world.check_undo() {
            return self.refuse(Refusal::Undo(refusal));
        }
        self.track.cancel();
        self.recogniser = ClickRecogniser::default();
        if let Some(station) = self.track.remove_last_commit() {
            // The station went with its track, and its id is free again.
            self.next_station = station;
        }
        self.emit(OrderDraft::RemoveLastBuild);
        Ok(())
    }

    /// Forgets what was refused last: what it wanted has been given.
    pub fn forget_refusal(&mut self) {
        self.last_refusal = None;
    }

    fn emit(&mut self, order: OrderDraft) {
        self.orders.push(order);
        self.last_refusal = None;
    }

    fn refuse(&mut self, refusal: Refusal) -> Result<(), Refusal> {
        self.last_refusal = Some(refusal.clone());
        Err(refusal)
    }

    /// Tells the core that the view changed other than by a zoom or a pan:
    /// a host switching the projection it draws. A click cannot span the
    /// change, and a press in flight becomes a drag.
    pub fn view_changed(&mut self) {
        self.recogniser.view_changed();
    }

    /// The Commit button: the same as `Enter`.
    pub fn commit(&mut self, world: &dyn TrackWorld) -> Option<Outcome> {
        self.gesture(Gesture::Commit, world)
    }

    /// Feeds one input event; returns the outcome if it produced or refused
    /// an order.
    pub fn input(&mut self, event: InputEvent, world: &dyn TrackWorld) -> Option<Outcome> {
        match event {
            InputEvent::Zoom {
                steps,
                anchor_world,
            } => {
                self.view.zoom(steps, anchor_world);
                self.recogniser.view_changed();
                None
            }
            InputEvent::Pan { dx_world, dz_world } => {
                self.view.pan(dx_world, dz_world);
                self.recogniser.view_changed();
                None
            }
            InputEvent::Turn { yaw, pitch } => {
                self.view.turn(yaw, pitch);
                self.recogniser.view_changed();
                None
            }
            event => {
                let gesture = self.recogniser.feed(&event, self.view.world_per_px())?;
                self.gesture(gesture, world)
            }
        }
    }

    fn gesture(&mut self, gesture: Gesture, world: &dyn TrackWorld) -> Option<Outcome> {
        if self.tool == Tool::Station {
            // A single click places a station; a double click is two
            // placements, of which the second overlaps the first and is
            // refused, so only the first of a pair counts.
            let Gesture::Click {
                world: at,
                count: 1,
            } = gesture
            else {
                return None;
            };
            let site = self.station_fit(at, world);
            let (at, heading) = (site.at, site.heading);
            return Some(match site.check(self.track.network(), world) {
                Ok(()) if site.on_track.is_some() => {
                    let (spot, flipped) = site.on_track.expect("on track");
                    self.track.record_stand(self.next_station, &spot);
                    self.next_station += 1;
                    self.emit(OrderDraft::BuildStationOnTrack {
                        path: spot.path,
                        at: spot.at,
                        flipped,
                        size: self.station_size,
                    });
                    Outcome::Station { at, heading }
                }
                Ok(()) => {
                    self.track.record_station(self.next_station, at, heading);
                    self.next_station += 1;
                    self.emit(OrderDraft::BuildStation {
                        at,
                        heading,
                        size: self.station_size,
                    });
                    Outcome::Station { at, heading }
                }
                Err(refusal) => {
                    self.last_refusal = Some(Refusal::Station(refusal.clone()));
                    Outcome::StationRefused(refusal)
                }
            });
        }
        if self.tool != Tool::Track {
            return None;
        }
        let outcome = self
            .track
            .gesture(gesture, world, self.view.world_per_px())?;
        self.told(&outcome);
        Some(outcome)
    }

    /// Begins to lay track with a drag from `at` (P7): `true` where the Track
    /// tool is chosen and a click there would take a free end of track or a
    /// station. The host then keeps the pointer's events to itself until it
    /// calls [`ClientCore::lay_to`] or cancels.
    pub fn lay_from(&mut self, at: WorldPoint, world: &dyn TrackWorld) -> bool {
        self.tool == Tool::Track && self.track.lay_from(at, world, self.view.world_per_px())
    }

    /// Drops the Track tool's draft, and nothing else.
    pub fn cancel_draft(&mut self) {
        self.track.cancel();
        self.recogniser = ClickRecogniser::default();
    }

    /// Lets go of the drag at `at`: the stretch is ordered, or refused.
    pub fn lay_to(&mut self, at: WorldPoint, world: &dyn TrackWorld) -> Option<Outcome> {
        let outcome = self.track.lay_to(at, world, self.view.world_per_px())?;
        self.told(&outcome);
        Some(outcome)
    }

    /// Emits what the Track tool ordered, or records what it was refused.
    fn told(&mut self, outcome: &Outcome) {
        match outcome {
            Outcome::Order(path) => self.emit(OrderDraft::BuildTrackPath(path.clone())),
            Outcome::Laid(path, laying) => self.emit(OrderDraft::LayTrack {
                path: path.clone(),
                laying: *laying,
            }),
            Outcome::Refused(refusal) => {
                self.last_refusal = Some(Refusal::Track(refusal.clone()));
            }
            Outcome::Station { .. } | Outcome::StationRefused(_) => {}
        }
    }
}
