//! `raster3d`: draws a [`Scene`] into an RGBA frame through an
//! orthographic camera, with **integer arithmetic only** (milestone 10
//! claim C1; decision 0007).
//!
//! The camera turns about the vertical in whole yaw steps and looks down
//! at one of a few pitch presets ([`YAW_STEPS`], [`PITCH_DEGREES`]); its
//! default is the isometric preset. It shares the 2D view's view state (a
//! ground point and a zoom), so a host switches between the two views of
//! one session; the projection, the depth ordering and the ray cast are
//! this crate's own, as the design reserves (`docs/m9-client-ui.md`,
//! section 1).
//!
//! What is drawn is **declared geometry**: the terrain relief from the
//! scene's heights, track draped on it, footprints and trains as volumes.
//! No original model is involved yet (milestone 10 claim C3 brings them).
//!
//! **The same frame everywhere.** Sines and cosines come from a fixed-point
//! table, the projection divides integers, faces are filled by edge
//! functions at pixel centres with a depth buffer, and shading is
//! quantised to whole levels: so a scene and a camera give one frame, and
//! one [`frame_hash`], on every platform.
//!
//! **Picking is the inverse of the projection**: [`Camera3::pick`] casts
//! the pixel's ray against the same heights the mesh is built from.

mod angles;
mod grove;
mod lens;
mod mesh;
mod painted;
mod pick;
mod raster;
mod track;

pub use angles::{DEFAULT_PITCH, DEFAULT_YAW, PITCH_DEGREES, YAW_STEPS};
pub use grove::{Grove, Planted, TREES_FROM};
pub use lens::{dragged, Sighted, DISTANCES, FOCAL_HEIGHTS, NEAR, WHEEL_STEP};
pub use mesh::{
    Laid, BLOCK_PIXELS, BUILDING_HEIGHT, CENTRE_LINE_HALF_WIDTH, CENTRE_LINE_LIFT, DRAP_STEP,
    MAX_BLOCK_CELLS, SKIRT_DEPTH, STATION_HEIGHT, TRACK_LIFT, VEHICLE_HEIGHT, VEHICLE_LIFT,
    VOLUME_SINK,
};
pub use painted::{Painted, EDGE, RIVER, SEA, SKY};
pub use pick::{ground_at, Hit};
pub use raster::{
    shaded, Layer, Solid, Stop, Stretch, Strip, Strips, Tints, CLIP_MARGIN_PX, COORDINATE_LIMIT,
};
pub use raster2d::{CameraError, Frame, Rgb};
pub use track::{
    BALLAST_HALF_WIDTH, BED_HALF_WIDTH, CLOSE_PIXELS, DASH_LENGTH, DASH_PIXELS, DASH_SPACING,
    FAR_CORE_PIXELS, FAR_LINE_PIXELS, FORESHORTENED, JOIN_REACH, JOIN_TOLERANCE, RAIL_OFFSET,
    RAIL_WIDTH, SLEEPER_HALF_LENGTH, SLEEPER_SPACING, SLEEPER_WIDTH, STATION_REACH, STRIP_PIXELS,
};

use client_core::scene::{
    fixed_point, FixedPoint, Scene, TerrainLayer, CELL_UNITS, FIXED_PER_UNIT,
};
use client_core::view::{ViewState, ZoomLevel};
use raster2d::palette;

/// A projected depth is a 256th of a world unit: the depth numerator is in
/// 2^64ths (a coordinate in 1/16 steps times two angles in 2^-30).
const DEPTH_SHIFT: u32 = 56;

/// Subpixels per pixel, as in `raster2d`.
const SUB: i64 = raster2d::SUB;

/// A projected vertex with a texture coordinate.
pub(crate) use raster::Textured;
/// A projected vertex: screen subpixels and depth.
pub(crate) use raster::Vertex;

/// Where the 3D view looks: the 2D view's ground point and zoom, seen
/// through a yaw step and a pitch preset, into a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera3 {
    centre: FixedPoint,
    px_per_cell: i64,
    width: u32,
    height: u32,
    yaw: u8,
    pitch: u8,
    sin_yaw: i64,
    cos_yaw: i64,
    sin_pitch: i64,
    cos_pitch: i64,
    /// So many degrees steeper than a lens would look down by itself.
    raise: f64,
    /// In perspective, where there is one ([`Camera3::with_lens`]).
    lens: Option<lens::Lens>,
}

