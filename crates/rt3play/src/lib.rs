//! `rt3play`'s window-free half (milestone 9 claim C4, slice 4, #196): what
//! a window host does between the operating system and the client core,
//! with no window, graphics or clock of its own, so it is tested without a
//! display.
//!
//! - [`Poll`] is what the window reports once a frame: the pointer, the
//!   keys pressed and the host's clock in milliseconds.
//! - [`Translator`] turns successive polls into the core's
//!   [`InputEvent`]s (design section 4, *Input events* and *Default
//!   bindings*): pointer presses and releases, moves, the wheel as `Zoom`,
//!   a drag as `Pan`, arrow keys as `Pan`, `+`/`-` as `Zoom`.
//! - [`camera`] and [`screen_to_world`] are the one mapping between the
//!   pixels of the frame and the world, the inverse of `raster2d`'s
//!   projection (north up: larger `z` is higher on the screen).
//! - [`pixels`] converts a `raster2d` frame to the `0RGB` words a window
//!   blits.
//!
//! The window is not hash-checked (C4). It draws the same integer frame the
//! offscreen command hashes, so [`pixels`] is checked against that frame
//! and the live view at a scenario's own view draws the golden frame.

use client_core::input::{Button, InputEvent, Key, Mods};
use client_core::view::ViewState;
use client_core::{Tool, WorldPoint};
use raster2d::{Camera, CameraError, Frame};

pub mod host;
pub mod store;
pub use host::{ActionError, OrderSink, SessionHost};

/// How far an arrow key moves the view, in frame pixels.
pub const ARROW_STEP_PX: f64 = 32.0;

/// The pointer's identity in the core's events: a mouse is one pointer.
pub const MOUSE: u32 = 0;

/// The pointer as the window reports it for one poll.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PointerState {
    /// Position in frame pixels from the top-left, `None` while the pointer
    /// is outside the window.
    pub position: Option<(f32, f32)>,
    pub primary: bool,
    pub middle: bool,
    pub secondary: bool,
    /// Wheel movement since the last poll; positive is away from the user
    /// (zoom in).
    pub wheel: f32,
}

/// A key the host reports as pressed since the last poll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostKey {
    Left,
    Right,
    Up,
    Down,
    Plus,
    Minus,
    Enter,
    Escape,
    /// The host's undo binding (`Ctrl+Z`): the core's `undo`, not an event.
    Undo,
    /// A tool button or key: [`SessionHost`] selects the tool.
    Tool(Tool),
    Other(u32),
}

/// One poll of the window.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Poll {
    pub pointer: PointerState,
    /// Keys pressed since the last poll, in order.
    pub keys: Vec<HostKey>,
    /// The host's clock, in milliseconds.
    pub t_ms: u64,
}

/// The camera that draws `view` into a frame of `width` × `height` pixels.
pub fn camera(view: &ViewState, width: u32, height: u32) -> Result<Camera, CameraError> {
    Camera::new(view.centre(), view.px_per_cell(), width, height)
}

/// The frame pixel under a world point: the inverse of [`screen_to_world`].
pub fn world_to_screen(view: &ViewState, width: u32, height: u32, point: WorldPoint) -> (f32, f32) {
    let per_px = view.world_per_px();
    let centre = view.centre();
    (
        ((point[0] - centre[0]) / per_px + f64::from(width) / 2.0) as f32,
        (f64::from(height) / 2.0 - (point[1] - centre[1]) / per_px) as f32,
    )
}

/// The world point under a frame pixel (`x` right, `y` down, from the
/// top-left): the inverse of `raster2d`'s projection, north up.
pub fn screen_to_world(view: &ViewState, width: u32, height: u32, x: f64, y: f64) -> WorldPoint {
    let per_px = view.world_per_px();
    let centre = view.centre();
    [
        centre[0] + (x - f64::from(width) / 2.0) * per_px,
        centre[1] - (y - f64::from(height) / 2.0) * per_px,
    ]
}

/// A reason the live view cannot be set up or drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewError {
    /// The scenario's zoom is not one of the view's levels.
    Zoom(u32),
    /// The frame or zoom cannot be drawn.
    Camera(CameraError),
}

