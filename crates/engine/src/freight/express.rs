//! Passengers, mail and troops: groups with a place of their own to go to
//! (`docs/evidence/express-v1.md`, #399).
//!
//! Houses, shops and works send out small groups, a fifth of a load each, to a
//! building somewhere else, whether a railway is there or not. A group waits where it
//! is for a year or two and boards a train that brings it nearer, by what the stations
//! know of the ways of the trains. It changes trains where it must. What it pays is
//! settled as it sets out: by the distance as the crow flies and the speed of the
//! time, and each train gets the share of the way it carries it.
//!
//! The rules are the executable's; the addresses beside them are its functions. The
//! draws are a stream of their own, so the goods beside them do not change.

use std::collections::BTreeMap;

use super::{Freight, IndustryOwner, QUARTERS_A_MONTH, QUARTERS_A_WEEK};
use crate::rng::SplitMix64;

/// The names of the three, in the order of the executable's tables.
pub const KINDS: [&str; 3] = ["Passengers", "Mail", "Troops"];

/// Groups to a load, which is a car's (`0x0047e690`).
const GROUPS_A_LOAD: f32 = 5.0;
/// Groups a month for each weight of a building (`0x005f3424`).
const SENT: [f64; 3] = [0.25, 0.12, 1.3];
/// Weeks a group waits (`0x005f2adc`), of which a month has four.
pub const PATIENCE: [u8; 3] = [72, 62, 102];
/// What the way is multiplied by for each (`0x005f2ad0`).
const WORTH: [f32; 3] = [1.0, 1.3, 0.6];
/// The usual speed of each kind, of that of the time (`0x00433bd0`).
const PACE: [f64; 3] = [0.9, 1.05, 0.7];
/// The speed of the time in miles an hour, by year (`0x005f3980`). The dip in 1930
/// is the original's.
const SPEEDS: [(i32, i32); 22] = [
    (0, 0),
    (1800, 10),
    (1810, 15),
    (1820, 20),
    (1830, 25),
    (1840, 38),
    (1850, 45),
    (1860, 50),
    (1870, 55),
    (1880, 60),
    (1890, 65),
    (1900, 70),
    (1910, 75),
    (1920, 80),
    (1930, 65),
    (1940, 90),
    (1950, 95),
    (1960, 95),
    (1970, 95),
    (1980, 100),
    (1990, 110),
    (2000, 123),
];
/// Groups and how far they go, by the pieces of track on the map: from so many on, so
/// much (`0x004101e0`). More railway, more travel.
const CROWD: [(usize, f64); 11] = [
    (0, 0.5),
    (150, 0.6),
    (300, 0.7),
    (600, 0.8),
    (900, 0.86),
    (1_200, 0.92),
    (1_900, 0.89),
    (3_000, 0.86),
    (4_500, 0.83),
    (6_000, 0.8),
    (8_000, 0.77),
];
/// How far a group looks, by a draw of 0 to 100: up to so much, so many terrain
/// cells (`0x0040fef0`).
const LOOKS: [(i32, f64); 9] = [
    (20, 50.0),
    (30, 70.0),
    (40, 100.0),
    (50, 140.0),
    (60, 190.0),
    (70, 250.0),
    (80, 320.0),
    (90, 400.0),
    (101, 9_999.0),
];
const LEAST_LOOK: f64 = 50.0;
/// A place no further than this is walked to.
const WALK: i64 = 15;
/// A place this inviting is taken at once.
const INVITING: f32 = 40.0;
/// How much more a place near a station invites.
const SERVED: f32 = 1.8;
/// Minutes of a month, by which what a station knows of a way grows old.
const MONTH: f32 = 40_320.0;
/// How far a post office, a hotel, a tavern or a restaurant may be from the station it serves,
/// in terrain cells (`0x0047fef0`).
const POST_REACH: f64 = 7.0;
/// The chance of a restaurant, a hotel and a tavern, by [`Visit`], to take the money of a
/// group (`0x005f2ae8`).
const CHANCES: [[f32; 3]; INNS.len()] = [[0.3, 0.3, 0.3], [0.1, 0.4, 0.3], [0.4, 0.2, 0.3]];
/// The houses that live by the passengers of a station, in the order of the chances, as what
/// events do to them is named: what a group leaves there (`0x0040d380`).
pub const INNS: [(&str, f64); 3] = [
    ("restaurant-revenue", 600.0),
    ("hotel-revenue", 1_800.0),
    ("tavern-revenue", 300.0),
];

/// What brings a group of passengers to a station.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Visit {
    SetsOut,
    Changes,
    Arrives,
}

