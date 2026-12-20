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

use client_core::input::{InputEvent, Key, Mods};
use client_core::scene::{
    self, local_x_axis, vehicles_of, Beside, BuildingKind, Item, Model, ModelInput,
    PlayerPathInput, Scene, SceneInput, FIXED_PER_UNIT,
};
use client_core::session_scene::{scene_input, segment_grades, SavedTrack, COMPETITOR_TRAIN_ID};
use client_core::train::DispatchRefusal;
use client_core::view::ViewState;
use client_core::{ClientCore, Tool, WorldPoint, STATION_HEADING_STEP_DEGREES};
use engine::session::{Refusal as SessionRefusal, Session, SessionOrder, StationPlace, TimedOrder};
use engine::track::{
    distance, grade_band, station_points, station_polygon, End, GradeBand, Join,
    Refusal as TrackRefusal, StationRefusal, TargetKind, TrackWorld, STATION_CATCHMENT,
};

use engine::schedule::Consist;
use std::collections::HashMap;
use std::rc::Rc;

use crate::{
    assets::{Assets, VehicleModel},
    chrome::{Activity, ChromeState, Files, Town},
    draw_in, ground, key_event, overlay, Ground, HostKey, Poll, Projection, Translator, ViewError,
};
use client_core::scene::TerrainLayer;
use client_core::view::ZoomLevel;
use raster2d::Frame;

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
            Kept::Saved(tick) => Some(format!("SAVED TICK {tick}")),
            Kept::NotSaved => Some("NOT SAVED".to_string()),
            Kept::Reopened(tick) => Some(format!("REOPENED TICK {tick}")),
            Kept::NotReopened => Some("NOT REOPENED".to_string()),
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
    /// The two connection points on its axis.
    pub points: [WorldPoint; 2],
    /// The towns it would serve, nearest first.
    pub serves: Vec<String>,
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
    /// The steepest grade of the draft up to the pointer, as a percentage
    /// and its declared band.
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
    /// The session's terrain as the scene draws it, for the 3D view's ray
    /// cast. A session's terrain does not change, so it is read once.
    terrain: Option<TerrainLayer>,
    /// The original's models the 3D view draws over the session's trains
    /// and stations (milestone 10 claim C3), read once from the
    /// installation. `None` keeps the declared geometry.
    assets: Option<Rc<Assets>>,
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
    /// What happened on the last objective-route attempt in the Track tool.
    route_notice: Option<String>,
    /// The world point under the pointer as of the last poll, for the
    /// rubber band of a draft.
    pointer: Option<WorldPoint>,
    /// The outline of the ground the viewport shows, and the view it was
    /// taken from: it is read again only when the view or the projection
    /// changes.
    outline: Vec<WorldPoint>,
    outline_key: Option<(ViewState, Projection)>,
}

/// The words for what a Track tool's click would snap to.
fn end_name(end: End) -> &'static str {
    match end {
        End::Free => "FREE",
        End::Join(Join::Station { .. }) => "STATION POINT",
        End::Join(Join::ChainEnd { .. } | Join::CommittedEnd { .. }) => "TRACK END",
        End::Interior(_) => "ON TRACK",
    }
}

/// A station's label as the Train tool's panel shows it: without the
/// word "Station".
fn short_label(label: &str) -> String {
    label.strip_suffix(" Station").unwrap_or(label).to_string()
}

/// What to do about a dispatch refusal (declared).
fn dispatch_next(refusal: &DispatchRefusal) -> &'static str {
    match refusal {
        DispatchRefusal::UnknownTrain { .. } => "BUY A TRAIN FIRST",
        DispatchRefusal::TooFewStops { .. } => "ADD A SECOND STOP",
        DispatchRefusal::StopNotOnChain { .. } => "REMOVE THE STOP THAT IS NOT ON THE TRACK",
        DispatchRefusal::StopsOnDifferentChains { .. } => "REMOVE THE STOP ON THE OTHER LINE",
        DispatchRefusal::RepeatedStop { .. } => "REMOVE THE REPEATED STOP",
    }
}

