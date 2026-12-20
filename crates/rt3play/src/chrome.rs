//! The window's own controls around the world view (#310): a top bar with
//! the date, the clock and the view, a side panel with the tools, the
//! objective and the outcome, and a message bar.
//!
//! One [`Chrome`] lays the controls out for a window of a given size, and
//! that one layout is both drawn and hit-tested. [`Chrome::route`] turns
//! each poll of the window into the poll the world's host sees and the
//! controls the poll clicked:
//!
//! - the world's poll carries the same keys and time, and the pointer in
//!   the world's own pixels (the viewport's origin is the frame's);
//! - a gesture that begins on a control is the control's: the world sees
//!   nothing of it, and it clicks only when it ends over the control it
//!   began on;
//! - a gesture that begins in the world stays the world's when it crosses
//!   a control: over the control there is no world, so a press in flight
//!   is a drag and its release is never a click, and the wheel is the
//!   control's, not a zoom.
//!
//! The host treats a pointer outside its frame as over no world, in the
//! 2D view as in the 3D view.

use client_core::Tool;
use raster2d::{Frame, Rgb};

use crate::clock::SessionClock;
use crate::host::SessionHost;
use crate::text;
use crate::{PointerState, Poll, Projection};

/// The height of the top bar and of the message bar, and the width of the
/// side panel, in pixels. The world is drawn in what is left.
pub const TOP_H: i64 = 28;
pub const BOTTOM_H: i64 = 22;
pub const PANEL_W: i64 = 192;

const PAD: i64 = 8;
const BUTTON_H: i64 = 22;
const BUTTON_PAD: i64 = 8;
const BUTTON_GAP: i64 = 4;
/// The scale of the lettering: each dot of a glyph is two pixels square.
const TEXT: i64 = 2;
const GLYPH_H: i64 = 7 * TEXT;
const LINE_H: i64 = 18;
const HEADER_H: i64 = 12;
/// The room the date keeps in the top bar, so the controls after it do
/// not move from month to month: the longest month name and a year.
const DATE_W: i64 = 166;

const BAR: Rgb = [26, 30, 36];
const PANEL: Rgb = [32, 37, 44];
const MESSAGE_BAR: Rgb = [18, 20, 24];
const BORDER: Rgb = [12, 14, 18];
const BUTTON: Rgb = [58, 66, 78];
const HOVER: Rgb = [80, 90, 106];
const PRESSED: Rgb = [44, 50, 60];
const ACTIVE: Rgb = [212, 168, 72];
const INK: Rgb = [236, 232, 220];
const INK_ON_ACTIVE: Rgb = [24, 22, 16];
const MUTED: Rgb = [150, 156, 166];
const MESSAGE_INK: Rgb = [255, 222, 130];

/// A rectangle in window pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

impl Rect {
    pub fn right(&self) -> i64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i64 {
        self.y + self.h
    }

    /// Whether the pixel `(x, y)` is inside: the left and top edges are,
    /// the right and bottom edges are not.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x as f64
            && x < self.right() as f64
            && y >= self.y as f64
            && y < self.bottom() as f64
    }

    /// The middle of the rectangle, for a click that hits it.
    pub fn centre(&self) -> (f64, f64) {
        (
            self.x as f64 + self.w as f64 / 2.0,
            self.y as f64 + self.h as f64 / 2.0,
        )
    }
}

/// What a click on a control does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// Selects a tool (F1 to F4).
    Tool(Tool),
    /// Runs or pauses the clock (P).
    Clock { paused: bool },
    /// Shows the world in the 2D or the 3D view (V).
    View(Projection),
}

impl Control {
    /// The action a click performs, the one its key performs: the tool is
    /// selected, the clock is put in the state asked for, and the view is
    /// switched when it is not the one shown.
    pub fn apply(self, host: &mut SessionHost, clock: &mut SessionClock, now_ms: u64) {
        match self {
            Control::Tool(tool) => host.select_tool(tool),
            Control::Clock { paused } => clock.set_paused(paused, now_ms),
            Control::View(projection) => {
                if host.projection() != projection {
                    host.toggle_view();
                }
            }
        }
    }
}

