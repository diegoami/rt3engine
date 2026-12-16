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

use client_core::input::InputEvent;
use client_core::scene::{self, PlayerPathInput, Scene};
use client_core::session_scene::{scene_input, segment_grades, SavedTrack};
use client_core::view::ViewState;
use client_core::{ClientCore, Tool, WorldPoint};
use engine::session::{Refusal as SessionRefusal, Session, SessionOrder, StationPlace, TimedOrder};
use engine::track::{grade_band, GradeBand};

use crate::{draw_in, ground, key_event, HostKey, Poll, Projection, Translator, ViewError};
use client_core::scene::TerrainLayer;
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
}

/// A client action that was refused or could not be saved.
#[derive(Debug, Clone, PartialEq)]
pub enum ActionError {
    Refused(SessionRefusal),
    NotSaved(String),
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
    /// How many of the core's drafts the session has been given.
    applied: usize,
    /// The last order the session refused after the core drafted it, until
    /// the next order it accepts.
    session_refusal: Option<SessionRefusal>,
    /// Where orders are kept, if anywhere.
    sink: Option<Box<dyn OrderSink>>,
    /// The last failure to keep an order or a save, until the next success.
    storage_error: Option<String>,
    /// The world point under the pointer as of the last poll, for the
    /// rubber band of a draft.
    pointer: Option<WorldPoint>,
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
            applied: 0,
            session_refusal: None,
            sink: None,
            storage_error: None,
            pointer: None,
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

    /// Makes the session's current tick durable (save and quit). Without a
    /// sink there is nothing to save to and it succeeds.
    pub fn save(&mut self) -> Result<(), String> {
        let Some(sink) = self.sink.as_mut() else {
            return Ok(());
        };
        match sink.save(&self.session) {
            Ok(()) => {
                self.storage_error = None;
                Ok(())
            }
            Err(error) => {
                self.storage_error = Some(error.clone());
                Err(error)
            }
        }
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
                    HostKey::Undo | HostKey::Tool(_) | HostKey::ToggleView => {
                        pending.push(Pending::Key(key))
                    }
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
                Pending::Key(HostKey::ToggleView) => {
                    self.toggle_view();
                }
                Pending::Key(_) => {}
                Pending::Event(event) => self.input(event),
            }
        }
    }

    /// Feeds one input event to the core over the session's track world and
    /// applies what it drafts.
    pub fn input(&mut self, event: InputEvent) {
        self.core.input(event, &self.session.track_world());
        let _ = self.flush();
    }

    pub fn select_tool(&mut self, tool: Tool) {
        self.core.select_tool(tool);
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
        let consist = self.session.player_consist().clone();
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
        Ok(())
    }

    fn fail_to_keep(&mut self, error: String) -> ActionError {
        self.storage_error = Some(error.clone());
        ActionError::NotSaved(error)
    }

    /// The message area (S12): a failure to keep the session, else why the
    /// last action was refused, by the session if it refused a draft the
    /// core made, else by the core. Declared wording until the original's
    /// strings are mapped (M9 gap G10).
    pub fn message(&self) -> Option<String> {
        if let Some(error) = &self.storage_error {
            return Some(format!("Not saved: {error}"));
        }
        if let Some(refusal) = &self.session_refusal {
            return Some(format!("The session refused the order: {refusal:?}"));
        }
        self.core
            .last_refusal()
            .map(|refusal| format!("Refused: {refusal:?}"))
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
        if let Some(message) = self.message() {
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
        scene::build(&input)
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
        draw_in(
            &self.scene(),
            self.core.view(),
            self.projection,
            self.width,
            self.height,
        )
    }
}
