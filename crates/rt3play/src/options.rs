//! What the player sets in the menu, and where it is remembered: beside the saves, as who
//! draws the world is ([`crate::drawing`]).

use std::fs;
use std::path::PathBuf;

use crate::clock::Speed;
use crate::launch::Shelf;
use crate::skin::Board;

/// The file beside the saves.
pub const FILE: &str = "options.txt";

/// Which events are told in the corner of the world. The log has all of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Lines {
    #[default]
    All,
    WithoutArrivals,
    None,
}

impl Lines {
    const ALL: [(Lines, &'static str, &'static str); 3] = [
        (Lines::All, "all", "All"),
        (Lines::WithoutArrivals, "no-arrivals", "Not the arrivals"),
        (Lines::None, "none", "None"),
    ];

    pub fn words(self) -> &'static str {
        Lines::ALL.iter().find(|one| one.0 == self).expect("one").2
    }

    pub fn next(self) -> Lines {
        let at = Lines::ALL.iter().position(|one| one.0 == self);
        Lines::ALL[(at.expect("one") + 1) % Lines::ALL.len()].0
    }
}

/// What the bot asks its player about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Asks {
    #[default]
    Large,
    Everything,
    Medal,
}

impl Asks {
    pub const ALL: [Asks; 3] = [Asks::Large, Asks::Everything, Asks::Medal];

    fn word(self) -> &'static str {
        match self {
            Asks::Large => "large",
            Asks::Everything => "everything",
            Asks::Medal => "medal",
        }
    }

    /// The one of this word in the file, which is the bot's own word for it too.
    pub fn named(word: &str) -> Option<Asks> {
        Asks::ALL.into_iter().find(|one| one.word() == word)
    }

    pub fn title(self) -> &'static str {
        match self {
            Asks::Large => "The large things",
            Asks::Everything => "Everything",
            Asks::Medal => "What the medal hangs on",
        }
    }

    /// The same within a sentence.
    pub fn words(self) -> &'static str {
        match self {
            Asks::Large => "the large things",
            Asks::Everything => "everything",
            Asks::Medal => "the medal",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Asks::Large => "What costs much of your money, or ties you for years.",
            Asks::Everything => "Each line, train, loan and purchase.",
            Asks::Medal => "Only what brings the medal nearer, or puts it at risk.",
        }
    }

    /// How often that is: the middle one of 34 maps (`docs/evidence/together-v1.md`).
    pub fn often(self) -> &'static str {
        match self {
            Asks::Large => "about 3 times a year",
            Asks::Everything => "about 10 times a year",
            Asks::Medal => "less than once a year",
        }
    }
}

/// Who decides in an area.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Decides {
    Bot,
    #[default]
    Ask,
    Me,
}

impl Decides {
    pub const ALL: [Decides; 3] = [Decides::Bot, Decides::Ask, Decides::Me];

    fn word(self) -> &'static str {
        match self {
            Decides::Bot => "bot",
            Decides::Ask => "ask",
            Decides::Me => "me",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            Decides::Bot => "The bot",
            Decides::Ask => "Ask me",
            Decides::Me => "I do",
        }
    }
}

/// The areas that one decides in, in the order of [`Options::decides`], and what each is.
pub const AREAS: [(&str, &str); 7] = [
    (
        "Lines",
        "New lines with their first train, stations at industry, second tracks.",
    ),
    (
        "Trains",
        "More trains, and sending, renewing or giving up those there are.",
    ),
    ("Industry", "What is bought, built and sold."),
    ("Money", "Loans, dividends and your company's own shares."),
    ("Companies", "Offers to others, and their shares."),
    (
        "The medal",
        "Rights, and what it asks beyond money; its lines go by Lines.",
    ),
    (
        "Service",
        "Water towers, maintenance sheds, and track that is idle.",
    ),
];

/// Who decides at first: the bot looks after the service.
const DECIDES: [Decides; 7] = {
    let mut all = [Decides::Ask; 7];
    all[6] = Decides::Bot;
    all
};

