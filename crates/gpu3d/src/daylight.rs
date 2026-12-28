//! The light as the original has it (`docs/evidence/daylight-v1.md`): it goes by how long a
//! game has run, and one day of light lasts two years. A game begins at dawn; its noon comes
//! after half a year, and its midnight after a year and a half.

/// The light at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Daylight {
    /// Toward the sun; of any length but none.
    pub sun: [f64; 3],
    /// The sky at its foot and overhead, RGB, 0 to 1.
    pub horizon: [f64; 3],
    pub zenith: [f64; 3],
    /// How much of its light at noon the ground has; water, trees and track; and models.
    pub ground: f64,
    pub trees: f64,
    pub models: f64,
    /// How dark shadows are: 1 at noon, and none at night.
    pub shadows: f64,
    /// How far the lamps and the windows are lit.
    pub lamps: f64,
    /// How much of the stars is seen.
    pub stars: f64,
    /// How much of the sun comes through the clouds.
    pub sunshine: f64,
    /// How hard it rains, 0 to 1.
    pub rain: f64,
}

/// The original's grades of weather: nought is clear, and storms are the last. From
/// `DARKEST` on it gets no darker; from `RAIN_FROM` on it rains.
pub const STORM: f64 = 8.0;
const DARKEST: f64 = 6.0;
const RAIN_FROM: f64 = 4.0;
/// The sky at its foot and overhead under the darkest clouds at noon; overhead by eye.
const RAINY_FOOT: [f64; 3] = [72.0 / 255.0, 85.0 / 255.0, 80.0 / 255.0];
const RAINY_HEAD: [f64; 3] = [0.30, 0.36, 0.36];
/// Of the ground's light at noon the sky's part, and all that is left of both at midnight.
const OF_SKY: f64 = 0.595;
const NIGHT: f64 = 0.25;

/// The weather when a game has run for so many months, 0 to [`STORM`]: clear, and once in
/// [`MONTHS`] a spell of storms, which begins `spell` months after the game or a whole round
/// later. Measured on the running original, where it came 24 months after the one before.
pub fn weather(months: f64, spell: f64) -> f64 {
    let within = (months - spell).rem_euclid(MONTHS as f64);
    if months < spell {
        return 0.0;
    }
    let (rises, falls) = (within / 0.6, (2.0 - within) / 0.7);
    rises.min(falls).clamp(0.0, 1.0) * STORM
}

/// The light that all is seen best in, for a map with colours of its own and for a game
/// without a calendar.
pub const PLAIN: Daylight = Daylight {
    sun: [-0.52, 0.68, -0.52],
    horizon: [0.827, 0.792, 0.823],
    zenith: [0.27, 0.47, 0.60],
    ground: 1.0,
    trees: 1.0,
    models: 1.0,
    shadows: 1.0,
    lamps: 0.0,
    stars: 0.0,
    sunshine: 1.0,
    rain: 0.0,
};

impl Default for Daylight {
    fn default() -> Daylight {
        PLAIN
    }
}

/// The months of a day of light.
pub const MONTHS: usize = 24;

/// Measured month by month on the running original.
const HORIZON: [[u8; 3]; MONTHS] = [
    [226, 185, 171],
    [215, 196, 197],
    [205, 206, 218],
    [205, 208, 222],
    [205, 208, 222],
    [205, 208, 222],
    [205, 208, 222],
    [205, 208, 222],
    [205, 208, 222],
    [205, 208, 222],
    [205, 204, 215],
    [215, 194, 194],
    [226, 184, 168],
    [240, 170, 138],
    [190, 112, 98],
    [103, 31, 56],
    [29, 19, 28],
    [8, 8, 18],
    [2, 2, 15],
    [2, 2, 15],
    [48, 4, 29],
    [129, 54, 68],
    [214, 136, 110],
    [239, 172, 144],
];
const GROUND: [f64; MONTHS] = [
    0.63, 0.71, 0.79, 0.88, 0.95, 1.0, 1.0, 1.0, 0.95, 0.87, 0.79, 0.69, 0.63, 0.55, 0.48, 0.39,
    0.31, 0.26, 0.25, 0.25, 0.31, 0.39, 0.48, 0.55,
];
const TREES: [f64; MONTHS] = [
    0.69, 0.75, 0.80, 0.86, 0.93, 1.0, 1.0, 1.0, 0.93, 0.86, 0.80, 0.75, 0.69, 0.65, 0.60, 0.48,
    0.36, 0.33, 0.32, 0.32, 0.37, 0.48, 0.60, 0.65,
];
const MODELS: [f64; MONTHS] = [
    0.87, 0.91, 0.96, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.96, 0.91, 0.87, 0.83, 0.79, 0.67, 0.64,
    0.63, 0.63, 0.64, 0.67, 0.70, 0.79, 0.83,
];
const SHADOWS: [f64; MONTHS] = [
    0.5, 0.7, 0.9, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.9, 0.8, 0.5, 0.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    0.0, 0.0, 0.0, 0.0, 0.2,
];
/// How far to the east of overhead the sun stands, for one up: from the length of a tower's
/// shadow. Without shadows, at night, it goes back unseen.
const EAST: [f64; MONTHS] = [
    1.55, 1.49, 1.40, 1.28, 1.10, 0.83, 0.33, -0.33, -0.83, -1.15, -1.32, -1.45, -1.55, -1.5, -1.2,
    -0.8, -0.4, 0.0, 0.4, 0.8, 1.0, 1.2, 1.4, 1.5,
];
/// And how far to the south.
const SOUTH: f64 = 0.3;
/// The sun moves in steps of so many a month, for a shadow's edge swims a little with each.
const STEPS: f64 = 16.0;

