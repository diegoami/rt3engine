//! The short sounds of the window: which there are, how loud the original has them, and when
//! they are to be heard (`docs/evidence/sound-v1.md`).

use std::path::Path;
use std::sync::Arc;

use client_core::Tool;
use engine::money::Deal;
use engine::session::SessionOrder;
use rt3_kit::pk4::Pk4Archive;
use sound::Clip;

use crate::chrome::{Chrome, Control, MenuDo};
use crate::clock::Speed;
use crate::film::can_be_taken_back;
use crate::launch::{Launcher, Target};
use crate::SessionHost;

/// The archives under `Data/Sound` that are read.
pub const ARCHIVES: [&str; 5] = [
    "RT3SoundInterface.PK4",
    "RT3SoundTrains.PK4",
    "RT3SoundBuildings.PK4",
    "RT3SoundWeather.PK4",
    "RT3SoundNature.PK4",
];

/// One train's money rings once for so many dollars (`0x004adf30`), at most ten times, and so
/// many seconds after each other (`0x004a7070`).
const RINGS_FOR: f64 = 50_000.0;
const MOST_RINGS: usize = 10;
const RING_AFTER: f32 = 0.125;

/// So much of the table's loudness has either ear for a sound in the middle, and so much more
/// or less for one at an edge of the window: measured in the running original for two buttons.
const MIDDLE: f32 = 0.443;
const SIDE: f32 = 0.19;

/// A sound, and where it stands across the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heard {
    pub effect: Effect,
    pub across: f32,
}

impl From<Effect> for Heard {
    fn from(effect: Effect) -> Heard {
        Heard {
            effect,
            across: 0.5,
        }
    }
}

/// How a button of ours is like one of the original's: by its size and place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// The large ones with a picture.
    Tool,
    /// Those of a menu or a question.
    Dialog,
    /// More and less, forth and back.
    Arrow,
    /// A line of a list.
    Row,
    Small,
    /// The start screen's own: its large ones, its small ones, and a line of its lists.
    Start,
    StartSmall,
    StartRow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Down(Button),
    Up(Button),
    /// The clock goes, stands or changes its speed.
    Time,
    Track,
    Build,
    Refused,
    TakeDown,
    Stop,
    BuyShares,
    SellShares,
    NewsOpens,
    NewsCloses,
    BookOpens,
    BookCloses,
    PageTurns,
    /// Money comes in, so many times.
    Rings(usize),
    Ring(u8),
}

impl Effect {
    /// The original's own table (`0x005f0828`): how loud, and which file.
    fn row(self) -> (f32, &'static str) {
        use Button::{Arrow, Dialog, Row, Small, Start, StartRow, StartSmall, Tool};
        match self {
            Effect::Down(Tool) => (1.0, "butmediumgamedown"),
            Effect::Up(Tool) => (1.0, "butmediumgameup"),
            Effect::Down(Dialog) => (0.82, "butdefaultdialogdown"),
            Effect::Up(Dialog) => (0.82, "butdefaultdialogup"),
            Effect::Down(Arrow) => (1.0, "butarrowdown"),
            Effect::Up(Arrow) => (1.0, "butarrowup"),
            // A line sounds once.
            Effect::Down(Row) => (1.0, "selectlarge"),
            Effect::Up(Row) => (0.0, "selectlarge"),
            // It has the same for both. The table says 0.45, and 1.07 was measured of one.
            Effect::Down(Small) | Effect::Up(Small) => (1.0, "butsmallrectdown"),
            Effect::Down(Start) => (1.0, "butbigsetupdown"),
            Effect::Up(Start) => (1.0, "butbigsetupup"),
            Effect::Down(StartSmall) => (0.7, "butsmallsetupdown"),
            Effect::Up(StartSmall) => (0.7, "butsmallsetupup"),
            Effect::Down(StartRow) => (1.0, "selectsmall"),
            Effect::Up(StartRow) => (0.0, "selectsmall"),
            Effect::Time => (1.0, "game_time"),
            // 0.25 in the table, and two of them together were heard.
            Effect::Track => (0.5, "laytrack3"),
            Effect::Build => (1.0, "build2"),
            Effect::Refused => (1.0, "error"),
            Effect::TakeDown => (1.0, "int_bulldoze"),
            Effect::Stop => (1.0, "int_add_station"),
            Effect::BuyShares => (1.0, "int_stock_buy"),
            Effect::SellShares => (1.0, "int_stock_sell"),
            Effect::NewsOpens => (1.0, "newspaper_01"),
            Effect::NewsCloses => (1.0, "int_newspaper_close"),
            Effect::BookOpens => (1.0, "int_book_open"),
            Effect::BookCloses => (1.0, "int_book_close"),
            Effect::PageTurns => (1.0, "int_book_turn_page"),
            Effect::Rings(_) | Effect::Ring(0) => (1.0, "ching1"),
            Effect::Ring(1) => (1.0, "ching2"),
            Effect::Ring(2) => (1.0, "ching3"),
            Effect::Ring(_) => (1.0, "ching4"),
        }
    }

