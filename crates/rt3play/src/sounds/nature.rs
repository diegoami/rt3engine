//! What the country about the eye sounds like (`docs/evidence/sound-v1.md`, *Nature*): woods,
//! marshes, mountains, rivers and the sea, the wind high up, crickets at night, and creatures
//! that are heard now and then. By the rules at `0x0040b920` of the program.

use super::around::Once;
use super::trains::{Listener, Sounding, ALL_ROUND};

const CELL: f64 = 92.0;
/// What lies within so many cells of the eye counts, the nearer the more.
const ABOUT: i64 = 32;

/// How a block of 4 x 4 cells is painted on the map.
const MILD: u8 = 0;
const SWAMP: u8 = 1;
const JUNGLE: u8 = 2;
const MOUNTAINS: u8 = 3;

/// What a map says of its cells, row by row.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Land {
    pub rows: usize,
    pub cols: usize,
    pub sea: Vec<bool>,
    pub river: Vec<bool>,
    /// How many trees stand on each.
    pub trees: Vec<u8>,
    /// How each block of 4 x 4 cells is painted, `block_cols` to a row.
    pub blocks: Vec<u8>,
    pub block_cols: usize,
}

impl Land {
    fn at(&self, col: i64, row: i64) -> Option<usize> {
        let (col, row) = (usize::try_from(col).ok()?, usize::try_from(row).ok()?);
        (col < self.cols && row < self.rows).then_some(row * self.cols + col)
    }

    fn is_sea(&self, at: usize) -> bool {
        self.sea.get(at) == Some(&true)
    }

    fn trees_at(&self, at: usize) -> u8 {
        self.trees.get(at).copied().unwrap_or(0)
    }

    fn painted(&self, col: i64, row: i64) -> u8 {
        let block = row as usize / 4 * self.block_cols + col as usize / 4;
        self.blocks.get(block).copied().unwrap_or(MILD)
    }

    /// Whether the sea at a cell ends beside it.
    fn is_shore(&self, col: i64, row: i64) -> bool {
        let beside = [(-1, 0), (0, -1), (1, 0), (0, 1)];
        let beside = beside.map(|(x, z)| self.at(col + x, row + z));
        beside.iter().flatten().any(|at| !self.is_sea(*at))
    }
}

/// The steady sounds: their files, and how loud each is at the most.
const STEADY: [(&str, f64); 8] = [
    ("amb_green_forest", 1.0),
    ("amb_jungle", 0.8),
    ("amb_swamp", 1.0),
    ("amb_high_altitude", 0.7),
    ("amb_mountain", 1.0),
    ("amb_night_crickets", 1.0),
    ("amb_ocean", 1.0),
    ("amb_river", 1.0),
];
const FOREST: usize = 0;
const WET_WOODS: usize = 1;
const MARSH: usize = 2;
const WIND: usize = 3;
const PEAKS: usize = 4;
const CRICKETS: usize = 5;
const OCEAN: usize = 6;
const RIVER: usize = 7;
/// What is quieter is not played.
const LEAST: f64 = 0.01;
/// A sound comes and goes in so many milliseconds.
const COMES: f64 = 650.0;

