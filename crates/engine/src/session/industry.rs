//! The company's industry (#393, `docs/evidence/industry-ownership-v1.md`): the
//! orders to buy, build and sell one, its profits as they come, and what a host
//! can show of each.

mod rivals;

use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::Arc;

use rt3_kit::companies::Line;
use rt3_kit::events::kind::Period;

use super::overview::works_share;
use super::Session;
use crate::freight::IndustryOwner;
use crate::freight::{Books, Freight, CELL_UNITS, INNS};
use crate::industry::{
    check_site, IndustryRefusal, IndustryRules, IndustryType, BUILT_WORKS_BASE, SOLD_FOR,
};
use crate::prices::afford;
use crate::site::rectangle_by;
use crate::track::{Footprint, Provenance, WorldPoint};

/// How far below nothing the cash may fall by an upgrade, as in the original.
const UPGRADE_CREDIT: f64 = 500.0;

/// The industry of a game: the boot input and the state that follows from it.
#[derive(Debug, Clone)]
pub(super) struct Industry {
    rules: Arc<IndustryRules>,
    /// The company's, by their place among the buildings, and what each stands
    /// at in its books.
    owned: BTreeMap<usize, f64>,
    /// Those it built, in order.
    built: Vec<BuiltIndustry>,
    /// What they earned this year and in the years before, the losses of sales
    /// taken off (ledger line 3).
    profits: [f64; 2],
}

impl Industry {
    fn new(rules: Arc<IndustryRules>) -> Self {
        Self {
            rules,
            owned: BTreeMap::new(),
            built: Vec::new(),
            profits: [0.0; 2],
        }
    }

    /// Another company's, that earned so much this year and before.
    pub(super) fn for_rival(&self, profits: [f64; 2]) -> Box<Self> {
        Box::new(Self {
            profits,
            ..Self::new(Arc::clone(&self.rules))
        })
    }

    /// What each it owns stands at in its books.
    pub(super) fn owned(&self) -> &BTreeMap<usize, f64> {
        &self.owned
    }

    pub(super) fn has_owned(&self) -> bool {
        !self.owned.is_empty()
    }

    pub(super) fn write(&self, out: &mut String) {
        let [year, before] = self.profits.map(f64::to_bits);
        write!(out, "industry {year:016x} {before:016x}").unwrap();
        for (works, paid) in &self.owned {
            write!(out, " {works} {:016x}", paid.to_bits()).unwrap();
        }
        out.push('\n');
    }
}

/// The gigawatt-hours that power plants made (`0x00411444`, `0x00411470`).
#[derive(Debug, Clone, Default)]
pub(super) struct Power {
    /// This year's and those of the years before: under `None` of all plants on the map, under
    /// 0 of the player's and under its number of another company's, whoever has the plants
    /// since.
    made: BTreeMap<Option<u32>, [f32; 2]>,
}

impl Power {
    /// Whole ones, as the original cuts them (`0x0042f903`).
    pub(super) fn of(&self, whose: Option<u32>, period: Period) -> i64 {
        let [year, before] = self.made.get(&whose).copied().unwrap_or_default();
        (match period {
            Period::YearToDate => year,
            Period::LifeToDate => before + year,
        }) as i64
    }

    fn add(&mut self, made: BTreeMap<Option<u32>, f32>) {
        for (whose, made) in made {
            self.made.entry(None).or_default()[0] += made;
            if whose.is_some() {
                self.made.entry(whose).or_default()[0] += made;
            }
        }
    }

    /// The player runs a company now that was another's, and left theirs to nobody.
    pub(super) fn change_places(&mut self, taken: u32, left: u32) {
        let own = self.made.remove(&Some(0));
        if let Some(theirs) = self.made.remove(&Some(taken)) {
            self.made.insert(Some(0), theirs);
        }
        if let Some(own) = own {
            self.made.insert(Some(left), own);
        }
    }

    pub(super) fn write(&self, out: &mut String) {
        for (whose, [year, before]) in &self.made {
            let whose = whose.map_or(-1, i64::from);
            let [year, before] = [year, before].map(|made| made.to_bits());
            writeln!(out, "power {whose} {year:08x} {before:08x}").unwrap();
        }
    }
}

