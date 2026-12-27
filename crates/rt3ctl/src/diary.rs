//! What the scripted player wrote down as it played, said in plain words for one who
//! watches: what it did, and why where it says so. An experiment keeps its diary as
//! `decisions.json` beside the recording.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// The name of the diary beside a recording's `session.json`.
pub const FILE: &str = "decisions.json";

/// What a line of the diary is of, where one can go and look at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum About {
    Line,
    Industry,
}

/// A thing the player did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub tick: u64,
    /// How many orders of the game were given when it was written.
    pub after: usize,
    pub words: String,
    /// A line, a purchase or a loan, and not one of the many small things.
    pub weighty: bool,
    /// The two towns of the line it is about.
    pub ends: Option<[String; 2]>,
    pub about: Option<About>,
}

/// A diary as it was written.
#[derive(Debug, Clone, Default)]
pub struct Diary {
    written: Vec<Value>,
}

impl Diary {
    pub fn len(&self) -> usize {
        self.written.len()
    }

    pub fn is_empty(&self) -> bool {
        self.written.is_empty()
    }

    /// Takes what is new in `written`, which begins with what is there.
    pub(crate) fn go_on(&mut self, written: &[Value]) {
        self.written
            .extend_from_slice(&written[self.written.len()..]);
    }

    /// What was written after the first so many lines.
    pub fn after(&self, lines: usize) -> Diary {
        Diary {
            written: self.written[lines..].to_vec(),
        }
    }

    pub fn append(&mut self, mut more: Diary) {
        self.written.append(&mut more.written);
    }

    pub fn entries(&self) -> Vec<Entry> {
        entries(&self.written)
    }

    /// Writes down beside a kept game what belongs to its first so many orders.
    pub fn save(&self, checkpoint: &Path, orders: usize) -> std::io::Result<()> {
        let of = |one: &&Value| {
            let at = one.get("after_seq").or_else(|| one.get("seq"));
            let at = at.and_then(Value::as_u64);
            at.is_none_or(|at| at <= orders as u64)
        };
        let kept: Vec<&Value> = self.written.iter().filter(of).collect();
        std::fs::write(path_beside(checkpoint), serde_json::to_vec(&kept)?)
    }
}

/// Where the diary of a kept game is: beside a recording's `session.json` under [`FILE`], and
/// beside a game the window keeps under that game's name.
pub fn path_beside(checkpoint: &Path) -> PathBuf {
    match checkpoint.file_name() {
        Some(name) if name == "session.json" => checkpoint.with_file_name(FILE),
        _ => checkpoint.with_extension("diary"),
    }
}

/// The diary beside a recording; empty where there is none that can be read.
pub fn beside(checkpoint: &Path) -> Vec<Entry> {
    let bytes = std::fs::read(path_beside(checkpoint));
    let written = bytes
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<Value>>(&bytes).ok());
    written.map_or_else(Vec::new, |written| entries(&written))
}

/// The entries of a diary, in its order.
pub fn entries(written: &[Value]) -> Vec<Entry> {
    let number = |one: &Value, name: &str| one.get(name).and_then(Value::as_u64);
    let mut entries = Vec::new();
    for one in written {
        let (Some(note), Some(tick), Some(after)) = (
            one.get("note").and_then(Value::as_str),
            number(one, "tick"),
            number(one, "after_seq"),
        ) else {
            continue;
        };
        // The forecast a line was chosen by stands in an entry of its own, after the line's.
        let plan = written.iter().find(|plan| {
            let route = plan.get("route").and_then(Value::as_array);
            let ends = route.map(|route| route.iter().filter_map(Value::as_str));
            number(plan, "tick") == Some(tick)
                && number(plan, "first_seq").is_some_and(|first| first <= after)
                && number(plan, "after_seq").is_some_and(|last| after <= last)
                && ends.is_some_and(|mut ends| ends.all(|end| note.contains(end)))
        });
        let earns = plan.and_then(|plan| plan.get("expected_net")?.as_f64());
        if let Some((words, weighty)) = plain(note, earns) {
            entries.push(Entry {
                tick,
                after: after as usize,
                words,
                weighty,
                ends: ends(note),
                about: about(note),
            });
        }
    }
    entries
}

