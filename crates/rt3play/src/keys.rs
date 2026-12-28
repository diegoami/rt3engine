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
            (Key::R, Host(HostKey::TiltUp)),
            (Key::F, Host(HostKey::TiltDown)),
        ],
        "R  F",
        "Tilt the view",
        Everywhere,
    )),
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

/// The row of a key, and what it does there. A key that wants the control key held does
/// nothing without.
pub fn of(key: Key, ctrl: bool) -> Option<(&'static Shortcut, Act)> {
    let rows = ALL.iter().filter(|row| ctrl || !row.ctrl);
    // One with the control key goes before the same key alone.
    let rows = rows
        .clone()
        .filter(|row| row.ctrl)
        .chain(rows.filter(|row| !row.ctrl));
    let mut acts = rows.flat_map(|row| row.keys.iter().map(move |(own, act)| (own, (row, *act))));
    acts.find_map(|(own, act)| (*own == key).then_some(act))
}

/// What the keys do that were pressed since the last poll: `repeated` has those that are held
/// down again and again, and `fresh` each press once.
pub fn acts(repeated: &[Key], fresh: &[Key], ctrl: bool) -> Vec<Act> {
    let known = |keys: &[Key], again: bool| -> Vec<Act> {
        let rows = keys.iter().filter_map(|key| of(*key, ctrl));
        let rows = rows.filter(|(row, _)| row.again == again);
        rows.map(|(_, act)| act).collect()
    };
    let mut acts = known(repeated, true);
    acts.extend(known(fresh, false));
    acts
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

    #[test]
    fn no_key_does_two_things() {
        let mut seen = BTreeSet::new();
        for row in ALL {
            assert!(!row.name.is_empty() && !row.does.is_empty());
            for (key, _) in row.keys {
                assert!(seen.insert((*key as u32, row.ctrl)), "{key:?}");
            }
        }
    }

    #[test]
    fn a_held_key_repeats_only_where_that_is_wanted() {
        let held = [Key::Left, Key::Left, Key::H, Key::Tab, Key::V, Key::L];
        let left = Host(HostKey::Left);
        assert_eq!(acts(&held, &[], false), [left, left]);
        let fresh = [Key::V, Key::Q];
        // Q repeats, so its press is among the repeated ones.
        assert_eq!(
            acts(&[Key::Q], &fresh, false),
            [Host(HostKey::TurnLeft), Host(HostKey::ToggleView)]
        );
    }

    #[test]
    fn undo_wants_the_control_key() {
        assert_eq!(acts(&[], &[Key::Z], true), [Host(HostKey::Undo)]);
        assert_eq!(acts(&[], &[Key::Z], false), []);
        // Another key does the same with it.
        assert_eq!(acts(&[], &[Key::H], true), [Host(HostKey::Log)]);
    }

    #[test]
    fn who_watches_is_not_told_of_what_builds() {
        let names = |watching| -> Vec<&str> { list(watching).iter().map(|row| row[0]).collect() };
        assert!(names(false).contains(&"Ctrl+Z") && !names(true).contains(&"Ctrl+Z"));
        assert!(names(true).contains(&"Tab"));
        assert_eq!(names(false).len(), ALL.len());
    }
}
