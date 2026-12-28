//! What the scripted player gives up of the railway its map started it with (#425), by one
//! declared rule that knows nothing of a single scenario:
//!
//! - It looks at the inherited track, stations and service buildings. What no train uses, nor
//!   used when a quarter ended three to six months ago, is idle.
//! - Idle track goes a line at a time, that which saves most for its price first, where
//!   the upkeep it saves is as large a part of its price each year as a new line should
//!   bring, 12 %, and twice the price in the years that are left. So do stations and
//!   service buildings.
//! - Nothing goes that a train needs, nor what the goal counts: miles of track, or towns
//!   and territories that hang together. Where the goal asks for profit or for the
//!   company's worth, what leaves the books has to be saved too, unless the company loses
//!   money as it is.
//! - A quarter's upkeep stays in hand.
//!
//! What it built itself it keeps, as before.

use std::collections::{BTreeMap, BTreeSet};

use engine::session::{TakeDown, TakenDown, A_BUILDING, A_PIECE};
use engine::track::Stretch;

use super::Player;
use crate::goal::{Goal, What};

/// The part of its price a thing should save in a year: what a new line should bring.
const WORTH_A_YEAR: f64 = 0.12;
/// How many times its price it should save in the years that are left.
const WORTH_TAKING: f64 = 2.0;

/// Something of the railway, however its numbers change: the middle of a piece of track,
/// in tenths of a unit, or a station or service building.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Thing {
    Piece([i64; 2]),
    Station(usize),
    Service(usize),
}

/// What a thing costs to take down, at least.
fn price(what: &TakeDown) -> f64 {
    match what {
        TakeDown::Track(line) => {
            let pieces: usize = line.iter().map(|one| one.to + 1 - one.from).sum();
            A_PIECE * pieces as f64
        }
        _ => A_BUILDING,
    }
}

impl Player {
    /// The month's look at what was inherited.
    pub(super) fn give_up_what_is_idle(&mut self, goal: &Goal, left: f64) {
        let railways = self.session.railways();
        if railways.is_none_or(|railways| railways.own.is_none()) {
            return;
        }
        let miles = |what: &What| matches!(what, What::Track(_));
        if goal.wants.iter().any(|want| miles(&want.what)) {
            return;
        }
        let idle = self.idle_now();
        if self.session.month().is_multiple_of(3) {
            let [before, last] = &mut self.idle;
            *before = std::mem::replace(last, idle.clone());
        }
        let idle: BTreeSet<Thing> = idle.intersection(&self.idle[0]).cloned().collect();
        if idle.is_empty() || self.spare() < A_PIECE {
            return;
        }
        let gain = |player: &Player, said: &TakenDown| player.gain(goal, said, left);
        let spare = self.spare();
        // What each would save and cost, by the books alone: to ask about every one takes
        // long, and most are worth nothing.
        let pieces = self.session.pieces();
        let worth = self.session.worth_by_piece(&pieces);
        let quick = |what: &TakeDown| {
            let of = |all: &BTreeMap<usize, f64>, id| all.get(id).copied().unwrap_or(0.0);
            let [track, stations] = worth.kept_for;
            let (value, part) = match what {
                TakeDown::Track(line) => {
                    let line = pieces.of(line).unwrap_or_default().into_iter();
                    (line.map(|piece| worth.pieces[piece]).sum(), track)
                }
                TakeDown::Station(id) => (of(&worth.stations, id), stations),
                TakeDown::Service(index) => (of(&worth.services, index), stations),
                // Nobody's: it costs nothing to keep.
                TakeDown::Building(_) => (0.0, 0.0),
            };
            let said = TakenDown {
                cost: price(what),
                written_off: value,
                upkeep: [value * part, 0.0],
                ..TakenDown::default()
            };
            gain(self, &said).filter(|_| said.cost <= spare)
        };
        let things = self.idle_things(&idle).into_iter();
        let mut found: Vec<(f64, TakeDown)> = things
            .filter_map(|what| Some((quick(&what)?, what)))
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut paid = 0.0;
        found.retain(|(_, what)| {
            let cost = price(what);
            let has = paid + cost <= spare;
            paid += if has { cost } else { 0.0 };
            has
        });
        // The lines go in one order, since each would change the numbers of the rest. What
        // they come to together is asked, and one by one where that is not to be.
        let (track, others): (Vec<TakeDown>, Vec<TakeDown>) = found
            .into_iter()
            .map(|(_, what)| what)
            .partition(|what| matches!(what, TakeDown::Track(_)));
        let may = |lines: &[Stretch]| {
            let said = self
                .session
                .check_take_down(&TakeDown::Track(lines.to_vec()));
            said.is_ok_and(|said| gain(self, &said).is_some())
        };
        let track: Vec<Vec<Stretch>> = track
            .into_iter()
            .filter_map(|what| match what {
                TakeDown::Track(line) => Some(line),
                _ => None,
            })
            .collect();
        let mut lines: Vec<Stretch> = track.concat();
        if !lines.is_empty() && !may(&lines) {
            lines.clear();
            for line in &track {
                let more = [lines.as_slice(), line].concat();
                if may(&more) {
                    lines = more;
                }
            }
        }
        let lines = (!lines.is_empty()).then_some(TakeDown::Track(lines));
        for what in lines.into_iter().chain(others) {
            let said = self.session.check_take_down(&what);
            let Some(said) = said.ok().filter(|said| gain(self, said).is_some()) else {
                continue;
            };
            if self.order(what.order()).is_err() {
                continue;
            }
            self.note(format!(
                "took down {} for ${:.0}K, ${:.0}K less a year",
                match said.pieces {
                    0 => "an idle station or service building".to_string(),
                    pieces => format!("{pieces} pieces of idle track"),
                },
                said.cost / 1e3,
                (said.upkeep[0] - said.upkeep[1]) / 1e3
            ));
            self.forget_what_is_gone();
        }
    }

