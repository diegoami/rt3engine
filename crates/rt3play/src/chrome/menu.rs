//! The menu over a game that `Esc` opens (#701): to go on, what can be set, all shortcuts, and
//! the ways out. The game stands while it is open, and goes on as it was.

use raster2d::Frame;
use rt3ctl::player;

use super::*;
use crate::keys;
use crate::launch::{ANY_LOCOMOTIVE, BREAKDOWNS, NO_GROWTH};
use crate::options::{self, Options};
use crate::sounds::Told;

/// How wide the bot's page is.
const BOT_WIDE: f64 = 980.0;

/// Why a game of files that were named at the start stays with the player.
const ONLY_OPENED: &str = "This game was opened by its files. Open it from the start screen, and \
                           the bot can play on there.";

/// What the menu shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuPage {
    Main,
    Options,
    Sound,
    /// Which windows open by themselves.
    Windows,
    /// The rules of a sandbox.
    Sandbox,
    Shortcuts,
    /// The question whether to give up a game of the campaign.
    Resign,
    /// The question whether the bot shall play on, or why it cannot.
    Bot,
}

/// What its buttons do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuDo {
    /// Opens the menu, or another page of it.
    Show(MenuPage),
    GoOn,
    Save,
    /// Keeps the game as it is now under a name.
    SaveAs,
    /// Leaves for the start screen, whose list has the kept games and states.
    Load,
    /// Leaves the game for the start screen, or the program.
    Leave,
    /// Gives up a game of the campaign, and goes back to its page.
    Resign,
    /// Has the bot play beside the player, or not any more.
    Together,
    /// Hands the game to the bot, which plays on from there.
    LetTheBot,
    /// Goes back there from one that has ended.
    Campaign,
    Quit,
    Drawer,
    Times,
    Lines,
    /// Holds the light at noon, or lets it go by; an hour earlier, and one later.
    Light,
    Earlier,
    Later,
    Slower,
    Faster,
    Smaller,
    Larger,
    Weather,
    Trees,
    Edge,
    NewEngines,
    NewTogether,
    YearlyLedger,
    NewIndustry,
    NewRecipes,
    Records,
    PlanWaits,
    /// Opens the page on what the bot asks about.
    Deciding,
    AnyLocomotive,
    Breakdowns,
    NoGrowth,
    Darker,
    Brighter,
    Quieter,
    Louder,
    SoundsQuieter,
    SoundsLouder,
    SpeechQuieter,
    SpeechLouder,
    NextPiece,
    Silence,
}

/// What the window itself has to do, beyond the controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    Drawer,
    Times,
    NextPiece,
    Silence,
}

/// The state of the menu.
#[derive(Debug, Clone, Default)]
pub(super) struct Menu {
    pub(super) page: Option<MenuPage>,
    /// Whether the clock stood before.
    paused: bool,
    options: Options,
    /// Whether the graphics card draws the world.
    card: bool,
    sound: Told,
    wish: Option<Wish>,
    leaves: bool,
    /// Whether the game is of the campaign, and then whether it has ended.
    campaign: Option<bool>,
    /// What the campaign keeps of its map, once it has ended.
    medal: Option<String>,
    /// The player left it for the campaign, and whether they gave it up.
    left: Option<bool>,
    /// Why the bot cannot play on, as it was when that was asked.
    why_no_bot: Option<String>,
    /// The game was opened in a way that it cannot be handed over in.
    only_opened: bool,
    /// The player hands the game to the bot.
    hands: bool,
}

/// Everything of it that changes what is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct MenuShown {
    page: Option<MenuPage>,
    options: Options,
    card: bool,
    /// While its page is open.
    sound: Option<Told>,
}

/// A line of the options: what is set, and its buttons.
type Setting = (String, Vec<(MenuDo, String)>);

impl Chrome {
    pub(super) fn menu_shown(&self) -> MenuShown {
        MenuShown {
            page: self.menu.page,
            options: self.menu.options,
            card: self.menu.card,
            sound: (self.menu.page == Some(MenuPage::Sound)).then(|| self.menu.sound.clone()),
        }
    }

    pub fn menu_open(&self) -> bool {
        self.menu.page.is_some()
    }

