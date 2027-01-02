//! What happened in a game, when, where and why (#692): one list, read from the session as it
//! goes on. A kept game is worked out from its orders when it is opened, and is read then, so
//! its list goes back to its beginning.

use std::collections::{BTreeMap, BTreeSet};

use engine::money::Deal;
use engine::services::Serves;
use engine::session::{
    CityNews, CompanyNews, IndustryView, Outcome, Priority, ScenarioDate, Session, SessionOrder,
    Voice,
};
use engine::track::{distance, WorldPoint, TERRAIN_CELL_UNITS as CELL_UNITS};
use rt3ctl::diary::{About, Entry};
use rt3ctl::goal::{few_letters, goal, shorter, Goal};

use rt3ctl::whose::{Hands, Whose};

use crate::{shots, words};

/// The kinds of things that can be shown and hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Topic {
    Building,
    Trains,
    Money,
    News,
    Arrivals,
}

impl Topic {
    pub const ALL: [Topic; 5] = [
        Topic::Building,
        Topic::Trains,
        Topic::Money,
        Topic::News,
        Topic::Arrivals,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Topic::Building => "Building",
            Topic::Trains => "Trains",
            Topic::Money => "Money",
            Topic::News => "News",
            Topic::Arrivals => "Arrivals",
        }
    }
}

/// What is to be known of an event beside its words.
#[derive(Debug, Clone, PartialEq)]
enum Of {
    /// Which priority the player gave a train.
    Priority(usize),
    /// Track, and the end it goes on from.
    Line(WorldPoint),
    /// A station, which can be taken back as track can.
    Built,
    Industry,
    /// A train that was bought, before and after it has its stops.
    Bought(usize, bool),
    Bond,
    /// The map's news, by its place in the session's. Its words come from the window's cards.
    News(usize),
    /// A train that stands for a month.
    Breakdown,
    Other,
}

/// Something that happened.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    pub tick: u64,
    pub date: Option<ScenarioDate>,
    pub topic: Topic,
    pub words: String,
    /// Why, or what more there is to it; empty where there is nothing.
    pub why: String,
    pub at: Option<WorldPoint>,
    /// It stands somewhere else already, as a message in the corner does.
    pub quiet: bool,
    /// How many orders were given by then.
    after: usize,
    /// It is what an order did, and not what came by itself.
    ordered: bool,
    of: Of,
}

impl Event {
    /// `Oct 1958`.
    pub fn when(&self) -> String {
        self.date.map_or_else(String::new, |date| {
            let words = date.to_string();
            let (month, year) = words.split_once(' ').unwrap_or((&words, ""));
            format!("{} {year}", &month[..3.min(month.len())])
        })
    }

    /// How many orders were given by then.
    pub(crate) fn after(&self) -> usize {
        self.after
    }

    /// Whether a train broke down, which is over in a month.
    pub(crate) fn breakdown(&self) -> bool {
        self.of == Of::Breakdown
    }

    /// The place of the map's news it is, among the session's.
    pub(crate) fn card(&self) -> Option<usize> {
        match self.of {
            Of::News(index) => Some(index),
            _ => None,
        }
    }
}

/// The list, and how far each of its sources was read.
#[derive(Debug, Clone, Default)]
pub struct Log {
    events: Vec<Event>,
    begun: bool,
    tick: u64,
    orders: usize,
    arrivals: u64,
    news: usize,
    /// The last mishap that was read.
    mishap: Option<(u64, usize)>,
    month: Option<u32>,
    /// Whether a storm slows the trains, once the weather was looked at.
    storm: Option<bool>,
    /// The locomotives on sale.
    engines: Option<BTreeSet<String>>,
    reached: Option<BTreeSet<usize>>,
    ended: bool,
    /// The names of the stations there were: one that is gone has still been arrived at.
    stations: BTreeMap<usize, (String, WorldPoint)>,
    /// Whether some of the news has no words yet.
    wordless: bool,
    /// Who gave the orders.
    hands: Hands,
    /// Changes whenever the list does.
    pub changes: u64,
}

