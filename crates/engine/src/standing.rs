//! The railway that stands on a map as a game begins (#420,
//! `docs/evidence/standing-railways-v1.md`): the original's pieces of track as lines of
//! this engine's network, with what carries each piece, the stations on them and the
//! trains. The player's own is run by the session; those of other companies are kept,
//! drawn and in the way, and do nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use rt3_kit::rail::{self, TrackLayout, TrackStructure};
use rt3_kit::standing as kit;

use crate::bridge::{BridgeKind, RailPoint, Raised};
use crate::carriage::{CarChoice, Extras};
use crate::pull::Trouble;
use crate::session::Priority;
use crate::track::{distance, nearest_on_segment, WorldPoint};

/// The version of these rules a new game is started with.
pub const STANDING_VERSION: u32 = 1;

/// Two places closer than this that are not joined are moved apart by [`APART`], so that
/// every place of the network is one place.
const SAME: f64 = 0.02;
const APART: f64 = 1.0 / 32.0;
/// A joint whose two pieces lie further apart is none.
const MOST_GAP: f64 = 1.0;
/// The original's rails lie so far over the ground.
pub(crate) const RAILS_AT: f64 = 4.5;

/// What a piece of track lies on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carrier {
    Ground,
    /// The ramp of a bridge or an overpass.
    Ramp,
    /// A bridge, an overpass or a tunnel.
    Built(BridgeKind),
}

/// A piece of the original's track, or a half of one that a station stands at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    pub carrier: Carrier,
    /// Two lines of rails side by side, one for each way (`0x0048a620`). A piece between
    /// single and double track has both.
    pub double: bool,
    /// The same without the pieces in between.
    pub layout: Layout,
    pub electric: bool,
    /// False for the second half of a piece.
    pub begins: bool,
}

/// How many tracks a piece carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layout {
    Single,
    Transition,
    Double,
}

impl Piece {
    /// Plain track on the ground.
    pub fn plain() -> Piece {
        Piece::of(Carrier::Ground, Layout::Single, false)
    }

    pub fn of(carrier: Carrier, layout: Layout, electric: bool) -> Piece {
        Piece {
            carrier,
            double: layout != Layout::Single,
            layout,
            electric,
            begins: true,
        }
    }
}

/// A line of standing track.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    points: Vec<WorldPoint>,
    /// The rails' height at each point.
    heights: Vec<f64>,
    /// How far along the line each point is.
    along: Vec<f64>,
    /// What lies between each two points.
    pieces: Vec<Piece>,
    /// The line each of its ends branches off, by its place in the railway; `None` for a
    /// free end. A line that closes on itself names itself at its last.
    pub onto: [Option<usize>; 2],
    /// What was paid for each of `pieces`, as far as the map says; nothing for the second
    /// half of one.
    paid: Vec<f64>,
    /// How much ran over each of `pieces` before the game began. A view, not in the digest.
    passed: Vec<f64>,
    /// Two corners of the box round its points.
    corners: [WorldPoint; 2],
}

/// Two corners of the box round some points.
fn corners(points: &[WorldPoint]) -> [WorldPoint; 2] {
    let axis = |axis: usize| points.iter().map(move |at| at[axis]);
    [
        [0, 1].map(|side| axis(side).fold(f64::INFINITY, f64::min)),
        [0, 1].map(|side| axis(side).fold(f64::NEG_INFINITY, f64::max)),
    ]
}

impl Line {
    /// `None` unless every number is finite, there is a piece between each two points,
    /// and none is of no length.
    pub fn new(
        points: Vec<WorldPoint>,
        heights: Vec<f64>,
        pieces: Vec<Piece>,
        onto: [Option<usize>; 2],
    ) -> Option<Line> {
        let finite = points
            .iter()
            .flatten()
            .chain(&heights)
            .all(|v| v.is_finite());
        let fits =
            points.len() >= 2 && heights.len() == points.len() && pieces.len() + 1 == points.len();
        let along = crate::bridge::vertex_distances(&points);
        let grows = along.windows(2).all(|pair| pair[1] > pair[0]);
        let whole = pieces.iter().map(|piece| f64::from(u8::from(piece.begins)));
        let paid = whole.collect();
        (finite && fits && grows).then(|| Line {
            corners: corners(&points),
            paid,
            passed: vec![0.0; pieces.len()],
            points,
            heights,
            along,
            pieces,
            onto,
        })
    }

    /// The same line with what was paid for each of its pieces. One the map has no price of
    /// counts as much as any other.
    fn with_paid(mut self, paid: Vec<f64>) -> Line {
        if paid.iter().sum::<f64>() > 0.0 {
            self.paid = paid;
        }
        self
    }

