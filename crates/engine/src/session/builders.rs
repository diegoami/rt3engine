//! How chairmen found companies and companies that no person runs lay lines in a running
//! game (#431, `docs/evidence/rivals-building-v1.md`). What they decide is
//! [`crate::builders`]'s.
//!
//! A rival builds as the player does: the session sits it in the place of the player's
//! company, and it takes the same steps as an order of theirs, through the same checks. So its
//! track keeps off water, buildings and foreign land, crosses other lines and never runs
//! along them, and costs what theirs costs. No order is written: all of it follows from the
//! seed and the player's orders, as the rest of a rival's doings does.
//!
//! Each company and each chairman has a tick of the month for this, so that no two look for a
//! line in one tick.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::sync::Arc;

use rt3_kit::companies::{Finance, Founding, MONTH_MINUTES, MOST_BONDS};

use super::rivals::{CompanyNews, Newcomer, Rival};
use super::{BuiltStation, Session};
use crate::bridge::PIECE;
use crate::builders::{
    charged, first_lines, has_room, next_towns, pick, services, station_size, stub_reach,
    until_the_next, weighed_towns, worth, Budget, Means, Served, Town, Traits, ALL_FIRST_LINES,
    ALL_NEXT_LINES, ENOUGH_FOR_NOW, FIRST_LINES, FOUNDERS_CASH, MONTH, MOST_COMPANIES, NEXT_LINES,
    NOWHERE, NO_TOWN, PASSED_OVER,
};
use crate::freight::CELL_UNITS;
use crate::laying::Laying;
use crate::rng::SplitMix64;
use crate::route::{self, Bounds};
use crate::standing::{Building, Railway, Service};
use crate::track::{
    distance, path_length, pieces_of, station_polygon_by, station_track, BuildTrackPath, Footprint,
    Provenance, TrackWorld, WorldPoint, STATION_CATCHMENT, STATION_TYPE,
};

/// A chairman's own stream of random numbers.
const DRAWS: u64 = 0x6368_6169_726d_0431;
/// The days after which one founds a company at first (`0x00476140`).
const FIRST_WAIT: [i32; 2] = [45, 270];
/// More than any line costs.
const AT_ANY_PRICE: f64 = 1e9;
/// How far a rival's search for a way goes. Declared: less far than the player's, so that a
/// tick stays short.
const BOUNDS: Bounds = Bounds {
    margin: 24,
    states: 60_000,
    tries: 3,
    haste: 1.5,
};
/// How far apart the places are that a station is tried at, in world units, as the player's
/// tool is moved.
const STEP: f64 = 23.0;

/// When a player without a company would found one.
#[derive(Debug, Clone)]
pub(super) struct Plans {
    /// The day of the game from which they do.
    from: u32,
    /// How many they founded in this game.
    founded: u32,
    draws: SplitMix64,
    /// They would have founded one and could not, for want of room or of a line. Until then
    /// they keep their money for it, and deal in no shares (`+0x29e`).
    pub gave_up: bool,
}

impl Plans {
    pub fn begin(seed: u64, player: u32) -> Plans {
        let mut draws = SplitMix64::new(seed ^ DRAWS ^ (u64::from(player) << 32));
        let from = draws.between(FIRST_WAIT[0], FIRST_WAIT[1]);
        Plans {
            from: from as u32,
            founded: 0,
            draws,
            gave_up: false,
        }
    }

    /// Of one whose company ended: in older games they may found another at once.
    pub fn go_on_from(&mut self, lines: Option<&Lines>, keep_wait: bool) {
        if !keep_wait {
            self.from = 0;
        }
        self.founded = lines.map_or(0, |lines| lines.founded);
    }

    pub fn write(&self, out: &mut String) {
        let draws = self.draws.state;
        write!(out, " from {} {} {draws:x}", self.from, self.founded).unwrap();
    }
}

/// What a company means to build.
#[derive(Debug, Clone)]
pub(super) struct Lines {
    /// `None` for one that nobody runs.
    traits: Option<Traits>,
    /// The day of the game from which it looks for a line again.
    from: u32,
    /// Towns to which it found none the last time, by their places on the map.
    passed: Vec<usize>,
    /// How many companies its chairman founded in this game.
    founded: u32,
    /// Since its last turn it bought a train, and found nothing to build.
    pub bought: bool,
    pub idle: bool,
}

impl Lines {
    pub fn of(character: Option<u8>) -> Lines {
        Lines {
            traits: character.map(|one| Traits::of(Some(one))),
            from: 0,
            passed: Vec::new(),
            founded: 0,
            bought: false,
            idle: false,
        }
    }

    pub fn write(&self, out: &mut String) {
        let (bought, idle) = (u8::from(self.bought), u8::from(self.idle));
        write!(out, "builds {} {} {bought}{idle}", self.from, self.founded).unwrap();
        for place in &self.passed {
            write!(out, " {place}").unwrap();
        }
    }
}