impl Log {
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Says who gave the orders of the game.
    pub fn tell_hands(&mut self, hands: Hands) {
        if self.hands != hands {
            self.hands = hands;
            self.changes += 1;
        }
    }

    /// Whose doing an event is, in words; `None` where nobody ordered it, and in a game that one
    /// played alone.
    pub fn whose(&self, event: &Event) -> Option<&'static str> {
        let order = event.after.checked_sub(1).filter(|_| event.ordered)?;
        self.hands.of(order).map(Whose::words)
    }

    /// Reads what is new in the session. Call it after each order and each tick: a storm and
    /// the place of a breakdown are told as they are then, and so a game that is opened again
    /// tells the same as while one watched it.
    pub fn read(&mut self, session: &Session) {
        if session.tick() < self.tick || session.orders().len() < self.orders {
            self.go_back(session);
        }
        if !self.begun {
            self.begun = true;
            self.add(session, Topic::News, "The game begins", None, Of::Other);
        }
        let first = self.events.len();
        self.read_what_came(session);
        // Within a month its sources are read one after another.
        self.events[first..].sort_by_key(|event| event.tick);
        for index in self.orders..session.orders().len() {
            let order = &session.orders()[index].order;
            self.orders = index + 1;
            let known = self.events.len();
            self.read_order(order, session);
            for event in self.events.iter_mut().skip(known) {
                event.ordered = true;
            }
        }
        self.tick = session.tick();
    }

    /// The game was opened again as it was kept: what came after that did not happen.
    fn go_back(&mut self, session: &Session) {
        let (tick, orders) = (session.tick(), session.orders().len());
        self.events
            .retain(|event| event.tick <= tick && event.after <= orders);
        self.tick = tick;
        self.orders = orders;
        self.arrivals = session.arrivals_after(u64::MAX).0;
        self.news = self.news.min(session.news().len());
        self.mishap = session.mishaps().first().map(|one| (one.tick, one.train));
        self.month = Some(session.month());
        self.engines = None;
        self.reached = None;
        self.ended = session.outcome() != Outcome::Pending;
        self.changes += 1;
    }

    /// Adds what somebody says who stands beside the game.
    pub fn say(&mut self, session: &Session, words: &str) {
        self.add(session, Topic::Money, words, None, Of::Other);
    }

    fn add(
        &mut self,
        session: &Session,
        topic: Topic,
        words: impl Into<String>,
        at: Option<WorldPoint>,
        of: Of,
    ) {
        self.changes += 1;
        self.events.push(Event {
            tick: session.tick(),
            date: session.date(),
            topic,
            words: words.into(),
            why: String::new(),
            at,
            quiet: false,
            after: self.orders,
            ordered: false,
            of,
        });
    }

    /// What nobody ordered: arrivals, mishaps, news, and what a new month brings.
    fn read_what_came(&mut self, session: &Session) {
        let (all, new) = session.arrivals_after(self.arrivals);
        if all > self.arrivals {
            let theirs = session.stations_of_others().into_iter();
            let theirs = theirs.map(|(_, station, _)| station);
            for station in session.built_stations().iter().chain(theirs) {
                let known = self.stations.get(&station.id);
                if known.is_none_or(|(name, _)| !station.label.starts_with(name.as_str())) {
                    let name = station.label.trim_end_matches(" Station").to_string();
                    self.stations.insert(station.id, (name, station.at));
                }
            }
        }
        for one in new {
            let (name, at) = match self.stations.get(&one.station) {
                Some((name, at)) => (name.clone(), Some(*at)),
                None => ("a station".to_string(), None),
            };
            let paid = match one.dollars.round() as i64 {
                0 => String::new(),
                _ => format!("  +{}", few_letters(one.dollars)),
            };
            let train = train_called(session, one.train);
            let name = session.station_name(one.station).unwrap_or(&name);
            let words = format!("{train} arrives at {name}{paid}");
            self.add(session, Topic::Arrivals, words, at, Of::Other);
            let last = self.events.last_mut().expect("just added");
            last.tick = one.tick;
            last.date = date_of(session, one.tick);
        }
        self.arrivals = all;

        let known = self.mishap;
        let fresh = session.mishaps().iter();
        let fresh = fresh.take_while(|one| Some((one.tick, one.train)) != known);
        let mut fresh: Vec<_> = fresh.collect();
        fresh.reverse();
        for one in fresh {
            let at = place_of_train(session, one.train);
            let words = words::mishap(one);
            let words = words.trim_end_matches('.');
            let of = if one.crash { Of::Other } else { Of::Breakdown };
            self.add(session, Topic::Trains, words, at, of);
            let last = self.events.last_mut().expect("just added");
            last.tick = one.tick;
            last.date = date_of(session, one.tick);
            self.mishap = Some((one.tick, one.train));
        }

        for index in self.news..session.news().len() {
            self.add(session, Topic::News, "", None, Of::News(index));
            self.wordless = true;
            let last = self.events.last_mut().expect("just added");
            let said = &session.news()[index];
            (last.tick, last.date) = (said.tick, Some(said.date));
            last.at = place_of_news(session, said.voice);
        }
        self.news = session.news().len();

        if !self.ended && session.outcome() != Outcome::Pending {
            self.ended = true;
            let first = self.events.len();
            self.read_goal(session);
            let words = capital(&session.outcome().describe());
            self.add(session, Topic::News, words, None, Of::Other);
            // It can be read some days later, when a kept game is worked out again.
            if let Outcome::Medal { date, .. } | Outcome::Lost { date } = session.outcome() {
                for event in &mut self.events[first..] {
                    event.date = Some(date);
                }
            }
        }
        let storms = session.weather().map(|weather| weather.slows() < 1.0);
        if let (Some(now), Some(before)) = (storms, self.storm) {
            if now != before {
                let words = match now {
                    true => "A storm: every train goes a fifth slower",
                    false => "The storm is over",
                };
                self.add(session, Topic::Trains, words, None, Of::Other);
            }
        }
        self.storm = storms.or(self.storm);
        let month = session.month();
        if self.month.replace(month) != Some(month) {
            self.read_month(session, month);
        }
    }

    fn read_goal(&mut self, session: &Session) {
        let Some(goal) = goal(session) else {
            return;
        };
        for words in reached(&goal, &mut self.reached) {
            let (what, why) = split(&words);
            self.add(session, Topic::News, what, None, Of::Other);
            self.events.last_mut().expect("just added").why = why;
        }
    }

    fn read_month(&mut self, session: &Session, month: u32) {
        self.read_goal(session);
        if let Some(offers) = session.on_sale() {
            let paid = session.prices().is_some();
            let known = self.engines.take();
            for offer in &offers {
                if known.as_ref().is_some_and(|all| !all.contains(&offer.name)) {
                    let price = match paid {
                        true => format!(" for {}", few_letters(offer.price)),
                        false => String::new(),
                    };
                    let words = format!("New locomotive: {}{price}", offer.title);
                    self.add(session, Topic::Trains, words, None, Of::Other);
                }
            }
            self.engines = Some(offers.into_iter().map(|offer| offer.name).collect());
        }
        let year = session.date().map(|date| date.year);
        if let (true, Some(year)) = (month > 0 && month.is_multiple_of(12), year) {
            let books = session.books();
            if let Some(profit) = books.and_then(|books| books.profit(1)) {
                let words = match profit < 0.0 {
                    true => format!("{} ends with a loss of {}", year - 1, few_letters(-profit)),
                    false => format!("{} ends with a profit of {}", year - 1, few_letters(profit)),
                };
                self.add(session, Topic::Money, words, None, Of::Other);
                let cash = few_letters(session.player().cash);
                let trains = session.trains().len();
                self.events.last_mut().expect("just added").why = format!(
                    "Cash {cash}, {trains} train{}.",
                    if trains == 1 { "" } else { "s" }
                );
            }
        }
    }

    fn read_order(&mut self, order: &SessionOrder, session: &Session) {
        let town = |at: WorldPoint| shots::town(session, at);
        let station = |id: usize| session.any_station(id);
        let label = |id: usize| station(id).map(|one| one.label.trim_end_matches(" Station"));
        let paid = |sum: f64| match session.prices() {
            Some(_) => format!(" for {}", few_letters(sum)),
            None => String::new(),
        };
        let (topic, words, at, of) = match order {
            SessionOrder::BuildTrackPath(path) | SessionOrder::LayTrack { path, .. } => {
                return self.read_track(&path.points, session);
            }
            SessionOrder::DoubleTrack { .. } => {
                let words = "A second track is laid".to_string();
                (Topic::Building, words, None, Of::Other)
            }
            SessionOrder::Electrify { .. } => {
                let words = "A wire is hung over the track".to_string();
                (Topic::Building, words, None, Of::Other)
            }
            SessionOrder::BuildStation { at, .. }
            | SessionOrder::BuildTracksideStation { at, .. }
            | SessionOrder::BuildStationOnTrack { at, .. } => {
                let words = format!("A station at {}", town(*at));
                (Topic::Building, words, Some(*at), Of::Built)
            }
            SessionOrder::EnlargeStation { station: id, size } => {
                let name = label(*id).unwrap_or("A station");
                let words = format!("{name} has a {} station now", size.name());
                let at = station(*id).map(|one| one.at);
                (Topic::Building, words, at, Of::Other)
            }
            SessionOrder::RemoveLastBuild => return self.take_back(),
            SessionOrder::BuyTrain { .. } => {
                let trains = session.trains();
                let Some(id) = trains.iter().map(|one| one.id).max() else {
                    return;
                };
                let words = format!("Train {id} is bought");
                (Topic::Trains, words, None, Of::Bought(id, false))
            }
            SessionOrder::AssignSchedule { train, stops, .. } => {
                let ends = [stops.first(), stops.last()].map(|id| id.and_then(|id| label(*id)));
                let [Some(from), Some(to)] = ends else {
                    return;
                };
                let at = stops.first().and_then(|id| station(*id)).map(|one| one.at);
                let new = |event: &&mut Event| event.of == Of::Bought(*train, false);
                if let Some(event) = self.events.iter_mut().rev().take(400).find(new) {
                    // It is one thing to buy a train and to say where it goes.
                    event.words = format!("Train {train} is bought, from {from} to {to}");
                    (event.at, event.of) = (at, Of::Bought(*train, true));
                    self.changes += 1;
                    return;
                }
                let words = format!("Train {train} now goes from {from} to {to}");
                (Topic::Trains, words, at, Of::Other)
            }
            SessionOrder::SetPriority { train, priority } => {
                let name = train_called(session, *train);
                let words = match priority {
                    Priority::Stopped => format!("{name} is stopped"),
                    _ => format!("{name} has a {} priority", priority.word()),
                };
                // The button goes through all of them: what counts is where it ends.
                let of = Of::Priority(*train);
                let same = |event: &&mut Event| event.of == of && event.tick == session.tick();
                if let Some(event) = self.events.last_mut().filter(same) {
                    event.words = words;
                    self.changes += 1;
                    return;
                }
                (Topic::Trains, words, None, of)
            }
            SessionOrder::SetSandbox(chosen) => {
                let word = |on: bool| if on { "on" } else { "off" };
                let words = format!(
                    "Sandbox: all locomotives {}, breakdowns {}, growing towns {}",
                    word(chosen.any_locomotive),
                    word(chosen.breakdowns),
                    word(!chosen.no_growth)
                );
                (Topic::Trains, words, None, Of::Other)
            }
            SessionOrder::FoundCompany { own, outside, .. } => {
                let name = session.company_name().unwrap_or("Your company");
                let (own, outside) = (
                    rt3ctl::goal::money(*own as f64),
                    rt3ctl::goal::money(*outside as f64),
                );
                let words =
                    format!("{name} is founded with {own} of yours and {outside} of others");
                (Topic::Money, words, None, Of::Other)
            }
            SessionOrder::HeadFor { train, stop } => {
                let name = train_called(session, *train);
                let found = session.trains().into_iter().find(|one| one.id == *train);
                let route = found.as_ref().and_then(|one| one.route);
                let to = route.and_then(|(_, schedule)| schedule.stops.get(*stop));
                let to = to.map_or("another stop", |to| session.called(&to.station.label));
                (
                    Topic::Trains,
                    format!("{name} goes to {to} at once"),
                    None,
                    Of::Other,
                )
            }
            SessionOrder::NameTrain { train, .. } => {
                let words = match session.train_name(*train) {
                    Some(name) => format!("Train {train} is called {name}"),
                    None => format!("Train {train} has its number back"),
                };
                (Topic::Trains, words, None, Of::Other)
            }
            SessionOrder::NameStation { station: id, .. } => {
                let one = station(*id);
                let label = one.map_or("A station", |one| one.label.as_str());
                let words = match session.station_name(*id) {
                    Some(name) => format!("{label} is called {name}"),
                    None => format!("{label} has its own name back"),
                };
                (Topic::Building, words, one.map(|one| one.at), Of::Other)
            }
            SessionOrder::RetireTrain { train } => {
                let words = format!("Train {train} is retired");
                (Topic::Trains, words, None, Of::Other)
            }
            SessionOrder::ReplaceLocomotive { train, locomotive } => {
                let name = train_called(session, *train);
                let title = session.on_sale().and_then(|all| {
                    let mut all = all.into_iter().filter(|one| one.name == *locomotive);
                    all.next().map(|one| one.title)
                });
                let title = title.unwrap_or_else(|| locomotive.clone());
                let price = session.paid_for(*train).map_or(String::new(), paid);
                let words = format!("{name} has a new locomotive: {}{price}", title.trim());
                (Topic::Trains, words, None, Of::Other)
            }
            SessionOrder::BuyIndustry { works } => {
                let Some(one) = session.industry(*works) else {
                    return;
                };
                let price = one.owned.map_or(String::new(), paid);
                let words = format!("{} is bought{price}", named(&one, session));
                self.add(session, Topic::Building, words, Some(one.at), Of::Industry);
                self.events.last_mut().expect("just added").why = last_year(&one);
                return;
            }
            SessionOrder::BuildIndustry { kind, at, .. } => {
                let words = format!("A new {} near {}", kind.to_lowercase(), town(*at));
                (Topic::Building, words, Some(*at), Of::Industry)
            }
            SessionOrder::SellIndustry { works } => {
                let Some(one) = session.industry(*works) else {
                    return;
                };
                let words = format!("{} is sold", named(&one, session));
                (Topic::Building, words, Some(one.at), Of::Other)
            }
            SessionOrder::UpgradeIndustry { works } => {
                let Some(one) = session.industry(*works) else {
                    return;
                };
                let words = format!("{} is upgraded", named(&one, session));
                self.add(session, Topic::Building, words, Some(one.at), Of::Other);
                self.events.last_mut().expect("just added").why =
                    "It can make twice as much now.".to_string();
                return;
            }
            SessionOrder::BuildService { serves, at, .. } => {
                let what = match serves {
                    Serves::Tower => "A service tower",
                    Serves::Shed => "A maintenance shed",
                };
                let words = format!("{what} near {}", town(*at));
                (Topic::Building, words, Some(*at), Of::Other)
            }
            SessionOrder::TakeDownTrack { .. } => {
                let words = "Track is taken down".to_string();
                (Topic::Building, words, None, Of::Other)
            }
            SessionOrder::TakeDownStation { station } => {
                let gone = self.stations.get(station).cloned();
                let words = match &gone {
                    Some((name, _)) => format!("The station at {name} is taken down"),
                    None => "A station is taken down".to_string(),
                };
                let at = gone.map(|(_, at)| at);
                (Topic::Building, words, at, Of::Other)
            }
            SessionOrder::TakeDownService { .. } => {
                let words = "A service building is taken down".to_string();
                (Topic::Building, words, None, Of::Other)
            }
            SessionOrder::TakeDownBuilding { building } => {
                // Its place in the list stays its own when it is gone.
                let gone = session.freight().and_then(|freight| {
                    let map = freight.map();
                    let one = map.buildings.get(*building)?;
                    let at = [one.x, one.z].map(|at| at * CELL_UNITS);
                    Some((map.kinds[one.kind].name.clone(), at))
                });
                let (name, at) = gone.unzip();
                let name = name.unwrap_or_else(|| "Building".to_string());
                let words = format!("{name} taken down");
                (Topic::Building, words, at, Of::Other)
            }
            SessionOrder::BuyAccess { territory } => {
                let one = session.territories().and_then(|map| map.get(*territory));
                let name = one.map_or("a territory", |one| one.name.as_str());
                let words = format!("The right to build in {name} is bought");
                (Topic::Building, words, None, Of::Other)
            }
            SessionOrder::Deal(deal) => {
                let of = match deal {
                    Deal::IssueBond => Of::Bond,
                    _ => Of::Other,
                };
                (Topic::Money, deal_words(*deal, session), None, of)
            }
            // The map's question is among its news, with the answer.
            SessionOrder::AnswerChoice { .. }
            | SessionOrder::ChooseCargo { .. }
            | SessionOrder::WaitForCars { .. }
            | SessionOrder::TakeCars { .. }
            | SessionOrder::AddCars { .. }
            | SessionOrder::SetHorizon { .. } => return,
        };
        self.add(session, topic, words, at, of);
    }

    /// Track that goes on from what was laid on the same day is one line with it.
    fn read_track(&mut self, points: &[WorldPoint], session: &Session) {
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return;
        };
        let middle = shots::along(points, 0.5);
        let town = |at: WorldPoint| shots::town(session, at);
        let of_today = |event: &&mut Event| event.tick == session.tick();
        let before = self.events.iter_mut().rev().take_while(of_today);
        let mut lines = before.filter(|event| event.topic == Topic::Building);
        if let Some(line) = lines.find(|event| matches!(event.of, Of::Line(_))) {
            let Of::Line(end) = line.of else {
                return;
            };
            if distance(end, *first) < shots::JOINED {
                if let Some((from, _)) = line.words.split_once(" to ") {
                    line.words = format!("{from} to {}", town(*last));
                    (line.of, line.at) = (Of::Line(*last), Some(middle));
                    self.changes += 1;
                    return;
                }
            }
        }
        let words = match (town(*first), town(*last)) {
            (from, to) if from != to => format!("Track from {from} to {to}"),
            (at, _) => format!("Track at {at}"),
        };
        let of = Of::Line(*last);
        self.add(session, Topic::Building, words, Some(middle), of);
    }

    /// The last build was undone, so it is no event any more.
    fn take_back(&mut self) {
        let build = |event: &Event| matches!(event.of, Of::Line(_) | Of::Built);
        if let Some(index) = self.events.iter().rposition(build) {
            self.events.remove(index);
            self.changes += 1;
        }
    }

    /// Says who gave the orders from there on.
    fn tell_whose(&mut self, entry: &Entry, session: &Session) {
        let at = (entry.tick, entry.after);
        let index = self
            .events
            .partition_point(|event| (event.tick, event.after) <= at);
        let event = Event {
            tick: entry.tick,
            date: date_of(session, entry.tick),
            topic: Topic::News,
            words: entry.words.trim_end_matches('.').to_string(),
            why: String::new(),
            at: None,
            quiet: false,
            after: entry.after,
            ordered: false,
            of: Of::Other,
        };
        self.events.insert(index, event);
        self.changes += 1;
    }

    /// Gives an event the reason that the bot wrote down for it.
    pub fn explain(&mut self, entry: &Entry, session: &Session) {
        if entry.hands_to_the_bot().is_some() {
            self.tell_whose(entry, session);
            return;
        }
        let bond = entry.words.starts_with("Borrows ");
        // Another train on a line that is there.
        let train = entry.about.is_none() && entry.ends.is_some();
        let is = |event: &Event| match entry.about {
            None if train => matches!(event.of, Of::Bought(..)),
            Some(About::Line) => matches!(event.of, Of::Line(_)),
            Some(About::Industry) => event.of == Of::Industry,
            None => bond && event.of == Of::Bond,
        };
        if entry.about.is_none() && !bond && !train {
            return;
        }
        // They stand in the order of their ticks.
        let from = self.events.partition_point(|event| event.tick < entry.tick);
        let to = self
            .events
            .partition_point(|event| event.tick <= entry.tick);
        let mut same = self.events[from..to].iter_mut().rev();
        let found = same.find(|event| event.after <= entry.after && is(event));
        let Some(event) = found else {
            return;
        };
        if let Some(next) = entry.next {
            let one = event.words.trim_start_matches("The ");
            let one = one.split(" is bought").next().unwrap_or_default();
            event.why.push_str(&shots::next_best(one, next, session));
        } else if train {
            event.why = split(&entry.words).1;
        } else if entry.about != Some(About::Industry) {
            (event.words, event.why) = split(&entry.words);
        }
        self.changes += 1;
    }

    /// The words of the news are to be written anew.
    pub(crate) fn forget_words(&mut self) {
        for event in &mut self.events {
            if matches!(event.of, Of::News(_)) {
                event.words.clear();
                self.wordless = true;
            }
        }
    }

    /// Writes the words of the map's news, which the window has in its cards.
    pub fn word_news(&mut self, words: impl Fn(usize) -> Option<(String, String, bool)>) {
        if !std::mem::take(&mut self.wordless) {
            return;
        }
        for event in self.events.iter_mut().filter(|one| one.words.is_empty()) {
            let Of::News(index) = event.of else {
                continue;
            };
            if let Some((what, why, quiet)) = words(index) {
                (event.words, event.why, event.quiet) = (what, why, quiet);
                self.changes += 1;
            }
        }
    }
}