impl Daylight {
    /// The light when a game has run for so many months.
    pub fn after(months: f64) -> Daylight {
        let at = months.rem_euclid(MONTHS as f64);
        // A picture was taken as each month began.
        let mixed = |of: &dyn Fn(usize) -> f64, at: f64| {
            let (first, part) = (at.floor(), at.fract());
            let first = first as usize % MONTHS;
            of(first) + (of((first + 1) % MONTHS) - of(first)) * part
        };
        let of = |table: &[f64; MONTHS]| mixed(&|nth| table[nth], at);
        let horizon = [0, 1, 2].map(|part| mixed(&|nth| f64::from(HORIZON[nth][part]) / 255.0, at));
        let ground = of(&GROUND);
        // Overhead it is blue as long as there is light; by eye.
        let blue = ((ground - 0.25) / 0.4).clamp(0.0, 1.0);
        let night = [0.01, 0.01, 0.05];
        let zenith =
            [0, 1, 2].map(|part: usize| night[part] + (PLAIN.zenith[part] - night[part]) * blue);
        let east = mixed(&|nth| EAST[nth], (at * STEPS).floor() / STEPS);
        Daylight {
            sun: [east, 1.0, -SOUTH],
            horizon,
            zenith,
            ground,
            trees: of(&TREES),
            models: of(&MODELS),
            shadows: of(&SHADOWS),
            lamps: ((0.46 - ground) / 0.12).clamp(0.0, 1.0),
            stars: ((0.4 - ground) / 0.12).clamp(0.0, 1.0),
            sunshine: 1.0,
            rain: 0.0,
        }
    }

    /// The same with nights so much brighter, 0 to 1, and in weather of this grade, 0 to
    /// [`STORM`]. Light is the sky's and the sun's. Clouds take away the sun's; at night the
    /// sky's falls to a part of itself, and the extra brightness gives that back.
    pub fn with(mut self, brighter: f64, weather: f64) -> Daylight {
        let gloom = (weather / DARKEST).clamp(0.0, 1.0);
        let brighter = brighter.clamp(0.0, 1.0);
        let mix = |a: f64, b: f64, share: f64| a + (b - a) * share;
        // How far it is from midnight to noon.
        let day = ((self.ground - NIGHT) / (1.0 - NIGHT)).clamp(0.0, 1.0);
        let sky = mix(mix(NIGHT / OF_SKY, 1.0, day), 1.0, brighter);
        self.ground = OF_SKY * sky + (1.0 - OF_SKY) * day * (1.0 - gloom);
        let clear = self.trees + OF_SKY * (sky - mix(NIGHT / OF_SKY, 1.0, day));
        self.trees = mix(clear, OF_SKY * sky, gloom);
        self.models = mix(self.models, 1.0, brighter / 2.0);
        for part in 0..3 {
            self.horizon[part] = mix(self.horizon[part], RAINY_FOOT[part] * sky, gloom);
            self.zenith[part] = mix(self.zenith[part], RAINY_HEAD[part] * sky, gloom);
        }
        self.stars *= 1.0 - gloom;
        self.sunshine = 1.0 - gloom;
        self.rain = ((weather - RAIN_FROM) / (STORM - RAIN_FROM)).clamp(0.0, 1.0);
        self
    }

