//! The weather (`docs/evidence/weather-v1.md`): clear, but for one spell of storms after
//! another. When one begins is drawn as an hour of the light's day, which lasts 24 months.
//! While it rains hard every train is slower.

use crate::rng::SplitMix64;

/// The rules of the weather, by their number in a game's boot.
pub const WEATHER_VERSION: u32 = 1;

/// The minutes of a month, and so of an hour of light.
const MONTH: f64 = 40_320.0;
const DAY: f64 = 1_440.0;
/// The parts of a spell in which it comes up and goes.
const COMES: f64 = 0.28;
const GOES: f64 = 0.72;
/// More of the strength than this is bad weather (`0x00435460`), in which trains go at so much
/// of their speed (`0x004b0929`).
const BAD: i32 = 128;
const SLOWER: f64 = 0.8;
/// The strongest there is.
const MOST: i32 = 255;

/// The kinds of spells (`0x004351c0`): the strength, the days it lasts, the hours of light it
/// begins at in hundredths. The hour may be one of the next day.
const KINDS: [(i32, [i32; 2], [i32; 2]); 3] = [
    (255, [40, 55], [2_200, 2_600]),
    (200, [45, 60], [800, 1_050]),
    (230, [40, 55], [1_200, 1_600]),
];

/// A spell of bad weather, in minutes since the year 0, as the original counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spell {
    pub begins: i64,
    /// From here on it is as strong as it gets,
    pub full: i64,
    /// and until here.
    pub fades: i64,
    pub ends: i64,
    /// Of 255.
    pub strength: i32,
}

impl Spell {
    /// How strong it is at a minute (`0x00435511`).
    pub fn at(&self, now: i64) -> i32 {
        let part = |from: i64, to: i64| (now - from) as f64 / (to - from).max(1) as f64;
        let share = match now {
            now if now <= self.begins || now > self.ends => return 0,
            now if now < self.full => part(self.begins, self.full),
            now if now < self.fades => 1.0,
            _ => 1.0 - part(self.fades, self.ends),
        };
        (f64::from(self.strength) * share) as i32
    }
}

/// The hour of light at a minute, in a game that began in a year (`0x00409ebe`). Every game
/// begins at six; the day is longer than the night but where the map's days pass by the hour.
fn hour_of_light(now: i64, began: i32, slow: bool) -> f64 {
    let odd = began.rem_euclid(2) == 1;
    let hour = now as f64 / MONTH - 6.0 + if odd { 0.0 } else { 12.0 } + 1.0 / 180.0;
    let hour = hour.rem_euclid(24.0);
    let quick = if slow { 1.0 } else { 2.2 };
    // Night passes 2.2 times as fast as its hours say, by the clock from either midnight
    // (`0x00409d00`), and the day takes what is left.
    let bent = |from: f64, turn: f64| match quick * from {
        early if early < turn => early,
        _ => {
            let there = turn / quick;
            (from - there) * ((12.0 - turn) / (12.0 - there)) + turn
        }
    };
    match hour < 12.0 {
        true => bent(hour, 4.0),
        false => 24.0 - bent(24.0 - hour, 107.0 / 30.0),
    }
}

/// The weather of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Weather {
    draws: SplitMix64,
    began: i32,
    slow: bool,
    spell: Spell,
    now: i64,
}

impl Weather {
    /// That of a new game that begins at the start of a year, after so many years that ran
    /// before it: the weather has gone on through those.
    pub fn new(seed: u64, began: i32, before: i32, slow: bool) -> Weather {
        let month_of = |year: i32| i64::from(year) * 12 * MONTH as i64;
        let mut weather = Weather {
            draws: SplitMix64::new(seed),
            began,
            slow,
            spell: Spell {
                begins: 0,
                full: 0,
                fades: 0,
                ends: 0,
                strength: 0,
            },
            now: month_of(began - before),
        };
        weather.spell = weather.next_spell();
        while weather.now < month_of(began) {
            weather.pass(DAY as i64);
        }
        weather
    }

    /// That of a game which goes on from a save.
    pub fn from_save(seed: u64, began: i32, slow: bool, now: i64, spell: Spell) -> Weather {
        Weather {
            draws: SplitMix64::new(seed),
            began,
            slow,
            spell,
            now,
        }
    }

    fn next_spell(&mut self) -> Spell {
        let kind = match self.draws.between(0, 100) {
            0..40 => 0,
            40..70 => 1,
            _ => 2,
        };
        let (strength, days, hours) = KINDS[kind];
        let lasts = f64::from(self.draws.between(days[0], days[1])) * DAY;
        let at = f64::from(self.draws.between(hours[0], hours[1])) / 100.0;
        let mut months = at - hour_of_light(self.now, self.began, self.slow);
        if self.draws.between(0, 100) < 50 {
            months += 24.0;
        }
        // Once more a day later, if that is no year away: it may still be less then.
        if months <= 12.0 {
            months += 24.0;
        }
        let begins = self.now as f64 + months * MONTH;
        Spell {
            begins: begins as i64,
            full: (begins + lasts * COMES) as i64,
            fades: (begins + lasts * GOES) as i64,
            ends: (begins + lasts) as i64,
            strength,
        }
    }

