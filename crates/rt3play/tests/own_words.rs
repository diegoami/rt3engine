//! No sentence of the original's stands in the program (`docs/milestones.md`, C12 of v0.12.0):
//! what it says in the original's words it reads from the installation. Needs `RT3_HOME` and
//! skips without; the search itself is tried on made-up words.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// So many letters in a row are a sentence, or most of one. Shorter ones are names and labels,
/// which cannot be told from any other words for the same thing.
const LONG: usize = 28;

/// Words with single spaces, whatever stood between them.
fn plain(text: &str) -> Vec<char> {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().collect()
}

fn runs(texts: &[String]) -> HashSet<Vec<char>> {
    let all = texts.iter().map(|text| plain(text));
    all.flat_map(|text| text.windows(LONG).map(<[char]>::to_vec).collect::<Vec<_>>())
        .collect()
}

/// The texts between quotation marks of a source file, over the ends of its lines.
fn literals(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut letters = source.chars().peekable();
    while let Some(letter) = letters.next() {
        // A letter by itself may be the mark.
        if letter == '\'' && letters.peek() == Some(&'"') {
            letters.next();
            continue;
        }
        if letter == '/' && letters.peek() == Some(&'/') {
            letters.by_ref().find(|letter| *letter == '\n');
            continue;
        }
        if letter != '"' {
            continue;
        }
        let mut text = String::new();
        while let Some(letter) = letters.next().filter(|letter| *letter != '"') {
            match letter {
                '\\' => match letters.next() {
                    Some('\n' | 'n') | None => text.push(' '),
                    Some(other) => text.push(other),
                },
                other => text.push(other),
            }
        }
        found.push(text);
    }
    found
}

/// The first words of each text of a source file that are among the known ones.
fn taken(source: &str, known: &HashSet<Vec<char>>) -> Vec<String> {
    let texts = literals(source).into_iter();
    texts
        .filter_map(|text| {
            let text = plain(&text);
            let same = text.windows(LONG).find(|run| known.contains(*run))?;
            Some(same.iter().collect())
        })
        .collect()
}

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|ending| ending == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn a_sentence_is_found_wherever_it_stands_in_a_text() {
    let known = runs(&["The quick brown engine jumps over the lazy points.".to_string()]);
    let source = r#"
        // "The quick brown engine jumps over the lazy points." in a comment is a quotation.
        let mark = '"';
        let short = "The quick brown engine";
        let same = "He said \"The quick brown engine jumps \
                    over the lazy points\"";
    "#;
    assert_eq!(taken(source, &known), ["The quick brown engine jumps"]);
}

#[test]
fn no_sentence_of_the_original_stands_in_the_program() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the original's sentences");
        return;
    };
    let bytes = std::fs::read(home.join("Data/Language/RT3.lng")).expect("its words");
    let text: String = bytes.iter().map(|byte| char::from(*byte)).collect();
    let texts: Vec<String> = (text.lines())
        .filter_map(|line| {
            let (from, to) = (line.find('"')?, line.rfind('"')?);
            (to > from).then(|| line[from + 1..to].to_string())
        })
        .collect();
    assert!(texts.len() > 3_000, "{}", texts.len());
    let known = runs(&texts);
    let mut files = Vec::new();
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for one in std::fs::read_dir(crates).expect("the crates") {
        let source = one.expect("a crate").path().join("src");
        if source.is_dir() {
            sources(&source, &mut files);
        }
    }
    assert!(files.len() > 100, "{}", files.len());
    let mut found = Vec::new();
    for file in files {
        let source = std::fs::read_to_string(&file).expect("text");
        let words = taken(&source, &known).into_iter();
        found.extend(words.map(|words| format!("{}: {words}", file.display())));
    }
    assert!(found.is_empty(), "{found:#?}");
}