    /// What ran over each of its legs before the game began, where anything did: on double track
    /// over both together, of which the map counts each half (`0x0048a590`).
    pub(crate) fn passed(&self) -> impl Iterator<Item = ([WorldPoint; 2], f64)> + '_ {
        let legs = self.pieces.iter().zip(&self.passed).enumerate();
        let both = |piece: &Piece| match piece.layout {
            Layout::Double => 2.0,
            _ => 1.0,
        };
        legs.filter(|(_, (_, count))| **count > 0.0)
            .map(move |(leg, (piece, count))| {
                let ends = [self.points[leg], self.points[leg + 1]];
                (ends, count * both(piece))
            })
    }

    pub fn points(&self) -> &[WorldPoint] {
        &self.points
    }

    /// Whether it lies clearly further than `reach` from all of some points and from what
    /// is between them.
    pub(crate) fn is_far_from(&self, points: &[WorldPoint], reach: f64) -> bool {
        crate::track::far_apart(&self.corners, points, reach)
    }

    /// How the track is laid at a place that lies within `reach` of the line.
    pub(crate) fn layout_near(&self, at: WorldPoint, reach: f64) -> Option<Layout> {
        let away = |leg: &usize| {
            let ends = [self.points[*leg], self.points[leg + 1]];
            distance(nearest_on_segment(at, ends[0], ends[1]), at)
        };
        let legs = 0..self.pieces.len();
        let leg = legs.min_by(|a, b| away(a).total_cmp(&away(b)))?;
        (away(&leg) <= reach).then(|| self.pieces[leg].layout)
    }

    /// Where its whole pieces begin along the line, in turn.
    fn starts(&self) -> Vec<usize> {
        let legs = 0..self.pieces.len();
        legs.filter(|leg| self.pieces[*leg].begins).collect()
    }

    /// Where its whole pieces begin and end along the line.
    pub(crate) fn piece_ends(&self) -> Vec<f64> {
        let starts = self.starts().into_iter().map(|leg| self.along[leg]);
        starts.chain([self.length()]).collect()
    }

    /// What was paid for each of its whole pieces, to be compared with each other.
    pub(crate) fn paid(&self) -> Vec<f64> {
        self.starts()
            .into_iter()
            .map(|leg| self.paid[leg])
            .collect()
    }

    /// The part of the line from one of its whole pieces to another. It names no line that
    /// it branches off: the network knows.
    pub(crate) fn part(&self, from: usize, to: usize) -> Line {
        let starts = self.starts();
        let first = starts[from];
        let last = starts.get(to + 1).copied().unwrap_or(self.pieces.len());
        let points = self.points[first..=last].to_vec();
        Line {
            along: crate::bridge::vertex_distances(&points),
            corners: corners(&points),
            points,
            heights: self.heights[first..=last].to_vec(),
            pieces: self.pieces[first..last].to_vec(),
            onto: [None; 2],
            paid: self.paid[first..last].to_vec(),
            passed: self.passed[first..last].to_vec(),
        }
    }

    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    pub fn length(&self) -> f64 {
        self.along[self.along.len() - 1]
    }

    fn leg(&self, along: f64) -> usize {
        let last = self.pieces.len() - 1;
        self.along[1..]
            .partition_point(|end| *end < along)
            .min(last)
    }

    /// The piece at a distance along the line; at a joint, the one before it.
    pub fn piece_at(&self, along: f64) -> &Piece {
        &self.pieces[self.leg(along)]
    }

    /// The rails' height there.
    pub fn height_at(&self, along: f64) -> f64 {
        let leg = self.leg(along);
        let (from, to) = (self.along[leg], self.along[leg + 1]);
        let part = ((along - from) / (to - from)).clamp(0.0, 1.0);
        self.heights[leg] + (self.heights[leg + 1] - self.heights[leg]) * part
    }

    /// Whether the rails lie on the ground there, on either side of a joint: a branch or a
    /// station needs that.
    pub fn is_on_ground(&self, along: f64) -> bool {
        const NEAR: f64 = 1e-3;
        [along - NEAR, along + NEAR]
            .iter()
            .all(|at| self.piece_at(*at).carrier == Carrier::Ground)
    }

    /// The whole pieces, each with its middle.
    pub fn whole_pieces(&self) -> impl Iterator<Item = (&Piece, WorldPoint)> {
        let starts = (0..self.pieces.len()).filter(|index| self.pieces[*index].begins);
        starts.map(|index| {
            // Of one cut in two the cut is the middle.
            let cut = self.pieces.get(index + 1).is_some_and(|next| !next.begins);
            let (a, b) = (self.points[index], self.points[index + 1]);
            let middle = if cut {
                b
            } else {
                [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
            };
            (&self.pieces[index], middle)
        })
    }

    /// The stretches that are not in a tunnel.
    pub fn surface(&self) -> impl Iterator<Item = [WorldPoint; 2]> + '_ {
        let legs = self.points.windows(2).zip(&self.pieces);
        let over = |piece: &Piece| piece.carrier != Carrier::Built(BridgeKind::Tunnel);
        legs.filter(move |(_, piece)| over(piece))
            .map(|(leg, _)| [leg[0], leg[1]])
    }

    /// The stretches off the ground, as [`crate::bridge::raised`] gives them for a path:
    /// tunnels, bridges and the ramps to them. Their heights are the track's, which on the
    /// ground is the ground's own.
    pub fn raised(&self) -> Vec<Raised> {
        let mut found: Vec<Raised> = Vec::new();
        let mut last = Carrier::Ground;
        for (leg, piece) in self.pieces.iter().enumerate() {
            let point = |index: usize| RailPoint {
                along: self.along[index],
                at: self.points[index],
                height: self.heights[index] - RAILS_AT,
            };
            if piece.carrier == Carrier::Ground {
                last = piece.carrier;
                continue;
            }
            match found.last_mut().filter(|_| last == piece.carrier) {
                Some(run) => run.points.push(point(leg + 1)),
                None => found.push(Raised {
                    bridge: match piece.carrier {
                        Carrier::Built(kind) => Some(kind),
                        _ => None,
                    },
                    points: vec![point(leg), point(leg + 1)],
                }),
            }
            last = piece.carrier;
        }
        found
    }

    fn canonical(&self, out: &mut String) {
        let onto = self
            .onto
            .map(|line| line.map_or("free".to_string(), |line| line.to_string()));
        writeln!(out, "line {} {}", self.points.len(), onto.join(" ")).unwrap();
        for (index, [x, z]) in self.points.iter().enumerate() {
            let height = self.heights[index].to_bits();
            write!(
                out,
                "{:016x} {:016x} {height:016x}",
                x.to_bits(),
                z.to_bits()
            )
            .unwrap();
            if let Some(piece) = self.pieces.get(index) {
                write!(
                    out,
                    " {:?} {:?} {} {}",
                    piece.carrier, piece.layout, piece.electric, piece.begins
                )
                .unwrap();
            }
            out.push('\n');
        }
    }
}

/// What a building beside standing track is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    /// Trains stop at it: 0 a small one, 1 a medium one, 2 a large one.
    Station(usize),
    /// Water and sand.
    Tower,
    /// Oil.
    Shed,
}

/// A station, a tower or a shed.
#[derive(Debug, Clone, PartialEq)]
pub struct Building {
    pub name: String,
    pub service: Service,
    /// Its place among the map's buildings, by which its footprint is known.
    pub slot: usize,
    pub at: WorldPoint,
    pub heading: f64,
    /// The line it stands at and the point of it where trains stop. `None` where the map
    /// gives it no track.
    pub on: Option<(usize, WorldPoint)>,
    /// The year it was put up.
    pub built: i32,
}