/// What to do about a station refusal (declared).
fn station_next(refusal: &StationRefusal) -> &'static str {
    match refusal {
        StationRefusal::BadPlacement | StationRefusal::OutsideMap => {
            "MOVE THE POINTER ONTO THE MAP"
        }
        StationRefusal::InWater => "CHOOSE DRY GROUND",
        StationRefusal::OverlapsBuilding { .. } | StationRefusal::OverlapsStation { .. } => {
            "CHOOSE A SITE BESIDE IT"
        }
    }
}

/// What to do about a track refusal (declared).
fn track_next(refusal: &TrackRefusal) -> &'static str {
    match refusal {
        TrackRefusal::OutsideMap { .. } => "TURN BACK TOWARD THE MAP",
        TrackRefusal::InWater { .. } => "TURN BACK TO DRY GROUND",
        TrackRefusal::CrossesFootprint { .. } => "TURN BEFORE THE BUILDING, OR CANCEL",
        TrackRefusal::TooSharp { .. } => "WIDEN THE TURN, OR CANCEL",
        TrackRefusal::TooShort { .. } | TrackRefusal::TooLong { .. } => "ADD A POINT, OR CANCEL",
        TrackRefusal::SelfOverlap { .. } | TrackRefusal::LoopUnsupported => {
            "CANCEL AND LAY THE PATH AGAIN"
        }
        TrackRefusal::Unconnected => "END ON A STATION POINT OR A TRACK END",
        TrackRefusal::JunctionUnsupported { .. } => "START FROM A TRACK END OR A STATION POINT",
        TrackRefusal::JoinMismatch { .. } => "CANCEL AND LAY THE PATH AGAIN",
    }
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

