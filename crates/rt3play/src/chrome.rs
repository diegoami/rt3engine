//! The window's own controls around the world view (#310, #311, U1, V2):
//! a guide bar over the world, and under it the original's lower strip:
//! the radar at the left, the nine tool buttons with the file button and
//! the clock's lamps, the activity pane, and the help strip.
//!
//! One [`Chrome`] lays the controls out for a window of a given size, and
//! that one layout is both drawn and hit-tested. [`Chrome::route`] turns
//! each poll of the window into the poll the world's host sees, the
//! controls the poll clicked and the overview point it pointed at:
//!
//! - the world's poll carries the same keys and time, and the pointer in
//!   the world's own pixels (the viewport's origin is the frame's);
//! - a gesture that begins on a control is the control's: the world sees
//!   nothing of it, and it clicks only when it ends over the control it
//!   began on;
//! - a gesture that begins on the radar navigates: the view is moved to
//!   the point under the pointer, and a press on a town's mark focuses
//!   that town;
//! - a gesture that begins in the world stays the world's when it crosses
//!   a control: over the control there is no world, so a press in flight
//!   is a drag and its release is never a click, and the wheel is the
//!   control's, not a zoom;
//! - while the file menu is open the whole window is its own.
//!
//! The host treats a pointer outside its frame as over no world, in the
//! 2D view as in the 3D view.
//!
//! The strip's places, pictures and help are the original's where an
//! installation supplies them ([`crate::skin`]); without one the same
//! layout is drawn plainly.

mod bank;
mod bars;
mod cargo;
mod cargomap;
mod deciding;
mod founding;
mod ledger;
mod lists;
mod log;
mod market;
mod menu;
mod naming;
mod news;
mod novelty;
mod open;
mod paint;
mod paper;
mod places;
mod plan;
mod roster;
mod routes;
mod rows;
mod watch;

use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use client_core::roster::Field;
use client_core::scene::{TerrainLayer, CELL_UNITS};
use client_core::{Tool, WorldPoint};
use engine::laying::{BridgeChoice, Tunnels};
use engine::money::Deal;
use engine::services::Serves;
use engine::session::Overlook;
use raster2d::Rgb;
use rt3_kit::profile::Profile;

use crate::clock::{SessionClock, Speed};
use crate::host::SessionHost;
use crate::log::Topic;
use crate::novelty::{About, Novelty};
use crate::railway::{
    BankPage, CargoSheet, Draft, Larger, LedgerPage, Railway, RightsView, WorksPage,
};
use crate::skin::{Board, Face, Skin};
use crate::{PointerState, Poll, Projection};
pub use bars::{Bar, Roll};
use engine::session::StationSize;
pub use log::BookShown;
pub use menu::{MenuDo, MenuPage, MenuShown, Wish};
use naming::Naming;
pub use naming::{Named, Typed};
pub use news::{DeskShown, Sheet};
pub use places::{Closed, Only};
pub use plan::{PlanDo, PlanOption, PlanView, Who};
pub use watch::{Viewing, Watching};

/// The two that hand a game from one to the other.
const LET_THE_BOT: Control = Control::Menu(MenuDo::Show(MenuPage::Bot));
const TAKE_OVER: Control = Control::Watch(Viewing::TakeOver);

/// The guide bar's height as a share of the board's width: 28 pixels at
/// the baseline size.
const BAR_SHARE: f64 = 28.0 / 800.0;
/// What the hint in the bar has room for at the least, in pixels of the art, beside the bot's
/// button; the menu has that too.
const HINT: f64 = 330.0;
/// How wide a window is whose bar has room for the buttons of the menu and of the bot.
const WIDE_ENOUGH: u32 = 1_000;
/// Where the world's view ends, as a share of the board's height: under
/// the top edge of the activity pane, so that nothing shows between them.
const WORLD_END: f64 = 0.7;
/// How near a town's mark a press on the radar must be, in pixels, to
/// focus the town.
const TOWN_MARK_RADIUS: i64 = 5;
/// The briefing's closing words (declared).
const BRIEFING_NEXT: &str =
    "Click a town's name above the map to find it, then build a station beside it.";
/// How long a banner stays, in milliseconds (declared).
const BANNER_MS: u64 = 1_500;
/// How long the pointer rests on a picture before it is told what it is.
const REST_MS: u64 = 350;
/// How long one stays that tells of something new in the world (declared).
const NEWS_MS: u64 = 6_000;
/// The menu's and the sheets' sizes in pixels of the 1600-wide art.
const FILE_SIZE: (f64, f64) = (543.0, 728.0);
const SHEET_W: f64 = 794.0;
const SHEET_TOP: f64 = 208.0;
const SHEET_BOTTOM: f64 = 288.0;

/// A rectangle in window pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
}

impl Rect {
    pub fn right(&self) -> i64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i64 {
        self.y + self.h
    }

    /// Whether the pixel `(x, y)` is inside: the left and top edges are,
    /// the right and bottom edges are not.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x as f64
            && x < self.right() as f64
            && y >= self.y as f64
            && y < self.bottom() as f64
    }

    /// The middle of the rectangle, for a click that hits it.
    pub fn centre(&self) -> (f64, f64) {
        (
            self.x as f64 + self.w as f64 / 2.0,
            self.y as f64 + self.h as f64 / 2.0,
        )
    }

    fn of([x, y, w, h]: [i64; 4]) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn array(&self) -> [i64; 4] {
        [self.x, self.y, self.w, self.h]
    }
}

/// A move of the camera by a button (V3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Camera {
    /// Turns the map counterclockwise, or clockwise, by a step.
    MapLeft,
    MapRight,
    ZoomIn,
    ZoomOut,
    /// Lowers or raises the camera by a preset.
    Lower,
    Raise,
    /// Back to the town chosen last, at the play zoom and the usual turn.
    Reset,
}

/// A list of the original's middle row of buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum List {
    Stations,
    Trains,
    /// The industries for sale: a list of this client's own (declared: the original
    /// shows what can be bought at the building alone, as far as it is known here).
    Industry,
    /// The companies on the map, in a game where they have money.
    Companies,
    /// The cargoes, for the map of one.
    Cargoes,
}

/// A move of the train window's route map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MapMove {
    In,
    Out,
    North,
    South,
    East,
    West,
}

/// What the activity pane shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pane {
    Objective,
    Stations,
    /// The company's trains, in a game with several.
    Trains,
    /// The active service of the train the window is on.
    Service,
    Station,
    /// The industries that can be built, over the station pane.
    Industries,
    /// The industries that can be bought.
    Market,
    /// The companies on the map.
    Companies,
    /// The cargoes, for the map of one.
    CargoMap,
    Track,
    /// The train window is open over the world.
    Draft,
}

impl Pane {
    /// Whether it is a list, of rows that scroll and can stand taller.
    fn is_list(self) -> bool {
        matches!(
            self,
            Pane::Stations | Pane::Trains | Pane::Industries | Pane::Market | Pane::Companies
        )
    }
}

/// What is asked about a train.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OfTrain {
    Retire,
    Copy,
}

/// What a click on a control does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    /// Selects a tool (F1 to F4). Select closes the tool's pane.
    Tool(Tool),
    /// Runs or pauses the clock (P).
    Clock {
        paused: bool,
    },
    /// Runs the clock at another speed than normal.
    Speed(Speed),
    /// Shows the world in the 2D or the 3D view (V).
    View(Projection),
    /// Moves the camera (Q, E, R, F, + and -).
    Camera(Camera),
    /// Opens or closes the file menu.
    File,
    /// Closes the file menu.
    CloseFile,
    /// Saves and closes the window.
    Quit,
    /// Shows or hides the scenario briefing.
    Briefing,
    /// Opens the menu from the folder's sheet, for those who have no key for it.
    Settings,
    /// Asks from the same sheet whether to give up a game of the campaign.
    Resign,
    /// Dismisses the briefing.
    Start,
    /// Focuses the nth town of the objective: the view's centre, at the
    /// play zoom.
    Focus(usize),
    /// The town that the words over the map name.
    FindNext,
    /// Shows a place the nth condition of the goal is about, and the next one
    /// at the next click.
    FindGoal(usize),
    /// Turns the Station tool's heading by this many steps (T and G).
    TurnStation(i32),
    /// Finishes the Track tool's draft where it stands (Enter).
    Commit,
    /// Drops the Track tool's draft (Esc).
    Cancel,
    /// Removes the last build (Ctrl+Z).
    Undo,
    /// Lays the route between the objective towns' stations (L).
    Route,
    /// Saves the session now (S).
    Save,
    /// Opens the session again as it was last kept.
    Reopen,
    /// Dismisses the outcome's sheet.
    Continue,
    /// Buys a train like the player's (B).
    Buy,
    /// Picks the player's train for a new schedule: the Train tool's
    /// Pick button, shown while the tool holds no draft.
    PickTrain,
    /// Adds a station to the schedule being chosen (1 to 9).
    AddStop(usize),
    /// Adds the first station offered that is not in the schedule yet.
    AddNext,
    /// Removes the last stop chosen (Backspace).
    RemoveStop,
    /// Drops the stops chosen and keeps the train: a local draft, no order.
    ClearStops,
    /// Dispatches the picked train on its stops (D).
    Dispatch,
    /// Moves the view to the player's train.
    FocusTrain,
    /// Follows the player's train, or stops following it.
    Follow,
    /// Closes the train window; a bought train stays bought.
    LeaveTrain,
    /// Moves the train window's route map.
    Map(MapMove),
    /// Opens the stations' list or the trains'.
    List(List),
    /// Opens the pane of a train of the list, by its id, and goes back to the
    /// list.
    Train(usize),
    /// Gives a train of the list its next priority.
    Priority(usize),
    AllTrains,
    /// Shows the map of a cargo by its place among the names, or of all.
    MapCargo(Option<usize>),
    /// Another overview in place of the cargoes'; a second click on what somebody holds goes
    /// to the next company.
    Overlook(Overlook),
    /// Opens the page of what the trains' list can be narrowed and sorted by, or goes back to
    /// the trains; opens what there is to choose in a field of it; and chooses the nth.
    SortTrains(bool),
    SortBy(Field),
    SortValue(usize),
    /// Goes from the page back to the trains chosen, and lists every train again, by number.
    ShowTrains,
    EveryTrain,
    /// Asks whether to retire the train the pane is about, does it, or not.
    Retire,
    RetireNow,
    /// Chooses another locomotive for the train, and puts it there.
    Replace,
    ReplaceNow,
    /// Asks whether to buy another train like it, and buys it.
    Copy,
    CopyNow,
    KeepTrain,
    /// Of the window that tells of something new: goes to it, to the trains it could serve, or
    /// closes the window.
    NewLook,
    NewTrains,
    /// Gives a name to the train that set a record.
    NewName,
    LeaveNew,
    /// Goes to the next or the one before of what the pane is about.
    Beside(i32),
    /// Goes back to a view the player kept under a figure, or keeps the one now.
    LookAgain(usize),
    KeepView(usize),
    /// Asks for a name, gives it, or not.
    Name(Named),
    NameNow,
    LeaveName,
    /// Lists the rights the company can buy, or closes the list.
    Rights,
    /// Asks whether to buy the rights in a territory, by its id, does it, or not.
    AskRights(i32),
    BuyRights,
    LeaveRights,
    /// Goes to an industry of the list, by its number, and opens its sheet.
    Works(usize),
    /// Turns the list of industry to a page of it: the company's own, or what is for sale.
    OwnWorks(WorksPage),
    /// Sorts the open list by one of its headings, or turns that round.
    SortRows(usize),
    /// Looks at the train before the one looked at, or after it.
    TurnTrain(i32),
    /// Lists the industries that can be built: the station pane's last button.
    OtherBuildings,
    /// Places the nth of them, or stations again.
    PickIndustry(usize),
    /// The size of station that the Station tool places.
    Size(StationSize),
    /// Makes the station looked at larger.
    Enlarge(usize, StationSize),
    /// Places service towers or maintenance sheds beside the track.
    Serve(Serves),
    /// Asks whether to buy or sell the industry looked at, or does what is asked,
    /// or closes the question or the sheet.
    Deal,
    DealNow,
    LeaveDeal,
    /// Asks whether to upgrade the industry looked at, and does it.
    Upgrade,
    UpgradeNow,
    /// Opens the log of what happened, or closes it; shows or hides one kind of it; goes to
    /// where one was; and turns its pages.
    Log,
    /// Puts all panels away, so that the world alone shows, or brings them back.
    Panels,
    /// The menu that `Esc` opens, and what is in it.
    Menu(MenuDo),
    LogTopic(Topic),
    LogRow(usize),
    LogScroll(i32),
    /// Turns the track pane to taking down (the original's bulldozer), and back to
    /// laying.
    TakeDown,
    LayTrack,
    /// Whether a station looks for a place that fits, or stands exactly as it is pointed.
    Flexible(bool),
    /// Lays two tracks at once, and a second one beside a line of one.
    LayDouble,
    /// Chooses what bridges over water are built of.
    Bridge(BridgeChoice),
    /// Turns to the next setting of how soon track goes through a hill, and whether it goes
    /// over a line it crosses.
    Tunnels,
    Valleys,
    Overpasses,
    /// Turns electric track on and off; asks whether to hang a wire over all there is; and
    /// hangs the one that is asked about.
    Electric,
    WireAll,
    WireNow,
    /// Lays the second track that is asked about.
    SecondNow,
    /// Chooses the whole line of the track that is asked about; takes down what is asked
    /// about; or leaves it.
    TakeWhole,
    TakeNow,
    LeaveTake,
    /// Chooses the nth locomotive on sale for the next purchase, and shows more of
    /// them.
    Engine(usize),
    MoreEngines,
    /// Gives the next train a car more, or a car less.
    Cars(i32),
    /// Opens the choice of what the train takes on: the original's button in the train
    /// window, and one of this client's in the train's pane.
    Cargo,
    TakesOn,
    /// Shows the next place the choice is for, or the one before.
    TurnChoice(i32),
    /// Lets the train take anything, goods alone, passengers with mail and troops
    /// alone, or the nth cargo besides what is named.
    TakeAny,
    TakeGoods,
    TakeExpress,
    TakeNamed(usize),
    /// Lets each car be chosen by itself, and no longer; takes the nth of them out.
    CarByCar,
    DropCar(usize),
    /// Lets the train leave with so many cars that hold something at the least.
    LeaveWith(usize),
    /// So many cars at the most, at the stop the sheet is about.
    TakeAtMost(usize),
    /// A caboose or a dining car with it, or not.
    Caboose,
    DiningCar,
    /// Opens the ledger of what trains earned.
    Ledger,
    /// Closes the choice or the ledger, and scrolls it.
    LeaveCargo,
    CargoScroll(i32),
    /// Turns to a page of the ledger, sorts its list by a column, or goes to what a row is of.
    TurnLedger(LedgerPage),
    SortLedger(usize),
    LedgerRow(usize),
    /// Scrolls the table of cargo over the pane.
    TableScroll(i32),
    /// Shows what a company of the list has: another's by its number, or the player's own.
    Firm(Option<u32>),
    /// Goes to the railway of another company.
    FindCompany(u32),
    /// Opens the company's money or the player's, from the strip; turns to another page of
    /// it, closes it, and scrolls its buttons.
    Bank(BankPage),
    /// Opens the window of something new that the corner tells, by its place there.
    SeeNew(usize),
    /// What is done in the plan of the month.
    Plan(PlanDo),
    /// Who plays from now on.
    Who(Who),
    TurnTo(BankPage),
    CloseBank,
    BankScroll(i32),
    /// Buys or sells shares of a company, the player's for `None`, at once.
    Trade {
        company: Option<u32>,
        buys: bool,
    },
    /// The window in which the company is founded, and what is in it: its sums by the place on
    /// the slider, its emblem, another name, and the two ways out.
    Found,
    OwnMoney(u8),
    OutsideMoney(u8),
    Emblem(u8),
    OtherName,
    FoundNow,
    LeaveFounding,
    /// Shows or hides a curve of the stock market.
    ShareCurve(usize),
    /// Asks about a deal with bonds or shares, makes it, or closes the question.
    AskDeal(Deal),
    MakeDeal,
    LeaveAsking,
    /// Opens the list of the map's news, or one thing of it by its number, or how
    /// the game stands.
    News,
    NewsRow(usize),
    NewsStatus,
    /// Opens the page of how long things last.
    Lasting,
    /// Scrolls what is open of it, by lines or rows, and closes it.
    NewsScroll(i32),
    /// Sends the train that is looked at to one of its stops, by its place among them.
    HeadFor(usize),
    /// The newspaper before this one or after it.
    Issue(i32),
    CloseNews,
    /// Gives the nth answer to the map's question.
    Answer(usize),
    /// Goes to a station of the list, by its id.
    Station(usize),
    /// Makes the list tall, or normal again.
    Expand(bool),
    /// Scrolls the list by rows.
    Scroll(i32),
    /// An operation of the original this version does not have: it
    /// explains itself and does nothing.
    Closed(Closed),
    /// The one choice of a group: it is chosen already.
    Only(Only),
    /// A watcher's own: how the game is shown (#653).
    Watch(Viewing),
    /// Folds the objective's pane to one line while a game is watched, or opens it.
    Fold(bool),
}

impl Control {
    /// The action a click performs, the one its key performs where it has
    /// one: the tool is selected, the clock is put in the state asked
    /// for, the view is switched when it is not the one shown, the
    /// briefing is shown or hidden, a town is focused, and the tools'
    /// own actions go to the host.
    pub fn apply(
        self,
        host: &mut SessionHost,
        clock: &mut SessionClock,
        chrome: &mut Chrome,
        now_ms: u64,
    ) {
        let before = chrome.own_sheets();
        self.act(host, clock, chrome, now_ms);
        chrome.keep_the_newest(before);
    }

