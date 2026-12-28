//! What an event hands from company to company (`0x00430040`,
//! `docs/evidence/event-property-v1.md`): the company it names gets the track with its
//! stations, or the trains, in a territory or everywhere, whoever had them.
//!
//! The original changes the owner and nothing else. The value of a thing and its upkeep, which
//! goes by the value, stay in the books of the company that had it ([`Aside`]), and what the
//! thing earns is the new one's. The maps ask for trains alone, or for all three together. The
//! engine cannot part a station from its track, so either of them alone is left out, and so
//! are other buildings.

use std::collections::BTreeSet;
use std::fmt::Write;

use rt3_kit::events::kind::{Action, Belongings};

use super::fleet::Fleet;
use super::rivals::HandedLine;
use super::{Assets, Session, TargetKind};
use crate::effects::SEIZES;
use crate::rules::Subject;
use crate::standing::{Building, Railway, Service};
use crate::track::Stretch;

/// What a company's books have more, or less, than what it has: the values of what it lost
/// by an event, and less those of what it got so.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Aside {
    track: f64,
    stations: f64,
    trains: f64,
}

impl Aside {
    fn of(assets: &Assets) -> Aside {
        Aside {
            track: assets.track,
            stations: assets.stations,
            trains: assets.trains,
        }
    }

    /// Adds a part of another.
    pub fn join(&mut self, other: &Aside, part: f64) {
        self.track += other.track * part;
        self.stations += other.stations * part;
        self.trains += other.trains * part;
    }

    pub fn add_to(&self, assets: &mut Assets) {
        // Not even a zero is added where there is nothing: books can stand at minus zero, and
        // a kept game's digest has the bits.
        if *self == Aside::default() {
            return;
        }
        assets.track += self.track;
        assets.stations += self.stations;
        assets.trains += self.trains;
    }

    /// Its text in the digest. Nothing for a company that no event took from or gave to.
    pub fn write(&self, out: &mut String, whose: &str) {
        if *self != Aside::default() {
            let [track, stations, trains] =
                [self.track, self.stations, self.trains].map(f64::to_bits);
            writeln!(
                out,
                "aside {whose} {track:016x} {stations:016x} {trains:016x}"
            )
            .unwrap();
        }
    }
}

/// What one company hands over.
struct Seized {
    line: Option<HandedLine>,
    trains: Fleet,
}

impl Session {
    /// Whether an event hands such things over in this game, with the others it names.
    pub(super) fn seizes(&self, what: Belongings, beside: &[Action]) -> bool {
        let with = |other| beside.contains(&Action::Confiscate(other));
        self.events_version() >= Some(SEIZES)
            && self.fleet.is_some()
            && match what {
                Belongings::Trains => true,
                Belongings::Track => with(Belongings::Stations),
                Belongings::Stations => with(Belongings::Track),
                Belongings::All | Belongings::Buildings => false,
            }
    }

    /// Hands what an event names to the company it names. `effects` are the event's.
    pub(super) fn confiscate(&mut self, effects: &[Action], subject: Subject) {
        let Some(company) = subject.company else {
            return;
        };
        let named = |what| effects.contains(&Action::Confiscate(what));
        let line = named(Belongings::Track) && named(Belongings::Stations);
        let trains = named(Belongings::Trains);
        let own = company == self.own_party();
        let rivals = self.rivals.as_ref();
        let to = rivals.and_then(|rivals| rivals.place(company.id));
        if !own && to.is_none() {
            return;
        }
        let count = rivals.map_or(0, |rivals| rivals.count());
        let mut found: Vec<Seized> = Vec::new();
        if !own {
            found.push(self.part_with(line, trains, subject.territory));
        }
        for index in (0..count).filter(|index| Some(*index) != to) {
            let part = |session: &mut Session| {
                let part = session.part_with(line, trains, subject.territory);
                session.know_ways();
                part
            };
            found.extend(self.as_any_rival(index, part));
            self.show_what_stands(index);
        }
        match to {
            None => self.receive(found),
            Some(index) => {
                self.as_rival(index, |session| {
                    session.receive(found);
                    session.know_ways();
                });
                self.show_what_stands(index);
            }
        }
        self.count_track();
    }

    /// Takes from the company whose place it is what lies in a territory. Its books stay.
    fn part_with(&mut self, line: bool, trains: bool, territory: Option<i32>) -> Seized {
        let before = Aside::of(&self.assets());
        let ids = match trains {
            true => self.trains_in(territory),
            false => Vec::new(),
        };
        let version = self.fleet.as_ref().map_or(0, Fleet::version);
        let fleet = self.fleet.as_mut();
        let trains = fleet.map_or_else(|| Fleet::of(version), |fleet| fleet.part(&ids));
        let line = line.then(|| self.part_with_line(territory));
        self.keep_the_books(before);
        if let Some(line) = &line {
            let gone = line.stations.iter().map(|station| station.id).collect();
            self.trains_go_on_without(&gone);
        }
        self.count_track();
        Seized { line, trains }
    }

