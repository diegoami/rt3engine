//! `rt3play`'s window-free half (milestone 9 claim C4, slice 4, #196): what
//! a window host does between the operating system and the client core,
//! with no window, graphics or wall clock of its own, so it is tested
//! without a display.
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
//! - [`chrome::Chrome`] is the window's own controls around the world
//!   (#310): one layout, drawn and hit-tested, that routes each poll to
//!   the world's host and to the controls.
//! - [`clock::SessionClock`] is the live clock of a session in a window:
//!   the time the window reports into session ticks, and the pause.
//!
//! The window is not hash-checked (C4). It draws the same integer frame the
//! offscreen command hashes, so [`pixels`] is checked against that frame
//! and the live view at a scenario's own view draws the golden frame.

use client_core::input::{Button, InputEvent, Key, Mods};
use client_core::view::ViewState;
use client_core::{Tool, WorldPoint};
use raster2d::{Camera, CameraError, Frame};

pub mod assets;
pub mod chrome;
pub mod clock;
pub mod drawing;
pub mod edge;
pub mod edition;
pub mod fell;
pub mod film;
pub use rt3ctl::goal;
pub mod host;
pub mod keys;
mod landmarks;
mod lasting;
pub mod launch;
mod level;
mod live;
pub mod log;
pub mod news;
pub mod novelty;
pub mod on_card;
pub mod options;
pub mod originals;
mod overlay;
pub use rt3ctl::player;
pub mod railway;
pub mod screen;
mod shots;
pub mod skin;
pub mod sounds;
pub mod store;
mod text;
pub mod together;
pub mod watch;
pub mod window;
pub mod wins;
mod words;
pub mod world;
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
    /// Ask the Track tool to connect the two objective towns.
    RouteObjective,
    /// Turns the camera one yaw step to the left or to the right.
    TurnLeft,
    TurnRight,
    /// Lowers or raises the camera by one pitch preset.
    TiltDown,
    TiltUp,
    /// Switches between the 2D and the 3D view: the host's, not an event.
    ToggleView,
    /// Opens the list of industry (`I`): the controls', not an event.
    Industry,
    /// Opens the log of what happened, or closes it (`H`): the controls', not an event.
    Log,
    /// Puts the panels away, or brings them back (`Tab`): the controls', not an event.
    Panels,
    /// Asks for a town by its first letters (`F`), and goes to the next or the one before of
    /// what the pane is about (`Page Down`, `Page Up`): the controls', not events.
    FindTown,
    Beside(i32),
    /// Goes back to a view the player kept, by its figure, and keeps the one now: the
    /// controls', not events.
    LookAgain(usize),
    KeepView(usize),
    /// A key of the plan of the month: the controls', not an event.
    Plan(crate::keys::PlanKey),
    /// Turns the Station tool's heading by this many steps (milestone 10,
    /// claim C5): the core's `turn_station`, not an event.
    TurnStation(i32),
    Other(u32),
}

/// How the window shows the world: the 2D north-up view, or the 3D view
/// through the orthographic camera turned as the view state says. Both
/// draw one session and share one view state (milestone 10 claims C2 and
/// C8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Projection {
    Planar,
    ThreeD,
}

impl std::fmt::Display for Projection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Projection::Planar => write!(f, "2D"),
            Projection::ThreeD => write!(f, "3D"),
        }
    }
}

/// How far a drag turns the camera, in pixels: one yaw step across, one
/// pitch preset down or up (declared). The world turns with the hand, as
/// a pan moves it: the pointer going right turns the camera left, and
/// going down raises it.
pub const TURN_STEP_PX: f32 = 24.0;

/// Where a pointer is sent when it leaves the world with a button held: so
/// far from any press that its release is a drag, never a click.
const OFF_WORLD: WorldPoint = [1.0e9, 1.0e9];