    fn act(
        self,
        host: &mut SessionHost,
        clock: &mut SessionClock,
        chrome: &mut Chrome,
        now_ms: u64,
    ) {
        // Leaving without the railway takes two clicks on Quit in a row.
        if self != Control::Quit {
            chrome.unsaved = false;
        }
        chrome.retiring = None;
        let naming = chrome.naming.take();
        let asked = chrome.asking.take();
        let listed = std::mem::take(&mut chrome.rights);
        let asks = std::mem::take(&mut chrome.dealing);
        chrome.upgrading = false;
        if !matches!(
            self,
            Control::Scroll(_) | Control::Expand(_) | Control::SortRows(_)
        ) {
            chrome.types = false;
        }
        if matches!(
            self,
            Control::Tool(_)
                | Control::List(_)
                | Control::Station(_)
                | Control::Train(_)
                | Control::AllTrains
                | Control::LeaveTrain
                | Control::Dispatch
        ) {
            chrome.open_cargo(None);
            chrome.open_bank(None);
        }
        match self {
            Control::Bank(page) | Control::TurnTo(page) => {
                chrome.open_cargo(None);
                chrome.open_bank(Some(page));
            }
            Control::SeeNew(nth) => chrome.see_new(nth),
            Control::Plan(what) => chrome.do_in_plan(what, now_ms),
            // Who plays together already sets how.
            Control::Who(Who::Together) if chrome.together => chrome.turn_deciding(),
            Control::Who(who) => chrome.who_wanted = Some(who),
            Control::CloseBank => chrome.open_bank(None),
            Control::Firm(company) => {
                let page = company.map_or(BankPage::Company, BankPage::Other);
                chrome.open_cargo(None);
                chrome.open_bank(Some(page));
            }
            Control::FindCompany(company) => {
                chrome.open_bank(None);
                host.find_company(company);
            }
            Control::BankScroll(by) => chrome.scroll_bank(by),
            Control::AskDeal(deal) => chrome.ask_deal(Some(deal)),
            Control::ShareCurve(nth) => chrome.turn_curve(nth),
            Control::Found => {
                chrome.open_founding(host.propose_founding());
                chrome.open_bank(None);
            }
            Control::OwnMoney(place) => chrome.slide_founding(true, place),
            Control::OutsideMoney(place) => chrome.slide_founding(false, place),
            Control::Emblem(nth) => {
                if let Some(draft) = &mut chrome.founding {
                    draft.emblem = nth;
                }
            }
            Control::OtherName => {
                if let Some(draft) = &mut chrome.founding {
                    draft.names += 1;
                    if let Some(name) = host.proposed_name(draft.names) {
                        draft.name = name;
                    }
                }
            }
            Control::FoundNow => {
                if let Some(draft) = chrome.founding.clone() {
                    if host.found_company(&draft).is_ok() {
                        chrome.founding = None;
                        chrome.announce(&format!("{} is founded", host.own_name()), now_ms);
                    }
                }
            }
            Control::LeaveFounding => chrome.leave_founding(),
            // The figures and the log say that it is done.
            Control::Trade { company, buys } => {
                let asks = host.trade(company, buys, chrome.times());
                chrome.ask_deal(asks);
            }
            Control::LeaveAsking => chrome.ask_deal(None),
            Control::MakeDeal => {
                if let Some(deal) = chrome.sure_deal() {
                    if host.make_deal(deal).is_ok() {
                        chrome.announce(crate::host::done(deal), now_ms);
                        chrome.await_answer(host.news(false).cards.len());
                    }
                }
                chrome.ask_deal(None);
            }
            Control::Cargo | Control::TakesOn => {
                if chrome.railway.choice.is_some() {
                    chrome.open_cargo(Some(Control::Cargo));
                } else {
                    chrome.announce("Buy the train first: then choose its cargo", now_ms);
                }
            }
            Control::Ledger => {
                chrome.open_bank(None);
                chrome.open_cargo(Some(Control::Ledger));
            }
            Control::LeaveCargo => chrome.open_cargo(None),
            Control::TurnChoice(by) => chrome.turn_choice(by),
            Control::CargoScroll(by) => chrome.scroll_cargo(by),
            Control::TurnLedger(page) => chrome.turn_ledger(page),
            Control::SortLedger(column) => chrome.sort_ledger(column),
            Control::LedgerRow(id) => {
                let page = chrome.ledger_shown();
                match page {
                    LedgerPage::Industry => {
                        host.show_industry(id);
                        return;
                    }
                    // Nothing to go to.
                    page if !matches!(page, LedgerPage::Trains | LedgerPage::Stations) => return,
                    _ => {}
                }
                // The book stays open beside what it goes to, as in the original.
                host.select_tool(Tool::Select);
                chrome.set_tool(Tool::Select);
                chrome.roster.close();
                (chrome.expanded, chrome.scrolled) = (false, 0);
                if chrome.ledger_shown() == LedgerPage::Trains {
                    host.leave_station();
                    chrome.list = Some(List::Trains);
                    chrome.one_train = host.choose_train(id);
                } else {
                    chrome.list = Some(List::Stations);
                    host.inspect_station(id);
                }
            }
            Control::TableScroll(by) => chrome.scroll_table(by),
            Control::TakeAny
            | Control::TakeGoods
            | Control::TakeExpress
            | Control::TakeNamed(_)
            | Control::CarByCar
            | Control::DropCar(_) => {
                if let Some((train, station, cargo)) = chrome.chosen_cargo(self) {
                    let _ = host.choose_cargo(train, station, cargo);
                }
            }
            Control::LeaveWith(cars) => {
                if let Some((train, station)) = chrome.chosen_place() {
                    let _ = host.wait_for_cars(train, station, cars);
                }
            }
            Control::TakeAtMost(cars) => {
                if let Some((train, station)) = chrome.chosen_place() {
                    let _ = host.take_cars(train, station, cars);
                }
            }
            Control::Caboose | Control::DiningCar => {
                if let Some((train, station, extras)) = chrome.chosen_extras(self) {
                    let _ = host.add_cars(train, station, extras);
                }
            }
            Control::OtherBuildings => {
                host.place_stations();
                chrome.types = true;
                (chrome.expanded, chrome.scrolled) = (false, 0);
            }
            Control::PickIndustry(index) => {
                if let Some(one) = chrome.railway.industries.get(index) {
                    host.site_industry(&one.kind);
                }
            }
            Control::Size(size) => host.place_stations_of(size),
            Control::Enlarge(station, size) => {
                if host.enlarge(station, size).is_ok() {
                    chrome.announce(&format!("It is a {} station now", size.name()), now_ms);
                }
            }
            Control::Serve(serves) => host.place(serves),
            Control::Deal => chrome.dealing = true,
            Control::DealNow => {
                let card = chrome.railway.site.clone();
                let card = card.or_else(|| chrome.railway.works.clone());
                let built = chrome.railway.site.is_some();
                let done = if built {
                    host.build_industry()
                } else {
                    host.deal_in_industry()
                };
                if let (Ok(()), Some(card)) = (done, card) {
                    let words = match (built, card.deal.as_deref()) {
                        (true, _) => "It is built, and yours",
                        (_, Some("Sell")) => "It is sold",
                        _ => "It is yours",
                    };
                    chrome.announce(words, now_ms);
                }
            }
            Control::Upgrade => (chrome.dealing, chrome.upgrading) = (true, true),
            Control::UpgradeNow => {
                if host.upgrade_industry().is_ok() {
                    chrome.announce("It is upgraded", now_ms);
                }
            }
            Control::Log => chrome.turn_log(),
            Control::Menu(what) => chrome.do_in_menu(what, host, clock, now_ms),
            Control::Panels => {
                chrome.put_away(!chrome.bare, now_ms);
                if chrome.bare {
                    chrome.announce_news("Tab brings the panels back", now_ms);
                } else {
                    chrome.banner = None;
                }
            }
            Control::LogTopic(topic) => chrome.turn_topic(topic),
            Control::LogScroll(by) => chrome.scroll_log(by),
            Control::LogRow(index) => match chrome.log_place(index) {
                Some((Some(at), _)) => {
                    host.stop_following();
                    host.show_place(at);
                }
                Some((None, Some(news))) => {
                    let card = host.first_card() + news;
                    chrome.read_news(Some(Sheet::Card(card)));
                }
                _ => {}
            },
            Control::LeaveDeal => {
                if chrome.railway.site.is_some() {
                    host.leave_site();
                } else if !asks {
                    host.look_at_industry(None);
                }
            }
            Control::TakeDown => host.start_taking_down(),
            Control::LayTrack => host.lay_double(false),
            Control::Flexible(flexible) => host.place_flexibly(flexible),
            Control::LayDouble => host.lay_double(true),
            Control::Bridge(kind) => host.choose_bridge(kind),
            Control::Tunnels => host.turn_tunnels(),
            Control::Valleys => host.turn_valleys(),
            Control::Overpasses => host.turn_overpasses(),
            Control::Electric => host.turn_electric(),
            Control::WireAll => host.choose_all_for_a_wire(),
            Control::WireNow => {
                if host.wire_it().is_ok() {
                    chrome.announce("The wire hangs", now_ms);
                }
            }
            Control::SecondNow => {
                if host.double_it().is_ok() {
                    chrome.announce("It has two tracks now", now_ms);
                }
            }
            Control::TakeWhole => host.choose_whole_line(),
            Control::LeaveTake => host.leave_chosen(),
            Control::TakeNow => {
                if host.take_it_down().is_ok() {
                    chrome.announce("It is taken down", now_ms);
                }
            }
            Control::Tool(tool) => {
                host.select_tool(tool);
                host.leave_station();
                chrome.set_tool(tool);
                chrome.list = None;
                // A train bought and not yet sent off is taken up again.
                if tool == Tool::Train {
                    host.pick_idle_train();
                }
            }
            Control::NewLook => match chrome.leave_new() {
                Some(About::Engine(name)) => {
                    Control::Tool(Tool::Train).apply(host, clock, chrome, now_ms);
                    host.choose_engine(&name);
                    chrome.engine_page = None;
                }
                Some(About::Industry { works, .. }) => host.show_industry(works),
                Some(About::Record(train)) => {
                    Control::Train(train).apply(host, clock, chrome, now_ms);
                }
                Some(About::Year(_)) => {
                    Control::Ledger.apply(host, clock, chrome, now_ms);
                    chrome.cargo.waits = true;
                }
                _ => {}
            },
            Control::Beside(by) => match chrome.next_one(by) {
                Some(control) => control.apply(host, clock, chrome, now_ms),
                None => chrome.announce("Look at a train, a station or a company first", now_ms),
            },
            Control::LookAgain(nth) => {
                if !host.look_again(nth) {
                    let words = format!("No view is kept under {nth}: Shift+{nth} keeps one");
                    chrome.announce(&words, now_ms);
                }
            }
            Control::KeepView(nth) => {
                host.keep_view(nth);
                chrome.announce(&format!("This view is kept: {nth} goes back to it"), now_ms);
            }
            Control::NewName => {
                if let Some(About::Record(train)) = chrome.leave_new() {
                    Control::Name(Named::Train(train)).apply(host, clock, chrome, now_ms);
                }
            }
            Control::NewTrains => {
                chrome.leave_new();
                Control::List(List::Trains).apply(host, clock, chrome, now_ms);
                chrome.oldest_trains();
            }
            Control::LeaveNew => {
                chrome.leave_new();
            }
            Control::LeaveTrain => {
                let replacing = chrome.railway.replacing.is_some();
                host.select_tool(Tool::Select);
                chrome.set_tool(Tool::Select);
                if replacing {
                    (chrome.list, chrome.one_train) = (Some(List::Trains), true);
                }
            }
            Control::List(list) => {
                host.select_tool(Tool::Select);
                host.leave_station();
                chrome.set_tool(Tool::Select);
                chrome.list = Some(list);
                chrome.one_train = false;
                chrome.roster.close();
                // One's own first, where there are any.
                chrome.works_page = match chrome.railway.own_works.count {
                    0 => WorksPage::ForSale,
                    _ => WorksPage::Own,
                };
                // It is where it was left.
                let kept = chrome.place_of(list);
                chrome.order = kept.order;
                let there = list != List::Industry || kept.page == chrome.works_page;
                chrome.scrolled = if there { kept.first } else { 0 };
                chrome.expanded = false;
            }
            Control::Station(id) => {
                host.inspect_station(id);
            }
            Control::Works(works) => host.show_industry(works),
            Control::OwnWorks(page) => {
                (chrome.works_page, chrome.scrolled) = (page, 0);
                chrome.keep_place();
            }
            Control::SortRows(column) => chrome.sort_rows(column),
            Control::Priority(id) => {
                // A refusal says itself why.
                let _ = host.next_priority(id);
            }
            Control::HeadFor(stop) => {
                if let Some(train) = chrome.railway.owned {
                    // A refusal says itself why.
                    let _ = host.send_to(train, stop);
                }
            }
            Control::Train(id) => {
                chrome.one_train = host.choose_train(id);
            }
            Control::TurnTrain(by) => {
                if let Some(id) = chrome.train_beside(by) {
                    chrome.one_train = host.choose_train(id);
                }
            }
            Control::MapCargo(index) => chrome.map_cargo(index),
            Control::Overlook(what) => {
                chrome.overlook = Some(what);
                if let Overlook::Holdings(of) = what {
                    let mut all = chrome.railway.holders.iter();
                    let name = all.find(|one| one.0 == of).map(|one| one.1.clone());
                    chrome.announce(&name.unwrap_or_default(), now_ms);
                }
            }
            Control::AllTrains => chrome.one_train = false,
            Control::SortTrains(open) => chrome.sort_trains(open),
            Control::ShowTrains => chrome.sort_trains(false),
            Control::SortBy(field) => chrome.sort_by(field),
            Control::SortValue(index) => chrome.sort_value(index),
            Control::EveryTrain => chrome.every_train(),
            Control::Retire => {
                chrome.retiring = host.player_train().map(|_| OfTrain::Retire);
            }
            Control::Copy => chrome.retiring = host.player_train().map(|_| OfTrain::Copy),
            Control::CopyNow => {
                let copied = host.player_train().map(|train| host.copy_train(train));
                if let Some(Ok(train)) = copied {
                    chrome.announce(&format!("Train {train} is bought"), now_ms);
                    host.choose_train(train);
                }
            }
            Control::Replace => {
                if host.choose_replacement() {
                    chrome.set_tool(Tool::Train);
                    (chrome.list, chrome.engine_page) = (None, None);
                }
            }
            Control::ReplaceNow => {
                if let Some(Ok(train)) = host.replace_locomotive() {
                    chrome.announce(&format!("Train {train} has a new locomotive"), now_ms);
                    host.select_tool(Tool::Select);
                    chrome.set_tool(Tool::Select);
                    host.choose_train(train);
                    (chrome.list, chrome.one_train) = (Some(List::Trains), true);
                }
            }
            Control::RetireNow => {
                if let Some(train) = host.player_train() {
                    if host.retire_train(train).is_ok() {
                        chrome.announce(&format!("Train {train} is retired"), now_ms);
                    }
                }
                chrome.one_train = false;
            }
            Control::Name(what) => {
                let text = host.given_name(what);
                let taken = match what {
                    Named::State => host.states(),
                    Named::Town => host.town_names(),
                    _ => Vec::new(),
                };
                chrome.naming = Some(Naming { what, text, taken });
            }
            Control::NameNow if naming.as_ref().is_some_and(|one| one.what == Named::Town) => {
                let found = naming.as_ref().and_then(Naming::found);
                match found.map(str::to_string) {
                    Some(town) => {
                        host.find_town(&town);
                        chrome.announce(&town, now_ms);
                    }
                    // It stays to be changed.
                    None => chrome.naming = naming,
                }
            }
            Control::NameNow => {
                // One that is refused stays to be changed; the refusal says itself why.
                let state = naming.as_ref().filter(|one| one.what == Named::State);
                let state = state.map(|one| one.text.trim().to_string());
                let refused = |one: &Naming| host.give_name(one.what, &one.text).err();
                let why = naming.as_ref().and_then(refused);
                chrome.naming = naming.filter(|_| why.is_some());
                match (state, why) {
                    (Some(title), None) => {
                        chrome.menu_done(clock, now_ms);
                        chrome.announce_news(&format!("Kept as \"{title}\""), now_ms);
                    }
                    (Some(_), Some(crate::ActionError::NotSaved(why))) => {
                        chrome.announce_news(&format!("Not kept: {why}"), now_ms);
                    }
                    _ => {}
                }
            }
            Control::LeaveName => {
                if naming.is_some_and(|one| one.what == Named::State) {
                    chrome.menu_done(clock, now_ms);
                }
            }
            Control::KeepTrain | Control::LeaveRights => {}
            Control::Rights => chrome.rights = !listed,
            Control::AskRights(territory) => chrome.asking = Some(territory),
            Control::BuyRights => {
                let name = asked
                    .and_then(|id| chrome.sale(id))
                    .map(|one| one.name.clone());
                if let (Some(territory), Some(name)) = (asked, name) {
                    if host.buy_rights(territory).is_ok() {
                        chrome.announce(&format!("You may build in {name}"), now_ms);
                    }
                }
            }
            Control::Engine(index) => {
                if let Some(engine) = chrome.railway.engines.get(index) {
                    host.choose_engine(&engine.name);
                }
            }
            Control::MoreEngines => chrome.turn_engines(),
            Control::Cars(by) => host.change_cars(by),
            Control::News => chrome.read_news(Some(Sheet::List)),
            Control::NewsRow(index) => chrome.read_news(Some(Sheet::Card(index))),
            Control::NewsStatus => chrome.read_news(Some(Sheet::Status)),
            Control::Lasting => chrome.read_news(Some(Sheet::Lasting)),
            Control::NewsScroll(by) => chrome.scroll_news(by),
            Control::Issue(by) => chrome.turn_issue(by),
            Control::CloseNews => chrome.close_news(),
            Control::Answer(answer) => {
                if host.answer(answer).is_ok() {
                    chrome.answered();
                }
            }
            Control::Expand(tall) => {
                chrome.expanded = tall;
            }
            Control::Scroll(rows) => chrome.scroll(rows),
            Control::Map(by) => chrome.move_map(by),
            Control::Follow => host.set_following(!host.following()),
            Control::Clock { paused: true } => clock.set_paused(true, now_ms),
            Control::Clock { paused: false } => clock.run(Speed::Normal, now_ms),
            Control::Speed(speed) => clock.run(speed, now_ms),
            Control::View(projection) => {
                if host.projection() != projection {
                    host.toggle_view();
                }
            }
            Control::Camera(camera) => {
                if camera == Camera::Reset {
                    chrome.selected = host.reset_view(chrome.selected);
                } else {
                    host.move_camera(camera);
                }
            }
            Control::File => {
                chrome.file = !chrome.file;
                chrome.close_briefing();
            }
            Control::CloseFile => chrome.file = false,
            Control::Quit => {
                // A railway that could not be kept keeps its window, which
                // says why; a second click leaves without it.
                let again = chrome.unsaved;
                chrome.unsaved = host.save().is_err();
                chrome.quit = again || !chrome.unsaved;
            }
            Control::Briefing => {
                chrome.file = false;
                chrome.toggle_briefing();
            }
            Control::Settings => {
                chrome.file = false;
                chrome.do_in_menu(MenuDo::Show(MenuPage::Main), host, clock, now_ms);
            }
            Control::Resign => {
                chrome.file = false;
                chrome.do_in_menu(MenuDo::Show(MenuPage::Resign), host, clock, now_ms);
            }
            Control::Start => chrome.close_briefing(),
            Control::Focus(index) => {
                if host.focus_town(index) {
                    chrome.select(index);
                }
            }
            Control::FindNext => {
                if let Some(town) = &chrome.next_town {
                    host.find_town(town);
                }
            }
            Control::FindGoal(index) => {
                chrome.open_bank(None);
                if let Some(words) = host.find_for_goal(index) {
                    chrome.announce(&words, now_ms);
                }
            }
            Control::TurnStation(steps) => host.turn_station(steps),
            Control::Commit => host.commit_draft(),
            Control::Cancel => host.cancel(),
            Control::Undo => {
                let _ = host.undo();
            }
            Control::Route => host.route_objective(),
            Control::Save => {
                let _ = host.save();
            }
            Control::Reopen => {
                // The session is another one: the map and the towns it
                // shows are read again, and no sheet is left open.
                if host.reopen().is_ok() {
                    chrome.show_map(host.terrain(), &host.objective_towns());
                    chrome.show_borders(host.borders());
                    chrome.forget_news();
                    chrome.close_briefing();
                    chrome.file = false;
                    clock.set_paused(true, now_ms);
                }
            }
            Control::Continue => chrome.close_result(),
            Control::Buy => {
                let _ = host.buy_like_player();
            }
            Control::PickTrain => {
                host.select_tool(Tool::Train);
                chrome.set_tool(Tool::Train);
                chrome.list = None;
                let _ = host.pick_player_train();
            }
            Control::AddStop(station) => host.add_stop(station),
            Control::AddNext => {
                let offers = chrome.offers.iter().map(|(station, _)| *station);
                let draft = &chrome.railway.draft;
                if let Some(next) = offers.clone().find(|id| !draft.contains(id)) {
                    host.add_stop(next);
                }
            }
            Control::RemoveStop => host.remove_last_stop(),
            Control::ClearStops => host.clear_stops(),
            Control::Dispatch => {
                let train = host.core().train().picked();
                let sent = matches!(host.dispatch(), Some(Ok(())));
                // With several the window is for the next purchase: what the
                // one just sent does is in its pane.
                if let Some(train) = train.filter(|_| sent && host.several_trains()) {
                    host.select_tool(Tool::Select);
                    chrome.set_tool(Tool::Select);
                    host.choose_train(train);
                    (chrome.list, chrome.one_train) = (Some(List::Trains), true);
                }
            }
            Control::FocusTrain => {
                let _ = host.focus_train();
            }
            Control::Fold(folds) => chrome.unfolded = !folds,
            // What a watcher does is the watching's.
            Control::Closed(_) | Control::Only(_) | Control::Watch(_) => {}
        }
    }

