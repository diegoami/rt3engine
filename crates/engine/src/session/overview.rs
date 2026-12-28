//! What the original's overviews of the map show beside its cargoes
//! (`docs/evidence/overviews-v1.md`): how steep track is, how much runs over it, whose
//! everything is, and what earns. Each is a share from 0, red, to 1, green. Looking changes
//! nothing, and the count of what ran over the track is no part of the state's digest.

use super::fleet::{in_order, key, Key, Owned, TrainOperating};
use super::quick::HashMap;
use super::Session;
use crate::bridge::PIECE;
use crate::freight::{Books, IndustryOwner};
use crate::standing::{Layout, Line};
use crate::track::{distance, shown_grade, WorldPoint};

/// What stays of a count from month to month (`0x005cfe14`).
const STAYS: f64 = 0.97;
/// The busiest track counts as if at least so much ran over it (`0x00493080`).
const LEAST_BUSY: f64 = 12.0;
/// The grade that is all red.
const STEEP: f64 = 6.0;
/// The years that an industry's part looks back on (`0x0040fcc0`), and a train's (`0x004a9630`).
const YEARS_OF_WORKS: usize = 10;
pub(super) const YEARS_OF_TRAINS: usize = 5;

/// What an overview is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlook {
    Grade,
    Traffic,
    /// What a company has, `None` for the player's.
    Holdings(Option<u32>),
    Profit,
}

/// An overview: each thing with its share.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overlooked {
    pub track: Vec<([WorldPoint; 2], f64)>,
    /// The grade of each piece of track in percent as it is shown, over its middle, `[x,
    /// height, z]`: of the overview of grades alone.
    pub figures: Vec<([f64; 3], f64)>,
    /// Buildings and stations.
    pub places: Vec<(WorldPoint, f64)>,
    /// Trains, by the company, `None` for the player's, and their number there.
    pub trains: Vec<((Option<u32>, usize), f64)>,
}

/// How much ran over each straight stretch of line, in what month it was counted last.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Passed(HashMap<[Key; 2], (u32, f64)>);

fn faded(count: f64, months: u32) -> f64 {
    count * STAYS.powi(i32::try_from(months).unwrap_or(i32::MAX))
}

impl Passed {
    /// Counts the vehicles of a train that came so far in this tick, on each stretch whose
    /// middle its head went over.
    pub fn count(&mut self, train: &Owned, month: u32) {
        let Some((path, from, to)) = train.came() else {
            return;
        };
        let along = &path.cumulative;
        let vehicles = 1.0 + train.consist().car_count() as f64;
        let first = along.partition_point(|at| *at <= from).saturating_sub(1);
        for leg in first..along.len().saturating_sub(1) {
            if along[leg] >= to {
                break;
            }
            let middle = (along[leg] + along[leg + 1]) / 2.0;
            if middle <= from || middle > to {
                continue;
            }
            let ends = in_order(key(&path.points[leg]), key(&path.points[leg + 1]));
            let one = self.0.entry(ends).or_insert((month, 0.0));
            *one = (month, faded(one.1, month.saturating_sub(one.0)) + vehicles);
        }
    }

    /// What ran over a stretch before the game began.
    pub fn put(&mut self, ends: [Key; 2], count: f64, month: u32) {
        self.0.insert(ends, (month, count));
    }

    fn now(&self, month: u32) -> impl Iterator<Item = ([Key; 2], f64)> + '_ {
        let all = self.0.iter();
        all.map(move |(ends, (at, count))| (*ends, faded(*count, month.saturating_sub(*at))))
    }
}

/// The share of a value about a middle of nothing.
fn about_nothing(share: f64) -> f64 {
    (share + 0.5).clamp(0.0, 1.0)
}

