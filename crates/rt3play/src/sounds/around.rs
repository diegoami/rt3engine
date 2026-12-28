//! What the world about the view sounds like (`docs/evidence/sound-v1.md`): buildings at work,
//! rain and thunder. It goes on in a pause, as in the original.

use std::collections::HashMap;

use super::trains::{Listener, Sounding};

/// How one type of building sounds.
struct Kind {
    /// Its name without blanks, in small letters.
    name: &'static str,
    /// What its files are called.
    file: &'static str,
    /// How loud its steady sound is and how far it reaches, where it has one.
    steady: Option<[f64; 2]>,
    /// The sounds that come by chance: how many, how loud, how far and how often.
    odd: (usize, [f64; 3]),
}

const fn kind(
    name: &'static str,
    file: &'static str,
    steady: Option<[f64; 2]>,
    odd: usize,
    how: [f64; 3],
) -> Kind {
    Kind {
        name,
        file,
        steady,
        odd: (odd, how),
    }
}

const PLAIN: Option<[f64; 2]> = Some([1.0, 1.0]);
const SO: [f64; 3] = [1.0; 3];

/// The program's own table (`0x005ed338`), without the types that are silent.
const KINDS: [Kind; 45] = [
    kind("aluminummill", "aluminum_mill", PLAIN, 0, SO),
    kind("autoplant", "autoplant", PLAIN, 0, SO),
    kind("bakery", "bakery", PLAIN, 1, SO),
    kind("barracks", "barracks", Some([0.7, 1.0]), 2, [0.9, 1.1, 0.4]),
    kind("bauxitemine", "bauxite_mine", PLAIN, 1, SO),
    kind("chemicalplant", "chemical_plant", PLAIN, 1, SO),
    kind("church", "church", None, 1, [1.0, 1.6, 0.3]),
    kind("coalmine", "coal_mine", Some([0.85, 1.0]), 0, SO),
    kind("dairyprocessor", "dairy_processor", PLAIN, 0, SO),
    kind("distillery", "distillery", Some([0.8, 1.0]), 0, SO),
    kind(
        "electricplant",
        "electric_power_plant",
        Some([0.5, 1.0]),
        1,
        [0.7, 1.0, 1.0],
    ),
    kind("farmcorn", "farm_corn", None, 2, SO),
    kind("farmrubber", "farm_rubber", PLAIN, 0, SO),
    kind("farmcattle", "farm_cattle", PLAIN, 2, SO),
    kind("farmcoffee", "farm_coffee", PLAIN, 0, SO),
    kind("farmdairy", "farm_dairy", PLAIN, 2, SO),
    kind("farmgrain", "farm_grain", None, 3, SO),
    kind("farmrice", "farm_rice", PLAIN, 1, SO),
    kind("farmsheep", "farm_sheep", PLAIN, 2, SO),
    kind("farmsugar", "farm_sugar", PLAIN, 0, SO),
    kind(
        "fertilizerfactory",
        "fertilizer_factory",
        Some([1.15, 1.0]),
        0,
        SO,
    ),
    kind(
        "furniturefactory",
        "furniture_factory",
        PLAIN,
        1,
        [1.1, 1.0, 1.3],
    ),
    kind("hotel", "hotel", None, 1, [2.0, 1.0, 1.0]),
    kind("ironmine", "iron_mine", PLAIN, 2, SO),
    kind("largestation", "station", PLAIN, 2, [1.0, 1.0, 0.6]),
    kind("loggingcamp", "logging_camp", PLAIN, 2, SO),
    kind("lumbermill", "lumber_mill", PLAIN, 0, SO),
    kind("meatpackingplant", "meat_packing_plant", PLAIN, 2, SO),
    kind(
        "mediumstation",
        "station",
        Some([0.88, 0.9]),
        2,
        [0.9, 0.9, 0.6],
    ),
    kind("munitionsfactory", "munitions_factory", PLAIN, 0, SO),
    kind(
        "nuclearpowerplant",
        "nuclear_power_plant",
        Some([0.9, 1.0]),
        1,
        [1.8, 1.0, 1.6],
    ),
    kind("oilrefinery", "oil_refinery", Some([1.55, 1.0]), 0, SO),
    kind("oilwell", "oil_well", Some([0.95, 1.0]), 0, SO),
    kind("papermill", "paper_mill", Some([0.85, 1.0]), 1, SO),
    kind("port", "port", Some([1.7, 1.0]), 1, [1.7, 1.0, 1.0]),
    kind("recyclingplant", "recycling_plant", PLAIN, 0, SO),
    kind("saloon", "saloon", PLAIN, 0, SO),
    kind("schoolhouse", "schoolhouse", Some([1.3, 1.0]), 0, SO),
    kind(
        "smallstation",
        "station",
        Some([0.75, 0.8]),
        2,
        [0.8, 0.8, 0.6],
    ),
    kind(
        "steelmill",
        "steel_mill",
        Some([1.1, 1.0]),
        2,
        [1.1, 1.0, 1.0],
    ),
    kind(
        "textilemill",
        "textile_mill",
        Some([0.9, 1.0]),
        2,
        [1.5, 1.0, 1.0],
    ),
    kind("tirefactory", "tire_factory", Some([0.9, 1.0]), 0, SO),
    kind("toolanddie", "tool_and_die", PLAIN, 1, [1.0, 1.0, 0.3]),
    kind("toyfactory", "toy_factory", Some([0.9, 1.0]), 0, SO),
    kind("uraniummine", "uranium_mine", PLAIN, 0, SO),
];
/// Two more, which sound seldom or little.
const MORE: [Kind; 2] = [
    kind("warehouse", "warehouse", None, 1, SO),
    kind(
        "weaponsfactory",
        "weapons_factory",
        Some([0.55, 1.0]),
        1,
        [1.7, 1.0, 0.5],
    ),
];

