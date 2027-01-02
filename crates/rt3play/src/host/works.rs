//! Industry in the window (#393, `docs/evidence/industry-ownership-v1.md`):
//! which one the pointer is on and what is said of it, the one being looked at,
//! and the place and the question of a new one.

use client_core::input::{Gesture, InputEvent};
use client_core::scene::{BuildingKind, Extent, FootprintInput, Orientation};
use client_core::{Tool, WorldPoint};
use engine::industry::{IndustryRefusal, BUILT_WORKS_BASE};
use engine::session::{DrawnBuilding, IndustryView, SessionOrder, Trade};
use engine::site::rectangle;
use engine::track::{distance, DRAWN_BASE};
use raster2d::Frame;

use super::{money, spoken, ActionError, SessionHost};
use crate::chrome::Activity;
use crate::landmarks::Coin;
use crate::railway::{Holder, IndustryCard, IndustryRow, OwnWorks, WorksPage, WorksRow};
use crate::{overlay, words, Ground};
use client_core::view::ZoomLevel;
use engine::freight::IndustryOwner;
use rt3_kit::buildings::YEARS_KEPT;
use rt3_kit::typed::plain_name;
use std::cell::RefCell;
use std::collections::HashMap;

/// How far from the middle of the view an industry of the list stands, as a share of
/// the view's width: its sheet takes the middle half.
const BESIDE: f64 = 0.375;

/// Where an industry of the map stands, for as long as it does.
#[derive(Debug, Clone)]
pub(super) struct Spot {
    works: usize,
    at: WorldPoint,
    heading: f64,
    half: [f64; 2],
    model: String,
    built: bool,
}

/// What the player is doing with industry.
#[derive(Debug, Default)]
pub(super) struct Dealing {
    /// The industry looked at, by its number.
    chosen: Option<usize>,
    /// The type being placed with the station pane's dial and the pointer, and
    /// the place its question is about.
    siting: Option<String>,
    site: Option<WorldPoint>,
    /// The industries of the map, and what they were read for
    /// ([`engine::session::Session::buildings_moved`]).
    spots: Vec<Spot>,
    /// The houses, churches, schools and shops the game drew, as they stand.
    houses: Vec<DrawnBuilding>,
    read_for: Option<usize>,
    houses_for: Option<usize>,
    /// Whether the list of what is for sale is open in the window.
    listing: bool,
    /// The page of it that shows.
    page: WorksPage,
    /// The industries the company can buy or has bought, as they were last read.
    trade: RefCell<Shelf>,
}

/// What the industries are read again for: the orders, the month and the cash.
type ShelfKey = (usize, u32, i64);

#[derive(Debug, Default)]
struct Shelf {
    read: Option<ShelfKey>,
    own: Vec<(usize, WorldPoint)>,
    /// The rows of those, by what they earned last year, and what they come to.
    owned: OwnWorks,
    /// For sale: what can be paid first, then what earned most for its price.
    works: Vec<Offered>,
    /// All that stand, by their names.
    all: Vec<(WorldPoint, WorksRow)>,
}

#[derive(Debug)]
struct Offered {
    works: usize,
    /// What it is and near what town, what it costs, and what it made last year.
    name: String,
    price: f64,
    last: f64,
    at: WorldPoint,
    payable: bool,
    row: WorksRow,
}

/// Names in a row: "wool, corn or coal".
fn listed(names: &[String], last: &str) -> String {
    let names: Vec<&str> = names.iter().map(|name| plain_name(name)).collect();
    match names.split_last() {
        None => String::new(),
        Some((one, [])) => one.to_lowercase(),
        Some((one, more)) => format!("{} {last} {one}", more.join(", ")).to_lowercase(),
    }
}

/// What an industry makes and takes in, in a sentence without its stop.
fn trade(trade: &Trade) -> String {
    let makes = listed(&trade.makes, "and");
    let ways: Vec<String> = trade.ways.iter().map(|way| listed(way, "and")).collect();
    match (makes.is_empty(), ways.is_empty()) {
        (false, false) if trade.unaided => {
            format!("Makes {makes}, and more with {}", listed(&ways, "or"))
        }
        (false, false) => format!("Makes {makes} from {}", listed(&ways, "or")),
        (false, true) => format!("Makes {makes}"),
        (true, false) => format!("Takes in {}", listed(&ways, "and")),
        (true, true) => "Does nothing this year".to_string(),
    }
}

/// A year's result in words.
fn result(profit: f64) -> String {
    if profit < 0.0 {
        format!("lost {}", money(-profit))
    } else {
        format!("earned {}", money(profit))
    }
}

/// The results of this year so far and of last year, in a sentence without its stop.
fn accounts([now, last]: [f64; 2]) -> String {
    match (now < 0.0) == (last < 0.0) {
        true => format!("{} this year, {} last", result(now), money(last.abs())),
        false => format!("{} this year, {} last", result(now), result(last)),
    }
}

