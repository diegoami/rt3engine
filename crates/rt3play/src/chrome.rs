//! The window's own controls around the world view (#310, #311): a top
//! bar with the date, the clock, the view and the briefing, a side panel
//! with the tools, the objective, its towns and an overview map, and a
//! message bar.
//!
//! One [`Chrome`] lays the controls out for a window of a given size, and
//! that one layout is both drawn and hit-tested. [`Chrome::route`] turns
//! each poll of the window into the poll the world's host sees, the
//! controls the poll clicked and the overview point it pointed at:
//!
//! - the world's poll carries the same keys and time, and the pointer in
//!   the world's own pixels (the viewport's origin is the frame's);
//! - a gesture that begins on a control is the control's: the world sees
//!   nothing of it, and it clicks only when it ends over the control it
//!   began on;
//! - a gesture that begins on the overview map navigates: the view is
//!   moved to the point under the pointer, and a press on a town's mark
//!   focuses that town;
//! - a gesture that begins in the world stays the world's when it crosses
//!   a control: over the control there is no world, so a press in flight
//!   is a drag and its release is never a click, and the wheel is the
//!   control's, not a zoom.
//!
//! The host treats a pointer outside its frame as over no world, in the
//! 2D view as in the 3D view.

use client_core::scene::{TerrainLayer, CELL_UNITS};
use client_core::{Tool, WorldPoint};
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
/// The padding of a town's button, narrower than a tool's so two towns
/// stand in one row of the panel.
const TOWN_PAD: i64 = 4;
const BUTTON_GAP: i64 = 4;
/// The scale of the lettering: each dot of a glyph is two pixels square.
const TEXT: i64 = 2;
const GLYPH_H: i64 = 7 * TEXT;
const LINE_H: i64 = 18;
const HEADER_H: i64 = 12;
/// The room the date keeps in the top bar, so the controls after it do
/// not move from month to month: the longest month name and a year.
const DATE_W: i64 = 166;
/// The lines the objective's goal is given in the panel, and the lines
/// its three deadlines are given: fixed, so the sections under them do
/// not move with the length of a town's name.
const GOAL_LINES: i64 = 3;
const MEDAL_LINES: i64 = 3;
/// The briefing's size, cut to the viewport when that is smaller.
const BRIEFING_W: i64 = 440;
const BRIEFING_H: i64 = 216;
/// The width of the selected tool's panel.
const ACTIVITY_W: i64 = 248;
/// The briefing's closing words (declared).
const BRIEFING_NEXT: &str =
    "CLICK A TOWN NAME IN THE PANEL TO FIND IT, THEN BUILD A STATION BESIDE IT (F4).";
/// How near a town's mark a press on the overview must be, in pixels, to
/// focus the town.
const TOWN_MARK_RADIUS: i64 = 5;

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
/// The overview map's water, and its land at its lowest and highest.
const MAP_WATER: Rgb = [56, 104, 176];
const MAP_LOW: Rgb = [70, 108, 56];
const MAP_HIGH: Rgb = [156, 178, 108];
const FOOTPRINT: Rgb = [250, 250, 240];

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
    /// Shows or hides the scenario briefing.
    Briefing,
    /// Dismisses the briefing.
    Start,
    /// Focuses the nth town of the objective: the view's centre, at the
    /// play zoom.
    Focus(usize),
    /// Turns the Station tool's heading by this many steps (T and G).
    TurnStation(i32),
    /// Finishes the Track tool's draft where it stands (Enter).
    Commit,
    /// Drops the Track tool's draft (Esc).
    Cancel,
    /// Removes the last build (Ctrl+Z).
    Undo,
    /// Lays the route between the objective towns' stations (L).
    Route,
}

impl Control {
    /// The action a click performs, the one its key performs where it has
    /// one: the tool is selected, the clock is put in the state asked
    /// for, the view is switched when it is not the one shown, the
    /// briefing is shown or hidden, a town is focused, and the Station
    /// and Track tools' own actions go to the host.
    pub fn apply(
        self,
        host: &mut SessionHost,
        clock: &mut SessionClock,
        chrome: &mut Chrome,
        now_ms: u64,
    ) {
        match self {
            Control::Tool(tool) => {
                host.select_tool(tool);
                chrome.set_tool(tool);
            }
            Control::Clock { paused } => clock.set_paused(paused, now_ms),
            Control::View(projection) => {
                if host.projection() != projection {
                    host.toggle_view();
                }
            }
            Control::Briefing => chrome.toggle_briefing(),
            Control::Start => chrome.close_briefing(),
            Control::Focus(index) => {
                if host.focus_town(index) {
                    chrome.select(index);
                }
            }
            Control::TurnStation(steps) => host.turn_station(steps),
            Control::Commit => host.commit_draft(),
            Control::Cancel => host.cancel(),
            Control::Undo => {
                let _ = host.undo();
            }
            Control::Route => host.route_objective(),
        }
    }
}

/// What the selected tool's panel shows (#312).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Activity {
    /// The tool's lines of text, in order.
    pub lines: Vec<String>,
    /// What the tool would refuse where the pointer is, if anything.
    pub notice: Option<String>,
    /// What to do about it.
    pub next: Option<String>,
    /// What the build would cost, when the engine computes a cost.
    pub cost: Option<String>,
}

/// A town of the scenario's objective, as the panel and the overview show
/// it.
#[derive(Debug, Clone, PartialEq)]
pub struct Town {
    pub name: String,
    pub at: WorldPoint,
}

/// A point of the overview map a gesture that began on the overview is
/// over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverviewPoint {
    /// The world point under the pointer.
    pub world: WorldPoint,
    /// The town whose mark the press began on, if any: a press focuses
    /// that town, and a drag that passes over a mark does not.
    pub town: Option<usize>,
}

/// What the controls show about the session and the window.
#[derive(Debug, Clone, PartialEq)]
pub struct ChromeState {
    /// The selected tool.
    pub tool: Tool,
    /// The view the world is shown in.
    pub projection: Projection,
    /// Whether the clock is paused.
    pub paused: bool,
    /// The date of the session, or its tick and month when it has none.
    pub date: Option<String>,
    /// The scenario's name.
    pub scenario: Option<String>,
    /// The scenario's objective in words: the two cities to connect.
    pub objective: Option<String>,
    /// The scenario's deadlines, a medal and its year each.
    pub medals: Vec<String>,
    /// How the scenario stands.
    pub outcome: Option<String>,
    /// The message area's text.
    pub message: Option<String>,
    /// The outline of the ground the viewport shows, in world units.
    pub footprint: Vec<WorldPoint>,
    /// What the selected tool's panel shows.
    pub activity: Activity,
}

impl Default for ChromeState {
    fn default() -> ChromeState {
        ChromeState {
            tool: Tool::Select,
            projection: Projection::Planar,
            paused: false,
            date: None,
            scenario: None,
            objective: None,
            medals: Vec::new(),
            outcome: None,
            message: None,
            footprint: Vec::new(),
            activity: Activity::default(),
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
    /// The overview point a gesture that began on the overview is over.
    pub overview: Option<OverviewPoint>,
}

/// One control in the layout.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Placed {
    control: Control,
    rect: Rect,
    label: String,
    /// The key that reaches the same action, if one does.
    hint: &'static str,
}

/// A region of the window that takes the pointer for itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Region {
    Control(Control),
    /// The overview map.
    Overview,
    /// The briefing's sheet, outside its button.
    Briefing,
    /// The selected tool's panel, outside its buttons.
    Activity,
}

