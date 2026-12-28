//! The overviews beside those of the cargoes (#653, `docs/evidence/overviews-v1.md`): how
//! steep the track is, what runs over it, who has what, and what earns, in the original's
//! colours over the world. They are worked out as they open, as a month begins and as
//! something is built, and change nothing.

use client_core::session_scene::rivals_train;
use engine::session::{Overlook, Overlooked};
use engine::track::nearest_on_segment;
use raster2d::Frame;
use raster3d::Rgb;

use super::cargomap::colour;

use super::*;
use crate::overlay;
use crate::skin::{Board, Face};

/// What has no share in an overview.
const DARK: Rgb = [0x7f; 3];
/// So near to its place a building stands, in world units.
const STANDS: f64 = 46.0;
/// The grade that is all red, in percent.
const STEEP: f64 = 6.0;
/// Figures are written where a piece of track is so many pixels long.
const FIGURE_FROM: f64 = 9.0;

/// The colour of a figure over track of so much of the scale, brighter than the track's own:
/// by the original's pictures.
fn figure_colour(share: f64) -> Rgb {
    const COLOURS: [[f64; 3]; 7] = [
        [235.0, 60.0, 130.0],
        [240.0, 140.0, 80.0],
        [235.0, 175.0, 20.0],
        [235.0, 210.0, 10.0],
        [180.0, 235.0, 15.0],
        [130.0, 235.0, 75.0],
        [40.0, 235.0, 110.0],
    ];
    let at = share.clamp(0.0, 1.0) * (COLOURS.len() - 1) as f64;
    let first = (at.floor() as usize).min(COLOURS.len() - 2);
    let part = at - first as f64;
    std::array::from_fn(|side| {
        let [from, to] = [first, first + 1].map(|nth| COLOURS[nth][side]);
        (from + (to - from) * part).round() as u8
    })
}

/// How near the pointer has to be to something, in pixels.
const NEAR: f64 = 12.0;

/// An overview as it was worked out, and when: the month, the orders, and what others changed.
pub(super) struct Open {
    what: Overlook,
    when: (u32, usize, usize),
    seen: Overlooked,
    /// The how many-th it is, from 1.
    turn: u64,
    /// The track of it by where it is.
    shares: Shares,
}

/// The stretches of an overview's track by the squares that they come through, each with its
/// place among all: of two at the same place the later one counts.
#[derive(Debug, Default)]
struct Shares(HashMap<[i64; 2], Vec<Told>>);

/// A stretch's place among all, its ends and its share.
type Told = (usize, [WorldPoint; 2], f64);

/// The side of a square, in world units; no stretch is looked for farther off.
const SQUARE: f64 = 64.0;
/// Stretches so near to each other are at the same place.
const SAME: f64 = 1.0;

impl Shares {
    fn square(at: WorldPoint) -> [i64; 2] {
        at.map(|part| (part / SQUARE).floor() as i64)
    }

    fn of(track: &[([WorldPoint; 2], f64)]) -> Shares {
        let mut all = Shares::default();
        for (nth, (ends, share)) in track.iter().enumerate() {
            let [from, to] = *ends;
            let steps = (distance(from, to) / (SQUARE / 2.0)).ceil().max(1.0);
            for step in 0..=steps as usize {
                let part = step as f64 / steps;
                let at = [0, 1].map(|axis| from[axis] + (to[axis] - from[axis]) * part);
                let there = all.0.entry(Self::square(at)).or_default();
                if there.last().is_none_or(|last| last.0 != nth) {
                    there.push((nth, *ends, *share));
                }
            }
        }
        all
    }

    /// The share of the stretch at a place.
    fn at(&self, at: WorldPoint) -> Option<f64> {
        let [x, z] = Self::square(at);
        let about = (-1..=1).flat_map(|east| (-1..=1).map(move |north| [x + east, z + north]));
        let there = about.filter_map(|square| self.0.get(&square)).flatten();
        let mut best: Option<(f64, usize, f64)> = None;
        for (nth, [from, to], share) in there {
            let away = distance(nearest_on_segment(at, *from, *to), at);
            let better = best.is_none_or(|(least, known, _)| {
                away < least - SAME || (away < least + SAME && *nth > known)
            });
            if away <= SQUARE && better {
                best = Some((away, *nth, *share));
            }
        }
        best.map(|(_, _, share)| share)
    }
}