/// All that an industry can take in, whichever way it works, each cargo once.
fn taken_in(trade: &Trade) -> Vec<String> {
    let mut takes: Vec<String> = Vec::new();
    for cargo in trade.ways.iter().flatten() {
        if !takes.contains(cargo) {
            takes.push(cargo.clone());
        }
    }
    takes
}

impl SessionHost {
    /// Reads where the industries stand again when one was built or is gone.
    pub(super) fn read_industries(&mut self) {
        self.read_houses();
        let Some(rules) = self.session.industry_rules() else {
            return;
        };
        let built = self.session.built_industries();
        // An event of the map can put some up too, and a town takes some down.
        let key = self.session.buildings_moved();
        if self.dealing.read_for == Some(key) {
            return;
        }
        let spot = |one: IndustryView| {
            let kind = rules.get(&one.kind)?;
            let own = built.iter().find(|own| own.works == one.works);
            // One the company built stands as it was put, one the game drew as it was drawn.
            let drawn = match own {
                Some(own) => Some((kind.model.clone(), own.heading)),
                None => {
                    let look = self.session.building_look(one.works);
                    look.map(|(model, heading, _)| (model, heading))
                }
            };
            let plain = || (kind.model.clone(), 0.0);
            let (model, heading) = drawn.unwrap_or_else(plain);
            Some(Spot {
                works: one.works,
                at: one.at,
                heading,
                half: kind.half,
                model,
                built: own.is_some(),
            })
        };
        let spots = self.session.industries().into_iter().filter_map(spot);
        self.dealing.spots = spots.collect();
        self.dealing.read_for = Some(key);
        // The one looked at may be gone, and its sheet with it.
        let stands = |works: &usize| self.session.industry(*works).is_some();
        self.dealing.chosen = self.dealing.chosen.filter(stands);
    }

    /// The same for the other buildings of the towns, where they are in the way of track.
    fn read_houses(&mut self) {
        let key = self.session.buildings_moved();
        if self.dealing.houses_for != Some(key) {
            self.dealing.houses = self.session.drawn_buildings();
            self.dealing.houses_for = Some(key);
        }
    }

    /// The buildings of the towns that the game drew, as the scene draws them, each with the
    /// name of its model.
    pub(super) fn house_footprints(&self) -> Vec<(FootprintInput, &str)> {
        let all = self.dealing.houses.iter().map(|house| {
            let [a, _, c, _] = house.corners[..] else {
                unreachable!("four corners");
            };
            let footprint = FootprintInput {
                slot: DRAWN_BASE + house.building,
                kind: BuildingKind::Building,
                centre: [0, 1].map(|axis| (a[axis] + c[axis]) / 2.0),
                heading: house.heading,
                half_extent: house.half,
                orientation: Orientation::Declared,
                extent: Extent::Declared,
            };
            (footprint, house.model.as_str())
        });
        all.collect()
    }

    /// The map's own industries as the scene draws them, each with its model's
    /// name. One the company built is on the track site already.
    pub(super) fn industry_footprints(&self) -> Vec<(FootprintInput, &str)> {
        let own = self.dealing.spots.iter().filter(|spot| !spot.built);
        own.map(|spot| {
            let footprint = FootprintInput {
                slot: BUILT_WORKS_BASE + spot.works,
                kind: BuildingKind::Building,
                centre: spot.at,
                heading: spot.heading,
                half_extent: spot.half,
                orientation: Orientation::Declared,
                extent: Extent::Declared,
            };
            (footprint, spot.model.as_str())
        })
        .collect()
    }

    /// The industry at a place of the ground, or the one whose coin is drawn there.
    fn industry_at(&self, at: WorldPoint) -> Option<&Spot> {
        if let Some(works) = self.coin_over(at) {
            return self.dealing.spots.iter().find(|spot| spot.works == works);
        }
        let near = |spot: &&Spot| distance(spot.at, at) <= spot.half[0].max(spot.half[1]);
        let away = |spot: &&Spot| distance(spot.at, at);
        let spots = self.dealing.spots.iter().filter(near);
        spots.min_by(|a, b| away(a).total_cmp(&away(b)))
    }

    /// The industry under the pointer, where nothing is being built.
    pub fn pointed_industry(&self) -> Option<usize> {
        if self.core.tool() != Tool::Select {
            return None;
        }
        Some(self.industry_at(self.pointer?)?.works)
    }

    /// Whether the station pane is placing an industry, and of which type.
    pub fn siting(&self) -> Option<&str> {
        self.dealing.siting.as_deref()
    }

    /// Where an industry of the map stands, by its number.
    pub fn industry_place(&self, works: usize) -> Option<WorldPoint> {
        let mut spots = self.dealing.spots.iter();
        Some(spots.find(|spot| spot.works == works)?.at)
    }

    /// Starts to place an industry of a type: the pointer shows where it would
    /// stand and the dial turns it.
    pub fn site_industry(&mut self, kind: &str) {
        if self.core.tool() != Tool::Station {
            self.select_tool(Tool::Station);
        }
        self.session_refusal = None;
        self.placing = None;
        self.dealing.siting = Some(kind.to_string());
        self.dealing.site = None;
    }

