//! The first line of all, for the record of a game: what it promised, what it cost with what its
//! trains need by the way, and what came in (`docs/evidence/bot-start-v1.md`).

use serde_json::{json, Value};

use super::{Plan, Player};

/// So long it is told of: two years.
const TOLD: u64 = 720;

#[derive(Debug, Clone)]
pub(super) struct First {
    since: u64,
    /// What the company had before it, and what of that was left with the line laid and its train
    /// bought.
    cash: [f64; 2],
    /// What the train should leave in a year, all of its costs and the upkeep of the line taken
    /// off, and what the company's whole upkeep is a year with it.
    promised: f64,
    upkeep: f64,
    /// What trains left in either year by their accounts, and what was spent on towers and sheds.
    left: [f64; 2],
    services: f64,
    /// The least cash it had in four years.
    least: f64,
}

/// A new line: what a train on it was to take in, in its first year and in every later one, and
/// what all of its trains took in, by the year.
#[derive(Debug, Clone)]
pub(super) struct Line {
    ends: [usize; 2],
    since: u64,
    gross: [f64; 2],
    came: [f64; YEARS],
    months: [u32; YEARS],
}

/// So many years a line is told of.
const YEARS: usize = 4;

impl Line {
    fn year(&self, now: u64) -> Option<usize> {
        let year = usize::try_from(now.saturating_sub(self.since + 1) / 360).ok()?;
        (year < YEARS).then_some(year)
    }

    fn is_of(&self, ends: [usize; 2]) -> bool {
        self.ends == ends || self.ends == [ends[1], ends[0]]
    }
}

impl Player {
    /// Writes down a new line as its first train is sent.
    pub(super) fn tell_of_line(&mut self, plan: &Plan) {
        // The train that was just bought is among those that take before it.
        let own = self.services.pop();
        let gross = {
            let (chains, ends) = (self.chains(), plan.ends);
            let waits = [
                self.lots(ends, &chains),
                self.lots([ends[1], ends[0]], &chains),
            ];
            let length = self.away(ends) * 1.3;
            let place = self.trains_of().iter().position(|cars| *cars == plan.cars);
            let place = (place.unwrap_or(0), plan.cars);
            let (trips, _) = self.trips_by(ends, length, plan.engine, place);
            let part = self.session.freight_pays() * self.true_part();
            let gross = self.brings(ends, &waits, plan.cars, trips);
            gross.map(|sum| sum * part)
        };
        self.services.extend(own);
        let (ends, since) = (plan.ends, self.now());
        self.lines.push(Line {
            ends,
            since,
            gross,
            came: [0.0; YEARS],
            months: [0; YEARS],
        });
    }

    pub(super) fn tell_lines_of_gross(&mut self, gross: &[([usize; 2], f64)]) {
        let now = self.now();
        for (ends, sum) in gross {
            for line in self.lines.iter_mut().filter(|line| line.is_of(*ends)) {
                if let Some(year) = line.year(now) {
                    line.came[year] += sum;
                }
            }
        }
    }

    pub(super) fn tell_lines_of_trains(&mut self) {
        let now = self.now();
        for line in &mut self.lines {
            let count = self
                .services
                .iter()
                .filter(|one| line.is_of(one.ends))
                .count();
            if let Some(year) = line.year(now) {
                line.months[year] += count as u32;
            }
        }
    }

    pub(super) fn record_of_lines(&self) -> Value {
        let round = |sum: f64| sum.round();
        let all = self.lines.iter().map(|one| {
            json!({
                "month": one.since / 30,
                "to_come": one.gross.map(round),
                "came": one.came.map(round),
                "train_months": one.months,
            })
        });
        all.collect()
    }

    /// Writes down the first line, once its train is on it.
    pub(super) fn tell_of_first_line(&mut self, plan: &Plan, before: f64) {
        if self.first_line.is_some() {
            return;
        }
        let cash = self.cash();
        self.first_line = Some(First {
            since: self.now(),
            cash: [before, cash],
            promised: plan.net,
            upkeep: self.session.yearly_upkeep(),
            left: [0.0; 2],
            services: 0.0,
            least: cash,
        });
    }

    /// What all trains left of what came in, by their accounts.
    pub(super) fn tell_first_line_of_trains(&mut self, left: f64) {
        let (now, cash) = (self.now(), self.cash());
        if let Some(one) = &mut self.first_line {
            if now <= one.since + TOLD {
                one.left[usize::from(now > one.since + TOLD / 2)] += left;
            }
            if now <= one.since + 2 * TOLD {
                one.least = one.least.min(cash);
            }
        }
    }

    /// What a tower or a shed cost.
    pub(super) fn tell_first_line_of_service(&mut self, price: f64) {
        let now = self.now();
        if let Some(one) = self
            .first_line
            .as_mut()
            .filter(|one| now <= one.since + TOLD)
        {
            one.services += price;
        }
    }

    pub(super) fn record_of_first_line(&self) -> Value {
        let round = |sum: f64| sum.round();
        self.first_line.as_ref().map_or(Value::Null, |one| {
            json!({
                "month": one.since / 30,
                "cash_before": round(one.cash[0]),
                "cash_after": round(one.cash[1]),
                "promised_a_year": round(one.promised),
                "upkeep_a_year": round(one.upkeep),
                "trains_left": one.left.map(round),
                "towers_and_sheds": round(one.services),
                "least_cash_in_four_years": round(one.least),
            })
        })
    }
}