/// What a type of building is to the three.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Draw {
    /// How much it invites each.
    pub wants: [f32; 3],
    /// How many of each set out from it.
    pub sends: [f32; 3],
    /// A post office: mail waits longer at a station near it.
    pub post: bool,
    /// Which of [`INNS`] it is.
    pub inn: Option<usize>,
}

/// A fifth of a load with a place to go to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Party {
    /// Index in [`KINDS`].
    pub kind: usize,
    /// The coarse cell it waits in.
    pub cell: usize,
    /// The building it goes to, and that one's cell.
    pub to: usize,
    pub goal: usize,
    /// Weeks it still waits.
    pub patience: u8,
    /// The part of the way that is paid for, of 255.
    pub used: u8,
    /// Dollars for the whole way.
    pub value: f32,
}

impl Party {
    /// Its patience after the days from one to another aboard a train: a week more a
    /// month (`0x004675a0`).
    pub fn ride(&mut self, from: u64, to: u64) {
        for day in from + 1..=to {
            if day % 28 == 14 && self.patience < PATIENCE[self.kind] {
                self.patience += 1;
            }
        }
    }
}

/// Who waits at a station for one place.
#[derive(Debug, Clone, PartialEq)]
pub struct Waiting {
    /// Index in [`KINDS`].
    pub kind: usize,
    /// The town or region they go to, and its cells they go to.
    pub town: u16,
    pub goals: Vec<usize>,
    pub loads: f32,
    /// Dollars for the rest of the way, all together.
    pub value: f32,
}

/// The three on a map.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Express {
    /// By the map's kinds of building.
    draws: Vec<Draw>,
    rng: SplitMix64,
    /// The pieces of track on the map.
    track: usize,
    /// Those who wait, in the order they set out or came.
    pub parties: Vec<Party>,
    /// By station, by kind: the minutes to each other station by the trains, as far
    /// as it knows.
    ways: Vec<[Vec<f32>; 3]>,
    /// Derived: the stations near each cell that has one.
    near: BTreeMap<usize, Vec<usize>>,
    /// Derived: whether a station has a post office.
    post: Vec<bool>,
    /// Derived: by station, its [`INNS`] with how far off each is.
    inns: Vec<[Vec<(usize, f32)>; INNS.len()]>,
    /// The houses where a group left money since they were asked for.
    visits: Vec<usize>,
    /// The places of service towers and maintenance sheds, whoever has them, in terrain
    /// cells: to those who choose where to go each is a large station more. Empty in games
    /// where they are not ([`Freight::let_serve`]).
    posts: Vec<[f64; 2]>,
    /// Derived: which of those are near each cell that has one.
    by_posts: BTreeMap<usize, Vec<usize>>,
    /// Derived: the buildings that stand, in the order of the original's list. `None` in games
    /// that go by the engine's own, where those that are gone keep their places.
    list: Option<Vec<usize>>,
}

/// The speed of the time in a year.
fn speed(year: i32) -> f64 {
    let Some(next) = SPEEDS.iter().position(|(until, _)| year <= *until) else {
        return f64::from(SPEEDS[SPEEDS.len() - 1].1);
    };
    let Some(before) = next.checked_sub(1) else {
        return f64::from(SPEEDS[1].1);
    };
    let ((from, slow), (to, fast)) = (SPEEDS[before], SPEEDS[next]);
    let part = f64::from(year - from) / f64::from((to - from).max(1));
    let part = if (0.0..=1.0).contains(&part) {
        part
    } else {
        0.0
    };
    f64::from(fast) * part + f64::from(slow) * (1.0 - part)
}

/// Dollars a terrain cell of way in a year: less as trains get faster (`0x00433bd0`).
fn rate(kind: usize, year: i32) -> f32 {
    let usual = speed(year) * PACE[kind];
    ((50.0 / usual * 0.7 + 0.3) * 75.0) as f32
}

/// The part of its fare a car of the three keeps each day: the faster the time, the
/// more a slow train loses.
pub fn keeps(kind: usize, year: i32) -> f64 {
    let usual = speed(year) * PACE[kind];
    let loss = (usual / 50.0 * 0.65 + 0.35) * 0.001_190_483_570_098_877;
    let loss = (loss.max(0.000_1) * 1.15).min(0.15);
    f64::from((1.0 - loss) as f32)
}

/// Whole terrain cells between two places.
fn cells_between(a: (f64, f64), b: (f64, f64)) -> u32 {
    let side = |a: f64, b: f64| (a.trunc() as i64).abs_diff(b.trunc() as i64);
    let (x, z) = (side(a.0, b.0), side(a.1, b.1));
    (x * x + z * z).isqrt() as u32
}

/// The cells near a service tower or a maintenance shed at a place, in terrain cells: those of
/// a large station there.
pub fn post_cells(ground: &super::Ground, [x, z]: [f64; 2]) -> Vec<usize> {
    let cells = super::stops::reach(ground, x, z, super::stops::LARGE);
    cells.into_iter().map(|(cell, _)| cell).collect()
}