/// A line that could be laid: its new stations, the way, and all it costs.
pub(super) struct Planned {
    stations: Vec<(WorldPoint, f64)>,
    path: BuildTrackPath,
    laying: Laying,
    /// By what it is weighed: each piece once, and the stations.
    cost: f64,
    /// What the books take for it, where that is more.
    dear: Option<Dear>,
}

/// Where the parts of a line lie along it.
pub(super) struct Parts {
    /// How long the first town's stub is; 0 where the line leaves track that is there.
    pub stub: f64,
    /// Where the last town's begins.
    pub far: f64,
    /// Where it bends, and whether what lies before that is laid first. `None` where all
    /// between the stubs is one part.
    pub bend: Option<(f64, bool)>,
}

/// The first line a company would lay: its towns, and what it may cost.
struct FirstLine {
    towns: [usize; 2],
    line: Planned,
    most: f64,
}

/// What a line costs a company that is charged by its parts.
struct Dear {
    /// How large the new stations are.
    sizes: Vec<usize>,
    /// The sum of the parts' charges.
    track: f64,
    /// Sheds and towers.
    services: f64,
}

impl Session {
    /// The turns of the rivals whose tick of the month this is.
    pub(super) fn step_builders(&mut self) {
        let Some(rivals) = self.rivals.as_ref().filter(|all| all.start.build()) else {
            return;
        };
        let month = u64::from(self.rules.ticks_per_month);
        let ticks = month.saturating_sub(1).max(1);
        let now = self.tick % month;
        // The last tick of a month has the month's end.
        let due = |number: u64| now != 0 && number % ticks + 1 == now;
        let companies = rivals.all.iter().enumerate().filter(|(_, one)| {
            let number = 2 * u64::from(one.id);
            one.ended.is_none() && due(number)
        });
        let companies: Vec<usize> = companies.map(|(index, _)| index).collect();
        let founders = rivals.lone.iter().map(|one| one.id);
        let founders = founders.filter(|id| due(2 * u64::try_from(*id).unwrap_or(0) + 1));
        let founders: Vec<i32> = founders.collect();
        for index in companies {
            self.extend_a_rival(index);
        }
        for player in founders {
            self.found_a_company(player);
        }
    }

    /// Days since the game began, by whole months.
    fn days(&self) -> u32 {
        self.economy.month() * MONTH
    }

    // ---- founding ----------------------------------------------------------

    /// Lets a player without a company found one (`0x004073a0`), if they have the money, the
    /// map lets them and has room for it, and a line can be laid.
    fn found_a_company(&mut self, player: i32) {
        let (Some(date), Some(land)) = (self.date(), self.start) else {
            return;
        };
        let days = self.days();
        let terrain = &self.world.terrain;
        let cells = terrain.rows.saturating_sub(1) * terrain.cols.saturating_sub(1);
        let years = date.year as i32 - land.year as i32;
        let companies = self.parties().len();
        let trades = self.bars().is_none_or(|bars| !bars.trading);
        let Some(rivals) = &mut self.rivals else {
            return;
        };
        let start = Arc::clone(&rivals.start);
        let all = rivals.all.len() + 1;
        let Some(one) = rivals.lone.iter_mut().find(|one| one.id == player) else {
            return;
        };
        let (map, plans) = (&start.map, &mut one.plans);
        if map.bars.founding
            || map.building.barred
            || (map.building.one_company && plans.founded > 0)
            || days < plans.from
            || one.cash <= FOUNDERS_CASH
            || all >= MOST_COMPANIES
        {
            return;
        }
        let known = map.players.iter().find(|one| one.id as i32 == player);
        let Some(known) = known else {
            return;
        };
        let traits = Traits::of(Some(known.character));
        let draw = plans.draws.between(80, 120);
        // Where a map bars trade in shares they found one whatever others there are.
        if trades && !has_room(companies, cells, years, traits, draw) {
            plans.from += ENOUGH_FOR_NOW;
            plans.gave_up = true;
            return;
        }
        let (cash, founded) = (one.cash, plans.founded + 1);
        let (seed, number) = (plans.draws.next_u64(), known.id);
        let last = rivals.all.iter().map(|one| one.id).max().unwrap_or(0);
        let own = rivals.own() as u32;
        let id = last.max(map.player_company).max(own) + 1;
        let founding = Founding::of_a_rival(cash);
        let minutes = (date.year as i32 * 12 + i32::from(date.month) - 1) * MONTH_MINUTES;
        let mut books = Finance::founded(id, date.year as u16, minutes, &founding);
        books.chairman = number as i32;
        let newcomer = Newcomer {
            id,
            name: String::new(),
            books,
            chairman: Some((number, known.name.clone(), known.character)),
            cash: cash - founding.paid,
            own_shares: founding.founders,
            others_shares: 0,
            leans: 1.0,
        };
        let mut company = self.rival(&start, newcomer, date.year, Railway::default());
        let line = self.build_as(&mut company, |session| {
            if let Some(guest) = &mut session.guest {
                guest.draws = SplitMix64::new(seed);
                if let Some(plans) = &mut guest.plans {
                    plans.founded = founded;
                }
            }
            let line = session
                .found_with_a_line(start.seat_players() && start.map.ignore_territories_at_start)?;
            session.set_next_turn(days);
            Some(line)
        });
        let Some(rivals) = &mut self.rivals else {
            return;
        };
        let Some((towns, laid)) = line else {
            // No order was given and nothing was built: the company never was.
            if let Some(one) = rivals.lone.iter_mut().find(|one| one.id == player) {
                one.plans.from += NOWHERE;
                one.plans.gave_up = true;
            }
            return;
        };
        let name = self.name_for([towns[0], towns[1]]);
        company.name.clone_from(&name);
        company.seat.company.name.clone_from(&name);
        if let Some(rivals) = &mut self.rivals {
            rivals.lone.retain(|one| one.id != player);
            rivals.railways.push(Railway {
                company: id,
                name,
                ..Railway::default()
            });
            rivals.all.push(company);
        }
        self.show_railway(id);
        self.tell_company(CompanyNews::Founded { company: id, towns });
        if laid {
            self.judge_a_rivals_line();
        }
    }