    /// Goes back to placing stations.
    pub fn leave_siting(&mut self) {
        (self.dealing.siting, self.dealing.site) = (None, None);
    }

    /// Looks at an industry, or at none.
    pub fn look_at_industry(&mut self, works: Option<usize>) {
        self.dealing.chosen = works;
    }

    /// Takes an event of the pointer for industry: a click on one, where nothing
    /// is being built, or on the place of a new one. `false` where the event is
    /// for the rest of the window.
    pub(super) fn deal(&mut self, event: &InputEvent) -> bool {
        let selecting = self.core.tool() == Tool::Select && !self.dealing.spots.is_empty();
        let siting = self.dealing.siting.is_some();
        if !selecting && !siting {
            return false;
        }
        let per_px = self.core.view().world_per_px();
        let gesture = self.works_clicks.feed(event, per_px);
        match gesture {
            Some(Gesture::Click { world, .. }) if siting => {
                let step = self.new_industry_at(world);
                self.dealing.site = step.is_ok().then_some(world);
                self.want_rights(step.err());
            }
            Some(Gesture::Click { world, .. }) => {
                self.dealing.chosen = self.industry_at(world).map(|spot| spot.works);
            }
            Some(Gesture::Cancel) if siting => self.leave_siting(),
            Some(Gesture::Cancel) => self.dealing.chosen = None,
            _ => {}
        }
        // The camera is the core's in any case.
        siting
            && !matches!(
                event,
                InputEvent::Pan { .. } | InputEvent::Zoom { .. } | InputEvent::Turn { .. }
            )
    }

    /// Keeps the territory an industry was refused in, so that its rights are
    /// offered.
    fn want_rights(&mut self, refusal: Option<IndustryRefusal>) {
        if let Some(IndustryRefusal::NoRights(none)) = refusal {
            self.wanted = none.price.map(|_| none.territory);
        }
    }

    /// What the industry being placed would cost at a point.
    fn new_industry_at(&self, at: WorldPoint) -> Result<i64, IndustryRefusal> {
        let kind = self.dealing.siting.as_deref().unwrap_or_default();
        self.session
            .check_build_industry(kind, at, self.siting_heading())
    }

    fn siting_heading(&self) -> f64 {
        self.core.station_site([0.0; 2]).heading
    }

    /// The territory whose rights the industry under the pointer would need.
    pub(super) fn site_lacks(&self) -> Option<engine::territory::NoRights> {
        self.dealing.siting.as_ref()?;
        match self.new_industry_at(self.pointer?) {
            Err(IndustryRefusal::NoRights(none)) => Some(none),
            _ => None,
        }
    }

    /// The Build button of the question: puts the industry up where it was
    /// placed.
    pub fn build_industry(&mut self) -> Result<(), ActionError> {
        let (Some(kind), Some(at)) = (self.dealing.siting.clone(), self.dealing.site.take()) else {
            return Ok(());
        };
        let heading = self.siting_heading();
        self.order_industry(SessionOrder::BuildIndustry { kind, at, heading })
    }

    /// Takes the question about a place back.
    pub fn leave_site(&mut self) {
        self.dealing.site = None;
    }

    /// Buys the industry looked at, or sells it where it is the company's.
    pub fn deal_in_industry(&mut self) -> Result<(), ActionError> {
        let Some(works) = self.dealing.chosen else {
            return Ok(());
        };
        let own = self
            .session
            .industry(works)
            .is_some_and(|one| one.owned.is_some());
        self.order_industry(if own {
            SessionOrder::SellIndustry { works }
        } else {
            SessionOrder::BuyIndustry { works }
        })
    }

    /// Upgrades the industry looked at.
    pub fn upgrade_industry(&mut self) -> Result<(), ActionError> {
        match self.dealing.chosen {
            Some(works) => self.order_industry(SessionOrder::UpgradeIndustry { works }),
            None => Ok(()),
        }
    }

    fn order_industry(&mut self, order: SessionOrder) -> Result<(), ActionError> {
        self.flush()?;
        self.apply(order)?;
        self.core.forget_refusal();
        (self.wanted, self.route_notice) = (None, None);
        self.read_industries();
        Ok(())
    }

    /// Whether there is a list of industry: something can be bought, or is owned.
    pub(super) fn lists_industry(&self) -> bool {
        self.sells_industry() || self.session.industries_owned() > 0
    }

    /// Whether the company can buy industry in this game.
    pub(super) fn sells_industry(&self) -> bool {
        let rules = self.session.industry_rules();
        rules.is_some_and(|rules| !rules.bars_buying)
    }

    /// Tells the host whether the list of the industries for sale is open: it is read
    /// for the window only then.
    pub fn read_market(&mut self, open: bool) {
        self.dealing.listing = open;
    }

    /// Tells the host which page of it shows.
    pub fn show_works(&mut self, page: WorksPage) {
        self.dealing.page = page;
    }

