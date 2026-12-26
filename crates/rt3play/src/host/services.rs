//! Placing service towers and maintenance sheds beside the company's track
//! (`docs/evidence/service-buildings-v1.md`), and what a train lacks for want of them.

use client_core::input::{Gesture, InputEvent};
use client_core::{Tool, WorldPoint};
use engine::pull::LOW;
use engine::services::Serves;
use engine::session::SessionOrder;
use engine::track::{distance, StationRefusal, TrackSpot};
use raster2d::Frame;

use super::{money, spoken, ActionError, SessionHost};
use crate::chrome::Activity;
use crate::{overlay, words};

/// How far from the track the pointer may be, in pixels and at the least in world units.
const NEAR: (f64, f64) = (60.0, 140.0);

impl SessionHost {
    /// What the station pane is placing beside the track, if it is not a station.
    pub fn placing(&self) -> Option<Serves> {
        self.placing.filter(|_| self.core.tool() == Tool::Station)
    }

    /// Starts to place a tower or a shed.
    pub fn place(&mut self, serves: Serves) {
        if self.core.tool() != Tool::Station {
            self.select_tool(Tool::Station);
        }
        self.leave_siting();
        self.session_refusal = None;
        self.placing = Some(serves);
    }

    /// Goes back to placing stations.
    pub fn place_stations(&mut self) {
        self.leave_siting();
        self.placing = None;
    }

    /// Where it would stand for the pointer: the place on the track, the side, and why
    /// not. `None` with no track near.
    fn service_at(
        &self,
        at: WorldPoint,
    ) -> Option<(Serves, TrackSpot, bool, Result<(), StationRefusal>)> {
        let serves = self.placing()?;
        let (spot, flipped) = self.session.service_spot(serves, at)?;
        let reach = (NEAR.0 * self.core.view().world_per_px()).max(NEAR.1);
        if distance(spot.at, at) > reach {
            return None;
        }
        let place = (spot.path, spot.at);
        let checked = self.session.check_service(serves, place, flipped);
        Some((serves, spot, flipped, checked.map(|_| ())))
    }

    /// Takes an event of the pointer while a tower or a shed is placed. `false` where the
    /// event is for the rest of the window.
    pub(super) fn serve(&mut self, event: &InputEvent) -> bool {
        if self.placing().is_none() {
            return false;
        }
        let per_px = self.core.view().world_per_px();
        match self.works_clicks.feed(event, per_px) {
            Some(Gesture::Click { world, .. }) => {
                if let Some((serves, spot, flipped, _)) = self.service_at(world) {
                    let _ = self.build_service(serves, spot, flipped);
                }
            }
            Some(Gesture::Cancel) => self.placing = None,
            _ => {}
        }
        // The camera is the core's in any case.
        !matches!(
            event,
            InputEvent::Pan { .. } | InputEvent::Zoom { .. } | InputEvent::Turn { .. }
        )
    }

    fn build_service(
        &mut self,
        serves: Serves,
        spot: TrackSpot,
        flipped: bool,
    ) -> Result<(), ActionError> {
        self.flush()?;
        self.apply(SessionOrder::BuildService {
            serves,
            path: spot.path,
            at: spot.at,
            flipped,
        })?;
        self.core.adopt_session(&self.session);
        Ok(())
    }

    /// What the station pane says while one is placed.
    pub(super) fn service_panel(&self) -> Option<Activity> {
        let serves = self.placing()?;
        let gives = match serves {
            Serves::Tower => "Gives trains water and sand",
            Serves::Shed => "Gives trains oil",
        };
        let mut lines = vec![serves.title().to_string(), gives.to_string()];
        let refusal = match self.pointer.map(|at| self.service_at(at)) {
            Some(Some((.., checked))) => checked.err(),
            Some(None) => Some(StationRefusal::NotOnTrack),
            None => {
                lines.push("Point at your track".to_string());
                None
            }
        };
        let (notice, next) = spoken(refusal.as_ref().map(words::station));
        Some(Activity {
            lines,
            notice,
            next,
            cost: self.session.service_price(serves).map(money),
            hint: None,
            note: Vec::new(),
        })
    }

    /// Draws the outline of what is placed, and where trains would stop for it.
    pub(super) fn draw_service(&self, frame: &mut Frame) {
        let Some((serves, spot, flipped, checked)) =
            self.pointer.and_then(|at| self.service_at(at))
        else {
            return;
        };
        let colour = match checked {
            Ok(()) => overlay::OK,
            Err(_) => overlay::REFUSED,
        };
        let (centre, heading) = serves.beside(&spot, flipped);
        let polygon = serves.polygon(centre, heading);
        let corners: Vec<(f64, f64)> = polygon.iter().filter_map(|at| self.screen(*at)).collect();
        overlay::outline(frame, &corners, colour);
        if let Some(at) = self.screen(spot.at) {
            overlay::mark(frame, at, colour);
        }
    }

    /// What a train at work finds nowhere on its way, the first that lacks something, and
    /// so what to build next.
    fn unserved(&self) -> Option<(usize, Serves)> {
        if !self.session.has_services() {
            return None;
        }
        let lacks = |id: usize| {
            let has = self.session.served_on_way(id)?;
            match (has.water, has.oil) {
                (false, _) => Some((id, Serves::Tower)),
                (_, false) => Some((id, Serves::Shed)),
                _ => None,
            }
        };
        let mut lacking = self
            .session
            .trains()
            .into_iter()
            .filter_map(|train| lacks(train.id));
        let first = lacking.next()?;
        // Water before oil, whichever train wants it.
        let dry = std::iter::once(first)
            .chain(lacking)
            .find(|(_, serves)| *serves == Serves::Tower);
        Some(dry.unwrap_or(first))
    }

    /// The guide's step for a line on which trains are not served.
    pub(super) fn next_service(&self) -> Option<String> {
        let (train, serves) = self.unserved()?;
        let (what, wants) = match serves {
            Serves::Tower => ("service tower", "water"),
            Serves::Shed => ("maintenance shed", "oil"),
        };
        let price = self.session.service_price(serves);
        let dear = price.filter(|price| *price > self.session.player().cash);
        // The bar holds some sixty letters.
        Some(match dear {
            Some(price) => format!(
                "Next: save {} for a {what}: train {train} finds no {wants}.",
                money(price)
            ),
            None => format!("Next: build a {what}: train {train} finds no {wants}."),
        })
    }

    /// What the train's pane adds to how fast it goes: what it is low on and finds
    /// nowhere on its way.
    pub(super) fn wants(&self, train: usize) -> Option<String> {
        if !self.session.has_services() {
            return None;
        }
        let (pace, has) = (
            self.session.pace(train)?,
            self.session.served_on_way(train)?,
        );
        if pace.water < LOW && !has.water {
            return Some("No service tower on its way gives it water.".to_string());
        }
        (pace.oil < LOW && !has.oil)
            .then(|| "No maintenance shed on its way gives it oil: it breaks down sooner.".into())
    }
}