/// How the models of stations end.
const SIZES: [(&str, &str); 3] = [
    ("stationsml", "smallstation"),
    ("stationmed", "mediumstation"),
    ("stationlrg", "largestation"),
];

/// A cell, in world units.
const CELL: f64 = 92.0;
/// A sound that reaches 1 is as loud as it can be up to here (`0x005cb548`).
const NEAR: f64 = 110.4;
/// A steady sound is not heard beyond so many times that, one that comes by chance beyond so
/// many.
const STEADY_FAR: f64 = 64.0;
const ODD_FAR: f64 = 16.0;
/// So loud a building is at the most, of its number in the table.
const SHARE: f64 = 0.75;
/// Chance sounds of a building come so many milliseconds after the last at the earliest, and
/// then by a chance of one in so many each millisecond.
const RESTS: u64 = 7_000;
const ONE_IN: usize = 20_000;
/// The chance is thrown for buildings so many cells away, less often for those beyond the
/// second, and heard within the third (`0x0045baf0`).
const THROWN: f64 = 24.0;
const SELDOM: f64 = 6.0;
const HEARD_IN: f64 = 15.0;
/// So many buildings are heard at a time, the loudest.
pub const HEARD: usize = 12;

/// How loud the hardest rain is (`0x005ddb40`), for an ear: it comes from all sides.
const RAIN: f64 = 0.43 * super::trains::ALL_ROUND;
/// Thunder is as loud as it can be up to here, and comes so many milliseconds later for each
/// unit (`0x0054c900`).
const THUNDER_NEAR: f64 = 3_000.0;
const LATER: f64 = 0.4;
const THUNDERS: usize = 6;
/// It is played at so many samples a second at the least, and by chance up to so many more.
const DEEPEST: usize = 16_000;
const HIGHER: usize = 16_384;

/// A building that sounds.
#[derive(Debug, Clone, PartialEq)]
pub struct Site {
    pub id: usize,
    kind: usize,
    pub at: [f64; 3],
}

fn all() -> impl Iterator<Item = &'static Kind> {
    KINDS.iter().chain(&MORE)
}

impl Site {
    /// `None` for a type that is silent.
    pub fn of(id: usize, building_type: &str, at: [f64; 3]) -> Option<Site> {
        let letters = building_type.chars().filter(|one| one.is_alphanumeric());
        let mut name = letters.collect::<String>().to_ascii_lowercase();
        // The stations of each style are of the three sizes.
        for (ending, size) in SIZES {
            if name.ends_with(ending) {
                name = size.to_string();
            }
        }
        let kind = all().position(|kind| kind.name == name)?;
        Some(Site { id, kind, at })
    }

    fn kind(&self) -> &'static Kind {
        all().nth(self.kind).expect("a kind")
    }
}