    /// Declared: a company is called after the two towns of its first line.
    fn name_for(&self, towns: [usize; 2]) -> String {
        let [from, to] = towns.map(|place| self.places[place].name.as_str());
        let name = format!("{from} & {to} Railway");
        let taken = |name: &str| {
            let rivals = self.rivals.iter().flat_map(|rivals| &rivals.all);
            let own = self.company_name() == Some(name);
            own || self.player.name == name || rivals.into_iter().any(|one| one.name == name)
        };
        if !taken(&name) {
            return name;
        }
        let mut numbers = 2..;
        numbers
            .find_map(|number| {
                let name = format!("{from} & {to} Railway No. {number}");
                (!taken(&name)).then_some(name)
            })
            .expect("one is free")
    }

    // ---- a company's turn --------------------------------------------------

    /// Lets a company that no person runs look for its next line, where it is time
    /// (`0x004019e0`).
    fn extend_a_rival(&mut self, index: usize) {
        let days = self.days();
        let Some(rivals) = &mut self.rivals else {
            return;
        };
        if rivals.start.map.building.barred {
            return;
        }
        let company = &rivals.all[index];
        let waits = company.plans().is_none_or(|plans| days < plans.from);
        if waits {
            return;
        }
        let (mut company, id) = (company.clone(), company.id);
        let reach = rivals.start.map.building.reach;
        let line = self.build_as(&mut company, |session| {
            session.set_next_turn(days);
            let joined = session.guest.as_deref()?.ways.joined().next().is_some();
            match joined {
                false => session.lay_a_first_line(),
                true => session.lay_the_next_line(reach),
            }
        });
        if let Some(rivals) = &mut self.rivals {
            rivals.all[index] = company;
        }
        if let Some(towns) = line {
            self.show_railway(id);
            self.tell_company(CompanyNews::Opened { company: id, towns });
            self.judge_a_rivals_line();
        }
    }

    /// The map's rules look at a line that another company laid and keeps, as at one of the
    /// player's (`0x00404564`).
    fn judge_a_rivals_line(&mut self) {
        if self.lays_straight() {
            self.go_through([self.placing()]);
        }
    }

    /// When the company whose place it is looks for a line again.
    fn set_next_turn(&mut self, days: u32) {
        let draw = self.guests_draw(180, 360);
        let plans = self.guest.as_mut().and_then(|guest| guest.plans.as_mut());
        if let Some(plans) = plans {
            plans.from = days + until_the_next(plans.traits, draw);
        }
    }

    // ---- in the place of the player's company --------------------------------

    /// Lets a rival build: it sees all that stands on the map, whoever has it.
    fn build_as<R>(&mut self, one: &mut Rival, work: impl FnOnce(&mut Session) -> R) -> R {
        let mut around: Vec<Railway> = Vec::new();
        around.push(Railway {
            company: self.own_party().id as u32,
            name: self.player.name.clone(),
            lines: self.network.lines(&self.track_world()),
            ..Railway::default()
        });
        let others = self.others().iter().filter(|other| other.company != one.id);
        around.extend(others.map(|other| Railway {
            company: other.company,
            name: other.name.clone(),
            lines: other.lines.clone(),
            ..Railway::default()
        }));
        let served = self.served_towns(one.id);
        let mut prints = std::mem::take(&mut self.live_site.footprints);
        let done = self.sit(one, |session| {
            std::mem::swap(&mut session.live_site.footprints, &mut prints);
            if let Some(guest) = &mut session.guest {
                (guest.around, guest.served) = (around, served);
            }
            let done = work(session);
            if let Some(guest) = &mut session.guest {
                (guest.around, guest.served) = (Vec::new(), Vec::new());
            }
            std::mem::swap(&mut session.live_site.footprints, &mut prints);
            done
        });
        self.live_site.footprints = prints;
        done
    }

