//! The other companies of a map in a running game (#429, `docs/evidence/rivals-v1.md`).
//!
//! Each has what the player's company has: track, stations, trains, books, rights, and what
//! was counted of its hauls. To run one the session puts that in the place of the player's
//! ([`Session::sit`]), so that every rule is the one the player's trains and money go by,
//! and puts it back. The goods, the towns, the economy and the events are the same for all.
//!
//! What a rival decides is [`crate::rivals`]'s and [`Finance::rivals_month`]'s.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::Arc;

use rt3_kit::companies::{Finance, Holders, YEARS_OF_LOSS};
use rt3_kit::events::kind::{scope, Action, Measure, Period, TrackOwner};
use rt3_kit::events::scenario::Operation;
use rt3_kit::typed::Power;

use super::builders::{Lines, Plans};
use super::events::Happenings;
use super::fleet::{Fleet, Rails, STANDING_DWELL};
use super::industry::Industry;
use super::money::{balance, write_state, Money};
use super::pull::Pulling;
use super::shared::Asked;
use super::takedown::Kept;
use super::{
    way, Aside, Assets, BuiltStation, ClearedRoute, Company, Consist, Network, ScenarioDate,
    Session, TrackSite, TrainStatus, TripReceipt,
};
use crate::bridge::PIECE;
use crate::builders::Served;
use crate::carriage::Counts;
use crate::effects::Whose;
use crate::freight::CELL_UNITS;
use crate::level;
use crate::market::{Effects, Offer};
use crate::money::{Opening, Purse};
use crate::rivals::{self as rules, Fate, Looks, Supply, Ways};
use crate::rng::SplitMix64;
use crate::rules::{Change, Party, Question};
use crate::standing::{Building, Count, Line, Railway, Railways};
use crate::territory::Way;
use crate::track::{distance, WorldPoint};

mod chair;
mod mergers;
mod shares;

pub use chair::ChairOutlook;
use chair::Chairs;
pub(super) use mergers::HandedLine;
pub use mergers::{Outlook, Vote};
use shares::Stakes;
pub use shares::{ShareDeals, Wealth};

/// The rivals' own stream of random numbers, beside those of the seed.
const DRAWS: u64 = 0x7269_7661_6c73_0429;
/// How far the ids of one company's stations are from those of the next.
pub(super) const STATION_IDS: usize = 1_000_000;
/// The player's number among the players, as the map's first.
pub(super) const PLAYER: i32 = 1;
/// A cargo worth less than this is no reason to keep an old train, in dollars
/// (`0x005c8950`).
const POOR: f64 = 30_000.0;

/// The other companies of a game: the boot input and the state that follows from it.
#[derive(Debug, Clone)]
pub(super) struct Rivals {
    pub start: Arc<rules::Rivals>,
    pub all: Vec<Rival>,
    /// The players no person plays who run no company.
    pub lone: Vec<Lone>,
    /// What stands of the others' railways, those of companies that ended among them.
    pub railways: Vec<Railway>,
    /// How often one of those changed since the game began. A view: a client that draws them
    /// looks at it.
    pub changes: usize,
    /// Shares of companies that others run, in a game where everybody deals in them.
    pub stakes: Stakes,
    /// How those vote who are offered a merger.
    votes: SplitMix64,
    /// The month in which the last offer was voted down.
    refused: Option<u32>,
    /// The player's chair, where they asked for another's.
    chairs: Chairs,
    /// The votes there were. A view, not in the digest.
    held: Vec<Vote>,
    /// Shares that brokers sold or bought back for players no person plays, and those they
    /// bought back because the public had too few. A view, not in the digest.
    brokers: [i64; 2],
}

/// How a company comes to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// Its creditors wound it up.
    Failed,
    /// An event of the map did.
    ByEvent,
    /// Another company bought it.
    Bought,
}

/// A player no person plays, without a company: they keep what they have.
#[derive(Debug, Clone)]
pub(super) struct Lone {
    pub id: i32,
    pub cash: i64,
    held: Vec<(u32, i64)>,
    /// When they would found a company next, in a game where they do.
    pub plans: Plans,
}

/// A company that no person runs.
#[derive(Debug, Clone)]
pub(super) struct Rival {
    pub id: u32,
    pub name: String,
    /// The player who runs it, and their name.
    pub chairman: Option<(i32, String)>,
    /// What it has, or what the player has while it is worked on.
    pub seat: Seat,
    /// `None` only while it is worked on.
    guest: Option<Box<Guest>>,
    /// What it owned when it was worked on last.
    assets: Assets,
    pub ended: Option<ScenarioDate>,
    /// The player's company bought it, or what was left of it.
    pub bought: bool,
}

impl Rival {
    /// Moves it between the rows of the level of difficulty.
    pub fn lean_on(&mut self, to: impl FnOnce(f64) -> f64) {
        if let Some(guest) = &mut self.guest {
            guest.leans = to(guest.leans);
        }
    }
}

/// A company as it begins, before it has a place of its own.
#[derive(Debug, Clone)]
pub(super) struct Newcomer {
    pub id: u32,
    pub name: String,
    pub books: Finance,
    /// The number, the name and the character of who runs it.
    pub chairman: Option<(u32, String, u8)>,
    /// The chairman's own cash and shares of it, and those that other players hold.
    pub cash: i64,
    pub own_shares: i64,
    pub others_shares: i64,
    /// Where it stands between the rows of the level ([`crate::level`]).
    pub leans: f64,
}

impl Newcomer {
    fn of_the_map(map: &rt3_kit::rivals::Rivals, company: &rt3_kit::rivals::Company) -> Newcomer {
        let chairman = company.chairman;
        let chairman = chairman.and_then(|id| map.players.iter().find(|one| one.id == id));
        let holds = |one: &rt3_kit::rivals::Rival| -> i64 {
            let held = one.held.iter().filter(|(id, _)| *id == company.id);
            held.map(|(_, shares)| (*shares).max(0)).sum()
        };
        let (own, all) = (chairman.map_or(0, holds), map.players.iter().map(holds));
        Newcomer {
            id: company.id,
            name: company.name.clone(),
            books: company.books.clone(),
            chairman: chairman.map(|one| (one.id, one.name.clone(), one.character)),
            cash: chairman.map_or(0, |one| one.cash),
            own_shares: own,
            others_shares: all.sum::<i64>() - own,
            leans: f64::from(company.leans),
        }
    }
}

/// What a company has that the player's company has too.
#[derive(Debug, Clone)]
pub(super) struct Seat {
    pub company: Company,
    pub network: Network,
    pub stations: Vec<BuiltStation>,
    live_site: TrackSite,
    pub fleet: Option<Fleet>,
    last_train: usize,
    receipts: Vec<TripReceipt>,
    cleared: Vec<ClearedRoute>,
    kept: Option<Box<Kept>>,
    aside: Aside,
    pulling: Option<Box<Pulling>>,
    money: Option<Box<Money>>,
    standing: Option<Arc<Railways>>,
    /// Nobody but the player buys companies, so it is `None` but while the player's is here.
    pub grown: Option<Arc<Railway>>,
    access: Vec<bool>,
    industry: Option<Box<Industry>>,
    counts: Counts,
    track_left: Option<usize>,
    without: [usize; 2],
}