/// A creature: its file, how seldom it is heard (in milliseconds), how loud, how far (in
/// cells), how high over the ground, and whether it lives on the sea, on open land and among
/// trees.
struct Creature(&'static str, f64, f64, f64, f64, [bool; 3]);

const OPEN: [bool; 3] = [false, true, false];
const WOODS: [bool; 3] = [false, false, true];
const LAND: [bool; 3] = [false, true, true];
/// The program's own table (`0x005ed088`), in its order.
const CREATURES: [Creature; 16] = [
    Creature("rnd_rooster", 999_999.0, 0.95, 10.0, 0.0, OPEN),
    Creature("rnd_bird_01", 36_000.0, 0.8, 5.0, 3.0, WOODS),
    Creature("rnd_bird_02", 36_000.0, 0.8, 5.0, 3.0, WOODS),
    Creature("rnd_bird_03", 36_000.0, 0.8, 5.0, 3.0, WOODS),
    Creature("rnd_bird_04", 36_000.0, 0.8, 5.0, 3.0, LAND),
    Creature("rnd_swamp_frog_01", 60_000.0, 1.0, 3.0, 0.0, WOODS),
    Creature("rnd_swamp_frog_02", 60_000.0, 1.0, 3.0, 0.0, WOODS),
    Creature("rnd_frog", 60_000.0, 0.9, 3.0, 0.0, WOODS),
    Creature("rnd_coyote_01", 60_000.0, 0.6, 12.0, 0.0, OPEN),
    Creature("rnd_coyote_02", 60_000.0, 0.6, 12.0, 0.0, OPEN),
    Creature("rnd_dog", 80_000.0, 0.28, 10.0, 0.0, OPEN),
    Creature("rnd_goat", 40_000.0, 0.9, 10.0, 0.0, OPEN),
    Creature(
        "rnd_seagull",
        25_000.0,
        0.6,
        12.0,
        6.0,
        [true, false, false],
    ),
    Creature("rnd_jungle", 32_000.0, 1.0, 12.0, 0.0, WOODS),
    Creature("rnd_hawk", 130_000.0, 0.19, 18.0, 30.0, [true; 3]),
    Creature("rnd_insect", 20_000.0, 0.35, 2.0, 0.0, LAND),
];
const ROOSTER: usize = 0;
/// A rooster crows from 5:50 to 6:20, when none did for so many milliseconds.
const CROWS: std::ops::RangeInclusive<f64> = 5.25 + 35.0 / 60.0..=5.25 + 65.0 / 60.0;
const CROWED: f64 = 85_000.0;
/// Creatures are not heard at the same time: none within the first of these milliseconds
/// after another, and seldom before the others.
const APART: [(f64, usize); 3] = [(2_500.0, 0), (4_000.0, 33), (5_500.0, 66)];

/// How much of the night it is at an hour, 0 to 1 (`0x00482690`).
fn night(hour: f64) -> f64 {
    let part = |from: f64, to: f64| ((hour - from) / (to - from)).clamp(0.0, 1.0);
    if hour >= 12.0 {
        return 0.3 * part(18.4167, 19.2833) + 0.7 * part(19.2833, 20.85);
    }
    1.0 - 0.4 * part(4.3333, 5.25) - 0.6 * part(5.25, 6.85)
}

/// What there is about the eye, each 0 to 1 or so, and how it sounds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct About {
    /// How much of the country each steady sound stands for.
    shares: [f64; 8],
    /// Open country.
    open: f64,
    /// How far, in cells, the sea is and its shore.
    sea: f64,
    shore: f64,
}

/// How far a cell is, in whole cells.
fn cells_away(x: i64, z: i64) -> f64 {
    ((x * x + z * z) as f64).sqrt().floor()
}

fn about(land: &Land, [x, z]: [i64; 2]) -> About {
    let mut all = About {
        sea: 9_999.0,
        shore: 9_999.0,
        ..About::default()
    };
    let mut weighed = 0.0;
    for row in (z - ABOUT..=z + ABOUT).step_by(2) {
        for col in (x - ABOUT..=x + ABOUT).step_by(2) {
            let Some(at) = land.at(col, row) else {
                continue;
            };
            let away = cells_away(col - x, row - z);
            let weight = ABOUT as f64 - away;
            if weight < 2.0 {
                continue;
            }
            weighed += weight;
            if land.is_sea(at) {
                all.shares[OCEAN] += weight;
                all.sea = all.sea.min(away);
                if land.is_shore(col, row) {
                    all.shore = all.shore.min(away);
                }
                continue;
            }
            if land.river.get(at) == Some(&true) {
                all.shares[RIVER] += weight * 2.2 * (1.0 + ((15.0 - away) / 6.0).max(0.0));
            }
            let trees = f64::from(land.trees_at(at));
            let painted = land.painted(col, row);
            match painted {
                MILD => all.shares[FOREST] += weight * trees / 4.0,
                SWAMP => all.shares[MARSH] += weight * (trees + 0.5) / 4.5,
                JUNGLE => all.shares[WET_WOODS] += weight * trees / 4.0,
                MOUNTAINS => all.shares[PEAKS] += weight,
                _ => {}
            }
            if trees < 2.0 && matches!(painted, MILD | JUNGLE) {
                all.open += weight;
            }
        }
    }
    let weighed = f64::max(weighed, 1.0);
    all.shares = all.shares.map(|share| share / weighed);
    all.open /= weighed;
    all
}