/// An industry the company built.
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltIndustry {
    /// Its place among the buildings, by which orders name it.
    pub works: usize,
    /// The type's name.
    pub kind: String,
    pub at: WorldPoint,
    pub heading: f64,
}

/// An industry of the map as it stands, for a host.
#[derive(Debug, Clone, PartialEq)]
pub struct IndustryView {
    /// Its place among the buildings, by which orders name it.
    pub works: usize,
    /// The type's name as orders give it, and as people see it.
    pub kind: String,
    pub label: String,
    pub at: WorldPoint,
    pub trade: Trade,
    pub upgraded: bool,
    pub books: Books,
    pub owner: IndustryOwner,
    /// Owned by the company, and what it stands at in its books.
    pub owned: Option<f64>,
    /// What buying it costs now; `None` for what nobody can buy.
    pub price: Option<i64>,
}

/// What an industry makes and takes in this year.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trade {
    /// The names of what it makes, each once.
    pub makes: Vec<String>,
    /// What it needs, a list for each way of working: one of them will do.
    pub ways: Vec<Vec<String>>,
    /// It makes something without any of them.
    pub unaided: bool,
    /// Loads a year at most, where prices are the base ones.
    pub capacity: f64,
}

impl IndustryView {
    /// What it earned last year, its first full account.
    pub fn last_year(&self) -> f64 {
        self.books.profit(1)
    }
}

impl Session {
    /// Lets the company buy, build and sell industry, a boot input: in a game
    /// with the map's freight, before any order, or `None`.
    pub fn with_industry(mut self, rules: IndustryRules) -> Option<Session> {
        self.start?;
        if !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.carriage.as_mut()?.keep_books();
        self.industry = Some(Box::new(Industry::new(Arc::new(rules))));
        self.boot_digest.take();
        Some(self)
    }

    /// What the company may own; `None` in a game without industry.
    pub fn industry_rules(&self) -> Option<&IndustryRules> {
        self.industry.as_deref().map(|industry| &*industry.rules)
    }

    /// The industries the company built, in order.
    pub fn built_industries(&self) -> &[BuiltIndustry] {
        self.industry
            .as_deref()
            .map_or(&[], |industry| &industry.built)
    }

    /// How many industries the company has.
    pub fn industries_owned(&self) -> usize {
        self.industry
            .as_deref()
            .map_or(0, |industry| industry.owned.len())
    }

    /// What the company's industries earned: this year, or since the start.
    /// `None` in a game without industry.
    pub fn industry_profit(&self, this_year: bool) -> Option<f64> {
        let [year, before] = self.industry.as_deref()?.profits;
        Some(if this_year { year } else { year + before })
    }

    /// What the company's industries stand at in its books.
    pub(super) fn industry_value(&self) -> f64 {
        let industry = self.industry.as_deref();
        industry.map_or(0.0, |industry| industry.owned.values().sum())
    }

    /// Every industry of the map, in the order of their numbers. Empty in a game
    /// without industry.
    pub fn industries(&self) -> Vec<IndustryView> {
        let (Some(industry), Some(freight)) = (&self.industry, self.freight()) else {
            return Vec::new();
        };
        let count = freight.map().buildings.len();
        let dear = self.industry_dearness();
        (0..count)
            .filter_map(|works| view(industry, &freight, works, dear))
            .collect()
    }

    /// One industry of the map by its number.
    pub fn industry(&self, works: usize) -> Option<IndustryView> {
        view(
            self.industry.as_deref()?,
            &*self.freight()?,
            works,
            self.industry_dearness(),
        )
    }

    /// What an industry of the company's would cost now if it were for sale; `None` for one it
    /// does not own or that nobody can buy.
    pub fn industry_worth(&self, works: usize) -> Option<i64> {
        let industry = self.industry.as_deref()?;
        let freight = self.freight()?;
        industry.owned.get(&works)?;
        let kind = freight.map().buildings.get(works)?.kind;
        let one = industry.rules.get(&freight.map().kinds.get(kind)?.name)?;
        let (books, upgraded) = (*freight.books(works)?, freight.is_upgraded(works));
        let dear = self.industry_dearness();
        (one.can_buy).then(|| price(&freight, one, &books, upgraded, dear))
    }