/// What the controls show about the session and the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChromeState {
    /// The selected tool.
    pub tool: Tool,
    /// The view the world is shown in.
    pub projection: Projection,
    /// Whether the clock is paused.
    pub paused: bool,
    /// The date of the session, or its tick and month when it has none.
    pub date: Option<String>,
    /// The scenario's objective in words: the two cities to connect.
    pub objective: Option<String>,
    /// The scenario's deadlines, a medal and its year each.
    pub medals: Vec<String>,
    /// How the scenario stands.
    pub outcome: Option<String>,
    /// The message area's text.
    pub message: Option<String>,
}

impl Default for ChromeState {
    fn default() -> ChromeState {
        ChromeState {
            tool: Tool::Select,
            projection: Projection::Planar,
            paused: false,
            date: None,
            objective: None,
            medals: Vec::new(),
            outcome: None,
            message: None,
        }
    }
}

/// What one poll of the window comes to for the world and for the
/// controls.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Routed {
    /// The poll the world's host sees.
    pub world: Poll,
    /// The controls the poll clicked, in order.
    pub clicks: Vec<Control>,
}

/// One control in the layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Placed {
    control: Control,
    rect: Rect,
    label: &'static str,
    /// The key that reaches the same action.
    hint: &'static str,
}

/// The window's controls, laid out for one window size.
#[derive(Debug, Clone)]
pub struct Chrome {
    width: u32,
    height: u32,
    viewport: Rect,
    controls: Vec<Placed>,
    previous: PointerState,
    /// Whether the gesture in flight began on a control, and so is the
    /// control's and not the world's.
    captured: bool,
    /// The control a press began on, until it is released.
    pressed: Option<Control>,
    /// The control the pointer is over, when no gesture is in flight.
    hover: Option<Control>,
}

impl Chrome {
    /// The smallest window the controls fit in: the top bar's controls
    /// end at x = 398, and the world is kept at least 288 × 270.
    pub const MIN_WIDTH: u32 = 480;
    pub const MIN_HEIGHT: u32 = 320;

    /// The controls of a window of `width` × `height` pixels. The world's
    /// view is the viewport: the window less the top bar, the message bar
    /// and the side panel.
    pub fn new(width: u32, height: u32) -> Chrome {
        let (w, h) = (i64::from(width), i64::from(height));
        let viewport = Rect {
            x: 0,
            y: TOP_H,
            w: (w - PANEL_W).max(1),
            h: (h - TOP_H - BOTTOM_H).max(1),
        };
        let mut controls = Vec::new();
        let mut place =
            |control, x: i64, y: i64, w: i64, label: &'static str, hint: &'static str| {
                controls.push(Placed {
                    control,
                    rect: Rect {
                        x,
                        y,
                        w,
                        h: BUTTON_H,
                    },
                    label,
                    hint,
                });
            };
        // The top bar, after the room the date keeps: the clock, then the view.
        let mut x = PAD + DATE_W + 12;
        let y = (TOP_H - BUTTON_H) / 2;
        for (paused, label) in [(false, "RUN"), (true, "PAUSE")] {
            let w = text::width(label, TEXT) + 2 * BUTTON_PAD;
            place(Control::Clock { paused }, x, y, w, label, "P");
            x += w;
        }
        x += 12;
        for (projection, label) in [(Projection::Planar, "2D"), (Projection::ThreeD, "3D")] {
            let w = text::width(label, TEXT) + 2 * BUTTON_PAD;
            place(Control::View(projection), x, y, w, label, "V");
            x += w;
        }
        // The side panel: the tools, in the order of their keys.
        let panel_x = w - PANEL_W;
        let mut y = TOP_H + PAD + HEADER_H;
        for (tool, label, hint) in [
            (Tool::Select, "SELECT", "F1"),
            (Tool::Track, "TRACK", "F2"),
            (Tool::Train, "TRAIN", "F3"),
            (Tool::Station, "STATION", "F4"),
        ] {
            place(
                Control::Tool(tool),
                panel_x + PAD,
                y,
                PANEL_W - 2 * PAD,
                label,
                hint,
            );
            y += BUTTON_H + BUTTON_GAP;
        }
        Chrome {
            width,
            height,
            viewport,
            controls,
            previous: PointerState::default(),
            captured: false,
            pressed: None,
            hover: None,
        }
    }

