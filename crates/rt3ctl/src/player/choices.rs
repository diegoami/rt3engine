//! What a person beside the bot can have in place of what it would do, and how that is changed
//! (`together.rs`). All is reckoned as the bot reckons for itself.

use engine::carriage::MOST_CARS;
use engine::session::{IndustryView, SessionOrder, StationSize};
use engine::track::{distance, WorldPoint};

use super::month::{Month, Step};
use super::together::{Deed, Kind, Nudge, TrainOf, Wish, OTHER_ENDS, TRAINS_AT_ONCE};
use super::{Area, Plan, Player};
use crate::goal::What;

/// A deed with what it costs and what it should bring in a year.
pub(super) type Weighed = (Deed, f64, f64);

impl Player {
    /// Whether the person beside it looks after something alone.
    pub(super) fn leaves(&self, area: Area) -> bool {
        self.beside.mine.contains(&area)
    }

    /// Whether it may plan a new line, or a further train on one.
    pub(super) fn may_plan(&self, joined: bool) -> bool {
        let area = match joined {
            true => Area::Trains,
            false => Area::Lines,
        };
        !self.leaves(area)
    }

    /// Whether it may give an order: none of what the person does alone. This is where nothing
    /// passes by, whatever it was planned for. It builds to look all the same, and takes that back
    /// at once; and a new line comes with its train.
    pub(super) fn may_order(&self, order: &SessionOrder) -> bool {
        let Some(area) = Area::of(order).filter(|area| self.leaves(*area)) else {
            return true;
        };
        match area {
            Area::Lines => self.beside.looks,
            Area::Trains => self.beside.comes_with,
            _ => false,
        }
    }

    /// Whether the person beside it wants no line between two towns.
    pub(super) fn refuses(&self, ends: [usize; 2]) -> bool {
        let refused = &self.beside.refused;
        !refused.0.is_empty() && refused.line(ends.map(|town| self.towns[town].name.as_str()))
    }

    /// The parts of the railway on which trains run that the person looks after.
    pub(super) fn where_others_run(&self, chains: &[Option<usize>]) -> Vec<usize> {
        if self.beside.trains.is_empty() {
            return Vec::new();
        }
        let trains = self.session.trains();
        let theirs = trains
            .iter()
            .filter(|one| self.beside.trains.contains(&one.id));
        let stops = theirs.filter_map(|one| Some(&one.route?.1.stops)).flatten();
        let stops: Vec<usize> = stops.map(|stop| stop.station.slot).collect();
        let towns = self.towns.iter().zip(chains);
        let called = towns.filter(|(town, _)| town.station.is_some_and(|id| stops.contains(&id)));
        called.filter_map(|(_, chain)| *chain).collect()
    }

    /// All that is worth it in a step, whatever it is.
    pub(super) fn weighed(&self, step: Step, month: &Month) -> Vec<Weighed> {
        let (goal, left) = (&month.goal, month.left);
        let works = |one: engine::session::IndustryView| {
            let price = one.price.unwrap_or(0) as f64;
            (Deed::Works(one.works), price, self.expected(&one))
        };
        match step {
            Step::Grow(_) => {
                let Some(room) = self.room_to_grow(goal, left, month.saving) else {
                    return Vec::new();
                };
                let lines = self.growing_plans(room).into_iter();
                let lines = lines.map(|plan| (Deed::line(plan, None), plan.cost, plan.net));
                let least = room.least.map(|_| room.least_brought());
                let stops = self.good_stops(room.most, left, least).into_iter();
                let stops = stops.map(|stop| {
                    let (cost, net) = (stop.cost, stop.net);
                    (Deed::Stop(stop), cost, net)
                });
                let bounds = self.beside_a_line(0.0, left, room.most);
                let industry = bounds.map_or(Vec::new(), |bounds| {
                    self.industry_within(goal, left, bounds, |one| one.trade.unaided)
                });
                lines
                    .chain(stops)
                    .chain(industry.into_iter().map(works))
                    .collect()
            }
            Step::Industry(_) => {
                let bounds = self.for_industry(goal, left, month.saving, month.idle);
                let industry = bounds.map_or(Vec::new(), |bounds| {
                    self.industry_within(goal, left, bounds, |_| true)
                });
                industry.into_iter().map(works).collect()
            }
            _ => Vec::new(),
        }
    }

    /// Every new line that the money does for, or every industry, whether the bot would think it worth
    /// its price or not.
    pub(super) fn any_of(&self, kind: Kind, month: &Month) -> Vec<Weighed> {
        let most = self.spare();
        if kind == Kind::ALine {
            let plans = self.plans(most, None, None).into_iter();
            let plans = plans.filter(|plan| !plan.joined && plan.net.is_finite());
            return plans
                .map(|plan| (Deed::line(plan, None), plan.cost, plan.net))
                .collect();
        }
        if (self.session.industry_rules()).is_none_or(|rules| rules.bars_buying) {
            return Vec::new();
        }
        let all = self.industry_within(&month.goal, month.left, (0.0, most), |_| true);
        let all = all.into_iter().filter(|one| self.expected(one) > 0.0);
        all.map(|one| {
            let price = one.price.unwrap_or(0) as f64;
            (Deed::Works(one.works), price, self.expected(&one))
        })
        .collect()
    }