    /// How well an industry earns against its price, 0 to 1 ([`works_share`]). `None` for one
    /// that nobody can buy, such as a town's bakery (`0x00413710`).
    pub fn works_earn(&self, works: usize) -> Option<f64> {
        let industry = self.industry.as_deref()?;
        let freight = self.freight()?;
        let kind = freight.map().buildings.get(works)?.kind;
        let one = industry.rules.get(&freight.map().kinds.get(kind)?.name)?;
        if !one.can_buy {
            return None;
        }
        let upgrade = one.upgrade.filter(|_| freight.is_upgraded(works));
        let cost = (one.base + upgrade.unwrap_or(0)) as f64;
        let over = (f64::from(freight.month()) - 1.0) / 12.0;
        let books = freight.books(works)?;
        Some(works_share(books, cost, freight.year(), over))
    }

    /// What events multiply the price of an industry by, bought or built.
    fn industry_dearness(&self) -> f64 {
        self.dearness("industry-buy-build-cost")
    }

    /// What a new industry of a type costs now.
    pub fn industry_cost(&self, one: &IndustryType) -> i64 {
        dearer(one.cost, self.industry_dearness())
    }

    /// The types the company can build now, in the order of their names: those
    /// the scenario has and whose year has come.
    pub fn industries_to_build(&self) -> Vec<&IndustryType> {
        let year = self.date().map_or(0, |date| date.year as i32);
        let Some(industry) = &self.industry else {
            return Vec::new();
        };
        if industry.rules.bars_building {
            return Vec::new();
        }
        let able = |one: &&IndustryType| one.can_build && one.offered && one.first_year <= year;
        let mut types: Vec<&IndustryType> = industry.rules.types.iter().filter(able).collect();
        types.sort_by(|a, b| a.label.cmp(&b.label));
        types
    }

    /// The houses for a station's passengers and mail that the company can build now, in the
    /// order of their names.
    pub fn houses_to_build(&self) -> Vec<&IndustryType> {
        let year = self.date().map_or(0, |date| date.year as i32);
        let travel = self.freight().is_some_and(|freight| freight.has_express());
        let Some(industry) = self.industry.as_ref().filter(|_| travel) else {
            return Vec::new();
        };
        let able = |one: &&IndustryType| !industry.rules.bars_houses && one.first_year <= year;
        let mut types: Vec<&IndustryType> = industry.rules.houses.iter().filter(able).collect();
        types.sort_by(|a, b| a.label.cmp(&b.label));
        types
    }

    /// What a type makes and takes in this year.
    pub fn recipe_of(&self, kind: &str) -> Trade {
        let Some(freight) = self.freight() else {
            return Trade::default();
        };
        let kinds = &freight.map().kinds;
        let kind = kinds.iter().position(|one| one.name == kind);
        kind.map(|kind| trade(&freight, kind)).unwrap_or_default()
    }

    /// Checks a `BuyIndustry` as [`Session::apply`] would, without applying it:
    /// what it costs. 0 in a sandbox.
    pub fn check_buy_industry(&self, works: usize) -> Result<i64, IndustryRefusal> {
        let industry = self
            .industry
            .as_deref()
            .ok_or(IndustryRefusal::NotInThisGame)?;
        if industry.rules.bars_buying {
            return Err(IndustryRefusal::BuyingBarred);
        }
        let one = self
            .industry(works)
            .ok_or(IndustryRefusal::UnknownIndustry { works })?;
        let name = one.label;
        let price = match (one.owned, one.price) {
            (Some(_), _) => return Err(IndustryRefusal::AlreadyOwned { name }),
            (None, None) => return Err(IndustryRefusal::NotForSale { name }),
            (None, Some(price)) => price,
        };
        if let Some(none) = self.rights().and_then(|rights| rights.lacking(one.at)) {
            return Err(IndustryRefusal::NoRights(none));
        }
        self.pay_for_industry(name, price)
    }

