//! The bot sees and does what a person at the window can (#556): each thing it asks the
//! session has a row in `docs/evidence/fair-play-v1.md`, which says where a person has the
//! same. A new call fails here until somebody has looked and written the row.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn sources() -> Vec<PathBuf> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let parts = std::fs::read_dir(src.join("player")).expect("the parts of the player");
    let mut all: Vec<PathBuf> = parts.map(|one| one.expect("a file").path()).collect();
    all.extend(["player.rs", "goal.rs"].map(|name| src.join(name)));
    all
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The names after `session.`, over line ends too, and those of functions whose first
/// argument is the session. Tests and comments are left out.
fn asked(text: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let text = text.split("#[cfg(test)]").next().unwrap_or_default();
    let code: Vec<&str> = (text.lines())
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    let code = code.join("\n");
    let (mut calls, mut handed) = (BTreeSet::new(), BTreeSet::new());
    for (at, _) in code.match_indices("session") {
        let (before, after) = (&code[..at], &code[at + "session".len()..]);
        let whole = !before.bytes().last().is_some_and(is_word);
        if !whole || after.bytes().next().is_some_and(is_word) {
            continue;
        }
        if let Some(rest) = after.trim_start().strip_prefix('.') {
            let rest = rest.trim_start();
            let end = rest.bytes().position(|byte| !is_word(byte));
            calls.insert(rest[..end.unwrap_or(rest.len())].to_string());
            continue;
        }
        let before = before.strip_suffix("self.").unwrap_or(before);
        let before = before.strip_suffix("player.").unwrap_or(before);
        let before = before.strip_suffix("mut ").unwrap_or(before);
        let Some(before) = before.strip_suffix('&') else {
            continue;
        };
        if let Some(before) = before.trim_end().strip_suffix('(') {
            let start = before.bytes().rposition(|byte| !is_word(byte));
            handed.insert(before[start.map_or(0, |at| at + 1)..].to_string());
        }
    }
    handed.remove("");
    (calls, handed)
}

/// The names in the first column of a table under a heading.
fn rows(page: &str, heading: &str) -> BTreeSet<String> {
    let part = page.split(heading).nth(1).expect("the heading");
    let part = part.split("\n## ").next().unwrap_or_default();
    let names = part.lines().filter_map(|line| line.strip_prefix("| `"));
    names
        .filter_map(|line| Some(line.split_once('`')?.0.to_string()))
        .collect()
}

#[test]
fn all_that_the_bot_asks_is_on_the_page() {
    let page = Path::new(env!("CARGO_MANIFEST_DIR"));
    let page = page.join("../../docs/evidence/fair-play-v1.md");
    let page = std::fs::read_to_string(page).expect("the page");
    let (mut calls, mut handed) = (BTreeSet::new(), BTreeSet::new());
    for path in sources() {
        let (some, others) = asked(&std::fs::read_to_string(path).expect("a source"));
        calls.extend(some);
        handed.extend(others);
    }
    assert!(calls.len() > 50, "{calls:?}");
    let told = "say in docs/evidence/fair-play-v1.md where a person sees it";
    assert_eq!(calls, rows(&page, "## Every call"), "{told}");
    let whole = "## Functions that are handed the whole game";
    assert_eq!(handed, rows(&page, whole), "{told}");
}

#[test]
fn a_call_is_found_over_a_line_end_and_not_in_a_comment() {
    let text =
        "let a = self.session\n    .goods(1);\n// session.secret()\nlook(&self.session, 2);\n\
                my_session.no(); #[cfg(test)] session.test()";
    let (calls, handed) = asked(text);
    assert_eq!(Vec::from_iter(calls), ["goods"]);
    assert_eq!(Vec::from_iter(handed), ["look"]);
}
