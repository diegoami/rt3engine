//! The keys of the window, in one table: the window asks it what a key does, and the menu
//! shows it as the list of shortcuts (#701). So the list cannot say something else.

use client_core::Tool;
use minifb::Key;

use crate::HostKey;

/// What a key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Something that is polled with the pointer.
    Host(HostKey),
    Save,
    Pause,
    /// Of the train window.
    Buy,
    Dispatch,
    RemoveStop,
    AddStop(usize),
    /// Changes who draws the world, and shows how long that takes.
    Drawer,
    Times,
    /// Silences all, and has the next piece of music.
    Silence,
    NextPiece,
}

/// What the keys of the plan of the month do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanKey {
    None,
    Change,
    Myself,
    GoOn,
}

/// Where a key does something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    Everywhere,
    /// Not for one who watches.
    Play,
    TrainWindow,
}

/// Some keys that belong together.
#[derive(Debug, Clone, Copy)]
pub struct Shortcut {
    pub keys: &'static [(Key, Act)],
    /// With the control key held.
    pub ctrl: bool,
    /// With the shift key held.
    pub shift: bool,
    /// One that is held down does it again and again.
    pub again: bool,
    /// What is written on them.
    pub name: &'static str,
    pub does: &'static str,
    pub at: Where,
}

const fn row(
    keys: &'static [(Key, Act)],
    name: &'static str,
    does: &'static str,
    at: Where,
) -> Shortcut {
    Shortcut {
        keys,
        ctrl: false,
        shift: false,
        again: false,
        name,
        does,
        at,
    }
}

const fn again(row: Shortcut) -> Shortcut {
    Shortcut { again: true, ..row }
}

use Act::Host;
use Where::{Everywhere, Play, TrainWindow};

/// The figures with the shift key.
const VIEW_KEYS_KEEP: [(Key, Act); 10] = [
    (Key::Key0, Host(HostKey::KeepView(0))),
    (Key::Key1, Host(HostKey::KeepView(1))),
    (Key::Key2, Host(HostKey::KeepView(2))),
    (Key::Key3, Host(HostKey::KeepView(3))),
    (Key::Key4, Host(HostKey::KeepView(4))),
    (Key::Key5, Host(HostKey::KeepView(5))),
    (Key::Key6, Host(HostKey::KeepView(6))),
    (Key::Key7, Host(HostKey::KeepView(7))),
    (Key::Key8, Host(HostKey::KeepView(8))),
    (Key::Key9, Host(HostKey::KeepView(9))),
];

