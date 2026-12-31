//! What the scripted player builds so that its trains find water, sand and oil, in a game
//! where stations give none (`docs/evidence/service-buildings-v1.md`): each month it looks at
//! the way of every train and builds what the window's guide would ask a person for
//! ([`engine::session::Session::next_service`]), towers first, while a quarter's upkeep
//! stays in hand. In every other game it gives no order.

use engine::services::Serves;
use engine::session::SessionOrder;

use super::Player;

impl Player {
    /// The month's look at what the trains lack.
    pub(super) fn serve_the_trains(&mut self) {
        self.serve_them_within(Player::spare);
    }

    /// The same with what it may spend on that.
    pub(super) fn serve_them_within(&mut self, most: impl Fn(&Player) -> f64) {
        if !self.session.has_services() {
            return;
        }
        let trains = self.session.trains().into_iter().map(|train| train.id);
        let trains: Vec<usize> = trains.collect();
        for serves in Serves::ALL {
            for train in &trains {
                while let Some((spot, flipped)) = self.session.next_service(*train, serves) {
                    let price = self.session.service_price(serves).unwrap_or(0.0);
                    let order = SessionOrder::BuildService {
                        serves,
                        path: spot.path,
                        at: spot.at,
                        flipped,
                    };
                    if price > most(self) || self.order(order).is_err() {
                        break;
                    }
                    self.tell_first_line_of_service(price);
                    self.note(format!("built a {}", serves.title().to_lowercase()));
                }
            }
        }
    }
}
