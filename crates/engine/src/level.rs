//! The level of difficulty of a game (#577, `docs/evidence/difficulty-v1.md`).
//!
//! It is in three things alone: what a load is worth, what track, stations, trains and
//! their fuel cost to keep, and what track costs to lay. Each has a row of four for a
//! person's company and one for a computer's, and a company stands somewhere between.

/// One of the original's four, by its number there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Level {
    Easy,
    /// A new game of the original stands on it (`0x005040b6`).
    #[default]
    Normal,
    Hard,
    Expert,
}

/// What a company that no person runs moves to the computers' row each month
/// (`0x00427736`).
const A_MONTH: f64 = 0.08;
/// The same of one that stands on the map as a game begins, or that loses its chairman
/// (`0x00427d47`).
const AT_ONCE: f64 = 0.2;

/// A row for a person's company, and one for a computer's.
type Rows = [[f64; 4]; 2];
/// `0x005f3c98` and `0x005f3ca8`.
const PAYS: Rows = [[1.37, 1.13, 1.03, 0.93], [1.12, 1.19, 1.24, 1.30]];
/// `0x005f3cd8` and `0x005f3ce8`; and the same numbers for the price of track, at
/// `0x005f3cf8` and `0x005f3d08`.
const COSTS: Rows = [[0.90, 1.00, 1.05, 1.10], [1.00, 1.00, 0.95, 0.90]];

impl Level {
    pub const ALL: [Level; 4] = [Level::Easy, Level::Normal, Level::Hard, Level::Expert];

    /// The level of a number, as a save has it.
    pub fn of(number: u64) -> Option<Level> {
        Level::ALL.get(usize::try_from(number).ok()?).copied()
    }

    pub fn number(self) -> u32 {
        self as u32
    }

    pub fn name(self) -> &'static str {
        ["Easy", "Normal", "Hard", "Expert"][self as usize]
    }

    /// The level of a name, in any letter case.
    pub fn named(name: &str) -> Option<Level> {
        let mut all = Level::ALL.into_iter();
        all.find(|one| one.name().eq_ignore_ascii_case(name))
    }

    /// Between the rows, `leans` from the person's (0) to the computers' (1).
    fn between(self, rows: &Rows, leans: f64) -> f64 {
        let [person, computer] = rows.map(|row| row[self as usize]);
        person * (1.0 - leans) + computer * leans
    }

    /// What a load is worth is multiplied by (`0x0041bb40`).
    pub fn pays(self, leans: f64) -> f64 {
        self.between(&PAYS, leans)
    }

    /// What it costs to keep track, stations and trains, and to fuel them (`0x00424100`).
    pub fn keeps(self, leans: f64) -> f64 {
        self.between(&COSTS, leans)
    }

    /// What track costs to lay (`0x00424140`).
    pub fn lays(self, leans: f64) -> f64 {
        self.between(&COSTS, leans)
    }
}

/// Where a company leans to that stood on the map at the start, or lost its chairman.
pub fn without_a_person(leans: f64) -> f64 {
    (1.0 - AT_ONCE) * leans + AT_ONCE
}

/// Where a company leans to after a month in which no person ran it: persons hold so many of
/// its shares.
pub fn after_a_month(leans: f64, held: i64, shares: i64) -> f64 {
    let part = held as f64 / (shares + 1) as f64;
    (1.0 - A_MONTH) * leans + A_MONTH / 2.0 * (2.0 - part)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows as the program has them (`docs/evidence/difficulty-v1.md`).
    #[test]
    fn each_level_has_its_factors_for_a_person_and_for_a_computer() {
        let rows = |of: fn(Level, f64) -> f64, leans| Level::ALL.map(|one| of(one, leans));
        assert_eq!(rows(Level::pays, 0.0), [1.37, 1.13, 1.03, 0.93]);
        assert_eq!(rows(Level::pays, 1.0), [1.12, 1.19, 1.24, 1.30]);
        for of in [Level::keeps, Level::lays] {
            assert_eq!(rows(of, 0.0), [0.90, 1.00, 1.05, 1.10]);
            assert_eq!(rows(of, 1.0), [1.00, 1.00, 0.95, 0.90]);
        }
        // Between them, a fifth of the way.
        assert!((Level::Easy.pays(0.2) - 1.32).abs() < 1e-12);
        assert_eq!(Level::default(), Level::Normal);
        for level in Level::ALL {
            assert_eq!(Level::of(u64::from(level.number())), Some(level));
            assert_eq!(Level::named(&level.name().to_lowercase()), Some(level));
        }
        assert_eq!((Level::of(4), Level::named("Hardest")), (None, None));
    }

    /// The months of *East Coast, USA*'s two companies in the original's own saves.
    #[test]
    fn a_company_of_the_map_leans_to_the_computers_by_the_month() {
        let mut leans = without_a_person(0.0);
        let mut seen = vec![leans];
        for _ in 0..11 {
            leans = after_a_month(leans, 0, 100_000);
            seen.push(leans);
        }
        let saves = [
            0.2, 0.264, 0.32288, 0.37705, 0.42689, 0.47273, 0.51492, 0.55372, 0.58942, 0.62227,
            0.65249, 0.68029,
        ];
        for (ours, theirs) in seen.iter().zip(saves) {
            assert!((ours - theirs).abs() < 6e-6, "{ours} {theirs}");
        }
        // One that a computer founded stays there; where persons own all it goes half way.
        assert_eq!(after_a_month(1.0, 0, 1_000), 1.0);
        let owned = (0..500).fold(1.0, |leans, _| after_a_month(leans, 1_000, 1_000));
        assert!((owned - 0.5).abs() < 1e-3);
    }
}