/// A train as it stands on the map.
#[derive(Debug, Clone, PartialEq)]
pub struct Train {
    /// The locomotive's catalogue name.
    pub locomotive: String,
    /// The most cars it takes.
    pub cars: usize,
    /// Its stops, by their place among the railway's buildings. Empty for one that has
    /// none.
    pub stops: Vec<usize>,
    /// The stop it is bound for, among those.
    pub next: Option<usize>,
    pub bought: i32,
    pub water: f64,
    pub sand: f64,
    pub oil: f64,
    pub at: Option<WorldPoint>,
    /// What it takes on, one for each stop.
    pub cargo: Vec<Cargo>,
    /// With how many cars it leaves at the least, one for each stop.
    pub least: Vec<usize>,
    /// Which cars that carry nothing it leaves with, one for each stop.
    pub extras: Vec<Extras>,
    /// Those it has with it now.
    pub along: Extras,
    /// What it stands at in the books.
    pub paid: f64,
    /// Its speed in miles an hour, 0 for one that does not move.
    pub speed: f64,
    /// The pieces of track it has run since its last stop.
    pub run: f64,
    /// What its cars hold.
    pub goods: Vec<Goods>,
    /// Its accounts before the game began. A view, not in the digest.
    pub books: TrainBooks,
    /// What the player told it of who goes first, and a breakdown that it is in.
    pub priority: Priority,
    pub trouble: Option<Trouble>,
    /// The name that a record gave it, and its mean speed in miles an hour since it came to a
    /// stop.
    pub famous: Option<String>,
    pub mean: f64,
}

/// What a train did before the game began: what it brought, its upkeep and its fuel, both less
/// than nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrainBooks {
    /// This year's and those before, back to the one it was bought in.
    pub years: Vec<[f64; 3]>,
    /// The sums of all years that are over.
    pub before: [f64; 3],
    /// Its mean speed in miles an hour.
    pub pace: f64,
}

impl Train {
    /// Its line in the digest of what stood as the game began: these fields in these words,
    /// as every kept game has them. What came later is not among them; a session's own trains
    /// say how it is used.
    fn canonical(&self, out: &mut String) {
        let Train {
            locomotive,
            cars,
            stops,
            next,
            bought,
            water,
            sand,
            oil,
            at,
            cargo,
            paid,
            least: _,
            extras: _,
            along: _,
            speed: _,
            run: _,
            books: _,
            goods: _,
            priority: _,
            trouble: _,
            famous: _,
            mean: _,
        } = self;
        writeln!(
            out,
            "train Train {{ locomotive: {locomotive:?}, cars: {cars}, stops: {stops:?}, \
             next: {next:?}, bought: {bought}, water: {water:?}, sand: {sand:?}, oil: {oil:?}, \
             at: {at:?}, cargo: {cargo:?}, paid: {paid:?} }}"
        )
        .unwrap();
    }
}

/// What a station remembers of a cargo as the game is taken over.
#[derive(Debug, Clone, PartialEq)]
pub struct Memory {
    /// Its place among the railway's buildings.
    pub station: usize,
    /// The cargo's catalogue name.
    pub cargo: String,
    /// Loads trains could have taken, and what they could have sold for.
    pub draw: f32,
    pub fetch: f32,
    /// The minutes since a train last asked for it.
    pub asked: i64,
    /// The station a train last took it to, by its place, and the minutes since.
    pub sent: Option<(usize, i64)>,
}

/// What a car of a train holds as the game is taken over.
#[derive(Debug, Clone, PartialEq)]
pub struct Goods {
    /// The cargo's catalogue name.
    pub cargo: String,
    pub loads: f32,
    /// What it pays, settled as it was loaded.
    pub value: f32,
    /// The part of that it still pays.
    pub kept: f32,
    /// What it was worth where it was loaded.
    pub cost: f32,
}

/// What a train takes on at a stop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cargo {
    Any,
    Goods,
    Express,
    Named(String),
    /// Each car by itself.
    Cars(Vec<CarChoice>),
}

/// A company's railway.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Railway {
    pub company: u32,
    pub name: String,
    /// Its company was wound up; what it built still stands.
    pub wound_up: bool,
    pub lines: Vec<Line>,
    pub buildings: Vec<Building>,
    pub trains: Vec<Train>,
    /// What its stations remember. No part of the digest's lines.
    pub memories: Vec<Memory>,
    /// What track, stations and trains stand at in its books.
    pub track_value: f64,
    pub station_value: f64,
    /// The industry it owns: where, and what was paid for it.
    pub works: Vec<(WorldPoint, f64)>,
    /// What was paid for each of `buildings`, as far as the map says.
    pub building_paid: Vec<f64>,
    /// The loads that came to each of them and left, and what they were paid, in the year the
    /// game begins in and the one before. A view, not in the digest.
    pub building_moved: Vec<[[f64; 4]; 2]>,
    /// The company's record of speed in miles an hour, 0 where it is not known.
    pub record: f64,
}

/// How many of each kind of piece a railway has, a double one once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Count {
    pub pieces: usize,
    pub double: usize,
    /// Between single and double.
    pub transition: usize,
    pub electric: usize,
    pub bridge: usize,
    pub tunnel: usize,
    pub overpass: usize,
}

impl Count {
    /// Adds a piece of a kind.
    pub fn take(&mut self, piece: &Piece) {
        self.pieces += 1;
        self.double += usize::from(piece.layout == Layout::Double);
        self.transition += usize::from(piece.layout == Layout::Transition);
        self.electric += usize::from(piece.electric);
        if let Carrier::Built(kind) = piece.carrier {
            match kind {
                BridgeKind::Tunnel => self.tunnel += 1,
                BridgeKind::Overpass => self.overpass += 1,
                _ => self.bridge += 1,
            }
        }
    }

    /// Miles as the original counts them: two pieces to one, a double one twice
    /// (`0x0042a250`).
    pub fn miles(&self) -> usize {
        (self.pieces + self.double) / 2
    }
}