/// Adds to what was `reached` of a goal what is reached now, and says it. The first time all
/// that holds is as it was, such as that there is no other company yet.
pub(crate) fn reached(goal: &Goal, reached: &mut Option<BTreeSet<usize>>) -> Vec<String> {
    let done = goal.steps.iter().enumerate();
    let done = done.filter(|(_, (_, done))| *done).map(|(index, _)| index);
    let now: BTreeSet<usize> = done.collect();
    let Some(before) = reached else {
        *reached = Some(now);
        return Vec::new();
    };
    let medal = goal
        .medals
        .first()
        .map(|medal| medal.split([' ', ',', ':']));
    let medal = medal.and_then(|mut words| words.next());
    let medal = medal.unwrap_or("the medal").to_lowercase();
    let new: Vec<usize> = now.difference(before).copied().collect();
    before.extend(&new);
    let say = |index: usize| {
        let (step, all) = (shorter(&goal.steps[index].0), goal.steps.len());
        format!(
            "Reached: {step}. That is {} of {all} for {medal}.",
            now.len()
        )
    };
    new.into_iter().map(say).collect()
}

fn split(words: &str) -> (String, String) {
    match words.split_once(". ") {
        Some((what, why)) => (what.to_string(), why.to_string()),
        None => (words.trim_end_matches('.').to_string(), String::new()),
    }
}

