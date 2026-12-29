//! What the line that is still wanted costs (#416): the guide names the sum instead of
//! asking the player to save up for something.

use client_core::{Tool, WorldPoint};
use engine::bridge::SUSPENSION_YEAR;
use engine::session::{BuiltStation, SessionOrder};
use engine::track::{distance, StationRefusal, TrackWorld, STATION_CATCHMENT};

use super::{money, SessionHost};

/// What a way depends on: how often something of the railway or of its rights changed,
/// whether open water is bridged, and the town it leads to.
type Asked = (usize, bool, Option<String>);

/// The line last looked for, and its points, if a way was found. Looking takes a fifth
/// of a second on a long line, so it is done once for each change.
#[derive(Debug, Default)]
pub(super) struct Line {
    asked: Option<Asked>,
    points: Option<Vec<WorldPoint>>,
}

/// What must be in hand for each dollar that the way there is reckoned to cost.
const SPARE: f64 = 1.1;

impl SessionHost {
    /// What to do about the towns not joined yet, with a train at work: build, or save
    /// so much first. The sum is worked out from the way the Route button would lay to
    /// a site near the town, and is given as a rough one, since the player chooses the
    /// site.
    pub(super) fn next_line(&self, missing: Option<&str>) -> String {
        let laying = self.core.tool() == Tool::Track;
        let cost = self.line_cost(missing);
        // The player's own way is seldom the shortest: a tenth to spare before it says build.
        let safe = cost.map(|cost| cost * SPARE);
        let cash = self.session.player().cash;
        let able = safe.is_some_and(|safe| safe <= cash);
        let cost = if able { cost } else { safe };
        match (missing, cost.map(rough)) {
            (Some(city), Some(cost)) if able => {
                format!("Next: build toward {city}. Station and line cost about {cost}.")
            }
            (Some(city), Some(cost)) => {
                format!("Next: save about {cost} for a station at {city} and its line.")
            }
            (Some(city), None) => format!("Next: save up, then build toward {city}."),
            (None, Some(cost)) if able => match laying {
                true => format!("Next: click Route to join the two towns, for about {cost}."),
                false => format!("Next: join the two towns (the track hammer), for about {cost}."),
            },
            (None, Some(cost)) => format!("Next: save about {cost} for track to join the towns."),
            (None, None) => "Next: save up, then join the two towns with track.".to_string(),
        }
    }

    /// What else to do with the money that lies there while one saves for a line: an industry
    /// that brings its price before the scenario is decided. A year of the railway's upkeep is
    /// left in hand.
    pub(super) fn meanwhile(&self) -> Vec<String> {
        /// Where nothing says when it is decided.
        const YEARS: i32 = 10;
        let (goal, date) = (self.goal(), self.session.date());
        let end = goal.and_then(|goal| goal.last_year.or(goal.decided));
        let left = end.zip(date).map(|(end, date)| end - date.year as i32);
        let spare = self.session.player().cash - self.session.yearly_upkeep();
        self.works_that_pay(spare, f64::from(left.map_or(YEARS, |left| left.min(YEARS))))
    }

    /// What the line to the `missing` town and a station there cost now, or the track
    /// between the two towns; `None` where no way is found.
    fn line_cost(&self, missing: Option<&str>) -> Option<f64> {
        let session = &self.session;
        let builds = session
            .orders()
            .iter()
            .filter(|one| changes_ways(&one.order));
        let year = session.track_world().bridge_year();
        let open = year.is_some_and(|year| year >= SUSPENSION_YEAR);
        let asked = (builds.count(), open, missing.map(str::to_string));
        let mut line = self.line.borrow_mut();
        if line.asked.as_ref() != Some(&asked) {
            line.points = match missing {
                Some(city) => self.way_to(city),
                None => self.way_between(),
            };
            line.asked = Some(asked);
        }
        // Prices move by the month, the way does not.
        let track = session.track_cost(line.points.as_ref()?);
        let station = match missing {
            Some(_) => session.station_price(self.core.station_size())?,
            None => 0.0,
        };
        Some(track + station)
    }

    /// Before the first station: a town of the objective, and the one nearest to it.
    pub(super) fn two_towns(&self) -> String {
        let goal = self.goal();
        let first = goal.as_ref().and_then(|goal| goal.cities.first());
        let near = first.and_then(|first| {
            let near = self.nearest_to(first)?;
            short(format!(
                "Next: build stations at {first} and at {near}, near it."
            ))
        });
        near.unwrap_or_else(|| "Next: build stations at two towns near each other.".to_string())
    }

    /// With one station: the town nearest to the one it serves.
    pub(super) fn second_town(&self) -> String {
        let station = self.session.built_stations().first();
        let served = station.and_then(|station| station.serves.first());
        let near = served.and_then(|town| self.nearest_to(town));
        near.and_then(|near| short(format!("Next: build a second station, at {near} nearby.")))
            .unwrap_or_else(|| "Next: build a second station at a town nearby.".to_string())
    }

    /// The town that some words name last.
    pub(super) fn town_named_in(&self, words: &str) -> Option<String> {
        let places = self.session.places().iter();
        let whole = |at: usize, name: &str| {
            let ends = |one: Option<char>| one.is_none_or(|one| !one.is_alphanumeric());
            ends(words[..at].chars().next_back()) && ends(words[at + name.len()..].chars().next())
        };
        let named = places
            .filter(|place| !place.name.is_empty())
            .filter_map(|place| {
                let mut found = words.rmatch_indices(place.name.as_str());
                let (at, name) = found.find(|(at, name)| whole(*at, name))?;
                // Of two that end together the longer one is meant.
                Some((at + name.len(), name.len(), &place.name))
            });
        named.max().map(|(_, _, name)| name.clone())
    }