impl Railway {
    /// Whether it has anything at all.
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
            && self.buildings.is_empty()
            && self.trains.is_empty()
            && self.works.is_empty()
    }

    pub fn count(&self) -> Count {
        let mut count = Count::default();
        for (piece, _) in self.lines.iter().flat_map(Line::whole_pieces) {
            count.take(piece);
        }
        count
    }

    /// The stations that trains stop at.
    pub fn stations(&self) -> impl Iterator<Item = &Building> {
        let mut all = self.buildings.iter();
        std::iter::from_fn(move || all.find(|one| matches!(one.service, Service::Station(_))))
    }

    /// Has its track, stations and trains stand at what the books of its company say.
    pub(crate) fn stands_at(&mut self, books: &rt3_kit::companies::Finance) {
        use rt3_kit::companies::Line as Ledger;
        let value = |line| books.line(line, 0).unwrap_or(0.0);
        self.track_value = value(Ledger::Track);
        self.station_value = value(Ledger::Stations);
        share(&mut self.trains, value(Ledger::Trains));
    }

    fn canonical(&self, out: &mut String) {
        writeln!(
            out,
            "railway {} {} {} {} {} {:016x} {:016x}",
            self.company,
            self.wound_up,
            self.lines.len(),
            self.buildings.len(),
            self.trains.len(),
            self.track_value.to_bits(),
            self.station_value.to_bits()
        )
        .unwrap();
        for line in &self.lines {
            line.canonical(out);
        }
        for one in &self.buildings {
            writeln!(out, "building {one:?}").unwrap();
        }
        for one in &self.trains {
            one.canonical(out);
        }
        for one in &self.works {
            writeln!(out, "works {one:?}").unwrap();
        }
    }
}

/// Something of a map's railway that this engine leaves out or takes otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LeftOut {
    /// Stations without track.
    StationOffTrack,
    /// Trains whose locomotive the installation does not have.
    UnknownLocomotive,
    /// Stops at a point of the track without a station, or at another company's station.
    StopWithoutStation,
    /// Trains with fewer than two stops: they are taken over and wait for some.
    TrainWithoutStops,
    /// Stops with a choice of cargo for each car: the train takes what comes.
    ChoiceByCar,
    /// Joints that lead to another company's track.
    JointWithAnother,
    /// Joints whose pieces lie apart.
    JointApart,
    /// Places where two lines that are not joined lie on each other, moved apart by a
    /// thirty-second of a unit.
    LaidOver,
    /// Industry that is not among the map's.
    UnknownIndustry,
    /// Trains with stops that no track joins, or that need a wire where there is none:
    /// they are taken over and wait for others.
    TrainWithoutWay,
}

impl LeftOut {
    /// Its name in a report.
    pub fn name(self) -> &'static str {
        match self {
            LeftOut::StationOffTrack => "stations-off-track",
            LeftOut::UnknownLocomotive => "trains-of-unknown-locomotives",
            LeftOut::StopWithoutStation => "stops-without-station",
            LeftOut::TrainWithoutStops => "trains-without-stops",
            LeftOut::ChoiceByCar => "stops-with-a-choice-by-car",
            LeftOut::JointWithAnother => "joints-with-another-company",
            LeftOut::JointApart => "joints-that-lie-apart",
            LeftOut::LaidOver => "places-laid-over-each-other",
            LeftOut::UnknownIndustry => "industries-not-found",
            LeftOut::TrainWithoutWay => "trains-without-a-way",
        }
    }
}

/// What stands on a map: a boot input.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Railways {
    /// The railway of the player's company. `None` where they start with none.
    pub own: Option<Railway>,
    /// The railways of all others.
    pub others: Vec<Railway>,
    /// What of the player's own is left out, and how much of it.
    pub left_out: BTreeMap<LeftOut, usize>,
    /// How far the furthest place of the track was moved, in world units.
    pub moved: f64,
    /// What the company's own trains stand at in its books.
    pub train_value: f64,
    /// Where an end of its own lines joins another company's track: the line, which end, and
    /// the company. Without the rule for such track they are left out.
    pub joints: Vec<(usize, u8, u32)>,
    /// The record of speed of the player's company, whether it has a railway or not; 0 where it
    /// is not known.
    pub record: f64,
}

impl Railways {
    pub fn is_empty(&self) -> bool {
        self.own.is_none() && self.others.is_empty()
    }

    /// The pieces of track on the map, whoever has them.
    pub fn pieces_of_others(&self) -> usize {
        self.others.iter().map(|one| one.count().pieces).sum()
    }

    /// Everything as text, for the digest.
    pub fn canonical(&self) -> String {
        let mut out = String::new();
        for railway in self.own.iter().chain(&self.others) {
            railway.canonical(&mut out);
        }
        out
    }
}

/// What the installation knows of the vehicles and cargoes the maps name.
pub trait Catalogue {
    /// The catalogue name of the locomotive with a vehicle id, and its price.
    fn locomotive(&self, id: &str) -> Option<(String, f64)>;
    /// The name of a cargo by its number, from 1.
    fn cargo(&self, number: i32) -> Option<String>;
}

impl Railways {
    /// Has all trains go by normal priority, and none broken down, as the games do that were
    /// begun before these were read.
    pub fn forget_what_holds_trains(&mut self) {
        let all = self.own.iter_mut().chain(&mut self.others);
        for train in all.flat_map(|railway| &mut railway.trains) {
            (train.priority, train.trouble) = (Priority::default(), None);
        }
    }

    /// Leaves it open whether stops where each car is chosen by itself stay so. Without that
    /// they take any cargo, and are counted among what is left out.
    pub fn choose_by_car(&mut self, keeps: bool) {
        if keeps {
            self.left_out.remove(&LeftOut::ChoiceByCar);
            return;
        }
        let all = self.own.iter_mut().chain(&mut self.others);
        let stops = all.flat_map(|railway| &mut railway.trains);
        for cargo in stops.flat_map(|train| &mut train.cargo) {
            if matches!(cargo, Cargo::Cars(_)) {
                *cargo = Cargo::Any;
            }
        }
    }
}

