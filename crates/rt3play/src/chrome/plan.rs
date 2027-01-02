//! The plan of the month (#776): what the bot proposes to one who plays together with it, in a
//! panel at the right of the world. Each option is a row, so that what they cost and earn stands
//! under each other; the one in hand is opened as a card.
//!
//! `together.rs` fills it; the design is `docs/evidence/plan-of-the-month-design-v1.md`.

use raster2d::{Frame, Rgb};

use super::bars::{Bar, Roll};
use super::paint::{self, Look, INK, MUTED, NOTE, PAID, WOOD_EDGE};
use crate::keys::PlanKey;
use crate::options::{Asks, Decides};

use super::{Chrome, Control, Placed, Rect};
use crate::skin::Face;

/// How wide the panel is at the most, in pixels of the art.
const WIDE: f64 = 750.0;

/// What is to be decided, one at a time.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlanView {
    /// `March 1851`.
    pub when: String,
    /// What is asked, and what there is for it.
    pub ask: String,
    /// The how-manieth this month.
    pub nth: usize,
    /// The money there is, which is the most that all of this month can cost.
    pub cash: String,
    /// The first month in which it may come again after a No.
    pub no_until: Option<String>,
    /// A word on the choices as a whole, such as what is not among them.
    pub note: String,
    /// Others are still being looked for.
    pub more: bool,
    pub options: Vec<PlanOption>,
}

/// Besides waiting so many choices come at the most.
const MOST: usize = 4;

impl PlanView {
    /// The number of an option, which it keeps when others come: waiting has none but 0, and
    /// stands last.
    pub fn number(&self, nth: usize) -> usize {
        let before = self.options.iter().take(nth).filter(|one| !one.waits);
        match self.options.get(nth).is_some_and(|one| one.waits) {
            true => 0,
            false => before.count() + 1,
        }
    }

    /// The options in the order they stand in.
    fn in_order(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.options.len()).collect();
        all.sort_by_key(|nth| self.options[*nth].waits);
        all
    }
}

/// One way to decide it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlanOption {
    pub what: String,
    /// The same in full, which the card says where the row has no room for it.
    pub full: String,
    /// Where it is several things, a line for each.
    pub lines: Vec<String>,
    /// It is to wait.
    pub waits: bool,
    /// What is said of it first: whether it is all of the month's money, or this alone.
    pub lead: String,
    /// Its figures are being reckoned anew.
    pub reckons: bool,
    /// It answers a question of the map.
    pub answers: bool,
    /// What it costs, should earn a year, and in how long that pays for it. None for waiting.
    pub figures: Option<[String; 3]>,
    /// The same as it was before it was changed.
    pub before: Option<[String; 3]>,
    /// It is paid back late, or not before the game is decided, and that in words.
    pub late: bool,
    pub late_why: String,
    /// What it does for the medal.
    pub medal: String,
    pub why: String,
    /// The bot would take this one.
    pub of_the_bot: bool,
    /// Its train, where it has one: the locomotive, what it is called, what its cars carry, and
    /// how many such trains.
    pub train: Option<(String, String, Vec<String>, usize)>,
    /// The building that it buys or builds: its model, and what it is called.
    pub building: Option<[String; 2]>,
    /// What of it can be changed, and how that is now.
    pub knobs: Vec<[String; 2]>,
}

/// What a click in it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanDo {
    /// Takes an option in hand, by its place.
    Show(usize),
    Take,
    Change,
    /// Turns one of its knobs back or on.
    Less(usize),
    More(usize),
    /// Goes on in the lines of the one in hand.
    Scroll(i32),
    None,
    Myself,
    TakeAll,
    GoOn,
    /// Opens the list of what the bot did by itself, and closes it.
    Did,
    /// Opens the page on what the bot asks about, and turns to its other page.
    Deciding,
    /// Has it ask about so much.
    About(Asks),
    /// Says who decides in an area, by its place.
    Decide(usize, Decides),
    /// Closes that page.
    Decided,
    /// Waits no longer for what it thinks: the player plays this month without it.
    Without,
    /// Makes the panel a strip, and the strip a panel.
    Fold,
}

/// Who plays: the three ways stand beside each other in the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Player,
    Together,
}

/// How it is looked at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct PlanDesk {
    pub open: usize,
    /// When the buttons stood elsewhere last: a click just then was meant for another.
    pub moved: Option<u64>,
    /// The first line of it that shows.
    pub first: usize,
    pub changing: bool,
    pub folded: bool,
    /// The bot thinks: nothing can be answered until it has done so.
    pub thinks: bool,
    /// For how many seconds it has, once that is long, and whether one can play on without it.
    long: Option<(u64, bool)>,
    /// What it did by itself is listed.
    pub lists: bool,
    /// All of this month was asked for once: the next click does it.
    pub sure: bool,
    /// The player builds this one themselves, and the bot waits.
    pub mine: bool,
    /// The player took an option in hand, so that Enter takes it.
    pub chosen: bool,
}

/// A line of words, its ink and where it stands.
type Told = (String, Rgb, i64);

/// Where everything of the panel stands.
struct Parts {
    panel: Rect,
    ask: Vec<(String, i64)>,
    /// The line over the figures.
    heads: i64,
    rows: Vec<Rect>,
    card: Rect,
    /// The lines of the card's words.
    words: Vec<Told>,
    picture: Option<Rect>,
    buttons: Vec<Placed>,
    /// Beside the lines of the one in hand, where they are too many.
    bar: Option<Bar>,
    /// Its words have hardly any room.
    cramped: bool,
}

/// So many lines of the words on the one in hand show at the least, and at the most.
const SHOWN: [usize; 2] = [4, 9];

/// A name has so many lines at the most: of two things in a small window it needs them.
const NAMED: usize = 3;

impl Chrome {
    /// Shows what is to be decided, or nothing any more. The bot's own choice is in hand.
    pub fn set_plan(&mut self, plan: Option<PlanView>) {
        let own = plan.as_ref().and_then(|plan| {
            let mut all = plan.options.iter();
            all.position(|one| one.of_the_bot)
        });
        self.plan_desk = PlanDesk {
            open: own.unwrap_or(0),
            // While the game goes on the panel does not stand in its way.
            folded: self.options().plan_waits,
            ..PlanDesk::default()
        };
        self.plan = plan;
        self.plan_answer = None;
        // What the clock said last does not belong to a question.
        let of_the_clock = |words: &str| words == "Paused" || words.starts_with("Running");
        if self.banner().is_some_and(of_the_clock) {
            self.banner = None;
        }
    }

