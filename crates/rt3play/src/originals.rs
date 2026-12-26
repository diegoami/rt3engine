//! The original's own saved games, as games to go on from (#603,
//! `docs/evidence/save-state-import-v1.md`). They are only ever read: a game begun from one
//! keeps a copy of it beside its own files, and is played from that.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use engine::session::Session;
use rt3_kit::formats::{V9701, V9801, V9901};
use rt3_kit::profile::{Profile, Rules};
use rt3_kit::save::{self, sha256};
use rt3ctl::session_cmd::try_import;

use crate::launch::{run_of, About, LONG, SEED};

/// The original's folder of saved games in its installation, and their ending.
const FOLDER: &str = "Saved Games";
const ENDING: &str = "gms";

/// A saved game of the original, as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Original {
    pub path: PathBuf,
    /// The file's name without its ending.
    pub name: String,
    /// `British Isles, February 1829`, or why it is none for the shown version.
    pub about: Result<String, String>,
}

/// One that was looked into: what a game begun from it would be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    pub about: About,
    /// The map, without its ending.
    pub map: String,
    /// The company and what it has, or that there is none yet.
    pub company: String,
    pub level: Option<&'static str>,
    /// The file's digest and size as it was looked into.
    digest: [u8; 32],
    pub bytes: usize,
    /// An event of 1.05 has put a locomotive on sale, which is another one in 1.06.
    pub other_locomotive: bool,
}

impl Original {
    /// A file as the list shows it, by its beginning alone.
    pub fn of(path: &Path, profile: Profile) -> Original {
        let name = path.file_stem().unwrap_or_default();
        Original {
            path: path.to_path_buf(),
            name: name.to_string_lossy().into_owned(),
            about: heading(path, profile),
        }
    }

    /// Reads the whole file and tries what a game begun from it would be. Nothing is written.
    pub fn look(&self, root: &Path, profile: Profile) -> Result<Look, String> {
        let bytes = read(&self.path)?;
        let session = try_import(&run_of(profile), root, &self.path, &bytes, (LONG, SEED))
            .map_err(|refusal| explain(&refusal))?;
        let read = save::heading(&bytes).ok_or_else(unreadable)?;
        let of_1_05 = read.version != V9901 && profile.rules() != Rules::V105;
        let mut sums = session.standing_sums().into_iter();
        Ok(Look {
            company: company(&session, &bytes),
            level: session.level().map(|level| level.name()),
            map: stem(&read.source_map).to_string(),
            about: About::of(&session),
            digest: sha256(&bytes),
            bytes: bytes.len(),
            other_locomotive: of_1_05
                && sums
                    .any(|(what, ..)| what.starts_with("available ") || what.starts_with("cost ")),
        })
    }
}

/// A map's name without its ending, whatever its letters.
fn stem(map: &str) -> &str {
    let end = map.len().saturating_sub(4);
    match map.get(end..) {
        Some(ending) if ending.eq_ignore_ascii_case(".gmp") => &map[..end],
        _ => map,
    }
}

fn heading(path: &Path, profile: Profile) -> Result<String, String> {
    let file = fs::File::open(path).map_err(|_| "cannot be read".to_string())?;
    let mut bytes = Vec::new();
    file.take(save::HEADING_BYTES as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "cannot be read".to_string())?;
    let read = save::heading(&bytes).ok_or("no saved game")?;
    match (read.version, profile.rules()) {
        (V9901, Rules::V105) => return Err("a save of 1.06".to_string()),
        (V9801, Rules::Community106) => return Err("a save of 1.05".to_string()),
        (V9701 | V9801 | V9901, _) => {}
        _ => return Err("no saved game".to_string()),
    }
    let date = engine::session::ScenarioDate {
        year: u32::from(read.date.year),
        month: read.date.month,
    };
    Ok(format!("{}, {date}", stem(&read.source_map)))
}

/// The saves of an installation, the newest first; those of a run of the original are where
/// it writes them.
pub fn find(root: &Path, profile: Profile) -> Vec<Original> {
    let is = |path: &Path, wanted: &str| {
        let name = path.file_name();
        name.is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(wanted))
    };
    let within = |folder: &Path| -> Vec<PathBuf> {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).collect()
    };
    let folders = within(root).into_iter().filter(|path| is(path, FOLDER));
    let mut found: Vec<(SystemTime, PathBuf)> = folders
        .flat_map(|folder| within(&folder))
        .filter(|path| is_a_save(path) && path.is_file())
        .map(|path| {
            let saved = fs::metadata(&path).and_then(|data| data.modified());
            (saved.unwrap_or(SystemTime::UNIX_EPOCH), path)
        })
        .collect();
    found.sort_by(|(a, x), (b, y)| b.cmp(a).then_with(|| x.cmp(y)));
    found
        .iter()
        .map(|(_, path)| Original::of(path, profile))
        .collect()
}