    /// The industry for sale that made most for its price last year, for so much at the most, as
    /// the list has it, at length and in short. None that would take longer than so many `years`
    /// to bring its price. `docs/evidence/first-line-v1.md` says why a company should have one.
    pub(super) fn works_that_pay(&self, most: f64, years: f64) -> Vec<String> {
        self.read_shelf();
        let shelf = self.dealing.trade.borrow();
        // The payable stand first, by what they made for their price.
        let mut payable = shelf.works.iter().take_while(|one| one.payable);
        let one = payable.find(|one| one.price <= most);
        let Some(one) = one.filter(|one| one.last * years >= one.price) else {
            return Vec::new();
        };
        vec![
            format!(
                "Meanwhile: {} for {} made {} last year (Industry).",
                one.name,
                money(one.price),
                money(one.last)
            ),
            format!("Meanwhile: industry for {} (Industry).", money(one.price)),
        ]
    }

    /// Reads what is for sale again when something of it can have changed.
    fn read_shelf(&self) {
        let key = (
            self.session.orders().len(),
            self.session.month(),
            self.session.player().cash as i64,
        );
        let mut shelf = self.dealing.trade.borrow_mut();
        if shelf.read == Some(key) {
            return;
        }
        *shelf = Shelf {
            read: Some(key),
            ..Shelf::default()
        };
        if !self.lists_industry() {
            return;
        }
        let paid = self.session.prices().is_some();
        let year = self.session.date().map_or(0, |date| date.year as i32);
        let mut sold: Vec<(f64, Offered)> = Vec::new();
        let mut owned: Vec<IndustryView> = Vec::new();
        let sells = self.sells_industry();
        for one in self.session.industries() {
            shelf.all.push((one.at, self.works_row(&one, year)));
            if one.owned.is_some() {
                shelf.own.push((one.works, one.at));
                owned.push(one);
                continue;
            }
            if !sells {
                continue;
            }
            let Some(price) = one.price else {
                continue;
            };
            let rights = self.session.rights();
            let barred = rights.is_some_and(|rights| rights.lacking(one.at).is_some());
            let payable = !barred && (!paid || price as f64 <= self.session.player().cash);
            let earned = if year > one.books.built {
                format!("{} last year", result(one.last_year()))
            } else {
                "new this year".to_string()
            };
            let more = match (barred, payable) {
                (true, _) => "; you have no rights there",
                (_, false) => "; more than you have",
                _ => "",
            };
            let row = WorksRow {
                name: match paid {
                    true => {
                        let price = money(price as f64);
                        format!("{}{}: {price}{more}", one.label, self.near(one.at))
                    }
                    false => format!("{}{}{more}", one.label, self.near(one.at)),
                },
                about: format!("{}; {earned}", self.does(&one.kind, &one.trade)),
                price: paid.then_some(price as f64),
                payable,
                barred,
                ..self.works_row(&one, year)
            };
            let offered = Offered {
                works: one.works,
                name: format!("{}{}", one.label, self.near(one.at)),
                price: price as f64,
                last: one.last_year(),
                at: one.at,
                payable,
                row,
            };
            sold.push((one.last_year() / price.max(1) as f64, offered));
        }
        sold.sort_by(|(a, one), (b, other)| {
            let first = other.payable.cmp(&one.payable);
            first.then(b.total_cmp(a)).then(one.works.cmp(&other.works))
        });
        shelf.works = sold.into_iter().map(|(_, offered)| offered).collect();
        shelf.owned = self.owned_rows(owned, year);
        // What was found out of those that can be bought or are owned is told of all.
        let mut known: HashMap<usize, WorksRow> = HashMap::new();
        for row in (shelf.works.iter().map(|one| &one.row)).chain(&shelf.owned.rows) {
            known.insert(row.works, row.clone());
        }
        for (_, row) in &mut shelf.all {
            if let Some(told) = known.remove(&row.works) {
                *row = told;
            }
        }
        (shelf.all).sort_by(|(_, a), (_, b)| (&a.label, &a.town).cmp(&(&b.label, &b.town)));
    }

    /// The name of the model that a kind of industry stands as.
    pub(super) fn industry_model(&self, kind: &str) -> Option<String> {
        Some(self.session.industry_rules()?.get(kind)?.model.clone())
    }

    /// What is to be said of an industry, whoever has it.
    fn works_row(&self, one: &IndustryView, year: i32) -> WorksRow {
        let rules = self.session.industry_rules();
        let kind = rules.and_then(|rules| rules.get(&one.kind));
        let takes = taken_in(&one.trade);
        let full = usize::try_from(year - one.books.built).unwrap_or(0);
        let years = (1..=full.min(YEARS_KEPT - 1)).rev();
        WorksRow {
            works: one.works,
            name: format!("{}{}", one.label, self.near(one.at)),
            about: self.does(&one.kind, &one.trade),
            label: one.label.clone(),
            town: self.town_near(one.at).unwrap_or_default().to_string(),
            model: kind.map_or(String::new(), |kind| kind.model.clone()),
            takes,
            makes: one.trade.makes.clone(),
            years: years.map(|ago| one.books.profit(ago)).collect(),
            holder: match one.owner {
                _ if one.owned.is_some() => Holder::Player,
                IndustryOwner::Unowned => Holder::Nobody,
                IndustryOwner::Player => Holder::Player,
                IndustryOwner::Rival(id) => {
                    let mut others = self.session.others().iter();
                    let name = others.find(|one| one.company == id).map(|one| &one.name);
                    Holder::Other(id, name.map_or("another company", |name| name).to_string())
                }
            },
            ..WorksRow::default()
        }
    }

