//! The service towers and maintenance sheds a company builds (`docs/evidence/service-buildings-v1.md`).
//! One joins the buildings of the railway the company began with, so what is taken down,
//! destroyed or bought with a railway holds for it too.

use std::sync::Arc;

use super::*;
use crate::bridge::PIECE;
use crate::services::{
    along_a_line, check_service, places_along, Serves, Supply, BUILT_SERVICE_BASE,
};
use crate::standing::Building;
use crate::track::{pieces_of, station_track, BuildKind, TrackSpot};

/// How many places to either side are tried for one, a piece and a half apart.
const TRIES: i32 = 60;

/// More than any tower or shed costs.
const AMPLE: f64 = 1e9;

impl Session {
    /// Lets trains be served at towers and sheds alone, a boot input: in a game whose
    /// trains take water, sand and oil along, before any order, or `None`.
    pub fn with_services(mut self) -> Option<Session> {
        if self.pulling.is_none() || !self.orders.is_empty() || self.tick != 0 {
            return None;
        }
        self.serviced = true;
        self.boot_digest.take();
        Some(self)
    }

    /// Whether the player builds towers and sheds in this game, and needs them.
    pub fn has_services(&self) -> bool {
        self.serviced
    }

    /// Whether a station gives trains water, sand and oil. To those of the computer's
    /// companies it did until their towers and sheds stood (`rivals` 10).
    pub(super) fn stations_serve(&self) -> bool {
        let guest = self.guest.as_ref();
        !self.serviced || guest.is_some_and(|guest| !guest.served_apart)
    }

    /// Which place among all footprints one has: those of each company apart.
    fn service_slot(&self, index: usize) -> usize {
        let company = self
            .guest
            .as_ref()
            .map_or(self.numbers, |guest| guest.numbers);
        BUILT_SERVICE_BASE + 1_000 * company + index
    }

    /// Where a train is served on the way between its stops and back, along it, and with
    /// what; `None` for one without a way and in a game whose trains take nothing along.
    pub fn places_on_way(&self, train: usize) -> Option<Vec<(f64, Supply)>> {
        let trains = self.trains();
        let (way, _) = trains.iter().find(|one| one.id == train)?.route?;
        self.served_along(way)
    }

    /// What a train finds on the way between its stops; `None` for one without a way and
    /// in a game whose trains take nothing along.
    pub fn served_on_way(&self, train: usize) -> Option<Supply> {
        let served = self.places_on_way(train)?.into_iter();
        let served = served.map(|(_, supply)| supply);
        Some(served.fold(Supply::default(), Supply::and))
    }

    /// What a tower or a shed costs now; `None` where building is free.
    pub fn service_price(&self, serves: Serves) -> Option<f64> {
        self.prices.as_ref()?;
        Some(serves.price() * self.dearness("station-build-cost"))
    }

    /// Checks a [`SessionOrder::BuildService`] as [`Session::apply`] would, without
    /// applying it; the building's centre and heading.
    pub fn check_service(
        &self,
        serves: Serves,
        (path, at): (usize, WorldPoint),
        flipped: bool,
    ) -> Result<(WorldPoint, f64), StationRefusal> {
        if !self.serviced {
            return Err(StationRefusal::NoServices);
        }
        let taken: Vec<WorldPoint> = self
            .stations
            .iter()
            .filter_map(|one| {
                let (path, vertex) = self.network.stand_of(one.id)?;
                Some(self.network.paths()[path][vertex])
            })
            .chain(self.service_places().into_iter().map(|(_, at)| at))
            .collect();
        let world = self.track_world();
        let place = check_service(&world, &self.network, serves, (path, at), flipped, &taken)?;
        if let Some(price) = self.service_price(serves) {
            afford(price, self.player.cash).map_err(StationRefusal::TooExpensive)?;
        }
        Ok(place)
    }

    /// Where one would stand for a pointer at `near`: the nearest place on the company's
    /// track, and on which side, the first that nothing refuses.
    pub fn service_spot(&self, serves: Serves, near: WorldPoint) -> Option<(TrackSpot, bool)> {
        let spot = self.network.spot_near(near)?;
        let side = |flipped: bool| {
            crate::track::distance(serves.beside_by(self.angles, &spot, flipped).0, near)
        };
        let nearer = side(true) < side(false);
        let fits = |flipped: &bool| {
            let checked = self.check_service(serves, (spot.path, spot.at), *flipped);
            matches!(checked, Ok(_) | Err(StationRefusal::TooExpensive(_)))
        };
        let flipped = [nearer, !nearer].into_iter().find(fits);
        Some((spot, flipped.unwrap_or(nearer)))
    }