    /// Shows everybody what a rival's railway is now.
    fn show_railway(&mut self, company: u32) {
        let Some(mut rivals) = self.rivals.take() else {
            return;
        };
        rivals.changes += 1;
        let year = self.date().map_or(0, |date| date.year as i32);
        let owner = rivals.all.iter().find(|one| one.id == company);
        if let Some(one) = owner {
            let lines = one.seat.network.lines(&self.track_world());
            let known = rivals.railways.iter_mut();
            if let Some(railway) = known.into_iter().find(|one| one.company == company) {
                railway.lines = lines;
                let built = one.seat.stations.iter();
                let stood = |station: &&BuiltStation| {
                    let mut all = railway.buildings.iter();
                    !all.any(|building| building.at == station.at)
                };
                let new: Vec<Building> = built
                    .filter(stood)
                    .map(|station| Building {
                        name: station.label.clone(),
                        service: Service::Station(station.size),
                        slot: station.id,
                        at: station.at,
                        heading: station.heading,
                        on: None,
                        built: year,
                    })
                    .collect();
                railway.buildings.extend(new);
                // Its towers and sheds, which its own list has after those of the map.
                let own = one.seat.grown.iter().flat_map(|own| &own.buildings);
                let service = |one: &&Building| !matches!(one.service, Service::Station(_));
                let known: BTreeSet<usize> = railway.buildings.iter().map(|one| one.slot).collect();
                let new = own.filter(service).filter(|one| !known.contains(&one.slot));
                let new: Vec<Building> = new
                    .map(|one| Building {
                        on: None,
                        ..one.clone()
                    })
                    .collect();
                railway.buildings.extend(new);
            }
        }
        self.rivals = Some(rivals);
        self.count_track();
    }

    /// The towns as the company whose place it is sees them.
    fn towns_for_a_line(&self) -> Vec<Town> {
        let cells = |at: WorldPoint| at.map(|part| part / CELL_UNITS);
        let at: Vec<[f64; 2]> = self.places.iter().map(|place| cells(place.at)).collect();
        let reach = STATION_CATCHMENT / CELL_UNITS;
        let Some(freight) = self.freight() else {
            return Vec::new();
        };
        let estimate = || freight.loads_about(&at, reach);
        let recorded = self
            .rivals
            .as_ref()
            .is_some_and(|rivals| rivals.start.version >= crate::rivals::TOWN_LOADS_VERSION);
        let loads = if recorded {
            let mut estimates = None;
            at.iter()
                .enumerate()
                .map(|(index, centre)| {
                    freight
                        .recorded_town_loads(*centre)
                        .unwrap_or_else(|| estimates.get_or_insert_with(estimate)[index])
                })
                .collect()
        } else {
            estimate()
        };
        drop(freight);
        let served = self.guest.as_deref().map(|guest| &guest.served);
        let mut towns = Vec::with_capacity(at.len());
        for (place, at) in at.into_iter().enumerate() {
            let served = served.and_then(|all| all.get(place)).copied();
            let rights = self.rights();
            let open = rights.is_none_or(|rights| rights.lacking(self.places[place].at).is_none());
            towns.push(Town {
                place,
                at,
                worth: match open {
                    true => worth(loads[place], served.unwrap_or_default()),
                    false => 0.0,
                },
            });
        }
        towns
    }

    /// The first place near a town where a station with its own track may stand, the nearest
    /// to its middle first.
    fn site_in(&self, place: usize) -> Option<(WorldPoint, f64)> {
        let centre = self.places[place].at;
        let reach = (STATION_CATCHMENT / STEP) as i32;
        let steps = move || (-reach..=reach).map(|step| STEP * f64::from(step));
        let points = steps().flat_map(|x| steps().map(move |z| [centre[0] + x, centre[1] + z]));
        let mut points: Vec<WorldPoint> = points
            .filter(|at| distance(*at, centre) <= STATION_CATCHMENT)
            .collect();
        points.sort_by(|a, b| distance(*a, centre).total_cmp(&distance(*b, centre)));
        let headings = [0.0, std::f64::consts::FRAC_PI_2];
        points.into_iter().find_map(|at| {
            let mut headings = headings.into_iter();
            let stands = headings.find(|way| self.check_trackside_station(at, *way).is_ok());
            stands.map(|heading| (at, heading))
        })
    }

