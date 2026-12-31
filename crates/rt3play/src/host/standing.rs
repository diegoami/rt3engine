//! The railway the player takes over, and those of others, in the window (#420,
//! `docs/evidence/standing-railways-v1.md`): what the start says of them, and what is
//! said of track the pointer is on.

use std::collections::BTreeMap;

use engine::bridge::BridgeKind;
use engine::session::Session;
use engine::standing::{Carrier, Count, Layout, LeftOut, Piece, Railway, Service};
use engine::track::{distance, nearest_on_segment, path_length};

use super::{money, SessionHost};
use crate::news::{Card, Kind};

/// How near the pointer has to be to track to be on it: so many pixels, and at least so
/// many world units.
const NEAR: (f64, f64) = (6.0, 10.0);
/// How near the pointer has to be to the middle of a station.
const AT_STATION: f64 = 50.0;

/// So many of a thing: `1 train`, `2 trains`.
pub(super) fn of(count: usize, one: &str) -> String {
    match count {
        1 => format!("1 {one}"),
        _ => format!("{count} {one}s"),
    }
}

/// Words in a row: `a, b and c`.
pub(super) fn row(words: Vec<String>) -> String {
    match words.split_last() {
        None => String::new(),
        Some((one, [])) => one.clone(),
        Some((last, more)) => format!("{} and {last}", more.join(", ")),
    }
}

/// Miles of what lies on bridges, in tunnels and under a wire: two pieces to a mile.
fn miles(pieces: usize) -> String {
    of(pieces.div_ceil(2), "mile")
}

/// The track of a railway in words: how much there is and what it lies on.
fn track(count: &Count) -> String {
    let parts = [
        (count.double, "of it double"),
        (count.electric, "under a wire"),
        (count.bridge, "on bridges"),
        (count.tunnel, "in tunnels"),
    ];
    let whole = |part: usize| part == count.pieces;
    let parts = parts.into_iter().filter(|(part, _)| *part > 0);
    let parts: Vec<String> = parts
        .map(|(part, words)| match whole(part) {
            true => format!("all {}", words.trim_start_matches("of it ")),
            false => format!("{} {words}", miles(part)),
        })
        .collect();
    let all = format!("{} of track", miles(count.pieces));
    match parts.is_empty() {
        true => all,
        false => format!("{all}, {}", row(parts)),
    }
}

/// What is left out of the player's railway, or taken otherwise, in words.
pub(crate) fn left_out(left: &BTreeMap<LeftOut, usize>) -> Vec<String> {
    let said = |(what, count): (&LeftOut, &usize)| {
        let count = *count;
        Some(match what {
            LeftOut::StationOffTrack => format!("{} without track", of(count, "station")),
            LeftOut::UnknownLocomotive => {
                format!("{} this game does not know", of(count, "locomotive"))
            }
            LeftOut::StopWithoutStation => {
                format!("{} away from its stations", of(count, "stop"))
            }
            LeftOut::ChoiceByCar => {
                format!("the choice of cargo for each car at {}", of(count, "stop"))
            }
            LeftOut::JointWithAnother => {
                format!("{} with the track of another company", of(count, "joint"))
            }
            LeftOut::JointApart => format!("{} that do not meet", of(count, "joint")),
            LeftOut::UnknownIndustry => format!("{} not found", of(count, "industrial building")),
            // Taken over, and said apart: they wait for stops.
            LeftOut::TrainWithoutStops | LeftOut::TrainWithoutWay => return None,
            // Nothing a player could see.
            LeftOut::LaidOver => return None,
        })
    };
    left.iter().filter_map(said).collect()
}

/// What the player is told as a game with standing railways begins. `None` for any
/// other.
pub(crate) fn takeover(session: &Session) -> Option<Card> {
    let railways = session.railways()?;
    let mut words = Vec::new();
    let mut title = None;
    let mut note = None;
    if let Some(own) = &railways.own {
        title = Some(format!("You take over {}", own.name));
        let stations = own.stations().count();
        let kept = own.buildings.len() - stations;
        let mut has = vec![track(&own.count()), of(stations, "station")];
        if kept > 0 {
            has.push(of(kept, "service building"));
        }
        if !own.trains.is_empty() {
            has.push(of(own.trains.len(), "train"));
        }
        let owned = session.industries_owned();
        if owned > 0 {
            has.push(of(owned, "industrial building"));
        }
        words.push(format!(
            "It has {}. All of it is yours from today.",
            row(has)
        ));
        if session.prices().is_some() {
            let assets = session.assets();
            let debt = match assets.bonds > 0.0 {
                true => format!(", and owes {}", money(assets.bonds)),
                false => String::new(),
            };
            words.push(format!(
                "There is {} in cash{debt}. The railway costs {} a year to keep.",
                money(assets.cash),
                money(session.yearly_upkeep())
            ));
        }
        let left = session.not_taken_over();
        let waits = [LeftOut::TrainWithoutStops, LeftOut::TrainWithoutWay];
        let waits: usize = waits.iter().filter_map(|what| left.get(what)).sum();
        if waits > 0 {
            words.push(format!(
                "{} no stops yet: give them some with the train hammer.",
                match waits {
                    1 => "One of the trains has".to_string(),
                    _ => format!("{waits} of the trains have"),
                }
            ));
        }
        words.push(
            "Build on from it. Undo never reaches what stood here before you, and the bulldozer \
             in the track pane does."
                .to_string(),
        );
        let left = left_out(&left);
        if !left.is_empty() {
            note = Some(format!("Not taken over in this version: {}.", row(left)));
        }
    }
    if !railways.others.is_empty() {
        let has = |one: &Railway| {
            let mut has = Vec::new();
            if !one.lines.is_empty() {
                has.push(format!("{} of track", miles(one.count().pieces)));
            }
            if !one.trains.is_empty() {
                has.push(of(one.trains.len(), "train"));
            }
            let too = if railways.own.is_some() { " too" } else { "" };
            format!("{} has {} on this map{too}.", one.name, row(has))
        };
        let mut others: Vec<String> = railways.others.iter().map(has).collect();
        let run = match session.has_rivals() {
            true => {
                let more = match session.rivals_build() {
                    true => "They lay new lines as time goes on.",
                    false => "In this game they lay no track.",
                };
                &format!(
                    "Their trains run beside yours, and goods go to whoever comes first. {more} \
                     The button with the people lists every company.{}",
                    match session.deals_in_others() {
                        true => " You can buy their shares there, and your company can buy them.",
                        false => " In this version nobody can buy their shares.",
                    }
                )
            }
            false => "In this version nobody runs them, and no train of theirs moves.",
        };
        others.push(match session.shares_track() {
            true => format!(
                "{run} {} You can build no station on it.",
                crate::news::joining(session)
            ),
            false => format!(
                "{run} You can lay track across theirs, but not join it or build a station on it."
            ),
        });
        words.push(others.join(" "));
    }
    Some(Card {
        kind: match title {
            Some(_) => Kind::Newspaper,
            None => Kind::Dialog,
        },
        date: session.date()?.to_string(),
        title,
        words: words.join("\n\n"),
        note,
        ..Card::default()
    })
}