    /// A line that brings nothing is no reason for a dear train: then the cheapest locomotive, with
    /// as many cars as lose least.
    pub(super) fn with_a_fitting_train(&self, deed: Deed) -> Deed {
        let Deed::Line(plan, _) = &deed else {
            return deed;
        };
        if plan.net >= 0.0 {
            return deed;
        }
        let offers = self
            .offers
            .iter()
            .filter(|one| self.can_run(one, plan.ends));
        let cheapest = offers.min_by(|a, b| a.price.total_cmp(&b.price));
        let Some(cheapest) = cheapest.map(|one| one.name.clone()) else {
            return deed;
        };
        let net = |one: &Deed| match one {
            Deed::Line(plan, _) => plan.net,
            _ => f64::NEG_INFINITY,
        };
        let trains = (1..=MOST_CARS).filter_map(|cars| {
            let train = [Nudge::Locomotive(cheapest.clone()), Nudge::Cars(cars)];
            self.changed(&deed, &train).ok()
        });
        // Of two that lose the same the shorter one.
        let best = trains.reduce(|best, one| match net(&one) > net(&best) {
            true => one,
            false => best,
        });
        best.unwrap_or(deed)
    }

    /// What does most for what the medal asks for and lacks, the best with the highest number.
    pub(super) fn for_the_medal(&self, month: &Month, weighed: &[Weighed]) -> Vec<(Deed, f64)> {
        let chains = self.chains();
        let new = |plan: &Plan| {
            let towns = plan.ends.iter();
            towns.filter(|town| chains[**town].is_none()).count() as f64
        };
        let most = self.spare() - month.saving;
        let lines = |score: &dyn Fn(&Plan) -> f64| {
            let plans = self.plans(most, None, None).into_iter();
            let plans = plans.filter(|plan| !plan.joined && new(plan) > 0.0);
            let scored = plans.map(|plan| (Deed::line(plan, None), score(&plan)));
            scored.collect()
        };
        let lacks = month.goal.wants.iter().filter(|want| !want.done);
        let mut found = lacks.filter_map(|want| match &want.what {
            What::Towns(_) => Some(lines(&|plan| -plan.cost / new(plan))),
            What::Track(_) => Some(lines(&|plan| self.away(plan.ends) / plan.cost)),
            What::IndustryProfit(_) => {
                let works = weighed.iter().filter(|one| matches!(one.0, Deed::Works(_)));
                Some(works.map(|(deed, _, net)| (deed.clone(), *net)).collect())
            }
            What::Loads {
                cargo: Some(cargo),
                at,
                ..
            } => {
                let plans = self.plans(most, Some(cargo), *at).into_iter();
                let plans = plans.filter(|plan| plan.loads > 0.3);
                let scored = plans.map(|plan| {
                    let score = (plan.loads * 40_000.0 + plan.net) / plan.cost.max(60_000.0);
                    (Deed::line(plan, Some(cargo.clone())), score)
                });
                Some(scored.collect())
            }
            _ => None,
        });
        found
            .find(|all: &Vec<(Deed, f64)>| !all.is_empty())
            .unwrap_or_default()
    }

    /// Does something in the place of a step; or says why it cannot be. Then it is half done: it is
    /// to be tried on a copy.
    pub(super) fn carry_out_deed(
        &mut self,
        deed: &Deed,
        step: Step,
        month: &Month,
    ) -> Result<(), String> {
        let grows = matches!(step, Step::Grow(_));
        let room = self.room_to_grow(&month.goal, month.left, month.saving);
        let least = room.and_then(|room| room.least).filter(|_| grows);
        match deed {
            Deed::Line(plan, wish) => {
                self.beside.wish = Some(wish.clone());
                let done = self.lay_and_run(*plan, wish);
                self.beside.wish = None;
                done?;
            }
            Deed::Stop(stop) => {
                if !self.take_stop(stop) {
                    return Err("The station or its train cannot be had there.".to_string());
                }
            }
            Deed::Works(works) => {
                let order = SessionOrder::BuyIndustry { works: *works };
                let one = self.session.industry(*works);
                if self.order(order).is_err() {
                    return Err("That industry cannot be bought.".to_string());
                }
                if let Some(one) = one {
                    let price = one.price.unwrap_or(0) / 1_000;
                    self.note(format!(
                        "bought a {} for ${price}K",
                        one.label.to_lowercase()
                    ));
                }
                self.beside.did = Some(deed.clone());
            }
        }
        if let (Some((train, _)), false) = (least, matches!(deed, Deed::Works(_))) {
            self.retire(train);
        }
        Ok(())
    }