    /// So many minutes pass. As a spell ends the next one is drawn.
    pub fn pass(&mut self, minutes: i64) {
        self.now += minutes;
        if self.now > self.spell.ends {
            self.spell = self.next_spell();
        }
    }

    pub fn now(&self) -> i64 {
        self.now
    }

    /// The spell that is there, or comes next.
    pub fn spell(&self) -> &Spell {
        &self.spell
    }

    /// How strong it blows, 0 to 255.
    pub fn strength(&self) -> i32 {
        self.spell.at(self.now).clamp(0, MOST)
    }

    /// Whether it is bad enough to slow trains.
    pub fn is_bad(&self) -> bool {
        self.strength() > BAD
    }

    /// What trains go at of the speed they would have.
    pub fn slows(&self) -> f64 {
        if self.is_bad() {
            SLOWER
        } else {
            1.0
        }
    }

    pub(crate) fn line(&self) -> String {
        let Spell {
            begins,
            full,
            fades,
            ends,
            strength,
        } = self.spell;
        format!(
            "weather {:x} {} {begins} {full} {fades} {ends} {strength}",
            self.draws.state, self.now
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i32, month: f64) -> i64 {
        ((f64::from(year) * 12.0 + month) * MONTH) as i64
    }

    #[test]
    fn a_game_begins_at_six_and_its_day_lasts_two_years() {
        for year in [1830, 1851, 1929, 1941] {
            for slow in [false, true] {
                let hour = |month: f64| hour_of_light(at(year, month), year, slow);
                assert!((hour(6.0) - 12.0).abs() < 0.01, "{year}: noon");
                assert!(hour(18.0) < 0.02, "{year}: midnight");
                assert!((hour(3.0) - hour(27.0)).abs() < 1e-6);
            }
            let six = hour_of_light(at(year, 0.0), year, true);
            assert!((six - 6.0).abs() < 0.01, "{six}");
        }
    }

    #[test]
    fn a_spell_comes_up_and_goes() {
        let spell = Spell {
            begins: 1_000,
            full: 1_280,
            fades: 1_720,
            ends: 2_000,
            strength: 200,
        };
        let all = [1_000, 1_140, 1_280, 1_500, 1_720, 1_860, 2_000, 2_001].map(|at| spell.at(at));
        assert_eq!(all, [0, 100, 200, 200, 200, 100, 0, 0]);
    }

    /// Two saves of the original in turn: the end of the spell in the first, and the beginning
    /// and strength of the next one in the second, in months of a game from 1850 and one from
    /// 1829. The hour it was drawn for is one of its kind.
    #[test]
    fn the_originals_own_spells_were_drawn_so() {
        for (began, ended, begins, strength) in [
            (1829, 5.40, 27.68, 200),
            (1829, 5.40, 18.12, 255),
            (1829, 5.40, 41.82, 255),
            (1829, 7.73, 28.02, 200),
            (1850, 9.21, 41.58, 255),
            (1850, 55.95, 76.17, 200),
            (1850, 78.14, 103.63, 230),
            (1850, 105.56, 127.51, 230),
        ] {
            let hour = hour_of_light(at(began, ended), began, false);
            let drawn = hour + begins - ended;
            let kind = KINDS.iter().find(|kind| kind.0 == strength);
            let [from, to] = kind.expect("a kind").2.map(|part| f64::from(part) / 100.0);
            let fits = [0.0, 24.0]
                .iter()
                .any(|day| (from - 0.05..=to + 0.05).contains(&(drawn - day)));
            assert!(fits, "{began} {ended} {begins}: {drawn}");
        }
    }

    #[test]
    fn it_storms_once_in_two_years_or_so_and_games_begin_with_any_weather() {
        let (mut spells, mut first) = (0, Vec::new());
        for seed in 0..200 {
            let mut weather = Weather::new(seed, 1830 + seed as i32, 3, false);
            let begins = weather.spell().begins;
            let month = |at: i64| at as f64 / MONTH - f64::from(1830 + seed as i32) * 12.0;
            first.push(month(begins));
            let mut last = *weather.spell();
            for _ in 0..336 * 20 {
                weather.pass(DAY as i64);
                if *weather.spell() != last {
                    let gap = (weather.spell().begins - last.ends) as f64 / MONTH;
                    // From eight o'clock after a midnight to two o'clock two days on.
                    assert!((8.0..=50.1).contains(&gap), "{gap}");
                    last = *weather.spell();
                    spells += 1;
                }
            }
        }
        let years = 200.0 * 20.0 / f64::from(spells);
        assert!((1.8..2.8).contains(&years), "one in {years} years");
        assert!(first.iter().any(|month| (4.0..8.0).contains(month)));
        assert!(first.iter().all(|month| (-3.0..48.0).contains(month)));
    }
}