impl Express {
    fn new(draws: Vec<Draw>, seed: u64) -> Express {
        Express {
            draws,
            // Another stream than the goods'.
            rng: SplitMix64::new(seed ^ 0x5ca1_ab1e_0dd5_ba11),
            track: 0,
            parties: Vec::new(),
            ways: Vec::new(),
            near: BTreeMap::new(),
            post: Vec::new(),
            inns: Vec::new(),
            visits: Vec::new(),
            posts: Vec::new(),
            by_posts: BTreeMap::new(),
            list: None,
        }
    }

    /// A group of passengers at a station may leave its money at one house near it
    /// (`0x00467a10`): one draw says at which kind, if any, and of more than one of that kind
    /// each draws for it, the near ones with better luck. One far off may get nothing though it
    /// stands alone. A game without such houses draws nothing.
    fn visit(&mut self, station: usize, visit: Visit) {
        let Some(inns) = self.inns.get(station) else {
            return;
        };
        if inns.iter().all(Vec::is_empty) {
            return;
        }
        let mut left = self.rng.between(1, 99) as f32 / 100.0;
        for (inns, chances) in inns.iter().zip(CHANCES) {
            left -= chances[visit as usize];
            if left < 0.0 {
                let mut best = (5_000.0, None);
                for (building, away) in inns {
                    let drawn = (away + 3.0) * self.rng.between(1, 1_000) as f32;
                    if drawn < best.0 {
                        best = (drawn, Some(*building));
                    }
                }
                self.visits.extend(best.1);
                return;
            }
        }
    }

    fn posts_near(&self, cell: usize) -> &[usize] {
        self.by_posts.get(&cell).map_or(&[], Vec::as_slice)
    }

    fn stations_near(&self, cell: usize) -> &[usize] {
        self.near.get(&cell).map_or(&[], Vec::as_slice)
    }

    fn way(&self, from: usize, to: usize, kind: usize) -> f32 {
        self.ways[from][kind][to]
    }

    /// A station learns of a way to another, if it is the shortest it knows
    /// (`0x0047db30`).
    fn learn(&mut self, from: usize, to: usize, kind: usize, minutes: f32) {
        let known = &mut self.ways[from][kind][to];
        *known = known.min(minutes);
    }

    /// At a month's end each station's ways grow a month older, and it asks the
    /// stations it can reach where they can (`0x0047df70`).
    fn pass_on(&mut self) {
        let count = self.ways.len();
        for from in 0..count {
            for kind in 0..KINDS.len() {
                let mut own = std::mem::take(&mut self.ways[from][kind]);
                for by in 0..count {
                    if own[by] == f32::INFINITY {
                        continue;
                    }
                    own[by] += MONTH;
                    let there = own[by];
                    for (known, onward) in own.iter_mut().zip(&self.ways[by][kind]) {
                        *known = known.min(there + *onward);
                    }
                    own[from] = f32::INFINITY;
                }
                self.ways[from][kind] = own;
            }
        }
    }

    /// Weighs who waits near `from` for a train that goes on to `to`: those who get
    /// nearer by it, up to so many, the dearest first, with what they pay and the
    /// part of the way it is (`0x0047e690`, `0x004676a0`).
    fn bound(
        &self,
        from: (usize, &[(usize, f32)]),
        to: usize,
        kind: usize,
        most: usize,
        between: &dyn Fn(usize, usize) -> u32,
    ) -> Vec<(f32, usize, u8)> {
        let (from, cells) = from;
        let mut found: Vec<(f32, usize, u8)> = Vec::new();
        // What a goal's cell comes to is the same for all who go there.
        let mut parts: BTreeMap<usize, Option<f32>> = BTreeMap::new();
        for (index, party) in self.parties.iter().enumerate() {
            if party.kind != kind || !cells.iter().any(|(cell, _)| *cell == party.cell) {
                continue;
            }
            let part = parts.entry(party.goal).or_insert_with(|| {
                let there = self.stations_near(party.goal);
                let left = there.iter().map(|end| self.way(from, *end, kind));
                let left = left.fold(f32::INFINITY, f32::min);
                let (mut then, mut last) = (f32::INFINITY, None);
                for &end in there {
                    let way = if end == to {
                        0.0
                    } else {
                        self.way(to, end, kind)
                    };
                    if way < then {
                        (then, last) = (way, Some(end));
                    }
                }
                let last = last.filter(|_| then < left)?;
                if last == to {
                    return Some(1.0);
                }
                let done = between(from, to).max(1) as f32;
                Some(done / (done + between(to, last).max(1) as f32))
            });
            let Some(part) = *part else {
                continue;
            };
            let used = (f64::from(party.used) / 255.0).min(0.95) as f32;
            let share = ((1.0 - used) * part * 255.0) as i32;
            let share = share.max(1).min((255 - i32::from(party.used)).max(1));
            found.push((share as f32 / 255.0 * party.value, index, share as u8));
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        found.truncate(most);
        found
    }

    /// The state as lines of the freight's text.
    pub fn write(&self, out: &mut String) {
        use std::fmt::Write;
        let _ = writeln!(out, "express {:016x} {}", self.rng.state, self.track);
        for party in &self.parties {
            let _ = writeln!(
                out,
                "party {} {} {} {} {} {} {:08x}",
                party.kind,
                party.cell,
                party.to,
                party.goal,
                party.patience,
                party.used,
                party.value.to_bits()
            );
        }
        for (station, kinds) in self.ways.iter().enumerate() {
            for (kind, ways) in kinds.iter().enumerate() {
                if ways.iter().all(|way| *way == f32::INFINITY) {
                    continue;
                }
                let _ = write!(out, "ways {station} {kind}");
                for way in ways {
                    let _ = write!(out, " {:x}", way.to_bits());
                }
                out.push('\n');
            }
        }
    }
}

impl Freight {
    /// Lets passengers, mail and troops set out from the buildings, before the
    /// warm-up. `draws` is by the map's kinds of building.
    pub fn let_travel(&mut self, draws: Vec<Draw>, seed: u64) {
        if draws.len() == self.map.kinds.len() {
            self.express = Some(Box::new(Express::new(draws, seed)));
        }
    }