    fn lay_and_run(&mut self, plan: Plan, wish: &Wish) -> Result<(), String> {
        let lines = self.session.network().paths().len();
        if !self.carry_out(plan, wish.cargo.as_deref(), |_| true) {
            return Err(match plan.joined {
                true => "There is no money for that train, or it finds no way.".to_string(),
                false => "No such line can be laid for the money that is there.".to_string(),
            });
        }
        let Some(Deed::Line(laid, _)) = self.beside.did.take() else {
            return Err("No train was bought.".to_string());
        };
        let mut net = laid.net;
        let asked = wish.cargo.as_ref().map(|cargo| (cargo.clone(), plan.loads));
        for _ in 0..wish.more_trains {
            net += self.plan_anew(laid.ends, wish.cargo.as_deref()).net;
            if !self.run_train(&laid, asked.clone()) {
                return Err("There is no money for so many trains.".to_string());
            }
        }
        if wish.second {
            let all = self.session.all_track().into_iter();
            let stretches: Vec<_> = all.filter(|one| one.path >= lines).collect();
            if stretches.is_empty() {
                return Err("Nothing new was laid that could have a second track.".to_string());
            }
            let before = self.cash();
            if self.order(SessionOrder::DoubleTrack { stretches }).is_err() {
                return Err("A second track cannot be had there.".to_string());
            }
            let upkeep = self.session.prices().map_or(0.0, |one| one.upkeep_per_year);
            net -= (before - self.cash()) * upkeep;
        }
        self.beside.did = Some(Deed::Line(Plan { net, ..laid }, wish.clone()));
        Ok(())
    }

    /// Every single change that can be asked for.
    pub(super) fn nudges_of(&self, deed: &Deed, month: &Month) -> Vec<Nudge> {
        let plan = match deed {
            Deed::Line(plan, _) => plan,
            Deed::Stop(stop) => &stop.plan,
            Deed::Works(_) => return Vec::new(),
        };
        let mut all = Vec::new();
        // The stop's own station does not stand yet: there its other end tells.
        let ends = match deed {
            Deed::Stop(_) => [plan.ends[0]; 2],
            _ => plan.ends,
        };
        let offers = self.offers.iter().filter(|offer| self.can_run(offer, ends));
        all.extend(offers.map(|offer| Nudge::Locomotive(offer.name.clone())));
        all.extend((1..=MOST_CARS).map(Nudge::Cars));
        if matches!(deed, Deed::Stop(_)) {
            return all;
        }
        if self.session.has_express() {
            all.push(Nudge::Cargo(None));
            all.extend(
                self.hauls_between(plan.ends)
                    .into_iter()
                    .map(|one| Nudge::Cargo(Some(one))),
            );
        }
        all.extend((1..=TRAINS_AT_ONCE).map(Nudge::Trains));
        if !plan.joined {
            all.extend(StationSize::ALL.map(Nudge::Stations));
            if self.session.track_left().is_none() {
                all.extend([false, true].map(Nudge::SecondTrack));
            }
        }
        let other = |one: &Plan| {
            one.ends != plan.ends && one.ends.iter().any(|end| plan.ends.contains(end))
        };
        let plans = self
            .plans(self.spare() - month.saving, None, None)
            .into_iter();
        let mut plans: Vec<Plan> = plans.filter(other).filter(|one| one.net > 0.0).collect();
        plans.sort_by(|a, b| b.net.total_cmp(&a.net));
        let names = |one: &Plan| one.ends.map(|town| self.towns[town].name.clone());
        all.extend(
            plans
                .iter()
                .take(OTHER_ENDS)
                .map(|one| Nudge::Ends(names(one))),
        );
        all
    }

    /// What gains between two places, the dearest first.
    fn hauls_between(&self, ends: [usize; 2]) -> Vec<String> {
        let chains = self.chains();
        let mut lots = self.lots(ends, &chains);
        lots.extend(self.lots([ends[1], ends[0]], &chains));
        lots.sort_by(|a, b| b.gain.total_cmp(&a.gain));
        let mut names: Vec<String> = Vec::new();
        for lot in lots.iter().filter(|lot| lot.gain > 0.0 && lot.loads > 0.0) {
            if !names.iter().any(|name| name == lot.cargo) {
                names.push(lot.cargo.to_string());
            }
        }
        names
    }

