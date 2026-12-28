//! Placing service towers and maintenance sheds beside the company's track
//! (`docs/evidence/service-buildings-v1.md`), and what a train lacks for want of them.

use client_core::input::{Gesture, InputEvent};
use client_core::view::ZoomLevel;
use client_core::{Tool, WorldPoint};
use engine::pull::LOW;
use engine::services::Serves;
use engine::session::SessionOrder;
use engine::track::{distance, StationRefusal, TrackSpot};
use raster2d::Frame;

use super::{money, short_label, spoken, ActionError, SessionHost};
use crate::chrome::Activity;
use crate::{overlay, words};

/// Something that a train at work runs short of, and where what gives it belongs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Advised {
    pub train: usize,
    pub serves: Serves,
    /// The place on the track.
    pub at: WorldPoint,
}

/// The last such advice, and the orders and the month that it was looked for at.
#[derive(Debug, Default)]
pub(super) struct Advice {
    asked: Option<(usize, u32)>,
    found: Option<Advised>,
}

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
        // The view goes to where the guide wants it.
        if let Some(advised) = self.advised().filter(|one| one.serves == serves) {
            self.following = false;
            self.look_closely(advised.at, ZoomLevel::Game);
        }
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
            // It would only be in the way of another.
            Some(_) if self.on_built() => {
                lines.push("It is built".to_string());
                None
            }
            Some(Some((_, spot, flipped, checked))) => {
                // The original does it and does not say so: these words are ours.
                let centre = serves.beside(&spot, flipped).0;
                let parted = self.session.parted_by(centre).filter(|_| checked.is_ok());
                if let Some([a, b]) = parted {
                    let name = |station| short_label(&self.station_label(station));
                    // There is room for three lines.
                    lines[1] = format!("Ends travel from {} to {}", name(a), name(b));
                }
                checked.err()
            }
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

    /// Draws the outline of what is placed, where trains would stop for it, and a ring where
    /// the guide wants one.
    pub(super) fn draw_service(&self, frame: &mut Frame) {
        let placing = self.placing();
        let advised = self.advised().filter(|one| Some(one.serves) == placing);
        if let Some(at) = advised.and_then(|one| self.screen(one.at)) {
            overlay::ring(frame, at, overlay::JOIN);
        }
        let pointer = self.pointer.filter(|_| !self.on_built());
        let Some((serves, spot, flipped, checked)) = pointer.and_then(|at| self.service_at(at))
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

    /// What a train at work runs short of first, and where the building for it belongs:
    /// water before oil, whichever train wants it. It is looked for once a month and after
    /// each order.
    pub(super) fn advised(&self) -> Option<Advised> {
        if !self.session.has_services() {
            return None;
        }
        let asked = (self.session.orders().len(), self.session.month());
        let mut known = self.advice.borrow_mut();
        if known.asked != Some(asked) {
            let trains = self.session.trains();
            let mut wanted = Serves::ALL.into_iter().flat_map(|serves| {
                trains.iter().filter_map(move |train| {
                    let (spot, _) = self.session.next_service(train.id, serves)?;
                    Some(Advised {
                        train: train.id,
                        serves,
                        at: spot.at,
                    })
                })
            });
            *known = Advice {
                asked: Some(asked),
                found: wanted.next(),
            };
        }
        known.found
    }

    /// The guide's step for a line on which a train runs short of something.
    pub(super) fn next_service(&self) -> Option<String> {
        let Advised { train, serves, .. } = self.advised()?;
        let (what, wants) = match serves {
            Serves::Tower if self.is_steam(train) => ("service tower", "water"),
            Serves::Tower => ("service tower", "sand"),
            Serves::Shed => ("maintenance shed", "oil"),
        };
        let price = self.session.service_price(serves);
        let dear = price.filter(|price| *price > self.session.player().cash);
        // The bar holds some sixty letters.
        Some(match dear {
            Some(price) => format!(
                "Next: save {} for a {what}: train {train} lacks {wants}.",
                money(price)
            ),
            None => format!("Next: a {what} (station hammer): train {train} needs {wants}."),
        })
    }

    /// Whether a train needs water: what a tower gives the others is sand, for the hills.
    fn is_steam(&self, train: usize) -> bool {
        let trains = self.session.trains();
        let engine = trains.iter().find(|one| one.id == train).and_then(|one| {
            let stock = self.session.stock()?;
            stock.engine(&one.consist.locomotive)
        });
        engine.is_none_or(|engine| engine.power == rt3_kit::typed::Power::Steam)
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
