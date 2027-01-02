//! What the window's lists, its route map and its live train pane show of
//! the session's railway (U4, U5, P4, P6): read from the session each poll,
//! with nothing of its own.

use client_core::{roster, WorldPoint};
use engine::carriage::{CargoChoice, Extras};
use engine::laying::{BridgeChoice, Tunnels};
use engine::money::Deal;
use engine::session::{Priority, StationSize};

/// A station the player can list, inspect and send a train to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StationView {
    pub id: usize,
    pub name: String,
    pub at: WorldPoint,
    /// The towns it serves, nearest first.
    pub serves: Vec<String>,
    /// Whether track reaches it.
    pub joined: bool,
    /// 0 small, 1 medium, 2 large.
    pub size: usize,
    /// The loads of goods that lie there, and of passengers and mail that can go somewhere by
    /// the company's track. Read while the list is open; `None` without freight.
    pub loads: Option<[f64; 2]>,
    /// Whose it is, where it is not the company's own.
    pub owner: Option<String>,
    /// The goods among them in words: `6 ammunition, 4 cheese`.
    pub goods: Option<String>,
    /// The cargoes that wait there, what there is most of first.
    pub waits: Vec<String>,
}

/// A car of a train, with something in it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CarView {
    pub cargo: String,
    /// How full it is, of 1, and what that will bring.
    pub loads: f64,
    pub worth: f64,
}

/// What a train's speed does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Going {
    Gathers,
    Holds,
    Loses,
}

/// What a train has along, each of 1. Only steam needs water.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stores {
    pub oil: f64,
    pub water: Option<f64>,
    pub sand: f64,
}

impl Stores {
    /// Under so much it looks for a tower or a shed (`docs/evidence/service-buildings-v1.md`).
    pub const LOW: f64 = 0.6;

    /// Each that it needs, by its name.
    pub fn each(&self) -> impl Iterator<Item = (&'static str, f64)> {
        let water = self.water.map(|water| ("Water", water));
        let all = [Some(("Oil", self.oil)), water, Some(("Sand", self.sand))];
        all.into_iter().flatten()
    }

    /// What there is least of.
    pub fn least(&self) -> f64 {
        self.each().map(|(_, part)| part).fold(1.0, f64::min)
    }
}

/// What a train came to, as the original's window about one has it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrainRecord {
    pub age: Option<i32>,
    pub stores: Option<Stores>,
    /// The names of the columns: this year, the last and all of which the accounts are kept.
    pub years: [String; 3],
    /// What it was paid, its upkeep, its fuel and its profit, in each of them; none in a game
    /// without costs, and none for a year in which it did not run.
    pub sums: Option<[[Option<f64>; 3]; 4]>,
    /// Its profit in all its years, where those are more than the accounts are kept of.
    pub ever: Option<f64>,
}

/// What a train's row draws, as the original's list has it (#693).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrainLook {
    /// The name the player gave it, or its record.
    pub name: Option<String>,
    /// Whether it set a record of speed.
    pub famous: bool,
    /// Who goes first, in a game where it can be told to.
    pub priority: Option<Priority>,
    /// Where it goes or stands, and what else is to be said of that.
    pub place: String,
    pub doing: Option<String>,
    /// How many stops it has, and the stop after this one.
    pub stops: usize,
    pub after: Option<String>,
    /// Its catalogue name, and the name people know.
    pub locomotive: String,
    pub title: String,
    pub age: Option<i32>,
    pub cars: Vec<CarView>,
    /// Miles an hour, now and at the most.
    pub speed: Option<[f64; 2]>,
    /// What its speed does; `None` while it stands.
    pub going: Option<Going>,
    /// What it has along, in a game where trains take that on.
    pub stores: Option<Stores>,
    /// How much of the way to its stop it has behind it, of 1.
    pub way: Option<f64>,
    pub year: i32,
}

/// A stop of the active service.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StopView {
    pub name: String,
    /// Whether the train stands at it, or it is the next one.
    pub current: bool,
}

