//! The bot sees and does what a person at the window can (#556): each thing it asks the
//! session has a row in `docs/evidence/fair-play-v1.md`, which says where a person has the
//! same. A new call fails here until somebody has looked and written the row.
//!
//! What it asks is found in its source in two ways. [`asked`] goes by the word `session`, and is
//! what the page is compared with line by line. It does not see the session under another name
//! (#761), so [`unlisted`] goes by the names of the session's own methods, whatever they are
//! called on: no name for the session can hide a question from it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn sources() -> Vec<PathBuf> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let parts = ["player", "goal"].into_iter().flat_map(|part| {
        let part = std::fs::read_dir(src.join(part)).expect("the parts of the player");
        part.map(|one| one.expect("a file").path())
    });
    let mut all: Vec<PathBuf> = parts.collect();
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

/// A source without its comments.
fn code(text: &str) -> String {
    let lines = text.lines();
    let lines: Vec<&str> = lines
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect();
    lines.join("\n")
}

/// Every place where a name stands as a whole word, with what is before it and after it.
fn places<'a>(code: &'a str, name: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> {
    let split = |(at, _)| (&code[..at], &code[at + name.len()..]);
    code.match_indices(name)
        .map(split)
        .filter(|(before, after)| {
            !before.bytes().last().is_some_and(is_word)
                && !after.bytes().next().is_some_and(is_word)
        })
}

/// The word that a text begins with.
fn word(text: &str) -> &str {
    let end = text.bytes().position(|byte| !is_word(byte));
    &text[..end.unwrap_or(text.len())]
}

/// The methods that a source gives the session, by itself (the public ones) or by a trait.
fn methods(code: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for block in format!("\n{code}").split("\nimpl").skip(1) {
        let (head, body) = block.split_once('{').unwrap_or_default();
        let head = head.split(" where").next().unwrap_or_default().trim();
        if head.rsplit([' ', ':']).next() != Some("Session") {
            continue;
        }
        let body = body.split("\n}").next().unwrap_or_default();
        let by_trait = head.contains(" for ");
        for (before, after) in places(body, "fn") {
            let line = before.rsplit('\n').next().unwrap_or_default().trim();
            if by_trait || line == "pub" || line == "pub const" {
                found.insert(word(after.trim_start()).to_string());
            }
        }
    }
    found
}

/// The public functions of a source that take the session, whatever they call it.
fn takers(code: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for (before, after) in places(code, "fn") {
        let line = before.rsplit('\n').next().unwrap_or_default();
        let head = after.split(['{', ';']).next().unwrap_or_default();
        let takes = head.split("->").next().unwrap_or_default();
        if line.trim_start().starts_with("pub") && places(takes, "Session").next().is_some() {
            found.insert(word(after.trim_start()).to_string());
        }
    }
    found
}

/// What the rest of the program lets the bot ask.
struct Asks {
    methods: BTreeSet<String>,
    takers: BTreeSet<String>,
}

fn asks() -> Asks {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut folders = ["engine", "client-core", "rt3ctl"].map(|name| crates.join(name).join("src"));
    folders.iter_mut().for_each(|one| {
        *one = one.canonicalize().expect("a folder of sources");
    });
    let own: Vec<PathBuf> = (sources().iter())
        .map(|one| one.canonicalize().expect("a source"))
        .collect();
    let mut folders = folders.to_vec();
    let (mut methods, mut takers) = (BTreeSet::new(), BTreeSet::new());
    while let Some(folder) = folders.pop() {
        for one in std::fs::read_dir(folder).expect("a folder") {
            let path = one.expect("a file").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|kind| kind == "rs") && !own.contains(&path) {
                let code = code(&std::fs::read_to_string(path).expect("a source"));
                methods.extend(self::methods(&code));
                takers.extend(self::takers(&code));
            }
        }
    }
    // A new game is no question about one.
    methods.remove("new");
    Asks { methods, takers }
}

/// What the bot asks by a name that is not on the page. A method counts on whatever it is
/// called, but for the bot's own of that name on `self`; and so does a function that takes the
/// session, called or handed on, unless the source gives its name to something of its own.
fn unlisted(source: &str, asks: &Asks, own: &str, page: [&BTreeSet<String>; 2]) -> Vec<String> {
    let mut found = Vec::new();
    for name in asks.methods.difference(page[0]) {
        let its_own = places(own, name).any(|(before, _)| before.ends_with("fn "));
        let asks = places(source, name).any(|(before, after)| {
            let (before, after) = (before.trim_end(), after.trim_start());
            if before.ends_with("::") {
                return !after.starts_with("::");
            }
            let Some(on) = before.strip_suffix('.') else {
                return false;
            };
            let on = on.trim_end();
            let on_self = on.ends_with("self") && !on.ends_with(".self");
            (after.starts_with('(') || after.starts_with("::")) && !(its_own && on_self)
        });
        found.extend(asks.then(|| name.clone()));
    }
    for name in asks.takers.difference(page[1]) {
        let named = ["let ", "let mut ", "fn "];
        let its_own = |before: &str| named.iter().any(|word| before.ends_with(word));
        if places(source, name).any(|(before, _)| its_own(before)) {
            continue;
        }
        let asks = places(source, name).any(|(before, after)| {
            let field = before.trim_end().ends_with('.');
            after.starts_with('(') || !field && after.starts_with([',', ')', ';'])
        });
        found.extend(asks.then(|| name.clone()));
    }
    found
}