    /// Plans a line between new stations in `towns`, or from a station the company has to
    /// one. Nothing is built. The company has `most` to spend.
    fn plan_a_line(&mut self, from: Option<usize>, towns: &[usize], most: f64) -> Option<Planned> {
        let (network, prints) = (self.network.clone(), self.live_site.footprints.len());
        let cash = std::mem::replace(&mut self.player.cash, most);
        let planned = self.try_a_line(from, towns);
        self.player.cash = cash;
        self.live_site.footprints.truncate(prints);
        self.network = network;
        planned.filter(|line| line.cost <= most)
    }

    fn try_a_line(&mut self, from: Option<usize>, towns: &[usize]) -> Option<Planned> {
        if self.lays_straight() {
            return self.try_a_straight_line(from, towns);
        }
        let mut ends: Vec<usize> = from.into_iter().collect();
        let mut stations = Vec::with_capacity(towns.len());
        for place in towns {
            let (at, heading) = self.site_in(*place)?;
            let id = self.next_station_id() + stations.len();
            self.live_site.footprints.push(Footprint {
                slot: id,
                building_type: STATION_TYPE.to_string(),
                provenance: Provenance::Declared,
                polygon: station_polygon_by(self.angles, at, heading),
            });
            self.network.record_station_by(self.angles, id, at, heading);
            stations.push((at, heading));
            ends.push(id);
        }
        let own = self.network.paths().iter().map(Vec::as_slice);
        let others = self.others().iter().flat_map(|one| &one.lines);
        let lines = route::Lines::new(own.chain(others.map(|line| line.points())));
        let ends = [ends[0], *ends.get(1)?];
        let path = self.way_within(ends, BOUNDS, &lines).ok()?;
        if self.pays_by_parts() {
            return self.price_by_parts(towns, stations, path);
        }
        let cost = self.station_cost()? * stations.len() as f64 + self.track_cost(&path.points);
        Some(Planned {
            stations,
            path,
            laying: Laying::default(),
            cost,
            dear: None,
        })
    }

    fn pays_by_parts(&self) -> bool {
        let rivals = self.rivals.as_ref();
        rivals.is_some_and(|rivals| rivals.start.pays_by_parts())
    }

    /// The price of a line that the engine's own search found, by the parts the original
    /// would have laid of it.
    fn price_by_parts(
        &self,
        towns: &[usize],
        stations: Vec<(WorldPoint, f64)>,
        path: BuildTrackPath,
    ) -> Option<Planned> {
        let length = path_length(&path.points);
        // How much of the way belongs to each new station's stub. The last town is at the
        // path's end, and one before it at its start.
        let stub = |index: usize| {
            let reach = stub_reach(self.houses_of(towns[index]).1) * CELL_UNITS;
            let marker = self.places[towns[index]].at;
            let at_end = index + 1 == towns.len();
            let ends = crate::bridge::vertex_distances(&path.points);
            let point = |way: f64| {
                let along = if at_end { length - way } else { way };
                crate::bridge::point_at(&path.points, &ends, along)
            };
            let mut way = 0.0;
            while way < length / 2.0 && distance(point(way), marker) < reach {
                way += PIECE;
            }
            way.min(length / 2.0)
        };
        let far = length - stub(towns.len() - 1);
        let from = if towns.len() > 1 { stub(0) } else { 0.0 };
        let world = self.track_world();
        let height = |at: &WorldPoint| world.height(*at);
        let (start, end) = (path.points.first()?, path.points.last()?);
        let parts = Parts {
            stub: from,
            far,
            bend: Some(((from + far) / 2.0, height(end) >= height(start))),
        };
        self.priced(towns, stations, path, Laying::default(), parts)
    }

    /// The sizes of a town's houses added up, and how many buildings it has.
    pub(super) fn houses_of(&self, town: usize) -> (u32, usize) {
        let at = self.places[town].at.map(|part| part / CELL_UNITS);
        let freight = self.freight();
        let known = freight.and_then(|freight| freight.town_houses(at));
        known.unwrap_or_default()
    }