/// Which creatures there are in such a country, so high over it and at such an hour.
fn there(about: &About, over: f64, high: f64, night: f64) -> [bool; 16] {
    let share = |which: usize| about.shares[which];
    let (forest, jungle, swamp) = (share(FOREST), share(WET_WOODS), share(MARSH));
    let land = share(OCEAN) < 0.4;
    let any = |least: f64| forest > least || jungle > least || swamp > least;
    let by_day = land && night <= 0.7;
    let (songs, marsh) = (by_day && any(0.4), swamp > 0.6 || jungle > 0.75);
    let (wild, late) = (about.open > 0.6, night > 0.6);
    [
        about.open > 0.45,
        songs,
        songs,
        by_day && forest > 0.15,
        by_day && forest > 0.15,
        marsh,
        marsh,
        any(0.7),
        wild && late,
        wild && late,
        wild && !late,
        share(PEAKS) > 0.7 && night <= 0.9,
        share(OCEAN) > 0.5 && !late,
        jungle > 0.7,
        land,
        over < 100.0 && high < 2_000.0 && land && share(PEAKS) < 0.2,
    ]
}

/// How loud each steady sound is to be, 0 to 1.
fn loudness(about: &About, over: f64, night: f64) -> [f64; 8] {
    let mut all = about.shares;
    let day = 1.0 - night;
    let woods = all[FOREST] + all[WET_WOODS] + all[MARSH];
    all[CRICKETS] = (about.open * 0.5 + woods) * night;
    all[FOREST] = (all[FOREST] + about.open * 0.15) * day;
    all[WET_WOODS] *= 0.2 + 0.8 * day;
    all[MARSH] *= 0.3 + 0.7 * day;
    all[OCEAN] = if about.shore <= 7.0 {
        let near = (about.sea * 1.25).max(about.shore);
        all[OCEAN] + ((7.0 - near) / 7.0).max(0.0) * 0.5
    } else {
        all[OCEAN] * (0.75 + 0.25 * ((15.0 - about.shore) / 8.0).max(0.0))
    };
    // From high up the ground is not heard, but the wind.
    let fades = (1.0 - (over.max(0.0).sqrt() - 10.0) / 50.0).clamp(0.0, 1.0);
    all = all.map(|loud| loud * fades);
    let low = ((over - 2_000.0) / 5_000.0).clamp(0.0, 1.0);
    let high = ((over - 7_000.0) / 20_000.0).clamp(0.0, 1.0);
    all[WIND] = ((0.4 * low + 0.6 * high) * 0.9).min(0.8);
    all.map(|loud| if loud < 0.02 { 0.0 } else { loud.min(1.0) })
}

/// What was heard of the country, and what its creatures wait for.
#[derive(Debug, Clone, Default)]
pub struct Nature {
    before: Option<u64>,
    /// Where the eye was when the country was last looked at, and what was there.
    seen: Option<([i64; 2], About)>,
    now: [f64; 8],
    waited: [f64; 16],
    /// How long ago a creature was heard.
    since: f64,
}

/// Where the eye is over the country, and when.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// How high the ground under the eye is.
    pub ground: f64,
    /// The hour of the day, 0 to 24.
    pub hour: f64,
}