    /// What is set. The window remembers it when it changes.
    pub fn options(&self) -> Options {
        self.menu.options
    }

    pub fn set_options(&mut self, options: Options) {
        self.menu.options = options;
        self.lay_again();
    }

    /// The size of the panels beside the one now, where the window has room for it.
    fn size_beside(&self, larger: bool) -> Option<u32> {
        let now = self.panel_size();
        let mut sizes = Board::SIZES.to_vec();
        if !larger {
            sizes.reverse();
        }
        let next = sizes.into_iter().skip_while(|size| *size != now).nth(1)?;
        Board::has_room(self.width, self.height, next).then_some(next)
    }

    /// Tells the menu who draws the world, and how fast the game goes.
    pub fn tell_menu(&mut self, card: bool, times: bool, speed: Speed) {
        self.menu.card = card;
        (self.menu.options.times, self.menu.options.speed) = (times, speed);
    }

    /// Tells the menu how the window's sound stands.
    pub fn tell_sound(&mut self, sound: Told) {
        self.menu.sound = sound;
    }

    /// What the window is to do, once.
    pub fn take_wish(&mut self) -> Option<Wish> {
        self.menu.wish.take()
    }

    /// Whether the player left the game for the start screen, and not the program.
    pub fn leaves_for_start(&self) -> bool {
        self.menu.leaves
    }

    /// Tells the menu whether the game is of the campaign, and then whether it has ended.
    pub fn tell_campaign(&mut self, ended: Option<bool>) {
        self.menu.campaign = ended;
    }

    /// What the campaign keeps of this map, for the sheet at the end: `gold, together`.
    pub fn tell_medal(&mut self, kept: Option<String>) {
        self.menu.medal = kept;
    }

    /// The same as the sheet says it.
    pub fn medal_words(&self) -> Option<String> {
        let kept = self.menu.medal.as_ref().filter(|_| self.leads_back())?;
        Some(format!("In the campaign: {kept}."))
    }

    /// Whether the player left the game for the campaign, and then whether they gave it up.
    pub fn leaves_for_the_campaign(&self) -> Option<bool> {
        self.menu.left
    }

    /// Whether the game is one of the campaign that goes on, and the player's own.
    pub(super) fn can_resign(&self) -> bool {
        self.menu.campaign == Some(false) && self.watching.is_none()
    }

    /// Whether the end of the game can lead back to the campaign.
    pub(super) fn leads_back(&self) -> bool {
        self.menu.campaign == Some(true) && self.watching.is_none()
    }