    /// The window's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Where the world is drawn, and the size of the frame its host draws.
    pub fn viewport(&self) -> Rect {
        self.viewport
    }

    /// Every control with its rectangle, in the order they are laid out.
    pub fn controls(&self) -> impl Iterator<Item = (Control, Rect)> + '_ {
        self.controls
            .iter()
            .map(|placed| (placed.control, placed.rect))
    }

    /// The rectangle of one control.
    pub fn rect_of(&self, control: Control) -> Option<Rect> {
        self.controls
            .iter()
            .find(|placed| placed.control == control)
            .map(|placed| placed.rect)
    }

    /// The control under a window pixel, if any: the hit test of the
    /// layout that is drawn.
    pub fn control_at(&self, x: f64, y: f64) -> Option<Control> {
        self.controls
            .iter()
            .find(|placed| placed.rect.contains(x, y))
            .map(|placed| placed.control)
    }

    /// The control the pointer is over, as of the last poll.
    pub fn hover(&self) -> Option<Control> {
        self.hover
    }

    /// The control a press began on and has not been released from.
    pub fn pressed(&self) -> Option<Control> {
        self.pressed
    }

    /// What one poll of the window comes to (see the module's
    /// documentation): the poll the world's host sees, and the controls
    /// the poll clicked.
    pub fn route(&mut self, poll: &Poll) -> Routed {
        let now = poll.pointer;
        let before = self.previous;
        let over = now
            .position
            .and_then(|(x, y)| self.control_at(f64::from(x), f64::from(y)));
        let held = now.primary || now.middle || now.secondary;
        let was_held = before.primary || before.middle || before.secondary;

        let mut clicks = Vec::new();
        if held && !was_held {
            // A gesture begins: over a control, it is the control's.
            self.captured = over.is_some();
            self.pressed = if self.captured && now.primary {
                over
            } else {
                None
            };
        }
        if !now.primary && before.primary && self.captured {
            // The press ends: a click only over the control it began on.
            if let (Some(pressed), Some(over)) = (self.pressed, over) {
                if pressed == over {
                    clicks.push(pressed);
                }
            }
        }
        // The world sees nothing of a gesture that began on a control,
        // the poll that ends it included.
        let captured = self.captured;
        if !held {
            self.captured = false;
            self.pressed = None;
        }
        self.hover = if self.captured {
            self.pressed
        } else if held {
            None
        } else {
            over
        };
        self.previous = PointerState { wheel: 0.0, ..now };

        let pointer = if captured {
            PointerState::default()
        } else {
            PointerState {
                position: now
                    .position
                    .map(|(x, y)| (x - self.viewport.x as f32, y - self.viewport.y as f32)),
                primary: now.primary,
                middle: now.middle,
                secondary: now.secondary,
                wheel: now.wheel,
            }
        };
        Routed {
            world: Poll {
                pointer,
                keys: poll.keys.clone(),
                t_ms: poll.t_ms,
            },
            clicks,
        }
    }

    /// The window's frame: the world's frame in the viewport, with the
    /// bars and the panel around it.
    pub fn compose(&self, world: &Frame, state: &ChromeState) -> Frame {
        let mut frame = Frame::new(self.width, self.height, BAR);
        let v = self.viewport;
        let rows = v.h.min(i64::from(world.height));
        let cols = v.w.min(i64::from(world.width)) as usize * 4;
        for row in 0..rows {
            let from = (row * i64::from(world.width)) as usize * 4;
            let to = ((v.y + row) * i64::from(self.width) + v.x) as usize * 4;
            frame.rgba[to..to + cols].copy_from_slice(&world.rgba[from..from + cols]);
        }
        self.draw(&mut frame, state);
        frame
    }

    /// Draws the bars and the panel into a frame of the window's size,
    /// over whatever is there.
    pub fn draw(&self, frame: &mut Frame, state: &ChromeState) {
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        text::rect(frame, 0, 0, w, TOP_H, BAR);
        text::rect(frame, 0, h - BOTTOM_H, w, BOTTOM_H, MESSAGE_BAR);
        text::rect(
            frame,
            w - PANEL_W,
            TOP_H,
            PANEL_W,
            h - TOP_H - BOTTOM_H,
            PANEL,
        );

        if let Some(date) = &state.date {
            text::draw(frame, date, PAD, (TOP_H - GLYPH_H) / 2, TEXT, INK, w - PAD);
        }
        for placed in &self.controls {
            let active = match placed.control {
                Control::Tool(tool) => state.tool == tool,
                Control::Clock { paused } => state.paused == paused,
                Control::View(projection) => state.projection == projection,
            };
            let (face, ink, hint) = if active {
                (ACTIVE, INK_ON_ACTIVE, INK_ON_ACTIVE)
            } else if self.pressed == Some(placed.control) {
                (PRESSED, INK, MUTED)
            } else if self.hover == Some(placed.control) {
                (HOVER, INK, MUTED)
            } else {
                (BUTTON, INK, MUTED)
            };
            let r = placed.rect;
            text::rect(frame, r.x, r.y, r.w, r.h, BORDER);
            text::rect(frame, r.x + 1, r.y + 1, r.w - 2, r.h - 2, face);
            let y = r.y + (r.h - GLYPH_H) / 2;
            text::draw(
                frame,
                placed.label,
                r.x + BUTTON_PAD,
                y,
                TEXT,
                ink,
                r.right(),
            );
            let hint_w = text::width(placed.hint, TEXT);
            text::draw(
                frame,
                placed.hint,
                r.right() - BUTTON_PAD - hint_w,
                y,
                TEXT,
                hint,
                r.right(),
            );
        }

        // The side panel's sections, under the tool buttons.
        let x = w - PANEL_W + PAD;
        let mut y = TOP_H + PAD;
        text::draw(frame, "TOOLS", x, y, 1, MUTED, w - PAD);
        y += HEADER_H + 4 * (BUTTON_H + BUTTON_GAP);
        if let Some(objective) = &state.objective {
            y += PAD;
            text::draw(frame, "OBJECTIVE", x, y, 1, MUTED, w - PAD);
            y += HEADER_H;
            // What to connect, wrapped, then a deadline a line.
            let lines = text::wrap(objective, TEXT, PANEL_W - 2 * PAD)
                .into_iter()
                .chain(state.medals.iter().cloned());
            for line in lines {
                text::draw(frame, &line, x, y, TEXT, INK, w - PAD);
                y += LINE_H;
            }
        }
        if let Some(outcome) = &state.outcome {
            y += PAD;
            text::draw(frame, "OUTCOME", x, y, 1, MUTED, w - PAD);
            y += HEADER_H;
            for line in text::wrap(outcome, TEXT, PANEL_W - 2 * PAD) {
                text::draw(frame, &line, x, y, TEXT, INK, w - PAD);
                y += LINE_H;
            }
        }

        if let Some(message) = &state.message {
            let y = h - BOTTOM_H + (BOTTOM_H - GLYPH_H) / 2;
            text::draw(frame, message, PAD, y, TEXT, MESSAGE_INK, w - PAD);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACK: Control = Control::Tool(Tool::Track);
    const SELECT: Control = Control::Tool(Tool::Select);
    const RUN: Control = Control::Clock { paused: false };
    const PAUSE: Control = Control::Clock { paused: true };

    fn at(control: Control) -> (f32, f32) {
        let chrome = Chrome::new(800, 600);
        let (x, y) = chrome.rect_of(control).expect("a control").centre();
        (x as f32, y as f32)
    }

    fn poll(position: Option<(f32, f32)>, primary: bool, t_ms: u64) -> Poll {
        Poll {
            pointer: PointerState {
                position,
                primary,
                ..PointerState::default()
            },
            keys: Vec::new(),
            t_ms,
        }
    }

    /// A press and a release over the same pixel.
    fn click(chrome: &mut Chrome, position: (f32, f32)) -> Routed {
        let pressed = chrome.route(&poll(Some(position), true, 100));
        let released = chrome.route(&poll(Some(position), false, 140));
        assert!(pressed.clicks.is_empty(), "a press is not a click");
        released
    }

    #[test]
    fn the_viewport_is_the_window_less_the_bars_and_the_panel() {
        let chrome = Chrome::new(800, 600);
        assert_eq!(
            chrome.viewport(),
            Rect {
                x: 0,
                y: 28,
                w: 608,
                h: 550
            }
        );
        let larger = Chrome::new(1280, 800);
        assert_eq!(
            larger.viewport(),
            Rect {
                x: 0,
                y: 28,
                w: 1088,
                h: 750
            }
        );
        // The smallest window the controls fit in still has a world.
        let smallest = Chrome::new(Chrome::MIN_WIDTH, Chrome::MIN_HEIGHT);
        assert_eq!(
            smallest.viewport(),
            Rect {
                x: 0,
                y: 28,
                w: 288,
                h: 270
            }
        );
        // A window smaller than the chrome still has a viewport.
        assert_eq!(Chrome::new(100, 30).viewport().w, 1);
        assert_eq!(Chrome::new(100, 30).viewport().h, 1);
    }

    /// Every control is hit at its middle and nowhere else, no two share a
    /// pixel, and none is over the world.
    #[test]
    fn the_layout_drawn_is_the_layout_hit_tested() {
        for (width, height) in [(800, 600), (1280, 800), (640, 480)] {
            let chrome = Chrome::new(width, height);
            let placed: Vec<(Control, Rect)> = chrome.controls().collect();
            assert_eq!(placed.len(), 8, "two clock buttons, two views, four tools");
            for (index, (control, rect)) in placed.iter().enumerate() {
                let (x, y) = rect.centre();
                assert_eq!(chrome.control_at(x, y), Some(*control));
                assert!(
                    !chrome.viewport().contains(x, y),
                    "{control:?} is over the world"
                );
                assert!(rect.x >= 0 && rect.right() <= i64::from(width));
                assert!(rect.y >= 0 && rect.bottom() <= i64::from(height));
                for (other, other_rect) in &placed[index + 1..] {
                    let apart = rect.right() <= other_rect.x
                        || other_rect.right() <= rect.x
                        || rect.bottom() <= other_rect.y
                        || other_rect.bottom() <= rect.y;
                    assert!(apart, "{control:?} and {other:?} overlap");
                }
            }
            // The world is no control.
            let (x, y) = chrome.viewport().centre();
            assert_eq!(chrome.control_at(x, y), None);
            // A pixel of the bar in the gap between the clock and the view
            // is no control either.
            let (x, y) = (placed[1].1.right() as f64 + 5.0, placed[1].1.y as f64 + 1.0);
            assert_eq!(chrome.control_at(x, y), None);
        }
    }

    /// The baseline window's controls, pixel for pixel: the layout the
    /// Windows input check clicks (`docs/evidence/ui-layout-v1.md`).
    #[test]
    fn the_baseline_window_lays_its_controls_out_at_fixed_pixels() {
        let chrome = Chrome::new(800, 600);
        let rect = |x, y, w, h| Some(Rect { x, y, w, h });
        assert_eq!(chrome.rect_of(RUN), rect(186, 3, 50, 22));
        assert_eq!(chrome.rect_of(PAUSE), rect(236, 3, 74, 22));
        assert_eq!(
            chrome.rect_of(Control::View(Projection::Planar)),
            rect(322, 3, 38, 22)
        );
        assert_eq!(
            chrome.rect_of(Control::View(Projection::ThreeD)),
            rect(360, 3, 38, 22)
        );
        assert_eq!(chrome.rect_of(SELECT), rect(616, 48, 176, 22));
        assert_eq!(chrome.rect_of(TRACK), rect(616, 74, 176, 22));
        assert_eq!(
            chrome.rect_of(Control::Tool(Tool::Train)),
            rect(616, 100, 176, 22)
        );
        assert_eq!(
            chrome.rect_of(Control::Tool(Tool::Station)),
            rect(616, 126, 176, 22)
        );
    }

    #[test]
    fn a_click_is_a_press_and_a_release_over_the_same_control() {
        let mut chrome = Chrome::new(800, 600);
        assert_eq!(click(&mut chrome, at(TRACK)).clicks, [TRACK]);
        assert_eq!(click(&mut chrome, at(RUN)).clicks, [RUN]);
        assert_eq!(click(&mut chrome, at(PAUSE)).clicks, [PAUSE]);
        assert_eq!(
            click(&mut chrome, at(Control::View(Projection::ThreeD))).clicks,
            [Control::View(Projection::ThreeD)]
        );
        // A press that ends over another control, or over the world, is
        // not a click.
        chrome.route(&poll(Some(at(TRACK)), true, 100));
        let released = chrome.route(&poll(Some(at(SELECT)), false, 140));
        assert!(released.clicks.is_empty());
        chrome.route(&poll(Some(at(TRACK)), true, 200));
        let released = chrome.route(&poll(Some((300.0, 300.0)), false, 240));
        assert!(released.clicks.is_empty());
        // And a release in the world is not a click of the world either:
        // the world saw nothing of the gesture.
        assert_eq!(released.world.pointer, PointerState::default());
    }

    #[test]
    fn a_gesture_that_begins_on_a_control_is_not_the_worlds() {
        let mut chrome = Chrome::new(800, 600);
        let pressed = chrome.route(&poll(Some(at(TRACK)), true, 100));
        assert_eq!(pressed.world.pointer, PointerState::default());
        assert_eq!(chrome.pressed(), Some(TRACK));
        // Dragged into the world: the world still sees nothing.
        let moved = chrome.route(&poll(Some((300.0, 300.0)), true, 120));
        assert_eq!(moved.world.pointer, PointerState::default());
        let released = chrome.route(&poll(Some((300.0, 300.0)), false, 140));
        assert!(released.clicks.is_empty());
        assert_eq!(released.world.pointer, PointerState::default());
        assert_eq!(chrome.pressed(), None);
        assert_eq!(chrome.hover(), None);
    }

    #[test]
    fn a_world_gesture_that_crosses_a_control_stays_the_worlds() {
        let mut chrome = Chrome::new(800, 600);
        let in_world = chrome.route(&poll(Some((300.0, 300.0)), true, 100));
        assert!(in_world.world.pointer.primary);
        assert_eq!(in_world.world.pointer.position, Some((300.0, 272.0)));
        assert_eq!(chrome.pressed(), None);
        // Over the Track button, in the side panel: still the world's
        // press, in the world's pixels, where there is no world.
        let over = chrome.route(&poll(Some(at(TRACK)), true, 120));
        assert!(over.world.pointer.primary);
        assert!(over.clicks.is_empty());
        let position = over
            .world
            .pointer
            .position
            .expect("the pointer is reported");
        assert!(!chrome
            .viewport()
            .contains(f64::from(position.0), f64::from(position.1)));
        assert_eq!(
            chrome.hover(),
            None,
            "a control under a world gesture is not hovered"
        );
        let released = chrome.route(&poll(Some(at(TRACK)), false, 140));
        assert!(
            released.clicks.is_empty(),
            "the control did not begin the press"
        );
        assert!(!released.world.pointer.primary);
    }

    #[test]
    fn the_pointer_is_reported_in_the_worlds_pixels_and_the_keys_pass_through() {
        let mut chrome = Chrome::new(800, 600);
        let routed = chrome.route(&Poll {
            pointer: PointerState {
                position: Some((100.0, 128.0)),
                wheel: 1.0,
                ..PointerState::default()
            },
            keys: vec![crate::HostKey::Escape],
            t_ms: 7,
        });
        assert_eq!(routed.world.pointer.position, Some((100.0, 100.0)));
        assert_eq!(routed.world.pointer.wheel, 1.0);
        assert_eq!(routed.world.keys, [crate::HostKey::Escape]);
        assert_eq!(routed.world.t_ms, 7);
        // The pointer leaving the window is the pointer leaving the world.
        let routed = chrome.route(&Poll::default());
        assert_eq!(routed.world.pointer.position, None);
    }

    #[test]
    fn hover_follows_the_pointer_while_no_button_is_held() {
        let mut chrome = Chrome::new(800, 600);
        chrome.route(&poll(Some(at(SELECT)), false, 100));
        assert_eq!(chrome.hover(), Some(SELECT));
        chrome.route(&poll(Some((300.0, 300.0)), false, 120));
        assert_eq!(chrome.hover(), None);
    }

    #[test]
    fn the_composed_frame_is_the_world_in_the_viewport_and_the_controls_around_it() {
        let chrome = Chrome::new(800, 600);
        let world = Frame::new(608, 550, [10, 20, 30]);
        let state = ChromeState {
            tool: Tool::Track,
            projection: Projection::ThreeD,
            paused: true,
            date: Some("January 1840".to_string()),
            objective: Some("connect Boston and Buffalo".to_string()),
            medals: vec![
                "gold by 1856".to_string(),
                "silver by 1861".to_string(),
                "bronze by 1866".to_string(),
            ],
            outcome: Some("pending".to_string()),
            message: None,
        };
        let frame = chrome.compose(&world, &state);
        assert_eq!((frame.width, frame.height), (800, 600));
        let v = chrome.viewport();
        for y in v.y..v.bottom() {
            for x in v.x..v.right() {
                assert_eq!(frame.pixel(x as u32, y as u32), [10, 20, 30], "({x}, {y})");
            }
        }
        assert_eq!(frame.pixel(4, 4), BAR);
        assert_eq!(frame.pixel(400, 2), BAR);
        assert_eq!(frame.pixel(796, 300), PANEL);
        assert_eq!(frame.pixel(400, 598), MESSAGE_BAR);

        // The selected tool, the paused clock and the 3D view are the
        // active buttons; the others are not. The face is read beside the
        // label, at the button's top-left corner.
        let face = |control| {
            let r = chrome.rect_of(control).expect("a control");
            frame.pixel((r.x + 3) as u32, (r.y + 3) as u32)
        };
        let active = face(TRACK);
        assert_eq!(active, ACTIVE);
        assert_eq!(face(PAUSE), ACTIVE);
        assert_eq!(face(Control::View(Projection::ThreeD)), ACTIVE);
        assert_ne!(face(SELECT), ACTIVE);
        assert_ne!(face(RUN), ACTIVE);
        assert_ne!(face(Control::View(Projection::Planar)), ACTIVE);

        // The date is lettered in the top bar, and the objective and the
        // outcome under the tools in the panel.
        let lettered = |frame: &Frame, x: i64, y: i64, w: i64, h: i64, ground: Rgb| {
            (x..x + w)
                .flat_map(|x| (y..y + h).map(move |y| (x, y)))
                .any(|(x, y)| {
                    let pixel = frame.pixel(x as u32, y as u32);
                    pixel != ground && pixel != BORDER
                })
        };
        assert!(lettered(&frame, 8, 4, 160, 20, BAR), "the date");
        assert!(
            lettered(&frame, 616, 160, 176, 400, PANEL),
            "the objective and the outcome"
        );
        assert!(
            !lettered(&frame, 8, 578, 780, 18, MESSAGE_BAR),
            "no message"
        );

        // Without an objective the panel says nothing under the tools.
        let mut bare = state.clone();
        bare.objective = None;
        bare.medals.clear();
        bare.outcome = None;
        let without = chrome.compose(&world, &bare);
        assert!(!lettered(&without, 616, 160, 176, 400, PANEL));

        // A message is lettered in the message bar; another tool moves the
        // active button.
        let mut shown = state.clone();
        shown.message = Some("Build a station serving Boston first".to_string());
        let with_message = chrome.compose(&world, &shown);
        assert_ne!(with_message.rgba, frame.rgba);
        assert!(lettered(&with_message, 8, 578, 780, 18, MESSAGE_BAR));
        let mut switched = state;
        switched.tool = Tool::Station;
        let switched = chrome.compose(&world, &switched);
        let station = chrome
            .rect_of(Control::Tool(Tool::Station))
            .expect("a control");
        assert_eq!(
            switched.pixel((station.x + 3) as u32, (station.y + 3) as u32),
            ACTIVE
        );
    }

    #[test]
    fn a_hovered_and_a_pressed_control_are_drawn_differently() {
        let chrome = Chrome::new(800, 600);
        let state = ChromeState::default();
        let world = Frame::new(608, 550, [0, 0, 0]);
        let plain = chrome.compose(&world, &state);
        // The Track button is not the selected tool, so it is drawn in
        // its own face, lighter under the pointer and darker while held.
        let mut hovered = chrome.clone();
        hovered.route(&poll(Some(at(TRACK)), false, 0));
        let hovered = hovered.compose(&world, &state);
        assert_ne!(hovered.rgba, plain.rgba);
        let mut pressed = chrome;
        pressed.route(&poll(Some(at(TRACK)), true, 0));
        let pressed = pressed.compose(&world, &state);
        assert_ne!(pressed.rgba, plain.rgba);
        assert_ne!(pressed.rgba, hovered.rgba);
    }
}