    /// The names that have no room in their rows, for a test.
    pub fn names_cut(&self) -> Vec<String> {
        let (Some(parts), Some(plan)) = (self.plan_parts(), &self.plan) else {
            return Vec::new();
        };
        let rows = plan.options.iter().zip(&parts.rows);
        let cut =
            rows.filter(|(one, row)| row.h > 0 && !one.answers && self.name_is_cut(one, **row));
        cut.map(|(one, _)| one.what.clone()).collect()
    }

    /// The same decision with other figures: what is in hand stays there.
    pub fn renew_plan(&mut self, plan: PlanView, now_ms: u64) {
        let take = |chrome: &Chrome| chrome.rect_of(Control::Plan(PlanDo::Take));
        let was = take(self);
        self.plan = Some(plan);
        if take(self) != was {
            self.plan_desk.moved = Some(now_ms);
        }
    }

    /// Tells the window that the player and the bot play together.
    pub fn play_together(&mut self, together: bool) {
        if self.together && !together {
            (self.plan, self.plan_answer) = (None, None);
            self.plan_desk = PlanDesk::default();
            self.plan_did.clear();
            self.deciding = None;
            self.bot_looked = None;
            self.without = false;
            self.ask_again();
        }
        self.together = together;
    }

    /// Tells the window which month the bot beside the player has looked at last.
    pub fn bot_looked_at(&mut self, month: Option<u32>) {
        self.bot_looked = month;
    }

    /// Whether the bot beside the player has not looked at this month yet.
    pub(crate) fn bot_has_to_look(&self, month: u32) -> bool {
        self.bot_looked.is_some_and(|looked| looked != month)
    }

    /// Tells the window whether the bot can play along here, for the buttons that say who plays.
    pub fn tell_partner(&mut self, can: bool) {
        self.partner = can;
    }

    /// The bot beside the player is there no more: it is as if they had said that they play alone.
    pub(crate) fn plays_on_alone(&mut self) {
        self.who_wanted = Some(Who::Player);
    }

    /// Who is to play from now on, once the player has said so.
    pub fn take_who(&mut self) -> Option<Who> {
        self.who_wanted.take()
    }

    pub fn plays_together(&self) -> bool {
        self.together
    }

    /// What the bot did by itself this month, the oldest first.
    pub fn bot_did(&mut self, did: &[String]) {
        if self.plan_did != did {
            self.plan_did = did.to_vec();
        }
    }

    /// What the player answered, once.
    pub fn take_plan_answer(&mut self) -> Option<PlanDo> {
        self.plan_answer.take()
    }

    /// What is asked now.
    pub fn plan(&self) -> Option<&PlanView> {
        self.plan.as_ref()
    }

    /// The option in hand, which an answer is about.
    pub fn plan_in_hand(&self) -> Option<usize> {
        self.plan.as_ref().map(|_| self.plan_desk.open)
    }

    /// The player builds: the panel gives way, and the bot waits.
    pub fn player_builds(&mut self) {
        self.plan_desk.mine = true;
    }

    /// Whether the bot thinks, looks for other ways, or reckons one anew.
    pub(super) fn bot_is_busy(&self) -> bool {
        let plan = self.plan.as_ref();
        let more = plan.is_some_and(|plan| plan.more || plan.options.iter().any(|one| one.reckons));
        self.plan_desk.thinks || more
    }

    /// Whether the map asks: the bot weighs none of the answers.
    fn map_asks(&self) -> bool {
        let plan = self.plan.as_ref();
        plan.is_some_and(|plan| plan.options.iter().any(|one| one.answers))
    }

    /// Whether nothing is in hand yet: an answer to the map is chosen by the player alone.
    fn nothing_chosen(&self) -> bool {
        !self.plan_desk.chosen && self.map_asks()
    }

    /// Whether the clock stands for it.
    pub(super) fn plan_holds_the_clock(&self) -> bool {
        let asks = self.plan.is_some() && !self.options().plan_waits;
        asks || self.plan_desk.thinks
    }

    /// Whether the player reads something first, so that the bot does not ask yet.
    pub fn waits_for_the_player(&self) -> bool {
        self.briefing
            || self.news_sheet().is_some()
            || self.novelty_rect().is_some()
            || self.founding.is_some()
            || self.result_open()
    }

    /// Whether the panel itself is open.
    pub(super) fn plan_opens(&self) -> bool {
        let open = !self.plan_desk.folded && !self.plan_desk.mine && !self.bare();
        self.plan.is_some() && open && self.deciding.is_none()
    }

    /// The option with this number, while the panel is open.
    pub(super) fn plan_numbered(&self, number: usize) -> Option<usize> {
        let plan = self.plan.as_ref().filter(|_| self.plan_opens())?;
        (0..plan.options.len()).find(|nth| plan.number(*nth) == number)
    }

    /// What a key does in it.
    pub(super) fn plan_key(&self, key: PlanKey) -> Option<PlanDo> {
        let open = self.plan_opens();
        let knobs = self.plan.as_ref().and_then(|plan| {
            let one = plan.options.get(self.plan_desk.open)?;
            Some(!one.knobs.is_empty())
        });
        match key {
            PlanKey::GoOn => self.plan_desk.mine.then_some(PlanDo::GoOn),
            PlanKey::None => open.then_some(PlanDo::None),
            PlanKey::Myself => open.then_some(PlanDo::Myself),
            PlanKey::Change => (open && knobs == Some(true)).then_some(PlanDo::Change),
        }
    }

    /// What Enter does in it: it takes what the player has chosen. Before that it only frames
    /// the button, for it may have been meant for something else as the panel opened.
    pub(super) fn plan_enter(&self) -> Option<PlanDo> {
        let open = self.plan_opens() && !self.drafts;
        if self.nothing_chosen() {
            return None;
        }
        let does = match self.plan_desk.chosen {
            true => PlanDo::Take,
            false => PlanDo::Show(self.plan_desk.open),
        };
        open.then_some(does)
    }