    /// Whether the control stands for something this version does not
    /// have.
    pub fn is_closed(self) -> bool {
        matches!(self, Control::Closed(_))
    }
}

/// What the selected tool's panel shows (#312).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Activity {
    /// The tool's lines of text, in order.
    pub lines: Vec<String>,
    /// What the tool would refuse where the pointer is, if anything.
    pub notice: Option<String>,
    /// What to do about it.
    pub next: Option<String>,
    /// What the build would cost, when the engine computes a cost.
    pub cost: Option<String>,
    /// What the track being drawn comes to, for the note beside the pointer.
    pub hint: Option<String>,
    /// What the pointer is on, for the same note.
    pub note: Vec<String>,
}

/// Where the session is kept and what the last save or reopen did, as the
/// file menu and the help strip show them (#314).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Files {
    /// Where the session is kept, in a few words: the pair's file names.
    pub kept_in: String,
    /// The installation profile it is played under.
    pub profile: Profile,
    /// The version of 1.06's own rules it is played by; `None` for those of 1.05.
    pub community: Option<u32>,
    /// What the last save or reopen did, in a few words: `Saved at tick
    /// 12`, `Not saved`.
    pub status: Option<String>,
    /// Whether the last save or reopen succeeded.
    pub ok: bool,
}

/// How far the player is with the objective (P2), from what is built.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Guide {
    /// Whether a station serves each of the objective's towns, in order.
    pub served: Vec<bool>,
    /// Whether track joins two stations that serve them.
    pub joined: bool,
    /// Whether the player has a train, and whether it has a route.
    pub train: bool,
    pub running: bool,
    /// What to do next.
    pub next: String,
    /// The town that this names last, by its name.
    pub town: Option<String>,
    /// What to do while one saves for that, at length and in short: the first the bar has room for
    /// is said behind it.
    pub meanwhile: Vec<String>,
}

/// A town of the scenario's objective, as the guide bar and the radar show
/// it.
#[derive(Debug, Clone, PartialEq)]
pub struct Town {
    pub name: String,
    pub at: WorldPoint,
}

/// A point of the radar a gesture that began on it is over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverviewPoint {
    /// The world point under the pointer.
    pub world: WorldPoint,
    /// The town whose mark the press began on, if any: a press focuses
    /// that town, and a drag that passes over a mark does not.
    pub town: Option<usize>,
}

/// What the controls show about the session and the window.
#[derive(Debug, Clone, PartialEq)]
pub struct ChromeState {
    /// The selected tool.
    pub tool: Tool,
    /// The view the world is shown in.
    pub projection: Projection,
    /// Whether the clock is paused.
    pub paused: bool,
    /// The date of the session, or its tick and month when it has none.
    pub date: Option<String>,
    /// The company's cash.
    pub cash: Option<String>,
    /// Whether building costs money.
    pub costs: bool,
    /// The speed the clock runs at when it is not paused.
    pub speed: Speed,
    /// The scenario's name.
    pub scenario: Option<String>,
    /// The scenario's objective in words: the two cities to connect.
    pub objective: Option<String>,
    /// The scenario's deadlines, a medal and its year each.
    pub medals: Vec<String>,
    /// Which of its medals this version cannot judge, in a sentence.
    pub unjudged: Option<String>,
    /// What the map keeps the company from building, in a sentence.
    pub bars: Option<String>,
    /// Whether the map is about land that trains sow, and nothing is hauled.
    pub sows: bool,
    /// The year in which the scenario is lost by its date, without a medal till then.
    pub lost: Option<i32>,
    /// The map's other ways to lose it, without a medal too, each as
    /// `as 1890 ends, without ...` (#754).
    pub losses: Vec<String>,
    /// The conditions of a scenario judged by its map's own rules, and whether
    /// each holds; empty for another.
    pub steps: Vec<(String, bool)>,
    /// How far the player is with it.
    pub guide: Guide,
    /// How the scenario stands.
    pub outcome: Option<String>,
    /// The outcome as a headline, once the scenario is decided: `Gold
    /// medal`, `The scenario is lost`. The window shows it over the world.
    pub outcome_title: Option<String>,
    /// Where the session is kept and what the last save or reopen did.
    pub files: Option<Files>,
    /// The message area's text.
    pub message: Option<String>,
    /// The territory under the pointer, on a map with more than one.
    pub territory: Option<String>,
    /// What the map of a cargo says of the place under the pointer: the cargo, and its
    /// numbers there.
    pub cargo_here: Option<(String, String)>,
    /// The outline of the ground the viewport shows, in world units.
    pub footprint: Vec<WorldPoint>,
    /// Every town of the map, every station and every train of the company's, for the
    /// radar, and the industries for sale while they are listed.
    pub places: Vec<WorldPoint>,
    pub stations: Vec<WorldPoint>,
    pub trains: Vec<WorldPoint>,
    /// And those of other companies.
    pub rivals: Vec<WorldPoint>,
    pub works: Vec<WorldPoint>,
    /// What stands of the company's and of others, for the radar too.
    pub holdings: Rc<Holdings>,
    /// Which way the Station tool's station faces on the screen: across
    /// and down, for the pane's dial.
    pub needle: Option<(f64, f64)>,
    /// What the selected tool's panel shows. The window hands it to the
    /// chrome, which lays the panel out for its text.
    pub activity: Activity,
}

/// Track, stations and industry on the radar: the company's own and other companies'. It is
/// read when something was built, and shared from one picture to the next.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Holdings {
    pub track: Vec<Vec<WorldPoint>>,
    pub works: Vec<WorldPoint>,
    pub others_track: Vec<Vec<WorldPoint>>,
    pub others_stations: Vec<WorldPoint>,
    pub others_works: Vec<WorldPoint>,
}

impl Default for ChromeState {
    fn default() -> ChromeState {
        ChromeState {
            tool: Tool::Select,
            projection: Projection::Planar,
            paused: false,
            date: None,
            cash: None,
            costs: false,
            speed: Speed::Normal,
            scenario: None,
            objective: None,
            medals: Vec::new(),
            lost: None,
            losses: Vec::new(),
            unjudged: None,
            bars: None,
            sows: false,
            steps: Vec::new(),
            guide: Guide::default(),
            outcome: None,
            outcome_title: None,
            files: None,
            message: None,
            territory: None,
            cargo_here: None,
            footprint: Vec::new(),
            places: Vec::new(),
            stations: Vec::new(),
            trains: Vec::new(),
            rivals: Vec::new(),
            works: Vec::new(),
            holdings: Rc::default(),
            needle: None,
            activity: Activity::default(),
        }
    }
}

/// What one poll of the window comes to for the world and for the
/// controls.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Routed {
    /// The poll the world's host sees.
    pub world: Poll,
    /// The controls the poll clicked, in order.
    pub clicks: Vec<Control>,
    /// The overview point a gesture that began on the radar is over.
    pub overview: Option<OverviewPoint>,
}

/// One control in the layout.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Placed {
    control: Control,
    rect: Rect,
    label: String,
}

/// A region of the window that takes the pointer for itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Region {
    Control(Control),
    /// The radar's map.
    Overview,
    /// The track of a scrollbar, with its plate.
    Bar(Roll),
    /// Anything else of the window's own: a sheet, the bar, the strip.
    Solid,
}

/// The radar: a small picture of the whole map, where it is drawn, and
/// the ground it stands for.
#[derive(Debug, Clone, PartialEq)]
struct Overview {
    rect: Rect,
    /// The map's extent in world units.
    world_w: f64,
    world_h: f64,
    /// One colour a pixel, row-major.
    pixels: Vec<Rgb>,
}

/// Everything the controls draw of their own state: the window draws again
/// when it changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    hover: Option<Control>,
    pressed: Option<Control>,
    pointer: Option<(f32, f32)>,
    towns: (Option<usize>, Option<usize>),
    sheets: [bool; 3],
    outcome: Option<String>,
    banner: Option<String>,
    tool: Tool,
    list: (Option<List>, bool, usize),
    sorted: (WorksPage, Option<lists::Order>),
    rolling: Option<Roll>,
    naming: Option<Naming>,
    train: (bool, Option<OfTrain>),
    roster: roster::Roster,
    /// The cargo the map of one is about, by its name; none for all.
    cargo_map: Option<String>,
    overlook: Option<Overlook>,
    rights: (bool, Option<i32>),
    industry: [bool; 3],
    offers: Vec<(usize, String)>,
    railway: Railway,
    map: routes::MapView,
    engines: Option<usize>,
    news: DeskShown,
    novelty: Option<Novelty>,
    cargo: cargo::CargoDesk,
    bank: bank::BankDesk,
    founding: Option<Draft>,
    plan: (Option<PlanView>, plan::PlanDesk, usize),
    many: bool,
    tip: bool,
    watching: (Option<Watching>, bool),
    bare: [bool; 2],
    menu: MenuShown,
    log: BookShown,
}

/// The window's controls, laid out for one window size.
#[derive(Debug, Clone)]
pub struct Chrome {
    width: u32,
    height: u32,
    board: Board,
    skin: Rc<Skin>,
    viewport: Rect,
    towns: Vec<Town>,
    /// Which conditions of the goal have places to show.
    findable: Vec<bool>,
    /// What the bot proposes to one who plays together with it.
    plan: Option<PlanView>,
    plan_desk: plan::PlanDesk,
    /// The page on what the bot asks about, and who decides.
    deciding: Option<deciding::DecidingPage>,
    /// The player plays on without the bot this month, which took long to think.
    without: bool,
    /// The last month that the bot beside the player has looked at.
    bot_looked: Option<u32>,
    /// The bot beside the player can be told how much it asks.
    asks_levels: bool,
    /// What the bot did by itself this month.
    plan_did: Vec<String>,
    plan_answer: Option<PlanDo>,
    /// The player plays together with the bot.
    together: bool,
    /// The bot can play along in this game.
    partner: bool,
    who_wanted: Option<Who>,
    overview: Option<Overview>,
    /// The borders of the map's territories.
    borders: Vec<[WorldPoint; 2]>,
    /// Whether the briefing is shown.
    briefing: bool,
    /// The scenario asks for something, with or without towns.
    asked: bool,
    /// Whether the file menu is shown.
    file: bool,
    /// Whether the player asked to close the window, and whether the last
    /// time they did the railway could not be kept.
    quit: bool,
    unsaved: bool,
    /// The town the player focused last, of the objective's towns.
    /// What to do next, and the town it names.
    next: String,
    next_town: Option<String>,
    selected: Option<usize>,
    /// The selected tool, which chooses the pane. The window keeps it in
    /// step with the host's tool.
    tool: Tool,
    /// The stations the Train tool offers as the next stop, with the
    /// labels their buttons show; the window keeps them in step with the
    /// host.
    offers: Vec<(usize, String)>,
    /// What the selected tool's pane shows; the window keeps it in step
    /// with the host.
    activity: Activity,
    /// Whether the outcome's sheet is shown over the world.
    result: bool,
    /// The outcome's headline as the window last reported it: the sheet
    /// opens when it changes to a decided one.
    outcome_title: Option<String>,
    /// The outcome in words, as the sheet gives it.
    outcome_words: Option<String>,
    previous: PointerState,
    /// Whether the gesture in flight began on the window's own chrome,
    /// and so is the chrome's and not the world's.
    captured: bool,
    /// The region a press began on, until it is released.
    pressed: Option<Region>,
    /// Whether the gesture on the radar began on a town's mark: it
    /// focused that town, and what follows moves nothing.
    on_town: bool,
    /// The control the pointer is over, when no gesture is in flight.
    hover: Option<Control>,
    /// Whether the pointer is over the radar.
    on_radar: bool,
    /// What just happened, shown over the world until the time given.
    banner: Option<(String, u64)>,
    /// The map's ground, for the train window's route map.
    terrain: Option<Rc<TerrainLayer>>,
    /// The railway as the lists show it, and the station inspected; the
    /// window keeps them in step with the host.
    railway: Railway,
    inspected: Option<usize>,
    /// The list open in the pane, whether it is tall, and the row it
    /// starts at.
    list: Option<List>,
    expanded: bool,
    scrolled: usize,
    /// Whether the pane is about one train of several, not the list of them,
    /// and whether it asks if that one is to be retired.
    one_train: bool,
    retiring: Option<OfTrain>,
    /// The box that asks for a name, while it is open.
    naming: Option<Naming>,
    /// The page of the list of industry, and how the open list is sorted, if not as it
    /// comes.
    works_page: WorksPage,
    order: Option<lists::Order>,
    /// Where each list was when it was last looked at, and the scrollbar's plate that the
    /// pointer holds, with how far under its top.
    kept: HashMap<List, bars::Kept>,
    rolling: Option<(Roll, f64)>,
    /// Which trains the list shows, and in which order.
    roster: roster::Roster,
    /// The cargo the map of one is about, by its name; none for all.
    cargo_map: Option<String>,
    overlook: Option<Overlook>,
    /// Whether the rights for sale are listed, and the territory whose rights
    /// the window asks about.
    rights: bool,
    asking: Option<i32>,
    /// Whether the industries to build are listed, and whether it is asked if the
    /// one looked at is to be bought or sold.
    types: bool,
    dealing: bool,
    /// Whether it is asked if it is to be upgraded.
    upgrading: bool,
    map: routes::MapView,
    /// Which page of the locomotives on sale shows; `None` for the chosen one's.
    engine_page: Option<usize>,
    /// The map's news.
    desk: news::Desk,
    book: log::Book,
    /// The choice of a train's cargo, and the ledger.
    cargo: cargo::CargoDesk,
    /// The company's money and the stock market.
    bank: bank::BankDesk,
    /// How the company is to be founded, while the window for it is open, and whether the
    /// briefing led there.
    founding: Option<Draft>,
    briefs: bool,
    /// Whether the shift key is held.
    many: bool,
    /// The picture the pointer rests on, since when, and whether for long enough to be told
    /// what it is.
    rested: Option<(Control, u64)>,
    tip: bool,
    /// The bar of a window that watches.
    /// What is new and was not told yet.
    novelties: VecDeque<Novelty>,
    /// What is new and is only told in the corner, since when: a click opens its window.
    told: VecDeque<(Novelty, u64)>,
    watching: Option<Watching>,
    /// Whether one who watches has the objective's pane open. Else the strip is one line of
    /// what is asked for, and the world has its room.
    unfolded: bool,
    /// Whether the panels are put away, until when the way back shows by itself, whether it
    /// shows now, and whether the log was open.
    bare: bool,
    bare_told: u64,
    way_back: bool,
    log_was_open: bool,
    menu: menu::Menu,
    /// Whether something is being drawn that `Esc` gives up.
    drafts: bool,
}