    /// A line between new stations in `towns`, or from track there is to one, with its price
    /// by its parts in the order the original lays them (`0x00402cb0`): a stub out of each
    /// new station, the way from one end to the bend, and the rest.
    pub(super) fn priced(
        &self,
        towns: &[usize],
        stations: Vec<(WorldPoint, f64)>,
        path: BuildTrackPath,
        laying: Laying,
        Parts { stub, far, bend }: Parts,
    ) -> Option<Planned> {
        let prices = self.prices_along(&path.points, laying);
        let sum = |from: f64, to: f64| -> f64 {
            let within = prices.iter().filter(|(at, _)| (from..to).contains(at));
            within.map(|(_, price)| price).sum()
        };
        // What lies under a station is laid with its stub.
        let own: Vec<f64> = stations.iter().map(|one| self.own_track(*one)).collect();
        let last = own.len() - 1;
        let mut parts = Vec::with_capacity(4);
        if towns.len() > 1 {
            parts.push(own[0] + sum(0.0, stub));
        }
        parts.push(own[last] + sum(far, f64::INFINITY));
        match bend {
            Some((bend, true)) => parts.extend([sum(stub, bend), sum(bend, far)]),
            Some((bend, false)) => parts.extend([sum(bend, far), sum(stub, bend)]),
            None => parts.push(sum(stub, far)),
        }

        let sizes: Vec<usize> = towns
            .iter()
            .map(|town| station_size(self.houses_of(*town).0))
            .collect();
        let dearness = self.dearness("station-build-cost");
        let bought: f64 = sizes.iter().map(|size| self.price_of_size(*size)).sum();
        let pieces =
            pieces_of(&path.points) + stations.len() * pieces_of(&station_track([0.0; 2], 0.0));
        let year = self.date().map_or(0, |date| date.year as i32);
        Some(Planned {
            stations,
            path,
            laying,
            cost: bought + parts.iter().sum::<f64>(),
            dear: Some(Dear {
                sizes,
                track: charged(&parts),
                services: services(pieces, year) * dearness,
            }),
        })
    }

    /// The middle of each piece of a path, along it, and its price.
    fn prices_along(&self, points: &[WorldPoint], laying: Laying) -> Vec<(f64, f64)> {
        let world = self.track_world_for(laying);
        if world.funds.is_none() {
            return Vec::new();
        }
        if let Some(factors) = world.piece_factors() {
            return crate::pieces::prices(points, &factors, &world);
        }
        // Without a market a unit of track has one price.
        let (count, length) = (pieces_of(points).max(1), path_length(points));
        let price = self.track_cost_for(points, laying) / count as f64;
        let middle = |index: usize| (index as f64 + 0.5) * length / count as f64;
        (0..count).map(|index| (middle(index), price)).collect()
    }

    /// Builds a line that was planned, with `most` to spend. What it costs beyond the cash
    /// overdraws the account.
    fn build_planned(&mut self, line: &Planned, most: f64) -> bool {
        let cash = std::mem::replace(&mut self.player.cash, most);
        let laid = self.track_left.map(|_| self.track_pieces(None));
        let size = |index: usize| line.dear.as_ref().map(|dear| dear.sizes[index]);
        let mut stations = line.stations.iter().enumerate();
        let built = stations.all(|(index, (at, heading))| {
            let size = size(index);
            self.build_trackside_of(*at, *heading, size).is_ok()
        }) && self.lay_path(&line.path, line.laying).is_ok();
        if let Some(dear) = line.dear.as_ref().filter(|_| built) {
            let stands = self.guest.as_ref().is_some_and(|guest| guest.served_apart);
            // What stands is paid for as it is built.
            let services = if stands { 0.0 } else { dear.services };
            self.pay_by_parts(dear.track, services);
            if stands {
                self.serve_a_line(&line.path.points, line.stations.len());
            }
        }
        debug_assert!(built, "a line was planned that cannot be built");
        self.count_what_is_laid(laid);
        self.player.cash = cash - (most - self.player.cash);
        self.know_ways();
        // It buys trains for it at once, not as the next month begins.
        let bought = self.run_guests_trains();
        let plans = self.guest.as_mut().and_then(|guest| guest.plans.as_mut());
        if let Some(plans) = plans {
            // A line is a reason to borrow as a train is.
            plans.bought |= bought || line.dear.is_some();
        }
        built
    }

    /// Books what the line just laid costs beyond its pieces' prices, and what serves the
    /// trains along it, where that does not stand itself. Declared: then it stands with the
    /// last new station.
    fn pay_by_parts(&mut self, track: f64, services: f64) {
        if self.prices.is_none() {
            return;
        }
        if let Some(line) = self.cleared.last_mut() {
            self.player.cash -= track - line.paid;
            line.paid = track;
        }
        let usual = self.prices.as_ref().map_or(0.0, |prices| prices.station);
        if let Some(id) = self.stations.last().map(|station| station.id) {
            let paid = self.station_paid(id, usual) + services;
            self.note_station(id, paid);
            self.player.cash -= services;
            // Its build is the one before the line's.
            let builds = self.cleared.len();
            if let Some(build) = self.cleared.get_mut(builds.wrapping_sub(2)) {
                build.paid += services;
            }
        }
    }