    /// How loud it is for either ear, where it stands so far across the window, 0 to 1.
    pub fn loud(self, across: f32) -> [f32; 2] {
        let aside = SIDE * (0.5 - across.clamp(0.0, 1.0));
        [MIDDLE + aside, MIDDLE - aside].map(|ear| ear * self.row().0)
    }

    pub fn file(self) -> &'static str {
        self.row().1
    }
}

/// The sounds with the seconds after which each begins: money rings one time after the other,
/// each time one of four by `chance`.
pub fn timed(heard: &[Heard], chance: &mut dyn FnMut(usize) -> usize) -> Vec<(Heard, f32)> {
    let mut all = Vec::new();
    for one in heard {
        match one.effect {
            Effect::Rings(times) => all.extend((0..times).map(|nth| {
                let ring = Effect::Ring(chance(4) as u8);
                (ring.into(), nth as f32 * RING_AFTER)
            })),
            _ => all.push((*one, 0.0)),
        }
    }
    all
}

impl Effect {
    /// What kind of sound it is, for a film to leave some out.
    pub fn kind(self) -> &'static str {
        match self {
            Effect::Rings(_) => "ching",
            _ => self.file(),
        }
    }
}

impl Heard {
    /// The same with so many rings of money at the most.
    pub fn with_rings(self, most: usize) -> Heard {
        let effect = match self.effect {
            Effect::Rings(times) => Effect::Rings(times.min(most)),
            other => other,
        };
        Heard { effect, ..self }
    }
}

/// How often the money of a train rings.
fn rings(dollars: f64) -> usize {
    let times = (dollars / RINGS_FOR + 0.5).max(0.0) as usize;
    times.max(usize::from(dollars > 1.0)).min(MOST_RINGS)
}

/// The sounds of an archive, by their names without `rt3_` and `.wav`, in small letters. One that
/// cannot be read is left out, and so is an archive that is not there.
pub fn read(archive: &Path) -> Vec<(String, Arc<Clip>)> {
    let Ok(archive) = Pk4Archive::open(archive) else {
        return Vec::new();
    };
    let entries = archive.entries().iter().filter_map(|entry| {
        let name = entry.name.to_ascii_lowercase();
        let name = name.strip_suffix(".wav")?;
        let name = name.strip_prefix("rt3_").unwrap_or(name).to_string();
        let clip = Clip::wav(&archive.read(entry).ok()?).ok()?;
        Some((name, Arc::new(clip)))
    });
    entries.collect()
}

fn button(control: Control) -> Button {
    match control {
        Control::Tool(_) | Control::List(_) => Button::Tool,
        Control::Camera(_) | Control::LogScroll(_) | Control::TurnStation(_) => Button::Arrow,
        Control::Menu(
            MenuDo::Slower
            | MenuDo::Faster
            | MenuDo::Smaller
            | MenuDo::Earlier
            | MenuDo::Later
            | MenuDo::Larger
            | MenuDo::Darker
            | MenuDo::Brighter
            | MenuDo::Quieter
            | MenuDo::Louder
            | MenuDo::SoundsQuieter
            | MenuDo::SoundsLouder
            | MenuDo::SpeechQuieter
            | MenuDo::SpeechLouder,
        ) => Button::Arrow,
        Control::Menu(_)
        | Control::Start
        | Control::Continue
        | Control::BuyRights
        | Control::LeaveRights
        | Control::DealNow
        | Control::LeaveDeal
        | Control::RetireNow
        | Control::KeepTrain
        | Control::ReplaceNow
        | Control::UpgradeNow
        | Control::NewLook
        | Control::NewTrains
        | Control::NewName
        | Control::LeaveNew
        | Control::NameNow
        | Control::FoundNow
        | Control::LeaveFounding
        | Control::Found
        | Control::LeaveName => Button::Dialog,
        Control::Train(_)
        | Control::Works(_)
        | Control::LogRow(_)
        | Control::Engine(_)
        | Control::Focus(_)
        | Control::FindNext
        | Control::PickIndustry(_) => Button::Row,
        _ => Button::Small,
    }
}

