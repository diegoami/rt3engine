//! What trains sound like (`docs/evidence/sound-v1.md`): each locomotive chugs all the time, by
//! how fast it goes, and whistles as it leaves a stop. What is far is quieter.

use std::borrow::Cow;
use std::collections::HashMap;
use std::path::Path;

use rt3_kit::typed::{scan_family, Locomotive};

/// The files by the numbers a locomotive's type has for them (`0x005f3a60`).
const CHUGS: [&str; 9] = [
    "chug_steam_01",
    "chug_steam_02",
    "chug_steam_03",
    "chug_steam_04",
    "chug_electric_01",
    "chug_electric_02",
    "chug_diesel_01",
    "chug_diesel_02",
    "chug_diesel_03",
];
const WHISTLES: [&str; 10] = [
    "whistle_small_steam_01",
    "whistle_small_steam_02",
    "whistle_big_steam_01",
    "whistle_big_steam_02",
    "whistle_diesel_01",
    "whistle_diesel_02",
    "whistle_diesel_03",
    "whistle_diesel_04",
    "whistle_electric_01",
    "whistle_electric_02",
];
/// Electricity among the powers of a type.
const ELECTRIC: u32 = 2;

/// Up to a cell away a sound is as loud as it can be, farther off by as much quieter as it is
/// farther, and beyond 64 cells it is not heard (`0x0045d130`, `0x0045d2e0`).
const NEAR: f64 = 92.0;
const FAR: f64 = 64.0 * NEAR;
/// A chug beside a whistle at the same place, as it was measured in the running original.
const CHUG: f64 = 0.84;
/// So much of it has either ear for a sound straight ahead: a whistle 219 units away had 0.175.
pub(super) const EAR: f64 = 0.42;
/// And of one that has no place, which the original puts at the ear itself: measured of a wood
/// at two places.
pub(super) const ALL_ROUND: f64 = 0.23;
/// So many trains are heard at a time, the loudest.
pub const HEARD: usize = 12;

/// What a type of locomotive sounds like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Voices {
    pub chug: &'static str,
    pub whistle: &'static str,
    electric: bool,
}

/// The types of an installation by the names of their files, as a train has them.
pub fn read(root: &Path) -> HashMap<String, Voices> {
    let folder = root.join("Data").join("EngineTypes");
    let all = scan_family(&folder, "lco", Locomotive::parse).records;
    let voices = all.into_iter().filter_map(|(file, one)| {
        let [chug, whistle] = one.clamped.map(|number| usize::try_from(number).ok());
        let voices = Voices {
            chug: CHUGS.get(chug?)?,
            whistle: WHISTLES.get(whistle?)?,
            electric: one.u32s[4] == ELECTRIC,
        };
        let name = file.rsplit_once('.').map_or(&*file, |(name, _)| name);
        Some((name.to_string(), voices))
    });
    voices.collect()
}

/// A train as it is now.
#[derive(Debug, Clone, PartialEq)]
pub struct Running {
    pub id: usize,
    /// The name of its locomotive's type.
    pub locomotive: String,
    /// Its head, `[x, height, z]`.
    pub at: [f64; 3],
    /// Miles an hour, now and at the most.
    pub speed: f64,
    pub top: f64,
    /// It takes on or puts off at a stop.
    pub at_stop: bool,
    pub trouble: Option<Trouble>,
}

/// What has gone wrong with a train.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    BrokenDown,
    Crashed,
}

impl Trouble {
    /// Its file, and how many times as far as a whistle's it carries (`0x0045d2e0`).
    fn begins(self) -> (&'static str, f64) {
        match self {
            Trouble::BrokenDown => ("train_breakdown", 1.5),
            Trouble::Crashed => ("train_crash", 2.0),
        }
    }

    /// What sounds in place of the chug (`0x0045d1e0`).
    fn goes_on(self) -> &'static str {
        match self {
            Trouble::BrokenDown => "train_breakdown_loop",
            Trouble::Crashed => "train_burning",
        }
    }
}

/// Who listens: the eye of the view, and which way is right of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Listener {
    pub eye: [f64; 3],
    pub right: [f64; 3],
}

impl Listener {
    /// How far a place is.
    pub fn away(&self, at: [f64; 3]) -> f64 {
        let way = (0..3).map(|axis| at[axis] - self.eye[axis]);
        way.map(|part| part * part).sum::<f64>().sqrt()
    }

    /// How loud a train at a place is for the left and the right ear.
    pub fn hears(&self, at: [f64; 3]) -> [f32; 2] {
        self.hears_of(at, NEAR, FAR)
    }