/// Whether a file is one of the original's saved games by its name.
pub fn is_a_save(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ending| ending.eq_ignore_ascii_case(ENDING))
}

/// The company in a line: its name, cash, track and trains.
fn company(session: &Session, bytes: &[u8]) -> String {
    let of = |count: usize, what: &str| match count {
        1 => format!("1 {what}"),
        count => format!("{count} {what}s"),
    };
    let named = rt3_kit::companies::read(bytes).and_then(|all| {
        let own = session.books()?.id;
        let mut all = all.records.into_iter();
        let one = all.find(|one| one.data[..4] == own.to_le_bytes())?;
        rt3_kit::companies::name(&one).map(str::to_owned)
    });
    let cash = session.books().map_or(0.0, |books| books.cash());
    let cash = rt3ctl::goal::money(cash);
    match named {
        None => format!(
            "You have no company in this save yet. One is founded as you begin, with {cash}."
        ),
        Some(name) => format!(
            "{name}: {cash}, {}, {}.",
            of(session.track_count(None).pieces.div_ceil(2), "mile"),
            of(session.trains().len(), "train")
        ),
    }
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("This file cannot be read: {error}."))
}

/// Copies a save that was looked into beside a new game, and checks the copy. The save itself
/// is only read; a file that is there is never written over.
pub fn copy(original: &Original, look: &Look, to: &Path) -> Result<(), String> {
    let bytes = read(&original.path)?;
    if sha256(&bytes) != look.digest {
        return Err("This save has changed since it was looked at. Choose it again.".to_string());
    }
    let written = fs::File::options()
        .write(true)
        .create_new(true)
        .open(to)
        .and_then(|mut file| {
            file.write_all(&bytes)?;
            file.sync_all()
        });
    let whole = written.is_ok() && fs::read(to).is_ok_and(|copy| sha256(&copy) == look.digest);
    if whole {
        return Ok(());
    }
    if !matches!(&written, Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists) {
        let _ = fs::remove_file(to);
    }
    Err(format!(
        "The save could not be copied beside your games. It takes {} there.",
        size(look.bytes)
    ))
}

/// `15 MB`.
pub fn size(bytes: usize) -> String {
    format!("{} MB", bytes.div_ceil(1_000_000))
}

fn unreadable() -> String {
    "This file cannot be read as a saved game of Railroad Tycoon 3.".to_string()
}

/// Why no game can begin from a save, in words for the player with what to do.
pub fn explain(refusal: &str) -> String {
    let has = |part: &str| refusal.contains(part);
    if has("a save of the community patch 1.06") {
        "This is a save of RT3 1.06. Change the version with the button below.".to_string()
    } else if has("a save of 1.05 with one of its eight") {
        "This is a save of RT3 1.05 with a locomotive that rt3engine cannot take into 1.06 yet. \
         Change the version with the button below."
            .to_string()
    } else if has("a sandbox game") {
        "This is a sandbox game. rt3engine goes on with games of a scenario only.".to_string()
    } else if has("several persons") {
        "Several people play in this game. rt3engine goes on with games of one player only."
            .to_string()
    } else if has("you have no company in this save") {
        "You have no company in this save. Found one in the original, save again, and choose \
         that save here."
            .to_string()
    } else if has("which only 1.06 knows") {
        "This save uses a rule of 1.06 that rt3engine does not play yet.".to_string()
    } else if has("does not have: ") || has("no known type") || has("that is not there") {
        "This save needs data that this installation does not have.".to_string()
    } else {
        unreadable()
    }
}

/// What a game begun from any save goes without, for the page before it starts.
pub const LEFT_OUT: &str = "Not taken over: goods aboard trains, passengers on their way, how \
     far an upgrade of an industry has come, and shares of other companies you sold short. A \
     question of the scenario that was open when you saved is not asked again; it is not in the \
     original either.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_is_named_without_its_ending() {
        assert_eq!(stem("British Isles.gmp"), "British Isles");
        assert_eq!(stem("Go West!.GMP"), "Go West!");
        assert_eq!(stem("odd"), "odd");
    }

    #[test]
    fn a_size_is_never_told_too_small() {
        assert_eq!(size(15_100_000), "16 MB");
        assert_eq!(size(1), "1 MB");
    }
}