    /// A price the company can pay: nothing in a sandbox.
    fn pay_for_industry(&self, name: String, price: i64) -> Result<i64, IndustryRefusal> {
        if self.prices.is_none() {
            return Ok(0);
        }
        match afford(price as f64, self.player.cash) {
            Err(short) => Err(IndustryRefusal::TooExpensive { name, short }),
            Ok(()) => Ok(price),
        }
    }

    /// Checks a `SellIndustry` as [`Session::apply`] would: what it brings. 0 in
    /// a sandbox, where nothing was paid for it.
    pub fn check_sell_industry(&self, works: usize) -> Result<i64, IndustryRefusal> {
        let industry = self
            .industry
            .as_deref()
            .ok_or(IndustryRefusal::NotInThisGame)?;
        match industry.owned.get(&works) {
            Some(paid) => Ok((paid * SOLD_FOR) as i64),
            None => match self.industry(works) {
                Some(one) => Err(IndustryRefusal::NotOwned { name: one.label }),
                None => Err(IndustryRefusal::UnknownIndustry { works }),
            },
        }
    }

    /// Checks an `UpgradeIndustry` as [`Session::apply`] would: what it costs, 65 % of the
    /// type's base cost with what events do to it (`0x00426aa0`). 0 in a sandbox.
    pub fn check_upgrade_industry(&self, works: usize) -> Result<i64, IndustryRefusal> {
        let industry = self
            .industry
            .as_deref()
            .ok_or(IndustryRefusal::NotInThisGame)?;
        let one = self
            .industry(works)
            .ok_or(IndustryRefusal::UnknownIndustry { works })?;
        let name = one.label;
        if one.owned.is_none() {
            return Err(IndustryRefusal::NotOwned { name });
        }
        let kind = industry.rules.get(&one.kind);
        let Some(cost) = kind.and_then(|kind| kind.upgrade) else {
            return Err(IndustryRefusal::NoUpgrade { name });
        };
        if one.upgraded {
            return Err(IndustryRefusal::AlreadyUpgraded { name });
        }
        let price = dearer(cost, self.industry_dearness());
        if self.prices.is_some() && price as f64 <= self.player.cash + UPGRADE_CREDIT {
            return Ok(price);
        }
        self.pay_for_industry(name, price)
    }

    /// Checks a `BuildIndustry` as [`Session::apply`] would, without applying it:
    /// what it costs. 0 in a sandbox.
    pub fn check_build_industry(
        &self,
        kind: &str,
        at: WorldPoint,
        heading: f64,
    ) -> Result<i64, IndustryRefusal> {
        let one = self.type_to_build(kind)?;
        let industry = self.industry.as_deref().expect("it has the type");
        let site = at;
        // The industries of the map that no footprint stands for yet.
        let others: Vec<(String, Vec<WorldPoint>)> = {
            let freight = self.freight().ok_or(IndustryRefusal::NotInThisGame)?;
            let map = freight.map();
            let built = |works: usize| industry.built.iter().any(|one| one.works == works);
            let standing = freight.standing();
            standing
                .filter(|(works, placed)| map.kinds[placed.kind].industry && !built(*works))
                .filter_map(|(_, placed)| {
                    let kind = industry.rules.get(&map.kinds[placed.kind].name)?;
                    let at = [placed.x * CELL_UNITS, placed.z * CELL_UNITS];
                    // Corners that reach each other, at most.
                    let reach = |half: [f64; 2]| half[0] + half[1];
                    if crate::track::distance(at, site) > reach(kind.half) + reach(one.half) {
                        return None;
                    }
                    let label = format!("the {}", kind.label.to_lowercase());
                    Some((label, rectangle_by(self.angles, at, 0.0, kind.half)))
                })
                .collect()
        };
        check_site(
            &self.track_world(),
            &self.network,
            (at, heading),
            one.half,
            &others,
        )?;
        self.pay_for_industry(one.label.clone(), self.industry_cost(one))
    }