fn capital(words: &str) -> String {
    rt3ctl::goal::capital(words)
}

/// `The sawmill near Bath`.
fn named(one: &IndustryView, session: &Session) -> String {
    let town = shots::town(session, one.at);
    format!("The {} near {town}", one.label.to_lowercase())
}

fn last_year(one: &IndustryView) -> String {
    match one.last_year() {
        last if last >= 500.0 => format!("It made {} last year.", few_letters(last)),
        last if last <= -500.0 => format!("It lost {} last year.", few_letters(-last)),
        _ => String::new(),
    }
}

fn place_of_train(session: &Session, id: usize) -> Option<WorldPoint> {
    let trains = session.trains();
    let train = trains.iter().find(|one| one.id == id)?;
    let (_, [x, y, _]) = train.drawn?.movement.position();
    Some([x, y])
}

/// Where the news is of that a message in the corner tells: there is no more to read of it.
fn place_of_news(session: &Session, voice: Voice) -> Option<WorldPoint> {
    let town = match voice {
        Voice::City(
            CityNews::Offers { city, .. }
            | CityNews::Paid { city, .. }
            | CityNews::NotYet { city, .. },
        ) => city,
        Voice::Company(CompanyNews::Opened { towns, .. }) => towns[1],
        _ => return None,
    };
    session.places().get(town).map(|place| place.at)
}