/// A train of the company's, as the list shows it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrainView {
    pub id: usize,
    /// Its next stop, or what it is doing.
    pub state: String,
    pub load: String,
    pub earned: String,
    /// Whether the window is on it.
    pub shown: bool,
    /// What the list can be narrowed and sorted by.
    pub facts: roster::Train,
    pub look: TrainLook,
}

/// A company as the list shows it: the player's own, or another.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompanyRow {
    /// Its number; `None` for the player's.
    pub id: Option<u32>,
    pub name: String,
    pub about: String,
    /// What it has, and what a share is worth; `None` for one that is no more.
    pub counts: Option<CompanyCounts>,
}

/// What a company has: its trains, stations and miles of track, and the price of a share.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CompanyCounts {
    pub trains: usize,
    pub stations: usize,
    pub miles: usize,
    pub share: Option<i64>,
}

/// A larger size for a station, and what its button says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Larger {
    pub station: usize,
    pub size: StationSize,
    pub label: String,
}

/// A table of cargo over the world: a station's goods or a train's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CargoSheet {
    pub title: String,
    /// The cargo, how much of it there is, what a load is worth here, and what
    /// more there is to say of it.
    pub rows: Vec<[String; 4]>,
    /// What else there is to say.
    pub foot: String,
    /// The sizes that the station looked at can be made now.
    pub larger: Vec<Larger>,
    /// The station of the player's that it is about, which can be given a name.
    pub station: Option<usize>,
    /// What stands beside the goods of a train.
    pub record: Option<TrainRecord>,
}

/// A territory the company has no rights in, and can buy them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RightsView {
    pub id: i32,
    pub name: String,
    /// What they cost, in the window's words; `None` in a sandbox, which takes
    /// nothing for them.
    pub price: Option<String>,
    /// Whether the company can pay that now.
    pub payable: bool,
}

/// A type of industry the company can build now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IndustryRow {
    /// The type's name in an order, and as people see it.
    pub kind: String,
    pub label: String,
    /// The building's model, for its painting.
    pub model: String,
    /// What it costs; `None` in a sandbox.
    pub price: Option<f64>,
    pub payable: bool,
    /// What it makes and takes in.
    pub trade: String,
    pub takes: Vec<String>,
    /// The cargoes it makes.
    pub makes: Vec<String>,
}

/// A page of the list of industry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum WorksPage {
    /// For sale, and no dearer than the company can pay.
    Payable,
    #[default]
    ForSale,
    Own,
    All,
}

impl WorksPage {
    pub const ALL: [WorksPage; 4] = [
        WorksPage::Own,
        WorksPage::Payable,
        WorksPage::ForSale,
        WorksPage::All,
    ];
}

/// Who has an industry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Holder {
    #[default]
    Nobody,
    Player,
    /// Another company, by its number and its name.
    Other(u32, String),
}

/// An industry as the list shows it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorksRow {
    pub works: usize,
    /// What it is, where, and what it costs, in words.
    pub name: String,
    /// What it makes and what it earned.
    pub about: String,
    /// What it is, the town it is near, and the model that is drawn for it.
    pub label: String,
    pub town: String,
    pub model: String,
    /// The cargoes that it takes in, each once, and those it makes.
    pub takes: Vec<String>,
    pub makes: Vec<String>,
    /// What it earned in each full year that is known, the last one at the end.
    pub years: Vec<f64>,
    /// What it costs, or would cost; `None` in a sandbox and for what nobody can buy.
    pub price: Option<f64>,
    /// Whether the company can buy it now, and whether it lacks the rights for that.
    pub payable: bool,
    pub barred: bool,
    pub holder: Holder,
}

impl WorksRow {
    pub fn last_year(&self) -> Option<f64> {
        self.years.last().copied()
    }

    /// In how many years like the last one it brings its price; `None` where it never does.
    pub fn earns_back(&self) -> Option<f64> {
        let last = self.last_year().filter(|last| *last > 0.0)?;
        Some(self.price? / last)
    }
}