    /// Where the next tower or shed for a train at work belongs, and on which side: so that
    /// nowhere on its way to its last stop and back it runs farther than it should from one
    /// to the next ([`crate::pull::reach_of`]). The first goes into the middle of the line, or
    /// of the first of the parts that a longer one needs one for each. `None` where it finds enough.
    /// Whether the company can pay for it is not asked. Where a tower or a shed counts for those
    /// who travel, it goes as near to there as it does not stand between two stations of the
    /// company ([`Session::parted_by`]), if there is such a place and the train gets as far.
    pub fn next_service(&self, train: usize, serves: Serves) -> Option<(TrackSpot, bool)> {
        if !self.serviced {
            return None;
        }
        let way = self.places_on_way(train)?;
        let there = way.into_iter().filter(|(_, supply)| supply.has(serves));
        let there: Vec<f64> = there.map(|(at, _)| at).collect();
        let reach = self.reach_of_train(train, serves)?;
        let trains = self.trains();
        let (path, _) = trains.iter().find(|one| one.id == train)?.route?;
        let whole = path.length();
        // Where one is wanted, and between where it may stand.
        let (wanted, from, to, line) = match there.first() {
            Some(first) => {
                let on = there.iter().skip(1).copied().chain([whole + first]);
                let far = |(at, next): &(f64, f64)| next - at > reach;
                let (at, _) = there.iter().copied().zip(on).find(far)?;
                (at + reach, at, at + reach, None)
            }
            // It goes there and back, and one half of that is the line. So many belong on it,
            // each in the middle of its part.
            None => {
                let line = whole / 2.0;
                let parts = (line / reach).ceil().max(1.0);
                (
                    line / parts / 2.0,
                    0.0,
                    line,
                    (parts <= 1.0).then_some(line),
                )
            }
        };
        let points: Vec<WorldPoint> = path.points.iter().map(|[x, z, _]| [*x, *z]).collect();
        let steps = (0..=TRIES).flat_map(|step| [-step, step]);
        let places = steps.map(|step| wanted + f64::from(step) * 1.5 * crate::bridge::PIECE);
        let places = places.filter(|at| *at > from && *at <= to);
        let fits = |at: f64| {
            // Past the end the way begins again.
            let at = if at > whole { at - whole } else { at };
            let near = crate::bridge::point_at(&points, &path.cumulative, at);
            let (spot, flipped) = self.service_spot(serves, near)?;
            // The nearest track where one may stand can be another line.
            if crate::track::distance(spot.at, near) > 1.0 {
                return None;
            }
            match self.check_service(serves, (spot.path, spot.at), flipped) {
                Ok(_) | Err(StationRefusal::TooExpensive(_)) => Some((spot, flipped)),
                Err(_) => None,
            }
        };
        let between = self.between_stations();
        let mut found = None;
        for at in places {
            // The one tower of a line is passed on the way there and on the way back: from it to
            // the further end and to it again a train must come with what it has.
            let far = line.map_or(0.0, |line| 2.0 * at.max(line - at));
            if found.is_some() && far > reach {
                continue;
            }
            let Some((spot, flipped)) = fits(at) else {
                continue;
            };
            let centre = serves.beside_by(self.angles, &spot, flipped).0;
            if between.as_ref().and_then(|parts| parts(centre)).is_none() {
                return Some((spot, flipped));
            }
            found = found.or(Some((spot, flipped)));
        }
        found
    }

    /// Two stations of the company between which nobody travels any more if a tower or a shed
    /// stands at a place: it reaches some of what each of them does, and nobody sets out for
    /// where the same one reaches (`docs/evidence/income-of-a-line-v1.md`). `None` where there
    /// are no such two, and in a game where they do not count.
    pub fn parted_by(&self, at: WorldPoint) -> Option<[usize; 2]> {
        self.between_stations()?(at)
    }

    fn between_stations(&self) -> Option<impl Fn(WorldPoint) -> Option<[usize; 2]>> {
        let carriage = self.carriage.as_ref()?;
        if !carriage.counts_posts() || !self.has_express() {
            return None;
        }
        let freight = self.freight()?;
        let cells = |one: &BuiltStation| (one.id, freight.stop_cells(one.id));
        let stations: Vec<(usize, Vec<usize>)> = self.stations.iter().map(cells).collect();
        let ground = freight.map().ground.clone();
        Some(move |at: WorldPoint| {
            let post =
                crate::freight::post_cells(&ground, at.map(|at| at / crate::freight::CELL_UNITS));
            let near = stations.iter().filter(|(_, cells)| {
                // One that has a cell of its own there; two in one town share theirs.
                cells.iter().any(|cell| post.contains(cell))
            });
            let near: Vec<_> = near.collect();
            let apart = |a: &[usize], b: &[usize]| !a.iter().any(|cell| b.contains(cell));
            let pairs = near.iter().enumerate();
            let mut pairs =
                pairs.flat_map(|(at, one)| near[at + 1..].iter().map(move |b| (one, b)));
            let (a, b) = pairs.find(|(a, b)| apart(&a.1, &b.1))?;
            Some([a.0, b.0])
        })
    }