/// The train the one-key buy gives a session that has none (a map start):
/// the catalogue's *Planet* locomotive with two boxcars, by catalogue names,
/// so the 3D view draws the original's models (declared).
pub fn first_train() -> Consist {
    Consist {
        locomotive: "Planet Loco".to_string(),
        cars: vec!["Boxcar".to_string(), "Boxcar".to_string()],
    }
}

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
        SessionHost {
            session,
            saved,
            core,
            translator: Translator::new(),
            width,
            height,
            projection: Projection::Planar,
            terrain,
            assets: None,
            applied: 0,
            session_refusal: None,
            sink: None,
            storage_error: None,
            reopen_error: None,
            kept: Kept::Untried,
            route_notice: None,
            pointer: None,
            outline: Vec::new(),
            outline_key: None,
        }
    }

    /// Keeps every order, and saves, through `sink` from now on.
    pub fn with_sink(mut self, sink: Box<dyn OrderSink>) -> SessionHost {
        self.sink = Some(sink);
        self
    }

    /// Opens in the given view instead of the 2D view.
    pub fn with_projection(mut self, projection: Projection) -> SessionHost {
        self.projection = projection;
        self
    }

    /// Draws the session's trains and stations with the original's models
    /// in the 3D view (milestone 10 claim C3), from `assets`.
    pub fn with_assets(mut self, assets: Rc<Assets>) -> SessionHost {
        self.assets = Some(assets);
        self
    }

    /// Whether the 3D view draws the original's models.
    pub fn models_loaded(&self) -> bool {
        self.assets.is_some()
    }

    /// The original's models placed over the session's trains and stations
    /// (claim C3): each model of each covered train with its origin behind
    /// its vehicle's front by the type's own front coupler, the tender
    /// behind the engine, facing along the line and with its wheels on the
    /// rail; each station at its footprint's centre, turned as the
    /// footprint is and standing on the lowest ground under it, with the
    /// model of its saved building type or the default station's.
    fn placed(
        &self,
        input: &SceneInput,
        trains: &[(usize, Vec<Rc<VehicleModel>>)],
    ) -> Vec<ModelInput> {
        let Some(assets) = &self.assets else {
            return Vec::new();
        };
        let ground = |at: WorldPoint| {
            self.terrain
                .as_ref()
                .and_then(|terrain| raster3d::ground_at(terrain, at[0], at[1]))
                .unwrap_or(0.0)
        };
        let mut models = Vec::new();
        for train in &input.trains {
            let Some(covered) = trains.iter().find(|(id, _)| *id == train.id) else {
                continue;
            };
            for (vehicle, model) in vehicles_of(train).into_iter().zip(&covered.1) {
                let Some((front, _)) = model.couplers else {
                    continue;
                };
                let mut placed = vec![(Rc::clone(model), front)];
                if let Some((tender, behind)) = &model.tender {
                    placed.push((Rc::clone(tender), front + behind));
                }
                for (model, from_front) in placed {
                    let Some((at, along)) = vehicle.pose_at(&train.centre_line, from_front) else {
                        continue;
                    };
                    models.push(ModelInput {
                        beside: Beside::Train { id: train.id },
                        model: Rc::clone(&model.model),
                        at,
                        // The wheels' bottom on the rail, which the view
                        // draws this far over the ground.
                        base: ground(at) + raster3d::TRACK_LIFT as f64 - model.lowest,
                        along,
                    });
                }
            }
        }
        let types: HashMap<usize, &str> = self
            .session
            .track_site()
            .footprints
            .iter()
            .map(|footprint| (footprint.slot, footprint.building_type.as_str()))
            .collect();
        for footprint in input
            .footprints
            .iter()
            .filter(|footprint| footprint.kind == BuildingKind::Station)
        {
            // The saved type's model, else the default station's.
            let model = types
                .get(&footprint.slot)
                .and_then(|building_type| assets.building_of(building_type));
            let Some(model) = model else {
                continue;
            };
            // The footprint's local Z, a quarter turn from its local X.
            let x_axis = local_x_axis(footprint.heading);
            let along = [-x_axis[1], x_axis[0]];
            models.push(ModelInput {
                beside: Beside::Footprint {
                    slot: footprint.slot,
                },
                model: Rc::clone(model),
                at: footprint.centre,
                base: self.lowest_ground(model, footprint.centre, x_axis, along),
                along,
            });
        }
        models
    }

    /// The lowest ground under a model placed at `at` with the axes given:
    /// under its centre and under the four corners of its box, or 0 when
    /// none of them is on the map.
    fn lowest_ground(
        &self,
        model: &Model,
        at: WorldPoint,
        x_axis: WorldPoint,
        along: WorldPoint,
    ) -> f64 {
        let Some(terrain) = &self.terrain else {
            return 0.0;
        };
        let Some(box_) = model.bounds() else {
            return 0.0;
        };
        let [[x0, y0, _], [x1, y1, _]] =
            box_.map(|corner| corner.map(|steps| steps as f64 / FIXED_PER_UNIT as f64));
        [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
            .into_iter()
            .map(|[x, y]| {
                [
                    at[0] + x_axis[0] * x + along[0] * y,
                    at[1] + x_axis[1] * x + along[1] * y,
                ]
            })
            .chain([at])
            .filter_map(|point| raster3d::ground_at(terrain, point[0], point[1]))
            .fold(None, |lowest: Option<f64>, height| {
                Some(lowest.map_or(height, |lowest| lowest.min(height)))
            })
            .unwrap_or(0.0)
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
        raster3d::Camera3::of(self.core.view(), self.width, self.height)
    }

    /// The ground of the current view: how its pixels map to the world.
    pub fn ground(&self) -> Result<crate::AnyGround<'_>, ViewError> {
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
        let mut host =
            SessionHost::new(session, saved, view, width, height).with_projection(projection);
        if let Some(sink) = self.sink.take() {
            host = host.with_sink(sink);
        }
        if let Some(models) = models {
            host = host.with_assets(models);
        }
        *self = host;
        self.kept = Kept::Reopened(self.session.tick());
        Ok(())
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
        self.session.step_ticks(ticks);
    }

    /// Applies keys in the order reported by the poll, then pointer events.
    /// All input positions use the view at the start of the poll, through
    /// the current view's ground: the 2D view's affine inverse, or the 3D
    /// view's ray cast. `V` switches the view and `Q`, `E`, `R` and `F`
    /// turn the camera; a drag with the secondary button turns it too.
    pub fn poll(&mut self, poll: &Poll) {
        // What the poll comes to, applied below in order, since each item
        // needs the session alone while the ground borrows the view.
        let mut pending = Vec::new();
        {
            // The free function borrows only the view and the terrain, so
            // the pointer and the translator stay free to change.
            let Ok(ground) = ground(
                self.projection,
                self.core.view(),
                self.terrain.as_ref(),
                self.width,
                self.height,
            ) else {
                return;
            };
            let ground: &dyn crate::Ground = &ground;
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
                    | HostKey::TurnStation(_) => pending.push(Pending::Key(key)),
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
                Pending::Key(HostKey::TurnStation(steps)) => self.core.turn_station(steps),
                Pending::Key(_) => {}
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
        self.core.input(event, &self.session.track_world());
        let _ = self.flush();
    }

    pub fn select_tool(&mut self, tool: Tool) {
        self.route_notice = None;
        self.core.select_tool(tool);
    }

    /// The Station tool's heading buttons (`T` and `G`): turns the heading
    /// by `steps` of 45 degrees. Ignored in another tool.
    pub fn turn_station(&mut self, steps: i32) {
        self.core.turn_station(steps);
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
        if self.core.tool() != Tool::Track {
            return;
        }
        let Some(objective) = self.session.objective() else {
            return;
        };
        self.route_notice = None;
        if self.core.track().draft().is_some() {
            self.route_notice =
                Some("Finish or cancel the track draft before routing towns".into());
            return;
        }
        let mut endpoints = [0; 2];
        for (number, name) in endpoints.iter_mut().zip(&objective.cities) {
            let Some(index) = self
                .session
                .built_stations()
                .iter()
                .position(|station| station.serves.contains(name))
            else {
                self.route_notice = Some(format!("Build a station serving {name} first (F4)"));
                return;
            };
            *number = index + 1;
        }
        match rt3ctl::session_cmd::route_order(&self.session, endpoints[0], endpoints[1]) {
            Ok(order) => {
                if self.apply(order).is_ok() {
                    self.core.adopt_session(&self.session);
                    self.route_notice = Some("Route laid. F3 opens the Train tool".into());
                }
            }
            Err(error) => self.route_notice = Some(error),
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
        Some(self.finish_action(staged, result))
    }

    /// The confirm button of S11 with the player's current consist: buys
    /// another train like the one the player has (the host's one-key buy).
    pub fn buy_like_player(&mut self) -> Option<Result<(), ActionError>> {
        // A map start has no train to copy: the declared first train.
        let consist = self
            .session
            .player_consist()
            .cloned()
            .unwrap_or_else(first_train);
        self.buy(&consist.locomotive, &consist.cars)
    }

    /// The stations S10 offers as the next stop (the Train tool's).
    pub fn offered_stops(&self) -> Vec<StationPlace> {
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

    fn fail_to_keep(&mut self, error: String) -> ActionError {
        self.storage_error = Some(error.clone());
        ActionError::NotSaved(error)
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

    /// The towns of the scenario's objective, in the objective's order,
    /// with their places: what the window's panel and overview show
    /// (#311). Empty for a session with no objective.
    pub fn objective_towns(&self) -> Vec<Town> {
        let Some(objective) = self.session.objective() else {
            return Vec::new();
        };
        objective
            .cities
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
        let at = |x: f64, y: f64| {
            ground
                .world(x, y)
                .or_else(|| camera.map(|camera| camera.ground(x, y, 0.0)))
        };
        let (w, h) = (f64::from(self.width), f64::from(self.height));
        const STEPS: usize = 16;
        let mut points = Vec::with_capacity(4 * STEPS);
        for step in 0..STEPS {
            let t = step as f64 / STEPS as f64;
            points.extend(at(t * w, 0.0));
            points.extend(at(w, t * h));
            points.extend(at((1.0 - t) * w, h));
            points.extend(at(0.0, (1.0 - t) * h));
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

    /// Focuses the nth town of the scenario's objective: the view's centre
    /// becomes the town, at the play zoom. `false`, and nothing changes,
    /// when the session has no such town. Nothing but the view changes.
    pub fn focus_town(&mut self, index: usize) -> bool {
        let Some(objective) = self.session.objective() else {
            return false;
        };
        let Some(at) = objective
            .cities
            .get(index)
            .and_then(|name| {
                self.session
                    .places()
                    .iter()
                    .find(|place| &place.name == name)
            })
            .map(|place| place.at)
        else {
            return false;
        };
        for _ in 0..8 {
            let zoom = self.core.view().zoom_level();
            if zoom == ZoomLevel::Game {
                break;
            }
            self.input(InputEvent::Zoom {
                steps: if zoom < ZoomLevel::Game { 1 } else { -1 },
                anchor_world: at,
            });
        }
        self.look_at(at);
        true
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

    /// The Station tool's preview where the pointer is (#312): the picked
    /// site, the heading, the footprint, the connection points, the towns
    /// it would serve and the refusal the session would give. `None` in
    /// another tool, or with the pointer over no world.
    pub fn station_preview(&self) -> Option<StationPreview> {
        if self.core.tool() != Tool::Station {
            return None;
        }
        let at = self.pointer?;
        let heading = self.core.station_heading();
        Some(StationPreview {
            at,
            heading,
            polygon: station_polygon(at, heading),
            points: station_points(at, heading),
            serves: self.serves(at),
            refusal: self.session.check_station(at, heading).err(),
        })
    }

    /// The Track tool's preview where the pointer is (#312): the point a
    /// click would take and what the draft's end would be there, the
    /// refusal a draft ending at the pointer would get now, and the
    /// draft's steepest grade up to the pointer. `None` in another tool,
    /// or with the pointer over no world.
    pub fn track_preview(&self) -> Option<TrackPreview> {
        if self.core.tool() != Tool::Track {
            return None;
        }
        let pointer = self.pointer?;
        let world = self.session.track_world();
        let per_px = self.core.view().world_per_px();
        let (at, end) = self.core.track().snap_at(pointer, &world, per_px);
        Some(TrackPreview {
            at,
            end,
            refusal: self.core.track().preview(pointer, &world, per_px),
            grade: self.draft_grade(),
        })
    }

    /// The points a track can join where the session offers them: the
    /// connection points of stations with no track, and the ends of the
    /// saved chain.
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
                Some(self.camera().ok()?.pixel([x, height, z]))
            }
        }
    }

    /// Draws the tools' previews over the world's frame: the Station
    /// tool's catchment, footprint, connection points and the towns it
    /// would serve; the Track tool's join points and the point a click
    /// would snap to.
    fn draw_previews(&self, frame: &mut Frame) {
        if let Some(preview) = self.station_preview() {
            let colour = if preview.refusal.is_some() {
                overlay::REFUSED
            } else {
                overlay::OK
            };
            let ring: Vec<(f64, f64)> = (0..32)
                .filter_map(|step| {
                    let angle = step as f64 / 32.0 * std::f64::consts::TAU;
                    self.screen([
                        preview.at[0] + STATION_CATCHMENT * angle.cos(),
                        preview.at[1] + STATION_CATCHMENT * angle.sin(),
                    ])
                })
                .collect();
            overlay::outline(frame, &ring, colour);
            let corners: Vec<(f64, f64)> = preview
                .polygon
                .iter()
                .filter_map(|at| self.screen(*at))
                .collect();
            overlay::outline(frame, &corners, colour);
            for point in preview.points {
                if let Some(at) = self.screen(point) {
                    overlay::mark(frame, at, colour);
                }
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

    /// The id of the player's train, when the session has one: `None` at
    /// a map start until a train is bought.
    pub fn player_train(&self) -> Option<usize> {
        self.session
            .player_consist()
            .map(|_| self.session.player_train_id())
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
            .built_stations()
            .iter()
            .find(|built| built.id == station)
            .map(|built| built.label.clone())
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
            .map(|place| {
                (
                    place.station,
                    short_label(&self.station_label(place.station)),
                )
            })
            .collect()
    }

    /// Where the player's train is, for the roster's Focus button
    /// (#313): the head of the train the scene draws. `None` while no
    /// train is drawn: with no route, and for the tick between two trips.
    pub fn train_at(&self) -> Option<WorldPoint> {
        let id = self.session.player_train_id();
        let scene = self.scene();
        let head = scene.items.iter().find_map(|item| match item {
            Item::Train {
                id: other, head, ..
            } if *other == id => Some(*head),
            _ => None,
        })?;
        Some([
            head[0] as f64 / FIXED_PER_UNIT as f64,
            head[1] as f64 / FIXED_PER_UNIT as f64,
        ])
    }

    /// The roster's Focus button: moves the view's centre to the player's
    /// train. `false`, and nothing changes, when there is no train to
    /// follow.
    pub fn focus_train(&mut self) -> bool {
        let Some(at) = self.train_at() else {
            return false;
        };
        self.look_at(at);
        true
    }

    /// The roster row (#313): the player's train and the stop it is at or
    /// going to. `None` while it has no route.
    pub fn roster(&self) -> Option<String> {
        let (_, schedule) = self.session.player_route()?;
        let end = schedule
            .stops
            .last()
            .map(|stop| stop.station.label.as_str());
        let at = |label: &str| format!("AT {label}");
        let status = match self.session.player_train().as_ref() {
            // Dwelling at the stop it reached last, or on its way to the
            // one after the stops it has reached.
            Some(train) => match train.stops.last() {
                Some(last) if last.departure.is_none() => format!("AT {}", last.station),
                _ => match train.schedule.stops.get(train.stops.len()) {
                    Some(next) => format!("NEXT {}", next.station.label),
                    None => end.map_or_else(|| "RUNNING".to_string(), at),
                },
            },
            // Between two trips, for the tick after one ends: the trip
            // ended at the final stop.
            None => end.map_or_else(|| "RUNNING".to_string(), at),
        };
        Some(format!(
            "TRAIN {}: {status}",
            self.session.player_train_id()
        ))
    }

    /// The last order the session applied, in the panel's words (#313).
    fn last_order(&self) -> String {
        let orders = self.session.orders();
        let Some(last) = orders.last() else {
            return "LAST: NONE".to_string();
        };
        let text = match &last.order {
            SessionOrder::BuildStation { .. } => "BUILT A STATION".to_string(),
            SessionOrder::BuildTrackPath(_) => "LAID TRACK".to_string(),
            SessionOrder::BuyTrain { .. } => {
                format!("BOUGHT TRAIN {}", self.session.player_train_id())
            }
            SessionOrder::AssignSchedule { train, stops, .. } => {
                format!("DISPATCHED TRAIN {train} ({} STOPS)", stops.len())
            }
            SessionOrder::RemoveLastBuild => "UNDID THE LAST BUILD".to_string(),
            SessionOrder::SetHorizon { .. } => "SET THE HORIZON".to_string(),
        };
        format!("LAST: {text}")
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
            Tool::Select => Activity::default(),
            Tool::Train => {
                let consist = self
                    .session
                    .player_consist()
                    .cloned()
                    .unwrap_or_else(first_train);
                let mut lines = vec![format!(
                    "CONSIST: {} + {} CAR(S)",
                    consist.locomotive,
                    consist.cars.len()
                )];
                let picked = self.core.train().picked();
                let owned = self.player_train();
                lines.push(match (picked, owned) {
                    (Some(train), _) => format!("TRAIN {train}"),
                    (None, Some(train)) => format!("TRAIN {train}: NOT PICKED"),
                    (None, None) => "NO TRAIN: BUY ONE".to_string(),
                });
                let stops: Vec<String> = self
                    .core
                    .train()
                    .stops()
                    .iter()
                    .map(|station| short_label(&self.station_label(*station)))
                    .collect();
                lines.push(if stops.is_empty() {
                    "STOPS: NONE".to_string()
                } else {
                    format!("STOPS: {}", stops.join(" > "))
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
                            Ok(()) => lines.push("READY TO DISPATCH".to_string()),
                            Err(refusal) => {
                                lines.push(format!("REFUSED: {}", refusal.name()));
                                next = Some(dispatch_next(&refusal).to_string());
                            }
                        }
                    }
                    None => match owned {
                        Some(train) => {
                            lines.push(format!("BUY ANOTHER TRAIN, OR PICK TRAIN {train}"))
                        }
                        None => lines.push("BUY A TRAIN TO START".to_string()),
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
                    cost: None,
                }
            }
            Tool::Station => {
                let mut lines = vec![format!(
                    "HEADING {} DEG",
                    (f64::from(self.core.station_step()) * STATION_HEADING_STEP_DEGREES).round()
                )];
                let (notice, next) = match self.station_preview() {
                    Some(preview) => {
                        lines.push(if preview.serves.is_empty() {
                            "SERVES NO TOWN".to_string()
                        } else {
                            format!("SERVES {}", preview.serves.join(", "))
                        });
                        (
                            preview
                                .refusal
                                .as_ref()
                                .map(|refusal| refusal.name().to_string()),
                            preview
                                .refusal
                                .as_ref()
                                .map(|refusal| station_next(refusal).to_string()),
                        )
                    }
                    None => {
                        lines.push("POINT AT THE MAP TO CHOOSE A SITE".to_string());
                        (None, None)
                    }
                };
                Activity {
                    lines,
                    notice,
                    next,
                    cost: None,
                }
            }
            Tool::Track => {
                let mut lines = vec![match self.core.track().draft() {
                    Some(draft) => format!("{} POINT(S) LAID", draft.points.len()),
                    None => "CLICK TO START A PATH".to_string(),
                }];
                let (notice, next) = match self.track_preview() {
                    Some(preview) => {
                        lines.push(format!("SNAP: {}", end_name(preview.end)));
                        if let Some((percent, band)) = preview.grade {
                            lines.push(format!("GRADE {percent:.1}% {band:?}"));
                        }
                        (
                            preview
                                .refusal
                                .as_ref()
                                .map(|refusal| refusal.name().to_string()),
                            preview
                                .refusal
                                .as_ref()
                                .map(|refusal| track_next(refusal).to_string()),
                        )
                    }
                    None => {
                        lines.push("SNAP: -".to_string());
                        (None, None)
                    }
                };
                Activity {
                    lines,
                    notice,
                    next,
                    cost: None,
                }
            }
        }
    }

    /// What the window's controls show about the session (#310, #311):
    /// the selected tool, the view, the date (or the tick and month of a
    /// session with no calendar), the scenario's name, the objective, the
    /// outcome, the message and the outline of the ground the viewport
    /// shows. `paused` is the window's clock.
    pub fn chrome_state(&mut self, paused: bool) -> ChromeState {
        let key = (*self.core.view(), self.projection);
        if self.outline_key != Some(key) {
            self.outline = self.view_outline();
            self.outline_key = Some(key);
        }
        let session = &self.session;
        ChromeState {
            tool: self.core.tool(),
            projection: self.projection,
            paused,
            date: Some(match session.date() {
                Some(date) => date.to_string(),
                None => format!("tick {} month {}", session.tick(), session.month()),
            }),
            scenario: session
                .objective()
                .map(|_| session.world().map_name.clone()),
            objective: session.objective().map(|objective| {
                format!(
                    "connect {} and {}",
                    objective.cities[0], objective.cities[1]
                )
            }),
            medals: session
                .objective()
                .map(|objective| {
                    vec![
                        format!("gold by {}", objective.gold),
                        format!("silver by {}", objective.silver),
                        format!("bronze by {}", objective.bronze),
                    ]
                })
                .unwrap_or_default(),
            outcome: session.objective().map(|_| session.outcome().describe()),
            outcome_title: session.objective().and_then(|_| match session.outcome() {
                engine::session::Outcome::Pending => None,
                engine::session::Outcome::Medal { medal, .. } => {
                    Some(format!("{} medal", medal.name()))
                }
                engine::session::Outcome::Lost { .. } => Some("the scenario is lost".to_string()),
            }),
            files: self.sink.as_ref().map(|sink| Files {
                kept_in: sink.kept_in(),
                status: self.kept.label(),
                ok: self.kept.ok(),
            }),
            message: self.message(),
            footprint: self.outline.clone(),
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
                f64::from(self.core.view().yaw()) * 360.0 / f64::from(client_core::view::YAW_STEPS),
                client_core::view::PITCH_DEGREES[self.core.view().pitch() as usize]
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
        let mut input = scene_input(&self.session, &self.saved);
        if let Some(draft) = self.core.track().draft() {
            let mut points = draft.points.clone();
            if let Some(at) = self.pointer {
                if points.last() != Some(&at) {
                    points.push(at);
                }
            }
            if points.len() >= 2 {
                let grades = segment_grades(&points, &self.session.track_world());
                input.player_track.push(PlayerPathInput {
                    path: self.session.network().paths().len(),
                    points,
                    grades,
                });
            }
        }
        // The trains the models cover in full take the original's own
        // lengths, coupled; then every model is placed.
        let trains = self.covered();
        for train in &mut input.trains {
            if let Some((_, models)) = trains.iter().find(|(id, _)| *id == train.id) {
                train.lengths = models.iter().filter_map(|model| model.length()).collect();
            }
        }
        input.models = self.placed(&input, &trains);
        scene::build(&input)
    }

    /// The model of every vehicle of each train in the session that the
    /// assets cover in full — the locomotive by its name, each car by its
    /// display name, each with its couplers — beside the train's id. A
    /// train with a vehicle the installation has no model for is left out
    /// and keeps the declared geometry. None without assets.
    fn covered(&self) -> Vec<(usize, Vec<Rc<VehicleModel>>)> {
        let Some(assets) = &self.assets else {
            return Vec::new();
        };
        let mut trains = Vec::new();
        for (id, train) in [
            (self.session.player_train_id(), self.session.player_train()),
            (COMPETITOR_TRAIN_ID, self.session.competitor_train()),
        ] {
            let Some(train) = train else {
                continue;
            };
            let found = (|| {
                let mut models = vec![assets.vehicle(&train.consist.locomotive)?];
                for car in &train.consist.cars {
                    models.push(assets.vehicle(car)?);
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
    /// percentage and its declared band, for the title: the number is the
    /// channel that is not colour.
    pub fn draft_grade(&self) -> Option<(f64, GradeBand)> {
        let draft = self.core.track().draft()?;
        let mut points = draft.points.clone();
        if let Some(at) = self.pointer {
            if points.last() != Some(&at) {
                points.push(at);
            }
        }
        let steepest = segment_grades(&points, &self.session.track_world())
            .into_iter()
            .fold(None, |most: Option<f64>, grade| {
                Some(most.map_or(grade, |m| m.max(grade)))
            })?;
        Some((steepest * 100.0, grade_band(steepest)))
    }

    /// The frame the window shows now, through the one drawing path of
    /// the current view.
    pub fn frame(&self) -> Result<Frame, ViewError> {
        let view = self.core.view();
        let mut frame = draw_in(
            &self.scene(),
            view,
            self.projection,
            self.width,
            self.height,
        )?;
        if let Some(objective) = self.session.objective() {
            for name in &objective.cities {
                let Some(place) = self
                    .session
                    .places()
                    .iter()
                    .find(|place| &place.name == name)
                else {
                    continue;
                };
                let [x, y] = match self.projection {
                    Projection::Planar => {
                        let (x, y) =
                            crate::world_to_screen(view, self.width, self.height, place.at);
                        [f64::from(x), f64::from(y)]
                    }
                    Projection::ThreeD => {
                        let Some(terrain) = self.terrain() else {
                            continue;
                        };
                        let [x, z] = place.at;
                        let Some(height) = raster3d::ground_at(terrain, x, z) else {
                            continue;
                        };
                        let [x, z] = scene::fixed_point(place.at);
                        let height = (height * scene::HEIGHT_FIXED_PER_UNIT as f64).round() as i64;
                        let (x, y) = self
                            .camera()
                            .map_err(ViewError::Camera)?
                            .pixel([x, height, z]);
                        [x, y]
                    }
                };
                crate::landmarks::draw(&mut frame, name, x.round() as i64, y.round() as i64);
            }
        }
        self.draw_previews(&mut frame);
        Ok(frame)
    }
}