    /// Twelve numbers for the shader: the horizon and the ground's light, overhead and the
    /// shadows, and the light of trees and models, the stars and the lamps.
    pub(crate) fn numbers(&self) -> [f64; 12] {
        let ([a, b, c], [d, e, f]) = (self.horizon, self.zenith);
        let (ground, shadows) = (self.ground, self.shadows);
        [
            a,
            b,
            c,
            ground,
            d,
            e,
            f,
            shadows,
            self.trees,
            self.models,
            self.stars,
            self.lamps,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_begins_at_dawn_and_its_first_midnight_comes_after_a_year_and_a_half() {
        let [dawn, noon, dusk, midnight] = [0.0, 6.5, 12.0, 18.5].map(Daylight::after);
        assert!(noon.ground == 1.0 && noon.shadows == 1.0 && noon.stars == 0.0);
        assert!(noon.sun[0].abs() < 0.05, "overhead: {:?}", noon.sun);
        assert!(dawn.sun[0] > 1.0 && dusk.sun[0] < -1.0, "from east to west");
        for red in [dawn, dusk] {
            assert!(red.horizon[0] > red.horizon[2] + 0.15 && red.ground < 0.7);
        }
        assert!(midnight.ground < 0.3 && midnight.shadows == 0.0 && midnight.stars == 1.0);
        assert!(
            midnight.models > 2.0 * midnight.ground,
            "buildings can be seen"
        );
        assert_eq!(Daylight::after(24.0 + 5.25), Daylight::after(5.25));
        // Lamps burn in the dark alone.
        for (light, lit) in [(dawn, 0.0), (noon, 0.0), (dusk, 0.0), (midnight, 1.0)] {
            assert_eq!(light.lamps, lit);
        }
        assert_eq!(noon.with(1.0, 0.0), noon);
        assert_eq!(midnight.with(0.0, 0.0).models, midnight.models);
    }

    /// Against the ground's light in the original, noon being 1.
    #[test]
    fn brighter_nights_and_rain_are_as_measured() {
        let [noon, midnight, ten] = [6.5, 18.5, 16.5].map(Daylight::after);
        let near = |light: Daylight, ground: f64| {
            assert!((light.ground - ground).abs() < 0.04, "{ground} {light:?}");
        };
        near(midnight.with(0.5, 0.0), 0.42);
        assert!((midnight.with(0.5, 0.0).models / midnight.models - 1.15).abs() < 0.15);
        for (brighter, all) in [(0.0, 0.26), (0.5, 0.43), (1.0, 0.60)] {
            near(ten.with(brighter, STORM), all);
        }
        for (weather, all) in [(0.0, 1.0), (3.0, 0.79), (6.0, 0.60), (8.0, 0.60)] {
            for brighter in [0.0, 1.0] {
                near(noon.with(brighter, weather), all);
            }
        }
        let storm = noon.with(0.0, STORM);
        assert_eq!(
            storm.horizon.map(|part| (part * 255.0).round()),
            [72.0, 85.0, 80.0]
        );
        assert!(storm.sunshine == 0.0 && storm.rain == 1.0 && storm.models == noon.models);
        // The clouds of a night of rain are lighter than its stars' black sky.
        assert!(ten.with(0.0, STORM).horizon[1] > ten.horizon[1]);
        assert_eq!(ten.with(0.0, STORM).stars, 0.0);
        assert_eq!(noon.with(0.0, 4.0).rain, 0.0);
    }

    #[test]
    fn a_spell_of_storms_comes_once_in_two_years() {
        assert_eq!(weather(20.0, 20.4), 0.0);
        assert_eq!(weather(21.5, 20.4), STORM);
        assert_eq!(weather(23.0, 20.4), 0.0);
        assert_eq!(weather(45.5, 20.4), STORM);
        // None is over before a game begins.
        assert_eq!(weather(0.0, 23.0), 0.0);
        assert_eq!(weather(24.0, 23.0), STORM);
        let mut before = 0.0;
        for step in 0..48 * 100 {
            let now = weather(f64::from(step) / 100.0, 20.4);
            assert!((now - before).abs() < 0.2);
            before = now;
        }
    }

    /// From one hour of a month to the next nothing leaps, the turn of the two years too.
    #[test]
    fn the_light_goes_on_smoothly() {
        let step = 1.0 / 200.0;
        let mut before = Daylight::after(-step);
        for nth in 0..MONTHS * 200 {
            let now = Daylight::after(nth as f64 * step);
            let pairs = now.numbers().into_iter().zip(before.numbers());
            for (a, b) in pairs.chain([(now.sun[0], before.sun[0])]) {
                assert!((a - b).abs() < 0.045, "{a} after {b} at {nth}");
            }
            before = now;
        }
    }
}
