//! What a watcher is shown of a game, and how the view gets there: each thing that was built,
//! bought or sent off is a shot, and the view flies from one to the next.

use client_core::view::CELL_WORLD_UNITS;
use engine::money::Deal;
use engine::session::{Session, SessionOrder};
use engine::track::{distance, WorldPoint};
use rt3ctl::diary::share;
use rt3ctl::goal::few_letters;

/// Zooms, in powers of two of a cell's pixels: the whole neighbourhood, a town and its
/// surroundings, a building, and a train to ride beside.
pub(crate) const FAR: f64 = 3.0;
pub(crate) const AROUND: f64 = 5.0;
pub(crate) const NEAR: f64 = 7.0;
pub(crate) const BESIDE: f64 = 8.0;

/// Where the view is: the ground in its middle, and its zoom.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Eye {
    pub at: WorldPoint,
    pub zoom: f64,
    /// How it is turned and raised beyond the view's own steps, in degrees.
    pub lean: [f64; 2],
}

/// A way of the view from one place to another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Flight {
    from: Eye,
    to: Eye,
    /// How far it draws back on its way, and how long it takes in milliseconds.
    back: f64,
    pub ms: u64,
}

/// From nought to one, gently at both ends.
pub(crate) fn gently(part: f64) -> f64 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

fn mix(a: f64, b: f64, part: f64) -> f64 {
    a + (b - a) * part
}

impl Flight {
    /// A way for a view that is `wide` pixels across. A far one draws back, so that the
    /// ground does not rush by.
    pub fn new(from: Eye, to: Eye, wide: f64) -> Flight {
        let zoom = from.zoom.min(to.zoom);
        let pixels = distance(from.at, to.at) / CELL_WORLD_UNITS * zoom.exp2();
        let views = pixels / wide.max(1.0);
        let back = views.max(1.0).log2().min(zoom - FAR).max(0.0);
        // The shorter way round.
        let round = (to.lean[0] - from.lean[0] + 540.0).rem_euclid(360.0) - 180.0;
        let to = Eye {
            lean: [from.lean[0] + round, to.lean[1]],
            ..to
        };
        let leans = (round.abs() + (to.lean[1] - from.lean[1]).abs()) / 45.0;
        let turns = (from.zoom - to.zoom).abs() + 2.0 * back + leans;
        let ms = 350.0 * views.min(3.0) + 220.0 * turns;
        let ms = match views < 0.01 && turns < 0.01 {
            true => 0,
            false => (400.0 + ms).min(2_400.0) as u64,
        };
        Flight { from, to, back, ms }
    }

    /// Where the view is so long after the start.
    pub fn at(&self, ms: u64) -> Eye {
        if ms >= self.ms {
            return self.to;
        }
        let part = gently(ms as f64 / self.ms as f64);
        let over = (part * std::f64::consts::PI).sin();
        Eye {
            at: [0, 1].map(|axis| mix(self.from.at[axis], self.to.at[axis], part)),
            zoom: mix(self.from.zoom, self.to.zoom, part) - self.back * over,
            lean: [0, 1].map(|axis| mix(self.from.lean[axis], self.to.lean[axis], part)),
        }
    }
}

/// What a shot is of. The first is the weightiest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Merger,
    Line,
    /// Something that is asked for was reached, by a line perhaps that is seen first.
    Goal,
    Industry,
    Station,
    Train,
}

/// Where a shot looks.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Scene {
    /// Wherever the view is.
    Here,
    /// Along a line, from one end to the other.
    Along(Vec<WorldPoint>),
    Place(WorldPoint),
    /// Beside the first of some trains to leave, each with what is said as it does; and where
    /// they leave from.
    Beside(Vec<(usize, String)>, WorldPoint),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Shot {
    pub kind: Kind,
    /// How many orders were given when it was done.
    pub after: usize,
    pub words: String,
    pub scene: Scene,
    /// The industry that was bought.
    pub bought: Option<Bought>,
}

/// An industry that was bought: what it is and where, its price, and what it made last year.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Bought {
    what: String,
    town: String,
    paid: Option<f64>,
    last: f64,
    /// What came next to it, in words.
    next: String,
}