/// How high the row of the bridges over valleys is, in the art's units, with the space under it.
const VALLEYS_ROW: f64 = 46.0;

/// The original's four settings, in its words.
fn often(setting: Tunnels) -> &'static str {
    match setting {
        Tunnels::Never => "Never",
        Tunnels::Rare => "Rare",
        Tunnels::Average => "Average",
        Tunnels::Common => "Common",
    }
}

impl Chrome {
    /// The smallest window the controls fit in: the smallest screen the
    /// original has lettering for.
    pub const MIN_WIDTH: u32 = 640;
    pub const MIN_HEIGHT: u32 = 480;

    /// The size a window's picture has: at least [`Chrome::MIN_WIDTH`] by
    /// [`Chrome::MIN_HEIGHT`], and no side longer than can be drawn.
    pub fn fitting(width: u32, height: u32) -> (u32, u32) {
        let most = client_core::scenario::MAX_FRAME_SIDE;
        (
            width.clamp(Chrome::MIN_WIDTH, most),
            height.clamp(Chrome::MIN_HEIGHT, most),
        )
    }

    /// Lays the controls out for a window of another size. All that is open stays open.
    pub fn resize(&mut self, width: u32, height: u32) {
        if (width, height) == self.size() {
            return;
        }
        (self.width, self.height) = (width, height);
        self.lay_again();
    }

    /// How large everything is, in percent: what is set, or the nearest that has room.
    pub fn panel_size(&self) -> u32 {
        Board::nearest(self.width, self.height, self.options().size)
    }

    /// Lays all out again, for another window or another size of the panels.
    pub(super) fn lay_again(&mut self) {
        self.board = Board::sized(self.width, self.height, self.panel_size());
        self.viewport.w = i64::from(self.width);
        self.lay_out();
        self.skin.forget_sizes();
        let terrain = self.terrain.clone();
        self.overview = terrain.and_then(|terrain| self.picture(&terrain));
        let borders = std::mem::take(&mut self.borders);
        self.show_borders(&borders);
    }

    /// Whether the pane is folded to one line of the objective.
    pub fn folds(&self) -> bool {
        self.watching.is_some() && !self.unfolded && self.showing() == Pane::Objective
    }

    /// Whether the panels are put away and the world alone shows.
    pub fn bare(&self) -> bool {
        self.bare
    }

    /// Puts the panels away, or brings them back as they were.
    pub fn put_away(&mut self, away: bool, now_ms: u64) {
        if self.bare == away {
            return;
        }
        self.bare = away;
        self.bare_told = now_ms.saturating_add(NEWS_MS);
        if away {
            self.log_was_open = self.log_open();
        }
        self.open_log(!away && (self.log_was_open || self.log_open()));
        self.lay_out();
        self.tick(now_ms);
    }

    /// Nobody can bring them back in a film, so nothing says how.
    pub(crate) fn nobody_is_there(&mut self) {
        (self.bare_told, self.way_back) = (0, false);
    }

    /// The button that brings them back: at first, and while the pointer is at the top.
    fn way_back(&self) -> Option<Placed> {
        (self.bare && self.way_back).then(|| self.back_button())
    }

    /// How much of the world's upper right corner that button has while the panels are away.
    pub fn corner_room(&self) -> i64 {
        match self.bare {
            true => self.viewport.right() - self.back_button().rect.x,
            false => 0,
        }
    }

    fn back_button(&self) -> Placed {
        let label = "Show the panels".to_string();
        let pad = self.art(12.0);
        let h = self.art(40.0);
        let w = self.brass_width(&label, h);
        Placed {
            control: Control::Panels,
            rect: Rect {
                x: self.viewport.right() - pad - w,
                y: self.art(6.0),
                w,
                h,
            },
            label,
        }
    }

    /// Gives the world the room that the lower strip leaves it, or all of the window.
    pub(crate) fn lay_out(&mut self) {
        self.viewport.y = (BAR_SHARE * self.board.w).round() as i64;
        if self.bare {
            self.viewport.y = 0;
            self.viewport.h = i64::from(self.height);
            return;
        }
        let board = &self.board;
        let end = match self.folds() {
            true => self.of_place(&places::HELP).y - self.art(6.0),
            false => (board.y + WORLD_END * board.h).round() as i64,
        };
        self.viewport.h = (end - self.viewport.y).max(1);
    }

    /// How much wider the window is than its 4:3 board. The lower strip fills it: the pane
    /// and the help grow.
    fn beyond(&self) -> i64 {
        i64::from(self.width) - self.board.w.round() as i64
    }

    /// The controls of a window of `width` × `height` pixels, drawn
    /// plainly. The world's view is the viewport: the window between the
    /// guide bar and the lower strip. [`Chrome::show_map`] adds what
    /// depends on the session: the briefing, the objective's towns and the
    /// radar's map.
    pub fn new(width: u32, height: u32) -> Chrome {
        let board = Board::of(width, height);
        let bar = (BAR_SHARE * board.w).round() as i64;
        let end = (board.y + WORLD_END * board.h).round() as i64;
        Chrome {
            width,
            height,
            board,
            skin: Rc::new(Skin::plain()),
            viewport: Rect {
                x: 0,
                y: bar,
                w: i64::from(width),
                h: (end - bar).max(1),
            },
            towns: Vec::new(),
            findable: Vec::new(),
            plan: None,
            plan_desk: Default::default(),
            deciding: None,
            without: false,
            bot_looked: None,
            asks_levels: false,
            plan_did: Vec::new(),
            plan_answer: None,
            together: false,
            partner: false,
            who_wanted: None,
            overview: None,
            borders: Vec::new(),
            briefing: false,
            asked: false,
            file: false,
            quit: false,
            unsaved: false,
            selected: None,
            next: String::new(),
            next_town: None,
            tool: Tool::Select,
            offers: Vec::new(),
            activity: Activity::default(),
            result: false,
            outcome_title: None,
            outcome_words: None,
            previous: PointerState::default(),
            captured: false,
            pressed: None,
            on_town: false,
            hover: None,
            on_radar: false,
            banner: None,
            terrain: None,
            railway: Railway::default(),
            inspected: None,
            list: None,
            expanded: false,
            scrolled: 0,
            one_train: false,
            works_page: WorksPage::default(),
            order: None,
            kept: HashMap::new(),
            rolling: None,
            retiring: None,
            naming: None,
            roster: roster::Roster::default(),
            cargo_map: None,
            overlook: None,
            rights: false,
            asking: None,
            types: false,
            dealing: false,
            upgrading: false,
            map: routes::MapView::default(),
            engine_page: None,
            desk: news::Desk::default(),
            book: log::Book::default(),
            cargo: cargo::CargoDesk::default(),
            bank: bank::BankDesk::default(),
            founding: None,
            briefs: false,
            many: false,
            rested: None,
            tip: false,
            novelties: VecDeque::new(),
            told: VecDeque::new(),
            watching: None,
            unfolded: false,
            bare: false,
            bare_told: 0,
            way_back: false,
            log_was_open: false,
            menu: menu::Menu::default(),
            drafts: false,
        }
    }

    /// Draws the controls with an installation's art, at its places.
    pub fn with_skin(mut self, skin: Rc<Skin>) -> Chrome {
        self.skin = skin;
        self
    }

    /// The art the controls are drawn with.
    pub fn skin(&self) -> &Rc<Skin> {
        &self.skin
    }

    /// Shows the session's map and the objective's towns: the radar's map
    /// of the whole terrain, a button for each town, and the briefing.
    /// Without towns there is no briefing to show.
    pub fn show_map(&mut self, terrain: Option<&TerrainLayer>, towns: &[Town]) {
        self.towns = towns.to_vec();
        self.selected = None;
        if towns.is_empty() && !self.asked {
            self.briefing = false;
        }
        self.overview = terrain.and_then(|terrain| self.picture(terrain));
        self.terrain = terrain.cloned().map(Rc::new);
        self.map = routes::MapView::default();
        self.list = None;
    }

    /// Draws the borders of the map's territories on the radar, after
    /// [`Chrome::show_map`].
    pub fn show_borders(&mut self, borders: &[[WorldPoint; 2]]) {
        self.borders = borders.to_vec();
        let Some(mut overview) = self.overview.take() else {
            return;
        };
        let r = overview.rect;
        for line in borders {
            let [from, to] = line.map(|[x, z]| {
                [
                    x / overview.world_w * r.w as f64,
                    (1.0 - z / overview.world_h) * r.h as f64,
                ]
            });
            let far = [0, 1].map(|axis| to[axis] - from[axis]);
            let steps = far[0].abs().max(far[1].abs()).ceil().max(1.0);
            for step in 0..=steps as usize {
                let [px, py] =
                    [0, 1].map(|axis| (from[axis] + far[axis] * step as f64 / steps) as i64);
                if (0..r.w).contains(&px) && (0..r.h).contains(&py) {
                    overview.pixels[(py * r.w + px) as usize] = MAP_BORDER;
                }
            }
        }
        self.overview = Some(overview);
    }

    /// Tells the chrome whether the scenario asks for something. One can ask
    /// for goods or money and name no town.
    pub fn set_asked(&mut self, asked: bool) {
        self.asked = asked;
    }

    /// The two towns the scenario asks to join next, when they are others.
    pub fn set_towns(&mut self, towns: Vec<Town>) {
        if self.towns != towns {
            self.towns = towns;
            self.selected = None;
        }
    }

    /// The radar's picture: the whole terrain, north up, as large as the
    /// glass holds it in the map's own proportions.
    fn picture(&self, terrain: &TerrainLayer) -> Option<Overview> {
        let (rows, cols) = (terrain.rows as i64, terrain.cols as i64);
        if rows < 2 || cols < 2 {
            return None;
        }
        let glass = self.of_place(&places::RADAR);
        let (across, down) = ((cols - 1) as f64, (rows - 1) as f64);
        let scale = (glass.w as f64 / across).min(glass.h as f64 / down);
        let w = ((across * scale).round() as i64).clamp(1, glass.w);
        let h = ((down * scale).round() as i64).clamp(1, glass.h);
        Some(Overview {
            rect: Rect {
                x: glass.x + (glass.w - w) / 2,
                y: glass.y + (glass.h - h) / 2,
                w,
                h,
            },
            world_w: across * CELL_UNITS as f64,
            world_h: down * CELL_UNITS as f64,
            pixels: thumbnail(terrain, w, h),
        })
    }

    /// The window pixels of a place of the original's layouts: the
    /// installation's own rectangle, else the declared one.
    fn of_place(&self, place: &places::Place) -> Rect {
        let rect = self.skin.rect(place.window, place.id).unwrap_or(place.rect);
        let mut rect = Rect::of(self.board.place(rect));
        if places::GROW.contains(&(place.window, place.id)) {
            rect.w += self.beyond();
        } else if places::AT_THE_END.contains(&(place.window, place.id)) {
            rect.x += self.beyond();
        }
        // The original has no bar over the world: a list at its full height, with the tab of
        // its button, stands below ours.
        let button = ("StationList", 25005);
        let [_, y, _, _] = self.skin.rect(button.0, button.1).unwrap_or(places::REDUCE);
        let top = Rect::of(self.board.place([0.0, y, 0.0, 0.0])).y - self.art(6.0);
        let under = (self.viewport.y - top).max(0);
        match (place.window, place.id) {
            ("StationList", 25005) => rect.y += under,
            ("StationList", 25001) => {
                rect.y += under;
                rect.h -= under;
            }
            _ => {}
        }
        rect
    }

    /// The window's size in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Where the world is drawn, and the size of the frame its host draws.
    pub fn viewport(&self) -> Rect {
        self.viewport
    }

    /// How many of the window's pixels one of the art is.
    fn art_scale(&self) -> f64 {
        self.board.scale()
    }

    /// Art pixels as window pixels.
    fn art(&self, pixels: f64) -> i64 {
        (pixels * self.board.scale()).round() as i64
    }

    /// A control of the original at its place, from the corner of the
    /// window it belongs to.
    fn bound(&self, control: Control, corner: (i64, i64)) -> Option<Placed> {
        let place = places::original(control)?;
        let mut rect = self.of_place(&place);
        // The original draws a picture at its own size from the layout's
        // corner: the track pane's Undo is smaller than its rectangle.
        if let Some((w, h)) = self
            .skin
            .images(place.window, place.id)
            .and_then(|(bag, images)| self.skin.size(&self.board, bag, images.rest))
        {
            (rect.w, rect.h) = (w, h);
        }
        rect.x += corner.0;
        rect.y += corner.1;
        Some(Placed {
            control,
            rect,
            label: places::label(control).to_string(),
        })
    }

    /// The controls of the guide bar: the objective's towns at the left,
    /// the camera's buttons at the right.
    fn bar(&self) -> Vec<Placed> {
        let v = self.viewport;
        let (pad, gap) = (self.art(12.0), self.art(6.0));
        let y = self.art(6.0);
        let h = v.y - 2 * y;
        let mut placed = Vec::new();
        let mut x = pad;
        // One who watches has buttons of their own there, and finds the towns by the goal.
        let towns = self.towns.iter().filter(|_| self.watching.is_none());
        for (index, town) in towns.enumerate() {
            // The mark of a served town stands before the name.
            let w = self.brass_width(&town.name, h) + h * 3 / 4;
            placed.push(Placed {
                control: Control::Focus(index),
                rect: Rect { x, y, w, h },
                label: town.name.clone(),
            });
            x += w + gap;
        }
        let hint_from = x;
        let mut x = v.right() - pad;
        // Who plays now can hand the game to the other.
        let whose = match self.watching {
            Some(_) => TAKE_OVER,
            None => LET_THE_BOT,
        };
        let partner = self.partner || self.plan.is_some();
        let mut three = partner && self.watching.is_none() && self.width >= WIDE_ENOUGH;
        for control in [
            Control::View(Projection::ThreeD),
            Control::View(Projection::Planar),
            Control::Camera(Camera::Reset),
            Control::Camera(Camera::Raise),
            Control::Camera(Camera::Lower),
            Control::Camera(Camera::ZoomIn),
            Control::Camera(Camera::ZoomOut),
            Control::Camera(Camera::MapRight),
            Control::Camera(Camera::MapLeft),
            Control::Log,
            Control::Panels,
            Control::Menu(MenuDo::Show(MenuPage::Main)),
            whose,
            Control::Watch(Viewing::Together),
            Control::Who(Who::Together),
            Control::Who(Who::Player),
        ] {
            // Beside the button for the bot alone stand two more, where it can play along.
            if matches!(control, Control::Who(_)) && !three {
                continue;
            }
            // What to do next has to have its room; `Esc` opens the menu all the same, which has
            // the bot's too.
            if matches!(control, Control::Menu(_)) && self.width < WIDE_ENOUGH {
                continue;
            }
            // Who watches can go on with the bot beside them.
            let beside = control == Control::Watch(Viewing::Together);
            let own = self.watching.as_ref().is_some_and(|one| !one.film);
            if beside && !(own && self.partner && self.width >= WIDE_ENOUGH) {
                continue;
            }
            // A film has no buttons of its own.
            if control == whose && self.watching.as_ref().is_some_and(|one| one.film) {
                continue;
            }
            let label = places::label(control);
            let wide = |label| self.brass_width(label, h);
            let w = match control {
                // The two are as wide as each other, and stand in one place.
                control if control == whose && three => wide(places::label(control)),
                control if control == whose => {
                    wide(places::label(LET_THE_BOT)).max(wide(places::label(TAKE_OVER)))
                }
                Control::Camera(Camera::Reset)
                | Control::View(_)
                | Control::Log
                | Control::Panels
                | Control::Who(_)
                | Control::Watch(Viewing::Together)
                | Control::Menu(_) => wide(label),
                _ => h,
            };
            // What to do next leads a player: its words come before that button.
            let tight = x - w - hint_from < self.art(HINT);
            if tight && control == LET_THE_BOT {
                three = false;
                continue;
            }
            if control == Control::Who(Who::Together) {
                let both = w + gap + wide(places::label(Control::Who(Who::Player)));
                if x - both - hint_from < self.art(HINT) {
                    three = false;
                    continue;
                }
            }
            x -= w;
            placed.push(Placed {
                control,
                rect: Rect { x, y, w, h },
                label: label.to_string(),
            });
            x -= gap;
        }
        placed
    }

