//! The dial of the Station tool turns by itself, until the player turns it: a station that
//! looks away from the town its line will lead to makes that line go round its houses.

use client_core::{Tool, STATION_HEADING_STEPS, STATION_HEADING_STEP_DEGREES};
use engine::track::distance;

use super::{SessionHost, WorldPoint};

/// What the dial was last turned for.
#[derive(Debug, Default)]
pub(super) struct Aim {
    /// The player turned it: it stays, until the tool is chosen again.
    pub own: bool,
    /// The town at the pointer, and how many stations there were.
    asked: Option<(String, usize)>,
}

/// The step of the dial with the track along a line, of the two the one nearer to none.
fn step_along([dx, dz]: WorldPoint) -> i32 {
    let half = i32::from(STATION_HEADING_STEPS) / 2;
    let step = (-dz).atan2(dx).to_degrees() / STATION_HEADING_STEP_DEGREES;
    (step.round() as i32).rem_euclid(half)
}

impl SessionHost {
    /// Turns the dial along the line that a station at the pointer is to get: to the nearest
    /// station of the company, and before there is one to the nearest town.
    pub(super) fn aim_station(&mut self) {
        let other = self.siting().is_some() || self.placing().is_some();
        let aims = self.core.tool() == Tool::Station && self.core.is_flexible();
        if !aims || other || self.aim.own {
            return;
        }
        let Some(pointer) = self.pointer else {
            return;
        };
        let places = self.session.places().iter();
        let near = places.min_by(|a, b| {
            let away = |at: WorldPoint| distance(at, pointer);
            away(a.at).total_cmp(&away(b.at))
        });
        let Some(town) = near.cloned() else {
            return;
        };
        let stations = self.session.built_stations();
        let asked = Some((town.name.clone(), stations.len()));
        if self.aim.asked == asked {
            return;
        }
        self.aim.asked = asked;
        let others = stations
            .iter()
            .filter(|one| !one.serves.contains(&town.name));
        let nearest = others.map(|one| one.at).min_by(|a, b| {
            let away = |at: &WorldPoint| distance(*at, town.at);
            away(a).total_cmp(&away(b))
        });
        let to = nearest.or_else(|| {
            let name = self.nearest_to(&town.name)?;
            let mut places = self.session.places().iter();
            places.find(|place| place.name == name).map(|one| one.at)
        });
        if let Some(to) = to {
            let step = step_along([to[0] - town.at[0], to[1] - town.at[1]]);
            let now = i32::from(self.core.station_step());
            self.core.turn_station(step - now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dial_points_along_the_line_either_way() {
        for (line, step) in [
            ([1.0, 0.0], 0),
            ([-1.0, 0.1], 0),
            ([1.0, -1.0], 1),
            ([-1.0, 1.0], 1),
            ([0.0, 1.0], 2),
            ([0.1, -1.0], 2),
            ([1.0, 1.0], 3),
        ] {
            assert_eq!(step_along(line), step, "{line:?}");
        }
    }
}
