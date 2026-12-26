//! What the scripted player builds so that its trains find water, sand and oil, in a game
//! where stations give none (`docs/evidence/service-buildings-v1.md`), by one declared rule:
//!
//! - Each month it looks at the way of every train to its last stop and back. Nowhere on
//!   it should the train run more than 220 pieces of track from one service tower to the
//!   next, nor 650 from one maintenance shed to the next.
//! - Where it does, one more goes so far on from the last, or as near before that as one may
//!   stand. The first of a line goes into its middle, or half so far from its beginning
//!   where it is longer. Towers come first, and a quarter's upkeep stays in hand.
//! - The original's companies build by the length of each line
//!   ([`engine::services::along_a_line`]), as many on short ones and twice as many on long
//!   ones.
//!
//! In every other game it gives no order.

use engine::bridge::{point_at, PIECE};
use engine::services::Serves;
use engine::session::SessionOrder;
use engine::track::{distance, WorldPoint};

use super::Player;

/// The most pieces of track between two of a kind. A train that is not yet low as it passes
/// one is dry 273 pieces on, and without oil after 732 (`docs/evidence/train-movement-v1.md`).
fn reach(serves: Serves) -> f64 {
    match serves {
        Serves::Tower => 220.0 * PIECE,
        Serves::Shed => 650.0 * PIECE,
    }
}

/// How many places are tried, a piece and a half apart.
const TRIES: u32 = 60;

impl Player {
    /// The month's look at what the trains lack.
    pub(super) fn serve_the_trains(&mut self) {
        if !self.session.has_services() {
            return;
        }
        let trains = self.session.trains().into_iter().map(|train| train.id);
        let trains: Vec<usize> = trains.collect();
        for serves in Serves::ALL {
            for train in &trains {
                while let Some(order) = self.missing(*train, serves) {
                    let price = self.session.service_price(serves).unwrap_or(0.0);
                    if price > self.spare() || self.order(order).is_err() {
                        break;
                    }
                    self.note(format!("built a {}", serves.title().to_lowercase()));
                }
            }
        }
    }

    /// The order for one more of a kind on a train's way, if any is missing and can stand.
    fn missing(&self, train: usize, serves: Serves) -> Option<SessionOrder> {
        let way = self.session.trains().into_iter();
        let (path, _) = way.into_iter().find(|one| one.id == train)?.route?;
        let whole = path.length();
        let there: Vec<f64> = self
            .session
            .places_on_way(train)?
            .into_iter()
            .filter(|(_, supply)| supply.has(serves))
            .map(|(at, _)| at)
            .collect();
        let reach = reach(serves);
        // Where one is wanted, and how far back from there it may stand.
        let (wanted, least) = match (there.first(), there.last()) {
            (Some(first), Some(last)) => {
                let on = there.iter().skip(1).copied().chain([whole + first]);
                let far = |(at, next): &(f64, f64)| next - at > reach;
                let (at, _) = there.iter().copied().zip(on).find(far)?;
                debug_assert!(at <= *last);
                (at + reach, at)
            }
            // It goes there and back, and one half of that is the line.
            _ => ((whole / 4.0).min(reach / 2.0), 0.0),
        };
        let points: Vec<WorldPoint> = path.points.iter().map(|[x, z, _]| [*x, *z]).collect();
        let steps = (0..TRIES).map(|step| f64::from(step) * 1.5 * PIECE);
        let steps = steps.filter(|back| wanted - back > least);
        let mut places = steps.map(|back| {
            let at = wanted - back;
            // Past the end the way begins again.
            let at = if at > whole { at - whole } else { at };
            point_at(&points, &path.cumulative, at)
        });
        places.find_map(|near| {
            let (spot, flipped) = self.session.service_spot(serves, near)?;
            // The nearest track where one may stand can be another line.
            if distance(spot.at, near) > 1.0 {
                return None;
            }
            let place = (spot.path, spot.at);
            self.session.check_service(serves, place, flipped).ok()?;
            Some(SessionOrder::BuildService {
                serves,
                path: spot.path,
                at: spot.at,
                flipped,
            })
        })
    }
}