    /// The room between the towns and the camera's buttons, from side to side.
    fn room_for_next(&self) -> [i64; 2] {
        let bar = self.bar();
        let town = |placed: &&Placed| matches!(placed.control, Control::Focus(_));
        let own = bar.iter().filter(town);
        let watching = self.watch_buttons();
        let left = own.chain(&watching).map(|placed| placed.rect.right());
        let left = left.chain(self.speed_rect().map(|rect| rect.right()));
        let left = left.max().unwrap_or(0) + self.art(20.0);
        let others = bar.iter().filter(|placed| !town(placed));
        let right = others.map(|placed| placed.rect.x).min().unwrap_or(left);
        [left, right - self.art(12.0)]
    }

    /// The words that say what to do next, where they name a town to go to.
    fn next_words(&self) -> Option<Placed> {
        // What the bot is there for names no town to go to.
        if self.plan_hint().or(self.together_hint(false)).is_some() {
            return None;
        }
        self.next_town
            .as_ref()
            .filter(|_| self.watching.is_none())?;
        let [left, right] = self.room_for_next();
        let y = self.art(6.0);
        let (face, lines) = self.next_lines(&self.next);
        let widths = lines.iter();
        let widths = widths.map(|words| self.skin.width(&self.board, face, words));
        let w = widths.max().unwrap_or(0);
        Some(Placed {
            control: Control::FindNext,
            rect: Rect {
                x: left,
                y,
                w: w.min(right - left).max(0),
                h: self.viewport.y - 2 * y,
            },
            label: String::new(),
        })
    }

    /// Every control as laid out now, those of a sheet over the others
    /// first.
    fn placed(&self) -> Vec<Placed> {
        if self.menu_open() {
            return self.menu_buttons();
        }
        let mut placed = Vec::new();
        if let Some(menu) = self.file_rect() {
            // The menu's rectangles start at its own corner.
            let corner = (menu.x - self.board.x as i64, menu.y - self.board.y as i64);
            placed.extend(
                self.file_controls()
                    .into_iter()
                    .filter_map(|control| self.bound(control, corner)),
            );
        }
        placed.extend(self.start());
        placed.extend(self.founding_buttons());
        placed.extend(self.news_buttons());
        placed.extend(self.cargo_buttons());
        placed.extend(self.bank_buttons());
        placed.extend(self.go_on());
        placed.extend(self.back_to_the_campaign());
        placed.extend(self.retire_buttons());
        placed.extend(self.name_buttons());
        placed.extend(self.novelty_buttons());
        placed.extend(self.rights_buttons());
        placed.extend(self.industry_buttons());
        placed.extend(self.take_buttons());
        if self.bare {
            placed.extend(self.log_buttons());
            placed.extend(self.way_back());
            return placed;
        }
        placed.extend(self.wanted_button());
        placed.extend(self.enlarge_buttons());
        placed.extend(self.train_controls());
        placed.extend(self.bar());
        placed.extend(self.next_words());
        placed.extend(self.strip());
        placed.extend(self.activity_controls());
        placed.extend(self.industry_button());
        placed.extend(self.table_buttons());
        placed.extend(self.watch_buttons());
        placed.extend(self.log_buttons());
        placed.extend(self.plan_buttons());
        placed.extend(self.told_buttons());
        placed
    }

    /// The controls of the lower strip.
    fn strip(&self) -> Vec<Placed> {
        let strip = places::STRIP.map(|control| match control {
            Control::Closed(Closed::Ledger) if self.railway.express => Control::Ledger,
            Control::Closed(Closed::Overview) if !self.railway.cargo_names.is_empty() => {
                Control::List(List::Cargoes)
            }
            Control::Closed(Closed::Companies) if self.railway.money => {
                Control::List(List::Companies)
            }
            Control::Closed(Closed::CompanyDetail) if self.railway.money => {
                Control::Bank(BankPage::Company)
            }
            Control::Closed(Closed::Stock) if self.railway.money => {
                Control::Bank(BankPage::Exchange)
            }
            other => other,
        });
        let strip = strip.into_iter();
        strip
            .filter_map(|control| self.bound(control, (0, 0)))
            .collect()
    }

    /// What is written on a control that is shown.
    pub fn label_of(&self, control: Control) -> Option<String> {
        let mut placed = self.placed().into_iter();
        let found = placed.find(|placed| placed.control == control);
        found.map(|placed| placed.label)
    }

    /// Every control with its rectangle. The briefing's Start button is
    /// among them only while the briefing is shown, the file menu's
    /// buttons only while it is open, and the selected tool's buttons only
    /// while that tool is selected.
    pub fn controls(&self) -> Vec<(Control, Rect)> {
        self.placed()
            .into_iter()
            .map(|placed| (placed.control, placed.rect))
            .collect()
    }

    /// The rectangle of one control.
    pub fn rect_of(&self, control: Control) -> Option<Rect> {
        self.placed()
            .into_iter()
            .find(|placed| placed.control == control)
            .map(|placed| placed.rect)
    }

    /// The control under a window pixel, if any: the hit test of the
    /// layout that is drawn. The radar, the sheets and the strip take the
    /// pointer too, and are not controls.
    pub fn control_at(&self, x: f64, y: f64) -> Option<Control> {
        match self.region_at(x, y) {
            Some(Region::Control(control)) => Some(control),
            _ => None,
        }
    }

    /// The region under a window pixel that takes the pointer for itself.
    fn region_at(&self, x: f64, y: f64) -> Option<Region> {
        if self.menu_open() {
            // Nothing else answers while it is open.
            let own = self.menu_buttons().into_iter();
            let hit = own.rev().find(|placed| placed.rect.contains(x, y));
            return Some(hit.map_or(Region::Solid, |placed| Region::Control(placed.control)));
        }
        // A sheet covers what is under it: only its own buttons answer.
        let sheet = if self.file {
            Some(self.file_controls().to_vec())
        } else if self.briefing && self.briefing_rect().contains(x, y) {
            Some(vec![Control::Start, Control::Found])
        } else if self.news_rect().is_some_and(|rect| rect.contains(x, y)) {
            let own = self.news_buttons().into_iter();
            Some(own.map(|placed| placed.control).collect())
        } else if self
            .cargo_desk_rect()
            .is_some_and(|rect| rect.contains(x, y))
        {
            let own = self.cargo_buttons().into_iter();
            Some(own.map(|placed| placed.control).collect())
        } else if self.bank_rect().is_some_and(|rect| rect.contains(x, y)) {
            let own = self.bank_buttons().into_iter();
            Some(own.map(|placed| placed.control).collect())
        } else if self.result_rect().is_some_and(|rect| rect.contains(x, y)) {
            Some(vec![Control::Continue, Control::Menu(MenuDo::Campaign)])
        } else if self.retire_rect().is_some_and(|rect| rect.contains(x, y)) {
            Some(vec![
                Control::RetireNow,
                Control::CopyNow,
                Control::KeepTrain,
            ])
        } else if self.founding_rect().is_some_and(|rect| rect.contains(x, y)) {
            let own = self.founding_buttons().into_iter();
            Some(own.map(|placed| placed.control).collect())
        } else if self.name_rect().is_some_and(|rect| rect.contains(x, y)) {
            Some(vec![Control::NameNow, Control::LeaveName])
        } else if self.novelty_rect().is_some_and(|rect| rect.contains(x, y)) {
            Some(vec![
                Control::NewLook,
                Control::NewTrains,
                Control::NewName,
                Control::LeaveNew,
            ])
        } else if self.rights_rect().is_some_and(|rect| rect.contains(x, y)) {
            let own = self.rights_buttons().into_iter();
            Some(own.map(|placed| placed.control).collect())
        } else if self.industry_rect().is_some_and(|rect| rect.contains(x, y)) {
            Some(vec![
                Control::Deal,
                Control::DealNow,
                Control::LeaveDeal,
                Control::Upgrade,
                Control::UpgradeNow,
            ])
        } else if self.take_rect().is_some_and(|rect| rect.contains(x, y)) {
            Some(vec![
                Control::TakeNow,
                Control::SecondNow,
                Control::WireNow,
                Control::TakeWhole,
                Control::LeaveTake,
            ])
        } else if self.plan_rect().is_some_and(|rect| rect.contains(x, y)) {
            let own = self.plan_buttons().into_iter();
            Some(own.map(|placed| placed.control).collect())
        } else if self.log_rect().is_some_and(|rect| rect.contains(x, y)) {
            let own = self.log_buttons().into_iter();
            Some(own.map(|placed| placed.control).collect())
        } else if !self.bare && self.train_rect().is_some_and(|rect| rect.contains(x, y)) {
            Some(
                self.train_controls()
                    .into_iter()
                    .map(|placed| placed.control)
                    .collect(),
            )
        } else {
            None
        };
        let hit = self
            .placed()
            .into_iter()
            .filter(|placed| {
                sheet
                    .as_ref()
                    .is_none_or(|own| own.contains(&placed.control))
            })
            // Where two of the original's rectangles meet, the one drawn
            // last is on top.
            .rfind(|placed| placed.rect.contains(x, y));
        if let Some(placed) = hit {
            return Some(Region::Control(placed.control));
        }
        let asked = [
            self.briefing.then(|| self.briefing_rect()),
            self.result_rect(),
            self.retire_rect(),
            self.name_rect(),
            self.founding_rect(),
            self.novelty_rect(),
            self.rights_rect(),
            self.industry_rect(),
            self.take_rect(),
            self.train_rect().filter(|_| !self.bare),
        ];
        let covered = self.file || asked.iter().flatten().any(|rect| rect.contains(x, y));
        if let Some(bar) = self.bar_at(x, y).filter(|_| !covered) {
            return Some(Region::Bar(bar.roll));
        }
        if sheet.is_some() {
            return Some(Region::Solid);
        }
        if self.bare {
            return None;
        }
        if let Some(overview) = &self.overview {
            if overview.rect.contains(x, y) {
                return Some(Region::Overview);
            }
        }
        let solid = !self.viewport.contains(x, y)
            || places::SOLID
                .iter()
                .take(places::SOLID.len() - usize::from(self.folds()))
                .any(|place| self.of_place(place).contains(x, y))
            || self.close_tab().is_some_and(|tab| tab.contains(x, y))
            || self.expand_tab().is_some_and(|tab| tab.contains(x, y))
            || (self.tall() && self.of_place(&places::TALL).contains(x, y))
            || self.cargo_rect().is_some_and(|sheet| sheet.contains(x, y))
            || self.wanted_rect().is_some_and(|note| note.contains(x, y));
        solid.then_some(Region::Solid)
    }

    /// The table of cargo over the world: the inspected station's beside the
    /// list, or the train's beside its service.
    pub fn cargo_sheet(&self) -> Option<&CargoSheet> {
        match self.showing() {
            _ if self.bare => None,
            Pane::Stations if !self.tall() => self.railway.goods.as_ref(),
            Pane::Service => self.railway.aboard.as_ref(),
            _ => None,
        }
    }

    /// The pane's close button. At a list's full height it stands over the list's top, across
    /// from the one that reduces it.
    fn close_button(&self) -> Option<Placed> {
        let mut button = self.bound(Control::Tool(Tool::Select), (0, 0))?;
        if self.tall() {
            button.rect.y = self.bound(Control::Expand(false), (0, 0))?.rect.y;
        }
        Some(button)
    }

    /// The tab of the pane's close button, over the world's lower edge.
    fn close_tab(&self) -> Option<Rect> {
        let pane = self.showing();
        let folds = pane == Pane::Objective && self.watching.is_some() && self.unfolded;
        if matches!(pane, Pane::Objective | Pane::Draft) && !folds {
            return None;
        }
        let button = self.close_button()?.rect;
        let edge = self.art(18.0);
        Some(Rect {
            x: button.x - edge,
            y: button.y - self.art(5.0),
            w: button.w + 2 * edge,
            h: self.art(42.0),
        })
    }

    /// The button of the list of industry beside that tab, while another list or a train is
    /// in the pane: the objective's pane has it at its foot.
    fn industry_button(&self) -> Option<Placed> {
        let other = matches!(
            self.showing(),
            Pane::Stations | Pane::Trains | Pane::Companies | Pane::Service
        );
        let tab = self.close_tab().filter(|_| other && self.railway.market)?;
        let control = Control::List(List::Industry);
        Some(Placed {
            control,
            rect: Rect {
                x: tab.right() + self.art(8.0),
                y: tab.y + self.art(2.0),
                w: self.art(130.0),
                h: self.art(38.0),
            },
            label: places::label(control).to_string(),
        })
    }

    /// The tab of the list's expand or reduce button.
    fn expand_tab(&self) -> Option<Rect> {
        if !self.showing().is_list() {
            return None;
        }
        let button = self.bound(Control::Expand(!self.expanded), (0, 0))?.rect;
        let edge = self.art(16.0);
        Some(Rect {
            x: button.x - edge,
            y: button.y - self.art(6.0),
            w: button.w + 2 * edge,
            h: self.art(45.0),
        })
    }

    /// Whether a list stands at its full height.
    fn tall(&self) -> bool {
        !self.bare && self.expanded && self.showing().is_list()
    }

    /// What the activity pane shows now. A train with a route shows its
    /// service; the train window is for drafting one.
    fn showing(&self) -> Pane {
        match (self.tool, self.list) {
            (Tool::Station, _) if self.types => Pane::Industries,
            (Tool::Station, _) => Pane::Station,
            (Tool::Track, _) => Pane::Track,
            (Tool::Train, _) if self.railway.several => Pane::Draft,
            (Tool::Train, _) if !self.railway.route.is_empty() && !self.railway.drafting => {
                Pane::Service
            }
            (Tool::Train, _) => Pane::Draft,
            (Tool::Select, Some(List::Stations)) => Pane::Stations,
            (Tool::Select, Some(List::Industry)) => Pane::Market,
            (Tool::Select, Some(List::Companies)) => Pane::Companies,
            (Tool::Select, Some(List::Cargoes)) => Pane::CargoMap,
            (Tool::Select, Some(List::Trains)) if self.railway.several && !self.one_train => {
                Pane::Trains
            }
            (Tool::Select, Some(List::Trains)) => Pane::Service,
            (Tool::Select, None) => Pane::Objective,
        }
    }

    /// Whether the train window is open.
    fn drafting(&self) -> bool {
        self.showing() == Pane::Draft
    }

    /// Tells the chrome whether something is being drawn that `Esc` gives up.
    pub fn set_drafts(&mut self, drafts: bool) {
        self.drafts = drafts;
    }

    /// Tells the chrome what the railway is, and which station is
    /// inspected.
    pub fn set_railway(&mut self, railway: Railway, inspected: Option<usize>) {
        // While rows come and go the first that shows stays, and not its number. In a list
        // that only changes its order one stays where one is.
        let lists = self.list().is_some() && self.scrolled > 0;
        let before = lists.then(|| (self.listed(), self.first_row()));
        let card = |railway: &Railway| {
            railway.works.is_some() || railway.site.is_some() || railway.take.is_some()
        };
        let asks = card(&railway) && !card(&self.railway);
        self.railway = railway;
        if asks {
            // What is looked at now takes the place of the sheet that was open.
            self.close_sheets(None);
        }
        if let Some((count, Some(first))) = before {
            if self.listed() != count {
                let rows = self.row_controls();
                let place = rows.iter().position(|row| *row == first);
                self.scrolled = place.unwrap_or(self.scrolled);
            }
        }
        self.inspected = inspected;
    }

    /// The list open in the pane, if one is.
    pub fn list(&self) -> Option<List> {
        self.list.filter(|_| self.tool == Tool::Select)
    }

    /// The page of the list of industry.
    pub fn works_page(&self) -> WorksPage {
        self.works_page
    }

    /// How many rows the list in the pane has.
    fn listed(&self) -> usize {
        match self.showing() {
            Pane::Trains => self.trains_listed(),
            Pane::Industries => self.railway.industries.len(),
            Pane::Market => self.works_listed().len(),
            Pane::Companies => self.railway.companies.len(),
            _ => self.railway.stations.len(),
        }
    }

    /// Where a list has room for rows, from the top, under its headings.
    fn row_places(&self) -> Vec<Rect> {
        let pane = self.pane();
        let room = if self.tall() {
            self.of_place(&places::TALL)
        } else {
            pane
        };
        let line = self.skin.line(&self.board, Face::Body);
        let (mut h, gap) = (2 * line + self.art(6.0), self.art(4.0));
        if self.sorting() {
            // The page that sorts them is whole at the full height, without scrolling.
            h = 2 * line;
        }
        let trains = self.showing() == Pane::Trains && self.tall() && !self.sorting();
        if self.showing() == Pane::Market || trains {
            h += self.art(10.0);
        }
        // The felt has a frame of its own there.
        let frame = self.art(if self.tall() { 12.0 } else { 0.0 });
        let mut rect = Rect {
            x: room.x + gap + frame,
            y: room.y + gap + self.over_rows(),
            w: room.w - self.art(60.0) - frame,
            h,
        };
        let mut rows = Vec::new();
        while rows.is_empty() || rect.bottom() <= room.bottom() {
            rows.push(rect);
            rect.y += h + gap;
        }
        rows
    }