    /// Has those wait who wait in a save, whose buildings have these slots. Who is aboard a
    /// train is not among them.
    pub(crate) fn wait_as_saved(&mut self, groups: &[rt3_kit::express::Group], slots: &[usize]) {
        let Some(express) = &mut self.express else {
            return;
        };
        let place: BTreeMap<usize, usize> = (slots.iter().enumerate())
            .map(|(index, slot)| (*slot, index))
            .collect();
        let party = |group: &rt3_kit::express::Group| {
            let (at, to) = (
                *place.get(&usize::from(group.at))?,
                *place.get(&usize::from(group.to))?,
            );
            Some(Party {
                kind: usize::from(group.kind),
                cell: self.works.get(at)?.cell,
                to,
                goal: self.works.get(to)?.cell,
                patience: u8::try_from(group.patience).ok().filter(|left| *left > 0)?,
                used: group.used,
                value: group.value,
            })
        };
        let waiting = groups.iter().filter(|group| group.train == 0);
        express.parties = waiting
            .filter_map(party)
            .filter(|party| party.kind < KINDS.len())
            .collect();
    }

    /// The stations that a house for passengers or mail serves from a place, in terrain cells,
    /// by their ids.
    pub fn served_from(&self, [x, z]: [f64; 2]) -> Vec<usize> {
        let near = |stop: &&super::stops::Stop| {
            let (x, z) = (x - stop.x, z - stop.z);
            x * x + z * z <= POST_REACH * POST_REACH
        };
        let stops = self.stops.list.iter().filter(near);
        stops.map(|stop| stop.id).collect()
    }

    /// Whether a type of building keeps accounts: the industries, and what serves a station's
    /// passengers and mail.
    pub(crate) fn keeps_accounts(&self, kind: usize) -> bool {
        let serves = |express: &Express| {
            let draw = express.draws.get(kind);
            draw.is_some_and(|draw| draw.post || draw.inn.is_some())
        };
        self.map.kinds[kind].industry || self.express.as_deref().is_some_and(serves)
    }

    /// Writes down what the groups left at the houses near the stations since the last time,
    /// each kind's money multiplied by its part of `dear`. What the company's have of it.
    pub(crate) fn take_visits(&mut self, dear: [f64; INNS.len()]) -> f64 {
        let Some(express) = &mut self.express else {
            return 0.0;
        };
        let mut earned = 0.0;
        for building in std::mem::take(&mut express.visits) {
            let works = &mut self.works[building];
            let Some(inn) = express.draws[works.kind].inn else {
                continue;
            };
            let left = INNS[inn].1 * dear[inn];
            works.books.revenue[0] += left as f32;
            if works.owner == IndustryOwner::Player {
                earned += left;
            }
        }
        earned
    }

    /// Whether any group left money that was not taken yet.
    pub(crate) fn was_visited(&self) -> bool {
        (self.express.as_deref()).is_some_and(|express| !express.visits.is_empty())
    }

    /// Tells how many pieces of track there are now.
    pub fn count_track(&mut self, pieces: usize) {
        if let Some(express) = &mut self.express {
            express.track = pieces;
        }
    }

