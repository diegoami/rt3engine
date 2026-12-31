//! What track is laid as (#427, `docs/evidence/building-structures-v1.md`): single or
//! double, on which kind of bridge, and whether it goes through a hill or over another
//! line. A path that says nothing of it is single, on wood, over the hill and across the
//! other line on the level, as every path was before.
//!
//! The rules and their numbers are the original's as read
//! (`docs/evidence/track-laying-rules-v1.md`). A path here is a line and not pieces laid
//! one after another, so where a tunnel begins is looked for piece by piece along it.

use crate::bridge::{self, point_at, vertex_distances, BridgeKind, RailPoint, Raised, PIECE};
use crate::pieces::Factors;
use crate::prices::Funds;
use crate::territory::NoRights;
use crate::track::{Footprint, SnapTarget, TrackWorld, WorldPoint};

/// The first year of the steel bridge (`0x0050d2d0`).
pub const STEEL_YEAR: u32 = 1865;

/// The first year of electric track (`0x0050dc46`), and of the first electric locomotive.
pub const WIRE_YEAR: u32 = 1904;

/// A kind of bridge the player chooses. The suspension bridge is none of them: it is
/// what open water takes that is too wide for these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BridgeChoice {
    #[default]
    Wood,
    Stone,
    Steel,
}

impl BridgeChoice {
    pub const ALL: [BridgeChoice; 3] =
        [BridgeChoice::Wood, BridgeChoice::Stone, BridgeChoice::Steel];

    pub fn kind(self) -> BridgeKind {
        match self {
            BridgeChoice::Wood => BridgeKind::Wood,
            BridgeChoice::Stone => BridgeKind::Stone,
            BridgeChoice::Steel => BridgeKind::Steel,
        }
    }

    /// The first year it is built in; `None` where that is any.
    pub fn since(self) -> Option<u32> {
        (self == BridgeChoice::Steel).then_some(STEEL_YEAR)
    }

    /// Its name in an order.
    pub fn name(self) -> &'static str {
        match self {
            BridgeChoice::Wood => "wood",
            BridgeChoice::Stone => "stone",
            BridgeChoice::Steel => "steel",
        }
    }
}

/// How soon track goes through a hill: at which climb over a piece (`0x005f3404`). And how
/// soon it goes over a dry valley: at which fall (`0x005f33f4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Tunnels {
    #[default]
    Never,
    Rare,
    Average,
    Common,
}

impl Tunnels {
    pub const ALL: [Tunnels; 4] = [
        Tunnels::Never,
        Tunnels::Rare,
        Tunnels::Average,
        Tunnels::Common,
    ];

    /// The climb a unit it takes: the tangents of 0.7, 0.35 and 0.2.
    fn climb(self) -> Option<f64> {
        match self {
            Tunnels::Never => None,
            Tunnels::Rare => Some(0.842_288_380_463_079_4),
            Tunnels::Average => Some(0.365_028_494_830_431_85),
            Tunnels::Common => Some(0.202_710_035_508_672_5),
        }
    }

    /// The fall a unit that a bridge over a dry valley takes: the tangents of 1, 0.7 and 0.4.
    fn fall(self) -> Option<f64> {
        match self {
            Tunnels::Never => None,
            Tunnels::Rare => Some(1.557_407_724_654_902_3),
            Tunnels::Average => Some(0.842_288_380_463_079_4),
            Tunnels::Common => Some(0.422_793_218_738_161_8),
        }
    }

    /// Its name in an order.
    pub fn name(self) -> &'static str {
        match self {
            Tunnels::Never => "never",
            Tunnels::Rare => "rare",
            Tunnels::Average => "average",
            Tunnels::Common => "common",
        }
    }
}

/// How a path is laid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Laying {
    pub double: bool,
    pub bridge: BridgeChoice,
    pub tunnels: Tunnels,
    /// How soon it goes over a dry valley on the chosen kind of bridge.
    pub valleys: Tunnels,
    pub overpasses: bool,
    /// Whether a wire hangs over all of it, for electric locomotives.
    pub electric: bool,
    /// Whether the rivers that lie above sea level are water to it, by the map's own table,
    /// as all of the original's track has it. Here a rival's has, since `rivals` 9 (#538).
    pub rivers: bool,
}

impl Laying {
    /// Whether what a bridge of a kind carries, or the ground, takes both tracks: no
    /// wooden bridge does (`0x0048f4c0`).
    pub(crate) fn doubles(&self, carrier: Option<BridgeKind>) -> bool {
        self.double && carrier != Some(BridgeKind::Wood)
    }