fn of_order(order: &SessionOrder) -> Option<Effect> {
    Some(match order {
        SessionOrder::BuildTrackPath(_)
        | SessionOrder::LayTrack { .. }
        | SessionOrder::DoubleTrack { .. }
        | SessionOrder::Electrify { .. } => Effect::Track,
        SessionOrder::BuildStation { .. }
        | SessionOrder::BuildTracksideStation { .. }
        | SessionOrder::BuildStationOnTrack { .. }
        | SessionOrder::EnlargeStation { .. }
        | SessionOrder::BuildIndustry { .. }
        | SessionOrder::UpgradeIndustry { .. }
        | SessionOrder::BuildService { .. } => Effect::Build,
        SessionOrder::TakeDownTrack { .. }
        | SessionOrder::TakeDownStation { .. }
        | SessionOrder::TakeDownService { .. }
        | SessionOrder::TakeDownBuilding { .. }
        | SessionOrder::RemoveLastBuild => Effect::TakeDown,
        SessionOrder::Deal(Deal::BuyShares(_) | Deal::BuySharesOf { .. }) => Effect::BuyShares,
        SessionOrder::Deal(Deal::SellShares(_) | Deal::SellSharesOf { .. }) => Effect::SellShares,
        _ => return None,
    })
}

/// What is heard of orders that were given at once. What the bot builds to look and takes back
/// in the same breath is not heard.
fn of_orders<'a>(orders: impl Iterator<Item = &'a SessionOrder>) -> impl Iterator<Item = Effect> {
    let mut left: Vec<&SessionOrder> = Vec::new();
    for order in orders {
        let built = left.iter().rposition(|one| can_be_taken_back(one));
        match built.filter(|_| *order == SessionOrder::RemoveLastBuild) {
            Some(built) => {
                left.remove(built);
            }
            None => left.push(order),
        }
    }
    let mut heard: Vec<Effect> = left.into_iter().filter_map(of_order).collect();
    heard.dedup();
    heard.into_iter()
}

/// What was there at the last look.
#[derive(Debug, Clone, Default, PartialEq)]
struct Seen {
    pressed: Option<Control>,
    clock: Option<(bool, Speed)>,
    orders: usize,
    arrivals: u64,
    refusal: Option<String>,
    news: bool,
    book: Option<String>,
    stops: usize,
}

/// Looks at a game after each poll, and says what is to be heard of what has changed.
#[derive(Debug, Clone, Default)]
pub struct Ear {
    seen: Option<Seen>,
}

/// Listens to the start screen.
#[derive(Debug, Clone, Copy, Default)]
pub struct StartEar {
    pressed: Option<Target>,
}

impl StartEar {
    pub fn hear(&mut self, launcher: &Launcher, width: u32) -> Vec<Heard> {
        let now = launcher.pressed();
        let was = std::mem::replace(&mut self.pressed, now);
        if was == now {
            return Vec::new();
        }
        let at = |target: Target, effect: Effect| {
            let rect = launcher.rect_of(target);
            let across = rect.map(|rect| rect.centre().0 as f32 / width.max(1) as f32);
            Heard {
                effect,
                across: across.unwrap_or(0.5),
            }
        };
        let up = was.map(|one| at(one, Effect::Up(of_target(one))));
        let down = now.map(|one| at(one, Effect::Down(of_target(one))));
        let all = up.into_iter().chain(down);
        all.filter(|one| one.effect.row().0 > 0.0).collect()
    }
}

fn of_target(target: Target) -> Button {
    match target {
        Target::Offer(_) | Target::Game(_) | Target::Original(_) | Target::Win(_) => {
            Button::StartRow
        }
        Target::Level
        | Target::WithTheBot
        | Target::FewerComputerPlayers
        | Target::MoreComputerPlayers
        | Target::Number
        | Target::Games
        | Target::Originals
        | Target::Newer
        | Target::Older => Button::StartSmall,
        _ => Button::Start,
    }
}

