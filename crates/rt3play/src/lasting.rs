//! A page of help: how long things last and what they cost, in numbers, as this game has them
//! now (#556). The original tells these rules in words alone, in its manual and its tips
//! (`docs/evidence/what-the-original-shows-v1.md`), so the page is this client's own. Every
//! number comes from the engine, and none is written down here twice.

use engine::freight::{spoils_in_a_year, PATIENCE};
use engine::level::Level;
use engine::pull::{at_the_station, older, quicker};
use engine::session::Session;
use rt3_kit::typed::plain_name;

/// The name of the page.
pub(crate) const TITLE: &str = "How long things last";

/// Weeks to a month, and minutes to a day.
const WEEKS: u32 = 4;
const DAY: f64 = 1_440.0;
/// The train that is told of.
const CARS: usize = 8;

/// The page, a paragraph each; what a game does not have is left out.
pub(crate) fn page(session: &Session) -> Vec<String> {
    let mut page = vec![
        "The original tells you that these things are so. How much it is was read from its \
         program."
            .to_string(),
    ];
    if session.has_express() {
        let [people, mail, troops] = PATIENCE.map(|weeks| time(u32::from(weeks) / WEEKS));
        page.push(format!(
            "Passengers wait at a station for {people}, mail for {mail} and troops for {troops}. \
             Then they give up. Near a post office mail waits twice as long."
        ));
    }
    page.extend(goods(session));
    let year = session.date().map(|date| date.year as i32);
    if let Some(year) = year.filter(|_| session.has_pull()) {
        let old = |age| tenths(older(age, 1.0));
        page.push(format!(
            "An old locomotive costs more to keep: after 5 years {} times what it did when new, \
             after 10 years {}, after 20 years {}. Without oil it costs {} times that.",
            old(5),
            old(10),
            old(20),
            tenths(older(0, 0.0)),
        ));
        let days = |loads, cars| (at_the_station(loads, cars, quicker(year)) / DAY).round();
        page.push(format!(
            "At a stop, in {year}, a train takes {} days to load {CARS} cars, and {} to load one. \
             To unload {CARS} full cars takes {} days, and nothing if it comes empty. It gets \
             quicker with the years, until 2000.",
            days(None, CARS),
            days(None, 1),
            days(Some(CARS as f64), 0),
        ));
    }
    if let Some(level) = session.level() {
        let pays = |level: Level| format!("{:.2}", level.pays(0.0));
        let others = Level::ALL.into_iter().filter(|one| *one != level);
        let others: Vec<String> = others
            .map(|one| format!("{} on {}", pays(one), one.name()))
            .collect();
        page.push(format!(
            "Goods bring what they are dearer there than here, times {} on {}, the level of this \
             game ({}).",
            pays(level),
            level.name(),
            others.join(", "),
        ));
    }
    page
}

/// How much of each cargo spoils in a year, now.
fn goods(session: &Session) -> Option<String> {
    let freight = session.freight()?;
    let years = freight.year() - freight.map().start_year;
    let mut all: Vec<(u32, String)> = Vec::new();
    for (index, cargo) in freight.map().cargo.iter().enumerate() {
        if cargo.express || !freight.is_traded(index) {
            continue;
        }
        let part = (spoils_in_a_year(years, cargo.factor) * 100.0).round() as u32;
        all.push((part, plain_name(&cargo.name).to_lowercase()));
    }
    // Those that spoil alike together, the fastest first.
    all.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut words: Vec<String> = Vec::new();
    for alike in all.chunk_by(|a, b| a.0 == b.0) {
        let names: Vec<&str> = alike.iter().map(|(_, name)| name.as_str()).collect();
        words.push(format!("{} {} %", names.join(", "), alike[0].0));
    }
    (!words.is_empty()).then(|| {
        format!(
            "Goods that nobody fetches spoil. In a year, as the game stands now, that is: {}. A \
             pile of more than 3 loads spoils twice as fast, one of more than 6 three times.",
            words.join("; ")
        )
    })
}

/// So many months in words.
fn time(months: u32) -> String {
    let of = |count: u32, one: &str| match count {
        1 => format!("1 {one}"),
        count => format!("{count} {one}s"),
    };
    match (months / 12, months % 12) {
        (0, months) => of(months, "month"),
        (years, 0) => of(years, "year"),
        (years, months) => format!("{} and {}", of(years, "year"), of(months, "month")),
    }
}

/// A number with one place, and none where that is a nought.
fn tenths(number: f64) -> String {
    let words = format!("{number:.1}");
    words
        .strip_suffix(".0")
        .map_or(words.clone(), str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_and_numbers_are_said_as_one_says_them() {
        assert_eq!(time(18), "1 year and 6 months");
        assert_eq!(time(1), "1 month");
        assert_eq!(time(25), "2 years and 1 month");
        assert_eq!(time(24), "2 years");
        assert_eq!(tenths(older(5, 1.0)), "1.4");
        assert_eq!(tenths(older(10, 1.0)), "2");
        assert_eq!(tenths(older(20, 1.0)), "3.2");
        assert_eq!(tenths(older(0, 0.0)), "3");
    }
}
