//! What the bot proposes, in words: a line for each thing that would be done (`together.rs`).

use engine::money::Deal;
use engine::session::{IndustryView, SessionOrder};
use engine::track::{distance, nearest_on_segment, WorldPoint};

use super::month::Step;
use super::together::to_be_done;
use super::{Player, Service};
use crate::goal::{Goal, Want, What};

/// So near track passes by an industry, in world units.
const NEAR: f64 = 1_000.0;

fn and(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// Dollars in thousands, less than nothing with its sign.
fn thousands(sum: f64) -> String {
    match sum < 0.0 {
        true => format!("-${:.0}K", -sum / 1e3),
        false => format!("${:.0}K", sum / 1e3),
    }
}

impl Player {
    /// A line for each thing that a step ordered, by what the bot knew before it and after.
    pub(super) fn lines_of(
        &self,
        step: Step,
        after: &Player,
        orders: &[SessionOrder],
    ) -> Vec<String> {
        match step {
            Step::Move => return self.lines_of_trains(after, orders),
            Step::Renew => return self.lines_of_renewals(orders),
            _ => {}
        }
        let told = after.diary[self.diary.len().min(after.diary.len())..].iter();
        let told = told.filter_map(|line| Some(line.split_once(": ")?.1));
        let told = told.filter(|line| !line.starts_with("looked at "));
        // That one is told in dollars.
        let told = told.filter(|line| !line.starts_with("set the dividend"));
        let mut lines: Vec<String> = told.map(to_be_done).collect();
        if step == Step::Second {
            let pieces = self.session.pieces();
            lines = (orders.iter())
                .filter_map(|order| match order {
                    SessionOrder::DoubleTrack { stretches } => Some(stretches),
                    _ => None,
                })
                .zip(lines)
                .map(|(stretches, line)| {
                    let points = stretches.iter().flat_map(|one| pieces.line(*one));
                    let price = line.rsplit(", ").next().unwrap_or_default();
                    format!(
                        "Lay a second track {}, {price}",
                        self.between(points.collect())
                    )
                })
                .collect();
        }
        let mut buys = false;
        for order in orders {
            match order {
                SessionOrder::Deal(Deal::SetDividend(cents)) => lines.extend(self.dividend(*cents)),
                SessionOrder::Deal(Deal::BuyShares(_)) if !buys => {
                    buys = true;
                    let words =
                        "Buy shares of your company with your own money, as far as it reaches";
                    lines.push(words.to_string());
                }
                SessionOrder::Deal(Deal::BuySharesOf { .. }) if !buys => {
                    buys = true;
                    let words = "Buy its shares with your own money, as far as it reaches";
                    lines.push(words.to_string());
                }
                _ => {}
            }
        }
        lines
    }

    /// Where a stretch of track lies, by the towns at its ends.
    fn between(&self, points: Vec<WorldPoint>) -> String {
        let name = |at: &WorldPoint| self.beside_a_town("", *at).replace(" near ", "");
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return String::new();
        };
        match (name(first), name(last)) {
            (a, b) if a == b => format!("near {a}"),
            (a, b) => format!("between {a} and {b}"),
        }
    }

    /// Why a step is proposed, where it is no single thing with a forecast of its own.
    pub(super) fn why_step(&self, step: Step, goal: &Goal, orders: &[SessionOrder]) -> String {
        if step != Step::Move {
            return step.why().to_string();
        }
        let sent = (orders.iter())
            .filter(|one| matches!(one, SessionOrder::AssignSchedule { .. }))
            .count();
        let gone = (orders.iter())
            .filter(|one| matches!(one, SessionOrder::RetireTrain { .. }))
            .count();
        let why = match (sent, gone) {
            (1, 0) => "It brought far less than the others in a year, and more waits there.",
            (_, 0) => "They brought far less than the others in a year, and more waits there.",
            (0, 1) => "It brought too little in a year, and no better way is there for it.",
            (0, _) => "They brought too little in a year, and no better way is there for them.",
            _ => "They brought far less than the others in a year: some do better elsewhere, and for the rest there is no better way.",
        };
        let joins = |want: &Want| {
            matches!(
                want.what,
                What::Towns(_) | What::Line(_) | What::Joined { .. }
            )
        };
        match gone > 0 && goal.wants.iter().any(joins) {
            true => format!("{why} The towns stay joined."),
            false => why.to_string(),
        }
    }

    /// What a dividend is for the company and for the player.
    fn dividend(&self, cents: u32) -> Option<String> {
        let books = self.session.books()?;
        let own = self.session.purse().map_or(0, |purse| purse.shares) as f64;
        let all = f64::from(books.shares);
        let each = f64::from(cents) / 100.0;
        let was = f64::from(books.dividend_rate);
        Some(format!(
            "Pay a dividend of ${each:.2} a share each year, where it was ${was:.2}: {} from the company, {} of it to you",
            thousands(each * all),
            thousands(each * own)
        ))
    }

    fn way_of_service(&self, service: &Service) -> String {
        let [a, b] = service.ends.map(|town| self.towns[town].name.as_str());
        format!("{a} - {b}")
    }

    /// Trains that are sent elsewhere or given up, with what each left last year.
    fn lines_of_trains(&self, after: &Player, orders: &[SessionOrder]) -> Vec<String> {
        let of = |bot: &Player, train: usize| {
            let service = bot.services.iter().find(|one| one.train == train);
            service.map(|one| (bot.way_of_service(one), bot.left_over(one)))
        };
        let told = orders.iter().filter_map(|order| match order {
            SessionOrder::AssignSchedule { train, .. } => {
                let (was, left) = of(self, *train)?;
                let (is, _) = of(after, *train)?;
                let left = thousands(left);
                Some(format!(
                    "Train {train}, {was}, left {left} in a year: send it {is}"
                ))
            }
            SessionOrder::RetireTrain { train } => {
                let (was, left) = of(self, *train)?;
                let left = thousands(left);
                Some(format!(
                    "Train {train}, {was}, left {left} in a year: give it up"
                ))
            }
            _ => None,
        });
        told.collect()
    }

    /// New locomotives in the place of old ones.
    fn lines_of_renewals(&self, orders: &[SessionOrder]) -> Vec<String> {
        let mut new = "";
        let mut lines = Vec::new();
        for order in orders {
            match order {
                SessionOrder::BuyTrain { locomotive, .. } => new = locomotive,
                SessionOrder::RetireTrain { train } => {
                    let service = self.services.iter().find(|one| one.train == *train);
                    let way = service.map(|one| self.way_of_service(one));
                    let way = way.map_or(String::new(), |way| format!(", {way}"));
                    lines.push(format!("{} in place of train {train}{way}", new.trim()));
                }
                _ => {}
            }
        }
        lines
    }

    /// What sets an industry apart: what it makes of what, what it earned, and whether the company's
    /// trains can come to it.
    pub(super) fn why_industry(&self, works: usize, after: &Player) -> String {
        let Some(one) = self.session.industry(works) else {
            return String::new();
        };
        let lower = |all: &[String]| all.iter().map(|one| one.to_lowercase()).collect::<Vec<_>>();
        let of = one.trade.ways.iter().map(|way| and(&lower(way)));
        let of: Vec<String> = of.filter(|way| !way.is_empty()).collect();
        let of = match of.is_empty() || one.trade.unaided {
            true => String::new(),
            false => format!(" of {}", of.join(", or of ")),
        };
        let earned = match self.year() - one.books.built {
            0 => "is new".to_string(),
            1 => format!("made {} last year", thousands(one.books.profit(1))),
            _ => format!(
                "made {} last year and {} the year before",
                thousands(one.books.profit(1)),
                thousands(one.books.profit(2))
            ),
        };
        let reached = self.towns.iter().find(|town| {
            let stations = self.session.built_stations();
            let own = stations
                .iter()
                .find(|station| Some(station.id) == town.station);
            own.is_some_and(|station| self.station_reaches(station, one.at))
        });
        let mut legs = (self.session.network().paths().iter()).flat_map(|path| path.windows(2));
        let passes =
            legs.any(|leg| distance(nearest_on_segment(one.at, leg[0], leg[1]), one.at) < NEAR);
        let way = match reached {
            Some(town) => format!("your station at {} reaches it", town.name),
            None if passes => "your track passes near it".to_string(),
            None => "no track of yours is near".to_string(),
        };
        let makes = and(&lower(&one.trade.makes));
        let does = match makes.is_empty() {
            true => String::new(),
            false => format!("makes {makes}{of}, "),
        };
        // The next best, as the diary tells it of one that was bought.
        let known = self.decisions.len().min(after.decisions.len());
        let bought = after.decisions[known..]
            .iter()
            .find(|one| one["works"] == works);
        let next = bought.and_then(|told| {
            let other = &told["next_best"];
            let next = usize::try_from(other["works"].as_u64()?).ok()?;
            let next = self.session.industry(next)?;
            let part = other["return_rate"].as_f64()? / told["return_rate"].as_f64()?;
            let named = |one: &IndustryView| self.beside_a_town(&one.label.to_lowercase(), one.at);
            let what = named(&next);
            let which = if what == named(&one) {
                "another"
            } else {
                "the"
            };
            Some(format!(
                " For its price, {which} {what} would bring {}.",
                crate::diary::share(part)
            ))
        });
        let next = next.unwrap_or_default();
        format!("It {does}{earned}, and {way}.{next}")
    }
}