/// The date of a tick that is not long over.
fn date_of(session: &Session, tick: u64) -> Option<ScenarioDate> {
    let date = session.date()?;
    let month = tick / u64::from(session.rules().ticks_per_month);
    let ago = u64::from(session.month()).saturating_sub(month) as u32;
    let months = (date.year * 12 + u32::from(date.month) - 1).checked_sub(ago)?;
    Some(ScenarioDate {
        year: months / 12,
        month: (months % 12) as u8 + 1,
    })
}

fn deal_words(deal: Deal, session: &Session) -> String {
    let rival = |id: u32| {
        if session.own_number() == id {
            return format!("the {}", session.player().name);
        }
        let rivals = session.rivals();
        let one = rivals.iter().find(|one| one.id == id);
        one.map_or("another company".to_string(), |one| {
            format!("the {}", one.name)
        })
    };
    match deal {
        Deal::IssueBond => "A bond is sold for $500K".to_string(),
        Deal::RepayBond(_) => "A bond is paid back".to_string(),
        Deal::IssueShares => "New shares are sold".to_string(),
        Deal::BuyBackShares => "Shares are bought back".to_string(),
        Deal::SetDividend(cents) => {
            let sum = crate::host::cents(cents);
            format!("The dividend is {sum} a share now")
        }
        Deal::Bankruptcy => "The company declares bankruptcy".to_string(),
        Deal::BuyShares(shares) => format!("The chairman buys {shares} shares"),
        Deal::SellShares(shares) => format!("The chairman sells {shares} shares"),
        Deal::BuySharesOf { company, shares } => {
            format!("The chairman buys {shares} shares of {}", rival(company))
        }
        Deal::SellSharesOf { company, shares } => {
            format!("The chairman sells {shares} shares of {}", rival(company))
        }
        Deal::OfferMerger { company, price } => {
            format!("${price} a share is offered for {}", rival(company))
        }
        Deal::BuyRailway { company } => format!("The railway of {} is bought", rival(company)),
        Deal::TakeOver { company } => {
            format!("The chairman asks to run {}", rival(company))
        }
    }
}

/// What a train is called: the name the player gave it, or its number.
fn train_called(session: &Session, train: usize) -> String {
    let name = session.train_name(train);
    name.map_or_else(|| format!("Train {train}"), str::to_string)
}
