//! The presentation-free core of the rt3engine client (milestone 9, claim
//! C2; design in `docs/m9-client-ui.md`).
//!
//! It owns every decision a player's input passes through, with no
//! graphics, window, threads, wall clock or file access: the host supplies
//! input events already turned into world points, and their timestamps.
//! This first slice holds the click recogniser ([`input`]), the view state
//! ([`view`]) and the track tool with its draft validation ([`track`]),
//! joined by [`ClientCore`]. Declared rules and constants are recorded in
//! `docs/evidence/client-core-v1.md`.

pub mod input;
pub mod track;
pub mod view;

use input::{ClickRecogniser, Gesture, InputEvent};
use track::{BuildTrackPath, Outcome, Refusal, TrackTool, TrackWorld};
use view::ViewState;

/// A point in world units on the ground plane: `[x, z]`.
pub use engine::track::WorldPoint;

/// The active tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Track,
}

/// One order the core has produced, in the order produced. This slice
/// produces only track paths; the engine adopts them as session orders in a
/// later slice (C5).
#[derive(Debug, Clone, PartialEq)]
pub enum OrderDraft {
    BuildTrackPath(BuildTrackPath),
}

/// The client core: view state, the click recogniser, the tools and the
/// orders produced so far.
#[derive(Debug, Clone)]
pub struct ClientCore {
    view: ViewState,
    recogniser: ClickRecogniser,
    tool: Tool,
    track: TrackTool,
    orders: Vec<OrderDraft>,
    last_refusal: Option<Refusal>,
}

impl ClientCore {
    /// A core in the Select tool with the given view.
    pub fn new(view: ViewState) -> ClientCore {
        ClientCore {
            view,
            recogniser: ClickRecogniser::default(),
            tool: Tool::Select,
            track: TrackTool::default(),
            orders: Vec::new(),
            last_refusal: None,
        }
    }

    pub fn view(&self) -> &ViewState {
        &self.view
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// The orders produced so far, oldest first.
    pub fn orders(&self) -> &[OrderDraft] {
        &self.orders
    }

    /// The most recent refusal, for the message area (S13); cleared by the
    /// next order.
    pub fn last_refusal(&self) -> Option<&Refusal> {
        self.last_refusal.as_ref()
    }

    /// The track tool's state, for drawing the draft.
    pub fn track(&self) -> &TrackTool {
        &self.track
    }

    /// Switches tool. Changing tool drops the Track tool's draft and the
    /// recogniser's press and last click, so no gesture spans two tools.
    pub fn select_tool(&mut self, tool: Tool) {
        if tool != self.tool {
            self.track.cancel();
            self.recogniser = ClickRecogniser::default();
        }
        self.tool = tool;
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
            event => {
                let gesture = self.recogniser.feed(&event, self.view.world_per_px())?;
                self.gesture(gesture, world)
            }
        }
    }

    fn gesture(&mut self, gesture: Gesture, world: &dyn TrackWorld) -> Option<Outcome> {
        if self.tool != Tool::Track {
            return None;
        }
        let outcome = self
            .track
            .gesture(gesture, world, self.view.world_per_px())?;
        match &outcome {
            Outcome::Order(path) => {
                self.orders.push(OrderDraft::BuildTrackPath(path.clone()));
                self.last_refusal = None;
            }
            Outcome::Refused(refusal) => self.last_refusal = Some(refusal.clone()),
        }
        Some(outcome)
    }
}
