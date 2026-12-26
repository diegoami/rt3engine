//! The level of difficulty in a running game (#577, [`crate::level`]).

use super::Session;
use crate::carriage::WITHOUT_A_LEVEL;
use crate::level::{self, Level};

impl Session {
    /// Makes the session one of a level of difficulty, a boot input: in a game with costs,
    /// the map's freight and the original's market, before any order, or `None`. Without it a
    /// game goes by what every game had before: loads and track as on *Easy*, upkeep as on
    /// *Normal*, for every company.
    pub fn with_level(mut self, level: Level) -> Option<Session> {
        let priced = self.prices.is_some() && self.trade.is_some() && self.carriage.is_some();
        if !priced || !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.level = Some(level);
        self.pay_by_level();
        self.boot_digest.take();
        // Companies that stand on the map have loaded their trains by now.
        self.outcome = super::Outcome::Pending;
        self.start_rules();
        Some(self)
    }

    /// The game's level of difficulty; `None` in a sandbox and in a game made before there
    /// were any.
    pub fn level(&self) -> Option<Level> {
        self.level
    }

    /// What the level multiplies by what a load is worth to the player's company; 1.37 in a
    /// game without one. What the original pays is a cargo's gain in price times this and the
    /// premiums of the two towns.
    pub fn freight_pays(&self) -> f64 {
        let level = self.level;
        level.map_or(WITHOUT_A_LEVEL, |level| level.pays(self.leans()))
    }

    /// How far the company whose place it is stands from a person's row to the computers'.
    pub(super) fn leans(&self) -> f64 {
        self.guest.as_ref().map_or(0.0, |guest| guest.leans)
    }

    /// What the level multiplies the costs of track, stations, trains and fuel by for the
    /// company whose place it is.
    pub(super) fn kept_at(&self) -> f64 {
        self.level.map_or(1.0, |level| level.keeps(self.leans()))
    }

    /// The loads of the company whose place it is are worth what its level gives.
    pub(super) fn pay_by_level(&mut self) {
        let pays = self.freight_pays();
        if let Some(carriage) = &mut self.carriage {
            carriage.let_pay(pays);
        }
    }

    /// Moves every company that no person runs a month on to the computers' row, before the
    /// month's charges (`0x00427736`).
    pub(super) fn lean_rivals(&mut self) {
        let Some(rivals) = self.rivals.as_mut().filter(|_| self.level.is_some()) else {
            return;
        };
        for one in rivals.all.iter_mut().filter(|one| one.ended.is_none()) {
            let held = rivals.stakes.of(super::rivals::PLAYER, one.id);
            let shares = one.books().map_or(0, |books| i64::from(books.shares));
            one.lean_on(|leans| level::after_a_month(leans, held.max(0), shares));
        }
    }
}