    pub(super) fn do_in_menu(
        &mut self,
        what: MenuDo,
        host: &mut SessionHost,
        clock: &mut SessionClock,
        now_ms: u64,
    ) {
        match what {
            MenuDo::Show(page) => {
                if page == MenuPage::Bot {
                    let why = player::why_not(host.session());
                    let only = self.menu.only_opened.then_some(ONLY_OPENED);
                    self.menu.why_no_bot = why.or(only).map(str::to_string);
                }
                if self.menu.page.replace(page).is_none() {
                    self.menu.paused = clock.paused();
                    clock.set_paused(true, now_ms);
                }
            }
            MenuDo::GoOn => {
                if self.menu.page.take().is_some() {
                    clock.set_paused(self.menu.paused, now_ms);
                }
            }
            MenuDo::Together => {
                self.do_in_menu(MenuDo::GoOn, host, clock, now_ms);
                self.who_wanted = Some(match self.together {
                    true => Who::Player,
                    false => Who::Together,
                });
            }
            MenuDo::LetTheBot => {
                self.do_in_menu(MenuDo::GoOn, host, clock, now_ms);
                self.menu.hands = true;
            }
            MenuDo::Save => {
                // It is said over the world, as a save by the file menu is.
                self.do_in_menu(MenuDo::GoOn, host, clock, now_ms);
                Control::Save.apply(host, clock, self, now_ms);
            }
            MenuDo::SaveAs => {
                // The game stands until the name is given, and goes on then as it was.
                self.menu.page = None;
                Control::Name(Named::State).apply(host, clock, self, now_ms);
            }
            MenuDo::Load | MenuDo::Leave | MenuDo::Resign | MenuDo::Campaign | MenuDo::Quit => {
                Control::Quit.apply(host, clock, self, now_ms);
                self.menu.leaves = self.quitting() && what != MenuDo::Quit;
                let back = self.menu.leaves && matches!(what, MenuDo::Resign | MenuDo::Campaign);
                self.menu.left = back.then_some(what == MenuDo::Resign);
                if !self.quitting() {
                    // It could not be kept, which the message bar says.
                    self.do_in_menu(MenuDo::GoOn, host, clock, now_ms);
                }
            }
            MenuDo::Drawer => self.menu.wish = Some(Wish::Drawer),
            MenuDo::Times => self.menu.wish = Some(Wish::Times),
            MenuDo::NextPiece => self.menu.wish = Some(Wish::NextPiece),
            MenuDo::Silence => self.menu.wish = Some(Wish::Silence),
            MenuDo::SoundsQuieter => {
                self.menu.options.sounds = self.menu.options.sounds.saturating_sub(10);
            }
            MenuDo::SoundsLouder => {
                self.menu.options.sounds = (self.menu.options.sounds + 10).min(100);
            }
            MenuDo::SpeechQuieter => {
                self.menu.options.speech = self.menu.options.speech.saturating_sub(10);
            }
            MenuDo::SpeechLouder => {
                self.menu.options.speech = (self.menu.options.speech + 10).min(100);
            }
            MenuDo::Quieter => {
                self.menu.options.music = self.menu.options.music.saturating_sub(10);
            }
            MenuDo::Louder => {
                self.menu.options.music = (self.menu.options.music + 10).min(100);
            }
            MenuDo::Lines => self.menu.options.lines = self.menu.options.lines.next(),
            MenuDo::Light => {
                let options = &mut self.menu.options;
                options.hour = match options.hour {
                    Some(_) => None,
                    None => Some(options::NOON),
                };
            }
            MenuDo::Earlier | MenuDo::Later => {
                let by = if what == MenuDo::Later { 1 } else { -1 };
                self.menu.options.hour = options::hour_beside(self.menu.options.hour, by);
            }
            MenuDo::Trees => {
                self.menu.options.trees_aside = !self.menu.options.trees_aside;
            }
            MenuDo::NewTogether => {
                self.menu.options.new_together = !self.menu.options.new_together;
            }
            MenuDo::NewEngines => {
                self.menu.options.new_engines = !self.menu.options.new_engines;
            }
            MenuDo::YearlyLedger => {
                self.menu.options.yearly_ledger = !self.menu.options.yearly_ledger;
            }
            MenuDo::NewIndustry => {
                self.menu.options.new_industry = !self.menu.options.new_industry;
            }
            MenuDo::Deciding => {
                self.do_in_menu(MenuDo::GoOn, host, clock, now_ms);
                self.open_deciding();
            }
            MenuDo::PlanWaits => {
                self.menu.options.plan_waits = !self.menu.options.plan_waits;
            }
            MenuDo::Records => {
                self.menu.options.records = !self.menu.options.records;
            }
            MenuDo::AnyLocomotive | MenuDo::Breakdowns | MenuDo::NoGrowth => {
                let Some(mut chosen) = host.session().sandbox() else {
                    return;
                };
                let one = match what {
                    MenuDo::AnyLocomotive => &mut chosen.any_locomotive,
                    MenuDo::Breakdowns => &mut chosen.breakdowns,
                    _ => &mut chosen.no_growth,
                };
                *one = !*one;
                // Where it cannot be kept the message bar says why.
                let _ = host.set_sandbox(chosen);
            }
            MenuDo::NewRecipes => {
                self.menu.options.new_recipes = !self.menu.options.new_recipes;
            }
            MenuDo::Edge => self.menu.options.edge = !self.menu.options.edge,
            MenuDo::Weather => {
                self.menu.options.weather = options::next_weather(self.menu.options.weather);
            }
            MenuDo::Darker => {
                self.menu.options.night = self.menu.options.night.saturating_sub(10);
            }
            MenuDo::Brighter => {
                self.menu.options.night = (self.menu.options.night + 10).min(100);
            }
            MenuDo::Smaller | MenuDo::Larger => {
                if let Some(size) = self.size_beside(what == MenuDo::Larger) {
                    self.menu.options.size = size;
                    self.lay_again();
                    let room = self.viewport();
                    host.resize(room.w as u32, room.h as u32);
                }
            }
            MenuDo::Slower | MenuDo::Faster => {
                let by = if what == MenuDo::Faster { 1 } else { -1 };
                clock.run(options::beside(clock.speed(), by), now_ms);
                clock.set_paused(true, now_ms);
            }
        }
    }