    /// The type an order names, if the company can build it now.
    fn type_to_build(&self, name: &str) -> Result<&IndustryType, IndustryRefusal> {
        let industry = self
            .industry
            .as_deref()
            .ok_or(IndustryRefusal::NotInThisGame)?;
        let rules = &industry.rules;
        let travel = self.freight().is_some_and(|freight| freight.has_express());
        let mut houses = rules.houses.iter().filter(|_| travel);
        let house = houses.find(|one| one.name == name);
        if match house {
            Some(_) => rules.bars_houses,
            None => rules.bars_building,
        } {
            return Err(IndustryRefusal::BuildingBarred);
        }
        let mut types = rules.types.iter();
        let one = house
            .or_else(|| types.find(|one| one.name == name && one.can_build))
            .ok_or_else(|| IndustryRefusal::UnknownType {
                name: name.to_string(),
            })?;
        let label = one.label.clone();
        if !one.offered {
            return Err(IndustryRefusal::NotOffered { name: label });
        }
        let year = self.date().map_or(0, |date| date.year as i32);
        if one.first_year > year {
            return Err(IndustryRefusal::NotYet {
                name: label,
                year: one.first_year,
            });
        }
        Ok(one)
    }

    pub(super) fn buy_industry(&mut self, works: usize) -> Result<(), IndustryRefusal> {
        let price = self.check_buy_industry(works)? as f64;
        self.player.cash -= price;
        self.take_over(works, price);
        Ok(())
    }

    /// Writes an industry into the company's books. What it earns from this
    /// tick on is the company's.
    pub(super) fn take_over(&mut self, works: usize, paid: f64) {
        let (Some(industry), Some(carriage)) = (&mut self.industry, &self.carriage) else {
            return;
        };
        let owner = self
            .guest
            .as_deref()
            .map_or(IndustryOwner::Player, |guest| {
                IndustryOwner::Rival(guest.whose.company as u32)
            });
        carriage.freight(self.tick).set_industry_owner(works, owner);
        industry.owned.insert(works, paid);
    }

    /// Settles what a departing rival's industries earned and removes its assets.
    pub(super) fn hand_over_industries(&mut self) -> BTreeMap<usize, f64> {
        let Some(industry) = self.industry.as_deref_mut().filter(|one| one.has_owned()) else {
            return BTreeMap::new();
        };
        let owned = std::mem::take(&mut industry.owned);
        if let (Some(guest), Some(carriage)) = (&self.guest, &self.carriage) {
            let company = guest.whose.company as u32;
            let earned = carriage.freight(self.tick).take_rival_profit(company);
            self.note_industry_profits(earned);
        }
        owned
    }

    /// Industries that are no more leave the books, as a loss of the year's profits. What
    /// they stood at.
    pub(super) fn strike_industries(&mut self, gone: &[usize]) -> f64 {
        let Some(industry) = self.industry.as_deref_mut() else {
            return 0.0;
        };
        let stood = gone.iter().filter_map(|works| industry.owned.remove(works));
        let stood: f64 = stood.sum();
        industry.profits[0] -= stood;
        industry.built.retain(|one| !gone.contains(&one.works));
        let slot = |works: &usize| BUILT_WORKS_BASE + works;
        let prints = &mut self.live_site.footprints;
        prints.retain(|print| !gone.iter().any(|works| slot(works) == print.slot));
        stood
    }

    pub(super) fn release_industries(&mut self) {
        let owned = self.hand_over_industries();
        if !owned.is_empty() {
            if let Some(carriage) = &self.carriage {
                let mut freight = carriage.freight(self.tick);
                for works in owned.into_keys() {
                    freight.set_industry_owner(works, IndustryOwner::Unowned);
                }
            }
        }
    }