    /// All industries that stand, while the list of them is open.
    pub(super) fn all_works(&self) -> Vec<WorksRow> {
        if !self.dealing.listing {
            return Vec::new();
        }
        self.read_shelf();
        let shelf = self.dealing.trade.borrow();
        shelf.all.iter().map(|(_, row)| row.clone()).collect()
    }

    /// What the company's own industries are, are worth and earned, the one that earned most
    /// last year first.
    fn owned_rows(&self, mut owned: Vec<IndustryView>, year: i32) -> OwnWorks {
        owned.sort_by(|a, b| {
            let earned = |one: &IndustryView| [one.last_year(), one.books.profit(0)];
            let ([a_last, a_now], [b_last, b_now]) = (earned(a), earned(b));
            let first = b_last.total_cmp(&a_last).then(b_now.total_cmp(&a_now));
            first.then(a.works.cmp(&b.works))
        });
        // What buying it would cost now; what was paid where nobody could buy it.
        let worth = |one: &IndustryView| {
            let price = self.session.industry_worth(one.works);
            price.map_or(one.owned, |price| Some(price as f64))
        };
        let paid = self.session.prices().is_some();
        let row = |one: &IndustryView| WorksRow {
            name: match worth(one).filter(|_| paid) {
                Some(worth) => {
                    let place = self.near(one.at);
                    format!("{}{place}: worth {}", one.label, money(worth))
                }
                None => format!("{}{}", one.label, self.near(one.at)),
            },
            about: if year > one.books.built {
                accounts([one.books.profit(0), one.last_year()])
            } else {
                format!("New: {} this year", result(one.books.profit(0)))
            },
            price: worth(one).filter(|_| paid),
            ..self.works_row(one, year)
        };
        let sum = |of: &dyn Fn(&IndustryView) -> f64| owned.iter().map(of).sum::<f64>();
        OwnWorks {
            count: owned.len(),
            worth: match paid {
                true => format!("worth {}", money(sum(&|one| worth(one).unwrap_or(0.0)))),
                false => String::new(),
            },
            earned: accounts([
                sum(&|one| one.books.profit(0)),
                sum(&IndustryView::last_year),
            ]),
            rows: owned.iter().map(row).collect(),
        }
    }

    /// The company's own industries: how many, and their rows while the list is open.
    pub(super) fn own_works(&self) -> OwnWorks {
        let count = self.session.industries_owned();
        if !self.dealing.listing {
            return OwnWorks {
                count,
                ..OwnWorks::default()
            };
        }
        self.read_shelf();
        self.dealing.trade.borrow().owned.clone()
    }

    /// The rows of the list of what is for sale.
    pub(super) fn works_rows(&self) -> Vec<WorksRow> {
        if !self.dealing.listing {
            return Vec::new();
        }
        self.read_shelf();
        let shelf = self.dealing.trade.borrow();
        shelf.works.iter().map(|one| one.row.clone()).collect()
    }

    /// Where those of the page that is open are, for the radar.
    pub(super) fn works_marks(&self) -> Vec<WorldPoint> {
        if !self.dealing.listing {
            return Vec::new();
        }
        self.read_shelf();
        let shelf = self.dealing.trade.borrow();
        let sold = shelf.works.iter();
        match self.dealing.page {
            WorksPage::Own => shelf.own.iter().map(|(_, at)| *at).collect(),
            WorksPage::ForSale => sold.map(|one| one.at).collect(),
            WorksPage::Payable => sold.filter(|one| one.payable).map(|one| one.at).collect(),
            WorksPage::All => shelf.all.iter().map(|(at, _)| *at).collect(),
        }
    }

    /// The coins over the world: the company's own, and then what is for sale in the
    /// order of the list.
    pub(super) fn coins(&self) -> Vec<(usize, WorldPoint, Coin)> {
        self.read_shelf();
        let shelf = self.dealing.trade.borrow();
        let own = shelf.own.iter();
        let own = own.map(|(works, at)| (*works, *at, Coin::Own));
        let sold = shelf.works.iter().map(|one| {
            let coin = if one.payable {
                Coin::Payable
            } else {
                Coin::Dear
            };
            (one.works, one.at, coin)
        });
        own.chain(sold).collect()
    }

