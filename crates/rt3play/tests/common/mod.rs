//! What the window tests share: a synthetic scenario session, and a
//! window of the baseline size driven as `rt3play`'s window drives it —
//! the controls take their clicks, the world sees what is left, and the
//! clock steps the session.

#![allow(dead_code)]

use client_core::session_scene::SavedTrack;
use client_core::view::ViewState;
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::session::{Objective, Place, Session, SessionRules};
use engine::track::{Footprint, Provenance, TrackSite};
use engine::world::World;
use rt3_kit::terrain::HeightGrid;
use rt3play::chrome::{Chrome, Control, Rect, Routed};
use rt3play::clock::SessionClock;
use rt3play::{PointerState, Poll, Projection, SessionHost};

pub const WIDTH: u32 = 800;
pub const HEIGHT: u32 = 600;
/// A pixel of the world, in the window: the middle of the viewport.
pub const WORLD: (f32, f32) = (300.0, 300.0);

/// A 40 × 40 land grid at height 10 with two towns and the objective of
/// connecting them, as a scenario start with no track, station or train.
/// One cell is water and one house stands away from the towns, so the
/// tools have something to refuse.
pub fn session() -> Session {
    let size = 40;
    let mut heights = vec![10.0; size * size];
    heights[20 * size + 14] = 0.0;
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: size,
            cols: size,
            heights,
            nan_cells: 0,
            zero_cells: 1,
        },
        city_records: 2,
        building_records: 1,
        cargo: Vec::new(),
    };
    Session::from_map(
        world,
        1840,
        SessionRules {
            ticks_per_month: 50,
            months: 24,
            seed: 1,
            company: CompanyRules::default(),
            policy: CompetitorPolicy::default(),
        },
    )
    .expect("a map start")
    .with_track_site(TrackSite {
        footprints: vec![Footprint {
            slot: 3,
            building_type: "House".to_string(),
            provenance: Provenance::Declared,
            polygon: engine::site::rectangle([1450.0, 2300.0], 0.0, [46.0, 46.0]),
        }],
        stations: Vec::new(),
    })
    .expect("site")
    .with_places(vec![
        Place {
            name: "Westville".to_string(),
            at: [1000.0, 1450.0],
        },
        Place {
            name: "Eastburg".to_string(),
            at: [1900.0, 1450.0],
        },
    ])
    .expect("places")
    .with_objective(Objective {
        cities: ["Westville".to_string(), "Eastburg".to_string()],
        gold: 1841,
        silver: 1842,
        bronze: 1843,
    })
    .expect("objective")
}

/// The water cell of the session's map, as a world point.
pub const WATER: [f64; 2] = [14.0 * 92.0 + 20.0, 20.0 * 92.0 + 20.0];
/// The house of the session's map, as a world point.
pub const HOUSE: [f64; 2] = [1450.0, 2300.0];

pub fn pointer(position: Option<(f32, f32)>, primary: bool, wheel: f32, t_ms: u64) -> Poll {
    Poll {
        pointer: PointerState {
            position,
            primary,
            wheel,
            ..PointerState::default()
        },
        keys: Vec::new(),
        t_ms,
    }
}

/// A window of the baseline size: its controls, the session host drawing
/// the viewport between them, and the live clock.
pub struct Window {
    pub chrome: Chrome,
    pub host: SessionHost,
    pub clock: SessionClock,
}

impl Window {
    pub fn new() -> Window {
        Window::in_view(Projection::ThreeD)
    }

    pub fn in_view(projection: Projection) -> Window {
        let mut chrome = Chrome::new(WIDTH, HEIGHT);
        let viewport = chrome.viewport();
        let host = SessionHost::new(
            session(),
            SavedTrack::new(Vec::new()),
            ViewState::new([1840.0, 1840.0], 1),
            viewport.w as u32,
            viewport.h as u32,
        )
        .with_projection(projection);
        chrome.show_map(host.terrain(), &host.objective_towns());
        let clock = SessionClock::new(500, host.session().objective().is_some());
        Window {
            chrome,
            host,
            clock,
        }
    }

    /// A fresh objective scenario as the window opens it: paused, with
    /// its briefing shown.
    pub fn opened() -> Window {
        let mut window = Window::new();
        window.chrome.open_briefing();
        window
    }

    /// One poll of the window: the controls take their clicks, the world
    /// sees what is left, and the clock steps the session.
    pub fn poll(&mut self, poll: &Poll) -> Routed {
        self.chrome.set_tool(self.host.core().tool());
        let routed = self.chrome.route(poll);
        self.host.poll(&routed.world);
        for control in &routed.clicks {
            control.apply(&mut self.host, &mut self.clock, &mut self.chrome, poll.t_ms);
        }
        if let Some(point) = routed.overview {
            self.chrome.navigate(point, &mut self.host);
        }
        let due = self.clock.due(poll.t_ms);
        if due > 0 {
            self.host.advance(due);
        }
        routed
    }

    /// A click as two polls: the press, then the release 40 ms later.
    pub fn click(&mut self, at: (f32, f32), t_ms: u64) -> Routed {
        let pressed = self.poll(&pointer(Some(at), true, 0.0, t_ms));
        assert!(pressed.clicks.is_empty(), "a press is not a click");
        self.poll(&pointer(Some(at), false, 0.0, t_ms + 40))
    }

    /// A click on a control, at its middle.
    pub fn click_control(&mut self, control: Control, t_ms: u64) -> Routed {
        let (x, y) = self.chrome.rect_of(control).expect("a control").centre();
        self.click((x as f32, y as f32), t_ms)
    }

    /// The window's pause key, which the window answers itself.
    pub fn pause_key(&mut self, t_ms: u64) {
        self.clock.toggle(t_ms);
    }

    /// The frame the window shows.
    pub fn frame(&mut self) -> raster2d::Frame {
        let state = self.host.chrome_state(self.clock.paused());
        self.chrome
            .compose(&self.host.frame().expect("drawable"), &state)
    }
}

/// The rectangle of a control.
pub fn rect_of(chrome: &Chrome, control: Control) -> Rect {
    chrome.rect_of(control).expect("a control")
}

/// The pointer out of the window, so that no control is hovered and no
/// tool draws a preview.
pub fn settle(window: &mut Window, t_ms: u64) {
    window.poll(&pointer(None, false, 0.0, t_ms));
}