    /// The game goes on as it was before the menu was opened.
    pub(super) fn menu_done(&mut self, clock: &mut SessionClock, now_ms: u64) {
        clock.set_paused(self.menu.paused, now_ms);
    }

    /// What `Esc` does now: closes what stands in front, or opens the menu. `None` where it
    /// gives up what is being drawn, or where a question waits for its answer.
    pub(super) fn escape(&self) -> Option<Control> {
        if let Some(page) = self.menu.page {
            return Some(Control::Menu(match page {
                // The bar has a button for the bot's page too.
                MenuPage::Main | MenuPage::Bot => MenuDo::GoOn,
                _ => MenuDo::Show(MenuPage::Main),
            }));
        }
        if self.file {
            return Some(Control::CloseFile);
        }
        if self.briefing {
            return Some(Control::Start);
        }
        if self.news_sheet().is_some() {
            return (!self.asks()).then_some(Control::CloseNews);
        }
        if self.cargo_desk_rect().is_some() {
            return Some(Control::LeaveCargo);
        }
        if let (Some(_), deal) = self.wants_bank() {
            return Some(match deal {
                Some(_) => Control::LeaveAsking,
                None => Control::CloseBank,
            });
        }
        if self.deciding_page().is_some() {
            return Some(Control::Plan(PlanDo::Decided));
        }
        if self.plan_opens() {
            return Some(Control::Plan(PlanDo::Fold));
        }
        let sheets = [
            (self.result_open(), Control::Continue),
            (self.retire_rect().is_some(), Control::KeepTrain),
            (self.name_rect().is_some(), Control::LeaveName),
            (self.founding_rect().is_some(), Control::LeaveFounding),
            (self.novelty_rect().is_some(), Control::LeaveNew),
            (self.rights_rect().is_some(), Control::LeaveRights),
            (self.industry_rect().is_some(), Control::LeaveDeal),
            (self.take_rect().is_some(), Control::LeaveTake),
            (self.log_rect().is_some(), Control::Log),
        ];
        if let Some((_, close)) = sheets.into_iter().find(|(open, _)| *open) {
            return Some(close);
        }
        if self.drafts {
            return None;
        }
        // A list, a train's service or a tool gives way to the objective.
        if !self.bare() && self.showing() != Pane::Objective {
            return Some(Control::Tool(Tool::Select));
        }
        Some(Control::Menu(MenuDo::Show(MenuPage::Main)))
    }

    fn settings(&self) -> Vec<Setting> {
        let Options {
            lines,
            times,
            speed,
            hour,
            night,
            weather,
            trees_aside,
            edge,
            ..
        } = self.menu.options;
        // Between two buttons what is set stands with its name.
        let two = |less, more| vec![(less, "-".to_string()), (more, "+".to_string())];
        let size = self.panel_size();
        let largest = self.size_beside(true).is_none();
        let size = match (largest, size) {
            (true, size) if size < 150 => format!("{size} % (no larger fits)"),
            _ => format!("{size} %"),
        };
        let one = |act: MenuDo, words: &str| vec![(act, words.to_string())];
        let drawer = match self.menu.card {
            true => "The graphics card",
            false => "The processor",
        };
        let mut rows = vec![
            (
                "Who draws the world".to_string(),
                one(MenuDo::Drawer, drawer),
            ),
            (
                "How long a picture takes".to_string(),
                one(MenuDo::Times, if times { "Shown" } else { "Hidden" }),
            ),
            (
                format!("How fast the game goes: {}", options::speed_words(speed)),
                two(MenuDo::Slower, MenuDo::Faster),
            ),
            (
                format!("How large the panels are: {size}"),
                two(MenuDo::Smaller, MenuDo::Larger),
            ),
            (
                "Events told in the corner".to_string(),
                one(MenuDo::Lines, lines.words()),
            ),
            (
                format!("Time cycles: {}", options::light_words(hour)),
                vec![
                    (MenuDo::Earlier, "-".to_string()),
                    (
                        MenuDo::Light,
                        if hour.is_some() { "Cycle" } else { "Noon" }.to_string(),
                    ),
                    (MenuDo::Later, "+".to_string()),
                ],
            ),
            (
                "Weather cycles".to_string(),
                one(MenuDo::Weather, options::weather_words(weather)),
            ),
            (
                format!("Night extra brightness: {night} %"),
                two(MenuDo::Darker, MenuDo::Brighter),
            ),
            (
                "Trees while track is laid".to_string(),
                one(MenuDo::Trees, if trees_aside { "Hidden" } else { "Shown" }),
            ),
            (
                "The pointer at the window's edge".to_string(),
                one(
                    MenuDo::Edge,
                    if edge {
                        "Moves the view"
                    } else {
                        "Does nothing"
                    },
                ),
            ),
            (
                "Windows that open by themselves".to_string(),
                one(MenuDo::Show(MenuPage::Windows), "Choose"),
            ),
        ];
        // They are the player's to change, and not a watcher's.
        if self.railway.sandbox.is_some() && self.watching.is_none() {
            rows.push((
                "The rules of this sandbox".to_string(),
                one(MenuDo::Show(MenuPage::Sandbox), "Choose"),
            ));
        }
        rows
    }