impl Camera3 {
    /// A camera over `view` at yaw step `yaw` and pitch preset `pitch`,
    /// with sides of 1 to [`client_core::scenario::MAX_FRAME_SIDE`] pixels.
    /// The view's zoom must be one of the zooms.
    pub fn new(
        view: &ViewState,
        yaw: u8,
        pitch: u8,
        width: u32,
        height: u32,
    ) -> Result<Camera3, CameraError> {
        let side = |value: u32| (1..=client_core::scenario::MAX_FRAME_SIDE).contains(&value);
        if !client_core::scenario::ZOOMS.contains(&view.px_per_cell()) {
            return Err(CameraError::Zoom(view.px_per_cell()));
        }
        if !side(width) || !side(height) {
            return Err(CameraError::Size { width, height });
        }
        let yaw = yaw % YAW_STEPS;
        let pitch = pitch % PITCH_DEGREES.len() as u8;
        let (sin_yaw, cos_yaw) = angles::yaw(yaw);
        let (sin_pitch, cos_pitch) = angles::pitch(pitch);
        Ok(Camera3 {
            centre: fixed_point(view.centre()),
            px_per_cell: i64::from(view.px_per_cell()),
            width,
            height,
            yaw,
            pitch,
            sin_yaw,
            cos_yaw,
            sin_pitch,
            cos_pitch,
            raise: 0.0,
            lens: None,
        })
    }

    /// The same camera over the world's origin.
    pub(crate) fn over_origin(&self) -> Camera3 {
        Camera3 {
            centre: [0, 0],
            ..*self
        }
    }

    pub fn yaw(&self) -> u8 {
        self.yaw
    }

    /// A camera over `view` turned as the view's own state says: its yaw
    /// step and pitch preset.
    pub fn of(view: &ViewState, width: u32, height: u32) -> Result<Camera3, CameraError> {
        Camera3::new(view, view.yaw(), view.pitch(), width, height)
    }