    /// What of it a path makes use of in a world, so that an order says no more than what
    /// is built.
    pub fn used(self, points: &[WorldPoint], world: &dyn TrackWorld) -> Laying {
        let own = As::new(world, self);
        let carried = bridge::raised(points, &own);
        let has = |kind: BridgeKind| carried.iter().any(|one| one.bridge == Some(kind));
        let over_a_valley = !own.valleys(points).is_empty();
        Laying {
            double: self.double,
            bridge: if has(self.bridge.kind()) {
                self.bridge
            } else {
                BridgeChoice::Wood
            },
            tunnels: if has(BridgeKind::Tunnel) {
                self.tunnels
            } else {
                Tunnels::Never
            },
            valleys: if over_a_valley {
                self.valleys
            } else {
                Tunnels::Never
            },
            overpasses: self.overpasses && has(BridgeKind::Overpass),
            electric: self.electric,
            rivers: self.rivers,
        }
    }

    /// Its text in the digest.
    pub(crate) fn canonical(&self) -> String {
        let double = if self.double { "double" } else { "single" };
        let over = if self.overpasses { "over" } else { "level" };
        let rivers = if self.rivers { " rivers" } else { "" };
        let wire = if self.electric { " wire" } else { "" };
        let valleys = match self.valleys {
            Tunnels::Never => String::new(),
            often => format!(" valleys {}", often.name()),
        };
        format!(
            "{double} {} {} {over}{rivers}{wire}{valleys}",
            self.bridge.name(),
            self.tunnels.name()
        )
    }
}

/// A tunnel, an overpass or a bridge over a dry valley of a path: where along it, how high its rails lie at either
/// end, as the ground does elsewhere, and where its ramps, if it has any, meet the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deck {
    pub kind: BridgeKind,
    pub from: f64,
    pub to: f64,
    pub heights: [f64; 2],
    pub feet: Option<[f64; 2]>,
}

impl Deck {
    /// The whole of it, with its ramps.
    pub(crate) fn whole(&self) -> [f64; 2] {
        self.feet.unwrap_or([self.from, self.to])
    }

    /// The same on a path that begins `by` further on.
    pub(crate) fn moved(&self, by: f64) -> Deck {
        Deck {
            from: self.from - by,
            to: self.to - by,
            feet: self.feet.map(|feet| feet.map(|foot| foot - by)),
            ..*self
        }
    }
}

/// A place where a path crosses track that is there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossing {
    pub along: f64,
    /// How high the track below lies, as the ground does elsewhere.
    pub below: f64,
    /// The cosine of the angle between the two, without its sign.
    pub cosine: f64,
}

/// A world in which track is laid in another way.
pub(crate) struct As<'a> {
    world: &'a dyn TrackWorld,
    laying: Laying,
    /// The tunnels and overpasses of a path that is built. `None` for one that is not:
    /// the world is asked for them.
    decks: Option<&'a [Deck]>,
}

impl<'a> As<'a> {
    pub fn new(world: &'a dyn TrackWorld, laying: Laying) -> As<'a> {
        As {
            world,
            laying,
            decks: None,
        }
    }

    pub fn built(world: &'a dyn TrackWorld, laying: Laying, decks: &'a [Deck]) -> As<'a> {
        As {
            world,
            laying,
            decks: Some(decks),
        }
    }
}