/// What an industry that cost so much earned over ten years, recent ones counting more
/// (`0x0040fcc0`): a fifth of a fifth of its price a year is half the way to green, and any
/// loss worth telling is red. `over` is the part of this year that is over.
pub fn works_share(books: &Books, cost: f64, year: i32, over: f64) -> f64 {
    let age = usize::try_from(year - books.built + 1).unwrap_or(0);
    let (mut worth, mut weights) = (0.0, 0.0);
    for ago in 0..age.min(YEARS_OF_WORKS) {
        if ago == 0 {
            let weight = over * 10.0;
            worth += weight * books.profit(0) / over.max(0.2);
            weights += weight;
        } else {
            let weight = 10.0 - ago as f64;
            worth += weight * books.profit(ago);
            weights += weight;
        }
    }
    let share = worth / f64::max(weights, 1.0) / cost.max(1.0) * 3.333_33;
    let share = if share < 0.0 {
        share * 33.333_333
    } else {
        share
    };
    about_nothing(share * 0.5)
}

/// What a train kept of what it brought over five years, recent ones counting more
/// (`0x004a9630`). `past` has the years before this one, the last first, and `months` are
/// those of this year that are over.
pub fn train_share(now: &TrainOperating, past: &[TrainOperating], months: f64) -> f64 {
    let years = std::iter::once((now, months)).chain(past.iter().map(|one| (one, 12.0)));
    let (mut profit, mut revenue, mut weights) = (0.0, 0.0, 0.0);
    for (ago, (one, months)) in years.take(YEARS_OF_TRAINS).enumerate() {
        let weight = months * (6 - ago) as f64;
        profit += weight * one.profit();
        revenue += weight * one.revenue;
        weights += weight;
    }
    let [profit, revenue] = [profit, revenue].map(|sum| sum * 12.0 / f64::max(weights, 1.0));
    let share = profit / f64::max(revenue, 1.0);
    about_nothing(if share < 0.0 { share } else { share * 0.65 })
}

/// How even each piece of a line is.
fn grades(line: &Line, seen: &mut Overlooked) {
    let out = &mut seen.track;
    let mut along = 0.0;
    // Bends have shorter legs than pieces, and a figure for each piece.
    let mut figure = PIECE / 2.0;
    for pair in line.points().windows(2) {
        let long = distance(pair[0], pair[1]);
        let pieces = (long / PIECE).ceil().max(1.0);
        for nth in 0..pieces as usize {
            let [from, to] = [nth, nth + 1].map(|nth| nth as f64 / pieces);
            // A bend is laid in short legs: it is as steep as the piece about its middle.
            let middle = along + long * (from + to) / 2.0;
            let ends = [middle - PIECE / 2.0, middle + PIECE / 2.0];
            let ends = ends.map(|at| at.clamp(0.0, line.length()));
            let run = (ends[1] - ends[0]).max(f64::MIN_POSITIVE);
            let rise = line.height_at(ends[1]) - line.height_at(ends[0]);
            let share = 1.0 - shown_grade((rise / run).abs()) / STEEP;
            let at = |part: f64| {
                [0, 1].map(|axis| pair[0][axis] + (pair[1][axis] - pair[0][axis]) * part)
            };
            out.push(([at(from), at(to)], share.clamp(0.0, 1.0)));
        }
        while figure <= along + long && long > 0.0 {
            let ends = [figure - PIECE / 2.0, figure + PIECE / 2.0];
            let ends = ends.map(|at| at.clamp(0.0, line.length()));
            let run = (ends[1] - ends[0]).max(f64::MIN_POSITIVE);
            let rise = line.height_at(ends[1]) - line.height_at(ends[0]);
            let part = (figure - along) / long;
            let at = [0, 1].map(|axis| pair[0][axis] + (pair[1][axis] - pair[0][axis]) * part);
            let place = [at[0], line.height_at(figure), at[1]];
            seen.figures.push((place, shown_grade((rise / run).abs())));
            figure += PIECE;
        }
        along += long;
    }
}