    pub fn pitch(&self) -> u8 {
        self.pitch
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub(crate) fn px_per_cell(&self) -> i64 {
        self.px_per_cell
    }

    /// The zoom level of the camera's scale.
    pub fn zoom(&self) -> ZoomLevel {
        match self.px_per_cell {
            1 | 2 => ZoomLevel::Overview,
            8 => ZoomLevel::Region,
            32 => ZoomLevel::Game,
            64 => ZoomLevel::Close,
            128 => ZoomLevel::Detail,
            _ => ZoomLevel::Street,
        }
    }

    /// A world point `[x, y, z]` in the scene's fixed point (1/16 unit) on
    /// the screen, in subpixels from the top-left corner, and its depth.
    /// Screen x grows east of the centre, screen y grows downward; a
    /// higher point is higher on the screen.
    pub(crate) fn project(&self, point: [i64; 3]) -> Vertex {
        if let Some(lens) = &self.lens {
            return lens.project(self, point);
        }
        // One world unit is 16 fixed steps and each sine and cosine is in
        // 2^-30. The screen's x and the distance along the view take one
        // angle; the height's share of them takes one angle too and is
        // brought to the two angles of the ground's share, so the vertical
        // and the depth are in 2^64ths of a world unit.
        //
        // A floor of a floor is the floor by both divisors at once, so the
        // powers of two are shifted out and what is left is divided in 64 bits.
        let cell = CELL_UNITS * FIXED_PER_UNIT;
        let (dx, dy, dz) = (
            point[0] - self.centre[0],
            point[1],
            point[2] - self.centre[1],
        );
        let right =
            i128::from(dx) * i128::from(self.cos_yaw) - i128::from(dz) * i128::from(self.sin_yaw);
        let along =
            i128::from(dx) * i128::from(self.sin_yaw) + i128::from(dz) * i128::from(self.cos_yaw);
        let height = i128::from(dy) * i128::from(1 << 30);
        let up = height * i128::from(self.cos_pitch) + along * i128::from(self.sin_pitch);
        let depth = along * i128::from(self.cos_pitch) - height * i128::from(self.sin_pitch);
        let scale = i128::from(self.px_per_cell) * i128::from(SUB);
        let clamp = |value: i64| value.clamp(-COORDINATE_LIMIT, COORDINATE_LIMIT);
        // Far beyond any coordinate that is kept, and in 64 bits.
        let short = |value: i128| value.clamp(-(1 << 60), 1 << 60) as i64;
        Vertex {
            sx: clamp(
                i64::from(self.width) * SUB / 2 + short((right * scale) >> 30).div_euclid(cell),
            ),
            sy: clamp(
                i64::from(self.height) * SUB / 2 - short((up * scale) >> 60).div_euclid(cell),
            ),
            depth: (depth >> DEPTH_SHIFT) as i64,
        }
    }
}

/// Draws the scene through the camera: terrain relief and the map's edge
/// walls, then track, footprints and trains, each as solid faces against a
/// depth buffer.
pub fn render(scene: &Scene, camera: &Camera3) -> Frame {
    backdrop(scene, camera).frame
}

/// A scene as drawn, with how deep each pixel of it lies, so that more can be
/// drawn into it.
#[derive(Debug, Clone)]
pub struct Backdrop {
    pub frame: Frame,
    depth: Vec<i64>,
    /// Whether it has a painted ground, and so its light on the models.
    sun: bool,
    /// How many cores draw what comes over it.
    cores: usize,
}

/// How far a line on the ground may lie under what is drawn there and still be
/// seen, in world units: the ground between the line's ends is not quite flat.
const LINE_SINK: i64 = 30;

impl Backdrop {
    /// Draws a line of single pixels between two world points in the scene's
    /// fixed point, mixed into what is there by `share` of 256 and hidden behind
    /// what stands before it. It keeps no depth: it lies on the ground.
    pub fn ground_line(&mut self, camera: &Camera3, ends: [[i64; 3]; 2], colour: Rgb, share: u32) {
        let [a, b] = ends.map(|end| camera.project(end));
        let (width, height) = (i64::from(self.frame.width), i64::from(self.frame.height));
        let (dx, dy) = (b.sx - a.sx, b.sy - a.sy);
        let steps = dx.abs().max(dy.abs()) / SUB + 1;
        // No line on the ground is as long: its end is out of all bounds.
        if steps > 4 * (width + height) {
            return;
        }
        for step in 0..=steps {
            let along = |from: i64, by: i64| from + by * step / steps;
            let (x, y) = (
                along(a.sx, dx).div_euclid(SUB),
                along(a.sy, dy).div_euclid(SUB),
            );
            if !(0..width).contains(&x) || !(0..height).contains(&y) {
                continue;
            }
            let at = (y * width + x) as usize;
            let depth = along(a.depth, b.depth - a.depth) - LINE_SINK * 256;
            if i128::from(depth) << raster::GRAD_BITS > i128::from(self.depth[at]) {
                continue;
            }
            for (under, over) in self.frame.rgba[at * 4..at * 4 + 3].iter_mut().zip(colour) {
                let mixed = u32::from(*under) * (256 - share) + u32::from(over) * share;
                *under = (mixed >> 8) as u8;
            }
        }
    }
}

impl Backdrop {
    /// Plants the trees of the map that stand in view, but for those on a place
    /// that is `cleared`: under a track, or where a house is.
    pub fn plant(
        &mut self,
        camera: &Camera3,
        terrain: &TerrainLayer,
        grove: &Grove,
        cleared: &dyn Fn(client_core::WorldPoint) -> bool,
    ) {
        let (_, _, south, north) = mesh::visible(terrain, camera);
        grove::draw(
            (&mut self.frame, &mut self.depth),
            camera,
            grove,
            (south, north),
            cleared,
            self.cores,
        );
    }
}

/// [`render`], keeping the depths.
pub fn backdrop(scene: &Scene, camera: &Camera3) -> Backdrop {
    backdrop_on(scene, camera, None)
}

/// [`backdrop`] with the terrain drawn from the map's painted ground, and the
/// sky's colour beyond the map. A ground of another terrain's size is not used.
pub fn backdrop_on(scene: &Scene, camera: &Camera3, ground: Option<&Painted>) -> Backdrop {
    backdrop_by(raster::cores(), scene, camera, ground)
}

/// [`backdrop_on`] with so many cores: the picture is the same with any number.
pub fn backdrop_by(
    cores: usize,
    scene: &Scene,
    camera: &Camera3,
    ground: Option<&Painted>,
) -> Backdrop {
    let terrain = scene.terrain.as_ref();
    let ground = ground.filter(|ground| terrain.is_some_and(|terrain| ground.fits(terrain)));
    let beyond = if ground.is_some() {
        SKY
    } else {
        palette::BACKGROUND
    };
    let mut target = raster::Target::new(camera.width, camera.height, ground.is_some());
    mesh::draw(&mut target, scene, camera, ground);
    let sheet = ground.map(|ground| ground.sheet(camera.px_per_cell()));
    let (frame, depth) = target.draw(camera, beyond, sheet.as_ref(), cores);
    Backdrop {
        frame,
        depth,
        sun: ground.is_some(),
        cores,
    }
}

/// Draws the trains and models of `scene` into a copy of `behind`, the same
/// view of the rest over `terrain`: what moves, without drawing again what
/// stands still.
pub fn render_over(
    behind: &Backdrop,
    terrain: Option<&TerrainLayer>,
    scene: &Scene,
    camera: &Camera3,
) -> Frame {
    let mut frame = behind.frame.clone();
    let mut target = raster::Target::new(frame.width, frame.height, behind.sun);
    mesh::draw_over(&mut target, terrain, scene, camera);
    target.draw_over(camera, &mut frame, &behind.depth);
    frame
}

/// The track of a scene, or the footprints and the trains, that no model stands
/// for, as faces in the world, for a renderer that draws `camera`'s view by
/// itself. None for a camera without a lens.
pub fn solids(
    scene: &Scene,
    what: Laid,
    terrain: Option<&TerrainLayer>,
    camera: &Camera3,
) -> Vec<Solid> {
    match camera.sighted() {
        Some(_) => mesh::solids(scene, what, terrain, camera, None).0,
        None => Vec::new(),
    }
}

/// The track of a scene as [`solids`] has it, but for its bed, sleepers, rails and ends:
/// those are to be drawn with the original's sheet, tinted as `tints` says.
pub fn track_in_strips(
    scene: &Scene,
    terrain: Option<&TerrainLayer>,
    camera: &Camera3,
    tints: Option<Tints>,
) -> (Vec<Solid>, Strips) {
    match camera.sighted() {
        Some(_) => mesh::solids(scene, Laid::Track, terrain, camera, Some(tints)),
        None => Default::default(),
    }
}

/// Why a scenario could not be drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum ScenarioDrawError {
    /// The scenario text is refused by the parser.
    Parse(client_core::scenario::ScenarioError),
    /// The scenario's view or frame is not drawable.
    View(CameraError),
}