/// The company's own industries, as the list shows them: what they come to, and each, the
/// one that earned most last year first.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OwnWorks {
    /// How many there are, also while the list is not open.
    pub count: usize,
    /// What all of them are worth, and what they earned this year and last.
    pub worth: String,
    pub earned: String,
    pub rows: Vec<WorksRow>,
}

/// An industry looked at, or the question about a new one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IndustryCard {
    /// Its number; `None` for one that is to be built.
    pub works: Option<usize>,
    pub title: String,
    pub lines: Vec<String>,
    /// What the player can do: the word on the button. `None` for nothing.
    pub deal: Option<String>,
    /// What is asked before it is done.
    pub question: Vec<String>,
    /// What is asked before it is upgraded; empty where it cannot be, or not be paid.
    pub upgrade: Vec<String>,
}

/// The question before something is taken down, or why it stays.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TakeCard {
    pub title: String,
    pub lines: Vec<String>,
    /// Whether it can be done now.
    pub sure: bool,
    /// Whether it is about track, and the line it is of goes on.
    pub line: bool,
    /// Whether it stands at the left of the view, and not at the right: what it is about is
    /// on the other side.
    pub left: bool,
    /// Whether it is about a second track beside one that is there, and takes nothing down.
    pub second: bool,
    /// The same of a wire over it.
    pub wire: bool,
}

/// What the track pane's buttons chose, and which of them there are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayingView {
    pub double: bool,
    /// Whether track over water is a bridge in this game, and whether steel has come.
    pub bridges: bool,
    pub steel: bool,
    pub bridge: BridgeChoice,
    pub tunnels: Tunnels,
    /// How soon a dry valley is bridged.
    pub valleys: Tunnels,
    pub overpasses: bool,
    /// Whether electric track has come, and whether it is laid.
    pub wire: bool,
    pub electric: bool,
}

/// A locomotive on sale.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EngineView {
    /// The catalogue's name, which an order uses, and the one it is shown by.
    pub name: String,
    pub title: String,
    /// What it costs, in a game with costs, and whether the company can pay that
    /// now.
    pub price: Option<String>,
    pub payable: bool,
    /// What there is to know before it is bought: its price, its upkeep and its
    /// speed.
    pub facts: Vec<String>,
    /// How fast it pulls trains, in a game where locomotives differ in it: a row of words
    /// for each climb, first what the climb is and then miles an hour by the number of
    /// cars, below a row that names those.
    pub pulls: Vec<[String; 5]>,
    /// The next purchase is one of these.
    pub chosen: bool,
}

/// A stop of a train, or all of them, and what the train takes on there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoicePlace {
    /// `None` for all of its stops.
    pub station: Option<usize>,
    pub name: String,
    pub choice: CargoChoice,
    /// The cargoes that wait there now, read while the choice is open; `None` for a
    /// train that has no stops yet.
    pub waits: Option<Vec<String>>,
    /// That it takes the one cargo it names whatever it gains, and what that loses now,
    /// in a game by those rules of 1.06.
    pub loses: Option<String>,
    /// With how many cars that hold something it leaves there at the least.
    pub least: usize,
    /// And with how many at the most, 0 to 8 with those that carry nothing.
    pub most: usize,
    /// Which cars that carry nothing it leaves there with.
    pub extras: Extras,
}

/// What a train can be told to take on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChoiceView {
    pub train: usize,
    pub places: Vec<ChoicePlace>,
    /// The cargoes on the map now.
    pub cargo: Vec<String>,
    /// Whether it can be told with how many cars it leaves; `false` in a game where it leaves
    /// with what it has.
    pub counts: bool,
}

/// A line of the ledger: a year, or what one cargo brought in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LedgerRow {
    pub head: bool,
    pub name: String,
    pub loads: String,
    pub dollars: String,
}

/// A page of the ledger.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum LedgerPage {
    #[default]
    Overview,
    Accounts,
    Haulage,
    Balance,
    Shares,
    Companies,
    Trains,
    Stations,
    Industry,
    Cargo,
    Players,
}