/// What only a rival has: how it thinks.
#[derive(Debug, Clone)]
pub(super) struct Guest {
    id: u32,
    /// Which thousand thousands its stations have their ids from: its number, or none for the
    /// company the player ran first.
    pub(super) numbers: usize,
    pub whose: Whose,
    pub(super) industry_character: Option<u8>,
    pub(super) industry_look: Option<ScenarioDate>,
    /// The ways between its stations. They follow from its track.
    pub ways: Ways,
    /// The stations a train of its has come to.
    visited: BTreeSet<usize>,
    /// Shares of it that others than its chairman hold.
    held: i64,
    patience: f64,
    /// Whether its books tell the stations that stood on the map from those it built.
    exact: bool,
    /// How far it is from a person's row of the level to the computers'.
    pub(super) leans: f64,
    bars: rt3_kit::rivals::Bars,
    pub draws: SplitMix64,
    /// What it means to build, in a game where rivals do.
    pub plans: Option<Lines>,
    /// Whether its trains are served at its own towers and sheds, and not at its stations.
    pub served_apart: bool,
    /// The railways of all others and the player's own, and who serves the towns, while it
    /// looks for a line.
    pub around: Vec<Railway>,
    pub served: Vec<Served>,
}

impl Guest {
    /// The railways that are not its own, while it looks for a line.
    pub fn others(&self) -> &[Railway] {
        &self.around
    }
}

/// Something that happened to another company, which the player is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompanyNews {
    /// It went bankrupt and goes on with half its bonds and no cash.
    Bankrupt { company: u32 },
    /// It is wound up: by its creditors, or by an event of the map.
    Ended { company: u32, failed: bool },
    /// Its chairman founded it, and its first line joins two towns, by their places among
    /// [`Session::places`].
    Founded { company: u32, towns: [usize; 2] },
    /// It opened a line from a town it served to another.
    Opened { company: u32, towns: [usize; 2] },
    /// Its shareholders voted on the player's offer of so much a share. Where they were for
    /// it the company is the player's. How the vote went is at this place of
    /// [`Session::votes`].
    Voted {
        company: u32,
        price: i64,
        carried: bool,
        vote: usize,
    },
    /// The player's company bought for so much what was left of it.
    Salvaged { company: u32, price: i64 },
}

/// Another company as the player may see it. The original shows the books of every company.
#[derive(Debug, Clone)]
pub struct RivalView<'a> {
    pub id: u32,
    pub name: &'a str,
    /// The number of the player who runs it, and their name.
    pub player: Option<i32>,
    /// Their character, by its number: nought where they have none.
    pub character: Option<u8>,
    pub chairman: Option<&'a str>,
    /// When it was wound up. What it built still stands.
    pub ended: Option<ScenarioDate>,
    /// The original save already held it as an inactive company.
    pub inactive_at_import: bool,
    /// The last turn on which the company looked for an industry.
    pub industry_look: Option<ScenarioDate>,
    pub trains: Vec<TrainStatus<'a>>,
    pub stations: &'a [BuiltStation],
    /// Its miles of line: two pieces to one, a double one once.
    pub miles: usize,
    /// Its books as they stand now.
    pub books: Finance,
    /// What a share costs now; 0 for one that was wound up.
    pub share_price: i64,
    /// Loads it has hauled this year.
    pub loads: f64,
    /// The player's company bought it, or what was left of it.
    pub bought: bool,
}

impl Rivals {
    pub fn railways(&self) -> &[Railway] {
        &self.railways
    }

    /// The number of the player's company.
    pub(super) fn own(&self) -> i32 {
        let own = self.chairs.own.unwrap_or(self.start.map.player_company);
        own as i32
    }

    /// How many there ever were.
    pub(super) fn count(&self) -> usize {
        self.all.len()
    }

    /// What everybody sees of a rival's railway from now on.
    pub(super) fn show(&mut self, index: usize, lines: Vec<Line>, buildings: Vec<Building>) {
        self.changes += 1;
        let one = &self.all[index];
        let known = self.railways.iter().position(|had| had.company == one.id);
        let at = known.unwrap_or_else(|| {
            self.railways.push(Railway {
                company: one.id,
                name: one.name.clone(),
                ..Railway::default()
            });
            self.railways.len() - 1
        });
        let railway = &mut self.railways[at];
        (railway.lines, railway.buildings) = (lines, buildings);
    }

    pub fn place(&self, company: i32) -> Option<usize> {
        let same = |one: &Rival| one.id as i32 == company && one.ended.is_none();
        self.all.iter().position(same)
    }
}

impl Rival {
    fn purse(&self) -> Option<&Purse> {
        self.seat.money.as_deref().map(Money::purse)
    }

    /// Its books with what it has now.
    pub fn books(&self) -> Option<Finance> {
        let mut books = self.seat.money.as_deref()?.books().clone();
        let assets = Assets {
            cash: self.seat.company.cash,
            ..self.assets
        };
        balance(&mut books, &assets);
        Some(books)
    }

    /// What it means to build.
    pub fn plans(&self) -> Option<&Lines> {
        self.guest.as_deref()?.plans.as_ref()
    }

    /// Its stations that have a way to another one.
    pub fn joined(&self) -> BTreeSet<usize> {
        let ways = self.guest.iter().flat_map(|guest| guest.ways.joined());
        ways.collect()
    }

    fn rails(&self) -> Rails<'_> {
        Rails {
            chain: &[],
            network: &self.seat.network,
            attachments: &[],
            stations: &self.seat.stations,
        }
    }

    pub fn whose(&self) -> Whose {
        Whose {
            company: self.id as i32,
            player: self.chairman.as_ref().map_or(0, |(id, _)| *id),
        }
    }
}

impl Rivals {
    /// Nobody yet, of those that a game begins with.
    fn of(start: rules::Rivals, seed: u64) -> Rivals {
        Rivals {
            start: Arc::new(start),
            all: Vec::new(),
            lone: Vec::new(),
            railways: Vec::new(),
            changes: 0,
            stakes: Stakes::default(),
            brokers: [0; 2],
            votes: SplitMix64::new(seed),
            chairs: Chairs::begin(seed),
            refused: None,
            held: Vec::new(),
        }
    }
}

impl Session {
    /// Makes room for other companies in a game that began without: the one that the player
    /// leaves is the first.
    pub(super) fn know_others(&mut self) {
        if self.rivals.is_none() {
            let start = rules::Rivals::nobody(self.own_party().id as u32);
            self.rivals = Some(Box::new(Rivals::of(start, self.rules.seed)));
        }
    }

    /// Lets the other companies of the map do business, a boot input: in a game with bonds
    /// and shares, before any order, or `None`.
    pub fn with_rivals(mut self, rivals: rules::Rivals) -> Option<Session> {
        if self.money.is_none() || self.fleet.is_none() || self.carriage.is_none() {
            return None;
        }
        if !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.rivals = Some(Box::new(Rivals::of(rivals, 0)));
        self.boot_digest.take();
        self.outcome = super::Outcome::Pending;
        self.start_rules();
        Some(self)
    }

    /// Whether other companies do business in this game.
    pub fn has_rivals(&self) -> bool {
        self.rivals.is_some()
    }

    /// Whether others found companies and lay lines in this game.
    pub fn rivals_build(&self) -> bool {
        let rivals = self.rivals.as_ref();
        rivals.is_some_and(|rivals| rivals.start.build() && !rivals.start.map.building.barred)
    }

    /// How often other companies changed what stands on the map since the game began.
    pub fn changes_by_others(&self) -> usize {
        self.rivals.as_ref().map_or(0, |rivals| rivals.changes)
    }