/// The overview map: a small picture of the whole map, where it is
/// drawn, and the ground it stands for.
#[derive(Debug, Clone, PartialEq)]
struct Overview {
    rect: Rect,
    /// The map's extent in world units.
    world_w: f64,
    world_h: f64,
    /// One colour a pixel, row-major.
    pixels: Vec<Rgb>,
}

/// Where the side panel's sections start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sections {
    objective: i64,
    towns: i64,
    overview: i64,
    /// Where the overview's picture starts, under its header.
    map: i64,
    outcome: i64,
}

/// The window's controls, laid out for one window size.
#[derive(Debug, Clone)]
pub struct Chrome {
    width: u32,
    height: u32,
    viewport: Rect,
    controls: Vec<Placed>,
    towns: Vec<Town>,
    overview: Option<Overview>,
    /// Whether the briefing is shown.
    briefing: bool,
    /// The town the player focused last, of the objective's towns.
    selected: Option<usize>,
    /// The selected tool, which chooses the tool panel's controls. The
    /// window keeps it in step with the host's tool.
    tool: Tool,
    previous: PointerState,
    /// Whether the gesture in flight began on the window's own chrome,
    /// and so is the chrome's and not the world's.
    captured: bool,
    /// The region a press began on, until it is released.
    pressed: Option<Region>,
    /// Whether the gesture on the overview began on a town's mark: it
    /// focused that town, and what follows moves nothing.
    on_town: bool,
    /// The control the pointer is over, when no gesture is in flight.
    hover: Option<Control>,
}

impl Chrome {
    /// The smallest window the controls fit in: the top bar's controls
    /// end at x = 520, and the world is kept at least 336 × 270.
    pub const MIN_WIDTH: u32 = 528;
    pub const MIN_HEIGHT: u32 = 320;

    /// The controls of a window of `width` × `height` pixels. The world's
    /// view is the viewport: the window less the top bar, the message bar
    /// and the side panel. [`Chrome::show_map`] adds what depends on the
    /// session: the briefing, the objective's towns and the overview map.
    pub fn new(width: u32, height: u32) -> Chrome {
        let (w, h) = (i64::from(width), i64::from(height));
        let viewport = Rect {
            x: 0,
            y: TOP_H,
            w: (w - PANEL_W).max(1),
            h: (h - TOP_H - BOTTOM_H).max(1),
        };
        let mut chrome = Chrome {
            width,
            height,
            viewport,
            controls: Vec::new(),
            towns: Vec::new(),
            overview: None,
            briefing: false,
            selected: None,
            tool: Tool::Select,
            previous: PointerState::default(),
            captured: false,
            pressed: None,
            on_town: false,
            hover: None,
        };
        chrome.layout();
        chrome
    }

    /// Shows the session's map and the objective's towns: the overview
    /// map of the whole terrain, a button for each town, and the
    /// briefing's control. Without towns there is no briefing to show.
    pub fn show_map(&mut self, terrain: Option<&TerrainLayer>, towns: &[Town]) {
        self.towns = towns.to_vec();
        self.selected = None;
        if towns.is_empty() {
            self.briefing = false;
        }
        self.overview = terrain.and_then(|terrain| self.picture(terrain));
        self.layout();
    }

    /// The overview's picture: the whole terrain, north up, one pixel a
    /// cell step, drawn where the panel has room for it.
    fn picture(&self, terrain: &TerrainLayer) -> Option<Overview> {
        let (rows, cols) = (terrain.rows as i64, terrain.cols as i64);
        if rows < 2 || cols < 2 {
            return None;
        }
        let sections = self.sections();
        let w = PANEL_W - 2 * PAD;
        let h = (w * (rows - 1) / (cols - 1)).clamp(24, w);
        let rect = Rect {
            x: i64::from(self.width) - PANEL_W + PAD,
            y: sections.map,
            w,
            h,
        };
        let bottom = i64::from(self.height) - BOTTOM_H - PAD;
        if rect.bottom() > bottom {
            return None;
        }
        Some(Overview {
            rect,
            world_w: (cols - 1) as f64 * CELL_UNITS as f64,
            world_h: (rows - 1) as f64 * CELL_UNITS as f64,
            pixels: thumbnail(terrain, w, h),
        })
    }

    /// Lays the controls out: the top bar, the tools, then the objective's
    /// towns under the objective's text.
    fn layout(&mut self) {
        let w = i64::from(self.width);
        let mut controls = Vec::new();
        let mut place = |control, x: i64, y: i64, w: i64, label: &str, hint: &'static str| {
            controls.push(Placed {
                control,
                rect: Rect {
                    x,
                    y,
                    w,
                    h: BUTTON_H,
                },
                label: label.to_string(),
                hint,
            });
        };
        // The top bar, after the room the date keeps: the clock, the view,
        // then the briefing.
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
        if !self.towns.is_empty() {
            x += 12;
            let w = text::width("BRIEFING", TEXT) + 2 * BUTTON_PAD;
            place(Control::Briefing, x, y, w, "BRIEFING", "");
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
        // The objective's towns, in one row where they fit.
        let widths: Vec<i64> = self
            .towns
            .iter()
            .map(|town| text::width(&town.name, TEXT) + 2 * TOWN_PAD)
            .collect();
        let y = self.sections().towns;
        if widths.iter().sum::<i64>() + BUTTON_GAP * (widths.len() as i64 - 1) <= PANEL_W - 2 * PAD
        {
            let mut x = panel_x + PAD;
            for (index, (town, width)) in self.towns.iter().zip(&widths).enumerate() {
                place(Control::Focus(index), x, y, *width, &town.name, "");
                x += width + BUTTON_GAP;
            }
        } else {
            for (index, (town, width)) in self.towns.iter().zip(&widths).enumerate() {
                let y = y + index as i64 * (BUTTON_H + BUTTON_GAP);
                place(
                    Control::Focus(index),
                    panel_x + PAD,
                    y,
                    *width,
                    &town.name,
                    "",
                );
            }
        }
        self.controls = controls;
    }