/// Reads what stands on a map. `values` are what the player's company has of track,
/// stations and trains in its books. `None` where the map's railways do not read.
pub fn read(bytes: &[u8], catalogue: &dyn Catalogue) -> Option<Railways> {
    let map = kit::read(bytes)?;
    let mut standing = Railways::default();
    // The books of the player's company, for the values.
    let books = rt3_kit::money::read(bytes).and_then(|start| start.company);
    for company in &map.companies {
        let own = map.player == Some(company.id);
        if own {
            standing.record = company.record;
        }
        let mut laid = Laid::default();
        let mut railway = railway(&map, company, catalogue, &mut laid);
        if railway.is_empty() {
            continue;
        }
        if own {
            use rt3_kit::companies::Line as Ledger;
            let books = books.as_ref().map(|(books, _)| books);
            let value = |line| books.and_then(|books| books.line(line, 0)).unwrap_or(0.0);
            railway.track_value = value(Ledger::Track);
            railway.station_value = value(Ledger::Stations);
            standing.train_value = value(Ledger::Trains);
            share(&mut railway.trains, standing.train_value);
            standing.joints = joints(&map, company.id, &railway.lines);
            standing.left_out = laid.left_out;
            standing.own = Some(railway);
        } else {
            standing.others.push(railway);
        }
        standing.moved = standing.moved.max(laid.moved);
    }
    Some(standing)
}

/// The ends of a company's lines that are linked to a piece of another's.
fn joints(map: &kit::Standing, company: u32, lines: &[Line]) -> Vec<(usize, u8, u32)> {
    let pieces: BTreeMap<u32, &kit::Piece> = map.pieces.iter().map(|one| (one.slot, one)).collect();
    let owner = |piece: &kit::Piece| u32::from(piece.state.owner);
    let mut found = BTreeSet::new();
    for piece in map.pieces.iter().filter(|piece| owner(piece) == company) {
        let links = piece.state.neighbors.iter().chain([&piece.state.branch]);
        let theirs = links.flatten().filter_map(|slot| pieces.get(slot));
        for other in theirs.filter(|other| owner(other) != company) {
            // The end of the piece that is next to the other.
            let away = |at: &WorldPoint| {
                let gaps = other.ends.map(|end| distance(*at, end));
                gaps[0].min(gaps[1])
            };
            let [a, b] = piece.ends;
            let at = if away(&a) <= away(&b) { a } else { b };
            let ends = lines.iter().enumerate().flat_map(|(line, one)| {
                let points = one.points();
                let ends = [points[0], points[points.len() - 1]];
                [(line, 0u8, ends[0]), (line, 1u8, ends[1])]
            });
            let near = ends.min_by(|a, b| distance(a.2, at).total_cmp(&distance(b.2, at)));
            if let Some((line, end, _)) = near.filter(|near| distance(near.2, at) <= MOST_GAP) {
                found.insert((line, end, owner(other)));
            }
        }
    }
    found.into_iter().collect()
}

/// Shares what the trains stand at in the books among them by their price.
fn share(trains: &mut [Train], value: f64) {
    let all: f64 = trains.iter().map(|train| train.paid).sum();
    let count = trains.len() as f64;
    for train in trains {
        train.paid = if all > 0.0 {
            value * train.paid / all
        } else {
            value / count
        };
    }
}

/// How the pieces came out.
#[derive(Default)]
struct Laid {
    left_out: BTreeMap<LeftOut, usize>,
    moved: f64,
}

impl Laid {
    fn note(&mut self, what: LeftOut) {
        *self.left_out.entry(what).or_insert(0) += 1;
    }
}

fn railway(
    map: &kit::Standing,
    company: &kit::Owner,
    catalogue: &dyn Catalogue,
    laid: &mut Laid,
) -> Railway {
    let own = |owner: u32| owner == company.id;
    let pieces: Vec<&kit::Piece> = map
        .pieces
        .iter()
        .filter(|piece| own(piece.state.owner.into()))
        .collect();
    let stations: Vec<&kit::Station> = map.stations.iter().filter(|one| own(one.owner)).collect();
    let stops: Vec<u32> = stations.iter().filter_map(|one| one.piece).collect();
    let (lines, places) = lines(&pieces, &stops, laid);
    let buildings: Vec<Building> = stations
        .iter()
        .map(|one| {
            let on = one.piece.and_then(|piece| places.get(&piece).copied());
            if on.is_none() {
                laid.note(LeftOut::StationOffTrack);
            }
            Building {
                name: one.name.clone(),
                service: service(&one.kind),
                slot: one.building as usize,
                at: one.at,
                heading: one.rotation,
                on,
                built: one.built,
            }
        })
        .collect();
    let place = |slot: u32| stations.iter().position(|one| one.slot == slot);
    let memories = stations.iter().enumerate().flat_map(|(station, one)| {
        one.memories.iter().filter_map(move |held| {
            Some(Memory {
                station,
                cargo: catalogue.cargo(held.cargo)?,
                draw: held.draw,
                fetch: held.fetch,
                asked: held.asked,
                sent: held.sent.and_then(|(to, since)| Some((place(to)?, since))),
            })
        })
    });
    let memories = memories.collect();
    let mut trains = Vec::new();
    for train in map.trains.iter().filter(|one| own(one.owner)) {
        let id = train.vehicles.first().map_or("", String::as_str);
        let Some((locomotive, price)) = catalogue.locomotive(id) else {
            laid.note(LeftOut::UnknownLocomotive);
            continue;
        };
        trains.push(taken_over(
            train,
            (locomotive, price),
            &stations,
            catalogue,
            laid,
        ));
    }
    Railway {
        company: company.id,
        name: company.name.clone(),
        wound_up: !company.active,
        lines,
        buildings,
        trains,
        memories,
        track_value: 0.0,
        station_value: 0.0,
        works: (map.works.iter().filter(|one| own(one.owner)))
            .map(|one| (one.at, one.paid))
            .collect(),
        building_paid: stations.iter().map(|one| one.paid).collect(),
        building_moved: stations.iter().map(|one| one.moved).collect(),
        record: company.record,
    }
}