/// How a view maps the frame's pixels to the world. The 2D view and the 3D
/// view each implement it, so a host's translation of the pointer and of
/// the keys is written once.
pub trait Ground {
    /// The world point under frame pixel `(x, y)`, if the pixel is over the
    /// world.
    fn world(&self, x: f64, y: f64) -> Option<WorldPoint>;
    /// The ground point a zoom keeps still so that the point under the
    /// pixel stays under it.
    fn anchor(&self, x: f64, y: f64) -> Option<WorldPoint>;
    /// The ground point a zoom about the frame's centre keeps still.
    fn centre(&self) -> WorldPoint;
    /// How far the view's content moves when the pointer moves `(dx, dy)`
    /// pixels, so that the ground under the pointer follows it.
    fn drag(&self, dx: f64, dy: f64) -> (f64, f64);
    /// The same for a pointer that comes to `(x, y)`: in perspective the far
    /// ground goes farther than the near.
    fn drag_to(&self, _to: (f64, f64), dx: f64, dy: f64) -> (f64, f64) {
        self.drag(dx, dy)
    }
}

/// The 2D view's ground: the affine inverse of `raster2d`'s projection.
pub struct PlanarGround<'a> {
    view: &'a ViewState,
    width: u32,
    height: u32,
}

/// How large a thing is drawn beside one in the middle, in perspective, that
/// the wheel goes to.
const NEAR_ENOUGH: f64 = 0.3;

/// The 3D view's ground: the heightfield ray cast of `raster3d`, over the
/// scene's terrain. Without a terrain no pixel is over the world.
pub struct TerrainGround<'a> {
    camera: raster3d::Camera3,
    terrain: Option<&'a client_core::scene::TerrainLayer>,
    /// The view's own centre, where a zoom about the frame's centre keeps
    /// still when the centre is over no world.
    centre: WorldPoint,
}

/// Either ground, for a host that can switch views.
pub enum AnyGround<'a> {
    Planar(PlanarGround<'a>),
    Terrain(TerrainGround<'a>),
}

/// The ground of a projection over a view. The 3D view casts against the
/// scene's terrain.
pub fn ground<'a>(
    projection: Projection,
    view: &'a ViewState,
    terrain: Option<&'a client_core::scene::TerrainLayer>,
    width: u32,
    height: u32,
) -> Result<AnyGround<'a>, ViewError> {
    Ok(match projection {
        Projection::Planar => AnyGround::Planar(PlanarGround {
            view,
            width,
            height,
        }),
        Projection::ThreeD => {
            let camera = raster3d::Camera3::of(view, width, height).map_err(ViewError::Camera)?;
            ground_through(camera, view.centre(), terrain)
        }
    })
}

/// The ground as a camera of the caller's sees it, over the view's centre.
pub(crate) fn ground_through(
    camera: raster3d::Camera3,
    centre: WorldPoint,
    terrain: Option<&client_core::scene::TerrainLayer>,
) -> AnyGround<'_> {
    AnyGround::Terrain(TerrainGround {
        camera,
        terrain,
        centre,
    })
}

impl PlanarGround<'_> {
    /// The world point under a pixel of the frame, or `None` outside it:
    /// the 2D view has no world beyond its own frame, as the 3D view has
    /// none beyond the map's edge.
    fn at(&self, x: f64, y: f64) -> Option<WorldPoint> {
        ((0.0..f64::from(self.width)).contains(&x) && (0.0..f64::from(self.height)).contains(&y))
            .then(|| screen_to_world(self.view, self.width, self.height, x, y))
    }
}

impl Ground for PlanarGround<'_> {
    fn world(&self, x: f64, y: f64) -> Option<WorldPoint> {
        self.at(x, y)
    }

    fn anchor(&self, x: f64, y: f64) -> Option<WorldPoint> {
        self.at(x, y)
    }

    fn centre(&self) -> WorldPoint {
        screen_to_world(
            self.view,
            self.width,
            self.height,
            f64::from(self.width) / 2.0,
            f64::from(self.height) / 2.0,
        )
    }

    fn drag(&self, dx: f64, dy: f64) -> (f64, f64) {
        let per_px = self.view.world_per_px();
        (dx * per_px, -dy * per_px)
    }
}