    /// The part of the world's picture that the panel and the small map leave free.
    pub fn beside_the_plan(&self) -> [f64; 4] {
        let v = self.viewport;
        let end = self.plan_rect().map_or(v.right(), |panel| panel.x);
        let (wide, high) = (v.w as f64, v.h as f64);
        let x = wide * 0.06;
        // Under the messages at the top left.
        [x, high * 0.15, (end - v.x) as f64 - 2.0 * x, high * 0.43]
    }

    /// The option in hand, for what is drawn on the map.
    pub fn planned(&self) -> Option<usize> {
        self.plan.as_ref()?;
        Some(match self.hover {
            // The one under the pointer is looked at before it is taken in hand.
            Some(Control::Plan(PlanDo::Show(nth))) => nth,
            _ if self.nothing_chosen() => return None,
            _ => self.plan_desk.open,
        })
    }

    /// Says that the bot thinks, or that it has done so. `long` is for how many seconds, once it is
    /// worth a word, and whether one can play on without it: then a strip says it.
    pub fn bot_thinks(&mut self, thinks: bool, long: Option<(u64, bool)>) {
        self.plan_desk.thinks = thinks;
        self.plan_desk.long = long.filter(|_| thinks);
    }

    /// The player plays this month without the bot, or has it beside them again. Meanwhile they
    /// answer what the map asks.
    pub fn plays_without(&mut self, without: bool) {
        if without && !self.without {
            self.ask_again();
        }
        self.without = without;
    }

    /// How long a No holds.
    pub(super) fn plan_told(&self, what: PlanDo) -> Option<(String, String)> {
        let until = self.plan.as_ref()?.no_until.as_ref()?;
        (what == PlanDo::None).then(|| {
            let words =
                format!("The bot thinks on without them, and not again before {until}. (X)");
            ("No to all of these".to_string(), words)
        })
    }

    /// What to do next while the bot asks.
    pub(super) fn plan_hint(&self) -> Option<String> {
        self.plan.as_ref().filter(|_| !self.plan_desk.mine)?;
        Some(match self.map_asks() {
            true => "The map asks. The answer is yours.".to_string(),
            false => "The bot asks. Take one of these, or play yourself.".to_string(),
        })
    }

    /// The same while it asks nothing: what somebody who plays alone is advised to do is the
    /// bot's, and would send the player after it.
    pub(super) fn together_hint(&self, paused: bool) -> Option<String> {
        let beside = self.together && !self.without && !self.plan_desk.mine;
        let words = match paused {
            true => "Next: start the clock. Click a lamp, or press P.",
            false => "The bot sees to the trains, and asks you when something large comes.",
        };
        beside.then(|| words.to_string())
    }

    /// Does what can be done here; the rest is for who asks.
    pub(super) fn do_in_plan(&mut self, what: PlanDo, now_ms: u64) {
        const MEANT: u64 = 500;
        let moved = self.plan_desk.moved;
        let just = moved.is_some_and(|moved| now_ms.saturating_sub(moved) < MEANT);
        if just && matches!(what, PlanDo::Take | PlanDo::None | PlanDo::TakeAll) {
            return;
        }
        match what {
            PlanDo::Deciding => return self.turn_deciding(),
            PlanDo::Decided => {
                self.deciding = None;
                return;
            }
            PlanDo::About(_) | PlanDo::Decide(..) => {
                let mut options = self.options();
                match what {
                    PlanDo::About(asks) => options.asks = asks,
                    PlanDo::Decide(area, who) => options.decides[area] = who,
                    _ => {}
                }
                return self.set_options(options);
            }
            _ => {}
        }
        if what == PlanDo::Take && self.nothing_chosen() {
            return;
        }
        let desk = &mut self.plan_desk;
        // What nobody has seen is not paid by one click.
        let sure = std::mem::replace(&mut desk.sure, what == PlanDo::TakeAll);
        if what == PlanDo::TakeAll && !sure {
            return;
        }
        match what {
            PlanDo::Show(nth) => {
                if nth != desk.open {
                    desk.first = 0;
                }
                (desk.open, desk.chosen, desk.changing) = (nth, true, false);
            }
            PlanDo::Change => desk.changing = !desk.changing,
            PlanDo::Fold => (desk.folded, desk.mine) = (!desk.folded && !desk.mine, false),
            PlanDo::Did => desk.lists = !desk.lists,
            PlanDo::Scroll(by) => {
                let bar = self.plan_bar();
                let last = bar.map_or(0, |bar| bar.all - bar.shown);
                let first = self.plan_desk.first.min(last);
                self.plan_desk.first = first.saturating_add_signed(by as isize).min(last);
            }
            PlanDo::Without => {}
            _ if desk.thinks => return,
            PlanDo::Myself => desk.mine = true,
            _ => {}
        }
        let answers = !matches!(
            what,
            PlanDo::Show(_) | PlanDo::Change | PlanDo::Fold | PlanDo::Did | PlanDo::Scroll(_)
        );
        if answers {
            self.plan_answer = Some(what);
        }
    }

    /// The bar beside the lines of the one in hand.
    pub(super) fn plan_bar(&self) -> Option<Bar> {
        self.plan_parts().filter(|_| self.deciding.is_none())?.bar
    }

    pub(super) fn plan_rolls_to(&mut self, first: usize) {
        self.plan_desk.first = first;
    }

    /// The panel, or its strip.
    pub fn plan_rect(&self) -> Option<Rect> {
        match self.deciding_page() {
            Some(page) => Some(page.panel),
            None => self.plan_parts().map(|parts| parts.panel),
        }
    }

    /// Where everything stands. Where the window has no room for the picture too it is left out.
    fn plan_parts(&self) -> Option<Parts> {
        let parts = self.plan_parts_with(true)?;
        match parts.cramped {
            true => self.plan_parts_with(false),
            false => Some(parts),
        }
    }