    /// The part of its price that something saves in a year, where it is to go.
    fn gain(&self, goal: &Goal, said: &TakenDown, left: f64) -> Option<f64> {
        let saved = said.upkeep[0] - said.upkeep[1];
        let gain = saved / said.cost.max(1.0);
        let pays = gain > WORTH_A_YEAR && gain * left > WORTH_TAKING;
        let may = pays && self.may_go(goal, said, saved * left);
        may.then_some(gain)
    }

    /// Whether the goal lets something go that saves so much until its date.
    fn may_go(&self, goal: &Goal, said: &TakenDown, saved: f64) -> bool {
        let joins = |what: &What| {
            matches!(
                what,
                What::Line(_) | What::Joined { .. } | What::Towns(_) | What::Territories(_)
            )
        };
        let books = |what: &What| matches!(what, What::Profit(_) | What::BookValue(_));
        let asks = |of: &dyn Fn(&What) -> bool| goal.wants.iter().any(|want| of(&want.what));
        let fewer = said
            .territories
            .is_some_and(|[before, after]| after < before);
        if !said.trains.is_empty() || asks(&joins) && (fewer || !said.towns.is_empty()) {
            return false;
        }
        let books_of = self.session.books();
        let last = books_of.and_then(|books| books.profit(1));
        let loses = self.cash() < 0.0 || last.is_some_and(|profit| profit < 0.0);
        !asks(&books) || loses || saved > said.written_off + said.cost
    }

    /// What of the railway the map had no train uses now.
    pub(super) fn idle_now(&self) -> BTreeSet<Thing> {
        let session = &self.session;
        let pieces = session.pieces();
        let used = session.pieces_in_use(&pieces);
        let mut idle: BTreeSet<Thing> = (0..pieces.count())
            .filter(|piece| !used.contains(piece) && session.piece_stood(&pieces, *piece))
            .map(|piece| Thing::Piece(self.key(&pieces, piece)))
            .collect();
        let trains = session.trains();
        let stops = trains.iter().filter_map(|train| train.route);
        let stops: BTreeSet<usize> = stops
            .flat_map(|(_, schedule)| &schedule.stops)
            .map(|stop| stop.station.slot)
            .collect();
        // Where every line has to begin at one's own, the last station is what the first one
        // begins at: without it no line can be laid ever again.
        let last = self.binds && self.visible_objectives && session.built_stations().len() == 1;
        let stations = session.built_stations().iter().map(|one| one.id);
        let stations = stations.filter(|id| !last && session.stood(*id) && !stops.contains(id));
        idle.extend(stations.map(Thing::Station));
        let held = session.pieces_held(&pieces);
        let services = session.services().into_iter().filter(|index| {
            let mut around = held.iter();
            // One off the track serves nobody.
            !around.any(|(piece, what)| *what == TakeDown::Service(*index) && used.contains(piece))
        });
        idle.extend(services.map(Thing::Service));
        idle
    }

    fn key(&self, pieces: &engine::track::Pieces, piece: usize) -> [i64; 2] {
        let (path, piece) = pieces.place(piece);
        let line = pieces.line(Stretch {
            path,
            from: piece,
            to: piece,
        });
        let (first, last) = (line[0], line[line.len() - 1]);
        [0, 1].map(|axis| ((first[axis] + last[axis]) * 5.0).round() as i64)
    }

    /// The idle things that can be asked about now: whole lines of track, stations and
    /// service buildings.
    fn idle_things(&self, idle: &BTreeSet<Thing>) -> Vec<TakeDown> {
        let session = &self.session;
        let pieces = session.pieces();
        let held = session.pieces_held(&pieces);
        let free = |piece: &usize| {
            !held.contains_key(piece)
                && session.piece_stood(&pieces, *piece)
                && idle.contains(&Thing::Piece(self.key(&pieces, *piece)))
        };
        let mut left: BTreeSet<usize> = (0..pieces.count()).filter(free).collect();
        let mut found = Vec::new();
        while let Some(first) = left.first().copied() {
            let line = pieces.line_through(first, |piece| !left.contains(&piece));
            left.retain(|piece| !line.contains(piece));
            found.push(TakeDown::Track(pieces.stretches(&line)));
        }
        let stations = session.built_stations().iter().map(|one| one.id);
        let stations = stations.filter(|id| idle.contains(&Thing::Station(*id)));
        found.extend(stations.map(TakeDown::Station));
        let services = session.services().into_iter();
        let services = services.filter(|index| idle.contains(&Thing::Service(*index)));
        found.extend(services.map(TakeDown::Service));
        found
    }

    /// Lets go of what it knew of stations and lines that are no more.
    fn forget_what_is_gone(&mut self) {
        let stations = self.session.built_stations();
        for town in &mut self.towns {
            let there = |id: &usize| stations.iter().any(|station| station.id == *id);
            town.station = town.station.filter(there);
        }
        self.wires.borrow_mut().clear();
    }
}