    /// Whether they do.
    pub fn has_express(&self) -> bool {
        self.express.is_some()
    }

    /// Which of the three a cargo is.
    pub fn express_kind(&self, cargo: usize) -> Option<usize> {
        let name = &self.map.cargo.get(cargo)?.name;
        KINDS
            .iter()
            .position(|kind| kind.eq_ignore_ascii_case(name))
    }

    /// Finds again which stations are near a cell and near a post office.
    pub(super) fn survey_express(&mut self) {
        let Some(mut express) = self.express.take() else {
            return;
        };
        express.near.clear();
        express.post.clear();
        express.inns.clear();
        for (index, stop) in self.stops.list.iter().enumerate() {
            for (cell, _) in &stop.cells {
                express.near.entry(*cell).or_default().push(index);
            }
            let (mut post, mut inns) = (false, <[Vec<_>; INNS.len()]>::default());
            for (building, placed) in self.standing() {
                let draw = &express.draws[placed.kind];
                if !draw.post && draw.inn.is_none() {
                    continue;
                }
                let (x, z) = (placed.x - stop.x, placed.z - stop.z);
                let square = x * x + z * z;
                if square <= POST_REACH * POST_REACH {
                    post |= draw.post;
                    if let Some(inn) = draw.inn {
                        inns[inn].push((building, square.sqrt() as f32));
                    }
                }
            }
            express.post.push(post);
            express.inns.push(inns);
        }
        self.express = Some(express);
    }

    /// Has the towers and sheds at these places, in terrain cells, count as large stations
    /// that no train calls at, as the original does: its reach asks for a small and a medium
    /// one and takes all others for large (`0x0047f320`).
    pub fn let_serve(&mut self, posts: &[[f64; 2]]) {
        let ground = &self.map.ground;
        if let Some(express) = &mut self.express {
            express.posts = posts.to_vec();
            express.by_posts.clear();
            for (index, [x, z]) in posts.iter().enumerate() {
                for cell in post_cells(ground, [*x, *z]) {
                    express.by_posts.entry(cell).or_default().push(index);
                }
            }
        }
    }

    /// A station was put up, the last of the list.
    pub(super) fn open_ways(&mut self) {
        if let Some(express) = &mut self.express {
            for ways in express.ways.iter_mut().flatten() {
                ways.push(f32::INFINITY);
            }
            let count = express.ways.len() + 1;
            express
                .ways
                .push([(); 3].map(|()| vec![f32::INFINITY; count]));
        }
        self.survey_express();
    }

    /// The station at a place in the list is gone.
    pub(super) fn close_ways(&mut self, index: usize) {
        if let Some(express) = &mut self.express {
            express.ways.remove(index);
            for ways in express.ways.iter_mut().flatten() {
                ways.remove(index);
            }
        }
        self.survey_express();
    }

    /// The end of a week for the three: a quarter of the buildings send some out, and
    /// those who wait lose patience (`0x0040a910`).
    pub(super) fn week_of_express(&mut self, first: usize, end: u64) {
        let Some(mut express) = self.express.take() else {
            return;
        };
        let list = self.slots.as_ref();
        express.list = list.map(|slots| slots.iter().copied().flatten().collect());
        for index in (first..self.works.len()).step_by(4) {
            if !self.works[index].gone {
                self.send_out(&mut express, index);
            }
        }
        let mut waiting = std::mem::take(&mut express.parties);
        let week = end / QUARTERS_A_WEEK % 4;
        let spares = |party: &Party| {
            // Where a post office serves the station, mail loses every other week.
            party.kind == 1
                && week % 2 == 1
                && (express.stations_near(party.cell).iter()).any(|station| express.post[*station])
        };
        waiting.retain_mut(|party| {
            if !spares(party) {
                party.patience = party.patience.saturating_sub(1);
            }
            party.patience > 0
        });
        express.parties = waiting;
        if end.is_multiple_of(QUARTERS_A_MONTH) {
            express.pass_on();
        }
        self.express = Some(express);
    }

    /// The groups a building sends out in a month (`0x004101e0`).
    fn send_out(&self, express: &mut Express, index: usize) {
        let works = &self.works[index];
        let (kind, year) = (&self.map.kinds[works.kind], self.year());
        let mut crowd = CROWD.iter().rev();
        let crowd = crowd.find(|(from, _)| express.track >= *from);
        let crowd = crowd.map_or(0.5, |(_, part)| *part);
        for (which, name) in KINDS.iter().enumerate() {
            let sends = f64::from(express.draws[works.kind].sends[which]);
            if sends <= 0.0 {
                continue;
            }
            let named = |cargo: &super::Cargo| cargo.name.eq_ignore_ascii_case(name);
            let cargo = self.map.cargo.iter().position(named);
            let boost = cargo.map_or(1.0, |cargo| {
                self.output_factor(index, kind.is_factory(), cargo)[0]
            });
            let mut left = sends * SENT[which] * crowd * boost;
            // Cars and aeroplanes take passengers away.
            if which == 0 {
                left *= match year {
                    1958.. => 0.443_556,
                    1920.. => 0.666,
                    _ => 1.0,
                };
            }
            while left > 0.0
                && (left > 1.0 || f64::from(express.rng.between(0, 1_000)) <= left * 1_000.0)
            {
                left -= 1.0;
                self.set_out(express, index, which, crowd, year);
            }
        }
    }