const SPEEDS: [(Speed, &str, &str); 5] = [
    (Speed::VerySlow, "very-slow", "Very slow"),
    (Speed::Slow, "slow", "Slow"),
    (Speed::Normal, "normal", "Normal"),
    (Speed::Fast, "fast", "Fast"),
    (Speed::VeryFast, "very-fast", "Very fast"),
];

pub fn speed_words(speed: Speed) -> &'static str {
    SPEEDS.iter().find(|one| one.0 == speed).expect("one").2
}

/// The next speed, slower or faster; the same at an end.
pub fn beside(speed: Speed, by: isize) -> Speed {
    let at = SPEEDS.iter().position(|one| one.0 == speed).expect("one");
    let next = at.checked_add_signed(by).and_then(|at| SPEEDS.get(at));
    next.map_or(speed, |one| one.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub lines: Lines,
    /// How long the pictures take is shown.
    pub times: bool,
    /// How fast a game goes.
    pub speed: Speed,
    /// How large the panels are, in percent of what is usual for the window. A window
    /// without the room for it has the nearest that it has room for.
    pub size: u32,
    /// The hour that the light stays at, 0 to 23; `None` where it goes by from dawn to night
    /// and on.
    pub hour: Option<u32>,
    /// How much brighter nights are than the darkest, in percent.
    pub night: u32,
    /// The grade of weather that stays, 0 clear to 8 storms; else it comes and goes.
    pub weather: Option<u32>,
    /// Trees are gone while track is laid.
    pub trees_aside: bool,
    /// How loud the music is, in percent of the original's at full.
    pub music: u32,
    /// The view moves while the pointer rests at the window's edge.
    pub edge: bool,
    /// A window tells of a new locomotive, of a new kind of industry, and of industry that
    /// works in another way; else a line in the corner does.
    pub new_engines: bool,
    /// The same while the bot sits beside the player, which buys the trains: of a locomotive and
    /// of industry.
    pub new_together: bool,
    /// New games begin with the bot beside the player, as it was set last on the start screen.
    pub with_the_bot: bool,
    /// The ledger opens as a year ends.
    pub yearly_ledger: bool,
    pub new_industry: bool,
    pub new_recipes: bool,
    /// A train that sets a record of speed.
    pub records: bool,
    /// The game goes on while the bot waits for an answer to its plan.
    pub plan_waits: bool,
    /// What the bot asks about when it plays beside the player.
    pub asks: Asks,
    /// Who decides in each of the [`AREAS`].
    pub decides: [Decides; 7],
    /// The same of the short sounds.
    pub sounds: u32,
    /// The same of the spoken words.
    pub speech: u32,
}

/// The hour at which light is held first.
pub const NOON: u32 = 12;

/// The original's words for the light (`RT3.lng`, 2694 to 2718).
pub fn light_words(hour: Option<u32>) -> String {
    match hour {
        None => "Normal day/night cycling".to_string(),
        Some(0) => "Frozen at midnight".to_string(),
        Some(NOON) => "Frozen at noon".to_string(),
        Some(hour) if hour < NOON => format!("Frozen at {hour}am"),
        Some(hour) => format!("Frozen at {}pm", hour - NOON),
    }
}

/// The hour so many later, round the clock; from noon on where none is held.
pub fn hour_beside(hour: Option<u32>, by: i32) -> Option<u32> {
    let now = hour.unwrap_or(NOON) as i32;
    Some((now + by).rem_euclid(24) as u32)
}

/// The original's words for the weather (`RT3.lng`, 2719 to 2728).
const WEATHER: [&str; 9] = [
    "Frozen at totally clear",
    "Frozen at mostly clear",
    "Frozen at slightly overcast",
    "Frozen at semi-overcast",
    "Frozen at overcast",
    "Frozen at slightly rainy",
    "Frozen at rainy",
    "Frozen at strong rains",
    "Frozen at storms",
];

pub fn weather_words(weather: Option<u32>) -> &'static str {
    let held = weather.and_then(|grade| WEATHER.get(grade as usize));
    held.unwrap_or(&"Normal weather cycling")
}