    /// Finds the first line of a company, between the best two of the towns nobody serves
    /// (`0x00404ce0`): of three that can be laid the one that is worth most for its price.
    fn find_a_first_line(&mut self) -> Option<FirstLine> {
        let mut towns = self.towns_for_a_line();
        let served = self.guest.as_deref().map(|guest| guest.served.clone());
        for town in &mut towns {
            let there = served.as_ref().and_then(|all| all.get(town.place));
            if there.is_some_and(|served| served.stations > 0) {
                town.worth = 0.0;
            }
        }
        let terrain = &self.world.terrain;
        let size = [terrain.cols, terrain.rows].map(|side| side.saturating_sub(1) as f64);
        let pairs = first_lines(&towns, size, &mut self.guest.as_mut()?.draws);
        // Who is charged by the parts builds what is best, and borrows for it.
        let most = match self.pays_by_parts() {
            true => AT_ANY_PRICE,
            false => self.player.cash,
        };
        let mut left: BTreeSet<usize> = BTreeSet::new();
        let mut best: Option<(f64, [usize; 2], Planned)> = None;
        let rivals = self.rivals.as_ref();
        let wants_three = rivals.is_some_and(|all| all.start.wants_three_lines());
        let [tries, enough] = match rivals.is_some_and(|all| all.start.tries_all()) {
            true => ALL_FIRST_LINES,
            false => FIRST_LINES,
        };
        let mut found = 0;
        for _ in 0..tries {
            let open = |place: &usize| !left.contains(place);
            let Some(pair) = pairs.iter().find(|pair| pair.towns.iter().all(open)) else {
                // The original forgets what it found.
                best = best.filter(|_| !wants_three);
                break;
            };
            if let Some(line) = self.plan_a_line(None, &pair.towns, most) {
                let score = pair.score / line.cost.max(1.0);
                if best.as_ref().is_none_or(|(most, ..)| score > *most) {
                    best = Some((score, pair.towns, line));
                }
                found += 1;
                if found == enough {
                    break;
                }
            }
            // The next pair is without one of these two.
            let first = self.guests_draw(1, 10) < 5;
            left.insert(pair.towns[usize::from(!first)]);
        }
        let (_, towns, line) = best?;
        Some(FirstLine { towns, line, most })
    }

    /// Lays the first line of a company.
    fn lay_a_first_line(&mut self) -> Option<[usize; 2]> {
        let FirstLine { towns, line, most } = self.find_a_first_line()?;
        if !self.build_planned(&line, most) {
            return None;
        }
        let buys_industry = self
            .rivals
            .as_ref()
            .is_some_and(|all| all.start.buys_industry());
        if let Some(date) = self.date().filter(|_| buys_industry) {
            self.guest_industry_turn(date);
        }
        Some(towns)
    }

    /// Finds a founder's line and lays it: the two towns, by which the company is named, and
    /// whether there is a line. Since the seventh version the chairman asks first
    /// (`0x004073a0`), and the company searches again with other draws (`0x004019e0`): where
    /// only that finds none it stands without a line until its next turn.
    fn lay_a_founders_line(&mut self) -> Option<([usize; 2], bool)> {
        let rivals = self.rivals.as_ref();
        if !rivals.is_some_and(|all| all.start.searches_twice()) {
            return self.lay_a_first_line().map(|towns| (towns, true));
        }
        let asked = self.find_a_first_line()?.towns;
        let laid = self.lay_a_first_line();
        Some((laid.unwrap_or(asked), laid.is_some()))
    }

    /// The map can lift a founder's territory checks for its first line only.
    fn found_with_a_line(&mut self, ignore_territories: bool) -> Option<([usize; 2], bool)> {
        let access = self
            .land
            .as_mut()
            .filter(|_| ignore_territories)
            .map(|land| {
                let original = land.access.clone();
                land.access.fill(true);
                original
            });
        let line = self.lay_a_founders_line();
        if let Some((land, access)) = self.land.as_mut().zip(access) {
            land.access = access;
        }
        line
    }