impl Nature {
    /// What is heard now: the steady sounds by their numbers, and a creature that begins.
    pub fn hear(
        &mut self,
        land: &Land,
        ear: &Listener,
        place: Place,
        now_ms: u64,
        chance: &mut dyn FnMut(usize) -> usize,
    ) -> (Vec<(usize, Sounding)>, Option<Once>) {
        if self.before.is_none() {
            for (waited, creature) in self.waited.iter_mut().zip(&CREATURES) {
                *waited = creature.1 * 0.5 * chance(1_000) as f64 / 1_000.0;
            }
        }
        let before = self.before.replace(now_ms).unwrap_or(now_ms);
        let passed = now_ms.saturating_sub(before) as f64;
        if land.cols == 0 || ear.eye.iter().any(|part| !part.is_finite()) {
            return (Vec::new(), None);
        }
        let eye = [ear.eye[0], ear.eye[2]].map(|part| (part / CELL).floor() as i64);
        let about = match self.seen {
            Some((at, about)) if at == eye => about,
            _ => self.seen.insert((eye, about(land, eye))).1,
        };
        let (over, night) = (ear.eye[1] - place.ground, night(place.hour));
        let wanted = loudness(&about, over, night);
        let step = passed / COMES;
        for (now, wanted) in self.now.iter_mut().zip(wanted) {
            *now += (wanted - *now).clamp(-step, step);
        }
        let steady = STEADY.iter().zip(self.now).enumerate();
        let steady = steady.filter(|(_, ((_, most), now))| most * now >= LEAST);
        let steady = steady.map(|(nth, ((file, most), now))| {
            let sounding = Sounding {
                file: (*file).into(),
                speed: 1.0,
                loud: [(most * now * ALL_ROUND) as f32; 2],
            };
            (nth, sounding)
        });
        let steady = steady.collect();
        self.since += passed;
        let there = there(&about, over, ear.eye[1], night);
        let once = self.creature(land, ear, place, there, passed.min(100.0), chance);
        (steady, once)
    }