    /// The rows of the list in the pane: where each stands, for those that fit from the
    /// first one shown.
    fn list_rows(&self) -> Vec<(usize, Rect)> {
        let places = self.row_places();
        let last = self.listed().saturating_sub(places.len());
        let first = self.scrolled.min(last);
        (first..self.listed()).zip(places).collect()
    }

    /// What each row of the open list is, from its first to its last.
    fn row_controls(&self) -> Vec<Control> {
        match self.showing() {
            Pane::Trains => self.train_row_controls(),
            Pane::Industries => {
                let types = self.types_listed().into_iter();
                types.map(Control::PickIndustry).collect()
            }
            Pane::Market => {
                let works = self.works_listed().into_iter();
                works.map(|one| Control::Works(one.works)).collect()
            }
            Pane::Companies => {
                let companies = self.companies_listed().into_iter();
                companies.map(Control::Firm).collect()
            }
            _ => {
                let stations = self.stations_listed().into_iter();
                stations.map(Control::Station).collect()
            }
        }
    }

    fn first_row(&self) -> Option<Control> {
        self.row_controls().get(self.scrolled).copied()
    }

    fn scroll(&mut self, rows: i32) {
        let shown = self.list_rows();
        let last = self.listed().saturating_sub(shown.len());
        let first = shown.first().map_or(0, |(index, _)| *index);
        self.scrolled = first.saturating_add_signed(rows as isize).min(last);
        self.keep_place();
    }

    /// The rows of the open list, from the first to the last that is shown.
    fn rows_rect(&self) -> Option<Rect> {
        let rows = self.list_rows();
        let (first, last) = (rows.first()?.1, rows.last()?.1);
        Some(Rect {
            h: last.bottom() - first.y,
            ..first
        })
    }

    /// The control the pointer is over, as of the last poll.
    pub fn hover(&self) -> Option<Control> {
        self.hover
    }

    /// Where a control stands across the window, 0 at the left and 1 at the right.
    pub fn across(&self, control: Control) -> Option<f32> {
        let (x, _) = self.rect_of(control)?.centre();
        Some(x as f32 / self.width as f32)
    }

    /// The control a press began on and has not been released from.
    pub fn pressed(&self) -> Option<Control> {
        match self.pressed {
            Some(Region::Control(control)) => Some(control),
            _ => None,
        }
    }

    /// Whether the player asked to close the window, with the railway
    /// kept or given up.
    pub fn quitting(&self) -> bool {
        self.quit
    }

    /// Shows a few words over the world until [`BANNER_MS`] after `now_ms`.
    pub fn announce(&mut self, words: &str, now_ms: u64) {
        self.banner = Some((words.to_string(), now_ms + BANNER_MS));
    }

    /// Shows a few words for longer: something new that the player did not do.
    pub fn announce_news(&mut self, words: &str, now_ms: u64) {
        self.banner = Some((words.to_string(), now_ms + NEWS_MS));
    }

    /// Takes a banner down once its time is over.
    pub fn tick(&mut self, now_ms: u64) {
        self.forget_told(now_ms);
        if self.banner.as_ref().is_some_and(|(_, end)| now_ms >= *end) {
            self.banner = None;
        }
        let over = self.hover.filter(|control| places::is_picture(*control));
        let since = self.rested.filter(|(control, _)| Some(*control) == over);
        self.rested = over.map(|control| since.unwrap_or((control, now_ms)));
        let rests = |(_, since): (Control, u64)| now_ms >= since + REST_MS;
        self.tip = self.rested.is_some_and(rests);
        let top = self.previous.position.is_some_and(|(_, y)| {
            let y = f64::from(y);
            (0.0..self.art(90.0) as f64).contains(&y)
        });
        self.way_back = self.bare && (top || now_ms < self.bare_told);
    }

    /// The banner over the world, while there is one.
    pub fn banner(&self) -> Option<&str> {
        self.banner.as_ref().map(|(words, _)| words.as_str())
    }

    /// What the controls draw of their own state now.
    pub fn shown(&self) -> Shown {
        Shown {
            hover: self.hover,
            pressed: self.pressed(),
            pointer: self.previous.position,
            towns: (self.selected, self.inspected),
            sheets: [self.briefing, self.file, self.result],
            outcome: self.outcome_title.clone(),
            banner: self.banner().map(str::to_string),
            tool: self.tool,
            list: (self.list, self.expanded, self.scrolled),
            sorted: (self.works_page, self.order),
            rolling: self.rolling.map(|(roll, _)| roll),
            train: (self.one_train, self.retiring),
            naming: self.naming.clone(),
            roster: self.roster.clone(),
            cargo_map: self.cargo_map.clone(),
            overlook: self.overlook,
            rights: (self.rights, self.asking),
            industry: [self.types, self.dealing, self.upgrading],
            offers: self.offers.clone(),
            railway: self.railway.clone(),
            map: self.map,
            engines: self.engine_page,
            news: self.news_shown(),
            novelty: self.novelty().cloned(),
            cargo: self.cargo_desk_shown(),
            bank: self.bank_shown(),
            founding: self.founding.clone(),
            plan: (self.plan.clone(), self.plan_desk, self.plan_did.len()),
            many: self.many,
            tip: self.tip,
            watching: (self.watching.clone(), self.unfolded),
            bare: [self.bare, self.way_back],
            menu: self.menu_shown(),
            log: self.log_shown(),
        }
    }

    /// Whether the file menu is open.
    pub fn file_open(&self) -> bool {
        self.file
    }

    /// The file menu, while it is open: over the middle of the world.
    pub fn file_rect(&self) -> Option<Rect> {
        self.file.then(|| {
            let (w, h) = (self.art(FILE_SIZE.0), self.art(FILE_SIZE.1));
            let v = self.viewport;
            Rect {
                x: v.x + (v.w - w) / 2,
                y: v.y + self.art(12.0),
                w,
                h,
            }
        })
    }

    /// A sheet of the original's dialog frame, `middle` art pixels between
    /// its top and its bottom, over the middle of the world.
    fn sheet(&self, middle: f64) -> Rect {
        let v = self.viewport;
        let (w, h) = (
            self.art(SHEET_W),
            self.art(SHEET_TOP + middle + SHEET_BOTTOM),
        );
        Rect {
            x: v.x + (v.w - w) / 2,
            y: v.y + self.art(6.0),
            w,
            h,
        }
    }

    /// Where a sheet's button stands: over its lower edge.
    fn sheet_button(&self, sheet: Rect, control: Control) -> Placed {
        let (w, h) = (self.art(170.0), self.art(80.0));
        Placed {
            control,
            rect: Rect {
                x: sheet.x + (sheet.w - w) / 2,
                y: sheet.bottom() - self.art(226.0),
                w,
                h,
            },
            label: places::label(control).to_string(),
        }
    }

    /// The room for words on a sheet: inside the frame, over the button.
    fn sheet_page(&self, sheet: Rect) -> Rect {
        Rect {
            x: sheet.x + self.art(112.0),
            y: sheet.y + self.art(158.0),
            w: sheet.w - 2 * self.art(112.0),
            h: sheet.h - self.art(158.0) - self.art(234.0),
        }
    }

    /// The briefing's sheet, over the world.
    pub fn briefing_rect(&self) -> Rect {
        self.sheet(310.0)
    }

    /// The briefing's Start button, while the briefing is shown.
    fn start(&self) -> Vec<Placed> {
        if !self.briefing {
            return Vec::new();
        }
        let start = self.sheet_button(self.briefing_rect(), Control::Start);
        if !self.railway.may_found {
            return vec![start];
        }
        // Beside it the way to the window in which the company is founded. Start stays where it
        // is on every map.
        let found = self.sheet_button(self.briefing_rect(), Control::Found);
        vec![start, self.beside(found, 185.0)]
    }

    /// Tells the chrome how the scenario stands (#314): its headline, once
    /// it is decided, and the outcome in words. The outcome's sheet opens
    /// over the world when the outcome becomes a decided one, in place of
    /// the briefing, and closes when it is pending again.
    pub fn set_outcome(&mut self, title: Option<&str>, words: Option<&str>) {
        if title.is_none() {
            self.result = false;
        } else if title != self.outcome_title.as_deref() {
            self.result = true;
            self.briefing = false;
        }
        self.outcome_title = title.map(str::to_string);
        self.outcome_words = words.map(str::to_string);
    }

    /// What to do next, and the town it names: a click on the words leads there.
    pub fn set_next(&mut self, words: &str, town: Option<&str>) {
        if self.next != words {
            self.next = words.to_string();
        }
        self.next_town = town.map(str::to_string);
    }

    /// Hides the outcome's sheet; the outcome stays in the objective's
    /// pane.
    pub fn close_result(&mut self) {
        self.result = false;
    }

    /// Whether the outcome's sheet is shown.
    pub fn result_open(&self) -> bool {
        self.result_rect().is_some()
    }

    /// The sheets that the player opens, and whether each is open.
    fn own_sheets(&self) -> [bool; 8] {
        [
            self.briefing,
            self.bank_rect().is_some(),
            self.cargo_desk_rect().is_some(),
            self.retiring.is_some() || self.naming.is_some(),
            self.rights || self.asking.is_some(),
            self.reads_news(),
            self.founding.is_some(),
            self.file,
        ]
    }

    /// Closes what was open before another sheet was opened: two of them would lie on each
    /// other, with their buttons.
    fn keep_the_newest(&mut self, before: [bool; 8]) {
        let now = self.own_sheets();
        let opened = (0..now.len()).find(|sheet| now[*sheet] && !before[*sheet]);
        if let Some(opened) = opened {
            self.close_sheets(Some(opened));
            // Under the file menu the outcome waits, and is there again after it.
            self.result &= self.file;
        }
    }

    /// Closes the player's sheets but one, by its place among them.
    fn close_sheets(&mut self, but: Option<usize>) {
        let closes = |sheet: usize| but != Some(sheet);
        if closes(0) {
            self.briefing = false;
        }
        if closes(1) {
            self.open_bank(None);
        }
        if closes(2) {
            self.open_cargo(None);
        }
        if closes(3) {
            (self.retiring, self.naming) = (None, None);
        }
        if closes(4) {
            (self.rights, self.asking) = (false, None);
        }
        if closes(5) && self.reads_news() {
            self.read_news(None);
        }
        if closes(6) {
            self.founding = None;
        }
        if closes(7) {
            self.file = false;
        }
    }

    /// The outcome's sheet, while it is shown: after the news that came with it are read.
    pub fn result_rect(&self) -> Option<Rect> {
        let shown = self.result && self.outcome_title.is_some() && self.news_sheet().is_none();
        // What the player has open comes first.
        let shown = shown && !self.briefing && !self.is_asked();
        // One who watched is told what the railway came to.
        let middle = if self.watching.is_some() { 170.0 } else { 90.0 };
        // What the campaign keeps takes lines of its own.
        let medal = if self.medal_words().is_some() {
            44.0
        } else {
            0.0
        };
        shown.then(|| self.sheet(middle + medal))
    }

    /// The outcome sheet's Continue button, while the sheet is shown.
    fn go_on(&self) -> Option<Placed> {
        self.result_rect()
            .map(|sheet| self.sheet_button(sheet, Control::Continue))
            .map(|placed| match self.leads_back() {
                false => placed,
                true => self.beside(placed, 105.0),
            })
    }

    /// The button beside it for the end of a game of the campaign.
    fn back_to_the_campaign(&self) -> Option<Placed> {
        let sheet = self.result_rect().filter(|_| self.leads_back())?;
        let mut placed = self.sheet_button(sheet, Control::Menu(MenuDo::Campaign));
        placed.label = "Campaign".to_string();
        Some(self.beside(placed, -105.0))
    }

    fn beside(&self, mut placed: Placed, by: f64) -> Placed {
        placed.rect.x += self.art(by);
        placed
    }

    /// The question whether to retire a train, while it is asked.
    pub fn retire_rect(&self) -> Option<Rect> {
        (self.retiring.is_some() && self.showing() == Pane::Service).then(|| self.sheet(110.0))
    }

    /// Its two answers, side by side over the sheet's lower edge.
    fn retire_buttons(&self) -> Vec<Placed> {
        let Some(sheet) = self.retire_rect() else {
            return Vec::new();
        };
        let aside = self.art(105.0);
        let buttons = match self.retiring {
            Some(OfTrain::Copy) if self.railway.copy.as_ref().is_some_and(|copy| copy.1) => {
                vec![(Control::CopyNow, -aside), (Control::KeepTrain, aside)]
            }
            Some(OfTrain::Copy) => vec![(Control::KeepTrain, 0)],
            _ => vec![(Control::RetireNow, -aside), (Control::KeepTrain, aside)],
        };
        buttons
            .into_iter()
            .map(|(control, by)| {
                let mut placed = self.sheet_button(sheet, control);
                placed.rect.x += by;
                if control == Control::KeepTrain && self.retiring == Some(OfTrain::Copy) {
                    placed.label = "Close".to_string();
                }
                placed
            })
            .collect()
    }

    /// A territory whose rights are for sale.
    fn sale(&self, id: i32) -> Option<&RightsView> {
        self.railway.rights.iter().find(|one| one.id == id)
    }

    /// The question about the rights in a territory, or the list of all that are
    /// for sale, over the world (declared: the original has them in the company's
    /// detail window).
    pub fn rights_rect(&self) -> Option<Rect> {
        if let Some(id) = self.asking {
            return self.sale(id).map(|_| self.sheet(110.0));
        }
        let rows = self.railway.rights.len() as f64;
        (self.rights && rows > 0.0).then(|| self.sheet((rows * 56.0 - 90.0).clamp(40.0, 270.0)))
    }

    /// The buttons of the rights' sheet: the two answers of the question, or a
    /// row for each territory and the way out.
    fn rights_buttons(&self) -> Vec<Placed> {
        let Some(sheet) = self.rights_rect() else {
            return Vec::new();
        };
        if let Some(one) = self.asking.and_then(|id| self.sale(id)) {
            let mut leave = self.sheet_button(sheet, Control::LeaveRights);
            if !one.payable {
                return vec![leave];
            }
            let mut buy = self.sheet_button(sheet, Control::BuyRights);
            let aside = self.art(105.0);
            buy.rect.x -= aside;
            leave.rect.x += aside;
            return vec![buy, leave];
        }
        let page = self.sheet_page(sheet);
        let top = page.y + self.skin.line(&self.board, Face::Body) + self.art(10.0);
        let rows = self.railway.rights.len() as i64;
        // Two columns where one would be too long.
        let columns = if rows > 8 { 2 } else { 1 };
        let deep = ((rows + columns - 1) / columns).max(1);
        let gap = self.art(8.0);
        let h = ((page.bottom() - top) / deep - gap).min(self.art(48.0));
        let w = (page.w - gap * (columns - 1)) / columns;
        let mut placed: Vec<Placed> = self
            .railway
            .rights
            .iter()
            .enumerate()
            .map(|(index, one)| {
                let (column, row) = (index as i64 / deep, index as i64 % deep);
                Placed {
                    control: Control::AskRights(one.id),
                    rect: Rect {
                        x: page.x + column * (w + gap),
                        y: top + row * (h + gap),
                        w,
                        h,
                    },
                    label: match &one.price {
                        Some(price) => format!("{}: {price}", one.name),
                        None => one.name.clone(),
                    },
                }
            })
            .collect();
        placed.push(self.sheet_button(sheet, Control::LeaveRights));
        placed
    }

    /// The sheet about an industry over the world: the question about the place
    /// of a new one, or the one looked at and what is asked of it (declared: the
    /// original has a window of its own for a building).
    pub fn industry_rect(&self) -> Option<Rect> {
        let railway = &self.railway;
        if railway.site.is_some() {
            return Some(self.sheet(110.0));
        }
        let card = railway.works.as_ref()?;
        let asked = self.dealing && card.deal.is_some();
        Some(self.sheet(if asked { 130.0 } else { 190.0 }))
    }

    /// The buttons of that sheet: what can be done, and the way out.
    fn industry_buttons(&self) -> Vec<Placed> {
        let Some(sheet) = self.industry_rect() else {
            return Vec::new();
        };
        let railway = &self.railway;
        let placing = railway.site.is_some();
        let card = railway.site.as_ref().or(railway.works.as_ref());
        let mut leave = self.sheet_button(sheet, Control::LeaveDeal);
        let Some(deal) = card.and_then(|card| card.deal.clone()) else {
            leave.label = "Close".to_string();
            return vec![leave];
        };
        let sure = placing || self.dealing;
        if !sure {
            leave.label = "Close".to_string();
        }
        let upgrade = card.filter(|card| !placing && !card.upgrade.is_empty());
        if upgrade.is_some() && self.dealing == self.upgrading {
            let control = match self.upgrading {
                true => Control::UpgradeNow,
                false => Control::Upgrade,
            };
            let mut more = self.sheet_button(sheet, control);
            if self.upgrading {
                let aside = self.art(105.0);
                more.rect.x -= aside;
                leave.rect.x += aside;
                return vec![more, leave];
            }
            // All three stand beside each other.
            let mut act = self.sheet_button(sheet, Control::Deal);
            act.label = deal;
            let aside = self.art(178.0);
            act.rect.x -= aside;
            leave.rect.x += aside;
            return vec![act, more, leave];
        }
        let control = if sure {
            Control::DealNow
        } else {
            Control::Deal
        };
        let mut act = self.sheet_button(sheet, control);
        act.label = deal;
        let aside = self.art(105.0);
        act.rect.x -= aside;
        leave.rect.x += aside;
        vec![act, leave]
    }

