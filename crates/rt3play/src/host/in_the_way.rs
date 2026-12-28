//! The building that keeps a station or a line from being built where the player points:
//! which it is, on the map and by its name, and what it takes to clear it.

use client_core::WorldPoint;
use engine::track::{Refusal as TrackRefusal, StationRefusal, TrackWorld, DRAWN_BASE};
use raster2d::Frame;

use super::{money, SessionHost};
use crate::overlay;
use crate::words::Words;

/// A building in the way.
pub(super) struct InTheWay {
    name: String,
    corners: Vec<WorldPoint>,
    /// What the bulldozer asks for it; `None` for one that is not to be cleared.
    cost: Option<f64>,
}

fn middle_of(corners: &[WorldPoint]) -> WorldPoint {
    let count = corners.len().max(1) as f64;
    [0, 1].map(|axis| corners.iter().map(|at| at[axis]).sum::<f64>() / count)
}

impl SessionHost {
    /// What is in the way of the station or the track that is shown at the pointer.
    fn in_the_way(&self) -> Option<InTheWay> {
        if let Some(preview) = self.station_preview() {
            return match &preview.refusal {
                Some(StationRefusal::OverlapsBuilding {
                    slot,
                    building_type,
                }) => self.building_named(*slot, building_type),
                _ => None,
            };
        }
        match self.track_preview()?.refusal? {
            TrackRefusal::CrossesFootprint {
                slot,
                building_type,
                ..
            } => self.building_named(slot, &building_type),
            _ => None,
        }
    }

    /// The building that a refusal names: one that the game drew, or one of the map's own.
    fn building_named(&self, slot: usize, kind: &str) -> Option<InTheWay> {
        let session = &self.session;
        let corners = match slot.checked_sub(DRAWN_BASE) {
            Some(building) => session.building_ground(building)?.1,
            None => {
                let mut prints = session.track_world().footprints().into_iter();
                prints.find(|one| one.slot == slot)?.polygon
            }
        };
        let found = session.building_at(middle_of(&corners));
        // The installation writes a paper mill as one word.
        let works = found
            .as_ref()
            .and_then(|one| session.industry(one.building));
        Some(InTheWay {
            name: works.map_or_else(|| kind.to_string(), |one| one.label),
            cost: found.and_then(|one| one.cost),
            corners,
        })
    }

    /// The reason and the remedy, with the building's name and the price of its ground.
    pub(super) fn way_words(&self, remedy: &str) -> Option<Words> {
        let found = self.in_the_way()?;
        let priced = self.session.prices().is_some();
        let clear = found.cost.map(|cost| match priced {
            true => format!(", or clear it for {} (the bulldozer).", money(cost)),
            false => ", or clear it (the bulldozer).".to_string(),
        });
        Some((
            format!("In the way: {}", found.name),
            format!("{remedy}{}", clear.as_deref().unwrap_or(".")),
        ))
    }

    /// Its ground, outlined.
    pub(super) fn draw_in_the_way(&self, frame: &mut Frame) {
        let Some(found) = self.in_the_way() else {
            return;
        };
        let around = found.corners.iter().chain(found.corners.first());
        let places: Vec<(f64, f64)> = around.filter_map(|at| self.screen(*at)).collect();
        for pair in places.windows(2) {
            overlay::band(frame, pair[0], pair[1], overlay::REFUSED);
        }
    }
}