impl Ear {
    pub fn hear(
        &mut self,
        chrome: &Chrome,
        host: &SessionHost,
        clock: (bool, Speed),
    ) -> Vec<Heard> {
        let known = self.seen.as_ref().map_or(u64::MAX, |seen| seen.arrivals);
        let (arrivals, new) = host.session().arrivals_after(known);
        let book = chrome.wants_bank().0.map(|page| format!("{page:?}"));
        let stops = match host.core().tool() {
            Tool::Train => host.core().train().stops().len(),
            _ => 0,
        };
        let now = Seen {
            pressed: chrome.pressed(),
            clock: Some(clock),
            orders: host.orders().len(),
            arrivals,
            refusal: host.refused(),
            news: chrome.news_sheet().is_some(),
            book,
            stops,
        };
        let mut heard: Vec<Heard> = Vec::new();
        // A game that is opened has all of its past, which is not heard.
        if let Some(was) = &self.seen {
            if was.pressed != now.pressed {
                let at = |control: Control, effect: Effect| Heard {
                    effect,
                    across: chrome.across(control).unwrap_or(0.5),
                };
                heard.extend(was.pressed.map(|one| at(one, Effect::Up(button(one)))));
                heard.extend(now.pressed.map(|one| at(one, Effect::Down(button(one)))));
            }
            // The menu holds the clock without a word.
            if was.clock != now.clock && !chrome.menu_open() {
                heard.push(Effect::Time.into());
            }
            let orders = host.orders().iter().skip(was.orders);
            heard.extend(of_orders(orders.map(|one| &one.order)).map(Heard::from));
            if now.refusal.is_some() && now.refusal != was.refusal {
                heard.push(Effect::Refused.into());
            }
            if now.stops > was.stops {
                heard.push(Effect::Stop.into());
            }
            match (was.news, now.news) {
                (false, true) => heard.push(Effect::NewsOpens.into()),
                (true, false) => heard.push(Effect::NewsCloses.into()),
                _ => {}
            }
            match (&was.book, &now.book) {
                (None, Some(_)) => heard.push(Effect::BookOpens.into()),
                (Some(_), None) => heard.push(Effect::BookCloses.into()),
                (Some(was), Some(now)) if was != now => heard.push(Effect::PageTurns.into()),
                _ => {}
            }
            let money = new.iter().map(|one| rings(one.dollars));
            let money = money.filter(|times| *times > 0);
            heard.extend(money.map(|times| Heard::from(Effect::Rings(times))));
        }
        self.seen = Some(now);
        heard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_built_to_look_and_taken_back_at_once_is_not_heard() {
        let station = SessionOrder::BuildTracksideStation {
            at: [0.0; 2],
            heading: 0.0,
            size: Default::default(),
        };
        let back = SessionOrder::RemoveLastBuild;
        let heard = |orders: &[&SessionOrder]| of_orders(orders.iter().copied()).collect();
        let none: Vec<Effect> = heard(&[&station, &back, &station, &back]);
        assert!(none.is_empty(), "{none:?}");
        let one: Vec<Effect> = heard(&[&station, &station, &back]);
        assert_eq!(one, [Effect::Build]);
        // What the player takes back later is.
        let back: Vec<Effect> = heard(&[&back]);
        assert_eq!(back, [Effect::TakeDown]);
    }

    #[test]
    fn money_rings_by_how_much_it_is() {
        let of = [-5.0, 0.0, 1.0, 2.0, 74_000.0, 76_000.0, 5_000_000.0];
        assert_eq!(of.map(rings), [0, 0, 0, 1, 1, 2, 10]);
        let both = [Effect::Rings(3), Effect::Track].map(Heard::from);
        let all = timed(&both, &mut |below| below - 1);
        let all: Vec<_> = all
            .iter()
            .map(|(one, after)| (one.effect, *after))
            .collect();
        let ring = Effect::Ring(3);
        assert_eq!(
            all,
            [
                (ring, 0.0),
                (ring, 0.125),
                (ring, 0.25),
                (Effect::Track, 0.0)
            ]
        );
    }

    /// Two buttons of the original, as they were measured.
    #[test]
    fn a_button_is_louder_on_its_side() {
        let tool = Effect::Down(Button::Tool);
        for (across, heard) in [(269.0, [0.489, 0.397]), (317.0, [0.477, 0.406])] {
            let ours = tool.loud(across / 1_024.0);
            for (ours, theirs) in ours.iter().zip(heard) {
                assert!((ours - theirs).abs() < 0.01, "{ours} for {theirs}");
            }
        }
    }

    /// Every sound of the table is in the original's archive.
    #[test]
    fn the_original_has_all_of_them() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the short sounds");
            return;
        };
        let folder = Path::new(&home).join("Data").join("Sound");
        let all: Vec<_> = ARCHIVES
            .iter()
            .flat_map(|name| read(&folder.join(name)))
            .collect();
        let buttons = [
            Button::Tool,
            Button::Dialog,
            Button::Arrow,
            Button::Row,
            Button::Small,
            Button::Start,
            Button::StartSmall,
            Button::StartRow,
        ];
        let mut effects: Vec<Effect> = buttons.iter().map(|one| Effect::Down(*one)).collect();
        effects.extend(buttons.iter().map(|one| Effect::Up(*one)));
        effects.extend((0..4).map(Effect::Ring));
        effects.extend([
            Effect::Time,
            Effect::Track,
            Effect::Build,
            Effect::Refused,
            Effect::TakeDown,
            Effect::Stop,
            Effect::BuyShares,
            Effect::SellShares,
            Effect::NewsOpens,
            Effect::NewsCloses,
            Effect::BookOpens,
            Effect::BookCloses,
            Effect::PageTurns,
        ]);
        for effect in effects {
            let there = all.iter().any(|(name, _)| name == effect.file());
            assert!(there, "{effect:?}");
        }
    }

    #[test]
    fn a_folder_without_sounds_is_silent() {
        assert!(read(Path::new("no such file")).is_empty());
    }
}
