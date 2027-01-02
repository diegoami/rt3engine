//! Ten views of the player's own, kept by a key and called back by it (#764), as the
//! original's `Assign Camera View` and `Select Camera View`.

use engine::track::WorldPoint;

use super::SessionHost;
use crate::Projection;

/// How many there are, one for each figure of the keyboard.
pub const VIEWS: usize = 10;

/// Where the player looked from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeptView {
    centre: WorldPoint,
    /// The zoom by its place among them, and the turn and the tilt by their steps.
    steps: [i32; 3],
    projection: Projection,
    lens: f64,
    lean: [f64; 2],
}

impl KeptView {
    /// Its line in the file beside the game.
    fn to_line(self) -> String {
        let ([x, z], [zoom, yaw, pitch], [a, b]) = (self.centre, self.steps, self.lean);
        let flat = u8::from(self.projection == Projection::Planar);
        format!("{x} {z} {zoom} {yaw} {pitch} {flat} {} {a} {b}", self.lens)
    }

    fn of_line(line: &str) -> Option<KeptView> {
        let all: Option<Vec<f64>> = line.split(' ').map(|one| one.parse().ok()).collect();
        let all = all.filter(|all| all.iter().all(|one| one.is_finite()))?;
        let [x, z, zoom, yaw, pitch, flat, lens, a, b] = all.try_into().ok()?;
        Some(KeptView {
            centre: [x, z],
            steps: [zoom, yaw, pitch].map(|one| one as i32),
            projection: match flat > 0.0 {
                true => Projection::Planar,
                false => Projection::ThreeD,
            },
            lens: if lens > 0.0 { lens } else { 1.0 },
            lean: [a, b],
        })
    }
}

impl SessionHost {
    /// Keeps the view as it is now under a figure.
    pub fn keep_view(&mut self, nth: usize) {
        let kept = KeptView {
            centre: self.core.view().centre(),
            steps: self.view_steps(),
            projection: self.projection,
            lens: self.lens,
            lean: self.lean,
        };
        if let Some(place) = self.views.get_mut(nth) {
            *place = Some(kept);
        }
    }

    fn view_steps(&self) -> [i32; 3] {
        let view = self.core.view();
        let zoom = view.zoom_level().index();
        [zoom, i32::from(view.yaw()), i32::from(view.pitch())]
    }

    /// Goes back to it. `false` where none was kept.
    pub fn look_again(&mut self, nth: usize) -> bool {
        let Some(kept) = self.views.get(nth).copied().flatten() else {
            return false;
        };
        self.stop_moving();
        self.stop_following();
        let now = self.view_steps();
        let [zoom, yaw, pitch] = [0, 1, 2].map(|one| kept.steps[one].saturating_sub(now[one]));
        let mut view = *self.core.view();
        view.zoom(zoom, view.centre());
        view.turn(yaw, pitch);
        let from = view.centre();
        view.pan(from[0] - kept.centre[0], from[1] - kept.centre[1]);
        self.core.set_view(view);
        (self.projection, self.lens, self.lean) = (kept.projection, kept.lens, kept.lean);
        // On another machine another may draw, which has not every size.
        self.drop_lens();
        true
    }

    /// The views as they stand in the file beside the game: a line for each that is kept.
    pub fn views_text(&self) -> String {
        let all = self.views.iter().enumerate();
        let lines = all.filter_map(|(nth, kept)| Some(format!("{nth} {}\n", (*kept)?.to_line())));
        lines.collect()
    }

    /// Takes them from there. A line that cannot be read is left out.
    pub fn read_views(&mut self, text: &str) {
        self.views = [None; VIEWS];
        for line in text.lines() {
            let Some((nth, rest)) = line.split_once(' ') else {
                continue;
            };
            let place = nth
                .parse()
                .ok()
                .and_then(|nth: usize| self.views.get_mut(nth));
            if let (Some(place), Some(kept)) = (place, KeptView::of_line(rest)) {
                *place = Some(kept);
            }
        }
    }
}