    fn plan_parts_with(&self, pictured: bool) -> Option<Parts> {
        if self.bare() {
            return None;
        }
        let Some(plan) = self.plan.as_ref() else {
            let desk = self.plan_desk;
            return match (desk.thinks, desk.long) {
                // The log stands where it would.
                (true, Some(long)) => (!self.log_open()).then(|| self.thinking(long)),
                // What is soon over needs no word.
                (true, None) => None,
                (false, _) => self.did_alone(),
            };
        };
        let v = self.viewport;
        let (pad, gap) = (self.art(14.0), self.art(8.0));
        let line = self.skin.line(&self.board, Face::Body);
        let h = line + self.art(10.0);
        let wide = |label: &str| self.brass_width(label, h);
        let button = |what, label: &str, x, y| Placed {
            control: Control::Plan(what),
            rect: Rect {
                x,
                y,
                w: wide(label),
                h,
            },
            label: label.to_string(),
        };
        let bottom = match self.folds() {
            true => v.bottom() - pad,
            false => self.pane().y - self.art(56.0),
        };
        if self.plan_desk.mine {
            // The tool is in hand, and the map is free for it.
            let y = v.y + pad;
            let on = button(PlanDo::GoOn, "Go on", 0, y);
            let back = button(PlanDo::Fold, "Back to the plan", 0, y);
            let own = Rect {
                x: v.right() - pad - on.rect.w,
                ..on.rect
            };
            let other = Rect {
                x: own.x - gap - back.rect.w,
                ..back.rect
            };
            let one = plan.options.get(self.plan_desk.open)?;
            let words = format!("You build {}. The bot waits.", one.what);
            let w = self.skin.width(&self.board, Face::Body, &words) + 2 * pad;
            let w = w.max(own.right() - other.x).min(v.w / 2);
            let under = own.bottom() + gap;
            return Some(Parts {
                panel: Rect {
                    x: own.right() - w,
                    w,
                    h: under + line + gap - own.y,
                    ..own
                },
                ask: Vec::new(),
                heads: 0,
                rows: Vec::new(),
                card: Rect {
                    x: own.right() - w,
                    y: under,
                    w,
                    h: line + gap,
                },
                words: vec![(words, NOTE, under + gap / 2)],
                picture: None,
                buttons: vec![
                    Placed { rect: own, ..on },
                    Placed {
                        rect: other,
                        ..back
                    },
                ],
                bar: None,
                cramped: false,
            });
        }
        if self.plan_desk.folded {
            let words = format!("{} to decide", plan.options.len().min(1));
            let open = button(
                PlanDo::Fold,
                &format!("{}: {words}", plan.when),
                0,
                v.y + pad,
            );
            let rect = Rect {
                x: v.right() - pad - open.rect.w,
                ..open.rect
            };
            return Some(Parts {
                panel: rect,
                ask: Vec::new(),
                heads: 0,
                rows: Vec::new(),
                card: rect,
                words: Vec::new(),
                picture: None,
                buttons: vec![Placed { rect, ..open }],
                bar: None,
                cramped: false,
            });
        }
        let w = self.art(WIDE).min(v.w * 46 / 100);
        let panel = Rect {
            x: v.right() - pad - w,
            y: v.y + pad,
            w,
            h: 0,
        };
        let inner = w - 2 * pad;
        let left = panel.x + pad;
        let mut buttons = Vec::new();
        let fold = button(PlanDo::Fold, "Look at the map", 0, panel.y + pad / 2);
        buttons.push(Placed {
            rect: Rect {
                x: panel.right() - pad - fold.rect.w,
                ..fold.rect
            },
            ..fold
        });
        let mut y = panel.y + pad / 2 + h + gap / 2;
        let mut ask = Vec::new();
        for words in self.skin.wrap(&self.board, Face::Body, &plan.ask, inner) {
            ask.push((words, y));
            y += line;
        }
        let heads = y + gap / 2;
        // A question of the map has answers without figures, which may be long.
        let asks = plan.options.iter().any(|one| one.answers);
        y = if asks { heads } else { heads + line };
        let (mut rows_of, mut coming) = (vec![panel; plan.options.len()], None);
        for nth in plan.in_order() {
            let one = &plan.options[nth];
            // Those that are still to come have their room, so that no button moves.
            let missing = MOST.saturating_sub(plan.options.iter().filter(|one| !one.waits).count());
            if one.waits && plan.more && !self.plan_desk.changing {
                coming = Some(y + self.art(4.0));
                y += missing as i64 * (line + self.art(8.0));
            }
            // While one is changed it stands alone: its knobs need the room.
            if self.plan_desk.changing && nth != self.plan_desk.open {
                rows_of[nth] = Rect {
                    x: panel.x,
                    y,
                    w: 0,
                    h: 0,
                };
                continue;
            }
            let whole = Rect {
                x: panel.x + pad / 2,
                y,
                w: w - pad,
                h: line,
            };
            let lines = match asks {
                true => self.lines_of_answer(one, w - pad).len() as i64,
                false => self.lines_of_name(one, whole).len() as i64,
            };
            let row = Rect {
                x: panel.x + pad / 2,
                y,
                w: w - pad,
                h: lines * line + self.art(8.0),
            };
            buttons.push(Placed {
                control: Control::Plan(PlanDo::Show(nth)),
                rect: row,
                label: String::new(),
            });
            y = row.bottom();
            rows_of[nth] = row;
        }
        let rows = rows_of;
        let one = plan.options.get(self.plan_desk.open)?;
        let mut words: Vec<Told> = Vec::new();
        if let Some(y) = coming {
            words.push(("    more coming...".to_string(), MUTED, y));
        }
        if !plan.note.is_empty() && !self.plan_desk.changing {
            y += gap / 2;
            for told in self.skin.wrap(&self.board, Face::Body, &plan.note, inner) {
                words.push((told, MUTED, y));
                y += line;
            }
        }
        let mut card = Rect {
            x: panel.x + pad / 2,
            y: y + gap / 2,
            w: w - pad,
            h: 0,
        };
        y = card.y + gap / 2;
        let mut picture = None;
        if pictured && (one.train.is_some() || one.building.is_some()) {
            let painted = |[model, _]: &[String; 2]| self.skin.own_building(model).is_some();
            let high = match (&one.building, &one.train) {
                (Some(own), None) if painted(own) => self.art(86.0),
                _ => self.art(44.0),
            };
            picture = Some(Rect {
                x: left,
                y,
                w: inner,
                h: high,
            });
            y += high + gap / 2;
        }
        // All that is said of it, as far as there is room over the buttons; the rest by the bar.
        let (mut bar, mut cramped) = (None, false);
        if !self.plan_desk.changing {
            let row = rows.get(self.plan_desk.open).copied().unwrap_or(card);
            let cut = !asks && self.name_is_cut(one, row) && one.lines.is_empty();
            // What goes on in a second line stands in from the first.
            let first =
                "Click the answer that you want to give. The bot has no advice here.".to_string();
            let unread = PlanOption {
                lead: first,
                ..PlanOption::default()
            };
            let one = if self.nothing_chosen() { &unread } else { one };
            let hangs = one.lines.iter().map(|told| (told, INK, true));
            let all = (std::iter::once((&one.lead, NOTE, false)).chain(hangs))
                .chain(cut.then_some((&one.full, MUTED, false)))
                .chain([
                    (&one.medal, NOTE, false),
                    (&one.late_why, paint::REFUSED, false),
                ])
                .chain([(&one.why, INK, false)]);
            let all: Vec<_> = all.filter(|(told, ..)| !told.is_empty()).collect();
            let wrap = |w: i64| {
                let mut lines = Vec::new();
                for (told, ink, hangs) in &all {
                    let w = if *hangs { w - self.art(24.0) } else { w };
                    let wrapped = self.skin.wrap(&self.board, Face::Body, told, w);
                    lines.extend(wrapped.into_iter().enumerate().map(|(nth, line)| {
                        let line = match nth > 0 && *hangs {
                            true => format!("    {line}"),
                            false => line,
                        };
                        (line, *ink)
                    }));
                }
                lines
            };
            let did = match (self.plan_did.len(), self.plan_desk.lists) {
                (0, _) => 0,
                (_, false) => h,
                (many, true) => h + many.min(6) as i64 * line,
            };
            let rest = 3 * h + 5 * gap + did;
            let room = usize::try_from((bottom - rest - y) / line).unwrap_or(0);
            let most = room.clamp(SHOWN[0], SHOWN[1]);
            let mut lines = wrap(inner);
            if lines.len() > most {
                cramped = room < SHOWN[0];
                let wide = self.art(43.0);
                lines = wrap(inner - wide - gap);
                let first = self.plan_desk.first.min(lines.len() - most);
                let place = Rect {
                    x: panel.right() - pad - wide,
                    y,
                    w: wide,
                    h: most as i64 * line,
                };
                bar = self.bar_of(Roll::Plan, place, [first, most, lines.len()]);
                buttons.extend(self.arrows(bar, |by| Control::Plan(PlanDo::Scroll(by))));
                lines = lines[first..first + most].to_vec();
            }
            for (told, ink) in lines {
                words.push((told, ink, y));
                y += line;
            }
        }
        if self.plan_desk.changing {
            let sign = wide("-").max(h);
            for (nth, _) in one.knobs.iter().enumerate() {
                let less = Rect {
                    x: panel.right() - pad - 2 * sign - gap / 2,
                    y,
                    w: sign,
                    h,
                };
                let more = Rect {
                    x: less.right() + gap / 2,
                    ..less
                };
                for (what, rect, label) in [
                    (PlanDo::Less(nth), less, "-"),
                    (PlanDo::More(nth), more, "+"),
                ] {
                    buttons.push(Placed {
                        control: Control::Plan(what),
                        rect,
                        label: label.to_string(),
                    });
                }
                y += h + self.art(4.0);
            }
        }
        y += gap / 2;
        // Take stands large at the left, and what else can be done with this one beside it.
        let mut x = left;
        let change = match self.plan_desk.changing {
            true => "Done",
            false => "Change",
        };
        let own: &[(PlanDo, &str)] = match (one.figures.is_some(), one.knobs.is_empty()) {
            // There is nothing to give before one is chosen.
            (false, _) if self.nothing_chosen() => &[],
            (false, _) if asks => &[(PlanDo::Take, "Answer this")],
            (false, _) => &[(PlanDo::Take, "Wait")],
            (true, true) => &[
                (PlanDo::Take, "Take it"),
                (PlanDo::Myself, "I do it myself"),
            ],
            (true, false) => &[
                (PlanDo::Take, "Take it"),
                (PlanDo::Change, change),
                (PlanDo::Myself, "I do it myself"),
            ],
        };
        for (what, label) in own {
            let placed = button(*what, label, x, y);
            x = placed.rect.right() + gap;
            buttons.push(placed);
        }
        y += h + gap / 2;
        card.h = y - card.y;
        y += gap;
        let mut x = left;
        let all = match self.plan_desk.sure {
            true => format!("Yes, all: up to {}", plan.cash),
            false => "Let it decide this month".to_string(),
        };
        let all = (PlanDo::TakeAll, all.as_str());
        // How long a No holds sets it apart from waiting.
        let no = plan.no_until.as_ref().and_then(|until| {
            let (month, year) = until.split_once(' ')?;
            Some(format!("No, not before {} {year}", month.get(..3)?))
        });
        let no = no.unwrap_or_else(|| "None of these".to_string());
        // A question has to be answered, and by the player: the bot does not weigh it.
        let foot: &[(PlanDo, &str)] = match asks {
            true => &[],
            false => &[(PlanDo::None, no.as_str()), all],
        };
        for (what, label) in foot.iter().copied() {
            let placed = button(what, label, x, y);
            x = placed.rect.right() + gap;
            buttons.push(placed);
        }
        // What it asks about stands beside them where it has room.
        let mut asks_about = button(PlanDo::Deciding, &self.deciding_label(), x, y);
        if asks_about.rect.right() > panel.right() - pad {
            y += h + gap / 2;
            (asks_about.rect.x, asks_about.rect.y) = (left, y);
        }
        buttons.push(asks_about);
        y += h + gap / 2;
        let (did, end) = self.did_lines(panel, y, &mut buttons);
        words.extend(did);
        y = end + pad / 4;
        Some(Parts {
            panel: Rect {
                h: (y - panel.y).min(bottom - panel.y),
                ..panel
            },
            ask,
            heads,
            rows,
            card,
            words,
            picture,
            buttons,
            bar,
            cramped,
        })
    }