impl LedgerPage {
    /// They stand in two rows: what is of a company, and the lists.
    pub const ALL: [LedgerPage; 11] = [
        LedgerPage::Overview,
        LedgerPage::Accounts,
        LedgerPage::Haulage,
        LedgerPage::Balance,
        LedgerPage::Shares,
        LedgerPage::Companies,
        LedgerPage::Trains,
        LedgerPage::Stations,
        LedgerPage::Industry,
        LedgerPage::Cargo,
        LedgerPage::Players,
    ];
    /// How many are in the first row.
    pub const IN_A_ROW: usize = 6;

    /// Whether a line stands over the rows: whose the page is, or what the investors say.
    pub fn has_a_title(self) -> bool {
        self == LedgerPage::Overview || self.is_of_a_company()
    }

    /// Whether its rows stand in an order of their own, which no heading changes.
    pub fn is_a_table(self) -> bool {
        matches!(self, LedgerPage::Overview | LedgerPage::Haulage)
    }

    /// Whether it is of one company, the player's or another: each further click on its name
    /// goes to the next.
    pub fn is_of_a_company(self) -> bool {
        matches!(self, LedgerPage::Balance | LedgerPage::Shares)
    }
}

/// A cell of a list in the ledger: what it says, and what it is sorted by. One without a value
/// is sorted by its words, and stands after those with one.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LedgerCell {
    pub words: String,
    pub value: Option<f64>,
}

/// A picture at the left of such a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LedgerPicture {
    /// The locomotive from its side, in place of the first cell's words.
    Engine(String),
    Cargo(String),
    /// The emblem of a company, by its number; `None` for the player's.
    Emblem(Option<u32>),
    /// The painting of a building, by its model.
    Building(String),
    /// The portrait of a player, by their character.
    Portrait(u8),
}

/// A row of such a list: a train or a station by its number.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LedgerLine {
    pub id: usize,
    pub picture: Option<LedgerPicture>,
    pub cells: Vec<LedgerCell>,
}

/// The list that is open in the ledger: its headings, in two lines each, and its rows as the
/// company has them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LedgerLists {
    pub heads: Vec<[String; 2]>,
    pub lines: Vec<LedgerLine>,
    /// What stands above it: whose it is.
    pub title: String,
    /// What stands in place of rows where there are none.
    pub none: String,
    /// Curves over its rows, from the first year on: each with the column it is of.
    pub curves: Vec<(usize, Vec<f64>)>,
}

/// A page of the company's money, or of the player's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BankPage {
    Company,
    Bonds,
    Shares,
    Dividend,
    /// The stock market, where the player deals with their own money.
    Exchange,
    /// What another company has, by its number.
    Other(u32),
    /// The same with another company looked at closely.
    Stock(u32),
    /// An offer to buy all of one, at so many dollars a share.
    Offer(u32, u32),
    /// What a year gives and takes with a country, by its place among the conditions.
    Country(u8),
}

/// What a button of such a page leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Page(BankPage),
    /// The question about a deal.
    Deal(Deal),
    /// The railway of another company, on the map.
    Find(u32),
    /// The window in which it is founded.
    Found,
    /// The place that a condition of the goal is about, on the map.
    Goal(usize),
}

/// A page: what there is and how much, what to say of it, and its buttons.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BankView {
    pub title: String,
    pub rows: Vec<[String; 2]>,
    pub words: Vec<String>,
    pub steps: Vec<(Step, String)>,
    /// The portrait of who runs the company that it is of.
    pub face: Option<u8>,
}

/// How the player's company is to be founded, as chosen so far in the window for it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    pub own: i64,
    pub outside: i64,
    pub name: String,
    pub emblem: u8,
    /// How many of the proposed names were passed over.
    pub names: u64,
}

/// What comes of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundingView {
    /// What shareholders think of the founder: the investors go by it.
    pub reputation: i32,
    /// What the two sliders offer.
    pub own: rt3_kit::companies::Range,
    pub outside: rt3_kit::companies::Range,
    /// What the company begins with, or why it cannot be founded so.
    pub words: String,
    pub stands: bool,
}