fn about(note: &str) -> Option<About> {
    if note.starts_with("laid ") && !note.starts_with("laid a second track") {
        return Some(About::Line);
    }
    note.starts_with("bought a ").then_some(About::Industry)
}

/// The towns of a note of a line or of a train on it.
fn ends(note: &str) -> Option<[String; 2]> {
    let line = match note.strip_prefix("laid ") {
        Some(rest) => {
            let rest = rest.rsplit_once('$')?.0.trim_end_matches([' ', ',']);
            let after = [" for the goal", " to join a town", " for its miles", " for"];
            let mut after = after.into_iter();
            after.find_map(|end| rest.strip_suffix(end)).unwrap_or(rest)
        }
        None => note.strip_prefix("another train from ")?,
    };
    let (from, to) = line.split_once(" to ")?;
    Some([from.to_string(), to.to_string()])
}

/// A note in plain words, and whether it is a weighty one. `earns` is what the line it is of
/// was reckoned to bring a year. `None` for a note that says nothing to one who watches.
fn plain(note: &str, earns: Option<f64>) -> Option<(String, bool)> {
    let hopes = match earns {
        Some(sum) => format!(" It should earn about ${:.0}K a year.", sum / 1_000.0),
        None => String::new(),
    };
    let weighty = |words: String| Some((words, true));
    let small = |words: String| Some((words, false));
    if note.starts_with("Dispatch train") {
        return None;
    }
    if let Some(rest) = note.strip_prefix("looked at ") {
        let (some, all) = rest.trim_end_matches(" towns").split_once(" of ")?;
        return small(format!(
            "Compares {some} of the map's {all} towns for its next line."
        ));
    }
    if let Some(line) = note.strip_prefix("another train from ") {
        return small(format!("Another train from {line}.{hopes}"));
    }
    if let Some(rest) = note.strip_prefix("laid ") {
        // The price stands last, after "for" or a comma.
        let (line, price) = rest.rsplit_once('$')?;
        let line = line.trim_end_matches([' ', ',']).trim_end_matches(" for");
        let (line, why) = [
            (" for the goal", " The goal asks for it."),
            (" to join a town", " The goal counts the towns it joins."),
            (" for its miles", " The goal counts the miles of track."),
        ]
        .into_iter()
        .find_map(|(end, why)| Some((line.strip_suffix(end)?, why)))
        .unwrap_or((line, &hopes));
        let what = match line {
            "track into the country" => "Track into the country".to_string(),
            _ if line.starts_with("a second track beside ") => {
                let pieces = line.split_whitespace().nth(4)?.parse::<u32>().ok()?;
                let miles = pieces.div_ceil(2);
                let words = format!("A second track over {miles} miles for ${price}.");
                return weighty(format!("{words} Trains can pass each other there."));
            }
            _ => format!("A new line from {line}"),
        };
        return weighty(format!("{what} for ${price}.{why}"));
    }
    if let Some(loan) = note.strip_prefix("borrowed ") {
        let why = match loan.contains("to buy") {
            true => "",
            false => " What it wants to build should earn more than that costs.",
        };
        return weighty(format!("Borrows {}.{why}", loan.replace(" %", "%")));
    }
    if let Some(rest) = note.strip_prefix("answered question ") {
        let (_, answer) = rest.split_once(": ")?;
        let (one, _) = answer.split_once(" of ")?;
        return small(format!(
            "Answers the map's question with the answer in place {one}."
        ));
    }
    for (did, does, big) in [
        ("bought the rights in ", "Buys the right to build in ", true),
        ("bought ", "Buys ", true),
        ("sold ", "Sells ", true),
        ("built ", "Builds ", false),
        ("repaid ", "Pays back ", false),
        ("took down ", "Takes down ", false),
        ("offered ", "Offers ", true),
        ("set the dividend to ", "Sets the dividend to ", false),
        ("declared bankruptcy", "Declares bankruptcy", true),
        (
            "the company bought shares back",
            "The company buys shares back",
            false,
        ),
    ] {
        if let Some(rest) = note.strip_prefix(did) {
            return Some((format!("{does}{}.", with_article(rest)), big));
        }
    }
    let crashed = note.strip_prefix("train ");
    let crashed = crashed.and_then(|rest| rest.strip_suffix(" crashed"));
    match crashed {
        Some(train) => weighty(format!("Train {train} is lost in an accident.")),
        None => small(format!("{}.", capital(note))),
    }
}

