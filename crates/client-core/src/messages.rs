//! The client's message table: which `RT3.lng` string each refusal or label
//! uses, and the client's own English where the original has no equivalent
//! (`docs/m9-client-ui.md`, section 6; #144, M9 gap G10).
//!
//! The table holds string **ids**, never the original text: the text is read
//! from the installation's `RT3.lng` at run time, and copies of original
//! strings are never committed. A reason the original does not express keeps
//! the client's own string, marked [`Source::Own`], so a player can tell an
//! engine rule from an original message.

use engine::session::Refusal;

/// How close an original string is to the reason it is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// The original shows this string for the same condition.
    Same,
    /// The nearest original string: the same family of condition, with
    /// wording that is about a slightly different case (named in `note`).
    Near,
}

/// Where a message's text comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// `RT3.lng` string `id`, which takes `placeholders` distinct `%1`, `%2`
    /// … arguments.
    Original { id: u32, fit: Fit, placeholders: u8 },
    /// The client's own English, with no original equivalent.
    Own(&'static str),
}

/// One row of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Message {
    /// The reason's name: an engine refusal's `name()`, a client reason, or
    /// a label.
    pub reason: &'static str,
    pub source: Source,
    /// Why this string, and where it differs from the reason.
    pub note: &'static str,
}

const fn same(reason: &'static str, id: u32, note: &'static str) -> Message {
    Message {
        reason,
        source: Source::Original {
            id,
            fit: Fit::Same,
            placeholders: 0,
        },
        note,
    }
}

const fn near(reason: &'static str, id: u32, note: &'static str) -> Message {
    Message {
        reason,
        source: Source::Original {
            id,
            fit: Fit::Near,
            placeholders: 0,
        },
        note,
    }
}

const fn own(reason: &'static str, text: &'static str) -> Message {
    Message {
        reason,
        source: Source::Own(text),
        note: "the original has no equivalent",
    }
}

/// Every reason the client can show, by name.
pub const TABLE: &[Message] = &[
    // Track drafts and orders (`engine::track::Refusal`).
    own("OutsideMap", "The track leaves the map"),
    near(
        "InWater",
        737,
        "the original refuses a track that begins or ends in water; the engine refuses a point anywhere in water",
    ),
    own("CrossesFootprint", "The track crosses a building"),
    own("TooSharp", "The track bends too sharply"),
    own("TooSteep", "The ground is too steep there"),
    own("TooShort", "The track is too short"),
    own("TooLong", "The track is too long"),
    own("SelfOverlap", "The track crosses itself"),
    near(
        "Unconnected",
        2575,
        "the original lets a company's first track stand alone; the engine's draft needs a snapped end",
    ),
    own("JunctionUnsupported", "Track that came with the save cannot be branched yet"),
    own("LoopUnsupported", "A station cannot be joined to itself"),
    own("OverTrack", "There is track there already"),
    Message {
        reason: "OpenWater",
        source: Source::Original {
            id: 736,
            fit: Fit::Near,
            placeholders: 1,
        },
        note: "before 1895 neither crosses open water; a river is crossed at any time",
    },
    Message {
        reason: "NoRights",
        source: Source::Original {
            id: 739,
            fit: Fit::Same,
            placeholders: 1,
        },
        note: "the original says it of laying track and of running trains",
    },
    own("JoinMismatch", "The track does not join where the order says"),
    // Session orders (`engine::session::Refusal`).
    own("HorizonNotRaised", "The run can only be extended, not shortened"),
    own("NothingToRemove", "There is no track to remove"),
    same(
        "TrainOnTrack",
        423,
        "what the original says where a train is on track that shall go",
    ),
    own("UnknownTrain", "That train is not in this game"),
    near(
        "TooFewStops",
        1355,
        "the original words it for buying a train: a route needs two stations",
    ),
    near(
        "StopNotOnChain",
        3091,
        "the original says a train cannot reach a track waypoint",
    ),
    near(
        "StopsOnDifferentChains",
        1355,
        "the original says every station on a route must be connected",
    ),
    own("RepeatedStop", "A stop repeats the stop before it"),
    Message {
        reason: "TrainNoRights",
        source: Source::Original {
            id: 739,
            fit: Fit::Same,
            placeholders: 1,
        },
        note: "the same text, for the way of a train",
    },
    Message {
        reason: "StationNoRights",
        source: Source::Original {
            id: 2900,
            fit: Fit::Same,
            placeholders: 1,
        },
        note: "the original's refusal of a building",
    },
    own("BadLocomotiveName", "Choose a locomotive"),
    own("BadCarName", "Choose a car"),
    // Reasons the client raises itself.
    same(
        "NoCompany",
        335,
        "laying track before a company is started (the original's text also explains how to start one)",
    ),
    // Labels the design cites (not refusals).
    same("UndoTip", 2044, "the Undo button's tooltip"),
    same("UndoLabel", 3451, "the Undo button's label"),
    same("RotateMapClockwise", 1803, "the rotate-map tooltip"),
    same("RotateMapCounterclockwise", 1804, "the rotate-map tooltip"),
    same("RadarClick", 1783, "the radar's tooltip"),
    same("GradeLegend", 2857, "the track grade colours' tooltip"),
    same(
        "RotateBuildingAuto",
        2207,
        "the editor's automatic building rotation",
    ),
    same(
        "RotateBuildingKeys",
        2208,
        "the editor's rotate-building help: the keys `[` and `]`",
    ),
];

/// The row for a reason's name.
pub fn message(reason: &str) -> Option<&'static Message> {
    TABLE.iter().find(|row| row.reason == reason)
}

/// The row for a refused session order.
pub fn for_refusal(refusal: &Refusal) -> &'static Message {
    message(refusal.name()).expect("every refusal has a row (the table test lists them)")
}

/// The number of distinct `%1`, `%2` … placeholders in an original string.
pub fn placeholders(text: &str) -> u8 {
    let mut seen = [false; 10];
    let bytes = text.as_bytes();
    for window in bytes.windows(2) {
        if window[0] == b'%' && window[1].is_ascii_digit() {
            seen[usize::from(window[1] - b'0')] = true;
        }
    }
    seen.iter().filter(|&&found| found).count() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_distinct_placeholders() {
        assert_eq!(placeholders("no arguments"), 0);
        assert_eq!(placeholders("%1 and %2 and %1 again"), 2);
        assert_eq!(placeholders("100% sure"), 0);
    }

    #[test]
    fn reasons_are_unique_and_ids_are_positive() {
        for (index, row) in TABLE.iter().enumerate() {
            assert!(
                TABLE[index + 1..]
                    .iter()
                    .all(|other| other.reason != row.reason),
                "{} twice",
                row.reason
            );
            if let Source::Original { id, .. } = row.source {
                assert!(id > 0, "{}", row.reason);
            }
            assert!(!row.note.is_empty(), "{}", row.reason);
        }
    }
}