/// The next of them, and after storms the first.
pub fn next_weather(weather: Option<u32>) -> Option<u32> {
    let next = weather.map_or(0, |grade| grade + 1);
    (next < WEATHER.len() as u32).then_some(next)
}

impl Default for Options {
    fn default() -> Options {
        Options {
            lines: Lines::default(),
            times: false,
            speed: Speed::default(),
            size: 100,
            hour: None,
            night: 0,
            weather: None,
            trees_aside: false,
            music: 100,
            edge: true,
            new_engines: true,
            new_together: false,
            with_the_bot: false,
            yearly_ledger: true,
            new_industry: true,
            new_recipes: true,
            records: true,
            plan_waits: false,
            asks: Asks::default(),
            decides: DECIDES,
            sounds: 100,
            speech: 100,
        }
    }
}

impl Options {
    /// Reads them. What is not there, or is not known, is as at first.
    pub fn from_text(text: &str) -> Options {
        let mut options = Options::default();
        for line in text.lines() {
            let Some((name, value)) = line.split_once(' ') else {
                continue;
            };
            let value = value.trim();
            match name {
                "event-lines" => {
                    let one = Lines::ALL.iter().find(|one| one.1 == value);
                    options.lines = one.map_or(options.lines, |one| one.0);
                }
                "speed" => {
                    let one = SPEEDS.iter().find(|one| one.1 == value);
                    options.speed = one.map_or(options.speed, |one| one.0);
                }
                "frame-times" => options.times = value == "yes",
                "light" => {
                    options.hour = match value {
                        "noon" => Some(NOON),
                        hour => hour.parse().ok().filter(|hour| *hour < 24),
                    }
                }
                "edge" => options.edge = value != "still",
                "new-locomotive" => options.new_engines = value != "line",
                "new-together" => options.new_together = value == "window",
                "play-with" => options.with_the_bot = value == "the-bot",
                "yearly-ledger" => options.yearly_ledger = value != "stays-shut",
                "new-industry" => options.new_industry = value != "line",
                "new-recipes" => options.new_recipes = value != "line",
                "plan" => options.plan_waits = value == "waits",
                "bot-asks" => {
                    options.asks = Asks::named(value).unwrap_or(options.asks);
                }
                "bot-decides" => {
                    for (area, word) in options.decides.iter_mut().zip(value.split(' ')) {
                        let one = Decides::ALL.into_iter().find(|one| one.word() == word);
                        *area = one.unwrap_or(*area);
                    }
                }
                "speed-record" => options.records = value != "line",
                "hide-trees" => options.trees_aside = value == "yes",
                "weather" => {
                    let grade = value.parse().ok();
                    options.weather = grade.filter(|grade| *grade < WEATHER.len() as u32);
                }
                "night" => {
                    let night = value.parse().ok().filter(|night| *night <= 100);
                    options.night = night.unwrap_or(options.night);
                }
                "sounds" => {
                    let sounds = value.parse().ok().filter(|sounds| *sounds <= 100);
                    options.sounds = sounds.unwrap_or(options.sounds);
                }
                "speech" => {
                    let speech = value.parse().ok().filter(|speech| *speech <= 100);
                    options.speech = speech.unwrap_or(options.speech);
                }
                "music" => {
                    let music = value.parse().ok().filter(|music| *music <= 100);
                    options.music = music.unwrap_or(options.music);
                }
                "panel-size" => {
                    let size = value.parse().ok();
                    let size = size.filter(|size| Board::SIZES.contains(size));
                    options.size = size.unwrap_or(options.size);
                }
                _ => {}
            }
        }
        options
    }