/// A company in the stock market.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarketRow {
    /// Its number; `None` for the player's.
    pub company: Option<u32>,
    pub name: String,
    pub price: i64,
    /// The player's shares of it: less than nothing where they sold what they did not have.
    pub held: i64,
    /// Whether the player can buy some, and sell some, just now.
    pub buys: bool,
    pub sells: bool,
}

/// What a share of a company stands for, as a figure and as a curve: the price, the book
/// value, what came in, what was left and what is paid.
pub const SHARE_FIGURES: [&str; 5] = ["Price", "Book value", "Revenue", "Profit", "Dividend"];

/// The stock market: the player's own money, every company, and one of them closely.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MarketView {
    pub cash: i64,
    /// What all of the player's shares are worth.
    pub stock: i64,
    /// What they can spend on shares.
    pub power: i64,
    /// What there is to say: that nobody may trade here, or that the broker wants money.
    pub words: String,
    /// That it is pressing.
    pub presses: bool,
    pub rows: Vec<MarketRow>,
    /// The one that is looked at closely.
    pub shown: Option<u32>,
    pub title: String,
    /// The year that is over, which the revenue and the profit are of; `None` while the first
    /// one runs.
    pub year: Option<i32>,
    /// As [`SHARE_FIGURES`], in dollars.
    pub figures: [f64; 5],
    /// Each year that is over, the first one first, with the same five.
    pub years: Vec<(i32, [f64; 5])>,
    /// How much of the running year is gone.
    pub gone: f64,
    /// Those who have most, and how many shares; then the public.
    pub holders: Vec<(String, i64)>,
    /// Their portraits in the same order, and the player's own.
    pub faces: Vec<u8>,
    pub face: u8,
    pub public: i64,
}

/// The question before a deal, or why there is none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DealCard {
    pub title: String,
    pub lines: Vec<String>,
    /// The word on the button that does it; `None` for a deal that cannot be made.
    pub word: Option<String>,
}