    /// The lines of the page for the rules of a sandbox.
    fn sandbox_settings(&self) -> Vec<Setting> {
        let set = self.railway.sandbox.unwrap_or_default();
        let line = |what: &str, act: MenuDo, on: bool| {
            let words = if on { "Yes" } else { "No" };
            (what.to_string(), vec![(act, words.to_string())])
        };
        vec![
            line(ANY_LOCOMOTIVE, MenuDo::AnyLocomotive, set.any_locomotive),
            line(BREAKDOWNS, MenuDo::Breakdowns, set.breakdowns),
            line(NO_GROWTH, MenuDo::NoGrowth, set.no_growth),
        ]
    }

    /// The lines of the page for the windows that open by themselves.
    fn window_settings(&self) -> Vec<Setting> {
        let set = &self.menu.options;
        let line = |what: &str, act: MenuDo, opens: bool| {
            let words = if opens {
                "A window"
            } else {
                "A line in the corner"
            };
            (what.to_string(), vec![(act, words.to_string())])
        };
        let ledger = if set.yearly_ledger {
            "Opens"
        } else {
            "Stays shut"
        };
        let mut all = vec![
            (
                "The ledger as a year ends".to_string(),
                vec![(MenuDo::YearlyLedger, ledger.to_string())],
            ),
            line("A new locomotive", MenuDo::NewEngines, set.new_engines),
            line(
                "A new kind of industry",
                MenuDo::NewIndustry,
                set.new_industry,
            ),
            line(
                "Industry works otherwise",
                MenuDo::NewRecipes,
                set.new_recipes,
            ),
            line("A record of speed", MenuDo::Records, set.records),
            (
                "While the bot asks, the game".to_string(),
                vec![(
                    MenuDo::PlanWaits,
                    if set.plan_waits { "Goes on" } else { "Stops" }.to_string(),
                )],
            ),
        ];
        if self.together {
            all.push(line(
                "New things, with the bot",
                MenuDo::NewTogether,
                set.new_together,
            ));
            let words = self.deciding_label();
            all.push((
                "The bot beside you".to_string(),
                vec![(MenuDo::Deciding, words)],
            ));
        }
        all
    }

