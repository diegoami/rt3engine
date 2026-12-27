//! What the scripted player does with industry (#393): it buys what earns its
//! price back soonest with the money no line wants, and builds what the goal asks
//! for where nobody makes enough of it.
//!
//! It knows what the window says of each industry when it is pointed at: its
//! trade, its last years and its price; the list of what can be built; and the
//! goods of its own stations.

use engine::freight::CELL_SIDE;
use engine::session::{IndustryView, SessionOrder};
use engine::territory::Way;
use engine::track::{distance, TERRAIN_CELL_UNITS};

use super::Player;
use crate::goal::{Goal, What};

/// The least part of its price an industry earned a year for the player to buy
/// it: a line that is laid is asked for the same.
const LEAST_YIELD: f64 = 0.12;
/// And where industry is what the goal counts, or a railway has nothing left to
/// put its money into.
const ANY_YIELD: f64 = 0.08;
/// The most industries bought or built in a month.
const A_MONTH: usize = 3;
/// The most works built for one cargo of the goal.
const MOST_WORKS: usize = 14;
/// And of those that only draw it: nobody makes a mine or a farm.
const MOST_DRAWS: usize = 3;

/// What a line brings from its second year on, of what its plan has for the first: then what
/// had piled up at its ends is gone.
const LATER: f64 = 0.6;

impl Player {
    /// Buys a mine, a well or a farm that brings a larger part of its price a year than the
    /// best line does of its own. In the original's books those that stand bring 10 to 13 % and
    /// close for nobody who owns them, where a line between two towns can lose money
    /// (`docs/evidence/income-of-a-line-v1.md`); works that need others' goods mostly lose, and
    /// are left alone here. `line` is the best line's return, `most` what may be spent.
    pub(super) fn buy_what_beats(&mut self, line: f64, goal: &Goal, left: f64, most: f64) -> bool {
        let bars = self
            .session
            .industry_rules()
            .is_none_or(|rules| rules.bars_buying);
        if bars || left < 3.0 || !self.session.trains_leave_at_once() {
            return false;
        }
        let least = f64::max(LEAST_YIELD, line * LATER);
        self.buy_best(goal, left, (least, most), |one| one.trade.unaided)
    }

    /// Buys the industry that earns the largest part of its price a year, of those that
    /// `fits` takes, if that is no less than the least and it costs no more than the most.
    fn buy_best(
        &mut self,
        goal: &Goal,
        left: f64,
        (least, most): (f64, f64),
        fits: impl Fn(&IndustryView) -> bool,
    ) -> bool {
        let cash = goal
            .wants
            .iter()
            .any(|want| matches!(want.what, What::Cash(_)));
        let open = |one: &IndustryView| {
            let rights = self.session.rights();
            rights.is_none_or(|rights| rights.lacking(one.at).is_none())
        };
        let yields = |one: &IndustryView| self.expected(one) / one.price.unwrap_or(1) as f64;
        let all = self.session.industries().into_iter();
        let best = all
            .filter(|one| one.price.is_some_and(|price| price as f64 <= most) && fits(one))
            .filter(|one| {
                let (earns, price) = (self.expected(one), one.price.unwrap_or(1) as f64);
                // Cash that is asked for has to be there again: what it earns, and half of
                // its price.
                earns >= least * price && (!cash || earns * (left - 0.5) > 1.2 * price)
            })
            .filter(open)
            .max_by(|a, b| yields(a).total_cmp(&yields(b)));
        let Some(one) = best else {
            return false;
        };
        let price = one.price.unwrap_or(0) / 1_000;
        let words = format!("bought a {} for ${price}K", one.label.to_lowercase());
        let done = self
            .order(SessionOrder::BuyIndustry { works: one.works })
            .is_ok();
        if done {
            self.note(words);
        }
        done
    }

