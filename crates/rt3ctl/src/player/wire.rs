//! When the bot hangs a wire over its railway. Electric locomotives need one all the way, so it is
//! hung over all of the track or none. Once a year, in the month before the old locomotives are
//! looked at, it reckons by what the window shows:
//!
//! - for each train that does not run under a wire yet, what the best electric locomotive would
//!   save or bring more in a year than its own, and how much of that the best other one on sale
//!   would do as well. The difference is what the wire is worth to that train, and it counts from
//!   the year on in which the train's locomotive is old enough to be replaced;
//! - against that what the wire costs, and what it adds to the upkeep of the track.
//!
//! It is hung where that is as large a part of its price each year as a new line should bring, and
//! twice the price in the years that are left, as with a second track ([`super::double`]); and
//! where the money is there beside what the goal asks for.

use engine::market::Offer;
use engine::session::SessionOrder;
use rt3_kit::typed::Power;

use super::{Player, RENEWED};

/// The part of its price that the wire should bring in a year, and how many times its price in the
/// years that are left.
const WORTH_A_YEAR: f64 = 0.12;
const WORTH_HANGING: f64 = 2.0;

impl Player {
    pub(super) fn hang_the_wire(&mut self, left: f64, keep: f64) {
        let due = self.session.month() % 12 == 5 && self.session.has_pull();
        if !self.visible_objectives || !due || !self.session.wire_is_known() {
            return;
        }
        let brings = self.the_wire_brings(left);
        if brings <= 0.0 {
            return;
        }
        let stretches = self.session.all_track();
        let Ok(said) = self.session.check_wire(&stretches) else {
            return;
        };
        let part = (brings - (said.upkeep[1] - said.upkeep[0])) / said.cost.max(1.0);
        let pays = part > WORTH_A_YEAR && part * left > WORTH_HANGING;
        if !pays || said.cost > self.spare() - keep {
            return;
        }
        if self.order(SessionOrder::Electrify { stretches }).is_ok() {
            self.note(format!(
                "hung a wire over {} pieces of track, ${:.0}K",
                said.pieces,
                said.cost / 1e3
            ));
            self.wires.borrow_mut().clear();
            self.look_at_engines();
        }
    }

    /// What electric locomotives would save and bring in a year, on the mean of the years that
    /// are left, beyond what the others on sale would.
    fn the_wire_brings(&self, left: f64) -> f64 {
        let offers = self.session.on_sale_with(true).unwrap_or_default();
        let (electric, other): (Vec<Offer>, Vec<Offer>) =
            (offers.into_iter()).partition(|offer| offer.power == Power::Electric);
        if electric.is_empty() {
            return 0.0;
        }
        let trains = self.session.trains();
        let year = self.year();
        let services = self.services.iter().filter_map(|service| {
            let train = trains.iter().find(|one| one.id == service.train)?;
            let age = year - train.haul?.bought;
            let stations = service.ends.map(|town| self.towns[town].station);
            let [Some(a), Some(b)] = stations else {
                return None;
            };
            if self.session.is_wired([a, b]) {
                return None;
            }
            let (name, cars) = (&train.consist.locomotive, train.consist.car_count());
            let saves = self.saves_with(service, name, age.max(RENEWED), cars);
            let best = |offers: &[Offer]| offers.iter().map(&saves).fold(0.0, f64::max);
            let more = best(&electric) - best(&other);
            let waits = f64::from((RENEWED - age).max(0));
            Some(more.max(0.0) * ((left - waits) / left).max(0.0))
        });
        services.sum()
    }
}