    pub fn to_text(self) -> String {
        let lines = Lines::ALL.iter().find(|one| one.0 == self.lines);
        let speed = SPEEDS.iter().find(|one| one.0 == self.speed);
        let window = |opens: bool| if opens { "window" } else { "line" };
        format!(
            "event-lines {}\nspeed {}\nframe-times {}\npanel-size {}\nlight {}\nnight {}\nweather {}\nhide-trees {}\nmusic {}\nsounds {}\nspeech {}\nedge {}\nnew-locomotive {}\nnew-industry {}\nnew-recipes {}\nspeed-record {}\nyearly-ledger {}\nplan {}\nbot-asks {}\nbot-decides {}\nnew-together {}\nplay-with {}\n",
            lines.expect("one").1,
            speed.expect("one").1,
            if self.times { "yes" } else { "no" },
            self.size,
            // Noon under its name, as a program knows it that holds no other hour.
            match self.hour {
                None => "cycling".to_string(),
                Some(NOON) => "noon".to_string(),
                Some(hour) => hour.to_string(),
            },
            self.night,
            self.weather
                .map_or("cycling".to_string(), |grade| grade.to_string()),
            if self.trees_aside { "yes" } else { "no" },
            self.music,
            self.sounds,
            self.speech,
            if self.edge { "moves" } else { "still" },
            window(self.new_engines),
            window(self.new_industry),
            window(self.new_recipes),
            window(self.records),
            if self.yearly_ledger {
                "opens"
            } else {
                "stays-shut"
            },
            if self.plan_waits { "waits" } else { "stops" },
            self.asks.word(),
            self.decides.map(Decides::word).join(" "),
            window(self.new_together),
            if self.with_the_bot { "the-bot" } else { "nobody" }
        )
    }
}

/// The options beside the saves; nothing is kept where there is no folder for them.
#[derive(Debug, Clone, Default)]
pub struct Kept {
    file: Option<PathBuf>,
    last: Options,
}

impl Kept {
    pub fn beside(shelf: Option<&Shelf>) -> Kept {
        let file = shelf.map(|shelf| shelf.dir().join(FILE));
        let text = file.as_ref().and_then(|file| fs::read_to_string(file).ok());
        Kept {
            file,
            last: Options::from_text(&text.unwrap_or_default()),
        }
    }

    pub fn options(&self) -> Options {
        self.last
    }

    /// Keeps them if they are others. That they cannot be written is no failure of the game.
    pub fn keep(&mut self, options: Options) {
        if std::mem::replace(&mut self.last, options) == options {
            return;
        }
        let Some((file, dir)) = self
            .file
            .as_ref()
            .and_then(|file| Some((file, file.parent()?)))
        else {
            return;
        };
        let _ = fs::create_dir_all(dir).and_then(|()| fs::write(file, options.to_text()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_set_is_read_again_and_nonsense_changes_nothing() {
        let set = Options {
            lines: Lines::WithoutArrivals,
            times: true,
            speed: Speed::Fast,
            size: 125,
            hour: Some(22),
            night: 30,
            weather: Some(8),
            trees_aside: true,
            music: 30,
            edge: false,
            new_engines: false,
            new_together: true,
            with_the_bot: true,
            yearly_ledger: false,
            new_industry: false,
            new_recipes: false,
            records: false,
            plan_waits: true,
            asks: Asks::Medal,
            decides: [
                Decides::Me,
                Decides::Bot,
                Decides::Ask,
                Decides::Me,
                Decides::Bot,
                Decides::Me,
                Decides::Ask,
            ],
            sounds: 0,
            speech: 30,
        };
        assert_eq!(Options::from_text(&set.to_text()), set);
        assert_eq!(Options::from_text(""), Options::default());
        let odd =
            "speed warp\nevent-lines\nsomething else\nframe-times perhaps\nnight 101\nweather 9\nmusic 101\nedge perhaps\n";
        assert_eq!(Options::from_text(odd), Options::default());
    }

    #[test]
    fn each_choice_comes_round_and_the_speeds_have_ends() {
        let lines = Lines::default();
        assert_eq!(lines.next().next().next(), lines);
        assert_eq!(beside(Speed::Normal, 1), Speed::Fast);
        assert_eq!(beside(Speed::VeryFast, 1), Speed::VeryFast);
        assert_eq!(beside(Speed::VerySlow, -1), Speed::VerySlow);
    }
}