    /// Puts money into industry that stands: the best yield first, while it can be
    /// paid and pays back in time. `keep` dollars are kept for the goal. `idle` says
    /// that no line wants the money.
    pub(super) fn buy_industry(&mut self, goal: &Goal, left: f64, keep: f64, idle: bool) {
        let Some(rules) = self.session.industry_rules() else {
            return;
        };
        // An industry's worth shows once a year.
        if rules.bars_buying || !self.session.month().is_multiple_of(3) || left < 1.5 {
            return;
        }
        let wants = |test: fn(&What) -> bool| goal.wants.iter().find(|want| test(&want.what));
        let counted = wants(|what| matches!(what, What::IndustryProfit(_)));
        let counted = counted.is_some_and(|want| !want.done);
        let least = if counted || idle {
            ANY_YIELD
        } else {
            LEAST_YIELD
        };
        // The railway earns first.
        if !idle && self.session.month() < 24 {
            return;
        }
        let share = if idle || counted { 1.0 } else { 0.4 };
        for _ in 0..A_MONTH {
            let most = (self.spare() - keep) * share;
            if !self.buy_best(goal, left, (least, most), |_| true) {
                return;
            }
        }
    }

    /// What an industry should earn in a year: the mean of its last two full years,
    /// the last one twice.
    fn expected(&self, one: &IndustryView) -> f64 {
        match self.year() - one.books.built {
            0 => 0.0,
            1 => one.books.profit(1),
            _ => (2.0 * one.books.profit(1) + one.books.profit(2)) / 3.0,
        }
    }

    /// Sells what lost money two years in a row, so that half of its price earns
    /// elsewhere. Not where industry profit is asked for: a sale is a loss of it.
    pub(super) fn sell_bad_industry(&mut self, goal: &Goal) {
        let counted = |what: &What| matches!(what, What::IndustryProfit(_));
        let month = self.session.month() % 12;
        if month != 1 || goal.wants.iter().any(|want| counted(&want.what)) {
            return;
        }
        let year = self.year();
        let bad: Vec<IndustryView> = self
            .session
            .industries()
            .into_iter()
            .filter(|one| {
                one.owned.is_some() && !self.works.iter().any(|(own, _, _)| *own == one.works)
            })
            .filter(|one| year - one.books.built >= 3)
            .filter(|one| {
                let lost = -(one.books.profit(1) + one.books.profit(2));
                one.books.profit(1) < 0.0 && lost > 0.1 * one.owned.unwrap_or(0.0)
            })
            .collect();
        for one in bad {
            let order = SessionOrder::SellIndustry { works: one.works };
            if self.order(order).is_ok() {
                self.note(format!("sold a {}", one.label.to_lowercase()));
            }
        }
    }

