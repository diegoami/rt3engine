//! View state (design sections 1 and 2): the pan centre in world units, the
//! zoom level, and the camera's turn. The 2D view draws the centre and the
//! zoom only, north up; the 3D view adds the turn (milestone 10). The view
//! holds no pixel buffer.

use crate::WorldPoint;

/// World units per terrain cell (decoded; design section 2).
pub const CELL_WORLD_UNITS: f64 = engine::track::TERRAIN_CELL_UNITS;

/// The declared zoom levels, stated in pixels per terrain cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ZoomLevel {
    /// Z0: fit to the window, 1 or 2 px per cell, chosen by the host.
    Overview,
    /// Z1: 8 px per cell.
    Region,
    /// Z2: 32 px per cell, the default for play.
    Game,
    /// Z3: 64 px per cell.
    Close,
    /// Z4: 128 px per cell, for models in the 3D view (milestone 10).
    Detail,
    /// Z5: 256 px per cell, the closest level (milestone 10).
    Street,
}

impl ZoomLevel {
    const ALL: [ZoomLevel; 6] = [
        ZoomLevel::Overview,
        ZoomLevel::Region,
        ZoomLevel::Game,
        ZoomLevel::Close,
        ZoomLevel::Detail,
        ZoomLevel::Street,
    ];

    /// Its place among them, the farthest first.
    pub fn index(self) -> i32 {
        ZoomLevel::ALL
            .iter()
            .position(|level| *level == self)
            .unwrap() as i32
    }
}

/// Yaw steps per turn (declared; milestone 10). The camera turns about the
/// vertical in steps of 11.25 degrees, the step the Windows editor measured
/// for a placed object's rotation; the original camera's own step is not
/// recovered.
pub const YAW_STEPS: u8 = 32;

/// The pitch presets, in degrees above the ground plane, from the flattest
/// (declared; milestone 10).
pub const PITCH_DEGREES: [u16; 5] = [20, 30, 45, 60, 70];

/// The isometric preset: yaw step 4, 45 degrees.
pub const DEFAULT_YAW: u8 = 4;
/// The isometric preset: pitch preset 1, 30 degrees.
pub const DEFAULT_PITCH: u8 = 1;

/// The pan centre, the zoom and the camera's turn of the view. A new view
/// opens at the isometric preset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewState {
    centre: WorldPoint,
    zoom: ZoomLevel,
    overview_px_per_cell: u32,
    yaw: u8,
    pitch: u8,
}

impl ViewState {
    /// A view at `centre`, at the default Game zoom and the isometric
    /// preset. `overview_px_per_cell` is the host's fit-to-window scale for
    /// Z0, clamped to 1 or 2.
    pub fn new(centre: WorldPoint, overview_px_per_cell: u32) -> ViewState {
        ViewState {
            centre,
            zoom: ZoomLevel::Game,
            overview_px_per_cell: overview_px_per_cell.clamp(1, 2),
            yaw: DEFAULT_YAW,
            pitch: DEFAULT_PITCH,
        }
    }

    pub fn centre(&self) -> WorldPoint {
        self.centre
    }

    pub fn zoom_level(&self) -> ZoomLevel {
        self.zoom
    }

    /// The camera's yaw step, of [`YAW_STEPS`]: 0 looks north, 8 east, 16
    /// south.
    pub fn yaw(&self) -> u8 {
        self.yaw
    }

    /// The camera's pitch preset, an index into [`PITCH_DEGREES`].
    pub fn pitch(&self) -> u8 {
        self.pitch
    }

    /// Turns the camera by whole yaw and pitch steps, each wrapping in its
    /// table. The centre and the zoom stay: the camera turns about them.
    pub fn turn(&mut self, yaw_steps: i32, pitch_steps: i32) {
        let (yaw, pitch) = (i64::from(self.yaw), i64::from(self.pitch));
        self.yaw = (yaw + i64::from(yaw_steps)).rem_euclid(i64::from(YAW_STEPS)) as u8;
        self.pitch = (pitch + i64::from(pitch_steps)).rem_euclid(PITCH_DEGREES.len() as i64) as u8;
    }

    /// A view at `centre` at the zoom of `px_per_cell` pixels per cell,
    /// or `None` when that is not one of the zooms.
    pub fn at(centre: WorldPoint, px_per_cell: u32) -> Option<ViewState> {
        if !crate::scenario::ZOOMS.contains(&px_per_cell) {
            return None;
        }
        let mut view = ViewState::new(centre, if px_per_cell == 1 { 1 } else { 2 });
        view.zoom(i32::MIN, centre);
        while view.px_per_cell() != px_per_cell {
            view.zoom(1, centre);
        }
        Some(view)
    }

    /// Pixels per terrain cell at the current zoom.
    pub fn px_per_cell(&self) -> u32 {
        match self.zoom {
            ZoomLevel::Overview => self.overview_px_per_cell,
            ZoomLevel::Region => 8,
            ZoomLevel::Game => 32,
            ZoomLevel::Close => 64,
            ZoomLevel::Detail => 128,
            ZoomLevel::Street => 256,
        }
    }