/// All of them, as the menu lists them.
pub const ALL: &[Shortcut] = &[
    row(
        &[(Key::Escape, Host(HostKey::Escape))],
        "Esc",
        "Closes what is open; else opens the menu and pauses",
        Everywhere,
    ),
    // The window library keeps Alt to itself on Windows.
    row(
        &[],
        "Esc, Quit",
        "Leaves the game (on Windows Alt+F4 does not)",
        Everywhere,
    ),
    row(
        &[(Key::P, Act::Pause)],
        "P",
        "Pauses, and goes on",
        Everywhere,
    ),
    row(
        &[(Key::Tab, Host(HostKey::Panels))],
        "Tab",
        "Puts all panels away, and brings them back",
        Everywhere,
    ),
    row(
        &[(Key::H, Host(HostKey::Log))],
        "H",
        "Opens the log of all that happened",
        Everywhere,
    ),
    row(
        &[(Key::I, Host(HostKey::Industry))],
        "I",
        "Lists the industries",
        Everywhere,
    ),
    again(row(
        &[
            (Key::Left, Host(HostKey::Left)),
            (Key::Right, Host(HostKey::Right)),
            (Key::Up, Host(HostKey::Up)),
            (Key::Down, Host(HostKey::Down)),
        ],
        "Arrows",
        "Move the view, as dragging the map does",
        Everywhere,
    )),
    again(row(
        &[
            (Key::Equal, Host(HostKey::Plus)),
            (Key::NumPadPlus, Host(HostKey::Plus)),
            (Key::Minus, Host(HostKey::Minus)),
            (Key::NumPadMinus, Host(HostKey::Minus)),
        ],
        "+  -",
        "Nearer and farther, as the wheel does",
        Everywhere,
    )),
    again(row(
        &[
            (Key::Q, Host(HostKey::TurnLeft)),
            (Key::E, Host(HostKey::TurnRight)),
        ],
        "Q  E",
        "Turn the view",
        Everywhere,
    )),
    again(row(
        &[
            (Key::Home, Host(HostKey::TiltUp)),
            (Key::End, Host(HostKey::TiltDown)),
        ],
        "Home  End",
        "Tilt the view",
        Everywhere,
    )),
    row(
        &[(Key::F, Host(HostKey::FindTown))],
        "F",
        "Finds a town by its first letters",
        Play,
    ),
    Shortcut {
        shift: true,
        ..row(
            &VIEW_KEYS_KEEP,
            "Shift+0 to 9",
            "Keeps this view under a figure",
            Play,
        )
    },
    row(
        // The others are the stops' too, below.
        &[(Key::Key0, Host(HostKey::LookAgain(0)))],
        "0 to 9",
        "Goes back to the view kept under it",
        Play,
    ),
    row(
        &[
            (Key::PageDown, Host(HostKey::Beside(1))),
            (Key::PageUp, Host(HostKey::Beside(-1))),
        ],
        "PgUp PgDn",
        "The train, station or company before and after",
        Play,
    ),
    row(
        &[(Key::V, Host(HostKey::ToggleView))],
        "V",
        "Changes between the map and the 3D view",
        Everywhere,
    ),
    row(
        &[(Key::F8, Act::Drawer)],
        "F8",
        "Changes between the graphics card and the processor",
        Everywhere,
    ),
    row(
        &[(Key::F9, Act::Times)],
        "F9",
        "Shows how long a picture takes",
        Everywhere,
    ),
    row(
        &[(Key::M, Act::Silence)],
        "M",
        "Silences all sound, and brings it back",
        Everywhere,
    ),
    row(
        &[(Key::N, Act::NextPiece)],
        "N",
        "The next piece of music",
        Everywhere,
    ),
    row(&[(Key::S, Act::Save)], "S", "Saves the game", Play),
    row(
        &[
            (Key::F1, Host(HostKey::Tool(Tool::Select))),
            (Key::F2, Host(HostKey::Tool(Tool::Track))),
            (Key::F3, Host(HostKey::Tool(Tool::Train))),
            (Key::F4, Host(HostKey::Tool(Tool::Station))),
        ],
        "F1 to F4",
        "The pointer, track, trains, stations",
        Play,
    ),
    row(
        &[(Key::L, Host(HostKey::RouteObjective))],
        "L",
        "Draws the track between the goal's two towns",
        Play,
    ),
    again(row(
        &[
            (Key::T, Host(HostKey::TurnStation(1))),
            (Key::G, Host(HostKey::TurnStation(-1))),
        ],
        "T  G",
        "Turn a station before it is placed",
        Play,
    )),
    row(
        &[
            (Key::Enter, Host(HostKey::Enter)),
            (Key::NumPadEnter, Host(HostKey::Enter)),
        ],
        "Enter",
        "Builds the track that is drawn",
        Play,
    ),
    Shortcut {
        ctrl: true,
        ..row(
            &[(Key::Z, Host(HostKey::Undo))],
            "Ctrl+Z",
            "Takes the last build back",
            Play,
        )
    },
    row(
        &[
            (Key::C, Host(HostKey::Plan(PlanKey::Change))),
            (Key::O, Host(HostKey::Plan(PlanKey::Myself))),
            (Key::X, Host(HostKey::Plan(PlanKey::None))),
            (Key::J, Host(HostKey::Plan(PlanKey::GoOn))),
        ],
        "C  O  X  J",
        "The bot asks: change it, I do it, none of these, go on",
        Play,
    ),
    row(
        &[(Key::B, Act::Buy)],
        "B",
        "Buys the train (in the train window)",
        TrainWindow,
    ),
    row(
        &[
            (Key::Key1, Act::AddStop(0)),
            (Key::Key2, Act::AddStop(1)),
            (Key::Key3, Act::AddStop(2)),
            (Key::Key4, Act::AddStop(3)),
            (Key::Key5, Act::AddStop(4)),
            (Key::Key6, Act::AddStop(5)),
            (Key::Key7, Act::AddStop(6)),
            (Key::Key8, Act::AddStop(7)),
            (Key::Key9, Act::AddStop(8)),
        ],
        "1 to 9",
        "Add a stop (in the train window)",
        TrainWindow,
    ),
    row(
        &[(Key::Backspace, Act::RemoveStop)],
        "Backspace",
        "Takes the last stop away (in the train window)",
        TrainWindow,
    ),
    row(
        &[(Key::D, Act::Dispatch)],
        "D",
        "Sends the train off (in the train window)",
        TrainWindow,
    ),
];

/// Which keys are held beside another.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    pub ctrl: bool,
    pub shift: bool,
}