    /// Builds what makes a cargo the goal asks for, or what draws it where a train
    /// can bring it, when `short` loads a year are missing. The dollars to save for
    /// it, where it cannot be paid yet.
    pub(super) fn build_for_the_goal(
        &mut self,
        cargo: &str,
        at: Option<(Way, i32)>,
        short: f64,
        left: f64,
        for_works: bool,
    ) -> f64 {
        let Some(rules) = self.session.industry_rules() else {
            return 0.0;
        };
        if rules.bars_building || short <= 0.0 {
            return 0.0;
        }
        let one_at_a_time = super::trial("R");
        // What works are to take in is not drawn away by others.
        let for_works = for_works && one_at_a_time;
        if one_at_a_time && !for_works {
            if let Some((works, town)) = self.idle_maker(cargo, at) {
                return self.wake(works, town, short, left);
            }
        }
        // While there is time, what earns comes between two works for the goal.
        let tick = self.session.tick();
        if left > 12.0 && self.works.iter().any(|(_, _, since)| since + 180 > tick) {
            return 0.0;
        }
        let types: Vec<(String, String, f64)> = self
            .session
            .industries_to_build()
            .iter()
            .map(|one| {
                (
                    one.name.clone(),
                    one.label.clone(),
                    self.session.industry_cost(one) as f64,
                )
            })
            .collect();
        let mut best: Option<(f64, usize, String, String, f64, bool)> = None;
        // What its works would take in, where it lies nowhere.
        let mut wanting: Vec<String> = Vec::new();
        for (name, label, cost) in types {
            let recipe = self.session.recipe_of(&name);
            let makes = recipe.makes.iter().any(|one| one == cargo);
            let takes = !for_works && recipe.ways.iter().flatten().any(|one| one == cargo);
            if !makes && !takes {
                continue;
            }
            let own = self.works.iter().filter(|(_, own, _)| own == cargo).count();
            let capacity = recipe.capacity.max(1.0);
            let most = if makes { MOST_WORKS } else { MOST_DRAWS };
            if own >= most || own as f64 * capacity > 3.0 * short + capacity {
                continue;
            }
            if makes {
                wanting.extend(recipe.ways.iter().flatten().cloned());
            }
            for town in 0..self.towns.len() {
                let score = if makes {
                    self.maker_at(town, at, &recipe.ways)
                } else {
                    self.taker_at(town, cargo, at)
                };
                let Some(score) = score else {
                    continue;
                };
                if best.as_ref().is_none_or(|(most, ..)| score > *most) {
                    best = Some((score, town, name.clone(), label.clone(), cost, makes));
                }
            }
        }
        let goes_to = at;
        let Some((_, town, kind, label, cost, made)) = best else {
            // Then that is made first, by what makes it. A cargo made of nothing a
            // factory makes ends this.
            let makers = |input: &String| {
                let types = self.session.industries_to_build().into_iter();
                let mut trades = types.map(|one| self.session.recipe_of(&one.name));
                trades.any(|trade| trade.makes.contains(input))
            };
            let first = wanting.iter().find(|input| makers(input)).cloned();
            let first = first.filter(|input| input != cargo);
            return first.map_or(0.0, |input| {
                self.build_for_the_goal(&input, None, short, left, true)
            });
        };
        if cost > self.spare() {
            let long = self.works.iter().all(|(_, _, since)| since + 540 < tick);
            let time = self.session.month() > 48 && long;
            return if left < 14.0 || time { cost } else { 0.0 };
        }
        let Some((at, heading)) = self.works_site(town, &kind) else {
            self.full.insert(town);
            return 0.0;
        };
        let order = SessionOrder::BuildIndustry { kind, at, heading };
        if self.order(order).is_ok() {
            let works = self
                .session
                .built_industries()
                .last()
                .map_or(0, |one| one.works);
            self.works.push((works, cargo.to_string(), tick));
            let name = self.towns[town].name.clone();
            let label = label.to_lowercase();
            self.note(format!(
                "built a {label} at {name} for {}, ${:.0}K",
                cargo.to_lowercase(),
                cost / 1_000.0
            ));
            if let (true, Some((Way::To, id))) = (made, goes_to) {
                self.keep_for(town, cargo, id);
            }
        }
        0.0
    }

    /// Keeps what works make for the place it is asked at: every train that calls
    /// at the town runs there from now on, and no line of another kind starts.
    fn keep_for(&mut self, town: usize, cargo: &str, territory: i32) {
        self.kept.insert(town, territory);
        let chains = self.chains();
        let there = (0..self.towns.len())
            .filter(|one| self.counts_in(*one, territory) && chains[*one] == chains[town])
            .min_by(|a, b| {
                let away = |one: &usize| distance(self.towns[*one].at, self.towns[town].at);
                away(a).total_cmp(&away(b))
            });
        let Some(there) = there else {
            return;
        };
        let services = self.services.iter().enumerate();
        let others: Vec<usize> = services
            .filter(|(_, one)| one.ends.contains(&town) && one.asked.is_none())
            .filter(|(_, one)| !one.ends.iter().any(|end| self.counts_in(*end, territory)))
            .map(|(index, _)| index)
            .collect();
        for index in others {
            if self.send(index, [town, there]) {
                self.services[index].asked = Some((cargo.to_string(), 0.0));
                self.tell(self.services[index].train, [town, there], cargo);
            }
        }
    }