impl TrackWorld for As<'_> {
    fn angles(&self) -> crate::exact::Angles {
        self.world.angles()
    }
    fn targets(&self) -> Vec<SnapTarget> {
        self.world.targets()
    }
    fn inside_map(&self, at: WorldPoint) -> bool {
        self.world.inside_map(at)
    }
    fn is_water(&self, at: WorldPoint) -> bool {
        self.world.is_water(at) || self.laying.rivers && self.world.is_river(at)
    }
    fn is_river(&self, at: WorldPoint) -> bool {
        self.world.is_river(at)
    }
    fn water_table(&self) -> Option<&crate::track::Rivers> {
        self.world.water_table()
    }
    fn height(&self, at: WorldPoint) -> f64 {
        self.world.height(at)
    }
    fn footprints(&self) -> Vec<Footprint> {
        self.world.footprints()
    }
    fn saved_legs(&self) -> Vec<[SnapTarget; 2]> {
        self.world.saved_legs()
    }
    fn bridge_year(&self) -> Option<u32> {
        self.world.bridge_year()
    }
    fn is_open_water(&self, at: WorldPoint) -> bool {
        self.world.is_open_water(at)
    }
    fn funds(&self) -> Option<Funds> {
        self.world.funds()
    }
    fn piece_factors(&self) -> Option<Factors> {
        self.world.piece_factors()
    }
    fn trees(&self, at: WorldPoint) -> u8 {
        self.world.trees(at)
    }
    fn no_rights(&self, at: WorldPoint) -> Option<NoRights> {
        self.world.no_rights(at)
    }
    fn has_borders(&self) -> bool {
        self.world.has_borders()
    }
    fn others(&self) -> &[crate::standing::Railway] {
        self.world.others()
    }
    fn shares_track(&self) -> bool {
        self.world.shares_track()
    }
    fn laying(&self) -> Laying {
        self.laying
    }
    fn crossings(&self, points: &[WorldPoint]) -> Vec<Crossing> {
        self.world.crossings(points)
    }
    fn decks(&self, points: &[WorldPoint]) -> Vec<Deck> {
        match self.decks {
            Some(decks) => decks.to_vec(),
            None => decks(points, self),
        }
    }
    fn valleys(&self, points: &[WorldPoint]) -> Vec<Deck> {
        match self.decks {
            Some(decks) => {
                let over =
                    |deck: &&Deck| !matches!(deck.kind, BridgeKind::Tunnel | BridgeKind::Overpass);
                decks.iter().filter(over).copied().collect()
            }
            None => valleys(points, self),
        }
    }
    fn track_left(&self) -> Option<usize> {
        self.world.track_left()
    }
    fn build_bars(&self) -> rt3_kit::trade::BuildBars {
        self.world.build_bars()
    }
    fn steepest(&self) -> Option<f64> {
        self.world.steepest()
    }
    fn building_at(&self, at: WorldPoint) -> Option<(usize, &str)> {
        self.world.building_at(at)
    }
    fn has_obstacles(&self) -> bool {
        self.world.has_obstacles()
    }
}

/// The least a hill rises over the entrance of a tunnel, in world units.
const HILL: f64 = 175.0;
/// A place is nearly level that rises less than this a unit: the tangent of 0.1.
const NEARLY_LEVEL: f64 = 0.100_334_672_085_450_55;
/// The steepest slope of a tunnel: the tangent of 0.5.
const STEEPEST_TUNNEL: f64 = 0.546_302_489_843_790_5;
/// Its fewest pieces, and those looked over before its end is looked for.
const LEAST_TUNNEL: f64 = 5.0 * PIECE;
const AHEAD: f64 = 4.0 * PIECE;
/// So much plain track lies before a tunnel and after it (`0x004a1440`).
const PLAIN: f64 = 3.0 * PIECE;

/// An overpass lies so far over the track below (`0x005cfe38`).
const OVER: f64 = 31.0;
/// How long its deck is (declared: the original's are of two or three pieces).
const OVERPASS: f64 = 3.0 * PIECE;
/// Two lines that run closer than 0.6 to each other cross on the level: its cosine.
const TOO_NEARLY_ALONG: f64 = 0.825_335_614_909_678_3;
/// What its ramps fall a piece, the gentlest first, and how many pieces make the next one
/// be tried (`0x00492610`).
const RAMPS: [f64; 4] = [5.0, 6.25, 7.5, 8.75];
const LONG_RAMP: f64 = 20.0 * PIECE;
/// How far apart the ground under a ramp is looked at.
const RAMP_STEP: f64 = 15.0;

/// The ground under a path.
struct Ground<'a> {
    points: &'a [WorldPoint],
    ends: Vec<f64>,
    world: &'a dyn TrackWorld,
}

impl Ground<'_> {
    fn length(&self) -> f64 {
        self.ends[self.ends.len() - 1]
    }

    fn at(&self, along: f64) -> f64 {
        let height = (self.world).height(point_at(self.points, &self.ends, along));
        if height.is_nan() {
            0.0
        } else {
            height
        }
    }

    fn is_wet(&self, along: f64) -> bool {
        let at = point_at(self.points, &self.ends, along);
        self.world.is_water(at)
    }

    fn is_open(&self, along: f64) -> bool {
        let at = point_at(self.points, &self.ends, along);
        self.world.is_open_water(at)
    }
}

/// Whether two stretches of a path share any of it.
fn meet(a: [f64; 2], b: [f64; 2]) -> bool {
    a[0] < b[1] && b[0] < a[1]
}