    /// Where the panel's sections start. The objective's text and its
    /// towns take a fixed room, so the overview and the outcome do not
    /// move with the length of a town's name.
    fn sections(&self) -> Sections {
        let tools_bottom = TOP_H + PAD + HEADER_H + 4 * (BUTTON_H + BUTTON_GAP);
        if self.towns.is_empty() {
            return Sections {
                objective: tools_bottom,
                towns: tools_bottom,
                overview: tools_bottom,
                map: tools_bottom,
                outcome: tools_bottom,
            };
        }
        let objective = tools_bottom + PAD;
        let towns = objective + HEADER_H + (GOAL_LINES + MEDAL_LINES) * LINE_H + PAD;
        let widths: i64 = self
            .towns
            .iter()
            .map(|town| text::width(&town.name, TEXT) + 2 * TOWN_PAD)
            .sum();
        let one_row = widths + BUTTON_GAP * (self.towns.len() as i64 - 1) <= PANEL_W - 2 * PAD;
        let rows = if one_row { 1 } else { self.towns.len() as i64 };
        let towns_bottom = towns + rows * BUTTON_H + (rows - 1) * BUTTON_GAP;
        let overview = towns_bottom + PAD;
        let map = overview + HEADER_H;
        // The overview's height, as `picture` draws it, or none.
        let map_h = self
            .overview
            .as_ref()
            .map(|overview| overview.rect.h)
            .unwrap_or(0);
        Sections {
            objective,
            towns,
            overview,
            map,
            outcome: map + map_h + if map_h > 0 { PAD } else { 0 },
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

    /// Every control as laid out now: the window's own, the briefing's
    /// Start button while it is shown, and the selected tool's buttons.
    fn placed(&self) -> Vec<Placed> {
        self.controls
            .iter()
            .cloned()
            .chain(self.start())
            .chain(self.activity_controls())
            .collect()
    }

    /// Every control with its rectangle, in the order they are laid out.
    /// The briefing's Start button is among them only while the briefing
    /// is shown, and the selected tool's buttons only while that tool is
    /// selected.
    pub fn controls(&self) -> Vec<(Control, Rect)> {
        self.placed()
            .into_iter()
            .map(|placed| (placed.control, placed.rect))
            .collect()
    }

    /// The rectangle of one control.
    pub fn rect_of(&self, control: Control) -> Option<Rect> {
        self.placed()
            .into_iter()
            .find(|placed| placed.control == control)
            .map(|placed| placed.rect)
    }

    /// The control under a window pixel, if any: the hit test of the
    /// layout that is drawn. The overview map, the briefing's sheet and
    /// the tool's panel take the pointer too, and are not controls.
    pub fn control_at(&self, x: f64, y: f64) -> Option<Control> {
        match self.region_at(x, y) {
            Some(Region::Control(control)) => Some(control),
            _ => None,
        }
    }

    /// The region under a window pixel that takes the pointer for itself.
    fn region_at(&self, x: f64, y: f64) -> Option<Region> {
        if let Some(placed) = self
            .placed()
            .into_iter()
            .find(|placed| placed.rect.contains(x, y))
        {
            return Some(Region::Control(placed.control));
        }
        if let Some(overview) = &self.overview {
            if overview.rect.contains(x, y) {
                return Some(Region::Overview);
            }
        }
        if self.briefing && self.briefing_rect().contains(x, y) {
            return Some(Region::Briefing);
        }
        if self.activity_rect().is_some_and(|rect| rect.contains(x, y)) {
            return Some(Region::Activity);
        }
        None
    }

    /// The control the pointer is over, as of the last poll.
    pub fn hover(&self) -> Option<Control> {
        self.hover
    }

    /// The control a press began on and has not been released from.
    pub fn pressed(&self) -> Option<Control> {
        match self.pressed {
            Some(Region::Control(control)) => Some(control),
            _ => None,
        }
    }

    /// The briefing's sheet: at the top of the viewport, over the world.
    fn briefing_rect(&self) -> Rect {
        let v = self.viewport;
        let w = BRIEFING_W.min(v.w - 24).max(120);
        let h = BRIEFING_H.min(v.h - 24).max(60);
        Rect {
            x: v.x + (v.w - w) / 2,
            y: v.y + 12,
            w,
            h,
        }
    }

    /// The briefing's Start button, while the briefing is shown.
    fn start(&self) -> Option<Placed> {
        if !self.briefing {
            return None;
        }
        let sheet = self.briefing_rect();
        Some(Placed {
            control: Control::Start,
            rect: Rect {
                x: sheet.x + PAD,
                y: sheet.bottom() - PAD - BUTTON_H,
                w: text::width("START", TEXT) + 2 * BUTTON_PAD,
                h: BUTTON_H,
            },
            label: "START".to_string(),
            hint: "",
        })
    }

    /// The selected tool, which chooses the tool panel's controls.
    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// Tells the chrome which tool is selected. The window keeps it in
    /// step with the host's tool, so the panel's controls are the ones
    /// the tool has.
    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
    }

    /// The selected tool's panel: over the world's bottom-left corner,
    /// clear of the briefing's sheet. `None` for the Select tool, which
    /// has no options.
    pub fn activity_rect(&self) -> Option<Rect> {
        let (lines, rows) = match self.tool {
            Tool::Select => return None,
            Tool::Station => (4, 1),
            Tool::Track | Tool::Train => (5, 2),
        };
        let v = self.viewport;
        let w = ACTIVITY_W.min(v.w - 2 * PAD);
        let h =
            PAD + HEADER_H + lines * LINE_H + PAD + rows * BUTTON_H + (rows - 1) * BUTTON_GAP + PAD;
        Some(Rect {
            x: v.x + PAD,
            y: v.bottom() - PAD - h,
            w,
            h,
        })
    }

    /// The selected tool's buttons, on its panel.
    fn activity_controls(&self) -> Vec<Placed> {
        let Some(rect) = self.activity_rect() else {
            return Vec::new();
        };
        let mut placed = Vec::new();
        let mut place = |control, x: i64, y: i64, label: &str| {
            let w = text::width(label, TEXT) + 2 * BUTTON_PAD;
            placed.push(Placed {
                control,
                rect: Rect {
                    x,
                    y,
                    w,
                    h: BUTTON_H,
                },
                label: label.to_string(),
                hint: "",
            });
            x + w + BUTTON_GAP
        };
        let y = rect.bottom() - PAD - BUTTON_H;
        let x = rect.x + PAD;
        match self.tool {
            Tool::Station => {
                let x = place(Control::TurnStation(-1), x, y, "LEFT");
                place(Control::TurnStation(1), x, y, "RIGHT");
            }
            Tool::Track => {
                let x = place(Control::Commit, x, y, "COMMIT");
                place(Control::Cancel, x, y, "CANCEL");
                let y = y - BUTTON_H - BUTTON_GAP;
                let x = place(Control::Undo, rect.x + PAD, y, "UNDO");
                place(Control::Route, x, y, "ROUTE");
            }
            Tool::Train | Tool::Select => {}
        }
        placed
    }

    /// Shows the briefing.
    pub fn open_briefing(&mut self) {
        if !self.towns.is_empty() {
            self.briefing = true;
        }
    }

    /// Hides the briefing.
    pub fn close_briefing(&mut self) {
        self.briefing = false;
    }

    /// Shows the briefing if it is hidden and hides it if it is shown.
    pub fn toggle_briefing(&mut self) {
        if !self.towns.is_empty() {
            self.briefing = !self.briefing;
        }
    }

    /// Whether the briefing is shown.
    pub fn briefing_open(&self) -> bool {
        self.briefing
    }

    /// Marks the nth town of the objective as the one the player focused.
    pub fn select(&mut self, index: usize) {
        if index < self.towns.len() {
            self.selected = Some(index);
        }
    }

    /// The town the player focused last, if any.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Moves the view to a point of the overview map: a press that began
    /// on a town's mark focuses that town, and any other point becomes
    /// the view's centre. Nothing but the view changes.
    pub fn navigate(&mut self, point: OverviewPoint, host: &mut SessionHost) {
        match point.town {
            Some(index) if host.focus_town(index) => self.select(index),
            _ => host.look_at(point.world),
        }
    }

    /// Where the overview map is drawn, if the panel has room for it.
    pub fn overview_rect(&self) -> Option<Rect> {
        self.overview.as_ref().map(|overview| overview.rect)
    }

    /// The world point under a window pixel of the overview map.
    pub fn overview_world(&self, x: f64, y: f64) -> Option<WorldPoint> {
        let overview = self.overview.as_ref()?;
        if !overview.rect.contains(x, y) {
            return None;
        }
        Some([
            (x - overview.rect.x as f64) / overview.rect.w as f64 * overview.world_w,
            (y - overview.rect.y as f64) / overview.rect.h as f64 * overview.world_h,
        ])
    }

    /// The window pixel of the overview map over a world point.
    pub fn overview_pixel(&self, at: WorldPoint) -> Option<(i64, i64)> {
        let overview = self.overview.as_ref()?;
        Some((
            overview.rect.x + (at[0] / overview.world_w * overview.rect.w as f64).round() as i64,
            overview.rect.y + (at[1] / overview.world_h * overview.rect.h as f64).round() as i64,
        ))
    }

    /// The overview point under a window pixel: the world point, and the
    /// town whose mark is within [`TOWN_MARK_RADIUS`] of it.
    fn overview_point(&self, x: f64, y: f64) -> Option<OverviewPoint> {
        let world = self.overview_world(x, y)?;
        let town = self
            .towns
            .iter()
            .enumerate()
            .filter_map(|(index, town)| {
                let (tx, ty) = self.overview_pixel(town.at)?;
                let near = (tx as f64 - x).hypot(ty as f64 - y) <= TOWN_MARK_RADIUS as f64;
                near.then_some(index)
            })
            .min_by_key(|index| *index);
        Some(OverviewPoint { world, town })
    }

    /// What one poll of the window comes to (see the module's
    /// documentation): the poll the world's host sees, the controls the
    /// poll clicked, and the overview point it pointed at.
    pub fn route(&mut self, poll: &Poll) -> Routed {
        let now = poll.pointer;
        let before = self.previous;
        let position = now.position.map(|(x, y)| (f64::from(x), f64::from(y)));
        let over = position.and_then(|(x, y)| self.region_at(x, y));
        let held = now.primary || now.middle || now.secondary;
        let was_held = before.primary || before.middle || before.secondary;
        let began = held && !was_held;

        let mut clicks = Vec::new();
        let mut overview = None;
        if began {
            // A gesture begins: over the window's chrome, it is the
            // chrome's.
            self.captured = over.is_some();
            self.pressed = if self.captured && now.primary {
                over
            } else {
                None
            };
            self.on_town = false;
            if self.pressed == Some(Region::Overview) {
                overview = position.and_then(|(x, y)| self.overview_point(x, y));
                self.on_town = overview.is_some_and(|point| point.town.is_some());
            }
        }
        if !began
            && !self.on_town
            && self.pressed == Some(Region::Overview)
            && over == Some(Region::Overview)
        {
            // Dragging over the overview moves the view with the pointer.
            overview = position
                .and_then(|(x, y)| self.overview_point(x, y))
                .map(|point| OverviewPoint {
                    world: point.world,
                    town: None,
                });
        }
        if !now.primary && before.primary && self.captured {
            // The press ends: a click only over the control it began on.
            if let (Some(Region::Control(pressed)), Some(Region::Control(over))) =
                (self.pressed, over)
            {
                if pressed == over {
                    clicks.push(pressed);
                }
            }
        }
        // The world sees nothing of a gesture that began on the chrome,
        // the poll that ends it included.
        let captured = self.captured;
        if !held {
            self.captured = false;
            self.pressed = None;
            self.on_town = false;
        }
        let over_control = match over {
            Some(Region::Control(control)) => Some(control),
            _ => None,
        };
        self.hover = if self.captured {
            match self.pressed {
                Some(Region::Control(control)) => Some(control),
                _ => None,
            }
        } else if held {
            None
        } else {
            over_control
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
            overview,
        }
    }

    /// The window's frame: the world's frame in the viewport, with the
    /// bars and the panel around it and the briefing over it.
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

    /// Draws the bars, the panel and the briefing into a frame of the
    /// window's size, over whatever is there.
    pub fn draw(&self, frame: &mut Frame, state: &ChromeState) {
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        text::rect(frame, 0, 0, w, TOP_H, BAR);
        text::rect(
            frame,
            w - PANEL_W,
            TOP_H,
            PANEL_W,
            h - TOP_H - BOTTOM_H,
            PANEL,
        );

        // The briefing's sheet, over the world and under its own button.
        if self.briefing {
            let sheet = self.briefing_rect();
            text::rect(
                frame,
                sheet.x - 2,
                sheet.y - 2,
                sheet.w + 4,
                sheet.h + 4,
                BORDER,
            );
            text::rect(frame, sheet.x, sheet.y, sheet.w, sheet.h, PANEL);
            let inner = sheet.w - 2 * PAD;
            let mut y = sheet.y + PAD;
            for (words, colour, lines) in self.briefing_lines(state) {
                for line in text::wrap(&words, TEXT, inner).into_iter().take(lines) {
                    text::draw(
                        frame,
                        &line,
                        sheet.x + PAD,
                        y,
                        TEXT,
                        colour,
                        sheet.right() - PAD,
                    );
                    y += LINE_H;
                }
            }
        }

        // The selected tool's panel, over the world's bottom-left corner
        // and under its own buttons.
        if let Some(rect) = self.activity_rect() {
            text::rect(
                frame,
                rect.x - 2,
                rect.y - 2,
                rect.w + 4,
                rect.h + 4,
                BORDER,
            );
            text::rect(frame, rect.x, rect.y, rect.w, rect.h, PANEL);
            let title = match self.tool {
                Tool::Station => "STATION",
                Tool::Track => "TRACK",
                Tool::Train => "TRAIN",
                Tool::Select => "",
            };
            text::draw(
                frame,
                title,
                rect.x + PAD,
                rect.y + PAD,
                1,
                MUTED,
                rect.right() - PAD,
            );
            let mut y = rect.y + PAD + HEADER_H;
            let activity = &state.activity;
            for line in &activity.lines {
                text::draw(frame, line, rect.x + PAD, y, TEXT, INK, rect.right() - PAD);
                y += LINE_H;
            }
            if let Some(notice) = &activity.notice {
                let line = format!("WOULD REFUSE: {notice}");
                text::draw(
                    frame,
                    &line,
                    rect.x + PAD,
                    y,
                    TEXT,
                    MESSAGE_INK,
                    rect.right() - PAD,
                );
                y += LINE_H;
            }
            if let Some(next) = &activity.next {
                let line = format!("NEXT: {next}");
                text::draw(frame, &line, rect.x + PAD, y, TEXT, INK, rect.right() - PAD);
                y += LINE_H;
            }
            // A cost is shown only when the engine computes one.
            if let Some(cost) = &activity.cost {
                let line = format!("COST: {cost}");
                text::draw(frame, &line, rect.x + PAD, y, TEXT, INK, rect.right() - PAD);
            }
        }

        if let Some(date) = &state.date {
            text::draw(frame, date, PAD, (TOP_H - GLYPH_H) / 2, TEXT, INK, w - PAD);
        }
        for placed in &self.placed() {
            let active = match placed.control {
                Control::Tool(tool) => state.tool == tool,
                Control::Clock { paused } => state.paused == paused,
                Control::View(projection) => state.projection == projection,
                Control::Briefing => self.briefing,
                Control::Focus(index) => self.selected == Some(index),
                Control::Start
                | Control::TurnStation(_)
                | Control::Commit
                | Control::Cancel
                | Control::Undo
                | Control::Route => false,
            };
            let hovered = self.hover == Some(placed.control);
            let pressed = self.pressed == Some(Region::Control(placed.control));
            self.button(frame, placed, active, hovered, pressed);
        }

        // The side panel's sections, under the tool buttons.
        let x = w - PANEL_W + PAD;
        let sections = self.sections();
        let mut y = TOP_H + PAD;
        text::draw(frame, "TOOLS", x, y, 1, MUTED, w - PAD);
        if !self.towns.is_empty() {
            y = sections.objective;
            text::draw(frame, "OBJECTIVE", x, y, 1, MUTED, w - PAD);
            y += HEADER_H;
            // What to connect, in its fixed lines, then a deadline a line.
            let goal = text::wrap(
                state.objective.as_deref().unwrap_or_default(),
                TEXT,
                PANEL_W - 2 * PAD,
            );
            for line in goal.iter().take(GOAL_LINES as usize) {
                text::draw(frame, line, x, y, TEXT, INK, w - PAD);
                y += LINE_H;
            }
            y = sections.objective + HEADER_H + GOAL_LINES * LINE_H;
            for line in state.medals.iter().take(MEDAL_LINES as usize) {
                text::draw(frame, line, x, y, TEXT, INK, w - PAD);
                y += LINE_H;
            }
            if let Some(overview) = &self.overview {
                text::draw(frame, "OVERVIEW", x, sections.overview, 1, MUTED, w - PAD);
                self.draw_overview(frame, overview, state);
            }
        }
        if let Some(outcome) = &state.outcome {
            y = sections.outcome;
            text::draw(frame, "OUTCOME", x, y, 1, MUTED, w - PAD);
            y += HEADER_H;
            for line in text::wrap(outcome, TEXT, PANEL_W - 2 * PAD) {
                text::draw(frame, &line, x, y, TEXT, INK, w - PAD);
                y += LINE_H;
            }
        }

        // The message bar last, so nothing of the panel runs over it.
        text::rect(frame, 0, h - BOTTOM_H, w, BOTTOM_H, MESSAGE_BAR);
        if let Some(message) = &state.message {
            let y = h - BOTTOM_H + (BOTTOM_H - GLYPH_H) / 2;
            text::draw(frame, message, PAD, y, TEXT, MESSAGE_INK, w - PAD);
        }
    }

    /// The briefing's paragraphs, each with the lines it may take: the
    /// scenario's name, the objective, its deadlines, and the state of
    /// the clock with what to do next.
    fn briefing_lines(&self, state: &ChromeState) -> Vec<(String, Rgb, usize)> {
        let clock = if state.paused {
            "THE CLOCK IS PAUSED."
        } else {
            "THE CLOCK IS RUNNING."
        };
        vec![
            (
                state
                    .scenario
                    .clone()
                    .unwrap_or_else(|| "BRIEFING".to_string()),
                INK,
                1,
            ),
            (state.objective.clone().unwrap_or_default(), INK, 2),
            (state.medals.join(", "), MUTED, 2),
            (format!("{clock} {BRIEFING_NEXT}"), INK, 4),
        ]
    }

    /// One button: its border, its face and its label, with its key at
    /// the right where it has one.
    fn button(
        &self,
        frame: &mut Frame,
        placed: &Placed,
        active: bool,
        hovered: bool,
        pressed: bool,
    ) {
        let (face, ink, hint) = if active {
            (ACTIVE, INK_ON_ACTIVE, INK_ON_ACTIVE)
        } else if pressed {
            (PRESSED, INK, MUTED)
        } else if hovered {
            (HOVER, INK, MUTED)
        } else {
            (BUTTON, INK, MUTED)
        };
        let r = placed.rect;
        text::rect(frame, r.x, r.y, r.w, r.h, BORDER);
        text::rect(frame, r.x + 1, r.y + 1, r.w - 2, r.h - 2, face);
        let y = r.y + (r.h - GLYPH_H) / 2;
        let pad = if placed.hint.is_empty() && matches!(placed.control, Control::Focus(_)) {
            TOWN_PAD
        } else {
            BUTTON_PAD
        };
        text::draw(frame, &placed.label, r.x + pad, y, TEXT, ink, r.right());
        if !placed.hint.is_empty() {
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
    }

    /// The overview map: its picture, the outline of the ground the
    /// viewport shows, and the objective's towns.
    fn draw_overview(&self, frame: &mut Frame, overview: &Overview, state: &ChromeState) {
        let r = overview.rect;
        text::rect(frame, r.x - 1, r.y - 1, r.w + 2, r.h + 2, BORDER);
        for (py, row) in overview.pixels.chunks(r.w as usize).enumerate() {
            for (px, colour) in row.iter().enumerate() {
                plot(frame, r, r.x + px as i64, r.y + py as i64, *colour);
            }
        }
        // The camera's footprint: the outline of what the viewport shows.
        let points: Vec<(i64, i64)> = state
            .footprint
            .iter()
            .filter_map(|at| self.overview_pixel(*at))
            .collect();
        if let (Some(first), Some(last)) = (points.first(), points.last()) {
            let closing = [*last, *first];
            for pair in points.windows(2).chain(std::iter::once(&closing[..])) {
                line(frame, r, pair[0], pair[1], FOOTPRINT);
            }
        }
        // The towns: a mark, and the name beside it.
        for (index, town) in self.towns.iter().enumerate() {
            let Some((x, y)) = self.overview_pixel(town.at) else {
                continue;
            };
            let (x, y) = (
                x.clamp(r.x + 3, r.right() - 4),
                y.clamp(r.y + 3, r.bottom() - 4),
            );
            let ink = if self.selected == Some(index) {
                ACTIVE
            } else {
                INK
            };
            text::rect(frame, x - 3, y - 3, 7, 7, BORDER);
            text::rect(frame, x - 2, y - 2, 5, 5, ink);
            let width = text::width(&town.name, 1);
            let left = if x + 6 + width < r.right() {
                x + 6
            } else {
                x - 6 - width
            };
            let top = (y - 3).clamp(r.y, r.bottom() - 7);
            text::rect(frame, left - 1, top - 1, width + 2, 9, BORDER);
            text::draw(frame, &town.name, left, top, 1, ink, r.right() - 1);
        }
    }
}

/// One pixel of a rectangle, if it is inside it.
fn plot(frame: &mut Frame, rect: Rect, x: i64, y: i64, colour: Rgb) {
    if x < rect.x || y < rect.y || x >= rect.right() || y >= rect.bottom() {
        return;
    }
    let offset = (y as usize * frame.width as usize + x as usize) * 4;
    frame.rgba[offset..offset + 3].copy_from_slice(&colour);
}

/// A straight line of pixels inside a rectangle.
fn line(frame: &mut Frame, rect: Rect, from: (i64, i64), to: (i64, i64), colour: Rgb) {
    let (mut x, mut y) = from;
    let (dx, dy) = ((to.0 - from.0).abs(), -(to.1 - from.1).abs());
    let (sx, sy) = (
        if from.0 < to.0 { 1 } else { -1 },
        if from.1 < to.1 { 1 } else { -1 },
    );
    let mut error = dx + dy;
    loop {
        plot(frame, rect, x, y, colour);
        if (x, y) == to {
            break;
        }
        let twice = 2 * error;
        if twice >= dy {
            error += dy;
            x += sx;
        }
        if twice <= dx {
            error += dx;
            y += sy;
        }
    }
}

/// The whole terrain as a small picture, north up: water, and land
/// shaded from its lowest to its highest point, in whole numbers.
fn thumbnail(terrain: &TerrainLayer, width: i64, height: i64) -> Vec<Rgb> {
    let (rows, cols) = (terrain.rows as i64, terrain.cols as i64);
    if terrain.heights.len() != terrain.rows * terrain.cols || rows < 2 || cols < 2 {
        return vec![MAP_WATER; (width * height) as usize];
    }
    let (low, high) = terrain
        .heights
        .iter()
        .zip(&terrain.water)
        .filter(|(_, water)| !**water)
        .map(|(height, _)| *height)
        .fold((i64::MAX, i64::MIN), |(low, high), height| {
            (low.min(height), high.max(height))
        });
    let (low, span) = if low > high {
        (0, 1)
    } else {
        (low, (high - low).max(1))
    };
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for py in 0..height {
        let row = (py * (rows - 1) / (height - 1).max(1)).clamp(0, rows - 1) as usize;
        for px in 0..width {
            let col = (px * (cols - 1) / (width - 1).max(1)).clamp(0, cols - 1) as usize;
            let index = row * terrain.cols + col;
            let colour = if terrain.water.get(index).copied().unwrap_or(false) {
                MAP_WATER
            } else {
                let t = (terrain.heights[index] - low).clamp(0, span);
                [0, 1, 2].map(|channel| {
                    let (from, to) = (i64::from(MAP_LOW[channel]), i64::from(MAP_HIGH[channel]));
                    (from + (to - from) * t / span) as u8
                })
            };
            pixels.push(colour);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACK: Control = Control::Tool(Tool::Track);
    const SELECT: Control = Control::Tool(Tool::Select);
    const RUN: Control = Control::Clock { paused: false };
    const PAUSE: Control = Control::Clock { paused: true };

    /// A 24 × 32 cell terrain, rising to the north-east, with a water
    /// corner in the south-west.
    fn terrain() -> TerrainLayer {
        let (rows, cols) = (24, 32);
        TerrainLayer {
            rows,
            cols,
            heights: (0..rows * cols)
                .map(|index| {
                    let (row, col) = (index / cols, index % cols);
                    (10 + row + col) as i64 * 16
                })
                .collect(),
            water: (0..rows * cols)
                .map(|index| {
                    let (row, col) = (index / cols, index % cols);
                    row > rows - 6 && col < 6
                })
                .collect(),
        }
    }

    fn towns() -> Vec<Town> {
        vec![
            Town {
                name: "Westville".to_string(),
                at: [200.0, 400.0],
            },
            Town {
                name: "Eastburg".to_string(),
                at: [2400.0, 1800.0],
            },
        ]
    }

    /// A window over the map, with the briefing closed.
    fn mapped() -> Chrome {
        let mut chrome = Chrome::new(800, 600);
        chrome.show_map(Some(&terrain()), &towns());
        chrome
    }

    /// The middle of a control of the plain window, for a click that
    /// hits it.
    fn at(control: Control) -> (f32, f32) {
        at_in(&Chrome::new(800, 600), control)
    }

    /// The middle of a control of a given window.
    fn at_in(chrome: &Chrome, control: Control) -> (f32, f32) {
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
                w: 336,
                h: 270
            }
        );
        // A window smaller than the chrome still has a viewport.
        assert_eq!(Chrome::new(100, 30).viewport().w, 1);
        assert_eq!(Chrome::new(100, 30).viewport().h, 1);
    }

    /// Every control is hit at its middle and nowhere else, no two share a
    /// pixel, and none is over the world but the briefing's Start button,
    /// which lies on its sheet over the world.
    #[test]
    fn the_layout_drawn_is_the_layout_hit_tested() {
        for (width, height) in [(800, 600), (1280, 800), (640, 480)] {
            for chrome in [Chrome::new(width, height), {
                let mut chrome = Chrome::new(width, height);
                chrome.show_map(Some(&terrain()), &towns());
                chrome.open_briefing();
                chrome
            }] {
                let placed: Vec<(Control, Rect)> = chrome.controls();
                for (index, (control, rect)) in placed.iter().enumerate() {
                    let (x, y) = rect.centre();
                    assert_eq!(chrome.control_at(x, y), Some(*control));
                    if *control == Control::Start {
                        assert!(chrome.briefing_rect().contains(x, y));
                    } else {
                        assert!(
                            !chrome.viewport().contains(x, y),
                            "{control:?} is over the world"
                        );
                    }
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
                // A pixel of the bar in the gap between the clock and the
                // view is no control either.
                let gap = chrome.rect_of(PAUSE).expect("a control");
                assert_eq!(
                    chrome.control_at(gap.right() as f64 + 5.0, gap.y as f64 + 1.0),
                    None
                );
            }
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
        assert_eq!(chrome.controls().len(), 8, "no towns, no briefing");
        // With the objective's towns: the briefing's control in the top
        // bar, and a button for each town in the panel, one under the
        // other where they do not fit in one row.
        let mapped = mapped();
        assert_eq!(mapped.rect_of(Control::Briefing), rect(410, 3, 110, 22));
        assert_eq!(mapped.rect_of(Control::Focus(0)), rect(616, 288, 114, 22));
        assert_eq!(mapped.rect_of(Control::Focus(1)), rect(616, 314, 102, 22));
        assert_eq!(mapped.overview_rect(), rect(616, 356, 176, 130));
        // Short names stand in one row.
        let mut one_row = Chrome::new(800, 600);
        one_row.show_map(
            Some(&terrain()),
            &[
                Town {
                    name: "Boston".to_string(),
                    at: [200.0, 400.0],
                },
                Town {
                    name: "Buffalo".to_string(),
                    at: [2400.0, 1800.0],
                },
            ],
        );
        assert_eq!(one_row.rect_of(Control::Focus(0)), rect(616, 288, 78, 22));
        assert_eq!(one_row.rect_of(Control::Focus(1)), rect(698, 288, 90, 22));
        assert_eq!(one_row.overview_rect(), rect(616, 330, 176, 130));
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

    /// The briefing is shown and hidden by its own controls, and its
    /// sheet takes the pointer for itself: a click on the sheet is no
    /// click of the world and no click of a control.
    #[test]
    fn the_briefing_is_opened_and_closed_by_its_controls_and_takes_its_own_clicks() {
        let mut chrome = mapped();
        let briefing = at_in(&chrome, Control::Briefing);
        assert!(!chrome.briefing_open());
        assert_eq!(chrome.rect_of(Control::Start), None);
        // The control is hit where it is drawn; the window toggles the
        // briefing when the click is routed.
        assert_eq!(
            chrome.control_at(f64::from(briefing.0), f64::from(briefing.1)),
            Some(Control::Briefing)
        );
        assert_eq!(click(&mut chrome, briefing).clicks, [Control::Briefing]);
        chrome.toggle_briefing();
        assert!(chrome.briefing_open());
        // The sheet lies over the world, at the top of the viewport, and
        // its Start button is on it.
        let sheet = chrome.briefing_rect();
        assert!(chrome.viewport().contains(sheet.x as f64, sheet.y as f64));
        assert!(sheet.bottom() < chrome.viewport().bottom());
        let start = chrome.rect_of(Control::Start).expect("the Start button");
        assert!(sheet.contains(start.x as f64, start.y as f64));
        let start_at = at_in(&chrome, Control::Start);
        // A click on the sheet, beside the button, is nothing at all.
        let on_sheet = (start.right() as f32 + 40.0, start.y as f32 + 4.0);
        let pressed = chrome.route(&poll(Some(on_sheet), true, 100));
        assert_eq!(pressed.world.pointer, PointerState::default());
        let released = chrome.route(&poll(Some(on_sheet), false, 140));
        assert!(released.clicks.is_empty());
        assert!(
            chrome.briefing_open(),
            "the sheet is not dismissed by a click on it"
        );
        // Start dismisses it: the window closes the briefing when the
        // click is routed. The control toggles it back.
        assert_eq!(click(&mut chrome, start_at).clicks, [Control::Start]);
        chrome.close_briefing();
        assert!(!chrome.briefing_open());
        assert_eq!(chrome.rect_of(Control::Start), None);
        chrome.open_briefing();
        assert!(chrome.briefing_open());
        chrome.toggle_briefing();
        assert!(!chrome.briefing_open());
        // Without an objective's towns there is no briefing.
        let mut bare = Chrome::new(800, 600);
        bare.open_briefing();
        assert!(!bare.briefing_open());
        assert_eq!(bare.rect_of(Control::Briefing), None);
    }

    /// A press on the overview navigates: it reports the world point
    /// under the pointer, and the town whose mark it began on. A drag
    /// follows the pointer and focuses no town it passes.
    #[test]
    fn a_gesture_on_the_overview_navigates_and_takes_no_world_input() {
        let mut chrome = mapped();
        let map = chrome.overview_rect().expect("the overview");
        let west = chrome.overview_pixel(towns()[0].at).expect("a pixel");
        let east = chrome.overview_pixel(towns()[1].at).expect("a pixel");
        assert!(map.contains(west.0 as f64, west.1 as f64));
        assert!(map.contains(east.0 as f64, east.1 as f64));

        // A press on a town's mark names the town; the world sees nothing.
        let pressed = chrome.route(&poll(Some((west.0 as f32, west.1 as f32)), true, 100));
        assert_eq!(pressed.world.pointer, PointerState::default());
        let point = pressed.overview.expect("an overview point");
        assert_eq!(point.town, Some(0));
        assert!((point.world[0] - towns()[0].at[0]).abs() < 40.0);
        let released = chrome.route(&poll(Some((west.0 as f32, west.1 as f32)), false, 140));
        assert!(released.clicks.is_empty());
        assert_eq!(
            released.overview, None,
            "the gesture that focused the town moves nothing"
        );

        // A press on open ground, dragged across the other town's mark to
        // a corner: the point follows the pointer and names no town.
        let from = (map.x as f32 + 20.0, map.y as f32 + 20.0);
        let pressed = chrome.route(&poll(Some(from), true, 200));
        assert_eq!(pressed.overview.map(|point| point.town), Some(None));
        let dragged = chrome.route(&poll(Some((east.0 as f32, east.1 as f32)), true, 220));
        assert_eq!(dragged.overview.map(|point| point.town), Some(None));
        assert!(dragged.world.pointer.position.is_none());
        let corner = (map.right() as f32 - 1.0, map.bottom() as f32 - 1.0);
        let released = chrome.route(&poll(Some(corner), false, 240));
        let point = released.overview.expect("the last point");
        assert_eq!(point.town, None);
        assert!(point.world[0] > 2500.0 && point.world[1] > 1900.0);
        assert_eq!(released.world.pointer, PointerState::default());

        // A world gesture that crosses the overview is the world's.
        chrome.route(&poll(Some((300.0, 300.0)), true, 300));
        let over = chrome.route(&poll(Some((east.0 as f32, east.1 as f32)), true, 320));
        assert!(over.overview.is_none());
        assert!(over.world.pointer.primary);
        let released = chrome.route(&poll(Some((east.0 as f32, east.1 as f32)), false, 340));
        assert!(released.overview.is_none());
        assert!(released.clicks.is_empty());

        // The map's corners are the map's corners of the world.
        let north_west = chrome
            .overview_world(map.x as f64, map.y as f64)
            .expect("a world point");
        assert_eq!(north_west, [0.0, 0.0]);
        let south_east = chrome
            .overview_world(map.right() as f64 - 0.5, map.bottom() as f64 - 0.5)
            .expect("a world point");
        assert!(south_east[0] > 2800.0 && south_east[1] > 2100.0);
        assert_eq!(chrome.overview_world(300.0, 300.0), None);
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
            scenario: Some("Go West!".to_string()),
            objective: Some("connect Boston and Buffalo".to_string()),
            medals: vec![
                "gold by 1856".to_string(),
                "silver by 1861".to_string(),
                "bronze by 1866".to_string(),
            ],
            outcome: Some("pending".to_string()),
            message: None,
            footprint: Vec::new(),
            activity: Activity::default(),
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

    /// The window over a map: the overview shows the terrain, the
    /// objective's towns and the outline of what the viewport shows; the
    /// briefing's sheet is lettered over the world.
    #[test]
    fn the_overview_shows_the_map_the_towns_and_the_camera_footprint() {
        let mut chrome = mapped();
        let state = ChromeState {
            scenario: Some("Go West!".to_string()),
            objective: Some("connect Westville and Eastburg".to_string()),
            medals: vec![
                "gold by 1841".to_string(),
                "silver by 1842".to_string(),
                "bronze by 1843".to_string(),
            ],
            outcome: Some("pending".to_string()),
            paused: true,
            ..ChromeState::default()
        };
        let world = Frame::new(608, 550, [10, 20, 30]);
        let plain = chrome.compose(&world, &state);
        let map = chrome.overview_rect().expect("the overview");
        let (wx, wy) = chrome.overview_pixel(towns()[0].at).expect("a pixel");
        let (ex, ey) = chrome.overview_pixel(towns()[1].at).expect("a pixel");
        // The marks are drawn in the panel's ink, over the map's picture.
        assert_eq!(plain.pixel(wx as u32, wy as u32), INK);
        assert_eq!(plain.pixel(ex as u32, ey as u32), INK);
        // The map's picture: water in the south-west corner, land
        // elsewhere, shaded by height.
        assert_eq!(
            plain.pixel((map.x + 2) as u32, (map.bottom() - 3) as u32),
            MAP_WATER
        );
        let north_east = plain.pixel((map.right() - 3) as u32, (map.y + 2) as u32);
        let middle = plain.pixel((map.x + map.w / 2) as u32, (map.y + map.h / 2) as u32);
        assert_ne!(north_east, MAP_WATER);
        assert_ne!(north_east, middle, "higher ground is lighter");
        assert!(north_east[1] > middle[1]);

        // A footprint is drawn in its own colour, inside the overview.
        let mut seen = state.clone();
        seen.footprint = vec![
            [400.0, 400.0],
            [1200.0, 400.0],
            [1200.0, 1200.0],
            [400.0, 1200.0],
        ];
        let with_footprint = chrome.compose(&world, &seen);
        let drawn = (map.x..map.right())
            .flat_map(|x| (map.y..map.bottom()).map(move |y| (x, y)))
            .filter(|(x, y)| with_footprint.pixel(*x as u32, *y as u32) == FOOTPRINT)
            .count();
        assert!(drawn >= 20, "{drawn} footprint pixels");
        // Another footprint is another outline.
        seen.footprint = vec![[2000.0, 1500.0], [2600.0, 1500.0], [2600.0, 2000.0]];
        assert_ne!(chrome.compose(&world, &seen).rgba, with_footprint.rgba);

        // The selected town is marked in the active colour.
        chrome.select(1);
        let selected = chrome.compose(&world, &state);
        assert_eq!(selected.pixel(ex as u32, ey as u32), ACTIVE);
        assert_eq!(selected.pixel(wx as u32, wy as u32), INK);

        // The briefing is lettered over the world, inside its sheet, and
        // its Start button is drawn on the sheet, not under it.
        chrome.open_briefing();
        let briefed = chrome.compose(&world, &state);
        let sheet = chrome.briefing_rect();
        assert_eq!(
            briefed.pixel((sheet.x + 2) as u32, (sheet.y + 2) as u32),
            PANEL
        );
        let start = chrome.rect_of(Control::Start).expect("Start");
        assert_eq!(
            briefed.pixel((start.x + 3) as u32, (start.y + 3) as u32),
            BUTTON
        );
        assert_ne!(briefed.rgba, selected.rgba);
        let lettered = (sheet.x..sheet.right())
            .flat_map(|x| (sheet.y..sheet.bottom()).map(move |y| (x, y)))
            .any(|(x, y)| briefed.pixel(x as u32, y as u32) == INK);
        assert!(lettered, "the briefing's words");
    }

    /// The selected tool's panel: over the world's bottom-left corner,
    /// clear of the briefing's sheet, with the tool's own buttons. It
    /// takes the pointer for itself.
    #[test]
    fn the_tool_panel_shows_the_selected_tool_and_takes_its_own_clicks() {
        let mut chrome = mapped();
        assert_eq!(
            chrome.activity_rect(),
            None,
            "the Select tool has no options"
        );
        assert!(chrome
            .controls()
            .iter()
            .all(|(control, _)| !matches!(control, Control::Commit | Control::Route)));

        chrome.set_tool(Tool::Station);
        let station = chrome.activity_rect().expect("the Station panel");
        let viewport = chrome.viewport();
        assert_eq!(station.x, viewport.x + PAD);
        assert_eq!(station.bottom(), viewport.bottom() - PAD);
        assert!(
            station.y > chrome.briefing_rect().bottom(),
            "clear of the briefing"
        );
        for control in [Control::TurnStation(-1), Control::TurnStation(1)] {
            let button = chrome.rect_of(control).expect("a heading button");
            assert!(station.contains(button.x as f64, button.y as f64));
        }
        // A click on the panel, beside its buttons, is nothing at all.
        let on_panel = (station.x as f32 + 200.0, station.y as f32 + 20.0);
        let pressed = chrome.route(&poll(Some(on_panel), true, 100));
        assert_eq!(pressed.world.pointer, PointerState::default());
        let released = chrome.route(&poll(Some(on_panel), false, 140));
        assert!(released.clicks.is_empty());

        chrome.set_tool(Tool::Track);
        let track = chrome.activity_rect().expect("the Track panel");
        assert!(track.y < station.y, "two rows of buttons");
        for control in [
            Control::Commit,
            Control::Cancel,
            Control::Undo,
            Control::Route,
        ] {
            let button = chrome.rect_of(control).expect("a track button");
            assert!(track.contains(button.x as f64, button.y as f64));
        }
        assert_eq!(
            chrome.rect_of(Control::TurnStation(1)),
            None,
            "another tool's buttons are gone"
        );
        // The buttons are hit where they are drawn. The tool's own
        // buttons lie on its panel, over the world, which they take for
        // themselves; no other control is over the world.
        for (control, rect) in chrome.controls() {
            let (x, y) = rect.centre();
            assert_eq!(chrome.control_at(x, y), Some(control));
            if matches!(
                control,
                Control::Commit | Control::Cancel | Control::Undo | Control::Route
            ) {
                assert!(track.contains(x, y), "{control:?} is on the tool's panel");
            } else {
                assert!(!viewport.contains(x, y), "{control:?} is over the world");
            }
        }
    }

    /// The panel is drawn with the tool's lines, its refusal and what to
    /// do about it; a cost only when the engine computes one.
    #[test]
    fn the_tool_panel_is_drawn_with_the_tools_lines() {
        let mut chrome = Chrome::new(800, 600);
        chrome.set_tool(Tool::Track);
        let world = Frame::new(608, 550, [10, 20, 30]);
        let rect = chrome.activity_rect().expect("the panel");
        let plain = chrome.compose(&world, &ChromeState::default());
        assert_eq!(plain.pixel((rect.x + 2) as u32, (rect.y + 2) as u32), PANEL);

        let state = ChromeState {
            activity: Activity {
                lines: vec![
                    "2 POINT(S) LAID".to_string(),
                    "SNAP: STATION POINT".to_string(),
                    "GRADE 4.0% YELLOW".to_string(),
                ],
                notice: Some("CrossesFootprint".to_string()),
                next: Some("TURN BEFORE THE BUILDING, OR CANCEL".to_string()),
                cost: None,
            },
            ..ChromeState::default()
        };
        let shown = chrome.compose(&world, &state);
        assert_ne!(shown.rgba, plain.rgba);
        let inked = |frame: &Frame, colour: Rgb| {
            (rect.x..rect.right())
                .flat_map(|x| (rect.y..rect.bottom()).map(move |y| (x, y)))
                .any(|(x, y)| frame.pixel(x as u32, y as u32) == colour)
        };
        assert!(inked(&shown, INK), "the tool's lines");
        assert!(inked(&shown, MESSAGE_INK), "the refusal");

        // No cost line while there is no cost; one when there is.
        let mut costed = state.clone();
        costed.activity.cost = Some("1,000".to_string());
        assert_ne!(chrome.compose(&world, &costed).rgba, shown.rgba);
        assert!(!inked(&shown, ACTIVE));
    }
    /// The overview is drawn only where the panel has room for it.
    #[test]
    fn a_window_too_short_for_the_overview_has_none() {
        assert!(mapped().overview_rect().is_some());
        for height in [480, 400] {
            let mut short = Chrome::new(640, height);
            short.show_map(Some(&terrain()), &towns());
            assert_eq!(short.overview_rect(), None, "{height} high");
            assert_eq!(short.overview_world(700.0, 380.0), None);
            // The towns' buttons are there all the same.
            assert!(short.rect_of(Control::Focus(0)).is_some());
        }
    }
}