    /// A deed with changes, reckoned anew; or why that cannot be.
    pub(super) fn changed(&self, deed: &Deed, nudges: &[Nudge]) -> Result<Deed, String> {
        let (mut ends, mut wish) = match deed {
            Deed::Line(plan, wish) => (plan.ends, wish.clone()),
            Deed::Stop(stop) => (stop.plan.ends, Wish::default()),
            Deed::Works(_) => return Err("Nothing of this can be changed.".to_string()),
        };
        for nudge in nudges {
            match nudge {
                Nudge::Locomotive(name) => {
                    if !self.offers.iter().any(|offer| offer.name == *name) {
                        return Err(format!("{name} is not on sale."));
                    }
                    wish.locomotive = Some(name.clone());
                }
                Nudge::Cars(cars) if (1..=MOST_CARS).contains(cars) => wish.cars = Some(*cars),
                Nudge::Cars(_) => return Err(format!("A train has 1 to {MOST_CARS} cars.")),
                Nudge::Cargo(cargo) => wish.cargo = cargo.clone(),
                Nudge::Trains(count) if (1..=TRAINS_AT_ONCE).contains(count) => {
                    wish.more_trains = count - 1;
                }
                Nudge::Trains(_) => {
                    return Err(format!("At once 1 to {TRAINS_AT_ONCE} trains are bought."));
                }
                Nudge::Stations(size) => wish.size = Some(*size),
                Nudge::SecondTrack(second) => wish.second = *second,
                Nudge::Ends(names) => {
                    let known = |name: &String| self.town(name);
                    let [Some(a), Some(b)] = names.each_ref().map(known) else {
                        return Err("There is no such place.".to_string());
                    };
                    if a == b || !self.allowed([a, b]) || !self.open([a, b]) {
                        return Err("No line can be laid between those two.".to_string());
                    }
                    ends = [a.min(b), a.max(b)];
                }
            }
        }
        let mut copy = self.clone();
        copy.beside.wish = Some(wish.clone());
        if let Deed::Stop(stop) = deed {
            let line = wish.cargo.is_some() || wish.more_trains > 0 || wish.size.is_some();
            if line || wish.second || ends != stop.plan.ends {
                return Err("Only its locomotive and its cars can be changed.".to_string());
            }
            let weighed = copy.weigh_again(stop);
            let weighed = weighed.filter(|one| one.net.is_finite());
            return weighed.map(Deed::Stop).ok_or(CANNOT_RUN.to_string());
        }
        let plan = copy.plan_anew(ends, wish.cargo.as_deref());
        match plan.net.is_finite() {
            true => Ok(Deed::Line(plan, wish)),
            false => Err(CANNOT_RUN.to_string()),
        }
    }

    fn plan_anew(&self, ends: [usize; 2], cargo: Option<&str>) -> Plan {
        self.look_at_rows();
        self.plan_with(ends, &self.chains(), cargo, self.true_part())
    }

    /// The train of a plan.
    pub(super) fn train_of(&self, plan: &Plan, cargo: Option<&str>, trains: usize) -> TrainOf {
        const TOLD: usize = 4;
        let carries = match cargo {
            Some(cargo) => vec![cargo.to_string()],
            None => self.hauls_between(plan.ends),
        };
        TrainOf {
            locomotive: self.offers[plan.engine].name.clone(),
            cars: plan.cars,
            carries: carries.into_iter().take(TOLD).collect(),
            trains,
        }
    }

    /// The same of an industry; where another of its sort stands by the same town, with the side of
    /// the sky on which it lies.
    pub(super) fn name_of_industry(&self, one: &IndustryView) -> String {
        let label = one.label.to_lowercase();
        let name = self.beside_a_town(&label, one.at);
        let twin = self.session.industries().into_iter().any(|other| {
            let same = other.works != one.works && other.label == one.label;
            same && self.beside_a_town(&label, other.at) == name
        });
        let towns = self.towns.iter().filter(|town| town.works.is_none());
        let near = towns.min_by(|a, b| distance(a.at, one.at).total_cmp(&distance(b.at, one.at)));
        let Some(town) = near.filter(|_| twin) else {
            return name;
        };
        // North is where the second number grows, as on the small map.
        let [east, north] = [one.at[0] - town.at[0], one.at[1] - town.at[1]];
        let side = match (east.abs() > north.abs(), east > 0.0, north > 0.0) {
            (true, true, _) => "east",
            (true, false, _) => "west",
            (false, _, true) => "north",
            (false, _, false) => "south",
        };
        format!("{label} {side} of {}", town.name)
    }

    /// *sheep farm near Omaha*.
    pub(super) fn beside_a_town(&self, label: &str, at: WorldPoint) -> String {
        let towns = self.towns.iter().filter(|town| town.works.is_none());
        let near = towns.min_by(|a, b| distance(a.at, at).total_cmp(&distance(b.at, at)));
        near.map_or(label.to_string(), |town| {
            format!("{label} near {}", town.name)
        })
    }
}

const CANNOT_RUN: &str = "Such a train cannot run there.";