    pub(super) fn build_industry(
        &mut self,
        kind: &str,
        at: WorldPoint,
        heading: f64,
    ) -> Result<(), IndustryRefusal> {
        let price = self.check_build_industry(kind, at, heading)? as f64;
        let one = self.type_to_build(kind)?.clone();
        let unknown = IndustryRefusal::UnknownType {
            name: kind.to_string(),
        };
        let Some(carriage) = &self.carriage else {
            return Err(unknown);
        };
        let works = carriage.build_works(self.tick, kind, at).ok_or(unknown)?;
        self.player.cash -= price;
        self.take_over(works, price);
        let industry = self.industry.as_mut().expect("it has the type");
        industry.built.push(BuiltIndustry {
            works,
            kind: kind.to_string(),
            at,
            heading,
        });
        self.live_site.footprints.push(Footprint {
            slot: BUILT_WORKS_BASE + works,
            building_type: one.model,
            provenance: Provenance::Declared,
            polygon: rectangle_by(self.angles, at, heading, one.half),
        });
        self.buildings_changed();
        Ok(())
    }

    /// Sells an industry for half of what was paid (`0x00426a10`): it leaves the
    /// books, and the other half is a loss of the year's industry profits.
    pub(super) fn sell_industry(&mut self, works: usize) -> Result<(), IndustryRefusal> {
        let price = self.check_sell_industry(works)? as f64;
        let (Some(industry), Some(carriage)) = (&mut self.industry, &self.carriage) else {
            return Err(IndustryRefusal::NotInThisGame);
        };
        carriage.freight(self.tick).set_owned(works, false);
        let loss = industry.owned.remove(&works).unwrap_or(0.0) - price;
        industry.profits[0] -= loss;
        self.player.cash += price;
        self.player.revenue -= loss;
        self.note_line(Line::IndustryProfits, -loss);
        Ok(())
    }

    /// Upgrades an industry: what it costs is added to what it stands at in the books.
    pub(super) fn upgrade_industry(&mut self, works: usize) -> Result<(), IndustryRefusal> {
        let price = self.check_upgrade_industry(works)? as f64;
        let (Some(industry), Some(carriage)) = (&mut self.industry, &self.carriage) else {
            return Err(IndustryRefusal::NotInThisGame);
        };
        carriage.freight(self.tick).upgrade(works);
        *industry.owned.entry(works).or_default() += price;
        self.player.cash -= price;
        Ok(())
    }

    /// Pays the company what its industries earned in the week that ends with
    /// this tick: a quarter of the buildings each week, so each once a month
    /// (`0x00413580`). A loss is taken from the cash.
    pub(super) fn take_profits(&mut self) {
        let week = |tick: u64| tick * 4 / u64::from(self.rules.ticks_per_month);
        if week(self.tick) == week(self.tick - 1) {
            return;
        }
        self.take_power();
        let player = self.industry.as_deref().is_some_and(Industry::has_owned);
        let rivals = self.rivals_have_industry();
        if !player && !rivals {
            return;
        }
        let Some(mut freight) = self.freight() else {
            return;
        };
        let earned = player.then(|| freight.take_profits());
        let rival_profits = freight.take_rival_profits();
        drop(freight);
        if let Some(earned) = earned {
            self.note_industry_profits(earned);
        }
        for (company, earned) in rival_profits {
            self.pay_rival_industry(company, earned);
        }
    }

    /// Pays the company what passengers left at its hotels, taverns and restaurants in this
    /// tick (`0x0040d380`).
    pub(super) fn take_visits(&mut self) {
        let carriage = self.carriage.as_deref();
        if !carriage.is_some_and(|carriage| carriage.was_visited()) {
            return;
        }
        let dear = INNS.map(|(key, _)| self.dearness(key));
        let earned = self.freight().map_or(0.0, |mut one| one.take_visits(dear));
        if earned != 0.0 {
            self.note_industry_profits(earned);
        }
    }

    pub(super) fn note_industry_profits(&mut self, earned: f64) {
        let Some(industry) = &mut self.industry else {
            return;
        };
        industry.profits[0] += earned;
        self.player.cash += earned;
        self.player.revenue += earned;
        self.note_line(Line::IndustryProfits, earned);
    }

    /// What its industries had earned this year and before when the game began.
    pub(super) fn earned_before(&mut self, earned: [f64; 2]) {
        if let Some(industry) = &mut self.industry {
            industry.profits = earned;
        }
    }