/// Two ends of track this near to each other are of one line: a station lies between them.
pub(crate) const JOINED: f64 = 4.0 * CELL_WORLD_UNITS;

/// The town a place is nearest to.
pub(crate) fn town(session: &Session, at: WorldPoint) -> String {
    let places = session.places().iter();
    let near = places.min_by(|a, b| distance(a.at, at).total_cmp(&distance(b.at, at)));
    near.map_or_else(|| "nowhere".to_string(), |place| place.name.clone())
}

fn line_words(session: &Session, path: &[WorldPoint]) -> String {
    let ends = [path.first(), path.last()].map(|end| end.map(|at| town(session, *at)));
    match ends {
        [Some(from), Some(to)] if from != to => format!("Track from {from} to {to}."),
        [Some(at), _] => format!("Track at {at}."),
        _ => String::new(),
    }
}

/// What is said of industries that were bought near one town: their price, and what they made
/// last year.
fn bought(all: &[&Bought]) -> String {
    let Some(first) = all.first() else {
        return String::new();
    };
    let money = |sum: f64| few_letters(sum);
    let (it, what) = match all.len() {
        1 => ("It", format!("the {}", first.what)),
        many => {
            let of = match all.iter().all(|one| one.what == first.what) {
                true => plural(&first.what),
                false => "industries".to_string(),
            };
            ("They", format!("{many} {of}"))
        }
    };
    let paid: Option<f64> = all.iter().map(|one| one.paid).sum();
    let price = paid.map_or_else(String::new, |paid| format!(" for {}", money(paid)));
    let last = match all.iter().map(|one| one.last).sum::<f64>() {
        last if last >= 500.0 => format!(" {it} made {} last year.", money(last)),
        last if last <= -500.0 => format!(" {it} lost {} last year.", money(-last)),
        _ => String::new(),
    };
    let next = if all.len() == 1 { &first.next } else { "" };
    format!("Buys {what} near {}{price}.{last}{next}", first.town)
}

impl Shot {
    /// Says of an industry that was bought what the player could have had instead.
    pub(crate) fn weigh(&mut self, next: Option<(usize, f64)>, session: &Session) {
        let Some(one) = &mut self.bought else {
            return;
        };
        one.next = next_best(&format!("{} near {}", one.what, one.town), next, session);
        self.words = bought(&[one]);
    }
}

/// Which industry would have been the next best to buy instead of `one`, such as `sawmill near
/// Bath`, and what it would bring.
pub(crate) fn next_best(one: &str, next: Option<(usize, f64)>, session: &Session) -> String {
    match next {
        None => " Nothing else it could pay for was worth it.".to_string(),
        Some((works, part)) => {
            let all = session.industries();
            let other = all.iter().find(|other| other.works == works);
            let what = match other {
                Some(other) => {
                    let town = town(session, other.at);
                    let what = format!("{} near {town}", other.label.to_lowercase());
                    let which = if what == one { "another" } else { "the" };
                    format!("{which} {what}")
                }
                None => "an industry that has closed since".to_string(),
            };
            format!(" For its price, {what} would bring {}.", share(part))
        }
    }
}

fn plural(what: &str) -> String {
    match what.strip_suffix('y') {
        Some(stem) if !stem.ends_with(['a', 'e', 'o', 'u']) => format!("{stem}ies"),
        _ if what.ends_with('s') => what.to_string(),
        _ if what.ends_with("ch") => format!("{what}es"),
        _ => format!("{what}s"),
    }
}