    /// The question before something is taken down, over the half of the world that does
    /// not show it, as high as its words take (declared: the original asks nothing).
    pub fn take_rect(&self) -> Option<Rect> {
        let card = self.railway.take.as_ref()?;
        if self.showing() != Pane::Track {
            return None;
        }
        let words = paint::take_words(card);
        let mut sheet = self.sheet(40.0);
        let short = -self.spare(self.sheet_page(sheet), &words);
        sheet.h = (sheet.h + short.max(0) + self.art(8.0)).min(self.viewport.h - self.art(12.0));
        let edge = self.art(6.0);
        sheet.x = match card.left {
            true => self.viewport.x + edge,
            false => self.viewport.right() - edge - sheet.w,
        };
        Some(sheet)
    }

    /// How many pixels are left on that sheet's page: less than none when a line of it is
    /// not shown.
    pub fn take_spare(&self) -> i64 {
        let (Some(sheet), Some(card)) = (self.take_rect(), &self.railway.take) else {
            return 0;
        };
        self.spare(self.sheet_page(sheet), &paint::take_words(card))
    }

    fn take_buttons(&self) -> Vec<Placed> {
        let (Some(sheet), Some(card)) = (self.take_rect(), &self.railway.take) else {
            return Vec::new();
        };
        let controls: Vec<Control> = [
            (card.sure && !card.second && !card.wire, Control::TakeNow),
            (card.sure && card.wire, Control::WireNow),
            (card.sure && card.second, Control::SecondNow),
            (card.line, Control::TakeWhole),
            (true, Control::LeaveTake),
        ]
        .into_iter()
        .filter_map(|(there, control)| there.then_some(control))
        .collect();
        let middle = (controls.len() as f64 - 1.0) / 2.0;
        let controls = controls.into_iter().enumerate();
        controls
            .map(|(place, control)| {
                let mut placed = self.sheet_button(sheet, control);
                placed.rect.x += self.art((place as f64 - middle) * 184.0);
                placed
            })
            .collect()
    }

    /// The territory the chosen tool was refused in for want of rights that are
    /// for sale.
    fn wanted(&self) -> Option<&RightsView> {
        let building = matches!(self.showing(), Pane::Station | Pane::Track);
        self.sale(self.railway.wanted.filter(|_| building)?)
    }

    /// The offer of those rights: over the world, on the tool's pane.
    pub fn wanted_rect(&self) -> Option<Rect> {
        self.wanted()?;
        let h = self.art(64.0);
        let [_, bottom, ..] = self.board.place([0.0, 0.664, 0.0, 0.0]);
        Some(Rect {
            y: bottom - h,
            h,
            ..self.pane()
        })
    }

    fn wanted_button(&self) -> Option<Placed> {
        let (one, note) = (self.wanted()?, self.wanted_rect()?);
        let pad = self.art(8.0);
        let w = self.art(170.0);
        Some(Placed {
            control: Control::AskRights(one.id),
            rect: Rect {
                x: note.right() - w - pad,
                y: note.y + pad,
                w,
                h: note.h - 2 * pad,
            },
            label: "Rights".to_string(),
        })
    }

    /// The larger sizes that the station looked at can be made, at the foot of its sheet.
    fn enlarge_buttons(&self) -> Vec<Placed> {
        let (Some(sheet), Some(rect)) = (self.cargo_sheet(), self.cargo_rect()) else {
            return Vec::new();
        };
        let (w, h, pad) = (self.art(310.0), self.art(40.0), self.art(8.0));
        let one = |(place, larger): (usize, &Larger)| Placed {
            control: Control::Enlarge(larger.station, larger.size),
            rect: Rect {
                x: rect.x + self.art(16.0) + place as i64 * (w + pad),
                y: rect.bottom() - h - pad,
                w,
                h,
            },
            label: larger.label.clone(),
        };
        let mut placed: Vec<Placed> = sheet.larger.iter().enumerate().map(one).collect();
        if let Some(station) = sheet.station {
            let w = self.art(130.0);
            let control = Control::Name(Named::Station(station));
            placed.push(Placed {
                control,
                rect: Rect {
                    x: rect.right() - self.art(16.0) - w,
                    y: rect.bottom() - h - pad,
                    w,
                    h,
                },
                label: places::label(control).to_string(),
            });
        }
        placed
    }

    /// The selected tool, which chooses the pane's controls.
    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// Tells the chrome which tool is selected. The window keeps it in
    /// step with the host's tool, so the pane's controls are the ones
    /// the tool has.
    pub fn set_tool(&mut self, tool: Tool) {
        self.tool = tool;
    }

    /// Tells the chrome what the selected tool's pane shows. The window
    /// keeps it in step with the host.
    pub fn set_activity(&mut self, activity: &Activity) {
        self.activity = activity.clone();
    }

    /// Tells the chrome which stations the Train tool offers as the next
    /// stop, with the labels their buttons show.
    pub fn set_offers(&mut self, offers: &[(usize, String)]) {
        self.offers = offers.to_vec();
    }

    /// The stations the Train tool offers, as the pane's buttons show
    /// them.
    pub fn offers(&self) -> &[(usize, String)] {
        &self.offers
    }

    /// The activity pane, inside its frame.
    fn pane(&self) -> Rect {
        self.of_place(&places::PANE)
    }

    /// The selected tool's pane. `None` for the Select tool, whose pane
    /// shows the objective.
    pub fn activity_rect(&self) -> Option<Rect> {
        (self.tool != Tool::Select).then(|| self.pane())
    }

    /// The room for the selected tool's words in its pane.
    /// Where the pane of a train tells of it: beside its buttons.
    /// The buttons of the folder's sheet: a game of the campaign can be given up there while it
    /// goes on, as in the menu.
    fn file_controls(&self) -> [Control; 7] {
        let resigns = self.can_resign();
        places::FILE.map(|control| match control {
            Control::Closed(Closed::Resign) if resigns => Control::Resign,
            control => control,
        })
    }

    /// The train so many after the one looked at, by their numbers; after the last comes the
    /// first.
    fn train_beside(&self, by: i32) -> Option<usize> {
        let trains = &self.railway.trains;
        let own = self.railway.owned?;
        let at = trains.iter().position(|train| train.id == own)? as i64;
        let next = (at + i64::from(by)).rem_euclid(trains.len() as i64);
        (trains.len() > 1).then(|| trains[next as usize].id)
    }

    /// What the key for the next one leads to, where the pane or the bank's page is about one of
    /// several: a train, a station of the player's or a company.
    fn next_one(&self, by: i32) -> Option<Control> {
        fn next<T: PartialEq + Copy>(all: &[T], now: T, by: i32) -> Option<T> {
            let at = all.iter().position(|one| *one == now)? as i64;
            let next = (at + i64::from(by)).rem_euclid(all.len() as i64);
            (all.len() > 1).then(|| all[next as usize])
        }
        let company = match self.wants_bank() {
            (Some(BankPage::Company), None) => Some(None),
            (Some(BankPage::Other(id)), None) => Some(Some(id)),
            _ => None,
        };
        if let Some(company) = company {
            return next(&self.companies_listed(), company, by).map(Control::Firm);
        }
        match self.showing() {
            Pane::Service => self.train_beside(by).map(|_| Control::TurnTrain(by)),
            Pane::Stations => {
                let all = self.stations_listed();
                // None is looked at yet: the first is.
                match self.inspected {
                    Some(one) => next(&all, one, by),
                    None => all.first().copied(),
                }
                .map(Control::Station)
            }
            _ => None,
        }
    }

    /// The arrows to those beside it, under the button for its priority, as the original's
    /// window about a train has them.
    fn turn_train_buttons(&self, room: Rect) -> Vec<Placed> {
        if self.train_beside(1).is_none() {
            return Vec::new();
        }
        let side = self.art(28.0);
        let place = |by: i32, y: f64| Placed {
            control: Control::TurnTrain(by),
            rect: Rect {
                x: room.x + self.art(4.0),
                y: room.y + self.art(y),
                w: side,
                h: side,
            },
            label: places::label(Control::TurnTrain(by)).to_string(),
        };
        vec![place(-1, 48.0), place(1, 84.0)]
    }

    fn service_room(&self) -> Rect {
        let [x, _, w, _] = self.board.place([0.41, 0.0, 0.29, 0.0]);
        Rect {
            x,
            w,
            ..self.pane()
        }
    }

    fn words_rect(&self) -> Rect {
        let pane = self.pane();
        let across = |from: f64, to: f64| {
            let [x, _, w, _] = self.board.place([from, 0.0, to - from, 0.0]);
            Rect {
                x,
                y: pane.y + self.art(12.0),
                w,
                h: pane.h - self.art(12.0),
            }
        };
        match self.tool {
            // Under the station's picture.
            Tool::Station => {
                let words = across(0.415, 0.645);
                let top = Rect::of(self.board.place(places::PICTURE.rect)).bottom();
                Rect {
                    y: top + self.art(12.0),
                    h: pane.bottom() - top - self.art(12.0),
                    ..words
                }
            }
            // Beside the kinds of track, over the client's own buttons.
            Tool::Track => {
                let words = across(0.637, 0.905);
                // The bridges over valleys have a row of their own.
                let valleys = if self.has_valleys() { VALLEYS_ROW } else { 0.0 };
                Rect {
                    h: words.h - self.art(52.0 + valleys),
                    ..words
                }
            }
            Tool::Train => across(0.415, 0.70),
            Tool::Select => {
                let words = across(0.415, 0.985);
                Rect {
                    w: words.w + self.beyond(),
                    ..words
                }
            }
        }
    }

    /// The lines the selected tool's pane shows, wrapped to its width
    /// and cut to the lines it has room for. `None` for the Select tool.
    pub fn panel_lines(&self) -> Option<Vec<String>> {
        self.activity_rect()?;
        Some(
            self.activity_text()
                .into_iter()
                .map(|(line, _)| line)
                .collect(),
        )
    }

    /// The lines the selected tool's pane draws, with their ink: the
    /// tool's lines, the refusal, what to do about it, and a cost when the
    /// engine computes one.
    fn activity_text(&self) -> Vec<(String, Rgb)> {
        let room = self.words_rect();
        let activity = &self.activity;
        let mut lines = Vec::new();
        let mut add = |words: &str, ink: Rgb| {
            lines.extend(
                self.skin
                    .wrap(&self.board, Face::Body, words, room.w)
                    .into_iter()
                    .map(|line| (line, ink)),
            );
        };
        if let (Tool::Station, Some(notice)) = (self.tool, &activity.notice) {
            // There is room for three lines under the picture. The reason is whole; what
            // to do about it is beside the pointer and in the help strip.
            add(&format!("Cannot build: {notice}"), paint::REFUSED);
            if let Some(cost) = &activity.cost {
                add(&format!("Cost: {cost}"), paint::INK);
            }
            lines.truncate(self.room_for_words());
            return lines;
        }
        // A station's price is beside its size: the pane has room for three lines.
        let priced =
            self.tool == Tool::Station && !self.railway.siting && self.railway.placing.is_none();
        let beside = activity.cost.as_ref().filter(|_| priced);
        for (index, line) in activity.lines.iter().enumerate() {
            match beside.filter(|_| index == 0) {
                Some(cost) => add(&format!("{line}, {cost}"), paint::INK),
                None => add(line, paint::INK),
            }
        }
        if let Some(notice) = &activity.notice {
            add(&format!("Cannot build: {notice}"), paint::REFUSED);
        }
        if let Some(next) = &activity.next {
            add(&format!("Next: {next}"), paint::NOTE);
        }
        if let Some(cost) = activity.cost.as_ref().filter(|_| !priced) {
            add(&format!("Cost: {cost}"), paint::INK);
        }
        lines.truncate(self.room_for_words());
        lines
    }

    /// How many lines the tool's pane has room for.
    fn room_for_words(&self) -> usize {
        let line = self.skin.line(&self.board, Face::Body).max(1);
        (self.words_rect().h / line).max(0) as usize
    }

    /// The selected tool's controls, on its pane.
    /// Where the nth of `count` conditions stands in the objective's pane, under
    /// its two lines: a long list has two columns.
    fn step_rect(&self, index: usize, count: usize) -> Rect {
        let room = self.words_rect();
        let line = self.skin.line(&self.board, Face::Body);
        let columns = if count > 4 { 2 } else { 1 };
        let w = room.w / columns as i64;
        Rect {
            x: room.x + (index % columns) as i64 * w,
            y: room.y + (2 + index / columns) as i64 * line,
            w,
            h: line,
        }
    }

    /// What a click on a condition does: a country has a page of its own, and the others are
    /// found on the map.
    fn of_condition(&self, index: usize) -> Control {
        match index < self.railway.countries {
            true => Control::Bank(BankPage::Country(index as u8)),
            false => Control::FindGoal(index),
        }
    }

    fn goal_controls(&self) -> Vec<Placed> {
        let count = self.findable.len();
        let rows = self
            .findable
            .iter()
            .enumerate()
            .filter(|(_, there)| **there)
            .take_while(|(index, _)| *index < paint::ROOM_FOR_STEPS);
        rows.map(|(index, _)| Placed {
            control: self.of_condition(index),
            rect: self.step_rect(index, count),
            label: String::new(),
        })
        .collect()
    }

    /// Tells the chrome which conditions of the goal have places to show.
    pub fn set_findable(&mut self, findable: Vec<bool>) {
        self.findable = findable;
    }

    fn activity_controls(&self) -> Vec<Placed> {
        let bound = |controls: &[Control]| -> Vec<Placed> {
            controls
                .iter()
                .filter_map(|control| self.bound(*control, (0, 0)))
                .collect()
        };
        match self.showing() {
            Pane::Draft => Vec::new(),
            Pane::CargoMap => {
                let close = bound(&[Control::Tool(Tool::Select)]);
                close.into_iter().chain(self.map_buttons()).collect()
            }
            // The conditions with places to find, and the rights for sale at the
            // foot of the objective.
            Pane::Objective if self.folds() => {
                let film = self.watching.as_ref().is_some_and(|one| one.film);
                let line = Placed {
                    control: Control::Fold(false),
                    rect: self.of_place(&places::HELP),
                    label: String::new(),
                };
                if film {
                    Vec::new()
                } else {
                    vec![line]
                }
            }
            Pane::Objective => {
                let folds = self.bound(Control::Fold(true), (0, 0));
                let folds = folds.filter(|_| self.watching.is_some());
                let pane = self.pane();
                let (w, h) = (self.art(150.0), self.art(44.0));
                let rights = (!self.railway.rights.is_empty()).then_some(Control::Rights);
                let news = self.has_news().then_some(Control::News);
                let market = self.railway.market;
                let market = market.then_some(Control::List(List::Industry));
                let foot = rights.into_iter().chain(news).chain(market).enumerate();
                foot.map(|(place, control)| Placed {
                    control,
                    rect: Rect {
                        x: pane.right() - (place as i64 + 1) * (w + self.art(12.0)),
                        y: pane.bottom() - h - self.art(8.0),
                        w,
                        h,
                    },
                    label: places::label(control).to_string(),
                })
                .chain(self.goal_controls())
                .chain(folds)
                .collect()
            }
            Pane::Stations | Pane::Trains | Pane::Industries | Pane::Market | Pane::Companies => {
                let mut placed = bound(&[Control::Expand(!self.expanded)]);
                placed.extend(self.close_button());
                let rows = self.list_rows();
                let controls = self.row_controls();
                placed.extend(rows.iter().filter_map(|(index, rect)| {
                    Some(Placed {
                        control: *controls.get(*index)?,
                        rect: *rect,
                        label: String::new(),
                    })
                }));
                // Over the rows, so they come after them.
                let own = rows
                    .iter()
                    .filter_map(|(index, rect)| match controls.get(*index) {
                        Some(Control::Train(id)) => self.priority_button(*id, *rect),
                        _ => None,
                    });
                placed.extend(own);
                placed.extend(self.arrows(self.scrollbar(Roll::Rows), Control::Scroll));
                placed.extend(self.sort_button());
                placed.extend(self.over_the_rows());
                placed
            }
            Pane::Station => {
                let mut placed = bound(&places::STATION.map(|control| match control {
                    Control::Closed(Closed::OtherBuilding) if self.railway.industry => {
                        Control::OtherBuildings
                    }
                    Control::Closed(Closed::ServiceTower) if self.railway.services => {
                        Control::Serve(Serves::Tower)
                    }
                    Control::Closed(Closed::Maintenance) if self.railway.services => {
                        Control::Serve(Serves::Shed)
                    }
                    other => other,
                }));
                // The dial turns the station toward the half clicked.
                let dial = self.of_place(&places::DIAL);
                let half = dial.w / 2;
                for (steps, x, w) in [(-1, dial.x, half), (1, dial.x + half, dial.w - half)] {
                    let control = Control::TurnStation(steps);
                    placed.push(Placed {
                        control,
                        rect: Rect { x, w, ..dial },
                        label: places::label(control).to_string(),
                    });
                }
                placed
            }
            Pane::Track => {
                let taking = self.railway.taking;
                let laying = &self.railway.laying;
                let other = taking || laying.double;
                let mut placed = bound(&places::TRACK.map(|control| match control {
                    Control::Only(Only::SingleTrack) if other => Control::LayTrack,
                    other => other,
                }));
                placed.extend(self.bridge_buttons());
                if taking {
                    return placed;
                }
                if laying.bridges {
                    placed.extend(self.how_buttons());
                }
                let words = self.words_rect();
                let mut bottom = words.bottom();
                if self.has_valleys() {
                    let often = often(laying.valleys);
                    placed.push(Placed {
                        control: Control::Valleys,
                        rect: Rect {
                            y: bottom,
                            h: self.art(VALLEYS_ROW - 6.0),
                            ..words
                        },
                        label: format!("Bridges over valleys: {often}"),
                    });
                    bottom += self.art(VALLEYS_ROW);
                }
                placed.extend(self.row(
                    Rect {
                        y: bottom,
                        h: self.art(44.0),
                        ..words
                    },
                    &[Control::Route, Control::Commit, Control::Cancel],
                ));
                placed
            }
            Pane::Service => {
                let mut placed = bound(&[Control::Tool(Tool::Select)]);
                if self.railway.owned.is_none() {
                    return placed;
                }
                let pane = self.pane();
                let (h, gap) = (self.art(48.0), self.art(8.0));
                let [x, _, w, _] = self.board.place([0.71, 0.0, 0.275, 0.0]);
                // Wider where the window is, for the pictures beside the words.
                let w = w + self.beyond().min(self.art(160.0));
                let row = |nth: i64| Rect {
                    x,
                    y: pane.y + self.art(12.0) + nth * (h + gap),
                    w,
                    h,
                };
                if !self.railway.route.is_empty() {
                    placed.extend(self.row(row(0), &[Control::FocusTrain, Control::Follow]));
                }
                if self.railway.several {
                    let room = self.service_room();
                    let owned = self.railway.owned;
                    placed.extend(owned.and_then(|id| self.priority_button(id, room)));
                    placed.extend(self.turn_train_buttons(room));
                    placed.extend(self.heading_buttons());
                    let own = self.railway.owned.map(|id| Control::Name(Named::Train(id)));
                    let own = own.into_iter().chain([Control::PickTrain]);
                    let own = own.chain(self.railway.retirable.then_some(Control::Retire));
                    placed.extend(self.row(row(1), &own.collect::<Vec<_>>()));
                    let cargo = self.railway.choice.as_ref().map(|_| Control::TakesOn);
                    let last: Vec<Control> =
                        [Control::AllTrains].into_iter().chain(cargo).collect();
                    placed.extend(self.row(row(2), &last));
                    let replace = self.railway.replaceable.then_some(Control::Replace);
                    let more: Vec<Control> = replace.into_iter().chain([Control::Copy]).collect();
                    placed.extend(self.row(row(3), &more));
                } else {
                    placed.extend(self.row(row(1), &[Control::PickTrain]));
                }
                placed
            }
        }
    }