    /// The gigawatt-hours that the company's power plants made, this year or since the start.
    /// `None` in a game that does not count them.
    pub fn electricity(&self, this_year: bool) -> Option<i64> {
        let period = match this_year {
            true => Period::YearToDate,
            false => Period::LifeToDate,
        };
        (self.counts_power()).then(|| self.power.of(Some(0), period))
    }

    /// Counts the electricity of the week, where the rules ask for it.
    pub(super) fn take_power(&mut self) {
        if !self.counts_power() {
            return;
        }
        let made = self.freight().map(|mut freight| freight.take_power());
        self.power.add(made.unwrap_or_default());
    }

    fn counts_power(&self) -> bool {
        let version = self
            .scenario
            .as_ref()
            .map_or(0, |scenario| scenario.version);
        version >= super::RULES_COUNTING_POWER
    }

    pub(super) fn end_industry_year(&mut self) {
        for made in self.power.made.values_mut() {
            *made = [0.0, made[0] + made[1]];
        }
        if let Some(industry) = &mut self.industry {
            industry.profits[1] += industry.profits[0];
            industry.profits[0] = 0.0;
        }
    }

    /// The industry before the first order.
    pub(super) fn restart_industry(&mut self) {
        self.power = Power::default();
        if let (Some(industry), Some(carriage)) = (&mut self.industry, &mut self.carriage) {
            carriage.keep_books();
            industry.owned.clear();
            industry.built.clear();
            industry.profits = [0.0; 2];
        }
    }

    /// The company's part of the session's digest. The books themselves are the
    /// freight's.
    pub(super) fn write_industry(&self, out: &mut String) {
        if let Some(industry) = &self.industry {
            industry.write(out);
        }
    }
}

/// A price with what events do to it, in whole dollars.
fn dearer(price: i64, factor: f64) -> i64 {
    (price as f64 * factor + 1e-6) as i64
}

fn price(freight: &Freight, one: &IndustryType, books: &Books, upgraded: bool, dear: f64) -> i64 {
    let upgrade = one.upgrade.filter(|_| upgraded).unwrap_or(0);
    let cost = (one.base + upgrade) as f64;
    dearer(books.price(cost, freight.year(), freight.month()), dear)
}

/// What a kind makes and takes in now.
fn trade(freight: &Freight, kind: usize) -> Trade {
    let name = |cargo: usize| freight.map().cargo[cargo].name.clone();
    let mut trade = Trade {
        capacity: freight.output_of(kind),
        ..Trade::default()
    };
    for recipe in freight.recipes_now(kind) {
        let made = recipe.output.map(|(cargo, _)| name(cargo));
        if let Some(made) = made.filter(|made| !trade.makes.contains(made)) {
            trade.makes.push(made);
        }
        let way: Vec<String> = recipe
            .inputs
            .iter()
            .map(|(cargo, _)| name(*cargo))
            .collect();
        if way.is_empty() {
            trade.unaided = true;
        } else if !trade.ways.contains(&way) {
            trade.ways.push(way);
        }
    }
    trade
}

fn view(industry: &Industry, freight: &Freight, works: usize, dear: f64) -> Option<IndustryView> {
    let map = freight.map();
    let placed = map
        .buildings
        .get(works)
        .filter(|_| !freight.is_gone(works))?;
    let kind = map.kinds.get(placed.kind)?;
    if !freight.keeps_accounts(placed.kind) {
        return None;
    }
    let one = industry.rules.get(&kind.name)?;
    let books = *freight.books(works)?;
    let upgraded = freight.is_upgraded(works);
    let mut trade = trade(freight, placed.kind);
    trade.capacity *= f64::from(placed.size) * if upgraded { 2.0 } else { 1.0 };
    let owned = industry.owned.get(&works).copied();
    let owner = freight.industry_owner(works)?;
    Some(IndustryView {
        owner,
        works,
        kind: kind.name.clone(),
        label: one.label.clone(),
        at: [placed.x * CELL_UNITS, placed.z * CELL_UNITS],
        trade,
        upgraded,
        books,
        owned,
        price: (one.can_buy && owner == IndustryOwner::Unowned)
            .then(|| price(freight, one, &books, upgraded, dear)),
    })
}