/// The row of a key, and what it does there. A key that wants the control key or the shift
/// key held does nothing without.
pub fn of(key: Key, held: Held) -> Option<(&'static Shortcut, Act)> {
    let rows = ALL.iter();
    let rows = rows.filter(|row| (held.ctrl || !row.ctrl) && (held.shift || !row.shift));
    // One with another key goes before the same key alone.
    let with = |row: &&'static Shortcut| row.ctrl || row.shift;
    let rows = rows
        .clone()
        .filter(with)
        .chain(rows.filter(move |row| !with(row)));
    let mut acts = rows.flat_map(|row| row.keys.iter().map(move |(own, act)| (own, (row, *act))));
    acts.find_map(|(own, act)| (*own == key).then_some(act))
}

/// What the keys do that were pressed since the last poll: `repeated` has those that are held
/// down again and again, and `fresh` each press once.
pub fn acts(repeated: &[Key], fresh: &[Key], held: Held) -> Vec<Act> {
    let known = |keys: &[Key], again: bool| -> Vec<Act> {
        let rows = keys.iter().filter_map(|key| of(*key, held));
        let rows = rows.filter(|(row, _)| row.again == again);
        rows.map(|(_, act)| act).collect()
    };
    let mut acts = known(repeated, true);
    acts.extend(known(fresh, false));
    acts
}

/// What of it is polled with the pointer. The figures are stops in the train window and views
/// elsewhere: the controls know which is open.
pub fn polled(act: Act) -> Option<HostKey> {
    match act {
        Act::Host(key) => Some(key),
        Act::AddStop(nth) => Some(HostKey::LookAgain(nth + 1)),
        _ => None,
    }
}

/// The list as one reads it: what is on the keys, and what they do.
pub fn list(watching: bool) -> Vec<[&'static str; 2]> {
    let rows = ALL.iter().filter(|row| !watching || row.at == Everywhere);
    rows.map(|row| [row.name, row.does]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const CTRL: Held = Held {
        ctrl: true,
        shift: false,
    };

    #[test]
    fn no_key_does_two_things() {
        let mut seen = BTreeSet::new();
        for row in ALL {
            assert!(!row.name.is_empty() && !row.does.is_empty());
            for (key, _) in row.keys {
                assert!(seen.insert((*key as u32, row.ctrl, row.shift)), "{key:?}");
            }
        }
    }

    #[test]
    fn a_held_key_repeats_only_where_that_is_wanted() {
        let held = [Key::Left, Key::Left, Key::H, Key::Tab, Key::V, Key::L];
        let left = Host(HostKey::Left);
        assert_eq!(acts(&held, &[], Held::default()), [left, left]);
        let fresh = [Key::V, Key::Q];
        // Q repeats, so its press is among the repeated ones.
        assert_eq!(
            acts(&[Key::Q], &fresh, Held::default()),
            [Host(HostKey::TurnLeft), Host(HostKey::ToggleView)]
        );
    }

    #[test]
    fn undo_wants_the_control_key() {
        assert_eq!(acts(&[], &[Key::Z], CTRL), [Host(HostKey::Undo)]);
        assert_eq!(acts(&[], &[Key::Z], Held::default()), []);
        // Another key does the same with it.
        assert_eq!(acts(&[], &[Key::H], CTRL), [Host(HostKey::Log)]);
    }

    #[test]
    fn a_figure_keeps_a_view_with_shift_and_goes_back_without() {
        let shift = Held {
            shift: true,
            ..Held::default()
        };
        let keeps = |nth| [Host(HostKey::KeepView(nth))];
        assert_eq!(acts(&[], &[Key::Key3], shift), keeps(3));
        assert_eq!(acts(&[], &[Key::Key0], shift), keeps(0));
        let alone = acts(&[], &[Key::Key3], Held::default());
        assert_eq!(alone, [Act::AddStop(2)]);
        assert_eq!(polled(alone[0]), Some(HostKey::LookAgain(3)));
        let nought = acts(&[], &[Key::Key0], Held::default());
        assert_eq!(polled(nought[0]), Some(HostKey::LookAgain(0)));
    }

    #[test]
    fn who_watches_is_not_told_of_what_builds() {
        let names = |watching| -> Vec<&str> { list(watching).iter().map(|row| row[0]).collect() };
        assert!(names(false).contains(&"Ctrl+Z") && !names(true).contains(&"Ctrl+Z"));
        assert!(names(true).contains(&"Tab"));
        assert_eq!(names(false).len(), ALL.len());
    }
}