    fn creature(
        &mut self,
        land: &Land,
        ear: &Listener,
        place: Place,
        there: [bool; 16],
        passed: f64,
        chance: &mut dyn FnMut(usize) -> usize,
    ) -> Option<Once> {
        let over = ear.eye[1] - place.ground;
        if let Some((_, share)) = APART.iter().find(|(until, _)| self.since < *until) {
            if chance(100) >= *share {
                return None;
            }
        }
        for (nth, creature) in CREATURES.iter().enumerate() {
            let Creature(file, seldom, loud, reach, up, lives) = creature;
            if !there[nth] || (over - up).abs() / CELL / reach > 10.0 {
                continue;
            }
            self.waited[nth] += passed;
            let waited = self.waited[nth];
            let comes = match nth == ROOSTER && waited > CROWED {
                true => CROWS.contains(&place.hour),
                false => waited > seldom / 2.0 && (chance(*seldom as usize) as f64) < passed,
            };
            if !comes {
                continue;
            }
            self.waited[nth] = 0.0;
            for _ in 0..20 {
                // The original has it so near the eye that the height alone tells.
                let away = (0..3).map(|_| 3 + chance(12)).sum::<usize>() as f64 / 15.0 * reach;
                let turn = chance(1_000) as f64 / 1_000.0 * std::f64::consts::TAU;
                let at = [
                    ear.eye[0] + away * turn.cos(),
                    place.ground + up * CELL,
                    ear.eye[2] + away * turn.sin(),
                ];
                let [col, row] = [at[0], at[2]].map(|part| (part / CELL).floor() as i64);
                let Some(cell) = land.at(col, row) else {
                    continue;
                };
                let home = match (land.is_sea(cell), land.trees_at(cell)) {
                    (true, _) => lives[0],
                    (_, 0) => lives[1],
                    _ => lives[2],
                };
                if !home {
                    continue;
                }
                self.since = 0.0;
                let near = reach * CELL;
                let ears = ear.hears_of(at, near, near * 16.0);
                return Some(Once {
                    sounding: Sounding {
                        file: (*file).into(),
                        speed: 1.0,
                        loud: ears.map(|ear| ear * *loud as f32),
                    },
                    after: 0.0,
                    hertz: None,
                });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: Place = Place {
        ground: 0.0,
        hour: 13.0,
    };

    fn country(painted: u8, trees: u8, sea: impl Fn(usize) -> bool) -> Land {
        let (rows, cols) = (80, 80);
        Land {
            rows,
            cols,
            sea: (0..rows * cols).map(|at| sea(at % cols)).collect(),
            river: vec![false; rows * cols],
            trees: vec![trees; rows * cols],
            blocks: vec![painted; 400],
            block_cols: 20,
        }
    }

    fn eye(col: f64, up: f64) -> Listener {
        Listener {
            eye: [col * CELL, up, 40.0 * CELL],
            right: [1.0, 0.0, 0.0],
        }
    }

    /// What sounds steadily after some seconds.
    fn heard(land: &Land, ear: &Listener, place: Place) -> Vec<(usize, f32)> {
        let mut nature = Nature::default();
        let mut never = |below: usize| below - 1;
        nature.hear(land, ear, place, 0, &mut never);
        let (steady, once) = nature.hear(land, ear, place, 2_000, &mut never);
        assert_eq!(once, None);
        steady
            .into_iter()
            .map(|(nth, one)| (nth, one.loud[0]))
            .collect()
    }

    #[test]
    fn nights_fall_and_end_as_in_the_original() {
        for (hour, is) in [(0.0, 1.0), (5.25, 0.6), (7.0, 0.0), (12.0, 0.0)] {
            assert!((night(hour) - is).abs() < 1e-9, "{hour}");
        }
        assert!((night(19.2833) - 0.3).abs() < 1e-9);
        assert!((night(21.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_wood_is_heard_by_day_and_crickets_at_night() {
        let wood = country(MILD, 4, |_| false);
        let low = eye(40.0, 80.0);
        let day = heard(&wood, &low, DAY);
        assert_eq!(day.len(), 1);
        assert!(day[0].0 == FOREST && (f64::from(day[0].1) - ALL_ROUND).abs() < 1e-6);
        let dark = Place { hour: 0.0, ..DAY };
        assert_eq!(heard(&wood, &low, dark), [(CRICKETS, day[0].1)]);
        let higher = heard(&wood, &eye(40.0, 1_600.0), DAY);
        assert!(higher[0].1 < 0.5 * day[0].1);
        let wind = heard(&wood, &eye(40.0, 9_000.0), DAY);
        assert_eq!(wind[0].0, WIND);
        assert_eq!(heard(&country(4, 0, |_| false), &low, DAY), [], "a desert");
        assert_eq!(heard(&Land::default(), &low, DAY), []);
    }

    #[test]
    fn the_sea_is_loudest_at_its_shore() {
        let coast = country(MILD, 0, |col| col >= 40);
        let ocean = |col: f64| {
            let all = heard(&coast, &eye(col, 80.0), DAY);
            all.iter()
                .find(|one| one.0 == OCEAN)
                .map_or(0.0, |one| one.1)
        };
        assert!(ocean(39.0) > ocean(20.0) && ocean(20.0) > ocean(10.0));
        assert_eq!(ocean(2.0), 0.0);
    }

    #[test]
    fn creatures_come_where_they_live_and_one_after_another() {
        let wood = country(MILD, 4, |_| false);
        let mut nature = Nature::default();
        let mut seed = 7u64;
        let mut chance = |below: usize| super::super::chance(&mut seed, below);
        let mut last = None;
        let mut names = std::collections::BTreeSet::new();
        for step in 0..20_000u64 {
            let now = step * 50;
            let (_, once) = nature.hear(&wood, &eye(40.0, 300.0), DAY, now, &mut chance);
            if let Some(once) = once {
                let before = last.replace(now);
                assert!(before.is_none_or(|before| now - before >= 2_500));
                assert!(once.sounding.loud[0] > 0.0);
                names.insert(once.sounding.file.to_string());
            }
        }
        assert!(names.contains("rnd_bird_01") && names.contains("rnd_frog"));
        for not in ["rnd_coyote_01", "rnd_seagull", "rnd_jungle", "rnd_rooster"] {
            assert!(!names.contains(not), "{names:?}");
        }
    }

    #[test]
    fn the_original_has_a_file_for_each() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the sounds of nature");
            return;
        };
        let archive = std::path::Path::new(&home).join("Data/Sound/RT3SoundNature.PK4");
        let files = super::super::effects::read(&archive);
        let steady = STEADY.iter().map(|one| one.0);
        for file in steady.chain(CREATURES.iter().map(|one| one.0)) {
            assert!(files.iter().any(|(name, _)| name == file), "{file}");
        }
    }
}