fn taken_over(
    train: &kit::Train,
    (locomotive, price): (String, f64),
    stations: &[&kit::Station],
    catalogue: &dyn Catalogue,
    laid: &mut Laid,
) -> Train {
    let mut stops = Vec::new();
    let mut cargo = Vec::new();
    let (mut least, mut extras) = (Vec::new(), Vec::new());
    let mut next = None;
    for (index, stop) in train.stops.iter().enumerate() {
        let found = stop
            .station
            .and_then(|slot| stations.iter().position(|one| one.slot == slot));
        let Some(found) = found else {
            laid.note(LeftOut::StopWithoutStation);
            continue;
        };
        if train.next == Some(index) {
            next = Some(stops.len());
        }
        stops.push(found);
        least.push(usize::from(stop.least_cars));
        let [caboose, dining] = stop.extras;
        extras.push(Extras { caboose, dining });
        cargo.push(match stop.cargo {
            kit::Choice::Any => Cargo::Any,
            kit::Choice::Freight => Cargo::Goods,
            kit::Choice::Express => Cargo::Express,
            kit::Choice::One(number) => catalogue.cargo(number).map_or(Cargo::Any, Cargo::Named),
            kit::Choice::ByCar(..) => {
                laid.note(LeftOut::ChoiceByCar);
                let car = |car: kit::Choice| match car {
                    kit::Choice::Any | kit::Choice::ByCar(..) => CarChoice::Any,
                    kit::Choice::Freight => CarChoice::Goods,
                    kit::Choice::Express => CarChoice::Express,
                    kit::Choice::One(number) => {
                        (catalogue.cargo(number)).map_or(CarChoice::Any, CarChoice::One)
                    }
                };
                Cargo::Cars(stop.cargo.cars().into_iter().map(car).collect())
            }
        });
    }
    if stops.len() < 2 {
        (stops, cargo, next) = (Vec::new(), Vec::new(), None);
        least.clear();
        extras.clear();
    }
    /// The original's trains have eight cars at most.
    const MOST_CARS: usize = 8;
    /// Declared: what one without stops takes, as the train a player is offered.
    const USUAL_CARS: usize = 4;
    let most = train.stops.iter().map(|stop| usize::from(stop.most_cars));
    let units = crate::track::TERRAIN_CELL_UNITS;
    let goods = train.goods.iter().filter_map(|car| {
        Some(Goods {
            cargo: catalogue.cargo(car.cargo)?,
            loads: car.loads,
            value: car.value,
            kept: car.kept,
            cost: car.cost,
        })
    });
    // The kinds are of four times each: *CaboA* to *CaboD*.
    let has = |kind: &str| train.vehicles.iter().any(|one| one.starts_with(kind));
    Train {
        locomotive,
        cars: most.max().unwrap_or(USUAL_CARS).min(MOST_CARS),
        stops,
        next,
        bought: train.bought,
        water: train.water.clamp(0.0, 1.0),
        sand: train.sand.clamp(0.0, 1.0),
        oil: train.oil.clamp(0.0, 1.0),
        at: train.at.map(|at| at.map(|part| part * units)),
        cargo,
        least,
        extras,
        along: Extras {
            caboose: has("Cabo"),
            dining: has("Diner"),
        },
        paid: price,
        speed: train.speed.max(0.0),
        run: train.run,
        books: TrainBooks {
            years: train.years.to_vec(),
            before: train.before,
            pace: train.pace,
        },
        goods: goods.collect(),
        priority: match train.priority {
            0 => Priority::Stopped,
            1 => Priority::Low,
            3 => Priority::High,
            _ => Priority::Normal,
        },
        trouble: train.breakdown.map(|one| Trouble {
            crash: one.crash,
            runs_out: one.runs_out,
            stands: one.stands,
        }),
        famous: train.famous.clone(),
        mean: train.mean.max(0.0),
    }
}

/// What a building beside track is, by the name of its type.
pub(crate) fn service(kind: &str) -> Service {
    match kind {
        "ServiceTower" => Service::Tower,
        "Maintenance" => Service::Shed,
        _ if kind.ends_with("Lrg") => Service::Station(2),
        _ if kind.ends_with("Med") => Service::Station(1),
        _ => Service::Station(0),
    }
}

fn piece_of(state: &rail::TrackState) -> Piece {
    let carrier = match state.structure {
        TrackStructure::Ground => Carrier::Ground,
        TrackStructure::Ramp | TrackStructure::RampFoot => Carrier::Ramp,
        TrackStructure::Overpass => Carrier::Built(BridgeKind::Overpass),
        TrackStructure::Tunnel { .. } => Carrier::Built(BridgeKind::Tunnel),
        TrackStructure::Bridge(kind) => Carrier::Built(match kind {
            rail::BridgeKind::Steel => BridgeKind::Steel,
            rail::BridgeKind::Stone => BridgeKind::Stone,
            rail::BridgeKind::Suspension => BridgeKind::Suspension,
            rail::BridgeKind::Wood => BridgeKind::Wood,
        }),
    };
    let layout = match state.layout {
        TrackLayout::Single => Layout::Single,
        TrackLayout::Transition => Layout::Transition,
        TrackLayout::Double => Layout::Double,
    };
    Piece::of(carrier, layout, state.electric)
}

/// The end of a piece: its place among the pieces, and 0 or 1.
type End = (usize, usize);