    /// One group chooses where to go (`0x0040fef0`): it looks at the buildings from
    /// one at random on, no nearer than a walk and no further than it cares to go.
    fn set_out(&self, express: &mut Express, index: usize, kind: usize, crowd: f64, year: i32) {
        let buildings = &self.map.buildings;
        let count = express.list.as_ref().map_or(buildings.len(), Vec::len);
        let start = express.rng.between(0, count as i32 - 1) as usize;
        let draw = express.rng.between(0, 100);
        let look = LOOKS.iter().find(|(until, _)| draw < *until);
        let look = (look.map_or(9_999.0, |(_, cells)| *cells) * crowd).max(LEAST_LOOK) as i64;
        let from = &buildings[index];
        let (mut best, mut chosen) = (-1i64, None);
        for step in 0..count {
            let to = (start + step) % count;
            let to = express.list.as_ref().map_or(to, |list| list[to]);
            let place = &buildings[to];
            let invites = express.draws[place.kind].wants[kind];
            if invites <= 0.0 || to == index || self.works[to].gone {
                continue;
            }
            let away = ((place.x - from.x).abs() + (place.z - from.z).abs()) as i64;
            if away <= WALK || away > look {
                continue;
            }
            let mut invites = express.rng.between(1, 20) as f32 * invites;
            let there = self.works[to].cell;
            if !(express.stations_near(there).is_empty() && express.posts_near(there).is_empty()) {
                invites = (f64::from(invites) * f64::from(SERVED)) as f32;
            }
            if invites as i64 >= best {
                chosen = Some(to);
                if invites >= INVITING {
                    break;
                }
                best = invites as i64;
            }
            if step > count / 10 + 1 {
                break;
            }
        }
        let Some(to) = chosen else {
            return;
        };
        let (cell, goal) = (self.works[index].cell, self.works[to].cell);
        // One station serves both: nobody takes a train for that (`0x0040fbe0`).
        let shared = |from: &[usize], to: &[usize]| from.iter().any(|one| to.contains(one));
        if shared(express.stations_near(cell), express.stations_near(goal))
            || shared(express.posts_near(cell), express.posts_near(goal))
        {
            return;
        }
        let way = cells_between((from.x, from.z), (buildings[to].x, buildings[to].z));
        express.parties.push(Party {
            kind,
            cell,
            to,
            goal,
            patience: PATIENCE[kind],
            used: 0,
            value: (way as f32 * rate(kind, year) + 1_000.0) * WORTH[kind],
        });
    }

    fn stop_index(&self, id: usize) -> Option<usize> {
        self.stops.list.iter().position(|stop| stop.id == id)
    }

    /// The whole terrain cells between two stations of the list.
    fn between_stops(&self, a: usize, b: usize) -> u32 {
        let place = |index: usize| (self.stops.list[index].x, self.stops.list[index].z);
        cells_between(place(a), place(b))
    }

    /// The groups at a station for a train to another, as [`Express::bound`].
    fn bound(&self, from: usize, to: usize, kind: usize, loads: f32) -> Vec<(f32, usize, u8)> {
        let ends = self.stop_index(from).zip(self.stop_index(to));
        let (Some(express), Some((from, to))) = (&self.express, ends) else {
            return Vec::new();
        };
        let most = ((loads + 0.001) * GROUPS_A_LOAD) as usize;
        let cells = &self.stops.list[from].cells;
        express.bound((from, cells), to, kind, most, &|a, b| {
            self.between_stops(a, b)
        })
    }

    /// Loads of one of the three that would board at a station for another, at most
    /// one, and what they pay before the terms of the game.
    pub fn would_board(&self, from: usize, to: usize, kind: usize) -> (f32, f32) {
        let found = self.bound(from, to, kind, 1.0);
        let value = found.iter().fold(0.0, |sum, one| sum + one.0);
        (found.len() as f32 / GROUPS_A_LOAD, value)
    }