/// What a piece of track is, in words.
fn piece(piece: &Piece) -> String {
    let carrier = match piece.carrier {
        Carrier::Ground => "on the ground",
        Carrier::Ramp => "on a ramp",
        Carrier::Built(kind) => match kind {
            BridgeKind::Wood => "on a wooden bridge",
            BridgeKind::Steel => "on a steel bridge",
            BridgeKind::Stone => "on a stone bridge",
            BridgeKind::Suspension => "on a suspension bridge",
            BridgeKind::Overpass => "on an overpass",
            BridgeKind::Tunnel => "in a tunnel",
        },
    };
    let layout = match piece.layout {
        Layout::Single => "Single track",
        Layout::Transition => "Track that widens to double",
        Layout::Double => "Double track",
    };
    let wire = if piece.electric { " with a wire" } else { "" };
    format!("{layout}{wire}, {carrier}")
}

impl SessionHost {
    /// The note beside the pointer: on an industry, or on track or a station that stood
    /// as the game began.
    pub(super) fn note_at_pointer(&self) -> Vec<String> {
        let industry = self.industry_note();
        if !industry.is_empty() {
            return industry;
        }
        self.railway_note().unwrap_or_default()
    }

    fn railway_note(&self) -> Option<Vec<String>> {
        let at = self.pointer?;
        let reach = (NEAR.0 * self.core.view().world_per_px()).max(NEAR.1);
        if let Some(note) = self.rivals_train_note(at) {
            return Some(note);
        }
        for one in self.session.others() {
            let near = |other: &&engine::standing::Building| distance(other.at, at) < AT_STATION;
            if let Some(building) = one.buildings.iter().find(near) {
                return Some(vec![
                    building.name.clone(),
                    format!("Owned by {}", one.name),
                    self.whose_words(one.company),
                ]);
            }
        }
        if let Some(own) = self.session.own_standing() {
            let there = |index: &usize| distance(own.buildings[*index].at, at) < AT_STATION;
            let serves = self.session.services().into_iter().find(there);
            if let Some(building) = serves.map(|index| &own.buildings[index]) {
                let what = match building.service {
                    Service::Tower => "Your trains take on water and sand here",
                    _ => "Your trains take on oil here",
                };
                return Some(vec![building.name.clone(), what.to_string()]);
            }
        }
        if let Some(found) = self.session.others_track(at, reach) {
            let line = found.owner.lines.iter().min_by(|a, b| {
                let far = |line: &&engine::standing::Line| place_on(line.points(), at).0;
                far(a).total_cmp(&far(b))
            })?;
            let (_, along) = place_on(line.points(), at);
            return Some(vec![
                format!("The track of {}", found.owner.name),
                piece(line.piece_at(along)),
                self.whose_words(found.owner.company),
            ]);
        }
        let network = self.session.network();
        let count = network.standing_lines()?.len();
        let near = (0..count).map(|path| (place_on(&network.paths()[path], at), path));
        let ((away, along), path) = near.min_by(|a, b| a.0 .0.total_cmp(&b.0 .0))?;
        (away <= reach).then(|| {
            let line = network.standing_line(path).expect("one that stood");
            let bought = self.session.rivals().iter().any(|one| one.bought);
            vec![
                match bought {
                    true => "Your track, from before it was yours".to_string(),
                    false => "Your track, from before you took over".to_string(),
                },
                piece(line.piece_at(along)),
            ]
        })
    }
}

/// How far a place is from a line, and how far along it the nearest point is.
fn place_on(points: &[[f64; 2]], at: [f64; 2]) -> (f64, f64) {
    let legs = points.windows(2).enumerate();
    let near = legs.map(|(leg, pair)| {
        let on = nearest_on_segment(at, pair[0], pair[1]);
        (distance(on, at), leg, on)
    });
    let (away, leg, on) = near
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("a line has two points");
    (
        away,
        path_length(&points[..=leg]) + distance(points[leg], on),
    )
}