/// A bridge over a dry valley is at least so long (`0x005d0028`), lies so far over the highest
/// ground on its way, and over so much open water it is a suspension bridge.
const LEAST_VALLEY: usize = 4;
const OVER_THE_WAY: f64 = 10.0;

/// The bridges over dry valleys of a path that is laid as the world says (`0x004a3810`,
/// `0x004a2640`): where the ground falls more steeply over a piece than the setting takes, up
/// to the first dry point ahead that lies as high as where it falls. There may be water in the
/// valley. Without such a point there is none, and the ground is what it was.
pub(crate) fn valleys(points: &[WorldPoint], world: &dyn TrackWorld) -> Vec<Deck> {
    let laying = world.laying();
    let (Some(fall), Some(year)) = (laying.valleys.fall(), world.bridge_year()) else {
        return Vec::new();
    };
    if points.len() < 2 {
        return Vec::new();
    }
    let ground = Ground {
        points,
        ends: vertex_distances(points),
        world,
    };
    let last = ground.length() - PLAIN;
    if !last.is_finite() || last <= PLAIN {
        return Vec::new();
    }
    // The bridges that water alone would take, each with its ramps. One that lies in a valley
    // is part of the bridge over that; next to any other there is none.
    let dry = Laying {
        valleys: Tunnels::Never,
        ..laying
    };
    let mut wet: Vec<([f64; 2], Vec<f64>)> = Vec::new();
    for one in bridge::over_water(points, &As::new(world, dry)) {
        let decks = one.bridge.map(|_| (one.from() + one.to()) / 2.0);
        match wet.last_mut() {
            Some((span, all)) if one.from() <= span[1] => {
                span[1] = one.to();
                all.extend(decks);
            }
            _ => wet.push(([one.from(), one.to()], decks.into_iter().collect())),
        }
    }
    let fits = |deck: &Deck| {
        wet.iter().all(|(span, decks)| {
            let within = |at: &f64| (deck.from..=deck.to).contains(at);
            !meet(*span, deck.whole()) || decks.iter().all(within)
        })
    };
    let mut found: Vec<Deck> = Vec::new();
    let mut at = PLAIN;
    while at + PIECE <= last {
        // As steeply as the rails would lie, which ask for the highest ground across them.
        let asked = |along: f64| crate::pieces::asked_along(points, &ground.ends, along, world);
        let falls = asked(at) - asked(at + PIECE) > fall * PIECE;
        let deck = (falls && !ground.is_wet(at))
            .then(|| valley(&ground, at, last, year))
            .flatten();
        let after = found.last().map_or(0.0, |deck| deck.whole()[1]);
        match deck.filter(|deck| fits(deck) && deck.whole()[0] >= after) {
            Some(deck) => {
                at = deck.whole()[1].max(deck.to + PLAIN);
                found.push(deck);
            }
            None => at += PIECE,
        }
    }
    found
}

/// The bridge over the valley that begins with the piece at a place of a path. Heights are
/// taken in the middle of each piece, as the original takes them.
fn valley(ground: &Ground, from: f64, last: f64, year: u32) -> Option<Deck> {
    let place = |pieces: f64| from + pieces * PIECE;
    let low = ground.at(place(0.5));
    let (mut highest, mut open) = (f64::MIN, false);
    // The first dry middle that lies as high as that of the piece it begins with.
    let mut far = 1;
    loop {
        let at = place(far as f64 + 0.5);
        if at > last {
            return None;
        }
        let (height, wet) = (ground.at(at), ground.is_wet(at));
        highest = highest.max(height);
        open |= wet && ground.is_open(at);
        if !wet && height >= low {
            break;
        }
        far += 1;
    }
    if far < LEAST_VALLEY || open && year < bridge::SUSPENSION_YEAR {
        return None;
    }
    let height = highest + OVER_THE_WAY;
    // It ends with an odd piece, before the first that comes out so near to the deck
    // (`0x004a1f35`); a suspension bridge with an even one. Declared: level ground beyond ends
    // it too, where the original asks for higher.
    let hangs = open && far as f64 * PIECE > bridge::WIDEST_WOOD;
    let mut pieces = LEAST_VALLEY;
    while pieces % 2 == usize::from(hangs) || ground.at(place(pieces as f64 + 1.0)) < highest {
        pieces += 1;
        if place(pieces as f64 + 1.0) > last {
            return None;
        }
    }
    let to = place(pieces as f64);
    let feet = [
        foot(ground, from, -1.0, height)?,
        foot(ground, to, 1.0, height)?,
    ];
    // Its ramps stand on the ground.
    let ramps = [[feet[0], from], [to, feet[1]]];
    let dry = |[from, to]: [f64; 2]| {
        let steps = ((to - from) / RAMP_STEP).ceil().max(1.0) as usize;
        (0..=steps).all(|step| !ground.is_wet(from + (to - from) * step as f64 / steps as f64))
    };
    let kind = match hangs {
        true => BridgeKind::Suspension,
        false => ground.world.laying().bridge.kind(),
    };
    ramps.into_iter().all(dry).then_some(Deck {
        kind,
        from,
        to,
        heights: [height; 2],
        feet: Some(feet),
    })
}