    /// The track that lies in a territory, with the stations and service buildings there.
    fn part_with_line(&mut self, territory: Option<i32>) -> HandedLine {
        let inside = self.lies_in(territory);
        let pieces = self.pieces();
        let kept = self.settle_books();
        let middle = |piece: &usize| {
            let (path, at) = pieces.place(*piece);
            let line = pieces.line(Stretch {
                path,
                from: at,
                to: at,
            });
            let ends = line.first().zip(line.last());
            ends.is_some_and(|(a, b)| inside([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]))
        };
        let mut goes: BTreeSet<usize> = (0..pieces.count()).filter(middle).collect();
        // A station goes by where it stands, and the pieces its trains stop at go with it.
        for station in &self.stations {
            let at = self.network.pieces_at_station(&pieces, station.id);
            match inside(station.at) {
                true => goes.extend(at),
                false => goes.retain(|piece| !at.contains(piece)),
            }
        }
        let goes = self.with_whole_bridges(&pieces, &goes);
        let stays = (0..pieces.count()).filter(|piece| !goes.contains(piece));
        let stays: BTreeSet<usize> = stays.collect();
        let goes_with = |station: &usize| {
            let at = self.network.pieces_at_station(&pieces, *station);
            !at.is_disjoint(&goes)
        };
        let all = self.stations.iter().map(|station| station.id);
        let (theirs, own): (Vec<usize>, Vec<usize>) = all.partition(goes_with);
        let railway = self.own_standing().cloned().unwrap_or_default();
        let count = railway.buildings.len();
        let serves = |index: usize| {
            let building = &railway.buildings[index];
            let on = building
                .on
                .and_then(|(_, at)| pieces.nearest(at, |_| true))
                .filter(|(_, away)| *away < 1.0);
            on.map_or_else(|| inside(building.at), |(piece, _)| goes.contains(&piece))
        };
        let part = |gone: &BTreeSet<usize>, without: &[usize]| {
            let cut = self.network.without_pieces(&pieces, gone);
            let paid = self.paid_on(&pieces, &cut.from, &kept);
            let network = without.iter().fold(cut.network, |network, station| {
                network.without_station(*station)
            });
            (network, paid)
        };
        let (network, paid) = part(&stays, &own);
        let (left, left_paid) = part(&goes, &theirs);
        let handed = kept.parted(paid, |id| theirs.contains(&id), serves, count);
        let rest = kept.parted(left_paid, |id| own.contains(&id), |one| !serves(one), count);
        let stations = std::mem::take(&mut self.stations);
        let (stations, own) = stations
            .into_iter()
            .partition(|station| theirs.contains(&station.id));
        self.stations = own;
        let mut railway = Railway {
            lines: Vec::new(),
            trains: Vec::new(),
            ..railway
        };
        self.name_the_prints(&mut railway, &stations);
        self.network = left;
        self.kept = Some(Box::new(rest));
        self.cleared.clear();
        for station in &stations {
            let site = &mut self.live_site;
            site.stations.retain(|target| {
                !matches!(target.kind, TargetKind::StationPoint { station: id, .. } if id == station.id)
            });
        }
        HandedLine {
            kept: handed,
            network,
            stations,
            railway,
        }
    }

    /// The player's stations are on the ground by their own ids, and so are they for whoever
    /// has them next.
    pub(super) fn name_the_prints(&self, railway: &mut Railway, stations: &[super::BuiltStation]) {
        if self.guest.is_some() {
            return;
        }
        for building in &mut railway.buildings {
            if let Some(station) = stations.iter().find(|one| one.at == building.at) {
                building.slot = station.id;
            }
        }
    }

    /// Takes over what others handed over. Its books stay as they were.
    fn receive(&mut self, found: Vec<Seized>) {
        let before = Aside::of(&self.assets());
        for one in found {
            if let Some(line) = one.line {
                if !line.network.paths().is_empty() || !line.stations.is_empty() {
                    self.join_line(line, 1.0);
                }
            }
            self.take_trains(Some(one.trains));
        }
        self.keep_the_books(before);
    }

    /// Lets the company's track, stations and trains stand at what they stood at before.
    fn keep_the_books(&mut self, before: Aside) {
        let now = Aside::of(&self.assets());
        self.aside.join(&before, 1.0);
        self.aside.join(&now, -1.0);
    }

    /// Shows everybody what a rival's railway is now.
    pub(super) fn show_what_stands(&mut self, index: usize) {
        let Some((lines, buildings)) = self.as_any_rival(index, |session| {
            let lines = session.network.lines(&session.track_world());
            (lines, session.what_stands())
        }) else {
            return;
        };
        let Some(rivals) = &mut self.rivals else {
            return;
        };
        rivals.show(index, lines, buildings);
    }

    /// The buildings of the company's railway that stand.
    fn what_stands(&self) -> Vec<Building> {
        let services = self.services();
        let own = self.own_standing().map_or(&[][..], |own| &own.buildings);
        let station = |at| self.stations.iter().find(move |one| one.at == at);
        let mut all: Vec<Building> = Vec::new();
        for (index, one) in own.iter().enumerate() {
            let stands = match one.service {
                Service::Station(_) => station(one.at).is_some(),
                _ => services.contains(&index),
            };
            if stands && !all.iter().any(|known| known.at == one.at) {
                all.push(one.clone());
            }
        }
        for one in &self.stations {
            if !all.iter().any(|known| known.at == one.at) {
                all.push(Building {
                    name: one.label.clone(),
                    service: Service::Station(one.size),
                    slot: one.id,
                    at: one.at,
                    heading: one.heading,
                    on: None,
                    built: self.date().map_or(0, |date| date.year as i32),
                });
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_aside_leaves_every_bit_of_the_books() {
        let mut assets = Assets {
            track: -0.0,
            stations: -0.0,
            trains: -0.0,
            ..Assets::default()
        };
        Aside::default().add_to(&mut assets);
        for value in [assets.track, assets.stations, assets.trains] {
            assert_eq!(value.to_bits(), (-0.0_f64).to_bits());
        }
        let half = Aside {
            track: 2.0,
            stations: 4.0,
            trains: -6.0,
        };
        let mut aside = Aside::default();
        aside.join(&half, 0.5);
        aside.add_to(&mut assets);
        assert_eq!(
            (assets.track, assets.stations, assets.trains),
            (1.0, 2.0, -3.0)
        );
    }
}
