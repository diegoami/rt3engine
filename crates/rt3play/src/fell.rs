//! What brought the bot down that plays beside the player (#776), written beside the game for
//! whoever mends it: the words of the panic and its place in the source, the version, and which
//! game on which day. No path of the machine and nothing of the user's goes into it.

use std::cell::RefCell;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Once};

use engine::session::Session;

/// What a thread said as it fell.
pub(crate) type Said = Arc<Mutex<Option<String>>>;

thread_local! {
    /// Where this thread's last words go, if anybody asked for them.
    static SAID: RefCell<Option<Said>> = const { RefCell::new(None) };
}

/// Has the last words of this thread kept, if it panics. Others' are told as they were.
pub(crate) fn listen(said: Said) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            SAID.with_borrow(|said| {
                let Some(said) = said else { return };
                let words = info.payload();
                let words = (words.downcast_ref::<&str>().map(|one| one.to_string()))
                    .or_else(|| words.downcast_ref::<String>().cloned());
                let words = words.unwrap_or_else(|| "a panic without words".to_string());
                let place = info.location().map_or(String::new(), |at| {
                    format!("{}:{}:{}", in_the_source(at.file()), at.line(), at.column())
                });
                if let Ok(mut said) = said.lock() {
                    *said = Some(format!("what: {}\nwhere: {place}\n", without_paths(&words)));
                }
            });
            before(info);
        }));
    });
    SAID.set(Some(said));
}

/// A file of the source by its place in the project, or in its own package: what stands before
/// that is where the program was built.
fn in_the_source(file: &str) -> String {
    let file = file.replace('\\', "/");
    if file.starts_with("crates/") {
        return file;
    }
    let from = |mark: &str| {
        file.rfind(mark)
            .map(|at| file[at..].trim_start_matches('/'))
    };
    let short = from("/crates/").or_else(|| from("/library/"));
    let short = short.or_else(|| {
        // `.../registry/src/index/package-1.0/src/file.rs`.
        let (package, _) = file.rsplit_once("/src/")?;
        let at = package.rfind('/').map_or(0, |at| at + 1);
        Some(&file[at..])
    });
    short.unwrap_or(&file).to_string()
}

/// Words without the paths that may stand in them.
fn without_paths(words: &str) -> String {
    let is_a_path = |word: &str| {
        let word = word.trim_matches(|one: char| !one.is_alphanumeric() && !"/\\~%".contains(one));
        let drive = word.as_bytes().get(1) == Some(&b':') && word.len() > 2;
        word.len() > 1 && (word.starts_with(['/', '\\', '~', '%']) || drive)
    };
    let mut out = String::new();
    let mut left = false;
    for word in words.split_inclusive(char::is_whitespace) {
        // A folder's name may have blanks: what goes on after one is of the path too.
        let goes_on = left && word.contains(['/', '\\']);
        if is_a_path(word) || word.contains(":\\") || goes_on {
            if !left {
                out.push_str("(a path) ");
            }
            left = true;
        } else {
            left = false;
            out.push_str(word);
        }
    }
    out.trim_end().to_string()
}

/// The file beside a kept game.
pub fn path_beside(checkpoint: &Path) -> PathBuf {
    checkpoint.with_extension("bot-stopped.txt")
}

/// Adds to the file what was said, of which game and when in it.
pub(crate) fn write(file: &Path, said: Option<&str>, session: &Session) -> std::io::Result<()> {
    let date = session.date();
    let date = date.map_or_else(|| "no date".to_string(), |date| date.to_string());
    let words = format!(
        "The bot beside the player has stopped.\n{}version: rt3engine {}, bot {}\nmap: {}\nseed: {}\n\
         date: {date}, tick {}, {} orders\n\n",
        said.unwrap_or("what: it is not known\n"),
        env!("CARGO_PKG_VERSION"),
        rt3ctl::whose::bot_version(),
        session.world().map_name.trim_end_matches(".gmp"),
        session.seed(),
        session.tick(),
        session.orders().len(),
    );
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?;
    file.write_all(words.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_path_of_a_machine_is_told() {
        let of = [
            ("crates/rt3ctl/src/player.rs", "crates/rt3ctl/src/player.rs"),
            (
                "crates\\rt3ctl\\src\\player.rs",
                "crates/rt3ctl/src/player.rs",
            ),
            (
                "/home/someone/rt3/crates/engine/src/lib.rs",
                "crates/engine/src/lib.rs",
            ),
            (
                "/rustc/0a1b/library/core/src/option.rs",
                "library/core/src/option.rs",
            ),
            (
                "/home/someone/.cargo/registry/src/index-1/serde-1.0/src/de.rs",
                "serde-1.0/src/de.rs",
            ),
        ];
        for (file, told) in of {
            assert_eq!(in_the_source(file), told);
        }
        let words = [
            ("index out of bounds: 3 of 2", "index out of bounds: 3 of 2"),
            ("no file /home/someone/a.json here", "no file (a path) here"),
            (
                "no \"C:\\Users\\Some One\\a.json\": gone",
                "no (a path) gone",
            ),
            ("from Ayr / Dundee, 3/4", "from Ayr / Dundee, 3/4"),
        ];
        for (said, told) in words {
            assert_eq!(without_paths(said), told);
        }
    }
}