/// Makes lines of pieces that are linked edge to edge. Where three meet, the two that run
/// on straightest are one line and the third branches off it. A piece in `stops` gets a
/// point at its middle; the lines and the places of those points come back.
fn lines(
    pieces: &[&kit::Piece],
    stops: &[u32],
    laid: &mut Laid,
) -> (Vec<Line>, BTreeMap<u32, (usize, WorldPoint)>) {
    let index: BTreeMap<u32, usize> = pieces
        .iter()
        .enumerate()
        .map(|(index, piece)| (piece.slot, index))
        .collect();
    let node = nodes(pieces, &index, laid);
    let mut members: BTreeMap<usize, Vec<End>> = BTreeMap::new();
    for (piece, ends) in node.iter().enumerate() {
        for (end, node) in ends.iter().enumerate() {
            members.entry(*node).or_default().push((piece, end));
        }
    }
    let mut place: BTreeMap<usize, WorldPoint> = BTreeMap::new();
    let mut taken: BTreeMap<[i64; 2], Vec<WorldPoint>> = BTreeMap::new();
    for (node, ends) in &members {
        let (piece, end) = ends[0];
        let first = pieces[piece].ends[end];
        let mut at = first;
        // Lines that lie on each other and are not joined: another place for each.
        let square = |at: WorldPoint| at.map(|part| part.floor() as i64);
        loop {
            let [x, z] = square(at);
            let beside = (x - 1..=x + 1).flat_map(|x| (z - 1..=z + 1).map(move |z| [x, z]));
            let near = |other: &WorldPoint| distance(*other, at) < SAME;
            if !beside
                .into_iter()
                .any(|key| taken.get(&key).is_some_and(|all| all.iter().any(near)))
            {
                break;
            }
            at[0] += APART;
        }
        if at != first {
            laid.note(LeftOut::LaidOver);
        }
        taken.entry(square(at)).or_default().push(at);
        for (piece, end) in ends {
            laid.moved = laid.moved.max(distance(at, pieces[*piece].ends[*end]));
        }
        place.insert(*node, at);
    }

    // The end each end runs on to, and the ends that branch off.
    let mut onward: BTreeMap<End, End> = BTreeMap::new();
    for ends in members.values().filter(|ends| ends.len() > 1) {
        let out = |(piece, end): End| {
            let ends = &pieces[piece].ends;
            let (at, far) = (ends[end], ends[1 - end]);
            let length = distance(at, far);
            [(far[0] - at[0]) / length, (far[1] - at[1]) / length]
        };
        let mut best: Option<(f64, End, End)> = None;
        for (second, b) in ends.iter().enumerate() {
            for a in &ends[..second] {
                let (one, other) = (out(*a), out(*b));
                let bent = one[0] * other[0] + one[1] * other[1];
                if a.0 != b.0 && best.is_none_or(|(least, ..)| bent < least) {
                    best = Some((bent, *a, *b));
                }
            }
        }
        if let Some((_, a, b)) = best {
            onward.insert(a, b);
            onward.insert(b, a);
        }
    }

    // Each line from an end that nothing runs on from; what is left are rings.
    let mut walked = vec![false; pieces.len()];
    let mut walks: Vec<(Vec<End>, bool)> = Vec::new();
    let starts = (0..pieces.len()).flat_map(|piece| [(piece, 0), (piece, 1)]);
    let open = starts.clone().filter(|end| !onward.contains_key(end));
    for start in open.chain(starts) {
        if walked[start.0] {
            continue;
        }
        let ring = onward.contains_key(&start);
        let mut walk = Vec::new();
        let mut next = Some(start);
        while let Some(end) = next.filter(|end| !walked[end.0]) {
            walked[end.0] = true;
            walk.push(end);
            next = onward.get(&(end.0, 1 - end.1)).copied();
        }
        walks.push((walk, ring));
    }
    // Which line runs through each place.
    let mut through: BTreeMap<usize, usize> = BTreeMap::new();
    for (line, (walk, ring)) in walks.iter().enumerate() {
        let inner = walk.iter().skip(1).map(|(piece, end)| node[*piece][*end]);
        through.extend(inner.map(|node| (node, line)));
        if *ring {
            through.insert(node[walk[0].0][walk[0].1], line);
        }
    }

    let mut places = BTreeMap::new();
    let mut found = Vec::with_capacity(walks.len());
    for (line, (walk, ring)) in walks.iter().enumerate() {
        let (first, first_end) = walk[0];
        let start = node[first][first_end];
        let mut points = vec![place[&start]];
        let mut heights = vec![pieces[first].heights[first_end]];
        let mut kinds = Vec::new();
        let (mut paid, mut passed) = (Vec::new(), Vec::new());
        let mut at_end = start;
        for &(piece, end) in walk {
            let one = pieces[piece];
            let kind = piece_of(&one.state);
            at_end = node[piece][1 - end];
            let (from, to) = (points[points.len() - 1], place[&at_end]);
            let height = one.heights[1 - end];
            if stops.contains(&one.slot) {
                let middle = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0];
                places.insert(one.slot, (line, middle));
                points.push(middle);
                heights.push((one.heights[0] + one.heights[1]) / 2.0);
                kinds.push(kind);
                kinds.push(Piece {
                    begins: false,
                    ..kind
                });
                paid.extend([f64::from(one.state.paid), 0.0]);
                passed.extend([one.passed; 2]);
            } else {
                kinds.push(kind);
                paid.push(f64::from(one.state.paid));
                passed.push(one.passed);
            }
            points.push(to);
            heights.push(height);
        }
        let onto = if *ring {
            [None, Some(line)]
        } else {
            [start, at_end].map(|node| through.get(&node).copied())
        };
        let line = Line::new(points, heights, kinds, onto).expect("pieces have a length");
        found.push(Line {
            passed,
            ..line.with_paid(paid)
        });
    }
    (found, places)
}