impl TerrainGround<'_> {
    /// Whether the pixel is inside the frame. The camera's ray cast has
    /// no frame edge of its own, and there is no world outside the frame.
    fn inside(&self, x: f64, y: f64) -> bool {
        (0.0..f64::from(self.camera.width())).contains(&x)
            && (0.0..f64::from(self.camera.height())).contains(&y)
    }
}

impl Ground for TerrainGround<'_> {
    fn world(&self, x: f64, y: f64) -> Option<WorldPoint> {
        if !self.inside(x, y) {
            return None;
        }
        let hit = self.camera.pick(self.terrain?, x, y)?;
        Some([hit.x, hit.z])
    }

    fn anchor(&self, x: f64, y: f64) -> Option<WorldPoint> {
        if !self.inside(x, y) {
            return None;
        }
        let hit = self.camera.pick(self.terrain?, x, y);
        if self.camera.sighted().is_some() {
            // Over the sky or the far country the view goes on where it looks.
            let near = hit.filter(|hit| {
                let at = [hit.x, hit.y, hit.z].map(client_core::scene::to_fixed);
                self.camera.nearness(at) >= Some(NEAR_ENOUGH)
            });
            return Some(near.map_or(self.centre, |hit| self.camera.zoom_anchor(&hit)));
        }
        Some(self.camera.zoom_anchor(&hit?))
    }

    fn centre(&self) -> WorldPoint {
        let (width, height) = (
            f64::from(self.camera.width()),
            f64::from(self.camera.height()),
        );
        self.anchor(width / 2.0, height / 2.0)
            .unwrap_or(self.centre)
    }

    fn drag(&self, dx: f64, dy: f64) -> (f64, f64) {
        self.camera.drag(dx, dy)
    }

    fn drag_to(&self, (x, y): (f64, f64), dx: f64, dy: f64) -> (f64, f64) {
        let grabbed =
            (self.camera.sighted()).and_then(|_| self.camera.pick(self.terrain?, x - dx, y - dy));
        let Some(hit) = grabbed else {
            return self.camera.drag(dx, dy);
        };
        let to = self.camera.ground(x, y, hit.y);
        let by = [to[0] - hit.x, to[1] - hit.z];
        // Near the horizon a pixel is a country wide.
        let (far, most) = (by[0].hypot(by[1]), 8.0 * dx.hypot(dy) / self.camera.scale());
        let by = by.map(|part| part * (most / far.max(1e-9)).min(1.0));
        (by[0], by[1])
    }
}

impl Ground for AnyGround<'_> {
    fn world(&self, x: f64, y: f64) -> Option<WorldPoint> {
        match self {
            AnyGround::Planar(ground) => ground.world(x, y),
            AnyGround::Terrain(ground) => ground.world(x, y),
        }
    }

    fn anchor(&self, x: f64, y: f64) -> Option<WorldPoint> {
        match self {
            AnyGround::Planar(ground) => ground.anchor(x, y),
            AnyGround::Terrain(ground) => ground.anchor(x, y),
        }
    }

    fn centre(&self) -> WorldPoint {
        match self {
            AnyGround::Planar(ground) => ground.centre(),
            AnyGround::Terrain(ground) => ground.centre(),
        }
    }

    fn drag(&self, dx: f64, dy: f64) -> (f64, f64) {
        match self {
            AnyGround::Planar(ground) => ground.drag(dx, dy),
            AnyGround::Terrain(ground) => ground.drag(dx, dy),
        }
    }

    fn drag_to(&self, to: (f64, f64), dx: f64, dy: f64) -> (f64, f64) {
        match self {
            AnyGround::Planar(ground) => ground.drag(dx, dy),
            AnyGround::Terrain(ground) => ground.drag_to(to, dx, dy),
        }
    }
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

/// Draws the scene as the window shows it in either view: the 2D view
/// through [`draw`], the 3D view through [`draw_3d`] with the view's own
/// turn. It is the same integer path the offscreen commands hash.
pub fn draw_in(
    scene: &client_core::scene::Scene,
    view: &ViewState,
    projection: Projection,
    width: u32,
    height: u32,
) -> Result<Frame, ViewError> {
    match projection {
        Projection::Planar => draw(scene, view, width, height),
        Projection::ThreeD => draw_3d(scene, view, view.yaw(), view.pitch(), width, height),
    }
}