/// The bot's own part of a source, without its tests. They stand at the end, and nothing after
/// them: what did would not be read here.
fn played(text: &str) -> String {
    let code = code(text);
    let mut parts = code.split("#[cfg(test)]");
    let first = parts.next().unwrap_or_default().to_string();
    if let Some(tests) = parts.next() {
        let head = tests.trim_start().lines().next().unwrap_or_default();
        assert!(
            head.starts_with("mod ") && head.ends_with("tests {"),
            "{head}"
        );
        let rest = tests.split_once("\n}").expect("the end of the tests").1;
        assert_eq!(rest.trim(), "", "after the tests");
        assert!(parts.next().is_none(), "tests twice");
    }
    first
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
fn nothing_is_asked_under_another_name() {
    let page = Path::new(env!("CARGO_MANIFEST_DIR"));
    let page = page.join("../../docs/evidence/fair-play-v1.md");
    let page = std::fs::read_to_string(page).expect("the page");
    let calls = rows(&page, "## Every call");
    let handed = rows(&page, "## Functions that are handed the whole game");
    let page = [&calls, &handed];
    let asks = asks();
    assert!(asks.methods.len() > 300, "{}", asks.methods.len());
    assert!(asks.takers.contains("offers") && asks.takers.contains("route_order"));
    // Every row but that of the copy, which the compiler writes, is a method that is found.
    let unknown: Vec<&String> = calls.difference(&asks.methods).collect();
    assert_eq!(unknown, ["clone"]);
    let parts = sources().into_iter().map(|path| {
        let text = std::fs::read_to_string(&path).expect("a source");
        (path, played(&text))
    });
    let parts: Vec<(PathBuf, String)> = parts.collect();
    let own: String = parts.iter().map(|(_, code)| code.as_str()).collect();
    for (path, code) in &parts {
        let found = unlisted(code, &asks, &own, page);
        assert!(found.is_empty(), "{}: {found:?}", path.display());
        // Printed so, the session would tell all it has. Two numbers are written that way.
        let code = code.replace("{number:?}", "").replace("{part:?}", "");
        let prints = [":?}", ":#?}", "dbg!"].map(|way| code.contains(way));
        assert_eq!(prints, [false; 3], "{}", path.display());
    }

    // The change that a review found to pass (#761), in the place where it was made, and others
    // of its kind. Each has to be found, whatever the session is called.
    let (_, player) = parts
        .iter()
        .find(|(path, _)| path.ends_with("player.rs"))
        .expect("it");
    let begins = "fn new(session: Session, style: Style, start: i32) -> Player {";
    assert_eq!(player.matches(begins).count(), 1);
    let with = |line: &str| {
        let changed = player.replace(begins, &format!("{begins}\n        {line}"));
        unlisted(&changed, &asks, &own, page)
    };
    assert!(asks.methods.contains("news") && !calls.contains("news"));
    for line in [
        "let _ = session.news();",
        "let inspection = &session; let _ = inspection.news();",
        "let inspection = &session;\n        let _ = inspection\n            .news();",
        "let look = |x: &Session| x.news().len(); look(&session);",
        "let _ = Session::news(&session);",
        "let _ = Some(&session).map(Session::news);",
        "use engine::session::Session as Other; let _ = Other::news(&session);",
    ] {
        assert_eq!(with(line), ["news"], "{line}");
    }
    let taker = (asks.takers.iter()).find(|name| !handed.contains(*name) && !own.contains(*name));
    let taker = taker.expect("a function that the bot does not know");
    let line = format!("let inspection = &session; let _ = other::{taker}(inspection);");
    assert_eq!(with(&line), [taker.as_str()]);
    let line = format!("let _ = Some(&session).map(other::{taker});");
    assert_eq!(with(&line), [taker.as_str()]);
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

/// A game goes by its own dice: what makes them fall otherwise is called by checks alone.
#[test]
fn nothing_plays_with_other_dice() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let all = std::fs::read_dir(crates).expect("the crates");
    let mut folders: Vec<PathBuf> = all
        .map(|one| one.expect("a crate").path().join("src"))
        .collect();
    let mut found = Vec::new();
    while let Some(folder) = folders.pop() {
        let Ok(files) = std::fs::read_dir(folder) else {
            continue;
        };
        for one in files {
            let path = one.expect("a file").path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|kind| kind == "rs") {
                let code = code(&std::fs::read_to_string(&path).expect("a source"));
                // Tests stand at the end of a file.
                let played = code.split("#[cfg(test)]").next().unwrap_or_default();
                if places(played, "with_other_dice").next().is_some() {
                    let name = path.file_name().expect("its name").to_string_lossy();
                    found.push(name.into_owned());
                }
            }
        }
    }
    found.sort();
    // Where it is made, and where it is handed out.
    assert_eq!(found, ["lib.rs", "rng.rs"]);
}