    /// Lets up to so many loads board. Each group pays its share of the way, times
    /// `comfort`.
    pub fn board(
        &mut self,
        (from, to): (usize, usize),
        kind: usize,
        loads: f32,
        comfort: f32,
    ) -> (f32, Vec<Party>) {
        let found = self.bound(from, to, kind, loads);
        let station = self.stop_index(from);
        let (Some(express), Some(station)) = (&mut self.express, station) else {
            return (0.0, Vec::new());
        };
        let mut gone = vec![false; express.parties.len()];
        let (mut value, mut aboard) = (0.0f32, Vec::with_capacity(found.len()));
        for (pays, index, share) in found {
            value += pays * comfort;
            let mut party = express.parties[index];
            party.used = party.used.saturating_add(share);
            aboard.push(party);
            gone[index] = true;
            // Not again where it only goes on.
            if kind == 0 && party.used == share {
                express.visit(station, Visit::SetsOut);
            }
        }
        if !aboard.is_empty() {
            let mut gone = gone.into_iter();
            express.parties.retain(|_| !gone.next().unwrap_or(false));
        }
        (value, aboard)
    }

    /// Everybody aboard gets off at a station: who is there is done, and the others
    /// wait for the next train (`0x004adde0`).
    pub fn alight(&mut self, at: usize, parties: Vec<Party>) {
        let Some(index) = self.stop_index(at) else {
            return;
        };
        let cell = self.stops.list[index].cell;
        if let Some(express) = &mut self.express {
            for mut party in parties {
                let there = express.stations_near(party.goal).contains(&index);
                if party.kind == 0 {
                    express.visit(index, [Visit::Changes, Visit::Arrives][usize::from(there)]);
                }
                if !there {
                    party.cell = cell;
                    express.parties.push(party);
                }
            }
        }
    }

    /// A train came from one station to another in so many minutes, with room for
    /// some of the three (`0x004adf30`).
    pub fn learn_way(&mut self, from: usize, to: usize, kinds: [bool; 3], minutes: f32) {
        let ends = self.stop_index(from).zip(self.stop_index(to));
        let Some((from, to)) = ends.filter(|(from, to)| from != to) else {
            return;
        };
        if let Some(express) = &mut self.express {
            for kind in (0..KINDS.len()).filter(|kind| kinds[*kind]) {
                express.learn(from, to, kind, minutes);
            }
        }
    }

    /// A train was given its stops, and what it takes from each: the stations guess
    /// how long it will take between them, by far too long (`0x004a89a0`).
    pub fn announce(&mut self, stops: &[(usize, [bool; 3])]) {
        for (index, (from, kinds)) in stops.iter().enumerate() {
            let to = stops[(index + 1) % stops.len()].0;
            let ends = self.stop_index(*from).zip(self.stop_index(to));
            if let Some((a, b)) = ends {
                let way = f64::from(self.between_stops(a, b).max(1));
                let minutes = (way / 25.0 + 0.4) * 483_840.0;
                self.learn_way(*from, to, *kinds, minutes as f32);
            }
        }
    }

    /// The minutes from a station to another by the trains for one of the three, as
    /// far as it knows.
    pub fn known_way(&self, from: usize, to: usize, kind: usize) -> Option<f32> {
        let (from, to) = (self.stop_index(from)?, self.stop_index(to)?);
        let way = self.express.as_ref()?.way(from, to, kind);
        (way != f32::INFINITY).then_some(way)
    }

    /// Everybody of the three who waits, in the order they came.
    pub fn parties(&self) -> &[Party] {
        self.express
            .as_ref()
            .map_or(&[], |express| &express.parties)
    }

    /// Who waits near a station and has to go further than it, by kind and by the town
    /// they go to.
    pub fn waiting(&self, id: usize) -> Vec<Waiting> {
        let (Some(express), Some(index)) = (&self.express, self.stop_index(id)) else {
            return Vec::new();
        };
        let stop = &self.stops.list[index];
        let mut found: BTreeMap<(usize, u16), Waiting> = BTreeMap::new();
        for party in &express.parties {
            let here = stop.cells.iter().any(|(cell, _)| *cell == party.cell);
            if !here || express.stations_near(party.goal).contains(&index) {
                continue;
            }
            let town = self.map.buildings[party.to].town;
            let line = found.entry((party.kind, town)).or_insert_with(|| Waiting {
                kind: party.kind,
                town,
                goals: Vec::new(),
                loads: 0.0,
                value: 0.0,
            });
            line.loads += 1.0 / GROUPS_A_LOAD;
            line.value += (1.0 - f32::from(party.used) / 255.0) * party.value;
            if !line.goals.contains(&party.goal) {
                line.goals.push(party.goal);
            }
        }
        found.into_values().collect()
    }

    /// The stations that serve a coarse cell, by their ids.
    pub fn stations_for(&self, cell: usize) -> Vec<usize> {
        let near = self
            .express
            .as_ref()
            .map(|express| express.stations_near(cell));
        let near = near.unwrap_or_default().iter();
        near.map(|index| self.stops.list[*index].id).collect()
    }