    /// The town nearest to another, over land or a river where there is one.
    pub(super) fn nearest_to(&self, town: &str) -> Option<String> {
        const STEPS: i32 = 24;
        let places = self.session.places();
        let from = places.iter().find(|place| place.name == town)?.at;
        let world = self.session.track_world();
        let by_land = |to: WorldPoint| {
            (1..STEPS).all(|step| {
                let part = f64::from(step) / f64::from(STEPS);
                let at = [0, 1].map(|axis| from[axis] + part * (to[axis] - from[axis]));
                !world.is_open_water(at)
            })
        };
        let others = places.iter().filter(|place| place.name != town);
        let near = others
            .map(|place| ((!by_land(place.at), distance(place.at, from)), place))
            .min_by(|(a, _), (b, _)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        Some(near?.1.name.clone())
    }

    /// The stations that serve a town.
    fn serving(&self, city: &str) -> Vec<&BuiltStation> {
        let stations = self.session.built_stations().iter();
        let serves = |station: &&BuiltStation| station.serves.iter().any(|name| name == city);
        stations.filter(serves).collect()
    }

    /// A way to a town without a station: from the line that serves the other town of
    /// the pair, or from any where none does, where it comes nearest.
    fn way_to(&self, city: &str) -> Option<Vec<WorldPoint>> {
        let session = &self.session;
        let town = session.places().iter().find(|place| place.name == city)?.at;
        let site = self.site_by(town)?;
        let goal = self.goal()?;
        let other = goal.pair.iter().find(|name| *name != city)?;
        let own = self.serving(other);
        let from = if own.is_empty() {
            session.built_stations().iter().collect()
        } else {
            own
        };
        let mut outlets: Vec<(WorldPoint, WorldPoint)> = from
            .iter()
            .flat_map(|station| {
                let ends = session.line_ends(station.id).into_iter();
                ends.chain(session.branch_toward(station.id, site))
            })
            .map(|(at, _, out)| (at, out))
            .collect();
        outlets.sort_by(|a, b| distance(a.0, site).total_cmp(&distance(b.0, site)));
        let world = session.track_world();
        outlets.into_iter().take(3).find_map(|(at, out)| {
            let route = engine::route::find_route_between(&world, at, Some(out), site, None)?;
            Some(engine::curve::round(&route.points, Some(out), None, &world))
        })
    }

    /// The nearest place to a town where a station could stand, whatever is in the till.
    fn site_by(&self, town: WorldPoint) -> Option<WorldPoint> {
        const STEP: f64 = 30.0;
        let reach = (STATION_CATCHMENT / STEP) as i32;
        let mut sites: Vec<WorldPoint> = (-reach..=reach)
            .flat_map(|dx| (-reach..=reach).map(move |dz| [dx, dz].map(f64::from)))
            .map(|[dx, dz]| [town[0] + dx * STEP, town[1] + dz * STEP])
            .filter(|at| distance(*at, town) <= STATION_CATCHMENT)
            .collect();
        sites.sort_by(|a, b| distance(*a, town).total_cmp(&distance(*b, town)));
        let stands = |at: &WorldPoint| {
            matches!(
                self.session.check_trackside_station(*at, 0.0),
                Ok(()) | Err(StationRefusal::TooExpensive(_))
            )
        };
        sites.into_iter().find(stands)
    }

    /// The way the Route button would lay between the nearest stations of the two towns.
    fn way_between(&self) -> Option<Vec<WorldPoint>> {
        let goal = self.goal()?;
        let [from, to] = [goal.pair.first()?, goal.pair.get(1)?].map(|city| self.serving(city));
        let pairs = from.iter().flat_map(|a| to.iter().map(move |b| (*a, *b)));
        let (a, b) = pairs.min_by(|x, y| {
            let far = |pair: &(&BuiltStation, &BuiltStation)| distance(pair.0.at, pair.1.at);
            far(x).total_cmp(&far(y))
        })?;
        let stations = self.session.built_stations();
        let number = |id: usize| Some(stations.iter().position(|one| one.id == id)? + 1);
        let (from, to) = (number(a.id)?, number(b.id)?);
        let (laying, look) = (Default::default(), engine::session::Look::Cheapest);
        let order = rt3ctl::session_cmd::route_order_by(&self.session, from, to, laying, look);
        let order = order.ok()?;
        match order {
            SessionOrder::BuildTrackPath(path) => Some(path.points),
            _ => None,
        }
    }
}

/// What the bar of the smallest window holds.
fn short(words: String) -> Option<String> {
    const LETTERS: usize = 60;
    (words.chars().count() <= LETTERS).then_some(words)
}

/// Whether an order can change which way a line takes.
fn changes_ways(order: &SessionOrder) -> bool {
    matches!(
        order,
        SessionOrder::BuildStation { .. }
            | SessionOrder::BuildTracksideStation { .. }
            | SessionOrder::BuildStationOnTrack { .. }
            | SessionOrder::BuildTrackPath(_)
            | SessionOrder::LayTrack { .. }
            | SessionOrder::RemoveLastBuild
            | SessionOrder::BuyAccess { .. }
    )
}

/// A sum rounded up so that it is not taken for an exact one: to fifty thousand from a
/// million on, else to ten thousand.
fn rough(sum: f64) -> String {
    let step = if sum >= 1_000_000.0 {
        50_000.0
    } else {
        10_000.0
    };
    money((sum / step).ceil() * step)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rough_sum_is_never_less_than_the_exact_one() {
        assert_eq!(rough(803_100.0), "$810K");
        assert_eq!(rough(1_801_000.0), "$1,850K");
        assert_eq!(rough(50_000.0), "$50K");
    }
}