impl Step {
    /// The deed in a few words, for the row of a list.
    pub fn name(self, lines: &[String], orders: &[SessionOrder]) -> String {
        let short = |line: &String| {
            let line = line.split([':', ';']).next().unwrap_or_default();
            let line = line.split(", $").next().unwrap_or_default();
            let line = line.split(" for $").next().unwrap_or_default();
            let line = line.split(" each year").next().unwrap_or_default();
            line.split(" with your own")
                .next()
                .unwrap_or_default()
                .to_string()
        };
        match lines {
            [_, ..] if matches!(self, Step::Move | Step::Renew) => {
                let many = vec![String::new(); lines.len().max(3)];
                match self {
                    Step::Renew if lines.len() == 1 => "A new locomotive".to_string(),
                    Step::Renew => format!("{} new locomotives", lines.len()),
                    _ => self.summary(&many, orders),
                }
            }
            [] => self.title().to_string(),
            [one] => short(one),
            [one, rest @ ..] => format!("{}, and {} more", short(one), rest.len()),
        }
    }

    /// What it does in few words, where it is many things.
    pub fn summary(self, lines: &[String], orders: &[SessionOrder]) -> String {
        let count = |is: fn(&SessionOrder) -> bool| orders.iter().filter(|one| is(one)).count();
        let trains = |count: usize| match count {
            1 => "a train".to_string(),
            more => format!("{more} trains"),
        };
        match lines {
            [] => self.does(orders.len()),
            [one] => one.clone(),
            [one, two] => format!("{one}. {two}"),
            _ if self == Step::Move => {
                let sent = count(|one| matches!(one, SessionOrder::AssignSchedule { .. }));
                let gone = count(|one| matches!(one, SessionOrder::RetireTrain { .. }));
                match (sent, gone) {
                    (0, gone) => format!("Give up {}", trains(gone)),
                    (sent, 0) => format!("Send {} elsewhere", trains(sent)),
                    (sent, gone) => format!(
                        "Send {} elsewhere, and give up {}",
                        trains(sent),
                        trains(gone)
                    ),
                }
            }
            _ if self == Step::Renew => {
                format!("New locomotives in place of {} old ones", lines.len())
            }
            [one, two, rest @ ..] => format!("{one}. {two}. And {} more", rest.len()),
        }
    }
}