    /// Extends a railway to another town (`0x00406050`): of two it can reach the one that is
    /// worth most for its price. From where to where.
    fn lay_the_next_line(&mut self, reach: u8) -> Option<[usize; 2]> {
        let means = self.means(reach)?;
        let guest = self.guest.as_deref()?;
        let own: BTreeSet<usize> = guest.ways.joined().collect();
        let passed = guest.plans.as_ref()?.passed.clone();
        let put_off = |session: &mut Session, idle: bool| {
            let plans = session
                .guest
                .as_mut()
                .and_then(|guest| guest.plans.as_mut());
            if let Some(plans) = plans {
                plans.from += NO_TOWN;
                plans.idle = idle;
            }
        };
        let Some(budget) = Budget::of(&means) else {
            put_off(self, false);
            return None;
        };
        let stations = self.stations.iter().filter(|one| own.contains(&one.id));
        let stations: Vec<(usize, WorldPoint)> = stations.map(|one| (one.id, one.at)).collect();
        let cells = |at: WorldPoint| at.map(|part| part / CELL_UNITS);
        let at: Vec<[f64; 2]> = stations.iter().map(|(_, at)| cells(*at)).collect();
        let towns = self.towns_for_a_line();
        let rivals = self.rivals.as_ref();
        let in_order = rivals.is_some_and(|all| all.start.searches_in_order());
        let draws = &mut self.guest.as_mut()?.draws;
        let next = match in_order {
            true => weighed_towns(&towns, &at, draws),
            false => {
                let next = next_towns(&towns, &at, draws).into_iter();
                let (new, old): (Vec<_>, Vec<_>) =
                    next.partition(|one| !passed.contains(&one.place));
                match new.is_empty() {
                    true => old,
                    false => new,
                }
            }
        };
        let mut failed: Vec<usize> = Vec::new();
        let mut best: Option<(f64, (usize, usize), f64, Planned)> = None;
        let rivals = self.rivals.as_ref();
        let [tries, enough] = match rivals.is_some_and(|all| all.start.tries_all()) {
            true => ALL_NEXT_LINES,
            false => NEXT_LINES,
        };
        let (mut tried, mut found) = (0, 0);
        let mut by_the_way = next.iter();
        let mut gone_to: Vec<usize> = Vec::new();
        while found < enough && tried < tries {
            let town = match in_order {
                true => pick(&next, &gone_to, &passed),
                false => by_the_way.next().copied(),
            };
            let Some(town) = town else {
                break;
            };
            gone_to.push(town.place);
            // One that is not worth a line is a try too, where the original's way is gone.
            tried += usize::from(in_order);
            let Some(most) = budget.most(&town) else {
                continue;
            };
            tried += usize::from(!in_order);
            let there = self.places[town.place].at;
            let near = stations.iter().min_by(|a, b| {
                let order = distance(a.1, there).total_cmp(&distance(b.1, there));
                order.then_with(|| a.0.cmp(&b.0))
            });
            let from = near?.0;
            match self.plan_a_line(Some(from), &[town.place], most) {
                Some(line) => {
                    let score = town.worth / line.cost.max(1.0);
                    if best.as_ref().is_none_or(|(most, ..)| score > *most) {
                        best = Some((score, (from, town.place), most, line));
                    }
                    found += 1;
                }
                None => failed.push(town.place),
            }
        }
        failed.truncate(PASSED_OVER);
        if let Some(plans) = &mut self.guest.as_mut()?.plans {
            plans.passed = failed;
        }
        let Some((_, (from, to), most, line)) = best else {
            put_off(self, true);
            return None;
        };
        let built = self.build_planned(&line, most);
        if let Some(plans) = &mut self.guest.as_mut()?.plans {
            plans.idle = budget.is_ample();
        }
        let from = self.town_of(from).unwrap_or(to);
        built.then_some([from, to])
    }

    /// The town a station serves first, by its place on the map.
    fn town_of(&self, station: usize) -> Option<usize> {
        let station = self.stations.iter().find(|one| one.id == station)?;
        let name = station.serves.first()?;
        self.places.iter().position(|place| place.name == *name)
    }

    /// What the company whose place it is has for a line.
    fn means(&self, reach: u8) -> Option<Means> {
        let (date, books) = (self.date()?, self.books()?);
        let market = self.market_on(date, self.day());
        let bars = self.bars().unwrap_or_default();
        let rates = |more| books.credit_rating(&market, more);
        let age = date.year as i32 - i32::from(books.founded_year);
        let guest = self.guest.as_deref()?;
        let earned = |ago: usize| books.profit(ago).unwrap_or(0.0);
        let ever = books.lifetime_sums();
        Some(Means {
            cash: self.player.cash,
            stations: guest.ways.joined().count(),
            bonds: !bars.bonds && books.bonds.len() < MOST_BONDS && rates(0) > 4,
            rating: rates(1_000_000),
            earned: (age >= 2).then(|| [earned(1), earned(2), ever[0] - ever[1]]),
            reach,
            traits: guest.plans.as_ref()?.traits,
        })
    }

    /// Who serves each town, as another company than the one with number `company` sees it.
    pub(super) fn served_towns(&self, company: u32) -> Vec<Served> {
        let mut served = vec![Served::default(); self.places.len()];
        let mut take = |stations: &[BuiltStation], joined: &BTreeSet<usize>, own, rival| {
            for station in stations.iter().filter(|one| joined.contains(&one.id)) {
                for name in &station.serves {
                    let mut places = self.places.iter();
                    if let Some(place) = places.position(|place| place.name == *name) {
                        served[place].stations += 1;
                        served[place].own |= own;
                        served[place].by_rivals |= rival;
                    }
                }
            }
        };
        let places = self.station_places();
        let joined = places.iter().filter(|one| {
            let mut others = places.iter();
            others.any(|other| other.chain == one.chain && other.station != one.station)
        });
        take(
            &self.stations,
            &joined.map(|one| one.station).collect(),
            false,
            false,
        );
        for one in self.rivals.iter().flat_map(|rivals| &rivals.all) {
            if one.ended.is_none() {
                let own = one.id == company;
                take(&one.seat.stations, &one.joined(), own, !own);
            }
        }
        served
    }
}