    /// Whether a line between two towns would take away what works make for the
    /// goal.
    pub(super) fn takes_away(&self, ends: [usize; 2]) -> bool {
        let [a, b] = ends;
        let away = |town: usize, other: usize| {
            let kept = self.kept.get(&town);
            kept.is_some_and(|id| !self.counts_in(other, *id))
        };
        away(a, b) || away(b, a)
    }

    /// Sends a train with what works built for the goal take in, where they have
    /// little of it left: one at a time, in the place of the train that brings
    /// least.
    pub(super) fn feed_the_works(&mut self, goal: &Goal) {
        if !self.session.month().is_multiple_of(3) {
            return;
        }
        let mut factories: Vec<_> = self.works.iter().map(|(works, _, _)| *works).collect();
        let others: Vec<_> = factories.clone();
        factories.extend(self.woken.iter().filter(|works| !others.contains(works)));
        if self.feed_existing_factories {
            let cargo: Vec<_> = goal
                .wants
                .iter()
                .filter(|want| !want.done)
                .filter_map(|want| match &want.what {
                    What::Loads { cargo, .. } => cargo.as_ref(),
                    _ => None,
                })
                .collect();
            if !cargo.is_empty() {
                for one in self.session.industries() {
                    let near_station = self
                        .towns
                        .iter()
                        .any(|town| town.station.is_some() && distance(town.at, one.at) < 700.0);
                    if near_station
                        && cargo.iter().any(|cargo| one.trade.makes.contains(cargo))
                        && !factories.contains(&one.works)
                    {
                        factories.push(one.works);
                    }
                }
            }
        }
        for works in factories {
            let Some(one) = self.session.industry(works) else {
                continue;
            };
            let near = |town: &usize| distance(self.towns[*town].at, one.at) < 700.0;
            let with_station = |town: &usize| self.towns[*town].station.is_some();
            let Some(town) = (0..self.towns.len()).filter(with_station).find(near) else {
                continue;
            };
            let lies = |name: &String| {
                let mut goods = self.towns[town].goods.iter();
                let there = goods.find(|one| &one.cargo == name);
                there.map_or(0.0, |one| one.loads)
            };
            let wants = one.trade.ways.iter().flatten();
            let wants: Vec<String> = wants.filter(|name| lies(name) < 1.0).cloned().collect();
            for cargo in wants {
                let fed = |one: &&super::Service| {
                    one.ends.contains(&town)
                        && one.asked.as_ref().is_some_and(|asked| asked.0 == cargo)
                };
                if self.services.iter().filter(fed).count() >= 2 {
                    continue;
                }
                // What the dearest locomotive on sale costs: each plan has its own.
                let price = self.offers.iter().map(|offer| offer.price);
                let price = price.fold(0.0, f64::max);
                let plans = self.plans(self.spare().min(price * 1.5), Some(&cargo), None);
                let bring = plans
                    .into_iter()
                    .filter(|plan| plan.joined && plan.loads > 0.5);
                let bring = bring.filter(|plan| plan.ends.contains(&town));
                let best = bring.max_by(|a, b| a.loads.total_cmp(&b.loads));
                let full = self.services.len() >= self.most_trains() * 4 / 3;
                let least = self.least().filter(|_| full);
                let Some(plan) = best.filter(|_| !full || least.is_some()) else {
                    continue;
                };
                if self.carry_out(plan, Some(&cargo), |_| true) {
                    if let Some((train, _)) = least {
                        self.retire(train);
                    }
                }
            }
        }
    }

