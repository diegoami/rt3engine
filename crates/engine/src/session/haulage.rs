//! What the company's trains did by the year (the original's haulage report, `RT3.lng` 1189):
//! loads, loads times the miles they went, breakdowns and crashes. Views, in no digest: a kept
//! game counts them again as it is opened, and one from a save has what its books say.

use rt3_kit::companies::{Finance, Hauled};

use super::Session;

/// What a year's trains did, or those of all years.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Haulage {
    /// Loads of what travels, passengers, mail and troops, and of goods.
    pub loads: [f64; 2],
    /// Each times the miles it went.
    pub miles: [f64; 2],
    pub breakdowns: f64,
    pub crashes: f64,
}

impl Haulage {
    fn and(self, other: Haulage) -> Haulage {
        let both = |a: [f64; 2], b: [f64; 2]| [a[0] + b[0], a[1] + b[1]];
        Haulage {
            loads: both(self.loads, other.loads),
            miles: both(self.miles, other.miles),
            breakdowns: self.breakdowns + other.breakdowns,
            crashes: self.crashes + other.crashes,
        }
    }
}

impl Session {
    /// What the company's trains did in a year; `None` for all years there were.
    pub fn haulage(&self, year: Option<i32>) -> Haulage {
        let before = self.taken_over();
        let before = before.map_or_else(Haulage::default, |(then, books)| match year {
            None => of_the_books(books, None),
            Some(year) => match usize::try_from(then - year) {
                Ok(ago) => of_the_books(books, Some(ago)),
                Err(_) => Haulage::default(),
            },
        });
        let asked = |one: i32| year.is_none_or(|year| year == one);
        let mut since = Haulage::default();
        if let Some(carriage) = &self.carriage {
            for (one, kinds) in carriage.hauls_by_year() {
                if asked(one) {
                    for (kind, [loads, miles]) in kinds.into_iter().enumerate() {
                        since.loads[kind] += loads;
                        since.miles[kind] += miles;
                    }
                }
            }
        }
        if let Some(pulling) = &self.pulling {
            for (one, [breakdowns, crashes]) in pulling.mishaps_by_year() {
                if asked(*one) {
                    since.breakdowns += f64::from(*breakdowns);
                    since.crashes += f64::from(*crashes);
                }
            }
        }
        before.and(since)
    }
}

/// The same of the books a save has, so many years ago, or of all years.
fn of_the_books(books: &Finance, ago: Option<usize>) -> Haulage {
    let of = |what: Hauled| match ago {
        Some(ago) => books.hauled(what, ago).unwrap_or_default(),
        None => books.hauled_in_all(what),
    };
    let ([a, a_miles], [b, b_miles]) = (of(Hauled::Express), of(Hauled::Goods));
    let [breakdowns, crashes] = books.mishaps(ago).unwrap_or_default();
    Haulage {
        loads: [a, b],
        miles: [a_miles, b_miles],
        breakdowns,
        crashes,
    }
}