/// "a iron mine" as one says it.
fn with_article(words: &str) -> String {
    let rest = words.strip_prefix("a ");
    let vowel = rest.filter(|rest| rest.starts_with(['a', 'e', 'i', 'o', 'u']));
    vowel.map_or_else(|| words.to_string(), |rest| format!("an {rest}"))
}

fn capital(words: &str) -> String {
    let mut letters = words.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn said(note: &str) -> Option<String> {
        plain(note, None).map(|(words, _)| words)
    }

    #[test]
    fn a_note_is_said_in_plain_words() {
        for (note, words) in [
            (
                "looked at 41 of 42 towns",
                "Compares 41 of the map's 42 towns for its next line.",
            ),
            (
                "laid Oslo to Bergen for $686K",
                "A new line from Oslo to Bergen for $686K.",
            ),
            (
                "laid Oslo to Bergen for the goal, $1355K",
                "A new line from Oslo to Bergen for $1355K. The goal asks for it.",
            ),
            (
                "laid a second track beside 36 pieces, $35K",
                "A second track over 18 miles for $35K. Trains can pass each other there.",
            ),
            (
                "borrowed $500K at 7 %",
                "Borrows $500K at 7%. What it wants to build should earn more than that costs.",
            ),
            (
                "bought a iron mine for $140K",
                "Buys an iron mine for $140K.",
            ),
            (
                "bought the rights in Britain",
                "Buys the right to build in Britain.",
            ),
            ("train 33 crashed", "Train 33 is lost in an accident."),
            (
                "answered question 8: 1 of 2",
                "Answers the map's question with the answer in place 1.",
            ),
            ("something new", "Something new."),
        ] {
            assert_eq!(said(note).as_deref(), Some(words));
        }
        assert_eq!(said("Dispatch train 7 from Oslo to Bergen"), None);
    }

    #[test]
    fn a_line_has_its_two_towns() {
        let both = Some(["Oslo".to_string(), "Bergen".to_string()]);
        for note in [
            "laid Oslo to Bergen for $686K",
            "laid Oslo to Bergen for the goal, $1355K",
            "laid Oslo to Bergen to join a town, $300K",
            "another train from Oslo to Bergen",
        ] {
            assert_eq!(ends(note), both, "{note}");
        }
        for note in [
            "laid track into the country, $90K",
            "laid a second track beside 36 pieces, $35K",
            "borrowed $500K at 7 %",
        ] {
            assert_eq!(ends(note), None, "{note}");
        }
    }

    #[test]
    fn a_line_is_told_with_what_it_was_chosen_for() {
        let written = [
            json!({"tick": 30, "action": {"buy-train": {}}, "seq": 4}),
            json!({"tick": 30, "after_seq": 4, "note": "laid Oslo to Bergen for $686K"}),
            json!({"tick": 30, "after_seq": 5, "note": "another train from Oslo to Voss"}),
            json!({"tick": 30, "first_seq": 2, "after_seq": 6, "route": ["Oslo", "Bergen"],
                   "expected_net": 517_115.3}),
        ];
        let entries = entries(&written);
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entries[0].words,
            "A new line from Oslo to Bergen for $686K. It should earn about $517K a year."
        );
        assert_eq!((entries[0].tick, entries[0].after), (30, 4));
        assert!(entries[0].weighty);
        assert_eq!(entries[1].words, "Another train from Oslo to Voss.");
        assert_eq!(
            [entries[0].about, entries[1].about],
            [Some(About::Line), None]
        );
        assert_eq!(about("bought a iron mine for $140K"), Some(About::Industry));
        assert_eq!(about("bought the rights in Britain"), None);
    }
}