    /// Works that stand by a town already for a cargo.
    fn works_at(&self, town: usize) -> usize {
        let near = |at: [f64; 2]| distance(at, self.towns[town].at) < 700.0;
        let built = self.session.built_industries().iter();
        built.filter(|one| near(one.at)).count()
    }

    /// Works by a station of the company that make a cargo for the goal and are not half busy:
    /// they sold less than half of what they can make in their last full year, or had none
    /// yet. With the town whose station it is.
    fn idle_maker(&self, cargo: &str, at: Option<(Way, i32)>) -> Option<(usize, usize)> {
        let all = self.session.industries().into_iter();
        let mut makers = all.filter(|one| one.trade.makes.iter().any(|made| made == cargo));
        makers.find_map(|one| {
            let mut towns = 0..self.towns.len();
            let town = towns.find(|town| {
                let place = &self.towns[*town];
                place.station.is_some()
                    && distance(place.at, one.at) < 700.0
                    && self.on_the_way(*town, at)
            })?;
            let price = self.session.goods_at(one.at, cargo)?.price;
            let made = f64::from(one.books.revenue[1]) / f64::from(price.max(1));
            let shown = self.year() - one.books.built > 1;
            (!shown || made < 0.5 * one.trade.capacity).then_some((one.works, town))
        })
    }