    /// The same of a sound that is as loud as it can be up to `near`, and not heard beyond
    /// `end`.
    pub fn hears_of(&self, at: [f64; 3], near: f64, end: f64) -> [f32; 2] {
        let way: [f64; 3] = std::array::from_fn(|axis| at[axis] - self.eye[axis]);
        let far = self.away(at);
        if !far.is_finite() || far > end {
            return [0.0; 2];
        }
        let aside: f64 = (0..3).map(|axis| way[axis] * self.right[axis]).sum();
        let aside = (aside / far.max(1.0)).clamp(-1.0, 1.0);
        let loud = EAR * near / far.max(near);
        [1.0 - aside, 1.0 + aside].map(|share| (loud * share) as f32)
    }
}

/// How a locomotive chugs (`0x004a8be0`): how fast its sound goes, and how loud it is.
fn chugs(speed: f64, top: f64, electric: bool) -> (f32, f64) {
    let share = if top > 0.0 { speed / top } else { 0.0 }.clamp(0.0, 1.5);
    let (higher, louder) = if electric { (0.13, 0.3) } else { (0.2, 0.2) };
    let mut loud = 1.0 - (1.0 - share) * louder;
    if electric && speed < 5.0 {
        loud *= (speed / 5.0 + 1.0) * 0.5;
    }
    ((1.0 - higher + 2.0 * higher * share) as f32, loud)
}

/// A sound of a train: which file, how fast, and how loud for each ear.
#[derive(Debug, Clone, PartialEq)]
pub struct Sounding {
    pub file: Cow<'static, str>,
    pub speed: f32,
    pub loud: [f32; 2],
}

impl Sounding {
    /// Whether nobody could tell it from another one.
    pub fn is_like(&self, other: &Sounding) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() <= 0.01 * a.max(b);
        self.file == other.file
            && near(self.speed, other.speed)
            && (0..2).all(|ear| near(self.loud[ear], other.loud[ear]))
    }
}

/// What is heard of the trains: the chug of each that is near enough, by its number, and the
/// whistles and mishaps that begin now.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trains {
    pub chugs: Vec<(usize, Sounding)>,
    pub once: Vec<Sounding>,
}

/// Remembers which trains stood at a stop, and which were in trouble.
#[derive(Debug, Clone, Default)]
pub struct Yard {
    stood: Vec<usize>,
    /// `None` before the trains were seen: what was then is not heard.
    troubled: Option<Vec<(usize, Trouble)>>,
}