/// Adds what an order that was just carried out did to the shots of its day. What is not
/// worth going to is said in words alone, which come back.
pub(crate) fn add(
    shots: &mut Vec<Shot>,
    order: &SessionOrder,
    session: &Session,
    after: usize,
) -> Option<String> {
    let mut shot = |kind, words, scene| {
        shots.push(Shot {
            kind,
            after,
            words,
            scene,
            bought: None,
        });
        None
    };
    match order {
        SessionOrder::BuildTrackPath(path) | SessionOrder::LayTrack { path, .. } => {
            let points = path.points.clone();
            let (first, last) = (*points.first()?, *points.last()?);
            // A line is laid from station to station, and may be one from end to end.
            if let Some(before) = shots.iter_mut().rfind(|shot| shot.kind == Kind::Line) {
                if let Scene::Along(way) = &mut before.scene {
                    let end = way.last().copied().unwrap_or(first);
                    let more = match () {
                        _ if distance(end, first) < JOINED => Some(points.clone()),
                        _ if distance(end, last) < JOINED => {
                            Some(points.iter().rev().copied().collect())
                        }
                        _ => None,
                    };
                    if let Some(more) = more {
                        way.extend(more);
                        before.words = line_words(session, way);
                        before.after = after;
                        return None;
                    }
                }
            }
            let words = line_words(session, &points);
            shots.push(Shot {
                kind: Kind::Line,
                after,
                words,
                scene: Scene::Along(points),
                bought: None,
            });
            None
        }
        SessionOrder::BuildStation { at, .. }
        | SessionOrder::BuildTracksideStation { at, .. }
        | SessionOrder::BuildStationOnTrack { at, .. } => {
            let words = format!("A station at {}.", town(session, *at));
            shot(Kind::Station, words, Scene::Place(*at))
        }
        SessionOrder::BuildIndustry { kind, at, .. } => {
            let words = format!("A new {kind} near {}.", town(session, *at));
            shot(Kind::Industry, words, Scene::Place(*at))
        }
        SessionOrder::BuyIndustry { works } => {
            let industries = session.industries();
            let one = industries.iter().find(|one| one.works == *works)?;
            let one_of = Bought {
                what: one.label.to_lowercase(),
                town: town(session, one.at),
                paid: one.owned,
                last: one.last_year(),
                next: String::new(),
            };
            shots.push(Shot {
                kind: Kind::Industry,
                after,
                words: bought(&[&one_of]),
                scene: Scene::Place(one.at),
                bought: Some(one_of),
            });
            None
        }
        // It is known where it leaves from when it has its stops.
        SessionOrder::AssignSchedule { train, stops, .. } => {
            let at = |id: &usize| session.any_station(*id);
            let (from, to) = (at(stops.first()?)?, at(stops.last()?)?);
            let name = |label: &str| label.trim_end_matches(" Station").to_string();
            let (from_name, to_name) = (name(&from.label), name(&to.label));
            let words = format!("Train {train} leaves {from_name} for {to_name}.");
            let trains = vec![(*train, words)];
            let words = format!("Buys a train. It goes from {from_name} to {to_name}.");
            shot(Kind::Train, words, Scene::Beside(trains, from.at))
        }
        SessionOrder::Deal(Deal::OfferMerger { company, .. } | Deal::BuyRailway { company }) => {
            let rivals = session.rivals();
            let one = rivals.iter().find(|one| one.id == *company)?;
            if !one.bought {
                return Some(format!("Offers to buy the {}, in vain.", one.name));
            }
            let words = format!("Buys the {}, with all it has.", one.name);
            match one.stations.first() {
                Some(station) => shot(Kind::Merger, words, Scene::Place(station.at)),
                None => Some(words),
            }
        }
        SessionOrder::Deal(Deal::TakeOver { company }) => {
            let vote = session.votes().iter().rfind(|vote| vote.chair);
            let vote = vote.filter(|vote| vote.company == *company)?;
            Some(match vote.carried {
                true => format!("Becomes chairman of the {}.", vote.name),
                false => format!("Asks to run the {}, in vain.", vote.name),
            })
        }
        SessionOrder::BuildService { serves, at, .. } => Some(format!(
            "A service {} near {}.",
            serves.name(),
            town(session, *at)
        )),
        SessionOrder::BuyAccess { .. } => {
            Some("Buys the right to build in a territory.".to_string())
        }
        SessionOrder::Deal(Deal::IssueBond) => Some("Borrows money with a bond.".to_string()),
        _ => None,
    }
}