    /// Gets idle works what they lack before others of their kind are built: by the company's
    /// trains where it lies on its track; else by the rights where it is made nearby, if they
    /// cost less than a mill; else by a mill. The dollars to save for it.
    fn wake(&mut self, works: usize, town: usize, short: f64, left: f64) -> f64 {
        self.woken.insert(works);
        let Some(one) = self.session.industry(works) else {
            return 0.0;
        };
        let chains = self.chains();
        let lies = |town: usize, name: &str| {
            let goods = self.towns[town].goods.iter();
            goods
                .filter(|one| one.cargo == name)
                .map(|one| one.loads)
                .sum::<f64>()
        };
        let lacks = |name: &&String| lies(town, name) < 1.0;
        let hauled = |name: &&String| {
            (0..self.towns.len()).any(|other| {
                other != town && chains[other] == chains[town] && lies(other, name) > 1.0
            })
        };
        let wants = one.trade.ways.iter().flatten();
        let Some(input) = wants.filter(lacks).find(|name| !hauled(name)).cloned() else {
            return 0.0;
        };
        let types = self.session.industries_to_build().into_iter();
        let mills = types.filter(|one| self.session.recipe_of(&one.name).makes.contains(&input));
        let mill = mills
            .map(|one| self.session.industry_cost(one) as f64)
            .fold(f64::INFINITY, f64::min);
        const NEAR: f64 = 60.0 * TERRAIN_CELL_UNITS;
        let here = self.towns[town].at;
        let all = self.session.industries().into_iter();
        let shut = all
            .filter(|one| one.trade.makes.contains(&input) && distance(one.at, here) < NEAR)
            .filter_map(|one| self.session.rights()?.lacking(one.at));
        let rights = shut
            .filter_map(|none| Some((none.price? as f64, none.territory)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match rights {
            Some((price, territory)) if price < mill => {
                if price > self.spare() {
                    return price;
                }
                self.buy_right(territory);
                0.0
            }
            _ => self.build_for_the_goal(&input, None, short, left, true),
        }
    }

    /// How good a town is to make a cargo in, where it is on track to a place the
    /// cargo counts at: by the loads that lie there of the scarcest thing it takes.
    fn maker_at(&self, town: usize, at: Option<(Way, i32)>, ways: &[Vec<String>]) -> Option<f64> {
        if self.full.contains(&town) || !self.on_the_way(town, at) {
            return None;
        }
        let goods = &self.towns[town].goods;
        let lies = |name: &String| {
            let mut goods = goods.iter();
            goods
                .find(|one| &one.cargo == name)
                .map_or(0.0, |one| one.loads)
        };
        let scarcest = |way: &Vec<String>| way.iter().map(lies).fold(f64::INFINITY, f64::min);
        let most = ways.iter().map(scarcest).fold(0.0, f64::max);
        let share = most / (1.0 + self.works_at(town) as f64);
        // A short way brings it in more often.
        let near = match at {
            Some((Way::To, id)) => (0..self.towns.len())
                .filter(|one| self.counts_in(*one, id) && self.towns[*one].station.is_some())
                .map(|one| distance(self.towns[one].at, self.towns[town].at))
                .fold(f64::INFINITY, f64::min),
            _ => 0.0,
        };
        (share > 0.4).then_some(share / (1.0 + near / 20_000.0))
    }

    /// How good a town is to draw a cargo to: another town on its track has it, and
    /// this one has none.
    fn taker_at(&self, town: usize, cargo: &str, at: Option<(Way, i32)>) -> Option<f64> {
        if self.full.contains(&town) || self.works_at(town) > 1 {
            return None;
        }
        let chains = self.chains();
        let chain = chains[town]?;
        let has = |town: usize| {
            let mut goods = self.towns[town].goods.iter();
            goods
                .find(|one| one.cargo == cargo)
                .map_or(0.0, |one| one.loads)
        };
        let counted = |source: usize| match at {
            Some((Way::From, id)) => self.counts_in(source, id),
            Some((Way::To, id)) => self.counts_in(town, id),
            None => true,
        };
        let sources = (0..self.towns.len()).filter(|source| {
            let away = distance(self.towns[*source].at, self.towns[town].at);
            *source != town
                && chains[*source] == Some(chain)
                && counted(*source)
                && (2_000.0..15_000.0).contains(&away)
        });
        let there = sources.map(has).fold(0.0, f64::max);
        (there > 1.0 && has(town) < 1.0).then_some(there)
    }

    fn counts_in(&self, town: usize, territory: i32) -> bool {
        let map = self.session.territories();
        map.and_then(|map| map.counted_at(self.towns[town].at)) == Some(territory)
    }

    /// Whether a train can take goods from a town to where they count.
    fn on_the_way(&self, town: usize, at: Option<(Way, i32)>) -> bool {
        let chains = self.chains();
        let Some(chain) = chains[town] else {
            return false;
        };
        let others =
            (0..self.towns.len()).filter(|one| *one != town && chains[*one] == Some(chain));
        match at {
            None => others.count() > 0,
            Some((Way::To, id)) => {
                !self.counts_in(town, id) && others.into_iter().any(|one| self.counts_in(one, id))
            }
            Some((Way::From, id)) => {
                self.counts_in(town, id) && others.into_iter().any(|one| !self.counts_in(one, id))
            }
        }
    }

    /// A free place for works in the cell of a town's station, where its goods lie,
    /// nearest the station first.
    fn works_site(&self, town: usize, kind: &str) -> Option<([f64; 2], f64)> {
        let id = self.towns[town].station?;
        let stations = self.session.built_stations();
        let centre = stations.iter().find(|one| one.id == id)?.at;
        let side = CELL_SIDE as f64 * TERRAIN_CELL_UNITS;
        let cell = |at: [f64; 2]| at.map(|at| (at / side).floor());
        let step = 46.0;
        let mut points: Vec<[f64; 2]> = (-8..=8)
            .flat_map(|x| (-8..=8).map(move |z| [x, z]))
            .map(|by| [0, 1].map(|axis| centre[axis] + step * f64::from(by[axis])))
            .filter(|at| cell(*at) == cell(centre))
            .collect();
        points.sort_by(|a, b| distance(*a, centre).total_cmp(&distance(*b, centre)));
        points.into_iter().find_map(|at| {
            [0.0, std::f64::consts::FRAC_PI_2]
                .into_iter()
                .find(|heading| {
                    self.session
                        .check_build_industry(kind, at, *heading)
                        .is_ok()
                })
                .map(|heading| (at, heading))
        })
    }
}