    /// World units per logical pixel at the current zoom.
    pub fn world_per_px(&self) -> f64 {
        CELL_WORLD_UNITS / f64::from(self.px_per_cell())
    }

    /// Changes the zoom by `steps` levels, clamped to Z0..=Z5, keeping
    /// `anchor` at the same place on the screen.
    pub fn zoom(&mut self, steps: i32, anchor: WorldPoint) {
        let last = (ZoomLevel::ALL.len() - 1) as i64;
        let index = (i64::from(self.zoom.index()) + i64::from(steps)).clamp(0, last) as usize;
        let before = self.world_per_px();
        self.zoom = ZoomLevel::ALL[index];
        let ratio = self.world_per_px() / before;
        self.centre = [
            anchor[0] - (anchor[0] - self.centre[0]) * ratio,
            anchor[1] - (anchor[1] - self.centre[1]) * ratio,
        ];
    }

    /// Moves the view's content by the given world distance: the centre
    /// moves the opposite way, as when the map is dragged.
    pub fn pan(&mut self, dx_world: f64, dz_world: f64) {
        self.centre = [self.centre[0] - dx_world, self.centre[1] - dz_world];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_levels_have_the_declared_scales() {
        let mut view = ViewState::new([0.0, 0.0], 5);
        assert_eq!(view.px_per_cell(), 32);
        assert_eq!(view.world_per_px(), 2.875);
        view.zoom(1, [0.0, 0.0]);
        assert_eq!(view.px_per_cell(), 64);
        view.zoom(1, [0.0, 0.0]);
        assert_eq!(view.px_per_cell(), 128);
        view.zoom(5, [0.0, 0.0]);
        assert_eq!(view.zoom_level(), ZoomLevel::Street);
        assert_eq!(view.px_per_cell(), 256);
        view.zoom(-2, [0.0, 0.0]);
        assert_eq!(view.px_per_cell(), 64);
        view.zoom(-9, [0.0, 0.0]);
        assert_eq!(view.px_per_cell(), 2, "overview clamped to 2");
        // Extreme steps clamp without overflowing.
        view.zoom(i32::MAX, [0.0, 0.0]);
        assert_eq!(view.zoom_level(), ZoomLevel::Street);
        view.zoom(i32::MIN, [0.0, 0.0]);
        assert_eq!(view.zoom_level(), ZoomLevel::Overview);
    }

    #[test]
    fn zoom_keeps_the_anchor_on_screen_and_pan_moves_the_content() {
        let mut view = ViewState::new([1000.0, 1000.0], 1);
        let anchor = [1200.0, 900.0];
        let screen = |view: &ViewState| {
            let k = 1.0 / view.world_per_px();
            [
                (anchor[0] - view.centre()[0]) * k,
                (view.centre()[1] - anchor[1]) * k,
            ]
        };
        let before = screen(&view);
        view.zoom(1, anchor);
        assert_eq!(screen(&view), before);
        view.pan(30.0, -10.0);
        assert_eq!(view.centre(), [1000.0 + 100.0 - 30.0, 1000.0 - 50.0 + 10.0]);
    }

    #[test]
    fn a_new_view_opens_at_the_isometric_preset_and_turns_by_whole_steps() {
        let mut view = ViewState::new([1000.0, 1000.0], 1);
        assert_eq!((view.yaw(), view.pitch()), (DEFAULT_YAW, DEFAULT_PITCH));
        assert_eq!((view.yaw(), view.pitch()), (4, 1), "45 degrees, 30 degrees");
        view.turn(-1, 1);
        assert_eq!((view.yaw(), view.pitch()), (3, 2));
        view.turn(-3, -2);
        assert_eq!(
            (view.yaw(), view.pitch()),
            (0, 0),
            "north, the flattest pitch"
        );
        view.turn(-1, -1);
        assert_eq!(
            (view.yaw(), view.pitch()),
            (YAW_STEPS - 1, PITCH_DEGREES.len() as u8 - 1),
            "each table wraps on its own"
        );
        // Whole turns are no turn at all, and extreme steps wrap without
        // overflowing.
        view.turn(i32::from(YAW_STEPS), PITCH_DEGREES.len() as i32);
        assert_eq!(
            (view.yaw(), view.pitch()),
            (YAW_STEPS - 1, PITCH_DEGREES.len() as u8 - 1)
        );
        view.turn(i32::MIN, i32::MAX);
        assert_eq!(view.yaw(), YAW_STEPS - 1, "{}", 31i64 + i64::from(i32::MIN));
        assert_eq!(view.pitch(), 1, "{}", 4i64 + i64::from(i32::MAX));
        // The centre and the zoom do not move with a turn.
        assert_eq!((view.centre(), view.px_per_cell()), ([1000.0, 1000.0], 32));
    }
}
