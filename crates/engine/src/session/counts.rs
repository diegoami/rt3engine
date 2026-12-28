//! What a game begun from a save has counted before it began (#605,
//! `docs/evidence/events-in-saves-v1.md`): loads by cargo and territory, how fast they went,
//! what industry earned, and where each company may build. The save has them in the record of
//! each company. A game of a map begins at nothing.

use super::Session;
use crate::carriage::Counts;
use rt3_kit::companies::{Finance, Line};

/// The version of what is taken over that a new game from a save is started with. From the
/// second on the towns' activity comes too, by which rivals value them
/// ([`TOWNS_COUNT_SINCE`]).
pub const COUNTS_VERSION: u32 = 2;
/// The first version with what the towns and their buildings made and used, which the
/// freight of such a game is opened with.
pub const TOWNS_COUNT_SINCE: u32 = 2;

/// What one company brings along.
pub(super) struct Before {
    pub counts: Counts,
    /// The rights by the territories' ids.
    pub access: Vec<bool>,
    /// What its industries earned this year and in the years before.
    pub earned: [f64; 2],
    /// How much track the scenario still lets it lay, in a game whose scenario goes on.
    pub track_left: Option<usize>,
}

impl Session {
    /// The books as they were when the game was taken over from a save, and the year it was then.
    /// `None` for a game that did not begin so.
    pub fn taken_over(&self) -> Option<(i32, &Finance)> {
        let year = self.saved_calendar?.current.year;
        let books = self.money.as_ref()?.first_books()?;
        Some((i32::from(year), books))
    }

    /// Goes on from what the companies of a save have counted, a boot input: in a game from
    /// a save with money, territories and freight, before any order, or `None`. Without it all
    /// counts begin at nothing, as in the first games from saves.
    pub fn with_counts_of_the_save(mut self, version: u32) -> Option<Session> {
        let whole = self.saved_calendar.is_some()
            && self.money.is_some()
            && self.land.is_some()
            && self.carriage.is_some();
        if !whole
            || !(1..=COUNTS_VERSION).contains(&version)
            || !self.orders.is_empty()
            || self.tick != 0
        {
            return None;
        }
        self.goes_on = Some(version);
        self.boot_digest.take();
        self.outcome = super::Outcome::Pending;
        self.start_rules();
        Some(self)
    }

    /// What a company of the save brings along, by its books; `None` in a game that begins
    /// at nothing, and for one that is founded later.
    pub(super) fn before(&self, books: &Finance) -> Option<Before> {
        if self.goes_on.is_none() || self.tick != 0 {
            return None;
        }
        let counts = self.carriage.as_ref()?.counts_of(books);
        // The sum since the founding has this year in it.
        let year = books.line(Line::IndustryProfits, 0).unwrap_or(0.0);
        let earned = [year, books.line_lifetime(Line::IndustryProfits) - year];
        Some(Before {
            counts,
            access: books.territories.iter().map(|one| one.access).collect(),
            earned,
            track_left: books.track_left.filter(|_| self.keeps_what_stood()),
        })
    }

    /// Takes up what the player's company of the save has counted.
    pub(super) fn take_up_counts(&mut self) {
        let books = self.money.as_deref().map(|money| money.books());
        let Some(mut before) = books.and_then(|books| self.before(books)) else {
            return;
        };
        if let Some(carriage) = &mut self.carriage {
            carriage.count_for(&mut before.counts);
        }
        if let Some(land) = self.land.as_mut().filter(|_| !before.access.is_empty()) {
            land.access = before.access;
        }
        self.earned_before(before.earned);
        self.track_left = match self.founds_a_company() {
            Some(limits) => limits.then_some(super::double::AT_THE_FOUNDING),
            None => before.track_left,
        };
        if self.keeps_what_stood() {
            if let Some(money) = self.money.as_deref_mut() {
                money.books_mut().leave_the_effects();
            }
        }
    }
}