impl std::fmt::Display for ScenarioDrawError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScenarioDrawError::Parse(error) => write!(f, "scenario refused: {error}"),
            ScenarioDrawError::View(error) => write!(f, "scenario view refused: {error}"),
        }
    }
}

impl std::error::Error for ScenarioDrawError {}

/// Parses a scenario text and draws it in 3D at its own view and frame:
/// the offscreen path the gates and `rt3ctl render --3d` share. The camera
/// is the isometric preset unless yaw and pitch steps are given.
pub fn render_scenario_text(
    text: &str,
    yaw: Option<u8>,
    pitch: Option<u8>,
) -> Result<Frame, ScenarioDrawError> {
    let scenario = client_core::scenario::parse(text).map_err(ScenarioDrawError::Parse)?;
    let view = ViewState::at(scenario.view.centre, scenario.view.px_per_cell).ok_or(
        ScenarioDrawError::View(CameraError::Zoom(scenario.view.px_per_cell)),
    )?;
    let camera = Camera3::new(
        &view,
        yaw.unwrap_or(DEFAULT_YAW),
        pitch.unwrap_or(DEFAULT_PITCH),
        scenario.view.width,
        scenario.view.height,
    )
    .map_err(ScenarioDrawError::View)?;
    Ok(render(&client_core::scene::build(&scenario.input), &camera))
}

/// The committed C4 synthetic scenario, as `raster2d` compiles it in.
pub const C4_SCENARIO: &str = raster2d::C4_SCENARIO;

/// The frame hash the 3D gates compare: SHA-256 of the header
/// `raster3d-frame 1 <width> <height>\n` followed by the RGBA bytes. It
/// is not a `raster2d` frame hash: the same scene drawn in 2D and in 3D
/// has two hashes.
pub fn frame_hash(frame: &Frame) -> [u8; 32] {
    let mut bytes = format!("raster3d-frame 1 {} {}\n", frame.width, frame.height).into_bytes();
    bytes.extend_from_slice(&frame.rgba);
    rt3_kit::save::sha256(&bytes)
}