/// Where a ramp down from a deck of some height reaches the ground, going one way.
fn foot(ground: &Ground, start: f64, way: f64, height: f64) -> Option<f64> {
    RAMPS.iter().enumerate().find_map(|(index, fall)| {
        let mut out = 0.0;
        loop {
            out += RAMP_STEP;
            let at = start + way * out;
            if at <= 0.0 || at >= ground.length() {
                return None;
            }
            if ground.at(at) >= height - fall / PIECE * out {
                return Some(at);
            }
            // The last is taken however long it is.
            if out >= LONG_RAMP && index + 1 < RAMPS.len() {
                return None;
            }
        }
    })
}

/// The tunnels and overpasses of a path that is laid as the world says, and its bridges over
/// dry valleys. None in a world
/// without bridges.
pub(crate) fn decks(points: &[WorldPoint], world: &dyn TrackWorld) -> Vec<Deck> {
    let laying = world.laying();
    let wanted =
        laying.tunnels != Tunnels::Never || laying.valleys != Tunnels::Never || laying.overpasses;
    if !wanted || world.bridge_year().is_none() || points.len() < 2 {
        return Vec::new();
    }
    let ground = Ground {
        points,
        ends: vertex_distances(points),
        world,
    };
    if !ground.length().is_finite() || ground.length() <= 0.0 {
        return Vec::new();
    }
    let mut taken: Vec<[f64; 2]> = bridge::over_water(points, world)
        .iter()
        .map(|one| [one.from(), one.to()])
        .collect();
    let mut found = world.valleys(points);
    taken.extend(found.iter().map(Deck::whole));
    if let Some(climb) = laying.tunnels.climb() {
        found.extend(tunnels(&ground, climb, &taken));
    }
    if laying.overpasses {
        taken.extend(found.iter().map(Deck::whole));
        found.extend(overpasses(&ground, &world.crossings(points), &taken));
    }
    found.sort_by(|a, b| a.from.total_cmp(&b.from));
    found
}

/// The tunnels of a path (`0x004a3810`, `0x004a0d20`): where it would climb more than
/// `climb` a unit.
fn tunnels(ground: &Ground, climb: f64, taken: &[[f64; 2]]) -> Vec<Deck> {
    let mut found = Vec::new();
    let last = ground.length() - PLAIN;
    let mut at = PLAIN;
    while at + PIECE <= last {
        let rises = ground.at(at + PIECE) - ground.at(at) > climb * PIECE;
        let deck = rises.then(|| tunnel(ground, at, last, climb)).flatten();
        let free = |deck: &Deck| {
            let with_room = [deck.from - PLAIN, deck.to + PLAIN];
            !taken.iter().any(|other| meet(*other, with_room))
        };
        match deck.filter(free) {
            Some(deck) => {
                at = deck.to + PLAIN;
                found.push(deck);
            }
            None => at += PIECE,
        }
    }
    found
}

/// The tunnel that begins at a place of a path and comes out before `last`.
fn tunnel(ground: &Ground, from: f64, last: f64, climb: f64) -> Option<Deck> {
    let low = ground.at(from);
    let mut at = from + AHEAD;
    if at > last || ground.at(at) < low {
        return None;
    }
    let mut hill: f64 = 0.0;
    // The first place beyond the hill that lies no higher and is nearly level, or the end.
    let mut out = loop {
        at += PIECE;
        if at > last {
            break last;
        }
        // It does not pass under water.
        if ground.is_wet(at) {
            return None;
        }
        let height = ground.at(at);
        hill = hill.max(height - low);
        if height < low {
            let rise = ground.at(at + PIECE / 2.0) - ground.at(at - PIECE / 2.0);
            if rise.abs() <= NEARLY_LEVEL * PIECE {
                break at;
            }
        }
    };
    if hill < HILL {
        return None;
    }
    // Back to where the hill's face is steep enough for a portal.
    while ground.at(out - PIECE / 2.0) - ground.at(out + PIECE / 2.0) < climb * PIECE {
        out -= PIECE;
        if out - from < LEAST_TUNNEL {
            return None;
        }
    }
    let heights = [low, ground.at(out)];
    let slope = (heights[1] - low) / (out - from);
    // The hill is over all of it (declared: the original does not look again).
    let count = ((out - from) / PIECE).ceil();
    let covered = (1..count as usize).all(|step| {
        let part = (out - from) * step as f64 / count;
        ground.at(from + part) >= low + slope * part
    });
    let fits = out - from >= LEAST_TUNNEL && slope.abs() < STEEPEST_TUNNEL && covered;
    fits.then_some(Deck {
        kind: BridgeKind::Tunnel,
        from,
        to: out,
        heights,
        feet: None,
    })
}