    /// The lines of the page for the sound. Those without buttons tell how it stands.
    fn sound_settings(&self) -> Vec<Setting> {
        let sound = &self.menu.sound;
        let one = |act: MenuDo, words: &str| vec![(act, words.to_string())];
        let loud = |percent: u32| match percent {
            0 => "off".to_string(),
            percent => format!("{percent} %"),
        };
        let (music, sounds) = (self.menu.options.music, self.menu.options.sounds);
        let piece = match &sound.piece {
            Some(piece) => format!("Now playing: {piece}"),
            None => "No music plays".to_string(),
        };
        let two = |less, more| vec![(less, "-".to_string()), (more, "+".to_string())];
        let mut rows = vec![
            (
                "All sound".to_string(),
                one(
                    MenuDo::Silence,
                    if sound.silenced { "Silent" } else { "On" },
                ),
            ),
            (
                format!("How loud the music is: {}", loud(music)),
                two(MenuDo::Quieter, MenuDo::Louder),
            ),
            (
                format!("How loud the sounds are: {}", loud(sounds)),
                two(MenuDo::SoundsQuieter, MenuDo::SoundsLouder),
            ),
            (
                format!(
                    "How loud the spoken words are: {}",
                    loud(self.menu.options.speech)
                ),
                two(MenuDo::SpeechQuieter, MenuDo::SpeechLouder),
            ),
            (piece, one(MenuDo::NextPiece, "The next piece")),
        ];
        rows.extend(sound.how.iter().map(|words| (words.clone(), Vec::new())));
        rows
    }

    /// The lines of a page of settings.
    fn settings_of(&self, page: MenuPage) -> Vec<Setting> {
        match page {
            MenuPage::Sound => self.sound_settings(),
            MenuPage::Windows => self.window_settings(),
            MenuPage::Sandbox => self.sandbox_settings(),
            _ => self.settings(),
        }
    }

    /// Whether the player hands the game to the bot, once.
    pub fn hands_to_the_bot(&mut self) -> bool {
        std::mem::take(&mut self.menu.hands)
    }

    /// Tells the menu that the game lies in no folder of the player's games.
    pub fn tell_only_opened(&mut self) {
        self.menu.only_opened = true;
    }

    /// Closes what stands open over the world, as one who presses `Esc` does.
    pub(crate) fn close_all(&mut self, host: &mut SessionHost) {
        let mut clock = SessionClock::new(1, false);
        for _ in 0..12 {
            match self.escape() {
                None | Some(Control::Menu(_)) => return,
                Some(close) => close.apply(host, &mut clock, self, 0),
            }
        }
    }

    /// What is said before the bot has the game, or why it cannot have it.
    fn words_of_the_bot(&self) -> Vec<String> {
        let mut words = Vec::new();
        if let Some(why) = &self.menu.why_no_bot {
            words.push(why.as_str());
        } else {
            words.push("It plays on from here with your money: it builds, buys and borrows.");
            words.push("You watch. \"Take over\" gives the game back to you at any time.");
            if self.menu.campaign.is_some() {
                words.push("The campaign will not count this game any more.");
            }
        }
        let room = self.art(BOT_WIDE) - 2 * self.art(40.0);
        let lines = words.into_iter();
        let lines = lines.flat_map(|line| self.skin.wrap(&self.board, Face::Body, line, room));
        lines.collect()
    }

    /// The buttons under it.
    fn answers(&self, page: MenuPage) -> Vec<(MenuDo, &'static str)> {
        match page {
            MenuPage::Bot if self.menu.why_no_bot.is_some() => vec![(MenuDo::GoOn, "Close")],
            MenuPage::Bot => vec![
                (MenuDo::LetTheBot, "Let the bot play"),
                (MenuDo::GoOn, "Play on yourself"),
            ],
            _ => vec![
                (MenuDo::Resign, "Resign"),
                (MenuDo::Show(MenuPage::Main), "Back"),
            ],
        }
    }

    /// What is said on a page that asks something.
    fn words_of(&self, page: MenuPage) -> Vec<String> {
        match page {
            MenuPage::Bot => self.words_of_the_bot(),
            _ => self.words_of_resigning().map(str::to_string).to_vec(),
        }
    }

    /// What is said before a game of the campaign is given up.
    fn words_of_resigning(&self) -> [&'static str; 2] {
        [
            "The campaign counts it as lost, until you do better.",
            "The game itself is kept, and you can go on with it.",
        ]
    }

    fn row_height(&self) -> i64 {
        self.skin.line(&self.board, Face::Body) + self.art(14.0)
    }