/// The railway as the window shows it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Railway {
    pub stations: Vec<StationView>,
    /// The lines of track, for the route map.
    pub track: Vec<Vec<WorldPoint>>,
    /// The lines of other companies.
    pub others: Vec<Vec<WorldPoint>>,
    /// The others' stations that the company's trains can stop at, for the route map.
    pub theirs: Vec<StationView>,
    /// Whether the company can own several trains, and those it has.
    pub several: bool,
    pub trains: Vec<TrainView>,
    /// The year of the game, for those bought in it.
    pub year: Option<i32>,
    /// The train the window is on, what it stands in the books for, in a game
    /// with costs, and what it is made of.
    pub owned: Option<usize>,
    pub worth: Option<String>,
    pub consist: String,
    /// What such a train costs, in a game with costs.
    pub price: Option<String>,
    /// The locomotives on sale, the newest first, while the train window buys.
    /// Empty in a game that sells one kind.
    pub engines: Vec<EngineView>,
    /// How many cars the next train gets, where the player chooses that.
    pub cars: Option<usize>,
    /// The draft of a new schedule: whether one is open, its stops in
    /// order, and what a dispatch would be refused for.
    pub drafting: bool,
    pub draft: Vec<usize>,
    pub blocked: Option<(String, String)>,
    /// What the chosen stops will cost for another company's track on the way, and whether a
    /// trip brings nothing for it.
    pub shared: Option<(String, bool)>,
    /// What is said of the train that gets another locomotive, while one is chosen for it, and
    /// why the one that is chosen cannot be had.
    pub replacing: Option<(String, Option<(String, String)>)>,
    /// Whether the map lets the player put another locomotive before a train.
    pub replaceable: bool,
    /// Every company with something on the map, the player's (`None`) first, by its name.
    pub holders: Vec<(Option<u32>, String)>,
    /// Whether it lets the player retire one.
    pub retirable: bool,
    /// What another train like this one is, and whether it can be bought.
    pub copy: Option<(Vec<String>, bool)>,
    /// The active service: its stops in order, and what the train is doing.
    pub route: Vec<StopView>,
    pub status: Option<String>,
    /// How fast it goes, and why no faster, in a game where locomotives differ in pull.
    pub pace: Option<String>,
    /// Whether the view follows the train.
    pub following: bool,
    /// What the last trip earned and what the railway costs to keep. Empty
    /// in a sandbox.
    pub earnings: Vec<String>,
    /// What the inspected station has and pays, and what the train carries, in
    /// a game with freight.
    pub goods: Option<CargoSheet>,
    pub aboard: Option<CargoSheet>,
    /// The way of the train looked at, from its first stop and back to it.
    pub way: Vec<WorldPoint>,
    /// Whether passengers, mail and troops travel in this game; what the train the
    /// window is on can be told to take on, and what it takes, where it was told; and
    /// what each year's cargo brought, while the ledger is open.
    pub express: bool,
    pub choice: Option<ChoiceView>,
    pub takes: Option<String>,
    pub ledger: Vec<LedgerRow>,
    /// The ledger's list of trains or of stations, while that page is open.
    pub lists: LedgerLists,
    /// The names of the cargoes the map trades, for the map of one.
    pub cargo_names: Vec<String>,
    /// Whether the company has bonds and shares in this game, and the player money; the
    /// page of it that is open, and the question about a deal.
    pub money: bool,
    /// The companies on the map, the player's first, while they are listed.
    pub companies: Vec<CompanyRow>,
    pub bank: Option<BankView>,
    /// The window for founding the company, while it is open; whether it can be; and the emblem
    /// the player's company has.
    pub founding: Option<FoundingView>,
    pub may_found: bool,
    pub emblem: Option<u8>,
    /// The stock market, while it is open.
    pub exchange: Option<MarketView>,
    pub deal: Option<DealCard>,
    /// The rights the company can buy, and the territory something was refused in
    /// for want of them, while the tool that wanted it is chosen.
    pub rights: Vec<RightsView>,
    pub wanted: Option<i32>,
    /// The company's cash.
    pub cash: String,
    /// How many of the goal's conditions are countries with a page of their own.
    pub countries: usize,
    /// The rules of a sandbox, which the player can change in the options.
    pub sandbox: Option<engine::session::Sandbox>,
    /// Whether the company can own industry in this game, and whether the station
    /// pane is placing one.
    pub industry: bool,
    pub siting: bool,
    /// Whether towers and sheds are built in this game, and which the pane is placing.
    pub services: bool,
    pub placing: Option<engine::services::Serves>,
    /// The size of station it places.
    pub station_size: StationSize,
    /// Whether it can buy industry, and what is for sale, while that is listed.
    pub market: bool,
    pub for_sale: Vec<WorksRow>,
    pub own_works: OwnWorks,
    /// All that stand, other companies' too.
    pub all_works: Vec<WorksRow>,
    /// The types it can build, or why there is none; the industry looked at; and
    /// the question about the place of a new one.
    pub industries: Vec<IndustryRow>,
    pub no_industries: Option<String>,
    pub works: Option<IndustryCard>,
    pub site: Option<IndustryCard>,
    /// Whether the track pane takes down instead of laying, and what is asked before it
    /// does.
    pub taking: bool,
    pub take: Option<TakeCard>,
    /// How it lays.
    pub laying: LayingView,
    /// Whether the Station tool looks for a place that fits.
    pub flexible: bool,
}

impl Railway {
    /// A station's name by its id.
    pub fn name(&self, id: usize) -> String {
        self.stations
            .iter()
            .chain(&self.theirs)
            .find(|station| station.id == id)
            .map_or_else(|| format!("Station {id}"), |station| station.name.clone())
    }

    /// Whose a station is that the company's trains may stop at and that is not its own.
    pub fn owner(&self, id: usize) -> Option<&str> {
        let one = self.theirs.iter().find(|station| station.id == id)?;
        Some(one.owner.as_deref().unwrap_or("another company"))
    }
}