/// The overpasses of a path (`0x00495720`, `0x00495b80`): one over each line it crosses,
/// where the two do not run too nearly along each other and both ramps reach the ground.
/// Anywhere else the two cross on the level.
fn overpasses(ground: &Ground, crossings: &[Crossing], taken: &[[f64; 2]]) -> Vec<Deck> {
    let mut wanted: Vec<([f64; 2], f64)> = Vec::new();
    let mut crossings: Vec<Crossing> = crossings.to_vec();
    crossings.sort_by(|a, b| a.along.total_cmp(&b.along));
    for one in &crossings {
        if one.cosine > TOO_NEARLY_ALONG {
            continue;
        }
        let deck = [one.along - OVERPASS / 2.0, one.along + OVERPASS / 2.0];
        let height = one.below + OVER;
        match wanted.last_mut() {
            // Two lines close to each other are crossed on one deck.
            Some((last, level)) if deck[0] <= last[1] => {
                (last[1], *level) = (deck[1], level.max(height));
            }
            _ => wanted.push((deck, height)),
        }
    }
    let mut found: Vec<Deck> = Vec::new();
    for ([from, to], height) in wanted {
        if from <= 0.0 || to >= ground.length() {
            continue;
        }
        let steps = ((to - from) / RAMP_STEP).ceil();
        let under = (0..=steps as usize).map(|step| from + (to - from) * step as f64 / steps);
        let height = under.map(|at| ground.at(at)).fold(height, f64::max);
        let (Some(first), Some(last)) = (
            foot(ground, from, -1.0, height),
            foot(ground, to, 1.0, height),
        ) else {
            continue;
        };
        let deck = Deck {
            kind: BridgeKind::Overpass,
            from,
            to,
            heights: [height; 2],
            feet: Some([first, last]),
        };
        let others = taken.iter().copied().chain(found.iter().map(Deck::whole));
        if !others.into_iter().any(|other| meet(other, deck.whole())) {
            found.push(deck);
        }
    }
    found
}

/// The stretches of a path that some tunnels and overpasses take off the ground.
pub(crate) fn raised(points: &[WorldPoint], decks: &[Deck], world: &dyn TrackWorld) -> Vec<Raised> {
    let ground = Ground {
        points,
        ends: vertex_distances(points),
        world,
    };
    let point = |along: f64, height: f64| RailPoint {
        along,
        at: point_at(points, &ground.ends, along),
        height,
    };
    let mut found = Vec::new();
    for deck in decks {
        let ramp = |foot: f64, top: f64, height: f64| {
            let (from, to) = (foot.min(top), foot.max(top));
            let low = ground.at(foot);
            let points = bridge::places(&ground.ends, from, to, RAMP_STEP);
            let points = points.into_iter().map(|along| {
                let part = (along - foot) / (top - foot);
                point(along, (low + (height - low) * part).max(ground.at(along)))
            });
            Raised {
                bridge: None,
                points: points.collect(),
            }
        };
        if let Some([first, _]) = deck.feet {
            found.push(ramp(first, deck.from, deck.heights[0]));
        }
        let along = bridge::places(&ground.ends, deck.from, deck.to, f64::INFINITY);
        let level = |along: f64| {
            let part = (along - deck.from) / (deck.to - deck.from);
            deck.heights[0] + (deck.heights[1] - deck.heights[0]) * part
        };
        found.push(Raised {
            bridge: Some(deck.kind),
            points: along
                .into_iter()
                .map(|along| point(along, level(along)))
                .collect(),
        });
        if let Some([_, last]) = deck.feet {
            found.push(ramp(last, deck.to, deck.heights[1]));
        }
    }
    found
}