/// Applies an event's effect on the view: `Zoom`, `Pan` and `Turn`, the
/// only ones a view-only host has a use for. Every other event is for the
/// tools, which need a session (C5) and are not in this slice.
pub fn apply_to_view(view: &mut ViewState, event: &InputEvent) {
    match *event {
        InputEvent::Zoom {
            steps,
            anchor_world,
        } => view.zoom(steps, anchor_world),
        InputEvent::Pan { dx_world, dz_world } => view.pan(dx_world, dz_world),
        InputEvent::Turn { yaw, pitch } => view.turn(yaw, pitch),
        _ => {}
    }
}

/// Turns polls into input events.
#[derive(Debug, Clone, Default)]
pub struct Translator {
    previous: PointerState,
    /// The pixels of a turning drag carried past the last whole step.
    carried: (f32, f32),
    /// For the primary, middle and secondary button, whether its press in
    /// flight was reported: a release is reported only then, so a press
    /// over no world leaves nothing to release.
    reported: [bool; 3],
    /// Whether a drag turns by its pixels, which [`Translator::turned`] tells, and not by steps.
    freely: bool,
    turned: [f32; 2],
}

impl Translator {
    pub fn new() -> Translator {
        Translator::default()
    }

    /// Lets a turning drag be told by its pixels from now on, or by steps.
    pub fn turn_freely(&mut self, freely: bool) {
        self.freely = freely;
    }

    /// How far a turning drag went since this was asked last, across and down.
    pub fn turned(&mut self) -> Option<[f32; 2]> {
        let turned = std::mem::take(&mut self.turned);
        (turned != [0.0; 2]).then_some(turned)
    }

    /// The events of one poll of the 2D view (see [`Translator::poll_on`]).
    pub fn poll(
        &mut self,
        view: &ViewState,
        width: u32,
        height: u32,
        poll: &Poll,
    ) -> Vec<InputEvent> {
        self.poll_on(
            &PlanarGround {
                view,
                width,
                height,
            },
            poll,
        )
    }