    /// Takes a line of the state's text that [`Express::write`] wrote. `None` for
    /// another line, `Some(false)` for one that does not fit.
    pub(super) fn read_express(&mut self, line: &str) -> Option<bool> {
        let mut fields = line.split(' ');
        let kind = fields.next()?;
        if !matches!(kind, "express" | "party" | "ways") {
            return None;
        }
        let (cells, buildings) = (self.map.ground.cells(), self.works.len());
        let mut read = || -> Option<()> {
            let express = self.express.as_mut()?;
            let bits = |field: &str| u32::from_str_radix(field, 16).ok().map(f32::from_bits);
            match kind {
                "express" => {
                    express.rng.state = u64::from_str_radix(fields.next()?, 16).ok()?;
                    express.track = fields.next()?.parse().ok()?;
                }
                "party" => {
                    let mut number = || fields.next()?.parse::<usize>().ok();
                    let party = Party {
                        kind: number().filter(|kind| *kind < KINDS.len())?,
                        cell: number().filter(|cell| *cell < cells)?,
                        to: number().filter(|to| *to < buildings)?,
                        goal: number().filter(|cell| *cell < cells)?,
                        patience: number()?.try_into().ok()?,
                        used: number()?.try_into().ok()?,
                        value: bits(fields.next()?)?,
                    };
                    express.parties.push(party);
                }
                _ => {
                    let station: usize = fields.next()?.parse().ok()?;
                    let kind: usize = fields.next()?.parse().ok()?;
                    let ways = express.ways.get_mut(station)?.get_mut(kind)?;
                    let found: Vec<f32> = fields.by_ref().map(bits).collect::<Option<_>>()?;
                    if found.len() != ways.len() {
                        return None;
                    }
                    *ways = found;
                }
            }
            Some(())
        };
        Some(read().is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Maps and saves of the original hold the rates of their start years (the
    /// scenario record's words at `0x7d`): *Go West!* as shipped and as saved in
    /// play, *Coast to Coast*, *Pacific NW* and *Greenland Growing*.
    #[test]
    fn the_rates_are_those_the_maps_and_saves_hold() {
        for (year, held) in [
            (1830, [139.167, 122.5, 172.5]),
            (1829, [141.548, 124.541, 175.561]),
            (1895, [65.71, 59.537, 78.056]),
            (1930, [67.372, 60.962, 80.192]),
            (2050, [46.213, 42.825, 52.988]),
        ] {
            for (kind, held) in held.into_iter().enumerate() {
                let rate = f64::from(rate(kind, year));
                assert!((rate - held).abs() < 0.001, "{year} {kind}: {rate}");
            }
        }
    }

    #[test]
    fn a_way_is_counted_in_whole_cells() {
        assert_eq!(cells_between((1.9, 2.0), (4.0, 6.9)), 5);
        assert_eq!(cells_between((0.0, 0.0), (1.0, 1.0)), 1);
        assert_eq!(cells_between((3.0, 3.0), (3.9, 3.9)), 0);
    }

    /// Three stations in a row whose trains run between neighbours only: a station
    /// hears of the third from the second.
    #[test]
    fn stations_hear_of_ways_from_each_other_and_forget_them_slowly() {
        let mut express = Express::new(Vec::new(), 1);
        express.ways = (0..3)
            .map(|_| [(); 3].map(|()| vec![f32::INFINITY; 3]))
            .collect();
        express.learn(0, 1, 0, 100.0);
        express.learn(1, 0, 0, 100.0);
        express.learn(1, 2, 0, 300.0);
        express.learn(1, 2, 0, 200.0);
        express.learn(1, 2, 0, 900.0);
        express.pass_on();
        assert_eq!(express.way(0, 1, 0), 100.0 + MONTH);
        // What it hears of a station later in the list grows older at once, as there.
        assert_eq!(express.way(0, 2, 0), 300.0 + 2.0 * MONTH);
        assert_eq!(express.way(0, 0, 0), f32::INFINITY, "not to itself");
        assert_eq!(express.way(2, 0, 0), f32::INFINITY, "no train comes back");
        assert_eq!(express.way(0, 2, 1), f32::INFINITY, "no mail is carried");
    }

    #[test]
    fn a_rider_gets_a_week_of_patience_a_month() {
        let mut party = Party {
            kind: 0,
            cell: 0,
            to: 0,
            goal: 0,
            patience: 10,
            used: 0,
            value: 0.0,
        };
        party.ride(0, 13);
        assert_eq!(party.patience, 10);
        party.ride(13, 42);
        assert_eq!(party.patience, 12);
        party.ride(42, 28 * 100);
        assert_eq!(party.patience, 72);
    }
}