impl Yard {
    pub fn hear(
        &mut self,
        trains: &[Running],
        ear: &Listener,
        types: &HashMap<String, Voices>,
    ) -> Trains {
        let mut heard = Trains::default();
        let new = |train: &Running| {
            let trouble = train.trouble?;
            let known = self.troubled.as_ref()?.contains(&(train.id, trouble));
            (!known).then_some(trouble)
        };
        for train in trains {
            // It carries farther than a chug.
            if let Some((file, carries)) = new(train).map(Trouble::begins) {
                let loud = ear.hears_of(train.at, NEAR * carries, FAR * carries);
                if loud != [0.0; 2] {
                    heard.once.push(Sounding {
                        file: file.into(),
                        speed: 1.0,
                        loud,
                    });
                }
            }
            let loud = ear.hears(train.at);
            let Some(voices) = types.get(&train.locomotive).filter(|_| loud != [0.0; 2]) else {
                continue;
            };
            let (speed, strong) = chugs(train.speed, train.top, voices.electric);
            let chug = Sounding {
                file: train.trouble.map_or(voices.chug, Trouble::goes_on).into(),
                speed,
                loud: loud.map(|ear| ear * (CHUG * strong) as f32),
            };
            heard.chugs.push((train.id, chug));
            if self.stood.contains(&train.id) && !train.at_stop && train.trouble.is_none() {
                heard.once.push(Sounding {
                    file: voices.whistle.into(),
                    speed: 1.0,
                    loud,
                });
            }
        }
        let strong = |one: &(usize, Sounding)| one.1.loud[0] + one.1.loud[1];
        heard.chugs.sort_by(|a, b| strong(b).total_cmp(&strong(a)));
        heard.chugs.truncate(HEARD);
        let stand = trains.iter().filter(|train| train.at_stop);
        self.stood = stand.map(|train| train.id).collect();
        let troubled = trains.iter().filter_map(|one| Some((one.id, one.trouble?)));
        self.troubled = Some(troubled.collect());
        heard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EAST: Listener = Listener {
        eye: [0.0, 0.0, 0.0],
        right: [1.0, 0.0, 0.0],
    };

    #[test]
    fn what_is_far_is_quieter_and_what_is_right_is_heard_there() {
        let near = EAST.hears([0.0, 0.0, 50.0]);
        assert_eq!(near, EAST.hears([0.0, 0.0, 92.0]));
        let far = EAST.hears([0.0, 0.0, 920.0]);
        assert!((far[0] * 10.0 - near[0]).abs() < 1e-6 && far[0] == far[1]);
        assert_eq!(EAST.hears([0.0, 0.0, 6_000.0]), [0.0; 2]);
        let [left, right] = EAST.hears([500.0, 0.0, 500.0]);
        assert!(right > 4.0 * left && left > 0.0);
    }

    /// In the original a train that had stopped with the clock chugged 0.964 times as fast as
    /// its file, which is that of 41 % of its speed.
    #[test]
    fn a_locomotive_chugs_by_its_speed() {
        assert!((chugs(41.0, 100.0, false).0 - 0.964).abs() < 1e-6);
        assert_eq!(chugs(0.0, 80.0, false), (0.8, 0.8));
        assert_eq!(chugs(80.0, 80.0, false), (1.2, 1.0));
        let (speed, loud) = chugs(0.0, 80.0, true);
        assert!((speed - 0.87).abs() < 1e-6 && (loud - 0.35).abs() < 1e-9);
        assert!(chugs(1.0, 0.0, true).1.is_finite());
    }

    #[test]
    fn a_train_whistles_as_it_leaves_its_stop() {
        let voices = Voices {
            chug: CHUGS[3],
            whistle: WHISTLES[2],
            electric: false,
        };
        let types = HashMap::from([("One".to_string(), voices)]);
        let train = |at_stop: bool, x: f64| Running {
            id: 7,
            locomotive: "One".to_string(),
            at: [x, 0.0, 100.0],
            speed: 0.0,
            top: 60.0,
            at_stop,
            trouble: None,
        };
        let mut yard = Yard::default();
        let mut hear = |trains: &[Running]| yard.hear(trains, &EAST, &types);
        assert!(hear(&[train(false, 0.0)]).once.is_empty(), "it only runs");
        let stands = hear(&[train(true, 0.0)]);
        assert_eq!((stands.chugs.len(), stands.once.len()), (1, 0));
        let leaves = hear(&[train(false, 0.0)]);
        assert_eq!(&*leaves.once[0].file, "whistle_big_steam_01");
        assert!(hear(&[train(false, 0.0)]).once.is_empty(), "once");
        assert_eq!(hear(&[train(false, 9_000.0)]), Trains::default());
        let many: Vec<Running> = (0..40)
            .map(|id| Running {
                id,
                ..train(false, 50.0 * id as f64)
            })
            .collect();
        let chugs = hear(&many).chugs;
        assert_eq!(chugs.len(), HEARD);
        assert_eq!(chugs[0].0, 0, "the nearest is the loudest");
    }

    #[test]
    fn a_mishap_is_heard_once_and_then_another_sound_for_the_chug() {
        let voices = Voices {
            chug: CHUGS[0],
            whistle: WHISTLES[0],
            electric: false,
        };
        let types = HashMap::from([("One".to_string(), voices)]);
        let train = |trouble| Running {
            id: 7,
            locomotive: "One".to_string(),
            at: [0.0, 0.0, 100.0],
            speed: 0.0,
            top: 60.0,
            at_stop: false,
            trouble,
        };
        let mut yard = Yard::default();
        let broken = [train(Some(Trouble::BrokenDown))];
        let mut hear = |trains: &[Running]| yard.hear(trains, &EAST, &types);
        assert!(hear(&broken).once.is_empty(), "it was so before");
        assert_eq!(&*hear(&[train(None)]).chugs[0].1.file, "chug_steam_01");
        let begins = hear(&broken);
        assert_eq!(&*begins.once[0].file, "train_breakdown");
        assert_eq!(&*begins.chugs[0].1.file, "train_breakdown_loop");
        assert!(hear(&broken).once.is_empty(), "once");
        let crash = hear(&[train(Some(Trouble::Crashed))]);
        assert_eq!(&*crash.once[0].file, "train_crash");
        assert_eq!(&*crash.chugs[0].1.file, "train_burning");
    }

    #[test]
    fn every_locomotive_of_the_original_has_its_sounds() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the locomotives' sounds");
            return;
        };
        let home = Path::new(&home);
        let types = read(home);
        assert_eq!(types.len(), 66);
        let sounds = super::super::effects::read(&home.join("Data/Sound/RT3SoundTrains.PK4"));
        for trouble in [Trouble::BrokenDown, Trouble::Crashed] {
            for file in [trouble.begins().0, trouble.goes_on()] {
                assert!(sounds.iter().any(|(one, _)| one == file), "{file}");
            }
        }
        for (name, voices) in &types {
            for file in [voices.chug, voices.whistle] {
                assert!(sounds.iter().any(|(one, _)| one == file), "{name}: {file}");
            }
            assert_eq!(voices.electric, voices.chug.contains("electric"), "{name}");
        }
        assert_eq!(types["Class_A1L"].chug, "chug_steam_04");
    }
}