/// The weather as it is drawn: how hard it rains, 0 to 1, and the bolt that is seen, by its
/// number and how far it is.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Weather {
    pub rain: f64,
    pub bolt: Option<(u32, f64)>,
}

/// A sound that begins and is over: it comes so many seconds from now, and where `hertz` is
/// given at so many samples a second.
#[derive(Debug, Clone, PartialEq)]
pub struct Once {
    pub sounding: Sounding,
    pub after: f32,
    pub hertz: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Around {
    pub steady: Vec<(usize, Sounding)>,
    pub rain: Option<Sounding>,
    pub once: Vec<Once>,
}

fn plain(file: String, loud: [f32; 2]) -> Sounding {
    Sounding {
        file: file.into(),
        speed: 1.0,
        loud,
    }
}

/// Remembers when each building was last heard, and the last bolt.
#[derive(Debug, Clone, Default)]
pub struct Country {
    began: Option<u64>,
    before: u64,
    last: HashMap<usize, u64>,
    bolt: Option<u32>,
}

impl Country {
    /// What is heard now. `chance` gives a number below another.
    pub fn hear(
        &mut self,
        sites: &[Site],
        weather: Weather,
        ear: &Listener,
        now_ms: u64,
        chance: &mut dyn FnMut(usize) -> usize,
    ) -> Around {
        let began = *self.began.get_or_insert(now_ms);
        let passed = now_ms.saturating_sub(self.before).min(100) as f64;
        self.before = now_ms;
        let mut heard = Around::default();
        for site in sites {
            let away = ear.away(site.at) / CELL;
            let kind = site.kind();
            if let Some([loud, reach]) = kind.steady {
                let near = NEAR * reach;
                let loud = (loud * SHARE).min(1.0);
                let ears = ear.hears_of(site.at, near, near * STEADY_FAR);
                let ears = ears.map(|ear| ear * loud as f32);
                if ears != [0.0; 2] {
                    let file = format!("amb_{}_01", kind.file);
                    heard.steady.push((site.id, plain(file, ears)));
                }
            }
            let (many, [loud, reach, often]) = kind.odd;
            // Not a number is not near.
            if many == 0 || away.partial_cmp(&THROWN) != Some(std::cmp::Ordering::Less) {
                continue;
            }
            let last = self.last.get(&site.id).copied().unwrap_or(began);
            let seldom = if away > SELDOM { 0.6 } else { 1.0 };
            let rests = now_ms.saturating_sub(last) <= RESTS;
            if rests || passed * often * seldom <= chance(ONE_IN) as f64 {
                continue;
            }
            self.last.insert(site.id, now_ms);
            if away < HEARD_IN * reach {
                let near = NEAR * reach;
                let loud = (loud * SHARE).min(1.0);
                let ears = ear.hears_of(site.at, near, near * ODD_FAR);
                heard.once.push(Once {
                    sounding: plain(
                        format!("rnd_{}_{:02}", kind.file, 1 + chance(many)),
                        ears.map(|ear| ear * loud as f32),
                    ),
                    after: 0.0,
                    hertz: None,
                });
            }
        }
        let strong = |one: &(usize, Sounding)| one.1.loud[0] + one.1.loud[1];
        heard.steady.sort_by(|a, b| strong(b).total_cmp(&strong(a)));
        heard.steady.truncate(HEARD);
        if weather.rain > 0.0 {
            let loud = (RAIN * weather.rain.min(1.0)) as f32;
            heard.rain = Some(plain("wea_rain".to_string(), [loud; 2]));
        }
        if let Some((bolt, away)) = weather.bolt {
            if self.bolt.replace(bolt) != Some(bolt) {
                let loud = super::trains::EAR * THUNDER_NEAR / away.max(THUNDER_NEAR);
                let file = format!("wea_thunder_{:02}", 1 + chance(THUNDERS));
                heard.once.push(Once {
                    sounding: plain(file, [loud as f32; 2]),
                    after: (away * LATER / 1_000.0) as f32,
                    hertz: Some((DEEPEST + chance(HIGHER)) as f32),
                });
            }
        }
        heard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EAR: Listener = Listener {
        eye: [0.0; 3],
        right: [1.0, 0.0, 0.0],
    };

    fn site(id: usize, name: &str, z: f64) -> Site {
        Site::of(id, name, [0.0, 0.0, z]).expect(name)
    }

    #[test]
    fn types_are_known_by_their_letters() {
        assert_eq!(
            site(1, "Coal Mine", 0.0).kind,
            site(1, "CoalMine", 0.0).kind
        );
        assert_eq!(
            site(1, "KyotoStationMed", 0.0).kind,
            site(1, "Medium Station", 0.0).kind
        );
        assert_eq!(Site::of(1, "House", [0.0; 3]), None);
        let names: std::collections::HashSet<_> = all().map(|kind| kind.name).collect();
        assert_eq!(names.len(), KINDS.len() + MORE.len(), "each once");
    }

    #[test]
    fn a_building_is_heard_near_by_and_the_loudest_of_many() {
        let mut country = Country::default();
        let mut never = |below: usize| below - 1;
        let sites: Vec<Site> = (0..40)
            .map(|id| site(id, "Coal Mine", 200.0 + 100.0 * id as f64))
            .collect();
        let clear = Weather::default();
        let heard = country.hear(&sites, clear, &EAR, 0, &mut never);
        assert_eq!((heard.steady.len(), heard.steady[0].0), (HEARD, 0));
        assert_eq!(&*heard.steady[0].1.file, "amb_coal_mine_01");
        assert_eq!((heard.once, heard.rain), (Vec::new(), None));
        let far = [site(1, "Coal Mine", 7_100.0)];
        let heard = country.hear(&far, clear, &EAR, 0, &mut never);
        assert_eq!(heard, Around::default());
    }

    #[test]
    fn a_bell_rings_seven_seconds_after_the_last_at_the_earliest() {
        let church = [site(3, "Church", 300.0)];
        let mut country = Country::default();
        let mut always = |_: usize| 0;
        let clear = Weather::default();
        let rings: Vec<u64> = (0..300)
            .map(|step| step * 100)
            .filter(|now| {
                let heard = country.hear(&church, clear, &EAR, *now, &mut always);
                !heard.once.is_empty()
            })
            .collect();
        assert_eq!(rings, [7_100, 14_200, 21_300, 28_400]);
        // Beyond 15 cells times its reach nobody hears it.
        let far = [site(4, "Hotel", 1_400.0)];
        let later = (300..600).map(|step| step * 100);
        for now in later {
            let heard = country.hear(&far, clear, &EAR, now, &mut always);
            assert!(heard.once.is_empty());
        }
    }

    #[test]
    fn thunder_follows_each_bolt_once_and_later_from_afar() {
        let mut country = Country::default();
        let mut first = |_: usize| 0;
        let mut storm = |nth, away| {
            let weather = Weather {
                rain: 1.0,
                bolt: Some((nth, away)),
            };
            country.hear(&[], weather, &EAR, 0, &mut first)
        };
        let heard = storm(1, 9_000.0);
        assert_eq!(&*heard.rain.as_ref().expect("rain").file, "wea_rain");
        let near = &heard.once[0];
        assert_eq!(&*near.sounding.file, "wea_thunder_01");
        assert!((near.after - 3.6).abs() < 1e-6 && near.hertz == Some(16_000.0));
        assert!(storm(1, 9_000.0).once.is_empty(), "the same bolt");
        let far = &storm(2, 18_000.0).once[0];
        assert!(far.after > near.after && far.sounding.loud < near.sounding.loud);
    }

    #[test]
    fn the_original_has_a_file_for_each() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the buildings' sounds");
            return;
        };
        let folder = std::path::Path::new(&home).join("Data/Sound");
        let read = |name: &str| super::super::effects::read(&folder.join(name));
        let mut files: Vec<String> = read("RT3SoundBuildings.PK4")
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        files.extend(read("RT3SoundWeather.PK4").into_iter().map(|one| one.0));
        let has = |file: String| assert!(files.contains(&file), "{file}");
        for kind in all() {
            if kind.steady.is_some() {
                has(format!("amb_{}_01", kind.file));
            }
            for nth in 1..=kind.odd.0 {
                has(format!("rnd_{}_{nth:02}", kind.file));
            }
        }
        has("wea_rain".to_string());
        for nth in 1..=THUNDERS {
            has(format!("wea_thunder_{nth:02}"));
        }
    }
}