/// The shots of a day that are shown, `most` of them: the weightiest first. A station that a
/// line was laid to is seen with the line, and of several trains the first is ridden beside.
pub(crate) fn choose(mut shots: Vec<Shot>, most: usize) -> Vec<Shot> {
    let lines: Vec<WorldPoint> = shots
        .iter()
        .filter_map(|shot| match &shot.scene {
            Scene::Along(way) => Some(way.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    shots.retain(|shot| match (&shot.kind, &shot.scene) {
        (Kind::Station, Scene::Place(at)) => !lines.iter().any(|on| distance(*on, *at) < JOINED),
        _ => true,
    });
    // What was bought near one town is told at once, where the first of it stands.
    let mut firsts: Vec<(usize, Vec<Bought>)> = Vec::new();
    let mut index = 0;
    shots.retain(|shot| {
        if let Some(one) = &shot.bought {
            let same = |(_, all): &&mut (usize, Vec<Bought>)| all[0].town == one.town;
            if let Some((_, all)) = firsts.iter_mut().find(same) {
                all.push(one.clone());
                return false;
            }
            firsts.push((index, vec![one.clone()]));
        }
        index += 1;
        true
    });
    for (index, all) in &firsts {
        shots[*index].words = bought(&all.iter().collect::<Vec<_>>());
    }
    // Trains that leave from one place are one shot, and it is of the most.
    let mut trains: Vec<Shot> = Vec::new();
    shots.retain(|shot| {
        let Scene::Beside(more, at) = &shot.scene else {
            return true;
        };
        let there = trains.iter_mut().find_map(|one| match &mut one.scene {
            Scene::Beside(all, from) if from == at => Some(all),
            _ => None,
        });
        match there {
            Some(all) => all.extend(more.iter().cloned()),
            None => trains.push(shot.clone()),
        }
        false
    });
    let many = |shot: &Shot| match &shot.scene {
        Scene::Beside(trains, _) => trains.len(),
        _ => 0,
    };
    let all: usize = trains.iter().map(many).sum();
    if let Some(mut shot) = trains.into_iter().rev().max_by_key(many) {
        if all > 1 {
            let way = shot.words.split_once("It goes").map_or("", |(_, way)| way);
            shot.words = match way {
                "" => format!("Buys {all} trains."),
                way => format!("Buys {all} trains. The first goes{way}"),
            };
        }
        shots.push(shot);
    }
    shots.sort_by_key(|shot| shot.kind);
    shots.truncate(most);
    shots
}

/// How often a kind of thing is shown before it is known, and how long it then rests between
/// two of them, in milliseconds. What is not shown is named.
pub(crate) fn known(kind: Kind) -> (usize, u64) {
    match kind {
        Kind::Goal | Kind::Merger | Kind::Line => (usize::MAX, 0),
        Kind::Industry => (6, 45_000),
        Kind::Station => (3, 60_000),
        Kind::Train => (4, 50_000),
    }
}

/// How long a way is.
pub(crate) fn length(way: &[WorldPoint]) -> f64 {
    way.windows(2).map(|pair| distance(pair[0], pair[1])).sum()
}

/// The place a share of the way along it.
pub(crate) fn along(way: &[WorldPoint], share: f64) -> WorldPoint {
    let mut left = length(way) * share.clamp(0.0, 1.0);
    for pair in way.windows(2) {
        let step = distance(pair[0], pair[1]);
        if step >= left && step > 0.0 {
            let part = left / step;
            return [0, 1].map(|axis| mix(pair[0][axis], pair[1][axis], part));
        }
        left -= step;
    }
    way.last().copied().unwrap_or_default()
}

/// What is left of a way after a share of it.
pub(crate) fn rest(way: &[WorldPoint], share: f64) -> Option<Vec<WorldPoint>> {
    let mut done = length(way) * share.clamp(0.0, 1.0);
    for (index, pair) in way.windows(2).enumerate() {
        let step = distance(pair[0], pair[1]);
        if step > done {
            let mut rest = vec![along(pair, done / step)];
            rest.extend_from_slice(&way[index + 1..]);
            return Some(rest);
        }
        done -= step;
    }
    None
}

/// The parts of a line, from which point to which, that are not among the ways left out.
pub(crate) fn laid(line: &[WorldPoint], unlaid: &[Vec<WorldPoint>]) -> Vec<[usize; 2]> {
    // Two points of one path are this near where they are the same.
    const SAME: f64 = 3.0;
    let on = |at: WorldPoint, [a, b]: [WorldPoint; 2]| {
        let way = [b[0] - a[0], b[1] - a[1]];
        let long = way[0] * way[0] + way[1] * way[1];
        let part = ((at[0] - a[0]) * way[0] + (at[1] - a[1]) * way[1]) / long.max(1e-9);
        let part = part.clamp(0.0, 1.0);
        distance(at, [a[0] + way[0] * part, a[1] + way[1] * part]) < SAME
    };
    let out = |pair: &[WorldPoint]| {
        let middle = [0, 1].map(|axis| (pair[0][axis] + pair[1][axis]) / 2.0);
        unlaid
            .iter()
            .any(|way| way.windows(2).any(|step| on(middle, [step[0], step[1]])))
    };
    let mut parts: Vec<[usize; 2]> = Vec::new();
    for (index, pair) in line.windows(2).enumerate() {
        if out(pair) {
            continue;
        }
        match parts.last_mut() {
            Some(last) if last[1] == index => last[1] = index + 1,
            _ => parts.push([index, index + 1]),
        }
    }
    parts
}

/// How near the view is to a line it goes along: near enough to see the track, and far enough
/// not to run.
pub(crate) fn zoom_along(way: &[WorldPoint], wide: f64) -> f64 {
    let cells = length(way) / CELL_WORLD_UNITS;
    let views = |zoom: f64| cells * zoom.exp2() / wide.max(1.0);
    [NEAR, NEAR - 1.0]
        .into_iter()
        .find(|zoom| views(*zoom) <= 2.5)
        .unwrap_or(AROUND)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(kind: Kind, scene: Scene) -> Shot {
        Shot {
            kind,
            after: 1,
            words: format!("{kind:?}."),
            scene,
            bought: None,
        }
    }

    #[test]
    fn a_flight_begins_and_ends_where_it_should_and_draws_back_on_a_far_way() {
        let from = Eye {
            at: [0.0, 0.0],
            zoom: NEAR,
            lean: [0.0; 2],
        };
        let near = Eye {
            at: [100.0, 0.0],
            zoom: NEAR,
            lean: [0.0; 2],
        };
        let far = Eye {
            at: [100.0 * CELL_WORLD_UNITS, 0.0],
            zoom: NEAR,
            lean: [0.0; 2],
        };
        assert_eq!(Flight::new(from, from, 1_000.0).ms, 0);
        for to in [near, far] {
            let flight = Flight::new(from, to, 1_000.0);
            assert_eq!(flight.at(0), from);
            assert_eq!(flight.at(flight.ms), to);
            assert!((400..=2_400).contains(&flight.ms));
        }
        let lowest = |to| {
            let flight = Flight::new(from, to, 1_000.0);
            let zooms = (0..=flight.ms).map(|ms| flight.at(ms).zoom);
            zooms.fold(f64::INFINITY, f64::min)
        };
        assert_eq!(lowest(near), NEAR);
        assert!((FAR..NEAR - 1.0).contains(&lowest(far)));
    }

    #[test]
    fn the_view_turns_the_shorter_way_round_and_ends_as_it_is_to_look() {
        let eye = |turn: f64, raise: f64| Eye {
            at: [0.0, 0.0],
            zoom: NEAR,
            lean: [turn, raise],
        };
        let flight = Flight::new(eye(150.0, 0.0), eye(-157.5, 12.0), 1_000.0);
        let turns: Vec<f64> = (0..=flight.ms).map(|ms| flight.at(ms).lean[0]).collect();
        assert!(turns.windows(2).all(|two| two[1] >= two[0]), "one way");
        let [turn, raise] = flight.at(flight.ms).lean;
        assert!(
            (turn - 202.5).abs() < 1e-9 && raise == 12.0,
            "{turn} {raise}"
        );
        assert!(flight.ms >= 400);
    }

    #[test]
    fn the_weightiest_come_first_and_a_lines_own_stations_are_seen_with_it() {
        let way = vec![[0.0, 0.0], [9_000.0, 0.0]];
        let shots = vec![
            shot(Kind::Station, Scene::Place([9_050.0, 0.0])),
            shot(
                Kind::Train,
                Scene::Beside(vec![(1, String::new())], [5.0, 0.0]),
            ),
            shot(
                Kind::Train,
                Scene::Beside(vec![(2, String::new())], [0.0, 0.0]),
            ),
            shot(
                Kind::Train,
                Scene::Beside(vec![(3, String::new())], [0.0, 0.0]),
            ),
            shot(Kind::Industry, Scene::Place([1.0, 1.0])),
            shot(Kind::Line, Scene::Along(way)),
            shot(Kind::Station, Scene::Place([0.0, 9_000.0])),
        ];
        let kinds = |shots: &[Shot]| shots.iter().map(|shot| shot.kind).collect::<Vec<_>>();
        let all = choose(shots.clone(), 9);
        assert_eq!(
            kinds(&all),
            [Kind::Line, Kind::Industry, Kind::Station, Kind::Train]
        );
        assert_eq!(all[3].words, "Buys 3 trains.");
        let together = vec![(2, String::new()), (3, String::new())];
        assert_eq!(all[3].scene, Scene::Beside(together, [0.0, 0.0]));
        assert_eq!(kinds(&choose(shots, 1)), [Kind::Line]);
    }

    #[test]
    fn a_purchase_is_told_with_its_price_and_its_last_year() {
        let farm = |what: &str, town: &str, paid, last| Bought {
            what: what.to_string(),
            town: town.to_string(),
            paid,
            last,
            next: String::new(),
        };
        let one = farm("grain farm", "Bath", Some(400_000.0), 61_000.0);
        assert_eq!(
            bought(&[&one]),
            "Buys the grain farm near Bath for $400K. It made $61K last year."
        );
        let two = farm("grain farm", "Bath", Some(200_000.0), -111_000.0);
        assert_eq!(
            bought(&[&one, &two]),
            "Buys 2 grain farms near Bath for $600K. They lost $50K last year."
        );
        let three = farm("sawmill", "Bath", None, 50_000.0);
        assert_eq!(
            bought(&[&one, &two, &three]),
            "Buys 3 industries near Bath."
        );
        assert_eq!(plural("oil refinery"), "oil refineries");

        // Those of one day near one town are one shot.
        let shots = [&one, &three, &farm("coal mine", "Oslo", None, 0.0), &two];
        let shots = shots.map(|one| Shot {
            bought: Some(one.clone()),
            ..shot(Kind::Industry, Scene::Place([0.0, 0.0]))
        });
        let words = choose(shots.to_vec(), 9).into_iter().map(|shot| shot.words);
        let words: Vec<String> = words.collect();
        assert_eq!(
            words,
            [
                "Buys 3 industries near Bath.",
                "Buys the coal mine near Oslo."
            ]
        );
    }

    #[test]
    fn a_way_is_gone_along_at_one_pace() {
        let way = [[0.0, 0.0], [10.0, 0.0], [10.0, 30.0]];
        assert_eq!(length(&way), 40.0);
        assert_eq!(along(&way, 0.0), [0.0, 0.0]);
        assert_eq!(along(&way, 0.5), [10.0, 10.0]);
        assert_eq!(along(&way, 1.0), [10.0, 30.0]);
        assert_eq!(along(&[], 0.5), [0.0, 0.0]);
        assert_eq!(rest(&way, 0.0), Some(way.to_vec()));
        assert_eq!(rest(&way, 0.5), Some(vec![[10.0, 10.0], [10.0, 30.0]]));
        assert_eq!(rest(&way, 1.0), None);
        // A line that runs on both ways keeps its ends.
        let line = [
            [-50.0, 0.0],
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 30.0],
            [10.0, 90.0],
        ];
        assert_eq!(laid(&line, &[]), [[0, 4]]);
        assert_eq!(laid(&line, &[way.to_vec()]), [[0, 1], [3, 4]]);
        let long = [[0.0, 0.0], [500.0 * CELL_WORLD_UNITS, 0.0]];
        assert_eq!(zoom_along(&long, 1_000.0), AROUND);
        assert_eq!(zoom_along(&way, 1_000.0), NEAR);
    }
}