    /// The line of what it did by itself, and with the list open each of it, from `y` down in
    /// a panel. Where the next thing stands.
    fn did_lines(&self, panel: Rect, y: i64, buttons: &mut Vec<Placed>) -> (Vec<Told>, i64) {
        let (pad, line) = (self.art(14.0), self.skin.line(&self.board, Face::Body));
        let many = self.plan_did.len();
        if many == 0 {
            return (Vec::new(), y);
        }
        let h = line + self.art(10.0);
        let label = match self.plan_desk.lists {
            true => "Hide",
            false => "Show",
        };
        let w = self.brass_width(label, h);
        buttons.push(Placed {
            control: Control::Plan(PlanDo::Did),
            rect: Rect {
                x: panel.right() - pad - w,
                y,
                w,
                h,
            },
            label: label.to_string(),
        });
        let things = if many == 1 { "thing" } else { "things" };
        let words = format!("By itself the bot did {many} {things} this month");
        let words = (self.skin).cut_short(&self.board, Face::Body, &words, panel.w - 3 * pad - w);
        let mut lines = vec![(words.into_owned(), MUTED, y + (h - line) / 2)];
        let mut y = y + h;
        if self.plan_desk.lists {
            // The newest that have room: the log has all.
            let most = 6.min(many);
            for words in &self.plan_did[many - most..] {
                let room = panel.w - 3 * pad;
                let words = self.skin.cut_short(&self.board, Face::Body, words, room);
                lines.push((format!("- {words}"), INK, y));
                y += line;
            }
        }
        (lines, y)
    }