impl std::fmt::Display for ViewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ViewError::Zoom(px) => write!(f, "{px} px per cell is not a zoom level of the view"),
            ViewError::Camera(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ViewError {}

/// The view a scenario opens at: its centre at its zoom.
pub fn view_for(view: &client_core::scenario::ScenarioView) -> Result<ViewState, ViewError> {
    ViewState::at(view.centre, view.px_per_cell).ok_or(ViewError::Zoom(view.px_per_cell))
}

/// Draws the scene as the window shows it: through [`camera`], with
/// `raster2d`, the same integer path the offscreen command hashes.
pub fn draw(
    scene: &client_core::scene::Scene,
    view: &ViewState,
    width: u32,
    height: u32,
) -> Result<Frame, ViewError> {
    let camera = camera(view, width, height).map_err(ViewError::Camera)?;
    Ok(raster2d::render(scene, &camera))
}

/// Draws the scene as the 3D view shows it: through the orthographic
/// camera over the same view state, at yaw step `yaw` and pitch preset
/// `pitch`, with `raster3d`. It is the same integer path `rt3ctl render
/// --3d` hashes.
pub fn draw_3d(
    scene: &client_core::scene::Scene,
    view: &ViewState,
    yaw: u8,
    pitch: u8,
    width: u32,
    height: u32,
) -> Result<Frame, ViewError> {
    let camera =
        raster3d::Camera3::new(view, yaw, pitch, width, height).map_err(ViewError::Camera)?;
    Ok(raster3d::render(scene, &camera))
}

/// Applies an event's effect on the view: `Zoom` and `Pan`, the only ones a
/// view-only host has a use for. Every other event is for the tools, which
/// need a session (C5) and are not in this slice.
pub fn apply_to_view(view: &mut ViewState, event: &InputEvent) {
    match *event {
        InputEvent::Zoom {
            steps,
            anchor_world,
        } => view.zoom(steps, anchor_world),
        InputEvent::Pan { dx_world, dz_world } => view.pan(dx_world, dz_world),
        _ => {}
    }
}

/// Turns polls into input events.
#[derive(Debug, Clone, Default)]
pub struct Translator {
    previous: PointerState,
}

impl Translator {
    pub fn new() -> Translator {
        Translator::default()
    }

    /// The events of one poll, in order: keys, then the pointer's moves,
    /// presses and releases, then the wheel. Positions are mapped through
    /// `view` as it is now; apply the events (see [`apply_to_view`]) after
    /// this call, so one poll never maps with a view an earlier event of the
    /// same poll changed.
    ///
    /// A drag with the primary or the middle button held pans so the world
    /// point grabbed stays under the pointer (design section 4: "drag in
    /// Select"). The press and release are reported as well, as the core's
    /// recogniser needs them to tell a click from a drag.
    pub fn poll(
        &mut self,
        view: &ViewState,
        width: u32,
        height: u32,
        poll: &Poll,
    ) -> Vec<InputEvent> {
        let mut events = Vec::new();
        let now = poll.pointer;
        let before = self.previous;
        let world = |position: (f32, f32)| {
            screen_to_world(
                view,
                width,
                height,
                f64::from(position.0),
                f64::from(position.1),
            )
        };

        for key in &poll.keys {
            if let Some(event) = key_event(*key, view, width, height) {
                events.push(event);
            }
        }

        if let (Some(position), Some(last)) = (now.position, before.position) {
            if position != last {
                events.push(InputEvent::PointerMove {
                    id: MOUSE,
                    world: world(position),
                    t_ms: poll.t_ms,
                });
                if (before.primary && now.primary) || (before.middle && now.middle) {
                    let per_px = view.world_per_px();
                    events.push(InputEvent::Pan {
                        dx_world: f64::from(position.0 - last.0) * per_px,
                        dz_world: -f64::from(position.1 - last.1) * per_px,
                    });
                }
            }
        }
        if let Some(position) = now.position {
            for (down, was, button) in [
                (now.primary, before.primary, Button::Primary),
                (now.middle, before.middle, Button::Middle),
                (now.secondary, before.secondary, Button::Secondary),
            ] {
                if down && !was {
                    events.push(InputEvent::PointerDown {
                        id: MOUSE,
                        world: world(position),
                        button,
                        t_ms: poll.t_ms,
                    });
                }
            }
        }
        if let Some(position) = now.position.or(before.position) {
            for (down, was) in [
                (now.primary, before.primary),
                (now.middle, before.middle),
                (now.secondary, before.secondary),
            ] {
                if !down && was {
                    events.push(InputEvent::PointerUp {
                        id: MOUSE,
                        world: world(position),
                        t_ms: poll.t_ms,
                    });
                }
            }
        }
        if now.wheel != 0.0 && now.wheel.is_finite() {
            if let Some(position) = now.position {
                events.push(InputEvent::Zoom {
                    steps: if now.wheel > 0.0 { 1 } else { -1 },
                    anchor_world: world(position),
                });
            }
        }

        self.previous = PointerState { wheel: 0.0, ..now };
        events
    }
}

fn key_event(key: HostKey, view: &ViewState, width: u32, height: u32) -> Option<InputEvent> {
    let step = ARROW_STEP_PX * view.world_per_px();
    let centre = screen_to_world(
        view,
        width,
        height,
        f64::from(width) / 2.0,
        f64::from(height) / 2.0,
    );
    // An arrow moves the view that way, so the content moves the other way:
    // `Pan` is the content's movement.
    Some(match key {
        HostKey::Left => InputEvent::Pan {
            dx_world: step,
            dz_world: 0.0,
        },
        HostKey::Right => InputEvent::Pan {
            dx_world: -step,
            dz_world: 0.0,
        },
        HostKey::Up => InputEvent::Pan {
            dx_world: 0.0,
            dz_world: -step,
        },
        HostKey::Down => InputEvent::Pan {
            dx_world: 0.0,
            dz_world: step,
        },
        HostKey::Plus => InputEvent::Zoom {
            steps: 1,
            anchor_world: centre,
        },
        HostKey::Minus => InputEvent::Zoom {
            steps: -1,
            anchor_world: centre,
        },
        HostKey::Enter => InputEvent::Key {
            key: Key::Enter,
            mods: Mods::default(),
        },
        HostKey::Escape => InputEvent::Key {
            key: Key::Escape,
            mods: Mods::default(),
        },
        // The session host answers these itself; the core has no event for them.
        HostKey::Undo | HostKey::Tool(_) => return None,
        HostKey::Other(code) => InputEvent::Key {
            key: Key::Other(code),
            mods: Mods::default(),
        },
    })
}

/// The frame as the `0RGB` words a window blits: `0x00RRGGBB`, row-major
/// from the top-left, the frame's alpha dropped (it is opaque).
pub fn pixels(frame: &Frame) -> Vec<u32> {
    frame
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| (u32::from(pixel[0]) << 16) | (u32::from(pixel[1]) << 8) | u32::from(pixel[2]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> ViewState {
        ViewState::new([1000.0, 1500.0], 2)
    }

    fn at(x: f32, y: f32) -> PointerState {
        PointerState {
            position: Some((x, y)),
            ..PointerState::default()
        }
    }

    #[test]
    fn screen_to_world_inverts_the_rasteriser_projection() {
        let mut view = view();
        for zoom in [0, 1, 1, 1] {
            view.zoom(zoom, [1000.0, 1500.0]);
            let camera = camera(&view, 800, 600).expect("drawable");
            // The frame's centre pixel is the view's centre.
            assert_eq!(
                screen_to_world(&view, 800, 600, 400.0, 300.0),
                view.centre()
            );
            // A world point projects to a subpixel, and that pixel maps back
            // to within a pixel of the point.
            let target = [view.centre()[0] + 100.0, view.centre()[1] + 70.0];
            let fixed = client_core::scene::fixed_point(target);
            let [sx, sy] = camera.project(fixed);
            let back = screen_to_world(
                &view,
                800,
                600,
                sx as f64 / raster2d::SUB as f64,
                sy as f64 / raster2d::SUB as f64,
            );
            let tolerance = view.world_per_px();
            assert!(
                (back[0] - target[0]).abs() <= tolerance
                    && (back[1] - target[1]).abs() <= tolerance,
                "{target:?} came back as {back:?} at {} px per cell",
                view.px_per_cell()
            );
        }
    }

    #[test]
    fn north_is_up_on_the_screen() {
        let view = view();
        let above = screen_to_world(&view, 800, 600, 400.0, 100.0);
        let below = screen_to_world(&view, 800, 600, 400.0, 500.0);
        assert!(above[1] > view.centre()[1] && below[1] < view.centre()[1]);
    }

    #[test]
    fn the_wheel_zooms_about_the_pointer() {
        let mut view = view();
        let mut translator = Translator::new();
        let mut poll = Poll {
            pointer: at(600.0, 200.0),
            ..Poll::default()
        };
        translator.poll(&view, 800, 600, &poll);
        let grabbed = screen_to_world(&view, 800, 600, 600.0, 200.0);
        poll.pointer.wheel = 1.0;
        let events = translator.poll(&view, 800, 600, &poll);
        let zooms: Vec<_> = events
            .iter()
            .filter(|event| matches!(event, InputEvent::Zoom { .. }))
            .collect();
        assert_eq!(zooms.len(), 1, "{events:?}");
        let before = view.px_per_cell();
        for event in &events {
            apply_to_view(&mut view, event);
        }
        assert!(view.px_per_cell() > before, "wheel up zooms in");
        // The point under the pointer is still under the pointer.
        let after = screen_to_world(&view, 800, 600, 600.0, 200.0);
        assert!(
            (after[0] - grabbed[0]).abs() < 1e-6 && (after[1] - grabbed[1]).abs() < 1e-6,
            "{grabbed:?} -> {after:?}"
        );
        // Wheel down zooms out; no wheel does nothing; a wheel outside the
        // window does nothing.
        poll.pointer.wheel = -1.0;
        let events = translator.poll(&view, 800, 600, &poll);
        assert!(events
            .iter()
            .any(|event| matches!(event, InputEvent::Zoom { steps: -1, .. })));
        poll.pointer.wheel = 0.0;
        assert!(!translator
            .poll(&view, 800, 600, &poll)
            .iter()
            .any(|event| matches!(event, InputEvent::Zoom { .. })));
        poll.pointer = PointerState {
            position: None,
            wheel: 1.0,
            ..PointerState::default()
        };
        assert!(translator.poll(&view, 800, 600, &poll).is_empty());
    }

    fn drag(button: fn(&mut PointerState)) {
        let mut view = view();
        let mut translator = Translator::new();
        let mut poll = Poll {
            pointer: at(300.0, 300.0),
            ..Poll::default()
        };
        translator.poll(&view, 800, 600, &poll);
        button(&mut poll.pointer);
        let press = translator.poll(&view, 800, 600, &poll);
        assert!(press
            .iter()
            .any(|event| matches!(event, InputEvent::PointerDown { .. })));
        let grabbed = screen_to_world(&view, 800, 600, 300.0, 300.0);
        poll.pointer.position = Some((380.0, 260.0));
        poll.t_ms = 50;
        let events = translator.poll(&view, 800, 600, &poll);
        assert!(events
            .iter()
            .any(|event| matches!(event, InputEvent::Pan { .. })));
        for event in &events {
            apply_to_view(&mut view, event);
        }
        // The world point grabbed is under the pointer's new position.
        let under = screen_to_world(&view, 800, 600, 380.0, 260.0);
        assert!(
            (under[0] - grabbed[0]).abs() < 1e-6 && (under[1] - grabbed[1]).abs() < 1e-6,
            "{grabbed:?} -> {under:?}"
        );
    }

    #[test]
    fn a_primary_drag_pans_so_the_grabbed_point_follows_the_pointer() {
        drag(|pointer| pointer.primary = true);
    }

    #[test]
    fn a_middle_drag_pans_the_same_way() {
        drag(|pointer| pointer.middle = true);
    }

    #[test]
    fn moving_with_no_button_held_does_not_pan() {
        let view = view();
        let mut translator = Translator::new();
        let mut poll = Poll {
            pointer: at(10.0, 10.0),
            ..Poll::default()
        };
        translator.poll(&view, 800, 600, &poll);
        poll.pointer = at(50.0, 90.0);
        let events = translator.poll(&view, 800, 600, &poll);
        assert!(events
            .iter()
            .all(|event| matches!(event, InputEvent::PointerMove { .. })));
        assert_eq!(events.len(), 1);
    }

    #[test]
    fn a_press_and_release_are_stamped_and_in_order() {
        let view = view();
        let mut translator = Translator::new();
        let mut poll = Poll {
            pointer: at(200.0, 100.0),
            ..Poll::default()
        };
        translator.poll(&view, 800, 600, &poll);
        poll.pointer.primary = true;
        poll.t_ms = 1000;
        let down = translator.poll(&view, 800, 600, &poll);
        poll.pointer.primary = false;
        poll.t_ms = 1040;
        let up = translator.poll(&view, 800, 600, &poll);
        let world = screen_to_world(&view, 800, 600, 200.0, 100.0);
        assert_eq!(
            down,
            vec![InputEvent::PointerDown {
                id: MOUSE,
                world,
                button: Button::Primary,
                t_ms: 1000
            }]
        );
        assert_eq!(
            up,
            vec![InputEvent::PointerUp {
                id: MOUSE,
                world,
                t_ms: 1040
            }]
        );
    }

    #[test]
    fn the_secondary_button_is_a_secondary_press() {
        let view = view();
        let mut translator = Translator::new();
        let mut poll = Poll {
            pointer: at(5.0, 5.0),
            ..Poll::default()
        };
        translator.poll(&view, 800, 600, &poll);
        poll.pointer.secondary = true;
        let events = translator.poll(&view, 800, 600, &poll);
        assert!(matches!(
            events[..],
            [InputEvent::PointerDown {
                button: Button::Secondary,
                ..
            }]
        ));
    }

    #[test]
    fn arrow_keys_move_the_view_that_way() {
        let mut view = view();
        let mut translator = Translator::new();
        let start = view.centre();
        let mut press = |view: &mut ViewState, key| {
            let poll = Poll {
                keys: vec![key],
                ..Poll::default()
            };
            for event in translator.poll(view, 800, 600, &poll) {
                apply_to_view(view, &event);
            }
            view.centre()
        };
        let right = press(&mut view, HostKey::Right);
        assert!(right[0] > start[0] && right[1] == start[1]);
        let left = press(&mut view, HostKey::Left);
        assert_eq!(left, start);
        let up = press(&mut view, HostKey::Up);
        assert!(up[1] > start[1], "north is up");
        let down = press(&mut view, HostKey::Down);
        assert_eq!(down, start);
        // One press is ARROW_STEP_PX of the frame.
        let moved = press(&mut view, HostKey::Right)[0] - start[0];
        assert!((moved - ARROW_STEP_PX * view.world_per_px()).abs() < 1e-9);
    }

    #[test]
    fn plus_and_minus_zoom_about_the_view_centre() {
        let mut view = view();
        let mut translator = Translator::new();
        let centre = view.centre();
        let plus = Poll {
            keys: vec![HostKey::Plus],
            ..Poll::default()
        };
        for event in translator.poll(&view, 800, 600, &plus) {
            apply_to_view(&mut view, &event);
        }
        assert_eq!(view.px_per_cell(), 64);
        assert_eq!(view.centre(), centre);
        let minus = Poll {
            keys: vec![HostKey::Minus],
            ..Poll::default()
        };
        for event in translator.poll(&view, 800, 600, &minus) {
            apply_to_view(&mut view, &event);
        }
        assert_eq!(view.px_per_cell(), 32);
    }

    #[test]
    fn enter_escape_and_other_keys_reach_the_core_as_keys() {
        let view = view();
        let mut translator = Translator::new();
        let poll = Poll {
            keys: vec![HostKey::Enter, HostKey::Escape, HostKey::Other(7)],
            ..Poll::default()
        };
        let events = translator.poll(&view, 800, 600, &poll);
        let keys: Vec<Key> = events
            .iter()
            .map(|event| match event {
                InputEvent::Key { key, .. } => *key,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(keys, [Key::Enter, Key::Escape, Key::Other(7)]);
        // A view-only host leaves them alone.
        let mut changed = view;
        for event in &events {
            apply_to_view(&mut changed, event);
        }
        assert_eq!(changed.centre(), view.centre());
    }

    #[test]
    fn a_non_finite_wheel_is_ignored() {
        let view = view();
        let mut translator = Translator::new();
        let mut poll = Poll {
            pointer: at(1.0, 1.0),
            ..Poll::default()
        };
        poll.pointer.wheel = f32::NAN;
        assert!(translator.poll(&view, 800, 600, &poll).is_empty());
    }

    #[test]
    fn pixels_pack_the_frame_as_0rgb() {
        let mut frame = Frame::new(2, 1, [1, 2, 3]);
        frame.rgba[4..8].copy_from_slice(&[0xAB, 0xCD, 0xEF, 255]);
        assert_eq!(pixels(&frame), [0x0001_0203, 0x00AB_CDEF]);
    }
}