    /// The events of one poll over any ground, in order: keys, then the
    /// pointer's moves, presses and releases, then the wheel. Positions are
    /// mapped through `ground` as it is now; apply the events (see
    /// [`apply_to_view`]) after this call, so one poll never maps with a
    /// view an earlier event of the same poll changed.
    ///
    /// A drag with the primary or the middle button held pans so the world
    /// point grabbed stays under the pointer (design section 4: "drag in
    /// Select"). A drag with the secondary button held turns the camera
    /// (milestone 10), by [`TURN_STEP_PX`] a step, the world turning with
    /// the hand; a press and release of it without a drag is still a
    /// cancel. The press and release are reported as well, as the core's
    /// recogniser needs them to tell a click from a drag.
    ///
    /// A pointer over no world (beyond the map's edge in the 3D view)
    /// presses nothing; a press in flight whose pointer leaves the world is
    /// a drag, so its release is never a click.
    pub fn poll_on(&mut self, ground: &dyn Ground, poll: &Poll) -> Vec<InputEvent> {
        let mut events = Vec::new();
        let now = poll.pointer;
        let before = self.previous;
        let world =
            |position: (f32, f32)| ground.world(f64::from(position.0), f64::from(position.1));

        for key in &poll.keys {
            if let Some(event) = key_event(*key, ground) {
                events.push(event);
            }
        }

        if let (Some(position), Some(last)) = (now.position, before.position) {
            if position != last {
                let (dx, dy) = (
                    f64::from(position.0 - last.0),
                    f64::from(position.1 - last.1),
                );
                let held = before.primary || before.middle || before.secondary;
                match world(position) {
                    Some(world) => events.push(InputEvent::PointerMove {
                        id: MOUSE,
                        world,
                        t_ms: poll.t_ms,
                    }),
                    // A press in flight is a drag from here on.
                    None if held => events.push(InputEvent::PointerMove {
                        id: MOUSE,
                        world: OFF_WORLD,
                        t_ms: poll.t_ms,
                    }),
                    None => {}
                }
                if (before.primary && now.primary) || (before.middle && now.middle) {
                    let to = (f64::from(position.0), f64::from(position.1));
                    let (dx_world, dz_world) = ground.drag_to(to, dx, dy);
                    events.push(InputEvent::Pan { dx_world, dz_world });
                }
                if before.secondary && now.secondary && self.freely {
                    self.turned[0] += position.0 - last.0;
                    self.turned[1] += position.1 - last.1;
                } else if before.secondary && now.secondary {
                    // The world turns with the hand, as a pan moves it
                    // with the hand: the pointer going right turns the
                    // camera left, and going down raises it.
                    self.carried.0 += last.0 - position.0;
                    self.carried.1 += position.1 - last.1;
                    let yaw = (self.carried.0 / TURN_STEP_PX).trunc() as i32;
                    let pitch = (self.carried.1 / TURN_STEP_PX).trunc() as i32;
                    self.carried.0 -= yaw as f32 * TURN_STEP_PX;
                    self.carried.1 -= pitch as f32 * TURN_STEP_PX;
                    if yaw != 0 || pitch != 0 {
                        events.push(InputEvent::Turn { yaw, pitch });
                    }
                }
            }
        }
        if let Some(position) = now.position {
            for (index, (down, was, button)) in [
                (now.primary, before.primary, Button::Primary),
                (now.middle, before.middle, Button::Middle),
                (now.secondary, before.secondary, Button::Secondary),
            ]
            .into_iter()
            .enumerate()
            {
                if down && !was {
                    self.reported[index] = match world(position) {
                        Some(world) => {
                            events.push(InputEvent::PointerDown {
                                id: MOUSE,
                                world,
                                button,
                                t_ms: poll.t_ms,
                            });
                            true
                        }
                        None => false,
                    };
                }
            }
        }
        if let Some(position) = now.position.or(before.position) {
            for (index, (down, was)) in [
                (now.primary, before.primary),
                (now.middle, before.middle),
                (now.secondary, before.secondary),
            ]
            .into_iter()
            .enumerate()
            {
                if !down && was && std::mem::replace(&mut self.reported[index], false) {
                    events.push(InputEvent::PointerUp {
                        id: MOUSE,
                        world: world(position).unwrap_or(OFF_WORLD),
                        t_ms: poll.t_ms,
                    });
                }
            }
        }
        if now.wheel != 0.0 && now.wheel.is_finite() {
            if let Some(position) = now.position {
                if let Some(anchor_world) =
                    ground.anchor(f64::from(position.0), f64::from(position.1))
                {
                    events.push(InputEvent::Zoom {
                        steps: if now.wheel > 0.0 { 1 } else { -1 },
                        anchor_world,
                    });
                }
            }
        }

        self.previous = PointerState { wheel: 0.0, ..now };
        events
    }
}