    /// The same where nothing is asked.
    fn did_alone(&self) -> Option<Parts> {
        if self.plan_did.is_empty() || self.log_open() {
            return None;
        }
        let (v, pad) = (self.viewport, self.art(14.0));
        let w = self.art(WIDE).min(v.w * 46 / 100);
        let mut card = Rect {
            x: v.right() - pad - w,
            y: v.y + pad,
            w,
            h: 0,
        };
        let mut buttons = Vec::new();
        let (words, end) = self.did_lines(card, card.y + pad / 4, &mut buttons);
        card.h = end + pad / 4 - card.y;
        Some(Parts {
            panel: card,
            ask: Vec::new(),
            heads: 0,
            rows: Vec::new(),
            card,
            words,
            picture: None,
            buttons,
            bar: None,
            cramped: false,
        })
    }

    /// The strip that says so, where there is nothing else to show.
    fn thinking(&self, (seconds, without): (u64, bool)) -> Parts {
        let (v, pad) = (self.viewport, self.art(14.0));
        let line = self.skin.line(&self.board, Face::Body);
        let h = line + self.art(10.0);
        let words = format!("The bot thinks... {seconds} s");
        let label = "Play on without it this month";
        let wide = self.brass_width(label, h);
        // As wide as it is going to be, so that it does not move as the seconds go by.
        let told = self
            .skin
            .width(&self.board, Face::Body, "The bot thinks... 000 s");
        let w = told.max(if without { wide } else { 0 }) + 2 * pad;
        let mut card = Rect {
            x: v.right() - pad - w,
            y: v.y + pad,
            w,
            h: line + pad,
        };
        let words = vec![(words, NOTE, card.y + pad / 2)];
        let mut buttons = Vec::new();
        if without {
            buttons.push(Placed {
                control: Control::Plan(PlanDo::Without),
                rect: Rect {
                    x: card.x + pad,
                    y: card.bottom(),
                    w: wide,
                    h,
                },
                label: label.to_string(),
            });
            card.h += h + pad / 2;
        }
        Parts {
            panel: card,
            ask: Vec::new(),
            heads: 0,
            rows: Vec::new(),
            card,
            words,
            picture: None,
            buttons,
            bar: None,
            cramped: false,
        }
    }

    pub(super) fn plan_buttons(&self) -> Vec<Placed> {
        match self.deciding_page() {
            Some(page) => page.buttons,
            None => self.plan_parts().map_or(Vec::new(), |parts| parts.buttons),
        }
    }

    /// An answer to a question of the map, in lines as wide as its row has room for.
    fn lines_of_answer(&self, one: &PlanOption, row: i64) -> Vec<String> {
        let before = self.skin.width(&self.board, Face::Body, "8*") + self.art(30.0);
        let room = row - before - self.art(10.0);
        self.skin.wrap(&self.board, Face::Body, &one.what, room)
    }