    /// The other companies, by their numbers, those that were wound up among them; one that
    /// an event of the start wound up and that has no track is not told of.
    pub fn rivals(&self) -> Vec<RivalView<'_>> {
        let Some(rivals) = &self.rivals else {
            return Vec::new();
        };
        let begin = self.start.map(|start| ScenarioDate {
            year: start.year,
            month: 1,
        });
        let told = |one: &&Rival| {
            let never = one.ended.is_some() && one.ended == begin;
            self.saved_calendar.is_some() || !never || !one.seat.network.paths().is_empty()
        };
        let all = rivals.all.iter().filter(told);
        all.filter_map(|one| self.view(one)).collect()
    }

    fn view<'a>(&'a self, one: &'a Rival) -> Option<RivalView<'a>> {
        let mut books = one.books()?;
        let price = books.computed_share_price(&self.market_for(one)?);
        let trains = one.seat.fleet.as_ref();
        let carriage = self.carriage.as_ref()?;
        carriage.count_into(&mut books, Some(&one.seat.counts));
        Some(RivalView {
            id: one.id,
            name: &one.name,
            player: one.chairman.as_ref().map(|(player, _)| *player),
            character: one
                .guest
                .as_ref()
                .and_then(|guest| guest.industry_character),
            chairman: one.chairman.as_ref().map(|(_, name)| name.as_str()),
            ended: one.ended,
            inactive_at_import: self.saved_calendar.is_some_and(|_| {
                self.rivals.as_ref().is_some_and(|rivals| {
                    rivals
                        .start
                        .map
                        .gone
                        .iter()
                        .any(|company| company.id == one.id)
                })
            }),
            industry_look: one.guest.as_deref().and_then(|guest| guest.industry_look),
            trains: trains.map_or_else(Vec::new, Fleet::statuses),
            stations: &one.seat.stations,
            miles: self.rivals_count(one).pieces.div_ceil(2),
            share_price: match one.ended {
                None => price.unwrap_or(0.0) as i64,
                Some(_) => 0,
            },
            loads: carriage
                .hauled_of(&one.seat.counts, None, None, true)
                .unwrap_or(0.0),
            bought: one.bought,
            books,
        })
    }

    /// The trains of other companies as they are now, with the number of each's company.
    pub fn rivals_trains(&self) -> Vec<(u32, TrainStatus<'_>)> {
        let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
        let of = |one| -> Vec<(u32, TrainStatus<'_>)> {
            let one: &Rival = one;
            let trains = one
                .seat
                .fleet
                .as_ref()
                .map_or_else(Vec::new, Fleet::statuses);
            trains.into_iter().map(|train| (one.id, train)).collect()
        };
        rivals.flat_map(of).collect()
    }

    /// Where a way of a rival's has two tracks, as [`Session::two_tracks_on`] has it of the
    /// player's.
    pub fn two_tracks_of(
        &self,
        company: u32,
        way: &crate::movement::Path,
        from: f64,
        to: f64,
    ) -> Vec<[f64; 2]> {
        let mut rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
        let one = rivals.find(|one| one.id == company);
        let fleet = one.and_then(|one| one.seat.fleet.as_ref());
        fleet.map_or_else(Vec::new, |fleet| fleet.two_tracks_on(way, from, to))
    }

    /// What a train of another company carries, by cargo.
    pub fn aboard_of(&self, company: u32, train: usize) -> Vec<crate::carriage::CargoLine> {
        let one = self.rivals.iter().flat_map(|rivals| &rivals.all);
        let fleet = one
            .filter(|one| one.id == company)
            .find_map(|one| one.seat.fleet.as_ref());
        let (Some(fleet), Some(carriage)) = (fleet, &self.carriage) else {
            return Vec::new();
        };
        let aboard = fleet.aboard(train);
        aboard.map_or_else(Vec::new, |aboard| carriage.cargo_of(aboard))
    }

    /// The pieces of its track, as it stands now.
    fn rivals_count(&self, one: &Rival) -> Count {
        let mut railways = self.others().iter();
        let own = railways.find(|railway| railway.company == one.id);
        own.map_or_else(Count::default, Railway::count)
    }

    /// What share prices and rates hang on beside a rival, now.
    fn market_for(&self, one: &Rival) -> Option<rt3_kit::companies::Market> {
        Some(self.market_of(Some(one.whose()), self.date()?, self.day()))
    }

    // ---- taking another's place ------------------------------------------

    fn change_seats(&mut self, seat: &mut Seat) {
        use std::mem::swap;
        swap(&mut self.player, &mut seat.company);
        swap(&mut self.network, &mut seat.network);
        swap(&mut self.stations, &mut seat.stations);
        swap(&mut self.live_site, &mut seat.live_site);
        swap(&mut self.fleet, &mut seat.fleet);
        swap(&mut self.player_train_id, &mut seat.last_train);
        swap(&mut self.receipts, &mut seat.receipts);
        swap(&mut self.cleared, &mut seat.cleared);
        swap(&mut self.kept, &mut seat.kept);
        swap(&mut self.aside, &mut seat.aside);
        swap(&mut self.pulling, &mut seat.pulling);
        swap(&mut self.money, &mut seat.money);
        swap(&mut self.standing, &mut seat.standing);
        swap(&mut self.grown, &mut seat.grown);
        swap(&mut self.industry, &mut seat.industry);
        swap(&mut self.track_left, &mut seat.track_left);
        swap(&mut self.without_way, &mut seat.without[0]);
        swap(&mut self.without_works, &mut seat.without[1]);
        if let Some(land) = &mut self.land {
            swap(&mut land.access, &mut seat.access);
        }
        if let Some(carriage) = &mut self.carriage {
            carriage.count_for(&mut seat.counts);
        }
    }

    /// Does something with a rival in the place of the player's company.
    pub(super) fn sit<R>(&mut self, one: &mut Rival, work: impl FnOnce(&mut Session) -> R) -> R {
        self.change_seats(&mut one.seat);
        let look = |session: &mut Session, whose| {
            let events = session.events.as_mut();
            events.map(|events: &mut Box<Happenings>| events.standing.look_at(whose))
        };
        let before = look(self, one.whose());
        self.guest = one.guest.take();
        self.pay_by_level();
        let done = work(self);
        // Which of its stations stood on the map hangs on whose place it is. Before the third
        // version they were taken for built ones, and their price for track's.
        let exact = self.guest.as_ref().is_some_and(|guest| guest.exact);
        let assets = exact.then(|| self.assets());
        one.guest = self.guest.take();
        one.assets = assets.unwrap_or_else(|| self.assets());
        if let Some(before) = before {
            look(self, before);
        }
        self.change_seats(&mut one.seat);
        self.pay_by_level();
        done
    }

    /// The same with the rival at a place of the list. `None` for one that has ended.
    pub(super) fn as_rival<R>(
        &mut self,
        index: usize,
        work: impl FnOnce(&mut Session) -> R,
    ) -> Option<R> {
        let mut rivals = self.rivals.take()?;
        let one = rivals.all.get_mut(index).filter(|one| one.ended.is_none());
        let done = one.map(|one| self.sit(one, work));
        self.rivals = Some(rivals);
        done
    }

    /// The same with one that was wound up too: what it built still stands.
    pub(super) fn as_any_rival<R>(
        &mut self,
        index: usize,
        work: impl FnOnce(&mut Session) -> R,
    ) -> Option<R> {
        let mut rivals = self.rivals.take()?;
        let one = rivals.all.get_mut(index);
        let done = one.map(|one| self.sit(one, work));
        self.rivals = Some(rivals);
        done
    }

    /// Does something with each rival in turn.
    pub(super) fn each_rival(&mut self, mut work: impl FnMut(&mut Session)) {
        let count = self.rivals.as_ref().map_or(0, |rivals| rivals.all.len());
        for index in 0..count {
            self.as_rival(index, &mut work);
        }
    }

    pub(super) fn rivals_have_industry(&self) -> bool {
        self.rivals.as_ref().is_some_and(|rivals| {
            // In a game where others buy none they have no list of them, but a company that the
            // player ran has.
            let mut lists = rivals.all.iter().map(|one| one.seat.industry.as_deref());
            lists.any(|list| list.is_some_and(Industry::has_owned))
        })
    }

    pub(super) fn pay_rival_industry(&mut self, company: u32, earned: f64) {
        if let Some(index) = self
            .rivals
            .as_ref()
            .and_then(|rivals| rivals.place(company as i32))
        {
            self.as_rival(index, |session| session.note_industry_profits(earned));
        }
    }

    // ---- the beginning ---------------------------------------------------

    /// The rivals before the first event: each with its railway, its trains and its books
    /// as the map has them.
    pub(super) fn restart_rivals(&mut self) {
        let Some(before) = self.rivals.take() else {
            return;
        };
        let start = before.start;
        let own = Whose {
            company: start.map.player_company as i32,
            player: PLAYER,
        };
        if let Some(events) = &mut self.events {
            events.standing.look_at(own);
        }
        let railways = self
            .railways()
            .map_or_else(Vec::new, |all| all.others.clone());
        let year = self.start.map_or(0, |start| start.year);
        let mut all = Vec::with_capacity(start.map.companies.len());
        // What is left of others can be bought where companies can.
        let gone = start.map.gone.iter().filter(|_| start.deal());
        let begin = self.date();
        for company in start.map.companies.iter().chain(gone) {
            let found = railways.iter().find(|one| one.company == company.id);
            let mut railway = found.cloned().unwrap_or_default();
            railway.stands_at(&company.books);
            let mut of_the_map = Newcomer::of_the_map(&start.map, company);
            if self.saved_calendar.is_none() {
                of_the_map.leans = level::without_a_person(of_the_map.leans);
            }
            let mut one = self.rival(&start, of_the_map, year, railway);
            self.sit(&mut one, |session| {
                if let Some(own) = session.standing.clone().and_then(|all| all.own.clone()) {
                    session.stand_own(&own);
                    session.know_ways();
                }
            });
            one.ended = begin.filter(|_| !company.books.active);
            all.push(one);
        }
        let runs = |id: u32| {
            let mut companies = start.map.companies.iter();
            companies.any(|one| one.chairman == Some(id))
        };
        let lone = start.map.players.iter().filter(|one| !runs(one.id));
        let lone = lone.map(|one| Lone {
            id: one.id as i32,
            cash: one.cash,
            held: match start.deal() {
                true => Vec::new(),
                false => one.held.clone(),
            },
            plans: Plans::begin(self.rules.seed, one.id),
        });
        let lone = lone.collect();
        let mut stakes = Stakes::default();
        let shorts = self.sells_short_by_its_rules();
        for (company, shares) in start.map.yours.iter().filter(|_| shorts && start.deal()) {
            stakes.add(PLAYER, *company, *shares);
        }
        for one in start.map.players.iter().filter(|_| start.deal()) {
            let mut companies = start.map.companies.iter();
            let runs = companies.find(|company| company.chairman == Some(one.id));
            for (company, shares) in &one.held {
                let goes_on = start.map.gone.iter().all(|gone| gone.id != *company);
                let kept = shorts || *shares > 0;
                if kept && goes_on && runs.is_none_or(|runs| runs.id != *company) {
                    stakes.add(one.id as i32, *company, *shares);
                }
            }
        }
        let mut rivals = Rivals {
            lone,
            all,
            railways,
            changes: 0,
            stakes,
            votes: SplitMix64::new(self.rules.seed ^ mergers::DRAWS),
            chairs: Chairs::begin(self.rules.seed),
            refused: None,
            held: Vec::new(),
            brokers: [0; 2],
            start,
        };
        if rivals.start.deal() {
            rivals.count_holders();
        }
        self.rivals = Some(Box::new(rivals));
        self.count_track();
    }

    /// A company that takes its place beside the others in a year.
    pub(super) fn rival(
        &self,
        start: &rules::Rivals,
        one: Newcomer,
        year: u32,
        railway: Railway,
    ) -> Rival {
        let seed = self.rules.seed ^ (u64::from(one.id) << 32);
        let buys_industry = one.books.active && start.buys_industry();
        let territories = one.books.territories.clone();
        let before = self.before(&one.books);
        let earned = before.as_ref().map_or([0.0; 2], |before| before.earned);
        let left = before.as_ref().map(|before| before.track_left);
        let (counted, held) = before.map(|one| (one.counts, one.access)).unzip();
        let mut one = one;
        if self.keeps_what_stood() {
            one.books.leave_the_effects();
        }
        let opening = Opening {
            cash: one.cash,
            company: Some((one.books, one.own_shares)),
            railway: true,
            bars: self.bars().unwrap_or_default(),
        };
        let version = self.money.as_deref().map_or(1, Money::version);
        let money = if self.saved_calendar.is_some() && self.tick == 0 {
            Money::from_save(version, opening, year as u16, seed)
        } else {
            Money::begin(version, opening, year as u16, seed)
        };
        // It may go wherever anybody may from the first day, and where the map lets it.
        let access = self.land.as_ref().map_or_else(Vec::new, |land| {
            if let Some(held) = held {
                return held;
            }
            let mut access = land.map.at_the_founding();
            for (held, account) in access.iter_mut().zip(&territories) {
                *held |= account.access;
            }
            access
        });
        let pulling = self.pulling.as_ref();
        let counts = self.carriage.as_ref();
        let whose = Whose {
            company: one.id as i32,
            player: one.chairman.as_ref().map_or(0, |(id, _, _)| *id as i32),
        };
        let character = one.chairman.as_ref().map(|(_, _, character)| *character);
        let limited = start.build() && self.track_left.is_some();
        Rival {
            id: one.id,
            seat: Seat {
                company: Company::new(&one.name, money.books().cash()),
                network: Network::default(),
                stations: Vec::new(),
                live_site: TrackSite::default(),
                fleet: self.fleet.as_ref().map(|own| Fleet::of(own.version())),
                last_train: 0,
                receipts: Vec::new(),
                cleared: Vec::new(),
                kept: None,
                aside: Aside::default(),
                pulling: pulling.map(|one| Box::new(one.restarted(seed))),
                money: Some(Box::new(money)),
                standing: (!railway.is_empty()).then(|| {
                    Arc::new(Railways {
                        own: Some(railway),
                        ..Railways::default()
                    })
                }),
                grown: None,
                access,
                industry: self
                    .industry
                    .as_deref()
                    .filter(|_| buys_industry)
                    .map(|one| one.for_rival(earned)),
                counts: counted
                    .or_else(|| counts.map(|one| one.no_counts()))
                    .unwrap_or_default(),
                track_left: left
                    .unwrap_or_else(|| limited.then_some(super::double::AT_THE_FOUNDING)),
                without: [0; 2],
            },
            name: one.name,
            chairman: one.chairman.map(|(id, name, _)| (id as i32, name)),
            guest: Some(Box::new(Guest {
                held: one.others_shares,
                ..self.a_guest(start, whose, character, one.leans)
            })),
            assets: Assets::default(),
            ended: None,
            bought: false,
        }
    }

    /// What a company has that no person runs, before it has a way or a train.
    fn a_guest(
        &self,
        start: &rules::Rivals,
        whose: Whose,
        character: Option<u8>,
        leans: f64,
    ) -> Guest {
        let id = whose.company as u32;
        let seed = self.rules.seed ^ (u64::from(id) << 32);
        Guest {
            id,
            numbers: id as usize,
            whose,
            industry_character: character,
            industry_look: None,
            ways: Ways::default(),
            visited: BTreeSet::new(),
            held: 0,
            patience: rules::patience(character),
            exact: start.deal(),
            leans,
            bars: start.map.bars,
            draws: SplitMix64::new(seed ^ DRAWS),
            plans: start.build().then(|| Lines::of(character)),
            served_apart: self.serviced && start.are_served(),
            around: Vec::new(),
            served: Vec::new(),
        }
    }

    /// Finds the ways between the stations of the company whose place it is.
    pub(super) fn know_ways(&mut self) {
        let rails = self.rails();
        let chains = rails.chains();
        let places = rails.places(&chains);
        let roads: Vec<_> = chains.iter().map(|chain| chain.roads()).collect();
        let length = |from: &super::StationPlace, to: &super::StationPlace| {
            if from.chain != to.chain {
                return None;
            }
            let chain = &chains[from.chain];
            let way = chain.way_over(&roads[from.chain], from.point, to.point)?;
            let at = |index: usize| chain.points[index].1;
            let legs = way.windows(2).map(|leg| distance(at(leg[0]), at(leg[1])));
            Some(legs.sum::<f64>() / PIECE).filter(|pieces| *pieces > 0.0)
        };
        let stands = |place: &super::StationPlace| {
            let mut stations = self.stations.iter();
            stations.find(|one| one.id == place.station).map(|s| s.at)
        };
        let apart = match places.as_slice() {
            [first, second, ..] => stands(first).zip(stands(second)),
            _ => None,
        };
        let ways = Ways {
            stations: places.iter().map(|place| place.station).collect(),
            pieces: places
                .iter()
                .map(|from| places.iter().map(|to| length(from, to)).collect())
                .collect(),
            apart: apart.map_or(0.0, |(a, b)| distance(a, b) / CELL_UNITS),
        };
        if let Some(guest) = &mut self.guest {
            guest.ways = ways;
        }
    }

    // ---- a tick ----------------------------------------------------------

    /// Runs the rivals' trains for a tick, after the player's.
    pub(super) fn step_rivals(&mut self) {
        let count = self.rivals.as_ref().map_or(0, |rivals| rivals.all.len());
        for index in 0..count {
            let runs = self.rivals.as_ref().is_some_and(|rivals| {
                let fleet = rivals.all[index].seat.fleet.as_ref();
                fleet.is_some_and(|fleet| !fleet.is_empty())
            });
            if !runs {
                continue;
            }
            self.as_rival(index, |session| {
                session.step_fleet();
                let there = session.fleet.as_ref().map(|fleet| fleet.bound().1);
                if let Some(guest) = &mut session.guest {
                    guest.visited.extend(there.into_iter().flatten());
                }
            });
        }
    }

    /// What the stations of the company whose place it is have, and what goods gain between
    /// them.
    fn supply<'a>(&self, ways: &'a Ways) -> Option<Supply<'a>> {
        let freight = self.freight()?;
        let offers = ways.stations.iter().map(|id| freight.offers(*id));
        Some(Supply::new(ways, offers.collect(), self.present_year()))
    }

    pub(super) fn present_year(&self) -> i32 {
        self.date().map_or(0, |date| date.year as i32)
    }

    /// Where a train of a rival goes next from a station.
    pub(super) fn next_stop_for(
        &self,
        here: usize,
        bound: &BTreeMap<usize, usize>,
    ) -> Option<usize> {
        let guest = self.guest.as_deref()?;
        self.supply(&guest.ways)?.next(here, &guest.visited, bound)
    }

    /// The books of the rivals' year are closed.
    pub(super) fn end_rivals_year(&mut self) {
        let count = self.rivals.as_ref().map_or(0, |rivals| rivals.all.len());
        for index in 0..count {
            let into = self.as_rival(index, Session::end_year).unwrap_or(1);
            let company = self.rivals.as_ref().map_or(0, |all| all.all[index].id);
            self.split_stakes(company, into);
        }
    }

    // ---- a week and a month ----------------------------------------------

    /// Every company's trains are billed for a week.
    pub(super) fn bill_all_trains(&mut self) {
        self.bill_trains();
        self.each_rival(Session::bill_trains);
    }

    /// The charges of a month, as the player's company has them.
    pub(super) fn charge_rivals(&mut self, date: ScenarioDate) {
        let mut paid: Vec<(u32, f64)> = Vec::new();
        self.lean_rivals();
        self.each_rival(|session| {
            let share = session.charge_month(date);
            let company = session.guest.as_ref().map_or(0, |guest| guest.id);
            paid.push((company, share));
            // What nobody runs has no purse to pay a salary into.
            let nobody = session.guest.as_ref().is_some_and(|g| g.whose.player == 0);
            if let Some(money) = session.money.as_mut().filter(|_| nobody) {
                *money.purse_mut() = Purse::default();
            }
        });
        for (company, share) in paid {
            self.pay_holders(company, share);
        }
        // The cash of a chairman without a company earns interest, as the player's does.
        let prime = f64::from(self.market_on(date, 1).prime_rate);
        if let Some(rivals) = self.rivals.as_mut().filter(|all| all.start.build()) {
            for one in &mut rivals.lone {
                one.cash += Purse::of(one.cash, 0).interest(prime);
            }
        }
    }

    /// The year that ends is judged: a company that did badly for years is wound up by its
    /// creditors.
    pub(super) fn review_rivals(&mut self, date: ScenarioDate) {
        let count = self.rivals.as_ref().map_or(0, |rivals| rivals.all.len());
        for index in 0..count {
            let failed = self.as_rival(index, |session| {
                session.review_year(date);
                let guest = session.guest.as_deref()?;
                let chaired = guest.whose.player != 0;
                let years = session.books()?.failing_years(chaired, date.year as u16);
                let ends = years == YEARS_OF_LOSS[usize::from(chaired)];
                Some(ends && !guest.bars.winding_up)
            });
            if failed.flatten() == Some(true) {
                self.wind_up(index, date, End::Failed);
            }
        }
    }

    /// The rivals' own turn as a month has begun (`0x00406c10`): their trains, then their
    /// money.
    pub(super) fn rivals_turn(&mut self) {
        let Some(date) = self.date() else {
            return;
        };
        if self.deals_in_others() {
            self.players_deal();
        }
        let Some(rivals) = &self.rivals else { return };
        let (count, buys_industry) = (rivals.all.len(), rivals.start.buys_industry());
        for index in 0..count {
            let bankrupt = self.as_rival(index, |session| session.guests_turn(date, buys_industry));
            if bankrupt == Some(true) {
                let company = self.rivals.as_ref().map_or(0, |all| all.all[index].id);
                self.tell_company(CompanyNews::Bankrupt { company });
            }
        }
    }

    /// Replaces, retires, sends and buys trains, at what locomotives cost the company whose
    /// place it is. Whether it bought anything.
    pub(super) fn run_guests_trains(&mut self) -> bool {
        // The map's events can differ from one company to another.
        let events = self.events.as_ref().map(|events| &events.standing);
        let own = events.filter(|standing| !standing.is_empty());
        let own = own.map(Effects::of_standing);
        let change = |session: &mut Session, effects: Effects| {
            let trade = session.trade.as_mut();
            trade.map(|trade| std::mem::replace(&mut trade.effects, effects))
        };
        let before = own.and_then(|effects| change(self, effects));
        let bought = self.see_to_trains();
        if let Some(before) = before {
            change(self, before);
        }
        bought
    }

    /// Whether it went bankrupt.
    fn guests_turn(&mut self, date: ScenarioDate, buys_industry: bool) -> bool {
        let mut bought = self.run_guests_trains();
        if buys_industry {
            self.guest_industry_turn(date);
        }
        let Some(guest) = self.guest.as_deref_mut() else {
            return false;
        };
        // One that never builds is idle. Else it is after a turn that found nothing to build.
        let mut idle = true;
        if let Some(plans) = &mut guest.plans {
            bought |= std::mem::take(&mut plans.bought);
            idle = std::mem::take(&mut plans.idle);
        }
        let (held, chaired, patience) = (guest.held, guest.whose.player != 0, guest.patience);
        let bars = self.bars().unwrap_or_default();
        let market = self.market_on(date, 1);
        let deeds = self.with_books(|books, purse, _| {
            let holders = Holders {
                held: held + purse.shares,
                chaired,
                patience,
            };
            books.rivals_month(&market, &bars, holders, (bought, idle))
        });
        deeds.is_some_and(|deeds| deeds.bankrupt)
    }

    /// A number from one to another, by the rival's own stream.
    pub(super) fn guests_draw(&mut self, low: i32, high: i32) -> i32 {
        let guest = self.guest.as_mut();
        guest.map_or(low, |guest| guest.draws.between(low, high))
    }

    /// Replaces and retires old trains, sends those that stand without stops, and buys new
    /// ones (`0x00409950`). Whether it bought anything.
    fn see_to_trains(&mut self) -> bool {
        let Some(guest) = self.guest.as_deref() else {
            return false;
        };
        let (bars, ways) = (guest.bars, guest.ways.clone());
        let Some(supply) = self.supply(&ways) else {
            return false;
        };
        let wanted = supply.trains_wanted();
        if wanted == 0.0 {
            return false;
        }
        let (year, tick) = (self.present_year(), self.tick);
        let fleet = |session: &Session| -> Vec<(usize, i32, bool, bool)> {
            let (Some(fleet), Some(carriage)) = (&session.fleet, &session.carriage) else {
                return Vec::new();
            };
            let trains = fleet.statuses().into_iter().rev();
            let of = |train: TrainStatus| {
                let aboard = fleet.aboard(train.id)?;
                let age = year - train.haul?.bought;
                let poor = carriage.worth(aboard, tick) < POOR;
                Some((train.id, age, poor, train.route.is_some()))
            };
            trains.filter_map(of).collect()
        };
        let trains = fleet(self);
        let (mut count, mut gone, mut bought) = (trains.len(), 0, false);
        for (id, age, poor, _) in trains {
            match rules::fate((age, year), (count, wanted), poor, gone > 0) {
                Fate::Keep => {}
                Fate::Retire if bars.retiring => {}
                Fate::Retire => {
                    self.retire_at_a_loss(id);
                    (count, gone) = (count - 1, gone + 1);
                }
                Fate::Renew if bars.replacing => {}
                Fate::Renew => bought |= self.renew(id),
            }
        }
        for (id, ..) in fleet(self).into_iter().filter(|one| !one.3) {
            self.send_guests(id, &supply);
        }
        if bars.trains {
            return bought;
        }
        let draw = self.guests_draw(0, 99);
        for _ in 0..rules::to_buy(count, wanted, draw) {
            bought |= self.buy_guests_train(&supply);
        }
        bought
    }

    /// The locomotive a rival buys now (`0x004078a0`): never an electric one, unless nothing
    /// else is sold and it has a wire.
    fn guests_choice(&mut self) -> Option<Offer> {
        let offers = self.on_sale()?;
        let steam = |offer: &&Offer| offer.power != Power::Electric;
        let any = !offers.iter().any(|offer| steam(&offer));
        let year = self.present_year();
        let mut fastest = 0.0_f64;
        let mut found: Option<(Offer, f64)> = None;
        for offer in offers.iter().filter(|offer| any || steam(offer)) {
            fastest = fastest.max(offer.top_speed);
        }
        for offer in offers.iter().filter(|offer| any || steam(offer)) {
            let known = self.market().and_then(|market| {
                let mut models = market.models.iter();
                models.find(|model| model.name == offer.name)
            });
            let known = known.map_or(0, |model| year - model.years[0] as i32);
            let Some(engine) = self.stock().and_then(|stock| stock.engine(&offer.name)) else {
                continue;
            };
            let looks = Looks {
                acceleration: engine.gathers,
                reliability: engine.reliability,
                fuel: engine.fuel,
                fiftieth: engine.fiftieth,
                top_speed: offer.top_speed,
                known,
                price: offer.price,
            };
            let draw = self.guests_draw(80, 120);
            let score = rules::score(&looks, fastest, draw);
            if found.as_ref().is_none_or(|(_, best)| score > *best) {
                found = Some((offer.clone(), score));
            }
        }
        found.map(|(offer, _)| offer)
    }

    /// Buys a new locomotive for a train. The old one's price is a loss of the year
    /// (`0x004aefb0`).
    fn renew(&mut self, id: usize) -> bool {
        let (Some(offer), year) = (self.guests_choice(), self.present_year()) else {
            return false;
        };
        let Some(fleet) = &mut self.fleet else {
            return false;
        };
        let old = fleet.paid_for(id).unwrap_or(0.0);
        fleet.renew(id, &offer.name, year, offer.price);
        self.player.cash -= offer.price;
        self.player.costs += old;
        self.note_line(rt3_kit::companies::Line::MiscCosts, -old);
        self.set_speeds();
        true
    }

    /// Where a train of a rival's that has no stops goes: from the station it finds best to
    /// the best from there.
    fn guests_stops(&self, supply: &Supply) -> Option<Vec<usize>> {
        let guest = self.guest.as_deref()?;
        let bound = self.fleet.as_ref()?.bound().0;
        let first = supply.first(&guest.visited, &bound)?;
        Some(vec![first, supply.next(first, &guest.visited, &bound)?])
    }

    fn send_guests(&mut self, id: usize, supply: &Supply) -> bool {
        let Some(stops) = self.guests_stops(supply) else {
            return false;
        };
        let Ok(route) = self.way_of(id, &stops, STANDING_DWELL) else {
            return false;
        };
        self.send_train(id, &stops, STANDING_DWELL, route);
        self.let_it_wait(id);
        true
    }

    /// Buys a train, whatever is in the cash: a company that is overdrawn for one borrows.
    fn buy_guests_train(&mut self, supply: &Supply) -> bool {
        let Some(offer) = self.guests_choice() else {
            return false;
        };
        let consist = Consist {
            locomotive: offer.name,
            cars: vec!["Boxcar".to_string(); rules::cars(self.present_year())],
        };
        self.player_train_id += 1;
        let id = self.player_train_id;
        self.add_train(consist, offer.price);
        if !self.send_guests(id, supply) {
            self.retire_train(id);
            return false;
        }
        self.player.cash -= offer.price;
        true
    }

    // ---- the end ---------------------------------------------------------

    /// Winds a rival up (`0x00426d60`): its trains go, its shares are worth nothing, and
    /// its track and stations stand idle.
    fn wind_up(&mut self, index: usize, date: ScenarioDate, end: End) {
        self.as_rival(index, |session| {
            session.fleet = session.fleet.take().map(|own| Fleet::of(own.version()));
            session.release_industries();
        });
        let Some(rivals) = &mut self.rivals else {
            return;
        };
        let one = &mut rivals.all[index];
        one.ended = Some(date);
        one.bought = end == End::Bought;
        let company = one.id;
        rivals.stakes.forget(company);
        let one = &mut rivals.all[index];
        if let Some((id, _)) = one.chairman {
            let cash = one.purse().map_or(0, |purse| purse.cash);
            let number = u32::try_from(id).unwrap_or(0);
            let mut plans = Plans::begin(self.rules.seed, number);
            plans.go_on_from(
                one.guest.as_deref().and_then(|guest| guest.plans.as_ref()),
                rivals.start.seat_players(),
            );
            rivals.lone.push(Lone {
                id,
                cash,
                held: Vec::new(),
                plans,
            });
        }
        let failed = end == End::Failed;
        if self.tick > 0 && end != End::Bought {
            self.tell_company(CompanyNews::Ended { company, failed });
        }
    }

    // ---- what events do to them ------------------------------------------

    /// Applies what an event changes where it is another company's or player's to have.
    /// `false` where it is not, or nothing here has it.
    pub(super) fn change_rival(&mut self, change: &Change) -> bool {
        let Some(rivals) = &mut self.rivals else {
            return false;
        };
        let subject = change.subject;
        let sum = i64::from(change.value);
        let sets = change.operation == Operation::Set;
        if matches!(change.action, Action::PlayerCash | Action::DeactivatePlayer) {
            let Some(player) = subject.player.filter(|one| !one.human) else {
                return false;
            };
            let runs = |one: &&mut Rival| one.whose().player == player.id && one.ended.is_none();
            if change.action == Action::DeactivatePlayer {
                rivals.lone.retain(|one| one.id != player.id);
                if let Some(one) = rivals.all.iter_mut().find(runs) {
                    one.chairman = None;
                    if let Some(guest) = &mut one.guest {
                        guest.leans = level::without_a_person(guest.leans);
                        guest.whose.player = 0;
                    }
                }
                return true;
            }
            let lone = rivals.lone.iter_mut().find(|one| one.id == player.id);
            let cash = match lone {
                Some(lone) => Some(&mut lone.cash),
                None => {
                    let one = rivals.all.iter_mut().find(runs);
                    let money = one.and_then(|one| one.seat.money.as_mut());
                    money.map(|money| &mut money.purse_mut().cash)
                }
            };
            if let Some(cash) = cash {
                *cash = if sets { sum } else { *cash + sum };
            }
            return true;
        }
        let Some(company) = subject.company.filter(|one| !one.human) else {
            return false;
        };
        let Some(index) = rivals.place(company.id) else {
            return false;
        };
        let seat = &mut rivals.all[index].seat;
        match change.action {
            Action::CompanyCash if sets => seat.company.cash = sum as f64,
            Action::CompanyCash => seat.company.cash += sum as f64,
            Action::TerritoryAccess => {
                let id = subject.territory.and_then(|id| usize::try_from(id).ok());
                if let Some(held) = id.and_then(|id| seat.access.get_mut(id)) {
                    *held = change.value != 0;
                }
            }
            // Where it lays none, none is left to count.
            Action::CompanyTrackPiecesBuildable => {
                let operation = change.operation;
                super::double::change_left(&mut seat.track_left, change.value, operation);
            }
            Action::DeactivateCompany => {
                if let Some(date) = self.date() {
                    self.wind_up(index, date, End::ByEvent);
                }
            }
            Action::Destroy(what) => self.destroy_of(index, what, subject.territory),
            _ => return false,
        }
        true
    }

    // ---- what rules ask of them ------------------------------------------

    /// Whether the player runs another company than they began with.
    pub fn runs_another(&self) -> bool {
        self.rivals
            .as_ref()
            .is_some_and(|all| all.chairs.own.is_some())
    }

    /// The player's company as rules know it.
    pub(super) fn own_party(&self) -> Party {
        Party {
            id: self.rivals.as_ref().map_or(1, |rivals| rivals.own()),
            // One that the player has lost is run by nobody.
            human: self.company_lost().is_none() || !self.goes_on_without_a_company(),
        }
    }

    /// The companies that are not wound up, by their numbers.
    pub(super) fn parties(&self) -> Vec<Party> {
        if let Some(all) = self.seated(|seat| seat.company) {
            return all;
        }
        let lost = self.company_lost() == Some(crate::money::Loss::WoundUp);
        let mut all: Vec<Party> = Vec::new();
        all.extend((!lost).then(|| self.own_party()));
        let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
        all.extend(rivals.filter(|one| one.ended.is_none()).map(|one| Party {
            id: one.id as i32,
            human: false,
        }));
        all.sort_by_key(|party| party.id);
        all
    }

    /// Personal standings use the same valuation as the scenario ledger.
    /// A chairman who no longer runs a company can still own shares.
    pub fn personal_standings(&self) -> Vec<(i32, bool, Option<i64>)> {
        self.player_parties()
            .into_iter()
            .map(|p| {
                let worth = if p.human {
                    self.net_worth()
                } else {
                    self.rivals
                        .as_ref()
                        .and_then(|r| self.of_player(r, p.id, Measure::PlayerNetWorth))
                };
                (p.id, p.human, worth)
            })
            .collect()
    }

    /// The players, by their numbers.
    pub(super) fn player_parties(&self) -> Vec<Party> {
        if let Some(all) = self.seated(|seat| seat.player) {
            return all;
        }
        let mut all = vec![super::PLAYER];
        if let Some(rivals) = &self.rivals {
            let lone = rivals.lone.iter().map(|one| one.id);
            let run = rivals.all.iter().filter(|one| one.ended.is_none());
            let run = run.filter_map(|one| one.chairman.as_ref().map(|(id, _)| *id));
            all.extend(lone.chain(run).map(|id| Party { id, human: false }));
        }
        all.sort_by_key(|party| party.id);
        all
    }

    pub(super) fn chairman_of(&self, company: i32) -> Option<Party> {
        if company == self.own_party().id {
            return self.company_lost().is_none().then_some(super::PLAYER);
        }
        let rivals = self.rivals.as_ref()?;
        let (id, _) = rivals.all[rivals.place(company)?].chairman.as_ref()?;
        Some(Party {
            id: *id,
            human: false,
        })
    }

    /// Whether all companies and players there would be are there, so that they can be
    /// counted and compared.
    pub(super) fn knows_everybody(&self) -> bool {
        let rivals = self.rivals.as_ref();
        rivals.is_some_and(|rivals| !rivals.start.others_would_found())
    }

    /// The value of a measure that is about another company or player; the outer `None`
    /// where it is not.
    pub(super) fn of_a_rival(&self, question: &Question) -> Option<Option<i64>> {
        let rivals = self.rivals.as_ref()?;
        let classes = question.measure.scope().unwrap_or(0);
        if question.measure == Measure::PlayerControlsThisCompany {
            let (company, player) = (question.subject.company?, question.subject.player?);
            return Some(Some(i64::from(
                self.chairman_of(company.id) == Some(player),
            )));
        }
        if classes & scope::COMPANY != 0 {
            let company = question.subject.company.filter(|one| !one.human)?;
            let one = &rivals.all[rivals.place(company.id)?];
            return Some(self.of_company(one, question));
        }
        if classes & scope::PLAYER != 0 {
            let player = question.subject.player.filter(|one| !one.human)?;
            return Some(self.of_player(rivals, player.id, question.measure));
        }
        None
    }

    fn of_company(&self, one: &Rival, question: &Question) -> Option<i64> {
        let books = || one.books();
        let company = &one.seat.company;
        Some(match question.measure {
            Measure::CompanyCash => company.cash as i64,
            Measure::CompanyBookValue => books()?.book_value(0)? as i64,
            Measure::CompanyDebt => (books()?.debt() - company.cash.min(0.0)) as i64,
            Measure::CompanyTotalAssets => {
                let books = books()?;
                (books.assets(0)? - books.cash()) as i64
            }
            Measure::CompanyRevenue(Period::YearToDate) => books()?.revenue(0)? as i64,
            Measure::CompanyProfit(Period::YearToDate) => books()?.profit(0)? as i64,
            Measure::CompanyRevenue(_) => company.revenue as i64,
            Measure::CompanyProfit(_) => (company.revenue - company.costs) as i64,
            // None buys any.
            Measure::CompanyIndustryProfit(_) => 0,
            Measure::CompanyElectricity(period) => self.power.of(Some(one.id), period),
            Measure::Loads(haul, period) | Measure::CargoLoads(haul, period, _) => {
                let carriage = self.carriage.as_ref()?;
                let place = match way(haul) {
                    None => None,
                    Some(way) => Some((question.subject.territory?, way)),
                };
                let cargo = question.cargo;
                let year = period == Period::YearToDate;
                carriage.hauled_of(&one.seat.counts, place, cargo, year)? as i64
            }
            Measure::CompanySpeed(class, period) => {
                let year = period == Period::YearToDate;
                one.seat.counts.speed(class, year)? as i64
            }
            Measure::CompanyTrackMiles => self.rivals_count(one).miles() as i64,
            Measure::CompanyHasAccess => {
                let id = usize::try_from(question.subject.territory?).ok()?;
                i64::from(*one.seat.access.get(id)?)
            }
            Measure::CityToCity { .. } => {
                let [from, to] = question.places.map(|id| self.city(id));
                let (from, to) = (from?, to?);
                let serves = |city: &str| {
                    let city = city.to_string();
                    move |station: &BuiltStation| station.serves.contains(&city)
                };
                let (from, to) = (serves(from), serves(to));
                i64::from(match self.shares_track() {
                    true => self.joined_over_all(Asked::Another(one.id), from, to),
                    false => one.rails().joined(from, to),
                })
            }
            Measure::CompanyCitiesConnected if self.shares_track() => {
                self.connected_over_all(Some(one.id)).len() as i64
            }
            Measure::CompanyCitiesConnected => one.rails().connected(&self.places).len() as i64,
            Measure::CompanyTrackPiecesBuildable => {
                let left = one.seat.track_left.map(|left| i64::try_from(left).ok());
                left.flatten().unwrap_or(i64::from(i32::MAX))
            }
            _ => return None,
        })
    }

    fn of_player(&self, rivals: &Rivals, player: i32, measure: Measure) -> Option<i64> {
        let mut all = rivals.all.iter();
        let runs = all.find(|one| one.whose().player == player && one.ended.is_none());
        let price = |company: u32| -> Option<i64> {
            let one = &rivals.all[rivals.place(company as i32)?];
            let price = one.books()?.computed_share_price(&self.market_for(one)?)?;
            Some(price as i64)
        };
        let (cash, stock) = match runs {
            Some(one) => {
                let purse = one.purse()?;
                (purse.cash, purse.stock(price(one.id)?))
            }
            None => {
                let one = rivals.lone.iter().find(|one| one.id == player)?;
                let held = one.held.iter();
                let worth = held.map(|(id, shares)| shares * price(*id).unwrap_or(0));
                (one.cash, worth.sum())
            }
        };
        let stock = stock + self.stakes_worth(player);
        Some(match measure {
            Measure::PlayerCash => cash,
            Measure::PlayerStockValue => stock,
            Measure::PlayerNetWorth => cash + stock,
            Measure::PlayerControlsAnyCompany => i64::from(runs.is_some()),
            _ => return None,
        })
    }

    /// Loads that other companies have hauled, which count among the game's.
    pub(super) fn hauled_by_others(
        &self,
        place: Option<(i32, Way)>,
        cargo: Option<&[u8]>,
        period: Period,
    ) -> f64 {
        let Some(carriage) = &self.carriage else {
            return 0.0;
        };
        let year = period == Period::YearToDate;
        let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
        let of = |one: &Rival| carriage.hauled_of(&one.seat.counts, place, cargo, year);
        rivals.filter_map(of).sum()
    }

    /// Whether a rival's track joins two cities.
    pub(super) fn joined_by_others(&self, from: &str, to: &str) -> bool {
        let serves =
            |station: &BuiltStation, city: &str| station.serves.iter().any(|one| one == city);
        if self.shares_track() {
            return self.joined_over_all(
                Asked::Anybody,
                |station| serves(station, from),
                |station| serves(station, to),
            );
        }
        let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
        rivals.into_iter().any(|one| {
            one.rails().joined(
                |station| serves(station, from),
                |station| serves(station, to),
            )
        })
    }

    /// The pieces of track on the map, or in a territory, that a measure counts of an
    /// owner: with those of other companies where it asks for everybody's.
    pub(super) fn pieces_counted(&self, owner: TrackOwner, territory: Option<i32>) -> Count {
        let mut count = self.track_count(territory);
        let everybodys = matches!(owner, TrackOwner::Game | TrackOwner::Territory);
        if self.rivals.is_none() || !everybodys {
            return count;
        }
        let map = self.territories();
        let lines = self.others().iter().flat_map(|one| &one.lines);
        for (piece, middle) in lines.flat_map(|line| line.whole_pieces()) {
            let here = || map.and_then(|map| map.counted_at(middle));
            if territory.is_none_or(|territory| here() == Some(territory)) {
                count.take(piece);
            }
        }
        count
    }

    // ---- the digest ------------------------------------------------------

    pub(super) fn rivals_boot_line(&self) -> Option<String> {
        let start = &self.rivals.as_ref()?.start;
        let all = rt3_kit::save::sha256(start.canonical().as_bytes());
        Some(format!(
            "rivals {} {}",
            start.version,
            super::digest_hex(&all)
        ))
    }

    pub(super) fn write_rivals(&self, out: &mut String) {
        let Some(rivals) = &self.rivals else {
            return;
        };
        for one in &rivals.lone {
            write!(out, "lone {} {}", one.id, one.cash).unwrap();
            if rivals.start.build() {
                one.plans.write(out);
            }
            if rivals.start.deal() {
                write!(out, " {}", u8::from(one.plans.gave_up)).unwrap();
            }
            out.push('\n');
        }
        if rivals.start.deal() {
            rivals.stakes.write(out);
            let refused = rivals
                .refused
                .map_or("never".to_string(), |m| m.to_string());
            writeln!(out, "votes {:x} {refused}", rivals.votes.state).unwrap();
            rivals.chairs.write(out);
        }
        for one in &rivals.all {
            if let Some(date) = one.ended {
                writeln!(out, "rival {} ended {} {}", one.id, date.year, date.month).unwrap();
                continue;
            }
            let (seat, company) = (&one.seat, &one.seat.company);
            writeln!(
                out,
                "rival {} {} {:016x} {:016x} {:016x} {} {}",
                one.id,
                one.whose().player,
                company.cash.to_bits(),
                company.revenue.to_bits(),
                company.costs.to_bits(),
                company.trips,
                seat.network.paths().len()
            )
            .unwrap();
            if let Some(fleet) = &seat.fleet {
                fleet.write(out, true);
            }
            if let Some(pulling) = &seat.pulling {
                writeln!(out, "pull {:x}", pulling.drawn()).unwrap();
            }
            seat.aside.write(out, "rival");
            if let Some(guest) = &one.guest {
                write!(out, "thinks {:x}", guest.draws.state).unwrap();
                for station in &guest.visited {
                    write!(out, " {station}").unwrap();
                }
                out.push('\n');
                if self.level.is_some() {
                    writeln!(out, "leans {:x}", guest.leans.to_bits()).unwrap();
                }
                if let Some(plans) = &guest.plans {
                    plans.write(out);
                    if let Some(left) = seat.track_left {
                        write!(out, " {left} left").unwrap();
                    }
                    out.push('\n');
                }
                if let Some(looked) = guest.industry_look {
                    writeln!(out, "industry-look {} {}", looked.year, looked.month).unwrap();
                }
            }
            let held = (0..seat.access.len()).filter(|id| seat.access[*id]);
            out.push_str("access");
            for id in held {
                write!(out, " {id}").unwrap();
            }
            out.push('\n');
            if let (Some(money), Some(books)) = (seat.money.as_deref(), one.books()) {
                write_state(out, money, &books);
            }
            if let Some(industry) = &seat.industry {
                industry.write(out);
            }
            out.push_str(&seat.counts.canonical());
        }
    }
}