    pub(super) fn build_service(
        &mut self,
        serves: Serves,
        (path, at): (usize, WorldPoint),
        flipped: bool,
    ) -> Result<(), StationRefusal> {
        let (centre, heading) = self.check_service(serves, (path, at), flipped)?;
        let paid = self.service_price(serves).unwrap_or(0.0);
        let mut railway = self.own_standing().cloned().unwrap_or_default();
        let index = railway.buildings.len();
        let slot = self.service_slot(index);
        railway.buildings.push(Building {
            name: self.service_name(serves, centre),
            service: serves.service(),
            slot,
            at: centre,
            heading,
            on: Some((path, at)),
            built: self.date().map_or(0, |date| date.year as i32),
        });
        self.grown = Some(Arc::new(railway));
        self.live_site.footprints.push(Footprint {
            slot,
            building_type: serves.building_type().to_string(),
            provenance: Provenance::Declared,
            polygon: serves.polygon_by(self.angles, centre, heading),
        });
        self.network.record_service(index, path, at);
        self.player.cash -= paid;
        self.cleared.push(ClearedRoute {
            paid,
            route: None,
            train: None,
            stops: None,
            aboard: Aboard::default(),
        });
        self.trains_run_on();
        Ok(())
    }

    /// Puts the sheds and towers of a rival along the line it just laid, each at the first
    /// place that takes it from where the original looks (`0x00402cb0`): two pieces at a time
    /// to either side, and four from the last at the least.
    /// `new` is how many stations came with it, each with track of its own: where it is two,
    /// one before the path and one after it, and where it is one, after it.
    pub(super) fn serve_a_line(&mut self, laid: &[WorldPoint], new: usize) {
        let path = self.network.commits() - 1;
        let own = pieces_of(&station_track([0.0; 2], 0.0));
        let pieces = pieces_of(laid) + new * own;
        let before = if new > 1 { own } else { 0 };
        let ends = crate::bridge::vertex_distances(laid);
        let whole = ends[ends.len() - 1];
        let year = self.date().map_or(0, |date| date.year as i32);
        let count = |serves| along_a_line(serves, pieces, year);
        let counts = [count(Serves::Shed), count(Serves::Tower)];
        // As the rest of the line, they may overdraw the account.
        let cash = std::mem::replace(&mut self.player.cash, AMPLE);
        let mut taken: Vec<usize> = Vec::new();
        for (serves, count, others) in [
            (Serves::Shed, counts[0], counts[1]),
            (Serves::Tower, counts[1], counts[0]),
        ] {
            for wanted in places_along(serves, count, others, pieces) {
                let tries =
                    (0..50).flat_map(|step| [wanted + 2 * step, wanted.wrapping_sub(2 * step)]);
                for piece in tries.filter(|piece| (1..pieces - 1).contains(piece)) {
                    let near = |other: &usize| other.abs_diff(piece) <= 4;
                    let along = (piece as f64 + 0.5 - before as f64) * PIECE;
                    if taken.iter().any(near) || !(0.0..whole).contains(&along) {
                        continue;
                    }
                    let at = crate::bridge::point_at(laid, &ends, along);
                    let spot = self.network.spot_on(path, at);
                    let spot = spot.filter(|spot| crate::track::distance(spot.at, at) < 1.0);
                    let Some(spot) = spot else {
                        continue;
                    };
                    let mut sides = [false, true].into_iter();
                    if sides.any(|side| self.build_service(serves, (path, spot.at), side).is_ok()) {
                        taken.push(piece);
                        break;
                    }
                }
            }
        }
        self.player.cash = cash - (AMPLE - self.player.cash);
    }

    /// The town it is near, and the number of those of its name.
    fn service_name(&self, serves: Serves, at: WorldPoint) -> String {
        let away = |place: &&Place| crate::track::distance(place.at, at);
        let near = self.places.iter();
        let near = near.min_by(|a, b| away(a).total_cmp(&away(b)));
        let base = match near {
            Some(place) => format!("{} {}", place.name, serves.title()),
            None => serves.title().to_string(),
        };
        let own = self.own_standing().map_or(&[][..], |own| &own.buildings);
        let taken = |name: &str| own.iter().any(|one| one.name == name);
        if !taken(&base) {
            return base;
        }
        let mut names = (2..).map(|number| format!("{base} {number}"));
        names.find(|name| !taken(name)).expect("one is free")
    }

    /// Takes the last one built off the map again, for an undo: its place in the network
    /// and its price are the caller's.
    pub(super) fn forget_service(&mut self, building: usize) {
        let Some(own) = &self.grown else {
            return;
        };
        let mut railway = (**own).clone();
        debug_assert_eq!(building + 1, railway.buildings.len());
        railway.buildings.truncate(building);
        self.grown = Some(Arc::new(railway));
        let slot = self.service_slot(building);
        self.live_site.footprints.retain(|one| one.slot != slot);
    }

    /// What was paid for those that an undo still reaches.
    pub(super) fn paid_for_services(&self) -> f64 {
        let builds = self.network.build_kinds().into_iter().zip(&self.cleared);
        let services = builds.filter(|(kind, _)| matches!(kind, BuildKind::Service(_)));
        services.map(|(_, build)| build.paid).sum()
    }
}