    /// What stands over the yearly figures. They are a forecast, and that is said where the
    /// options' names leave room for it.
    fn yearly_head(&self, row: Rect) -> &'static str {
        const HOPES: &str = "may earn a year";
        let wide = |words: &str| self.skin.width(&self.board, Face::Body, words);
        let first = self.ends_with(row, HOPES)[0];
        let names = self.plan.iter().flat_map(|plan| &plan.options);
        let longest = names.map(|one| wide(&one.what)).max().unwrap_or(0);
        let before = self.art(28.0) + wide("8*") + wide("$1,888K");
        match first - row.x - before >= longest {
            true => HOPES,
            false => "a year",
        }
    }

    /// The right ends of the three columns of figures in a row.
    fn figure_ends(&self, row: Rect) -> [i64; 3] {
        self.ends_with(row, self.yearly_head(row))
    }

    /// The same with this over the second.
    fn ends_with(&self, row: Rect, yearly: &str) -> [i64; 3] {
        let wide = |words: &str| self.skin.width(&self.board, Face::Body, words);
        let gap = self.art(18.0);
        let last = row.right() - self.art(10.0);
        let second = last - wide("10 years").max(wide("paid back")) - gap;
        [
            second - wide("$1,888K").max(wide(yearly)) - gap,
            second,
            last,
        ]
    }

    /// An option's name in its row: on up to three lines where one has no room for it.
    fn lines_of_name(&self, one: &PlanOption, row: Rect) -> Vec<String> {
        let room = self.room_for_name(row);
        let mut lines = self.skin.wrap(&self.board, Face::Body, &one.what, room);
        lines.truncate(NAMED);
        lines
    }

    fn name_is_cut(&self, one: &PlanOption, row: Rect) -> bool {
        let room = self.room_for_name(row);
        let lines = self.skin.wrap(&self.board, Face::Body, &one.what, room);
        let wide = |line: &String| self.skin.width(&self.board, Face::Body, line) > room;
        lines.len() > NAMED || lines.iter().any(wide)
    }

    /// How wide an option's name can be in its row.
    fn room_for_name(&self, row: Rect) -> i64 {
        let wide = |words: &str| self.skin.width(&self.board, Face::Body, words);
        let before = self.art(28.0) + wide("8*") + wide("$1,888K");
        self.figure_ends(row)[0] - row.x - before
    }

    /// Draws a row's words: none for its button, which draws nothing itself.
    fn draw_option(&self, frame: &mut Frame, nth: usize, one: &PlanOption, row: Rect) {
        let open = nth == self.plan_desk.open && !self.nothing_chosen();
        let over = self.hover == Some(Control::Plan(PlanDo::Show(nth)));
        self.draw_ground(
            frame,
            row,
            Look {
                active: open,
                hovered: over,
                pressed: false,
            },
        );
        let ink = if open { NOTE } else { INK };
        let line = self.skin.line(&self.board, Face::Body);
        let plan = self.plan.as_ref();
        let asks = plan.is_some_and(|plan| plan.options.iter().any(|one| one.answers));
        let y = match asks {
            true => row.y + self.art(4.0),
            // The figures stand beside the first line.
            false => row.y + (row.h - line * self.lines_of_name(one, row).len() as i64) / 2,
        };
        let ends = self.figure_ends(row);
        let write = |frame: &mut Frame, words: &str, x: i64, ink: Rgb, end: i64| {
            self.skin
                .write(frame, &self.board, Face::Body, words, (x, y), ink, end);
        };
        let wide = |words: &str| self.skin.width(&self.board, Face::Body, words);
        let mut x = row.x + self.art(10.0);
        let number = plan.map_or(nth + 1, |plan| plan.number(nth)).to_string();
        write(frame, &number, x, MUTED, row.right());
        x += wide("8");
        // The bot's own choice is marked, whichever is in hand.
        if one.of_the_bot {
            write(frame, "*", x, PAID, row.right());
        }
        x += wide("*") + self.art(8.0);
        if asks {
            for (nth, words) in self.lines_of_answer(one, row.w).iter().enumerate() {
                let at = (x, y + nth as i64 * line);
                self.skin
                    .write(frame, &self.board, Face::Body, words, at, ink, row.right());
            }
            return;
        }
        for (nth, words) in self.lines_of_name(one, row).iter().enumerate() {
            let words =
                (self.skin).cut_short(&self.board, Face::Body, words, self.room_for_name(row));
            let at = (x, y + nth as i64 * line);
            self.skin
                .write(frame, &self.board, Face::Body, &words, at, ink, row.right());
        }
        for (nth, end) in ends.into_iter().enumerate() {
            let words = one.figures.as_ref().map_or("-", |all| all[nth].as_str());
            // While it is reckoned anew the forecast is open.
            let words = if one.reckons && nth > 0 { "..." } else { words };
            let loses = nth == 1 && words.starts_with('-') && words.len() > 1;
            let ink = match nth == 2 && one.late || loses {
                true => paint::REFUSED,
                false => ink,
            };
            write(frame, words, end - wide(words), ink, row.right());
        }
    }

    pub(super) fn draw_plan(&self, frame: &mut Frame) {
        if let Some(page) = self.deciding_page() {
            return self.draw_deciding(frame, &page);
        }
        let Some(parts) = self.plan_parts() else {
            return;
        };
        let Some(plan) = self.plan.as_ref() else {
            paint::shade(frame, parts.card);
            for (words, ink, y) in &parts.words {
                let (x, end) = (parts.card.x + self.art(14.0), parts.card.right());
                self.skin
                    .write(frame, &self.board, Face::Body, words, (x, *y), *ink, end);
            }
            for placed in &parts.buttons {
                let hovered = self.hover == Some(placed.control);
                let look = Look {
                    hovered,
                    ..Look::default()
                };
                self.button(frame, placed, look);
            }
            return;
        };
        let plain = |what: &PlanDo| !matches!(what, PlanDo::Show(_));
        if !self.plan_desk.folded && !self.plan_desk.mine {
            let panel = parts.panel;
            if !self.felt(frame, panel) {
                paint::fill(frame, panel, paint::FELT);
            }
            paint::edge(frame, panel, WOOD_EDGE);
            let pad = self.art(14.0);
            let line = self.skin.line(&self.board, Face::Body);
            let write = |frame: &mut Frame, words: &str, x: i64, y: i64, ink: Rgb| {
                let end = panel.right() - pad / 2;
                self.skin
                    .write(frame, &self.board, Face::Body, words, (x, y), ink, end);
            };
            let wide = |words: &str| self.skin.width(&self.board, Face::Body, words);
            let who = if self.map_asks() {
                "The map"
            } else {
                "The bot"
            };
            let head = match plan.nth {
                0 | 1 => format!("{who} asks, {}", plan.when),
                nth => format!("{who} asks, {}: no. {nth}", plan.when),
            };
            write(frame, &head, panel.x + pad, panel.y + pad * 3 / 4, NOTE);
            for (words, y) in &parts.ask {
                write(frame, words, panel.x + pad, *y, INK);
            }
            if let Some(row) = parts.rows.iter().find(|row| row.h > 0) {
                let asks = plan.options.iter().any(|one| one.answers);
                let yearly = self.yearly_head(*row);
                let heads = ["costs", yearly, "paid back"];
                let heads = heads.into_iter().zip(self.figure_ends(*row));
                let heads: Vec<_> = heads.filter(|_| !asks).collect();
                if !asks {
                    write(
                        frame,
                        "* the bot's choice",
                        panel.x + pad,
                        parts.heads,
                        PAID,
                    );
                }
                for (words, end) in heads {
                    write(frame, words, end - wide(words), parts.heads, MUTED);
                }
            }
            for (nth, (one, row)) in plan.options.iter().zip(&parts.rows).enumerate() {
                if row.h == 0 {
                    continue;
                }
                self.draw_option(frame, nth, one, *row);
            }
            paint::shade(frame, parts.card);
            paint::edge(frame, parts.card, WOOD_EDGE);
            for (words, ink, y) in &parts.words {
                write(frame, words, panel.x + pad, *y, *ink);
            }
            let Some(one) = plan.options.get(self.plan_desk.open) else {
                return;
            };
            if self.plan_desk.thinks {
                // What it reckons anew comes at once as a rule; else the card says so.
                let row = Rect {
                    y: parts.card.bottom() - line - self.art(8.0),
                    h: line,
                    x: parts.card.x + parts.card.w * 3 / 4,
                    w: parts.card.w / 4,
                };
                self.centred(
                    frame,
                    Face::Body,
                    &match self.plan_desk.long {
                        Some((seconds, _)) => format!("thinks... {seconds} s"),
                        None => "reckoning...".to_string(),
                    },
                    row,
                    NOTE,
                );
            }
            if let Some(bar) = &parts.bar {
                let held = self.rolling.is_some_and(|(roll, _)| roll == Roll::Plan);
                bar.draw(frame, &self.skin, &self.board, held);
            }
            if let Some(picture) = parts.picture {
                self.draw_of_option(frame, one, picture);
            }
            if self.plan_desk.changing {
                let knobs = parts
                    .buttons
                    .iter()
                    .filter_map(|placed| match placed.control {
                        Control::Plan(PlanDo::Less(nth)) => Some((nth, placed.rect)),
                        _ => None,
                    });
                for (nth, less) in knobs {
                    let Some([what, now]) = one.knobs.get(nth) else {
                        continue;
                    };
                    let y = less.y + (less.h - line) / 2;
                    write(frame, what, panel.x + pad, y, MUTED);
                    let end = less.x - self.art(10.0);
                    write(frame, now, end - wide(now), y, INK);
                }
            }
            if let (Some(before), Some(row)) = (&one.before, parts.rows.get(self.plan_desk.open)) {
                self.draw_before(frame, before, *row, parts.heads);
            }
        }
        if self.plan_desk.mine {
            paint::shade(frame, parts.card);
            for (words, ink, y) in &parts.words {
                let row = Rect {
                    y: *y,
                    h: self.skin.line(&self.board, Face::Body),
                    ..parts.card
                };
                self.centred(frame, Face::Body, words, row, *ink);
            }
        }
        for placed in &parts.buttons {
            if let Control::Plan(what) = placed.control {
                if plain(&what) {
                    let look = Look {
                        active: what == PlanDo::Change && self.plan_desk.changing
                            || what == PlanDo::Take && self.plan_desk.chosen,
                        hovered: self.hover == Some(placed.control),
                        pressed: false,
                    };
                    self.button(frame, placed, look);
                }
            }
        }
    }

    /// What a changed option was before, in place of the columns' heads.
    fn draw_before(&self, frame: &mut Frame, before: &[String; 3], row: Rect, y: i64) {
        let wide = |words: &str| self.skin.width(&self.board, Face::Body, words);
        let line = self.skin.line(&self.board, Face::Body);
        let ends = self.figure_ends(row);
        let x = row.x + self.art(8.0);
        let over = Rect {
            x,
            y,
            w: row.right() - x,
            h: line,
        };
        paint::fill(frame, over, paint::FELT);
        let as_it_was = (
            "as the bot had it".to_string(),
            x + wide("as the bot had it"),
        );
        let all = before.iter().cloned().zip(ends);
        for (words, end) in std::iter::once(as_it_was).chain(all) {
            self.skin.write(
                frame,
                &self.board,
                Face::Body,
                &words,
                (end - wide(&words), y),
                MUTED,
                row.right(),
            );
        }
    }

    /// The train of an option as the list of trains draws one, or the painting of a building,
    /// with its words beside it.
    fn draw_of_option(&self, frame: &mut Frame, one: &PlanOption, r: Rect) {
        let line = self.skin.line(&self.board, Face::Body);
        let write = |frame: &mut Frame, words: &str, x: i64, y: i64| {
            let words = self
                .skin
                .cut_short(&self.board, Face::Body, words, r.right() - x);
            self.skin.write(
                frame,
                &self.board,
                Face::Body,
                &words,
                (x, y),
                INK,
                r.right(),
            );
        };
        // With a train there is no room for both, and the words say where it goes.
        let building = one.building.as_ref().filter(|_| one.train.is_none());
        if let Some([model, label]) = building {
            let painting = self.skin.own_building(model);
            let w = if painting.is_some() { r.h * 4 / 3 } else { 0 };
            if let Some(painting) = painting {
                let place = [r.x, r.y, w, r.h];
                self.skin.middle_of(frame, (&painting, 0), place, 4.0 / 3.0);
                paint::edge(frame, Rect { w, ..r }, WOOD_EDGE);
            }
            write(
                frame,
                label,
                r.x + if w > 0 { w + self.art(12.0) } else { 0 },
                r.y + (r.h - line) / 2,
            );
        }
        let Some((engine, title, cars, trains)) = &one.train else {
            return;
        };
        let year = self.plan.as_ref().and_then(|plan| {
            let (_, year) = plan.when.rsplit_once(' ')?;
            year.parse::<i32>().ok()
        });
        let engine = self.skin.engine_side(engine);
        let cars_ = cars
            .iter()
            .filter_map(|cargo| self.skin.car_side(cargo, year.unwrap_or(1850)));
        let all = engine.into_iter().chain(cars_);
        let all = all.filter_map(|one| Some((one, self.skin.size(&self.board, one.0, one.1)?)));
        let all: Vec<_> = all.collect();
        // Larger than in the list of trains, as far as the picture's row and half of it allow.
        let high = all.iter().map(|(_, (_, h))| *h).max().unwrap_or(1).max(1);
        let long: i64 = all.iter().map(|(_, (w, _))| w).sum();
        let scale = (r.h as f64 / high as f64)
            .min(r.w as f64 * 0.55 / long.max(1) as f64)
            .clamp(0.6, 2.0);
        let mut x = r.x;
        for ((bag, place), (w, h)) in all {
            let [w, h] = [w, h].map(|size| (size as f64 * scale).round() as i64);
            let at = (x, r.bottom() - h);
            self.skin
                .image(frame, &self.board, (bag, place), at, Some((w, h)));
            x += w;
        }
        let words = match trains {
            1 => title.clone(),
            many => format!("{many} trains, {title}"),
        };
        write(frame, &words, x + self.art(12.0), r.y + (r.h - line) / 2);
    }
}