/// A number for the place at each end of each piece: linked ends share one.
fn nodes(pieces: &[&kit::Piece], index: &BTreeMap<u32, usize>, laid: &mut Laid) -> Vec<[usize; 2]> {
    fn root(parent: &mut [usize], mut node: usize) -> usize {
        while parent[node] != node {
            parent[node] = parent[parent[node]];
            node = parent[node];
        }
        node
    }
    let mut parent: Vec<usize> = (0..2 * pieces.len()).collect();
    for (piece, one) in pieces.iter().enumerate() {
        let links = one.state.neighbors.iter().chain([&one.state.branch]);
        for slot in links.flatten() {
            let Some(&other) = index.get(slot) else {
                laid.note(LeftOut::JointWithAnother);
                continue;
            };
            let pairs = [(0, 0), (0, 1), (1, 0), (1, 1)];
            let gap = |(a, b): &(usize, usize)| distance(one.ends[*a], pieces[other].ends[*b]);
            let near = pairs.iter().min_by(|a, b| gap(a).total_cmp(&gap(b)));
            let Some(&(a, b)) = near.filter(|pair| gap(pair) <= MOST_GAP) else {
                laid.note(LeftOut::JointApart);
                continue;
            };
            let (a, b) = (
                root(&mut parent, 2 * piece + a),
                root(&mut parent, 2 * other + b),
            );
            parent[a.max(b)] = a.min(b);
        }
    }
    (0..pieces.len())
        .map(|piece| [0, 1].map(|end| root(&mut parent, 2 * piece + end)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A piece from `a` to `b` with its links.
    fn piece(slot: u32, a: WorldPoint, b: WorldPoint, links: [Option<u32>; 3]) -> kit::Piece {
        kit::Piece {
            passed: 0.0,
            slot,
            ends: [a, b],
            heights: [10.0, 12.0],
            state: rail::TrackState {
                structure: TrackStructure::Ground,
                layout: TrackLayout::Single,
                electric: false,
                rail_height: [10.0, 12.0],
                neighbors: [links[0], links[1]],
                branch: links[2],
                owner: 1,
                paid: 0,
            },
        }
    }

    fn laid(pieces: &[kit::Piece], stops: &[u32]) -> (Vec<Line>, Laid) {
        let all: Vec<&kit::Piece> = pieces.iter().collect();
        let mut laid = Laid::default();
        let (lines, _) = lines(&all, stops, &mut laid);
        (lines, laid)
    }

    #[test]
    fn linked_pieces_are_one_line_whichever_way_they_lie() {
        let pieces = [
            piece(4, [0.0, 0.0], [30.0, 0.0], [Some(7), None, None]),
            // Laid the other way round.
            piece(7, [60.0, 0.0], [30.0, 0.0], [Some(4), Some(9), None]),
            piece(9, [60.0, 0.0], [90.0, 5.0], [None, Some(7), None]),
        ];
        let (lines, found) = laid(&pieces, &[7]);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        // The piece a station stands at has a point at its middle.
        let points = [
            [0.0, 0.0],
            [30.0, 0.0],
            [45.0, 0.0],
            [60.0, 0.0],
            [90.0, 5.0],
        ];
        assert_eq!(line.points(), points);
        assert_eq!(line.heights, [10.0, 12.0, 11.0, 10.0, 12.0]);
        assert_eq!(line.onto, [None, None]);
        let whole: Vec<WorldPoint> = line.whole_pieces().map(|(_, middle)| middle).collect();
        assert_eq!(whole, [[15.0, 0.0], [45.0, 0.0], [75.0, 2.5]]);
        assert!(found.left_out.is_empty() && found.moved == 0.0);
    }

    #[test]
    fn the_straightest_two_of_three_run_on_and_the_third_branches() {
        let pieces = [
            piece(1, [0.0, 0.0], [30.0, 0.0], [None, Some(2), None]),
            piece(2, [30.0, 0.0], [60.0, 12.0], [Some(1), None, Some(3)]),
            piece(3, [30.0, 0.0], [60.0, 1.0], [Some(1), None, Some(2)]),
        ];
        let (lines, _) = laid(&pieces, &[]);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].points(), [[0.0, 0.0], [30.0, 0.0], [60.0, 1.0]]);
        assert_eq!(lines[1].onto, [Some(0), None]);
        let network = crate::track::Network::standing(lines, &[]);
        assert_eq!(network.all_free_ends().len(), 3);
        assert_eq!(network.chains(&[]).len(), 1, "it hangs together");
    }

    #[test]
    fn a_ring_closes_on_itself() {
        let corners = [[0.0, 0.0], [30.0, 0.0], [30.0, 30.0], [0.0, 30.0]];
        let ring: Vec<kit::Piece> = (0..4_usize)
            .map(|index| {
                let slot = index as u32 + 1;
                let (before, after) = ((slot + 2) % 4 + 1, slot % 4 + 1);
                let (a, b) = (corners[index], corners[(index + 1) % 4]);
                piece(slot, a, b, [Some(before), Some(after), None])
            })
            .collect();
        let (lines, _) = laid(&ring, &[]);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].points()[0], lines[0].points()[4]);
        assert_eq!(lines[0].onto, [None, Some(0)]);
        let network = crate::track::Network::standing(lines, &[]);
        assert!(network.all_free_ends().is_empty());
        let chain = &network.chains(&[])[0];
        // Two ways round, and the shorter is taken.
        assert_eq!(chain.points.len(), 4);
        assert_eq!(chain.way(0, 3).unwrap().len(), 2);
    }

    #[test]
    fn what_does_not_fit_is_counted() {
        let pieces = [
            // Its neighbour lies four units off, and it is linked to a piece of nobody's.
            piece(1, [0.0, 0.0], [30.0, 0.0], [Some(99), Some(2), None]),
            piece(2, [34.0, 0.0], [60.0, 0.0], [Some(1), None, None]),
            // Over the first, and not joined to it.
            piece(3, [30.0, 0.0], [30.0, 40.0], [None, None, None]),
        ];
        let (lines, found) = laid(&pieces, &[]);
        assert_eq!(lines.len(), 3, "each is a line of its own");
        let counted = [
            (LeftOut::JointWithAnother, 1),
            (LeftOut::JointApart, 2),
            (LeftOut::LaidOver, 1),
        ];
        assert_eq!(found.left_out, BTreeMap::from(counted));
        assert_eq!(found.moved, APART);
        assert_ne!(lines[0].points()[1], lines[2].points()[0]);
    }

    #[test]
    fn a_line_says_what_lies_where() {
        let bridge = Piece::of(Carrier::Built(BridgeKind::Steel), Layout::Double, true);
        let ramp = Piece::of(Carrier::Ramp, Layout::Double, true);
        let line = Line::new(
            (0..=5).map(|x| [f64::from(x) * 30.0, 0.0]).collect(),
            vec![4.5, 4.5, 44.5, 44.5, 44.5, 4.5],
            vec![Piece::plain(), ramp, bridge, bridge, ramp],
            [None, None],
        )
        .expect("a line");
        assert!(line.is_on_ground(15.0) && !line.is_on_ground(30.0));
        assert_eq!(line.height_at(45.0), 24.5);
        let raised = line.raised();
        let kinds: Vec<Option<BridgeKind>> = raised.iter().map(|one| one.bridge).collect();
        assert_eq!(kinds, [None, Some(BridgeKind::Steel), None]);
        assert_eq!((raised[1].from(), raised[1].to()), (60.0, 120.0));
        assert_eq!(raised[1].points[0].height, 40.0, "as over the ground");
        let railway = Railway {
            lines: vec![line],
            ..Railway::default()
        };
        let count = railway.count();
        assert_eq!((count.pieces, count.double, count.bridge), (5, 4, 2));
        assert_eq!((count.electric, count.miles()), (4, 4));
        // Neither a gap nor a place that is no number.
        let two = vec![[0.0, 0.0], [0.0, 0.0]];
        assert!(Line::new(two, vec![0.0; 2], vec![Piece::plain()], [None; 2]).is_none());
    }
}