    fn menu_title(&self, page: MenuPage) -> &'static str {
        match page {
            MenuPage::Bot if self.menu.why_no_bot.is_some() => "The bot cannot play this game",
            MenuPage::Bot => "Let the bot play?",
            MenuPage::Main => "The game waits",
            MenuPage::Options => "Options",
            MenuPage::Sound => "Sound",
            MenuPage::Windows => "Windows that open by themselves",
            MenuPage::Sandbox => "The rules of this sandbox",
            MenuPage::Shortcuts => "Shortcuts",
            MenuPage::Resign => "Resign this scenario?",
        }
    }

    fn entries(&self) -> Vec<(MenuDo, &'static str)> {
        let mut entries = vec![
            (MenuDo::GoOn, "Go on"),
            (MenuDo::Show(MenuPage::Options), "Options"),
            (MenuDo::Show(MenuPage::Sound), "Sound"),
            (MenuDo::Show(MenuPage::Shortcuts), "Shortcuts"),
            (MenuDo::Save, "Save"),
            (MenuDo::SaveAs, "Save as"),
            (MenuDo::Load, "Load"),
            (MenuDo::Leave, "Leave to the start screen"),
            (MenuDo::Quit, "Quit"),
        ];
        if let Some(ended) = self.menu.campaign.filter(|_| self.watching.is_none()) {
            let back = match ended {
                true => (MenuDo::Campaign, "Back to the campaign"),
                false => (MenuDo::Show(MenuPage::Resign), "Resign this scenario"),
            };
            entries.insert(entries.len() - 1, back);
        }
        if self.watching.is_none() {
            entries.insert(1, (MenuDo::Show(MenuPage::Bot), "Let the bot play"));
            if self.partner {
                let words = match self.together {
                    true => "Play alone",
                    false => "Play together with the bot",
                };
                entries.insert(1, (MenuDo::Together, words));
            }
        }
        // A game that is watched is not the watcher's to save.
        let of_player = [MenuDo::Save, MenuDo::SaveAs, MenuDo::Load];
        entries.retain(|(what, _)| self.watching.is_none() || !of_player.contains(what));
        entries
    }

    /// How far a shortcut stands under the one before it: nearer where the list is long for the
    /// window.
    fn shortcut_step(&self) -> i64 {
        let list = keys::list(self.watching.is_some()).len() as i64;
        let line = self.skin.line(&self.board, Face::Body);
        let title = self.skin.line(&self.board, Face::Large) + self.art(30.0);
        let rest = title + self.art(10.0) + self.row_height() + self.art(20.0);
        let room = (i64::from(self.height) - rest) / list.max(1);
        (line + self.art(3.0)).min(room.max(line))
    }

    /// The menu, in the middle of the window.
    pub fn menu_rect(&self) -> Option<Rect> {
        let page = self.menu.page?;
        let (w, rows) = match page {
            MenuPage::Main => (560.0, self.entries().len()),
            MenuPage::Options | MenuPage::Sound | MenuPage::Windows | MenuPage::Sandbox => {
                (1_080.0, self.settings_of(page).len() + 1)
            }
            MenuPage::Shortcuts => (1_060.0, 0),
            MenuPage::Resign => (760.0, self.words_of(page).len() + 1),
            MenuPage::Bot => (BOT_WIDE, self.words_of(page).len() + 1),
        };
        let title = self.skin.line(&self.board, Face::Large) + self.art(30.0);
        let foot = self.art(20.0);
        let inner = match page {
            MenuPage::Shortcuts => {
                let list = keys::list(self.watching.is_some()).len() as i64;
                list * self.shortcut_step() + self.art(10.0) + self.row_height()
            }
            _ => rows as i64 * (self.row_height() + self.art(8.0)),
        };
        let (w, h) = (self.art(w), title + inner + foot);
        let (width, height) = (i64::from(self.width), i64::from(self.height));
        let w = w.min(width - 2);
        Some(Rect {
            x: (width - w) / 2,
            y: ((height - h) / 2).max(0),
            w,
            h,
        })
    }

    fn menu_top(&self, menu: Rect) -> i64 {
        menu.y + self.skin.line(&self.board, Face::Large) + self.art(30.0)
    }

    pub(super) fn menu_buttons(&self) -> Vec<Placed> {
        let (Some(menu), Some(page)) = (self.menu_rect(), self.menu.page) else {
            return Vec::new();
        };
        let (h, gap, pad) = (self.row_height(), self.art(8.0), self.art(40.0));
        let mut y = self.menu_top(menu);
        let mut placed = Vec::new();
        let wide = Rect {
            x: menu.x + pad,
            y,
            w: menu.w - 2 * pad,
            h,
        };
        match page {
            MenuPage::Main => {
                for (what, words) in self.entries() {
                    placed.push(Placed {
                        control: Control::Menu(what),
                        rect: Rect { y, ..wide },
                        label: words.to_string(),
                    });
                    y += h + gap;
                }
                return placed;
            }
            MenuPage::Options | MenuPage::Sound | MenuPage::Windows | MenuPage::Sandbox => {
                // The values stand under each other, at the right.
                let value = self.art(370.0);
                let x = wide.right() - value;
                for (_, buttons) in self.settings_of(page) {
                    if buttons.is_empty() {
                        y += h + gap;
                        continue;
                    }
                    let each = (value - gap * (buttons.len() as i64 - 1)) / buttons.len() as i64;
                    for (place, (what, words)) in buttons.into_iter().enumerate() {
                        placed.push(Placed {
                            control: Control::Menu(what),
                            rect: Rect {
                                x: x + place as i64 * (each + gap),
                                y,
                                w: each,
                                h,
                            },
                            label: words,
                        });
                    }
                    y += h + gap;
                }
            }
            MenuPage::Shortcuts => y = menu.bottom() - self.art(20.0) - h,
            MenuPage::Resign | MenuPage::Bot => {
                y += self.words_of(page).len() as i64 * (h + gap);
                let answers = self.answers(page);
                let count = answers.len() as i64;
                let each = (wide.w - gap * (count - 1)) / count;
                for (place, (what, words)) in answers.into_iter().enumerate() {
                    placed.push(Placed {
                        control: Control::Menu(what),
                        rect: Rect {
                            x: wide.x + place as i64 * (each + gap),
                            y,
                            w: each,
                            h,
                        },
                        label: words.to_string(),
                    });
                }
                return placed;
            }
        }
        let back = self.art(240.0);
        placed.push(Placed {
            control: Control::Menu(MenuDo::Show(MenuPage::Main)),
            rect: Rect {
                x: menu.x + (menu.w - back) / 2,
                y,
                w: back,
                h,
            },
            label: "Back".to_string(),
        });
        placed
    }

    pub(super) fn draw_menu(&self, frame: &mut Frame, state: &ChromeState) {
        let (Some(menu), Some(page)) = (self.menu_rect(), self.menu.page) else {
            return;
        };
        let all = Rect {
            x: 0,
            y: 0,
            w: i64::from(self.width),
            h: i64::from(self.height),
        };
        paint::dim(frame, all);
        paint::fill(frame, menu, paint::FELT);
        paint::edge(frame, menu, paint::BRASS);
        let title = Rect {
            y: menu.y + self.art(14.0),
            h: self.skin.line(&self.board, Face::Large),
            ..menu
        };
        let words = self.menu_title(page);
        self.centred(frame, Face::Large, words, title, paint::NOTE);
        let (h, gap, pad) = (self.row_height(), self.art(8.0), self.art(40.0));
        let step = self.skin.line(&self.board, Face::Body);
        let mut y = self.menu_top(menu);
        let mut write = |words: &str, x: i64, y: i64, ink| {
            let end = menu.right() - self.art(10.0);
            self.skin
                .write(frame, &self.board, Face::Body, words, (x, y), ink, end);
        };
        match page {
            MenuPage::Main => {}
            MenuPage::Resign | MenuPage::Bot => {
                for words in self.words_of(page) {
                    write(&words, menu.x + pad, y + (h - step) / 2, paint::INK);
                    y += h + gap;
                }
            }
            MenuPage::Options | MenuPage::Sound | MenuPage::Windows | MenuPage::Sandbox => {
                for (words, _) in self.settings_of(page) {
                    write(&words, menu.x + pad, y + (h - step) / 2, paint::INK);
                    y += h + gap;
                }
            }
            MenuPage::Shortcuts => {
                let does = menu.x + pad + self.art(190.0);
                for [name, words] in keys::list(self.watching.is_some()) {
                    write(name, menu.x + pad, y, paint::NOTE);
                    write(words, does, y, paint::INK);
                    y += self.shortcut_step();
                }
            }
        }
        for placed in self.menu_buttons() {
            self.draw_control(frame, &placed, state);
        }
    }
}