    /// The kinds of bridge, where the original has them: two before steel and three since.
    fn bridge_buttons(&self) -> Vec<Placed> {
        let laying = &self.railway.laying;
        let kinds = places::bridges(laying.steel).into_iter();
        let open = laying.bridges;
        let placed = kinds.map(|(kind, place)| {
            let control = if open {
                Control::Bridge(kind)
            } else {
                Control::Closed(match kind {
                    BridgeChoice::Stone => Closed::StoneBridge,
                    _ => Closed::WoodenBridge,
                })
            };
            Placed {
                control,
                rect: self.of_place(&place),
                label: places::label(control).to_string(),
            }
        });
        placed.collect()
    }

    /// Whether the pane says how soon track goes over a dry valley: where it lays track, in a
    /// game with bridges.
    fn has_valleys(&self) -> bool {
        self.railway.laying.bridges && !self.railway.taking
    }

    /// How soon there are tunnels and overpasses: under the undo button, each a button with
    /// its setting on it below its name (declared: the original has them where this client's
    /// words stand).
    fn how_buttons(&self) -> Vec<Placed> {
        let laying = &self.railway.laying;
        let tunnels = often(laying.tunnels);
        let over = if laying.overpasses { "On" } else { "Off" };
        let wire = if laying.electric { "On" } else { "Off" };
        let rows = [
            (Control::Tunnels, tunnels),
            (Control::Overpasses, over),
            (Control::Electric, wire),
            (Control::WireAll, places::label(Control::WireAll)),
        ];
        let places = match laying.wire {
            true => &places::HOW_WIRED[..],
            false => &places::HOW[..],
        };
        let rows = rows.into_iter().zip(places.iter().copied());
        let placed = rows.map(|((control, label), rect)| Placed {
            control,
            rect: Rect::of(self.board.place(rect)),
            label: label.to_string(),
        });
        placed.collect()
    }

    /// Buttons of one width that share a row, at most half of it each.
    fn row(&self, room: Rect, controls: &[Control]) -> Vec<Placed> {
        let gap = self.art(8.0);
        let count = controls.len().max(2) as i64;
        let w = (room.w - gap * (count - 1)) / count;
        controls
            .iter()
            .enumerate()
            .map(|(index, control)| Placed {
                control: *control,
                rect: Rect {
                    x: room.x + index as i64 * (w + gap),
                    w,
                    ..room
                },
                label: places::label(*control).to_string(),
            })
            .collect()
    }

    /// The Train tool's station chooser: a button for each station the
    /// tool offers as the next stop, in rows that fit between `left` and
    /// `limit`, each button whole.
    fn offer_rows(&self, left: i64, limit: i64) -> Vec<Vec<Placed>> {
        let gap = self.art(8.0);
        let mut rows: Vec<Vec<Placed>> = Vec::new();
        let mut row: Vec<Placed> = Vec::new();
        let mut x = left;
        for (station, label) in &self.offers {
            let words = format!("+ {label}");
            let w = self.brass_width(&words, self.art(44.0)).min(limit - left);
            if x > left && x + w > limit {
                rows.push(std::mem::take(&mut row));
                x = left;
            }
            row.push(Placed {
                control: Control::AddStop(*station),
                rect: Rect { x, y: 0, w, h: 0 },
                label: words,
            });
            x += w + gap;
        }
        if !row.is_empty() {
            rows.push(row);
        }
        rows
    }

    /// Shows the briefing.
    pub fn open_briefing(&mut self) {
        if self.asked || !self.towns.is_empty() {
            self.briefing = true;
            self.result = false;
        }
    }

    /// Hides the briefing.
    pub fn close_briefing(&mut self) {
        self.briefing = false;
    }

    /// Shows the briefing if it is hidden and hides it if it is shown.
    pub fn toggle_briefing(&mut self) {
        if self.briefing {
            self.close_briefing();
        } else {
            self.open_briefing();
        }
    }

    /// Whether the briefing is shown.
    pub fn briefing_open(&self) -> bool {
        self.briefing
    }

    /// Marks the nth town of the objective as the one the player focused.
    pub fn select(&mut self, index: usize) {
        if index < self.towns.len() {
            self.selected = Some(index);
        }
    }

    /// The town the player focused last, if any.
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// Moves the view to a point of the radar: a press that began on a
    /// town's mark focuses that town, and any other point becomes the
    /// view's centre. Nothing but the view changes.
    pub fn navigate(&mut self, point: OverviewPoint, host: &mut SessionHost) {
        match point.town {
            Some(index) if host.focus_town(index) => self.select(index),
            _ => host.look_at(point.world),
        }
    }

    /// Where the radar's map is drawn, once there is one.
    pub fn overview_rect(&self) -> Option<Rect> {
        self.overview.as_ref().map(|overview| overview.rect)
    }

    /// The world point under a window pixel of the radar: north is up, as
    /// in the original and in the 2D view.
    pub fn overview_world(&self, x: f64, y: f64) -> Option<WorldPoint> {
        let overview = self.overview.as_ref()?;
        if !overview.rect.contains(x, y) {
            return None;
        }
        Some([
            (x - overview.rect.x as f64) / overview.rect.w as f64 * overview.world_w,
            (1.0 - (y - overview.rect.y as f64) / overview.rect.h as f64) * overview.world_h,
        ])
    }

    /// The window pixel of the radar over a world point.
    pub fn overview_pixel(&self, at: WorldPoint) -> Option<(i64, i64)> {
        let overview = self.overview.as_ref()?;
        let down = 1.0 - at[1] / overview.world_h;
        Some((
            overview.rect.x + (at[0] / overview.world_w * overview.rect.w as f64).round() as i64,
            overview.rect.y + (down * overview.rect.h as f64).round() as i64,
        ))
    }

    /// The radar point under a window pixel: the world point, and the town
    /// whose mark is within [`TOWN_MARK_RADIUS`] of it.
    fn overview_point(&self, x: f64, y: f64) -> Option<OverviewPoint> {
        let world = self.overview_world(x, y)?;
        let town = self
            .towns
            .iter()
            .enumerate()
            .filter_map(|(index, town)| {
                let (tx, ty) = self.overview_pixel(town.at)?;
                let near = (tx as f64 - x).hypot(ty as f64 - y) <= TOWN_MARK_RADIUS as f64;
                near.then_some(index)
            })
            .min_by_key(|index| *index);
        Some(OverviewPoint { world, town })
    }

    /// What one poll of the window comes to (see the module's
    /// documentation): the poll the world's host sees, the controls the
    /// poll clicked, and the overview point it pointed at.
    pub fn route(&mut self, poll: &Poll) -> Routed {
        let now = poll.pointer;
        let before = self.previous;
        let position = now.position.map(|(x, y)| (f64::from(x), f64::from(y)));
        let over = position.and_then(|(x, y)| self.region_at(x, y));
        let held = now.primary || now.middle || now.secondary;
        let was_held = before.primary || before.middle || before.secondary;
        let began = held && !was_held;

        let mut clicks = Vec::new();
        let mut overview = None;
        if began {
            // A gesture begins: over the window's chrome, it is the
            // chrome's.
            self.captured = over.is_some();
            self.pressed = if self.captured && now.primary {
                over
            } else {
                None
            };
            self.on_town = false;
            if self.pressed == Some(Region::Overview) {
                overview = position.and_then(|(x, y)| self.overview_point(x, y));
                self.on_town = overview.is_some_and(|point| point.town.is_some());
            }
        }
        if !began
            && !self.on_town
            && self.pressed == Some(Region::Overview)
            && over == Some(Region::Overview)
        {
            // Dragging over the overview moves the view with the pointer.
            overview = position
                .and_then(|(x, y)| self.overview_point(x, y))
                .map(|point| OverviewPoint {
                    world: point.world,
                    town: None,
                });
        }
        if let (Some(Region::Bar(roll)), Some((_, y))) = (self.pressed, position) {
            match self.scrollbar(roll).filter(|_| began) {
                Some(bar) => self.press_bar(bar, y),
                None => self.drag_bar(y),
            }
        }
        if !now.primary && before.primary && self.captured {
            // The press ends: a click only over the control it began on.
            if let (Some(Region::Control(pressed)), Some(Region::Control(over))) =
                (self.pressed, over)
            {
                if pressed == over {
                    clicks.push(pressed);
                }
            }
        }
        let menu = self.menu_open();
        if poll.keys.contains(&crate::HostKey::Escape) {
            clicks.extend(self.escape());
        }
        // The key of the list of industry, where the strip's lists can be opened.
        let lists = || self.rect_of(Control::List(List::Stations)).is_some();
        let covered = self.file || self.briefing || self.drafting() || menu;
        let key = poll.keys.contains(&crate::HostKey::Industry) && self.railway.market;
        if key && !covered && lists() {
            clicks.push(Control::List(List::Industry));
        }
        if poll.keys.contains(&crate::HostKey::Log) && !covered {
            clicks.push(Control::Log);
        }
        for key in &poll.keys {
            // In the train window the figures are stops.
            let free = !self.file && !self.briefing && !menu && self.watching.is_none();
            let control = match *key {
                crate::HostKey::FindTown if !covered => Control::Name(Named::Town),
                crate::HostKey::Beside(by) if !covered => Control::Beside(by),
                crate::HostKey::LookAgain(nth) if free && self.plan_numbered(nth).is_some() => {
                    let nth = self.plan_numbered(nth).unwrap_or_default();
                    Control::Plan(PlanDo::Show(nth))
                }
                crate::HostKey::Plan(key) if free => match self.plan_key(key) {
                    Some(what) => Control::Plan(what),
                    None => continue,
                },
                crate::HostKey::Enter if free => match self.plan_enter() {
                    Some(what) => Control::Plan(what),
                    None => continue,
                },
                crate::HostKey::LookAgain(nth) if free && !self.drafting() => {
                    Control::LookAgain(nth)
                }
                crate::HostKey::KeepView(nth) if free => Control::KeepView(nth),
                _ => continue,
            };
            clicks.push(control);
        }
        if poll.keys.contains(&crate::HostKey::Panels) && !self.file && !self.briefing && !menu {
            clicks.push(Control::Panels);
        }
        // The wheel turns the pages of an open sheet of news.
        let turned = position.is_some_and(|(x, y)| {
            let sheet = self.news_rect();
            now.wheel != 0.0 && !self.file && sheet.is_some_and(|sheet| sheet.contains(x, y))
        });
        if turned {
            clicks.push(Control::NewsScroll(if now.wheel > 0.0 { -3 } else { 3 }));
        } else if let Some((x, y)) = position.filter(|_| now.wheel != 0.0 && !self.file) {
            // And those of the cargo's sheets and of the table over the pane.
            let over = |rect: Option<Rect>| rect.is_some_and(|rect| rect.contains(x, y));
            let by = if now.wheel > 0.0 { -2 } else { 2 };
            if over(self.cargo_desk_rect()) {
                clicks.push(Control::CargoScroll(by));
            } else if over(self.bank_rect()) {
                clicks.push(Control::BankScroll(by.signum()));
            } else if over(self.log_rect()) {
                clicks.push(Control::LogScroll(2 * by.signum()));
            } else if self.plan_bar().is_some() && over(self.plan_rect()) {
                clicks.push(Control::Plan(PlanDo::Scroll(by)));
            } else if over(self.cargo_rect()) {
                clicks.push(Control::TableScroll(by));
            } else if !menu && !self.bare && self.showing().is_list() && over(self.rows_rect()) {
                clicks.push(Control::Scroll(by));
            }
        }
        // The world sees nothing of a gesture that began on the chrome,
        // the poll that ends it included.
        let captured = self.captured;
        if !held {
            self.captured = false;
            self.pressed = None;
            self.rolling = None;
            self.on_town = false;
        }
        let over_control = match over {
            Some(Region::Control(control)) => Some(control),
            _ => None,
        };
        self.on_radar = over == Some(Region::Overview);
        self.hover = if self.captured {
            match self.pressed {
                Some(Region::Control(control)) => Some(control),
                _ => None,
            }
        } else if held {
            None
        } else {
            over_control
        };
        self.previous = PointerState { wheel: 0.0, ..now };

        let pointer = if captured || self.file || (over.is_some() && !held && !was_held) {
            // The strip and the sheets stand over the world's lower edge
            // and its middle: under them there is no world to point at.
            PointerState::default()
        } else if over.is_some() {
            // A world gesture over the chrome is a drag: it moves on, its
            // wheel is the chrome's, and it is released off the frame, so
            // that it never ends as a click.
            let released = Some((-1.0, -1.0));
            let moved = now
                .position
                .map(|(x, y)| (x - self.viewport.x as f32, y - self.viewport.y as f32));
            PointerState {
                position: if held { moved } else { released },
                wheel: 0.0,
                ..now
            }
        } else {
            PointerState {
                position: now
                    .position
                    .map(|(x, y)| (x - self.viewport.x as f32, y - self.viewport.y as f32)),
                primary: now.primary,
                middle: now.middle,
                secondary: now.secondary,
                wheel: now.wheel,
            }
        };
        Routed {
            world: Poll {
                pointer,
                // The world hears nothing while the menu is open.
                keys: match menu {
                    true => Vec::new(),
                    false => poll.keys.clone(),
                },
                t_ms: poll.t_ms,
            },
            clicks,
            overview,
        }
    }
}

/// The radar's water, and its land at its lowest and highest.
const MAP_WATER: Rgb = [42, 62, 110];
const MAP_LOW: Rgb = [48, 78, 40];
const MAP_HIGH: Rgb = [150, 146, 104];

/// A border between two territories (declared).
const MAP_BORDER: Rgb = [214, 200, 156];

/// How the maps colour the ground: water, and land shaded from its lowest
/// to its highest point, in whole numbers.
struct Shade {
    low: i64,
    span: i64,
}

impl Shade {
    fn of(terrain: &TerrainLayer) -> Shade {
        let (low, high) = terrain
            .heights
            .iter()
            .zip(&terrain.water)
            .filter(|(_, water)| !**water)
            .map(|(height, _)| *height)
            .fold((i64::MAX, i64::MIN), |(low, high), height| {
                (low.min(height), high.max(height))
            });
        if low > high {
            Shade { low: 0, span: 1 }
        } else {
            Shade {
                low,
                span: (high - low).max(1),
            }
        }
    }

    fn at(&self, terrain: &TerrainLayer, row: usize, col: usize) -> Rgb {
        let index = row * terrain.cols + col;
        let height = match (terrain.water.get(index), terrain.heights.get(index)) {
            (Some(false), Some(height)) => *height,
            _ => return MAP_WATER,
        };
        let t = (height - self.low).clamp(0, self.span);
        [0, 1, 2].map(|channel| {
            let (from, to) = (i64::from(MAP_LOW[channel]), i64::from(MAP_HIGH[channel]));
            (from + (to - from) * t / self.span) as u8
        })
    }
}

/// The whole terrain as a small picture, north up: larger rows are farther
/// north.
fn thumbnail(terrain: &TerrainLayer, width: i64, height: i64) -> Vec<Rgb> {
    let (rows, cols) = (terrain.rows as i64, terrain.cols as i64);
    let shade = Shade::of(terrain);
    let mut pixels = Vec::with_capacity((width * height) as usize);
    for py in 0..height {
        let row = rows - 1 - py * (rows - 1) / (height - 1).max(1);
        for px in 0..width {
            let col = px * (cols - 1) / (width - 1).max(1);
            pixels.push(shade.at(terrain, row as usize, col as usize));
        }
    }
    pixels
}

#[cfg(test)]
mod tests;
