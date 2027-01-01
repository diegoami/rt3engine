//! What each year gives and takes with the countries whose standing a medal asks for (#764),
//! as on *Alternate USA* (`docs/evidence/goals-in-full-v1.md`), and the loss that a map has for
//! who runs no company.

use engine::session::{Outcome, Session};
use rt3ctl::goal::{self, Need, Yearly};

use super::bank::count;
use super::SessionHost;
use crate::railway::{BankPage, BankView, Step};

/// When the map loses the scenario for one who runs no company: `as this month ends`. `None`
/// where it does not, or where it is decided.
pub(crate) fn lost_without_one(session: &Session) -> Option<String> {
    if session.outcome() != Outcome::Pending {
        return None;
    }
    let year = session.date().map_or(0, |date| date.year as i32);
    super::lost_without_a_company(&goal::goal(session)?, year)
}

/// What a year's end does, and how this year stands to it, on the page of `country`.
fn told(one: &Yearly, country: &str) -> String {
    let need = |need: &Need| {
        // The page is the country's own.
        let words = need.words.replace(&format!(" to {country}"), "");
        let words = words.replace(&format!(" from {country}"), " from here");
        match need.less {
            true => format!("below {words}"),
            false => format!("for {words} ({} so far)", count(need.now)),
        }
    };
    let needs: Vec<String> = one.needs.iter().map(need).collect();
    let points = match one.points {
        1 => "A point more".to_string(),
        -1 => "A point less".to_string(),
        more if more > 0 => format!("{more} points more"),
        less => format!("{} points less", -less),
    };
    let years = match one.years {
        [Some(first), Some(last)] => format!(", from {first} to {last}"),
        [Some(first), None] => format!(", from {first}"),
        [None, Some(last)] => format!(", until {last}"),
        [None, None] => String::new(),
    };
    format!("{points} {}{years}.", needs.join(" and "))
}

impl SessionHost {
    /// How many countries have a page. One without money has no sheet for them.
    pub(super) fn countries(&self) -> usize {
        let goal = self.goal().filter(|_| self.session.has_money());
        goal.and_then(|goal| goal.relations)
            .map_or(0, |all| all.partners.len())
    }

    /// The page of one, by its place among the conditions.
    pub(super) fn country_page(&self, index: u8) -> Option<BankView> {
        let all = self.goal()?.relations?;
        let one = all.partners.get(usize::from(index))?;
        let row = |what: &str, sum: String| [what.to_string(), sum];
        let counts = if one.counts { "Yes" } else { "Not yet" };
        let rows = vec![
            row("Points", format!("{} of {}", one.points, all.points)),
            row("Years count here", counts.to_string()),
            row(
                "Countries with enough",
                format!("{} of {}", all.there(), all.countries),
            ),
        ];
        let mut words: Vec<String> = (one.yearly.iter())
            .map(|yearly| told(yearly, &one.name))
            .collect();
        words.push(match one.counts {
            true => "It counts as the year ends, and begins anew then.".to_string(),
            false => "It counts from when you may build there.".to_string(),
        });
        let many = all.partners.len() as u8;
        let to = |index: u8| Step::Page(BankPage::Country(index));
        Some(BankView {
            title: one.name.clone(),
            rows,
            words,
            steps: vec![
                (to((index + many - 1) % many), "Previous".to_string()),
                (Step::Goal(usize::from(index)), "Find it".to_string()),
                (to((index + 1) % many), "Next".to_string()),
            ],
            face: None,
        })
    }
}