impl Session {
    /// An overview of the map as it is now.
    pub fn overlook(&self, what: Overlook) -> Overlooked {
        let own = self.own_lines();
        let others = self.others().iter();
        let others =
            others.flat_map(|one| one.lines.iter().map(move |line| (Some(one.company), line)));
        let lines: Vec<(Option<u32>, &Line)> =
            own.iter().map(|line| (None, line)).chain(others).collect();
        let mut seen = Overlooked::default();
        match what {
            Overlook::Grade => {
                for (_, line) in lines {
                    grades(line, &mut seen);
                }
            }
            Overlook::Traffic => self.see_traffic(&lines, &mut seen),
            Overlook::Holdings(of) => self.see_holdings(of, &lines, &mut seen),
            Overlook::Profit => self.see_profit(&mut seen),
        }
        seen
    }

    fn see_traffic(&self, lines: &[(Option<u32>, &Line)], seen: &mut Overlooked) {
        let month = self.month();
        let mut all: HashMap<[Key; 2], f64> = HashMap::default();
        let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
        let fleets = self
            .fleet
            .iter()
            .chain(rivals.filter_map(|one| one.seat.fleet.as_ref()));
        for (ends, count) in fleets.flat_map(|fleet| fleet.passed().now(month)) {
            *all.entry(ends).or_insert(0.0) += count;
        }
        // What nothing ran over is there too.
        for (_, line) in lines {
            for pair in line.points().windows(2) {
                seen.track.push(([pair[0], pair[1]], 1.0));
            }
        }
        // Track that is gone may still be counted. On double track half of it is on each.
        let mut busy: Vec<([WorldPoint; 2], f64)> = Vec::new();
        for (ends, count) in all {
            let [a, b] = ends.map(|end| end.map(f64::from_bits));
            let middle = [0, 1].map(|axis| (a[axis] + b[axis]) / 2.0);
            let on = lines.iter().find_map(|(_, line)| {
                (!line.is_far_from(&[middle], 2.0)).then(|| line.layout_near(middle, 1.0))?
            });
            match on {
                Some(Layout::Double) => busy.push(([a, b], count / 2.0)),
                Some(_) => busy.push(([a, b], count)),
                None => {}
            }
        }
        let most = busy
            .iter()
            .map(|(_, count)| *count)
            .fold(LEAST_BUSY, f64::max);
        // The busiest last, in an order of its own.
        busy.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0[0][0].total_cmp(&b.0[0][0])));
        let busy = busy
            .into_iter()
            .map(|(ends, count)| (ends, 1.0 - count / most));
        seen.track.extend(busy);
    }

    fn see_holdings(&self, of: Option<u32>, lines: &[(Option<u32>, &Line)], seen: &mut Overlooked) {
        let share = |owner: Option<u32>| if owner == of { 1.0 } else { 0.0 };
        for (owner, line) in lines {
            let legs = line.points().windows(2);
            seen.track
                .extend(legs.map(|pair| ([pair[0], pair[1]], share(*owner))));
        }
        let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
        let rivals = rivals.map(|one| {
            (
                Some(one.id),
                one.seat.stations.as_slice(),
                one.seat.fleet.as_ref(),
            )
        });
        let own = (None, self.stations.as_slice(), self.fleet.as_ref());
        for (owner, stations, fleet) in std::iter::once(own).chain(rivals) {
            seen.places
                .extend(stations.iter().map(|one| (one.at, share(owner))));
            let trains = fleet.into_iter().flat_map(|fleet| fleet.statuses());
            seen.trains
                .extend(trains.map(|one| ((owner, one.id), share(owner))));
        }
        for one in self.industries() {
            let owner = match one.owner {
                IndustryOwner::Unowned => continue,
                IndustryOwner::Player => None,
                IndustryOwner::Rival(id) => Some(id),
            };
            seen.places.push((one.at, share(owner)));
        }
    }

    fn see_profit(&self, seen: &mut Overlooked) {
        let months = self.date().map_or(0.0, |date| f64::from(date.month) - 1.0);
        let works = self.industries().into_iter();
        seen.places
            .extend(works.filter_map(|one| Some((one.at, self.works_earn(one.works)?))));
        let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
        let rivals = rivals.map(|one| (Some(one.id), one.seat.fleet.as_ref()));
        for (owner, fleet) in std::iter::once((None, self.fleet.as_ref())).chain(rivals) {
            for train in fleet.into_iter().flat_map(|fleet| fleet.statuses()) {
                let share = train_share(&train.operating.unwrap_or_default(), train.past, months);
                seen.trains.push(((owner, train.id), share));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn books(built: i32, profits: &[f32]) -> Books {
        let mut books = Books::new(built);
        books.revenue[..profits.len()].copy_from_slice(profits);
        books
    }

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} {b}");
    }

    #[test]
    fn an_industry_is_green_from_thirty_percent_a_year_and_red_with_any_loss() {
        let share = |profits: &[f32]| works_share(&books(1_900, profits), 100_000.0, 1_903, 0.5);
        near(share(&[0.0; 4]), 0.5);
        // The same every year: this one counts for the half that is over.
        near(
            share(&[5_000.0, 10_000.0, 10_000.0, 10_000.0]),
            0.5 + 0.1 * 3.333_33 / 2.0,
        );
        near(share(&[15_000.0, 30_000.0, 30_000.0, 30_000.0]), 1.0);
        near(share(&[0.0, -1_000.0, -1_000.0, -1_000.0]), {
            let mean = -1_000.0 * 24.0 / 29.0;
            0.5 + mean / 100_000.0 * 3.333_33 * 33.333_333 / 2.0
        });
        assert_eq!(share(&[0.0, -4_000.0, -4_000.0, -4_000.0]), 0.0);
        // Years before it stood count for nothing.
        let young = books(1_903, &[5_000.0, -90_000.0]);
        near(
            works_share(&young, 100_000.0, 1_903, 0.5),
            0.5 + 0.1 * 3.333_33 / 2.0,
        );
    }

    #[test]
    fn a_train_is_judged_by_what_it_keeps_of_what_it_brings() {
        let year = |revenue: f64, costs: f64| TrainOperating {
            revenue,
            fuel: costs / 2.0,
            upkeep: costs / 2.0,
        };
        let none = TrainOperating::default();
        near(train_share(&none, &[], 0.0), 0.5);
        near(
            train_share(&none, &[year(100.0, 50.0)], 0.0),
            0.5 + 0.5 * 0.65,
        );
        near(train_share(&none, &[year(100.0, 150.0)], 0.0), 0.0);
        near(train_share(&none, &[year(100.0, 110.0)], 0.0), 0.4);
        // One that brought nothing and cost something is all red.
        near(train_share(&none, &[year(0.0, 500.0)], 0.0), 0.0);
        // The last year counts five parts and the one before four.
        let two = [year(100.0, 0.0), year(100.0, 100.0)];
        near(train_share(&none, &two, 0.0), 0.5 + 5.0 / 9.0 * 0.65);
    }

    #[test]
    fn a_line_is_red_from_six_percent_as_it_is_shown() {
        let plain = crate::standing::Piece::plain();
        let line = |rise: f64| {
            let points = vec![[0.0, 0.0], [333.0, 0.0]];
            let line = Line::new(points, vec![10.0, 10.0 + rise], vec![plain], [None, None]);
            let mut seen = Overlooked::default();
            grades(&line.expect("a line"), &mut seen);
            // A figure over each piece, and none is cut at what is all red.
            assert_eq!(seen.figures.len(), seen.track.len());
            let shown = shown_grade((rise / 333.0).abs());
            let all = seen.figures.iter();
            assert!(all.clone().all(|(_, grade)| (grade - shown).abs() < 0.001));
            seen.track
        };
        // Ten pieces; six percent shown is 11.78 up on each.
        let flat = line(0.0);
        assert_eq!(flat.len(), 10);
        assert!(flat.iter().all(|(_, share)| *share == 1.0));
        assert!(line(58.9)
            .iter()
            .all(|(_, share)| (share - 0.5).abs() < 0.001));
        assert!(line(-118.0).iter().all(|(_, share)| *share == 0.0));
    }
}