/// The frame hash in lower-case hex.
pub fn frame_hash_hex(frame: &Frame) -> String {
    frame_hash(frame)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(yaw: u8, pitch: u8, px_per_cell: u32) -> Camera3 {
        let mut view = ViewState::at([920.0, 920.0], px_per_cell).expect("a zoom");
        view.zoom(0, view.centre());
        Camera3::new(&view, yaw, pitch, 200, 100).expect("camera")
    }

    fn unit(x: f64, y: f64, z: f64) -> [i64; 3] {
        [
            (x * FIXED_PER_UNIT as f64) as i64,
            (y * FIXED_PER_UNIT as f64) as i64,
            (z * FIXED_PER_UNIT as f64) as i64,
        ]
    }

    #[test]
    fn the_camera_refuses_what_the_2d_camera_refuses_and_wraps_its_angles() {
        let view = ViewState::at([0.0, 0.0], 16);
        assert!(view.is_none(), "16 px per cell is not a zoom");
        let view = ViewState::at([0.0, 0.0], 32).expect("a zoom");
        assert_eq!(
            Camera3::new(&view, 0, 0, 0, 8),
            Err(CameraError::Size {
                width: 0,
                height: 8
            })
        );
        let wrapped = Camera3::new(&view, 32 + 4, 5 + 1, 8, 8).expect("camera");
        assert_eq!((wrapped.yaw(), wrapped.pitch()), (4, 1));
        assert_eq!(wrapped, Camera3::new(&view, 4, 1, 8, 8).expect("camera"));
    }

    /// At yaw 0 the view is the 2D one with the ground foreshortened and
    /// heights standing up: the centre is the frame's centre, east is
    /// right, north is up, and a higher point is higher on the screen.
    #[test]
    fn at_yaw_zero_the_projection_keeps_the_2d_axes() {
        let camera = make(0, 2, 32);
        let sub = |point: [i64; 3]| {
            let v = camera.project(point);
            (v.sx, v.sy)
        };
        assert_eq!(sub(unit(920.0, 0.0, 920.0)), (1600, 800));
        // One cell east is one cell of pixels right.
        let east = sub(unit(920.0 + 92.0, 0.0, 920.0));
        assert_eq!(east.0, 1600 + 32 * SUB);
        assert_eq!(east.1, 800);
        // One cell north is up by sin(pitch) of a cell, and one cell up is
        // up by cos(pitch); at 45 degrees both round to the same integer.
        let north = sub(unit(920.0, 0.0, 920.0 + 92.0));
        let up = sub(unit(920.0, 92.0, 920.0));
        assert_eq!(north.0, 1600);
        assert_eq!(up.0, 1600);
        assert!(north.1 < 800 && north.1 > 800 - 32 * SUB, "{north:?}");
        assert_eq!(up.1, north.1);
    }

    #[test]
    fn depth_grows_away_from_the_camera_and_turning_swaps_axes() {
        let camera = make(0, 1, 32);
        let near = camera.project(unit(920.0, 0.0, 900.0));
        let far = camera.project(unit(920.0, 0.0, 940.0));
        assert!(near.depth < far.depth, "north is farther at yaw 0");
        // The distance along the view is the ground distance times the
        // cosine of the pitch, in 256ths, floored at each end.
        assert_eq!(far.depth - near.depth, 8869);
        // A quarter turn: at yaw 8 the camera looks east, so east is the
        // far side, and south is on the right of the screen.
        let turned = make(8, 1, 32);
        let east = turned.project(unit(940.0, 0.0, 920.0));
        let west = turned.project(unit(900.0, 0.0, 920.0));
        assert!(west.depth < east.depth, "yaw 8 looks east");
        let south = turned.project(unit(920.0, 0.0, 900.0));
        assert!(south.sx > 1600, "south is on the right at yaw 8");
    }

    #[test]
    fn the_hash_header_names_the_3d_frame() {
        let frame = Frame::new(2, 1, [1, 2, 3]);
        assert_eq!(
            frame_hash_hex(&frame).len(),
            raster2d::frame_hash_hex(&frame).len()
        );
        assert_ne!(frame_hash(&frame), raster2d::frame_hash(&frame));
    }
}