fn key_event(key: HostKey, ground: &dyn Ground) -> Option<InputEvent> {
    // An arrow moves the view that way, so the content moves the other way:
    // a drag of the content is the inverse.
    let step = ARROW_STEP_PX;
    let pan = |dx: f64, dy: f64| {
        let (dx_world, dz_world) = ground.drag(dx, dy);
        InputEvent::Pan { dx_world, dz_world }
    };
    Some(match key {
        HostKey::Left => pan(step, 0.0),
        HostKey::Right => pan(-step, 0.0),
        HostKey::Up => pan(0.0, step),
        HostKey::Down => pan(0.0, -step),
        HostKey::Plus | HostKey::Minus => InputEvent::Zoom {
            steps: if key == HostKey::Plus { 1 } else { -1 },
            anchor_world: ground.centre(),
        },
        HostKey::Enter => InputEvent::Key {
            key: Key::Enter,
            mods: Mods::default(),
        },
        HostKey::Escape => InputEvent::Key {
            key: Key::Escape,
            mods: Mods::default(),
        },
        HostKey::TurnLeft => InputEvent::Turn { yaw: -1, pitch: 0 },
        HostKey::TurnRight => InputEvent::Turn { yaw: 1, pitch: 0 },
        HostKey::TiltDown => InputEvent::Turn { yaw: 0, pitch: -1 },
        HostKey::TiltUp => InputEvent::Turn { yaw: 0, pitch: 1 },
        // The session host answers these itself; the core has no event for them.
        HostKey::Undo
        | HostKey::Tool(_)
        | HostKey::RouteObjective
        | HostKey::ToggleView
        | HostKey::Industry
        | HostKey::Log
        | HostKey::Panels
        | HostKey::Plan(_)
        | HostKey::FindTown
        | HostKey::Beside(_)
        | HostKey::LookAgain(_)
        | HostKey::KeepView(_)
        | HostKey::TurnStation(_) => return None,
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
    use client_core::view::{DEFAULT_PITCH, DEFAULT_YAW};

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

    /// A small flat terrain, over which a view's frame reaches past the
    /// edges.
    fn flat() -> client_core::scene::TerrainLayer {
        client_core::scene::TerrainLayer {
            rows: 12,
            cols: 12,
            heights: vec![10 * 16; 144],
            water: vec![false; 144],
            by_cell: false,
        }
    }

    /// A view over the middle of [`flat`], at the Game zoom, looking north
    /// at the flattest pitch: a pixel right is 2.875 units east and a pixel
    /// down about 8.4 units south of the centre, so the twelve-cell terrain
    /// is 384 px wide and about 131 px tall on the screen, and the frame
    /// shows ground far beyond it.
    fn tiny_view() -> ViewState {
        let mut view = ViewState::at([460.0, 460.0], 32).expect("a zoom");
        view.turn(-i32::from(DEFAULT_YAW), -i32::from(DEFAULT_PITCH));
        view
    }
    /// Over no world a pointer presses nothing, and a press in flight whose
    /// pointer leaves the world is a drag: its release is never a click.
    #[test]
    fn a_pointer_that_leaves_the_world_presses_nothing_and_ends_a_press_as_a_drag() {
        let terrain = flat();
        let view = tiny_view();
        let ground = ground(Projection::ThreeD, &view, Some(&terrain), 800, 600).expect("ground");
        let over = ground
            .world(400.0, 300.0)
            .expect("the centre is over the terrain");
        // Beyond the terrain's south edge, below it on the screen.
        let off = (400.0, 590.0);
        assert!(
            ground.world(off.0, off.1).is_none(),
            "{off:?} is over no world"
        );
        let mut translator = Translator::new();
        let at = |position: Option<(f32, f32)>, held: bool| Poll {
            pointer: PointerState {
                position,
                primary: held,
                ..PointerState::default()
            },
            keys: Vec::new(),
            t_ms: 0,
        };
        // A press over no world is nothing, and neither is its release.
        let events = translator.poll_on(&ground, &at(Some((400.0, 590.0)), true));
        assert!(events.is_empty(), "{events:?}");
        let events = translator.poll_on(&ground, &at(Some((400.0, 590.0)), false));
        assert!(events.is_empty(), "{events:?}");
        // A press on the world (after the pointer has moved there), then
        // the pointer leaves it, then releases.
        let _ = translator.poll_on(&ground, &at(Some((400.0, 300.0)), false));
        let events = translator.poll_on(&ground, &at(Some((400.0, 300.0)), true));
        assert_eq!(
            events,
            vec![InputEvent::PointerDown {
                id: MOUSE,
                world: over,
                button: Button::Primary,
                t_ms: 0,
            }]
        );
        let events = translator.poll_on(&ground, &at(Some((400.0, 590.0)), true));
        let r#move = events
            .iter()
            .find(|event| matches!(event, InputEvent::PointerMove { .. }))
            .expect("the leaving move is reported");
        match r#move {
            InputEvent::PointerMove { world, .. } => {
                assert!(world[0] > 1.0e8, "far from any press: {world:?}")
            }
            other => unreachable!("{other:?}"),
        }
        let events = translator.poll_on(&ground, &at(Some((400.0, 590.0)), false));
        match events.as_slice() {
            [InputEvent::PointerUp { world, .. }] => assert!(world[0] > 1.0e8, "{world:?}"),
            other => panic!("{other:?}"),
        }
        // The core reads that as a drag, never a click: the recogniser sees
        // the press, a far move and the release.
        let mut recogniser = client_core::input::ClickRecogniser::default();
        recogniser.feed(
            &InputEvent::PointerDown {
                id: 0,
                world: over,
                button: Button::Primary,
                t_ms: 0,
            },
            1.0,
        );
        assert!(recogniser
            .feed(
                &InputEvent::PointerMove {
                    id: 0,
                    world: OFF_WORLD,
                    t_ms: 10
                },
                1.0
            )
            .is_none());
        assert_eq!(
            recogniser.feed(
                &InputEvent::PointerUp {
                    id: 0,
                    world: OFF_WORLD,
                    t_ms: 20
                },
                1.0
            ),
            None,
            "no click"
        );
    }

    /// Outside the frame there is no world, in either view: the 2D
    /// view's inverse is defined over the frame's pixels only, and the 3D
    /// view's ray cast is not followed past the frame's edge, where the
    /// window's own controls are (#310).
    #[test]
    fn outside_the_frame_there_is_no_world_in_either_view() {
        let view = view();
        let planar = PlanarGround {
            view: &view,
            width: 800,
            height: 600,
        };
        assert!(planar.world(400.0, 300.0).is_some());
        assert!(planar.anchor(400.0, 300.0).is_some());
        for (x, y) in [(-1.0, 300.0), (800.0, 300.0), (400.0, -1.0), (400.0, 600.0)] {
            assert_eq!(planar.world(x, y), None, "2D ({x}, {y})");
            assert_eq!(planar.anchor(x, y), None, "2D ({x}, {y})");
        }

        // A terrain wider than the frame, so the ray through a pixel
        // beyond the frame's right edge would meet it.
        let terrain = client_core::scene::TerrainLayer {
            rows: 40,
            cols: 40,
            heights: vec![10 * 16; 1600],
            water: vec![false; 1600],
            by_cell: false,
        };
        let mut view = ViewState::at([1840.0, 1840.0], 32).expect("a zoom");
        view.turn(-i32::from(DEFAULT_YAW), -i32::from(DEFAULT_PITCH));
        let ground = ground(Projection::ThreeD, &view, Some(&terrain), 800, 600).expect("ground");
        assert!(
            ground.world(799.0, 300.0).is_some(),
            "the last column is in the frame"
        );
        assert!(ground.anchor(799.0, 300.0).is_some());
        for (x, y) in [(800.0, 300.0), (-1.0, 300.0), (400.0, -1.0), (400.0, 600.0)] {
            assert_eq!(ground.world(x, y), None, "3D ({x}, {y})");
            assert_eq!(ground.anchor(x, y), None, "3D ({x}, {y})");
        }
        // The centre of the frame is still the view's own.
        assert!(ground.centre()[0].is_finite());
    }

    /// A drag with the secondary button turns the world with the hand: the
    /// pointer going right turns the camera left and going down raises it,
    /// a step for every [`TURN_STEP_PX`] pixels and the rest carried; a
    /// secondary press and release without a drag is still a cancel press.
    #[test]
    fn a_secondary_drag_turns_the_world_with_the_hand() {
        let terrain = flat();
        let view = tiny_view();
        let ground = ground(Projection::ThreeD, &view, Some(&terrain), 800, 600).expect("ground");
        let mut translator = Translator::new();
        let drag = |translator: &mut Translator, from: (f32, f32), to: (f32, f32)| {
            let state = |at: (f32, f32), held: bool| Poll {
                pointer: PointerState {
                    position: Some(at),
                    secondary: held,
                    ..PointerState::default()
                },
                keys: Vec::new(),
                t_ms: 0,
            };
            let _ = translator.poll_on(&ground, &state(from, false));
            let pressed = translator.poll_on(&ground, &state(from, true));
            let moved = translator.poll_on(&ground, &state(to, true));
            let released = translator.poll_on(&ground, &state(to, false));
            (pressed, moved, released)
        };
        let (pressed, moved, _) = drag(&mut translator, (373.0, 290.0), (427.0, 320.0));
        assert!(matches!(
            pressed.as_slice(),
            [InputEvent::PointerDown {
                button: Button::Secondary,
                ..
            }]
        ));
        let turns: Vec<InputEvent> = moved
            .iter()
            .filter(|event| matches!(event, InputEvent::Turn { .. }))
            .copied()
            .collect();
        assert_eq!(
            turns,
            vec![InputEvent::Turn { yaw: -2, pitch: 1 }],
            "{moved:?}"
        );
        // Applied to a copy of the view the ground was made from: the
        // camera turns as the events say.
        let mut turned = view;
        for event in &moved {
            apply_to_view(&mut turned, event);
        }
        assert_eq!(
            (turned.yaw(), turned.pitch()),
            (
                (i32::from(view.yaw()) - 2).rem_euclid(i32::from(client_core::view::YAW_STEPS))
                    as u8,
                view.pitch() + 1
            )
        );
        // Six pixels of that drag were carried: eighteen more is a step.
        let (_, moved, _) = drag(&mut translator, (373.0, 290.0), (391.0, 290.0));
        assert!(
            moved
                .iter()
                .any(|event| matches!(event, InputEvent::Turn { yaw: -1, pitch: 0 })),
            "{moved:?}"
        );
        // A secondary click without a drag reports its press and release,
        // which the core's recogniser turns into a cancel.
        let (pressed, moved, released) = drag(&mut translator, (373.0, 290.0), (373.0, 290.0));
        assert!(matches!(
            pressed.as_slice(),
            [InputEvent::PointerDown { .. }]
        ));
        assert!(
            released
                .iter()
                .all(|event| matches!(event, InputEvent::PointerUp { .. })),
            "{released:?}"
        );
        assert!(!moved
            .iter()
            .any(|event| matches!(event, InputEvent::Turn { .. })));
    }

    /// `Q`, `E`, `R` and `F` are turns; `V`, undo and the tools are the
    /// host's and are no event. In the 2D view the same keys turn the view
    /// state too: it is the camera's, whichever view draws it.
    #[test]
    fn the_turning_keys_are_turns_and_the_view_keys_are_the_hosts() {
        let mut view = tiny_view();
        let planar = PlanarGround {
            view: &view,
            width: 800,
            height: 600,
        };
        let keys = |keys: Vec<HostKey>| Poll {
            keys,
            ..Poll::default()
        };
        let mut translator = Translator::new();
        let events = translator.poll_on(
            &planar,
            &keys(vec![
                HostKey::TurnLeft,
                HostKey::TurnRight,
                HostKey::TiltDown,
                HostKey::TiltUp,
                HostKey::ToggleView,
                HostKey::Undo,
                HostKey::Tool(Tool::Select),
            ]),
        );
        assert_eq!(
            events,
            vec![
                InputEvent::Turn { yaw: -1, pitch: 0 },
                InputEvent::Turn { yaw: 1, pitch: 0 },
                InputEvent::Turn { yaw: 0, pitch: -1 },
                InputEvent::Turn { yaw: 0, pitch: 1 },
            ]
        );
        for event in &events {
            apply_to_view(&mut view, event);
        }
        assert_eq!((view.yaw(), view.pitch()), (0, 0), "the four turns cancel");
    }

    #[test]
    fn pixels_pack_the_frame_as_0rgb() {
        let mut frame = Frame::new(2, 1, [1, 2, 3]);
        frame.rgba[4..8].copy_from_slice(&[0xAB, 0xCD, 0xEF, 255]);
        assert_eq!(pixels(&frame), [0x0001_0203, 0x00AB_CDEF]);
    }
}