    /// Goes to an industry of the list and opens its sheet. The view stands so that the
    /// industry is beside the sheet and not under it.
    pub fn show_industry(&mut self, works: usize) {
        let Some(at) = self.industry_place(works) else {
            return;
        };
        self.following = false;
        self.look_closely(at, ZoomLevel::Game);
        let across = f64::from(self.width) * BESIDE;
        let by = self.ground().map(|ground| ground.drag(-across, 0.0));
        if let Ok((dx_world, dz_world)) = by {
            self.input(InputEvent::Pan { dx_world, dz_world });
        }
        self.look_at_industry(Some(works));
    }

    /// The model of a kind of industry, by what it is called, for its painting.
    pub(crate) fn model_of_works(&self, label: &str) -> Option<String> {
        let rules = self.session.industry_rules()?;
        let all = self.session.industries().into_iter();
        let kind = all.into_iter().find(|one| one.label == label)?.kind;
        rules.get(&kind).map(|kind| kind.model.clone())
    }

    /// The types on the station pane's list.
    pub(super) fn industry_rows(&self) -> Vec<IndustryRow> {
        if self.core.tool() != Tool::Station {
            return Vec::new();
        }
        let paid = self.session.prices().is_some();
        let cash = self.session.player().cash;
        // The houses for stations come first, as in the original.
        let houses = self.session.houses_to_build().into_iter();
        houses
            .chain(self.session.industries_to_build())
            .map(|one| {
                let trade = self.session.recipe_of(&one.name);
                let cost = self.session.industry_cost(one) as f64;
                IndustryRow {
                    kind: one.name.clone(),
                    label: one.label.clone(),
                    model: one.model.clone(),
                    price: paid.then_some(cost),
                    payable: !paid || cost <= cash,
                    trade: self.does(&one.name, &trade),
                    takes: taken_in(&trade),
                    makes: trade.makes,
                }
            })
            .collect()
    }

    /// Why that list is empty, where it is.
    pub(super) fn no_industries(&self) -> Option<String> {
        let rules = self.session.industry_rules()?;
        if !self.session.houses_to_build().is_empty() {
            return None;
        }
        if rules.bars_building {
            let (reason, next) = words::industry(&IndustryRefusal::BuildingBarred);
            return Some(format!("{reason}. {next}"));
        }
        self.session
            .industries_to_build()
            .is_empty()
            .then(|| "There is no industry to build yet.".to_string())
    }

    /// What the pane says of an industry's money for a purchase or a sale: what
    /// is left of the cash.
    fn left(&self, by: f64) -> String {
        let cash = self.session.player().cash;
        format!("You have {}, and then {}.", money(cash), money(cash + by))
    }

    /// The question about the industry that was placed.
    pub(super) fn industry_question(&self) -> Option<IndustryCard> {
        let (kind, at) = (self.dealing.siting.as_deref()?, self.dealing.site?);
        let one = self.session.industry_rules()?.get(kind)?;
        let label = one.label.clone();
        let mut lines = match self.new_industry_at(at) {
            Ok(0) => vec!["It costs nothing in this game.".to_string()],
            Ok(price) => vec![
                format!("It costs {}.", money(price as f64)),
                self.left(-price as f64),
            ],
            Err(refusal) => {
                let (reason, next) = words::industry(&refusal);
                return Some(IndustryCard {
                    works: None,
                    title: format!("{reason}."),
                    lines: vec![next],
                    ..IndustryCard::default()
                });
            }
        };
        match self.is_house(kind) {
            true => {
                lines.push(self.house_serves(at));
                lines.extend(self.house_needs(kind));
            }
            false if !self.served(at) => {
                lines.push("No station of yours reaches this place yet.".to_string());
            }
            false => {}
        }
        Some(IndustryCard {
            works: None,
            title: format!("Build a {} here?", label.to_lowercase()),
            lines,
            deal: Some("Build".to_string()),
            ..IndustryCard::default()
        })
    }

    /// Whether a type is one of the houses for a station's passengers and mail.
    fn is_house(&self, kind: &str) -> bool {
        let rules = self.session.industry_rules();
        rules.is_some_and(|rules| rules.houses.iter().any(|one| one.name == kind))
    }

    /// What a type of industry makes, or what a house does for a station, in a sentence
    /// without its stop.
    pub(super) fn does(&self, kind: &str, made: &Trade) -> String {
        match kind {
            "Hotel" => "Lives by passengers, most where they change trains",
            "Restaurant" => "Lives by the passengers of a station",
            "Saloon" => "Lives by passengers, most where they set out",
            "PostOffice" => "Mail waits twice as long at a station near it",
            "Electric Plant" | "Nuclear Power Plant" => {
                return format!("{}, and sells the electricity", trade(made))
            }
            _ => return trade(made),
        }
        .to_string()
    }