/// A share in a word.
fn word(share: f64, words: [&'static str; 3]) -> &'static str {
    match share {
        share if share < 1.0 / 3.0 => words[0],
        share if share < 2.0 / 3.0 => words[1],
        _ => words[2],
    }
}

impl SessionHost {
    /// Tells the host which overview is open.
    pub fn read_overlook(&mut self, open: Option<Overlook>) {
        let Some(what) = open else {
            self.overlook = None;
            return;
        };
        let session = &self.session;
        let when = (
            session.month(),
            session.orders().len(),
            session.changes_by_others(),
        );
        let there = self.overlook.as_ref();
        if there.is_some_and(|open| open.what == what && open.when == when) {
            return;
        }
        let seen = session.overlook(what);
        self.overlooked += 1;
        self.overlook = Some(Open {
            what,
            when,
            shares: Shares::of(&seen.track),
            seen,
            turn: self.overlooked,
        });
    }

    /// Who may have something: the player's company, and the others.
    pub(super) fn holders(&self) -> Vec<(Option<u32>, String)> {
        let own = std::iter::once((None, "Your company".to_string()));
        let others = self.session.others().iter();
        own.chain(others.map(|one| (Some(one.company), one.name.clone())))
            .collect()
    }

    /// Which overview is open where the card draws it; 0 for none.
    pub(super) fn overlook_turn(&self) -> u64 {
        let open = self.overlook.as_ref().filter(|_| self.in_perspective());
        open.map_or(0, |open| open.turn)
    }

    /// How the card tints the track of the overview that is open: what has no share there is
    /// dark.
    pub(super) fn track_overlooked(&self) -> Option<on_card::Tinted<'_>> {
        let open = self.overlook.as_ref().filter(|_| self.in_perspective())?;
        Some(Box::new(|part| {
            let [from, to] = part.ends;
            let share = open
                .shares
                .at([(from[0] + to[0]) / 2.0, (from[2] + to[2]) / 2.0]);
            Some(share.map_or(DARK, |share| colour(share as f32)))
        }))
    }

    /// The colour of what stands at a place, in the overview that is open.
    pub(super) fn colour_of_place(&self, at: WorldPoint) -> Option<Rgb> {
        let places = &self.overlook.as_ref()?.seen.places;
        let near = places
            .iter()
            .map(|(one, share)| (distance(*one, at), share));
        let near = near.filter(|(away, _)| *away <= STANDS);
        let nearest = near.min_by(|a, b| a.0.total_cmp(&b.0));
        nearest.map(|(_, share)| colour(*share as f32))
    }

    /// The same of a train, by the number that it is drawn with.
    pub(super) fn colour_of_train(&self, id: usize) -> Option<Rgb> {
        let trains = &self.overlook.as_ref()?.seen.trains;
        let of = rivals_train(id).map_or((None, id), |(company, id)| (Some(company), id));
        let share = trains.iter().find(|(one, _)| *one == of)?.1;
        Some(colour(share as f32))
    }

    /// Writes how steep each piece of track is over it, in percent, as far as it can be read.
    fn write_grades(&self, frame: &mut Frame, figures: &[([f64; 3], f64)]) {
        let Ok(camera) = self.camera() else {
            return;
        };
        let detail = f64::from(self.core.view().px_per_cell()) * self.lens;
        let skin = self.skin.as_deref().filter(|skin| skin.installed());
        let plain;
        let skin = match skin {
            Some(skin) => skin,
            None => {
                plain = Skin::plain();
                &plain
            }
        };
        let board = Board::of(frame.width, frame.width * 3 / 4);
        let [wide, high] = [frame.width, frame.height].map(f64::from);
        let line = skin.line(&board, Face::Body);
        for ([x, height, z], percent) in figures {
            let [fx, fz] = scene::fixed_point([*x, *z]);
            let up = (height * scene::HEIGHT_FIXED_PER_UNIT as f64).round() as i64;
            let Some(near) = camera.nearness([fx, up, fz]) else {
                continue;
            };
            // So wide is a piece there.
            if detail * near * engine::bridge::PIECE / (scene::CELL_UNITS as f64) < FIGURE_FROM {
                continue;
            }
            let (x, y) = camera.pixel([fx, up, fz]);
            if !(0.0..wide).contains(&x) || !(0.0..high).contains(&y) {
                continue;
            }
            let words = format!("{:.0}", percent.round());
            let ink = figure_colour(1.0 - percent / STEEP);
            let left = x.round() as i64 - skin.width(&board, Face::Body, &words) / 2;
            let top = y.round() as i64 - line;
            for (by, ink) in [(1, [0, 0, 0]), (0, ink)] {
                let at = (left + by, top + by);
                skin.write(frame, &board, Face::Body, &words, at, ink, i64::MAX);
            }
        }
    }

    /// Draws it over the world: track in bands, buildings and trains as marks. The card has
    /// drawn it all but the figures.
    pub(super) fn draw_overlook(&self, frame: &mut Frame) {
        let Some(Open { seen, .. }) = &self.overlook else {
            return;
        };
        if self.in_perspective() {
            return self.write_grades(frame, &seen.figures);
        }
        let paint = |share: f64| colour(share as f32);
        for (ends, share) in &seen.track {
            if let [Some(from), Some(to)] = ends.map(|at| self.screen(at)) {
                overlay::band(frame, from, to, paint(*share));
            }
        }
        for (at, share) in &seen.places {
            if let Some(at) = self.screen(*at) {
                overlay::sign(frame, at, paint(*share));
            }
        }
        for (ends, share) in self.trains_overlooked(seen) {
            if let [Some(from), Some(to)] = ends.map(|at| self.screen(at)) {
                overlay::band(frame, from, to, paint(share));
                overlay::sign(frame, from, paint(share));
            }
        }
    }

    /// Where each train of it is.
    fn trains_overlooked(&self, seen: &Overlooked) -> Vec<([WorldPoint; 2], f64)> {
        if seen.trains.is_empty() {
            return Vec::new();
        }
        let ends = self.train_ends().into_iter();
        let ends = ends.filter_map(|(id, ends)| {
            let of = rivals_train(id).map_or((None, id), |(company, id)| (Some(company), id));
            let share = seen.trains.iter().find(|(one, _)| *one == of)?.1;
            Some((ends, share))
        });
        ends.collect()
    }

    /// What it says of what the pointer is on, else how it is read.
    pub(super) fn overlooked_here(&self) -> Option<(String, String)> {
        let Open { what, seen, .. } = self.overlook.as_ref()?;
        let near = |shares: &mut dyn Iterator<Item = (f64, f64)>| {
            let reach = NEAR * self.core.view().world_per_px();
            let near = shares.filter(|(away, _)| *away <= reach);
            near.min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, share)| share)
        };
        let track = |at: WorldPoint| {
            // What ran over a stretch stands behind the bare track.
            let all = seen.track.iter().rev();
            near(&mut all.map(|(ends, share)| {
                (
                    distance(nearest_on_segment(at, ends[0], ends[1]), at),
                    *share,
                )
            }))
        };
        let place = |at: WorldPoint| {
            near(
                &mut seen
                    .places
                    .iter()
                    .map(|(one, share)| (distance(*one, at), *share)),
            )
        };
        let train = |at: WorldPoint| {
            let all = self.trains_overlooked(seen).into_iter();
            near(&mut all.map(|(ends, share)| {
                (
                    distance(nearest_on_segment(at, ends[0], ends[1]), at),
                    share,
                )
            }))
        };
        let at = self.pointer;
        let (title, words) = match what {
            Overlook::Grade => (
                "Track grade".to_string(),
                match at.and_then(track) {
                    // As the original shows a grade: all red from 6 percent on.
                    Some(share) if share <= 0.0 => "6 % or more here: steep.".to_string(),
                    Some(share) => format!("{:.1} % here.", 6.0 * (1.0 - share)),
                    None => {
                        "Green is flat, yellow a climb, red steep: there trains crawl.".to_string()
                    }
                },
            ),
            Overlook::Traffic => (
                "Traffic".to_string(),
                match at.and_then(track) {
                    Some(1.0) => "Nothing ran here.".to_string(),
                    Some(share) => format!(
                        "{} traffic here.",
                        word(share, ["Much", "Middling", "Little"])
                    ),
                    None => {
                        "Red is the busiest, be it much or little. A second track helps where trains wait."
                            .to_string()
                    }
                },
            ),
            Overlook::Holdings(of) => {
                let holders = self.holders();
                let name = holders.iter().find(|one| one.0 == *of);
                (
                    "Holdings".to_string(),
                    format!(
                        "{}: what it has is green, and what others have is red.",
                        name.map_or("A company", |one| one.1.as_str())
                    ),
                )
            }
            Overlook::Profit => (
                "Profit".to_string(),
                match at.and_then(|at| train(at).or_else(|| place(at))) {
                    Some(share) => word(
                        share,
                        [
                            "It loses money.",
                            "It about comes out even.",
                            "It earns well.",
                        ],
                    )
                    .to_string(),
                    None => {
                        "Buildings and trains: green earn well, yellow come out even, red lose \
                             money."
                            .to_string()
                    }
                },
            ),
        };
        Some((title, words))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_has_the_share_of_the_stretch_that_was_told_last() {
        let line = |z: f64, share: f64| ([[0.0, z], [1_000.0, z]], share);
        let shares = Shares::of(&[line(0.0, 1.0), line(40.0, 0.5), line(0.0, 0.2)]);
        assert_eq!(shares.at([500.0, 3.0]), Some(0.2), "what ran there");
        assert_eq!(shares.at([500.0, 38.0]), Some(0.5), "the nearer one");
        assert_eq!(shares.at([500.0, 300.0]), None);
        assert_eq!(Shares::default().at([0.0, 0.0]), None);
    }

    #[test]
    fn figures_go_from_green_over_yellow_to_red() {
        assert_eq!(figure_colour(1.0), [40, 235, 110]);
        assert_eq!(figure_colour(0.5), [235, 210, 10]);
        assert_eq!(figure_colour(-1.0), [235, 60, 130]);
        assert_eq!(figure_colour(9.0), figure_colour(1.0));
    }
}