    /// The stations a house at a place serves, whoever has them.
    fn house_serves(&self, at: WorldPoint) -> String {
        let at = at.map(|at| at / engine::freight::CELL_UNITS);
        let near = self.session.freight();
        let near = near.map_or(Vec::new(), |freight| freight.served_from(at));
        let names = near
            .into_iter()
            .filter_map(|id| self.session.any_station(id));
        let names: Vec<&str> = names.map(|one| one.label.as_str()).collect();
        match names.split_last() {
            None => "No station stands near enough: it is no use here.".to_string(),
            Some((one, [])) => format!("It serves {one}."),
            Some((one, more)) => format!("It serves {} and {one}.", more.join(", ")),
        }
    }

    /// How many passengers a house needs that takes money of them, and how many there were.
    /// Declared: reckoned from what a group leaves and how often one does, half of them coming
    /// and half going (`docs/evidence/hotels-v1.md`).
    fn house_needs(&self, kind: &str) -> Option<String> {
        let needs = match kind {
            "Hotel" | "Saloon" => 2,
            "Restaurant" => 3,
            _ => return None,
        };
        let year = self.session.date()?.year as i32 - 1;
        let takings = self.session.takings();
        let last = takings.iter().find(|one| one.year == year);
        let last = last.and_then(|one| one.lines.iter().find(|line| line.cargo == "Passengers"));
        let loads = last.map_or(0.0, |line| line.loads);
        Some(format!(
            "It needs some {needs} loads of passengers a year to pay its keep. Your trains \
             carried {loads:.1} in {year}."
        ))
    }

    /// Whether a station sells from the cell of a place.
    fn served(&self, at: WorldPoint) -> bool {
        let Some(freight) = self.session.freight() else {
            return false;
        };
        let [x, z] = at.map(|at| at / engine::freight::CELL_UNITS);
        let cell = freight.map().ground.cell_at(x, z);
        let stations = self.session.built_stations().iter();
        cell.is_some_and(|cell| {
            stations
                .map(|station| freight.stop_cells(station.id))
                .any(|cells| cells.contains(&cell))
        })
    }

    /// Where an industry stands, in words.
    fn near(&self, at: WorldPoint) -> String {
        let town = self.town_near(at);
        town.map_or(String::new(), |town| format!(" near {town}"))
    }

    pub(super) fn town_near(&self, at: WorldPoint) -> Option<&str> {
        let away = |town: &&engine::session::Place| distance(town.at, at);
        let towns = self.session.places().iter();
        let town = towns.min_by(|a, b| away(a).total_cmp(&away(b)))?;
        Some(&town.name)
    }

    /// The industry looked at, as the window's sheet shows it.
    pub(super) fn industry_card(&self) -> Option<IndustryCard> {
        if self.core.tool() != Tool::Select {
            return None;
        }
        let one = self.session.industry(self.dealing.chosen?)?;
        let title = format!("{}{}", one.label, self.near(one.at));
        let does = self.does(&one.kind, &one.trade);
        let mut lines = match self.is_house(&one.kind) {
            true => vec![format!("{does}."), self.house_serves(one.at)],
            false => vec![format!(
                "{does}, {:.0} loads a year at most.",
                one.trade.capacity
            )],
        };
        if one.upgraded {
            lines.push("It was enlarged to twice its size.".to_string());
        }
        lines.push(self.accounts(&one));
        let name = one.label.to_lowercase();
        let mut card = IndustryCard {
            works: Some(one.works),
            title,
            ..IndustryCard::default()
        };
        if let Some(paid) = one.owned {
            let worth = self.session.industry_worth(one.works);
            let worth = worth.map_or(String::new(), |worth| {
                format!(". It is worth {} now", money(worth as f64))
            });
            let price = self.session.check_sell_industry(one.works).unwrap_or(0) as f64;
            lines.push(match self.session.prices() {
                Some(_) => format!(
                    "It is yours. You paid {}{worth}. A sale brings {}.",
                    money(paid),
                    money(price)
                ),
                None => "It is yours.".to_string(),
            });
            match self.session.check_upgrade_industry(one.works) {
                Ok(price) => {
                    let cost = match price {
                        0 => "It costs nothing in this game.".to_string(),
                        price => {
                            let left = self.left(-price as f64);
                            format!("It costs {}. {left}", money(price as f64))
                        }
                    };
                    card.upgrade = vec![
                        format!("Upgrade the {name}?"),
                        cost,
                        "It then makes up to twice as much, if it gets what it needs, and costs \
                         more to keep."
                            .to_string(),
                    ];
                }
                Err(IndustryRefusal::TooExpensive { short, .. }) => {
                    let (cost, cash) = (money(short.cost as f64), money(short.cash as f64));
                    lines.push(format!("An upgrade costs {cost}, and you have {cash}."));
                }
                Err(_) => {}
            }
            card.deal = Some("Sell".to_string());
            card.question = vec![
                format!("Sell the {name}?"),
                match self.session.prices() {
                    Some(_) => format!(
                        "You get {}, half of what you paid. The other half is lost. {}",
                        money(price),
                        self.left(price)
                    ),
                    None => "You get nothing for it in this game.".to_string(),
                },
            ];
        } else {
            let price = one.price.map(|price| money(price as f64));
            lines.push(match (&price, self.session.prices()) {
                (None, _) => "Nobody can own it.".to_string(),
                (Some(price), Some(_)) => format!("It is for sale at {price}."),
                (Some(_), None) => "It is for sale, and free in this game.".to_string(),
            });
            match self.session.check_buy_industry(one.works) {
                Ok(price) => {
                    card.deal = Some("Buy".to_string());
                    card.question = vec![
                        format!("Buy the {name}?"),
                        if price == 0 {
                            "It costs nothing in this game.".to_string()
                        } else {
                            let left = self.left(-price as f64);
                            format!("It costs {}. {left}", money(price as f64))
                        },
                        "What it earns or loses from now on is yours.".to_string(),
                    ];
                }
                Err(IndustryRefusal::NotForSale { .. }) => {}
                Err(refusal) => {
                    let (reason, next) = words::industry(&refusal);
                    lines.push(format!("{reason}. {next}").trim_end().to_string());
                }
            }
        }
        card.lines = lines;
        Some(card)
    }

    /// The last years of an industry in a sentence.
    fn accounts(&self, one: &IndustryView) -> String {
        let year = self.session.date().map_or(0, |date| date.year as i32);
        let past = (1..4)
            .filter(|ago| year - ago >= one.books.built)
            .map(|ago| {
                format!(
                    "{} in {}",
                    result(one.books.profit(ago as usize)),
                    year - ago
                )
            });
        let past: Vec<String> = past.collect();
        if past.is_empty() {
            format!("New: it {} so far this year.", result(one.books.profit(0)))
        } else {
            format!("It {}.", past.join(", "))
        }
    }

    /// The note beside the pointer on an industry: its name, its trade, whose it
    /// is, what it earned last year and what it costs.
    pub(super) fn industry_note(&self) -> Vec<String> {
        let one = self.pointed_industry();
        let Some(one) = one.and_then(|works| self.session.industry(works)) else {
            return Vec::new();
        };
        let year = self.session.date().map_or(0, |date| date.year as i32);
        let known = year > one.books.built;
        let earned = if known {
            format!("Last year it {}", result(one.last_year()))
        } else {
            format!("This year it {}", result(one.books.profit(0)))
        };
        let price = one.price.filter(|_| self.session.prices().is_some());
        let whose = match (one.owned, price) {
            (Some(_), _) => "Yours".to_string(),
            (None, Some(price)) => format!("Nobody owns it; for sale at {}", money(price as f64)),
            (None, None) if one.price.is_some() => "Nobody owns it; free in this game".to_string(),
            (None, None) => "Nobody can own it".to_string(),
        };
        let does = self.does(&one.kind, &one.trade);
        vec![one.label.clone(), does, earned, whose]
    }

    /// What the station pane says while an industry is being placed.
    pub(super) fn siting_panel(&self) -> Option<Activity> {
        let kind = self.dealing.siting.as_deref()?;
        let one = self.session.industry_rules()?.get(kind)?;
        let does = self.does(kind, &self.session.recipe_of(kind));
        let mut lines = vec![one.label.clone(), does];
        if let Some(at) = self.pointer.filter(|_| self.is_house(kind)) {
            lines.push(self.house_serves(at));
        }
        let refusal = match self.pointer {
            Some(at) => self.new_industry_at(at).err(),
            None => {
                lines.push("Point at the map".to_string());
                None
            }
        };
        let (notice, next) = spoken(refusal.as_ref().map(words::industry));
        Some(Activity {
            lines,
            notice,
            next,
            cost: self
                .session
                .prices()
                .map(|_| money(self.session.industry_cost(one) as f64)),
            hint: None,
            note: Vec::new(),
        })
    }

    /// Draws the industry being placed under the pointer, and a line round the
    /// one looked at or pointed at.
    pub(super) fn draw_industry(&self, frame: &mut Frame) {
        let outline = |frame: &mut Frame, polygon: &[WorldPoint], colour| {
            let corners: Vec<(f64, f64)> =
                polygon.iter().filter_map(|at| self.screen(*at)).collect();
            overlay::outline(frame, &corners, colour);
        };
        if let Some(kind) = self.dealing.siting.as_deref() {
            let at = self.dealing.site.or(self.pointer);
            let half = self
                .session
                .industry_rules()
                .and_then(|rules| rules.get(kind));
            if let (Some(at), Some(one)) = (at, half) {
                let colour = match self.new_industry_at(at) {
                    Ok(_) => overlay::OK,
                    Err(_) => overlay::REFUSED,
                };
                let polygon = rectangle(at, self.siting_heading(), one.half);
                outline(frame, &polygon, colour);
            }
            return;
        }
        if self.core.tool() != Tool::Select {
            return;
        }
        let shown = [self.pointed_industry(), self.dealing.chosen];
        for spot in &self.dealing.spots {
            if shown.contains(&Some(spot.works)) {
                let polygon = rectangle(spot.at, spot.heading, spot.half);
                outline(frame, &polygon, overlay::JOIN);
            }
        }
    }
}
