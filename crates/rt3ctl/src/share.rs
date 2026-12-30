//! A recorded game in one file that can be given to others (#653, #657): the session, its
//! orders, and beside them what the player wrote and the result, as texts. Nothing of the
//! original is in it: whoever watches it needs an installation of their own.
//!
//! A shared file comes from anybody. What it holds is written under names that are chosen
//! here, it can only begin from a map of the installation by its plain name, and the rest is
//! checked as any kept game is.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use serde_json::{json, Value};

use crate::diary;
use crate::session_cmd::{check_shared, map_name};

/// The ending of a shared file's name.
pub const ENDING: &str = "rt3game";
const FORMAT: &str = "rt3engine-shared-game";
/// The largest file that is read: a long game has some 3 MB.
const MOST_BYTES: u64 = 64 << 20;

/// A recorded game's texts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shared {
    session: String,
    orders: String,
    decisions: Option<String>,
    result: Option<String>,
    /// The log's file name, which the session is bound to.
    log: String,
}

/// A shared game's files in a folder of their own, for as long as this is held.
#[derive(Debug)]
pub struct Unpacked {
    folder: PathBuf,
    pub checkpoint: PathBuf,
    pub log: PathBuf,
}

impl Drop for Unpacked {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// The checkpoint and the log of a recorded game: in an experiment's folder, or beside each
/// other as the window keeps its games.
pub fn pair_of(game: &Path) -> (PathBuf, PathBuf) {
    if game.is_dir() {
        return (game.join("session.json"), game.join("orders.jsonl"));
    }
    let log = match game.file_name() {
        Some(name) if name == "session.json" => game.with_file_name("orders.jsonl"),
        _ => game.with_extension("orders.jsonl"),
    };
    (game.to_path_buf(), log)
}

fn text_of(path: &Path) -> Result<String, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let bytes = std::fs::read(path).map_err(|error| format!("{name}: {error}"))?;
    String::from_utf8(bytes).map_err(|_| format!("{name} is no text"))
}

impl Shared {
    /// Reads a recording's folder, or a game the window keeps by its `.json`. Only the four
    /// files are read, whatever else lies there.
    pub fn read(game: &Path) -> Result<Shared, String> {
        let (checkpoint, log) = pair_of(game);
        let beside = |path: PathBuf| path.is_file().then(|| text_of(&path)).transpose();
        let result = match checkpoint.file_name() {
            Some(name) if name == "session.json" => {
                beside(checkpoint.with_file_name("result.json"))?
            }
            _ => None,
        };
        let shared = Shared {
            session: text_of(&checkpoint)?,
            orders: text_of(&log)?,
            decisions: beside(diary::path_beside(&checkpoint))?,
            result,
            log: String::new(),
        };
        shared.checked()
    }

    /// The same from a shared file's bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Shared, String> {
        let value: Value = serde_json::from_slice(bytes)
            .map_err(|_| "This file is no shared game of rt3engine.".to_string())?;
        let fields = value.as_object().filter(|_| value["format"] == FORMAT);
        let fields = fields.ok_or("This file is no shared game of rt3engine.")?;
        if value["version"] != 1 {
            return Err("This game was shared by another version of rt3engine.".to_string());
        }
        let known = [
            "format",
            "version",
            "session",
            "orders",
            "decisions",
            "result",
        ];
        if let Some(other) = fields.keys().find(|name| !known.contains(&name.as_str())) {
            return Err(format!(
                "This shared game holds {other:?}, which none does."
            ));
        }
        let text = |name: &str| match fields.get(name) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text.clone())),
            Some(_) => Err(format!("This shared game's {name} is no text.")),
        };
        let needed = |name: &str| {
            text(name)?.ok_or_else(|| format!("This shared game has no {name}: it is not whole."))
        };
        let shared = Shared {
            session: needed("session")?,
            orders: needed("orders")?,
            decisions: text("decisions")?,
            result: text("result")?,
            log: String::new(),
        };
        shared.checked()
    }

    pub fn open(file: &Path) -> Result<Shared, String> {
        let read = |error: std::io::Error| format!("{}: {error}", file.display());
        if std::fs::metadata(file).map_err(read)?.len() > MOST_BYTES {
            return Err("This file is too large to be a shared game.".to_string());
        }
        Shared::from_bytes(&std::fs::read(file).map_err(read)?)
    }

    /// Refuses what is no whole game that begins from a map, and takes the log's name.
    fn checked(mut self) -> Result<Shared, String> {
        let session: Value = serde_json::from_str(&self.session)
            .map_err(|_| "The game's session cannot be read.".to_string())?;
        let map = session["boot"].get("map").and_then(Value::as_str);
        let map = map.ok_or(
            "This game was begun from a saved game of the original, which nobody else has: it \
             cannot be shared.",
        )?;
        if map_name(map).ok().as_deref() != Some(map) {
            return Err("The game's map has no plain name.".to_string());
        }
        let log = session["log"].as_str().unwrap_or_default();
        let plain = |letter: char| letter.is_ascii_alphanumeric() || "-_.".contains(letter);
        if !log.ends_with("orders.jsonl") || !log.chars().all(plain) || log.starts_with('.') {
            return Err("The game's list of orders has no plain name.".to_string());
        }
        self.log = log.to_string();
        check_shared(self.session.as_bytes(), self.orders.as_bytes())
            .map_err(|refusal| refusal.to_string())?;
        let is = |text: &Option<String>, right: fn(&Value) -> bool| {
            text.as_ref().is_none_or(|text| {
                serde_json::from_str::<Value>(text).is_ok_and(|value| right(&value))
            })
        };
        if !is(&self.decisions, Value::is_array) || !is(&self.result, Value::is_object) {
            return Err("What was written beside the game cannot be read.".to_string());
        }
        Ok(self)
    }

    /// The shared file.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut value = json!({
            "format": FORMAT,
            "version": 1,
            "session": self.session,
            "orders": self.orders,
        });
        for (name, text) in [("decisions", &self.decisions), ("result", &self.result)] {
            if let Some(text) = text {
                value[name] = json!(text);
            }
        }
        let mut text = value.to_string();
        text.push('\n');
        text.into_bytes()
    }

    /// Writes the game into a new folder of its own under `parent`.
    pub fn unpack(&self, parent: &Path) -> Result<Unpacked, String> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let folder = parent.join(format!(
            "rt3engine-shared-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let failed = |error: std::io::Error| format!("The shared game cannot be opened: {error}");
        std::fs::create_dir(&folder).map_err(failed)?;
        let files = Unpacked {
            checkpoint: folder.join("session.json"),
            log: folder.join(&self.log),
            folder,
        };
        std::fs::write(&files.checkpoint, &self.session).map_err(failed)?;
        std::fs::write(&files.log, &self.orders).map_err(failed)?;
        if let Some(decisions) = &self.decisions {
            let path = diary::path_beside(&files.checkpoint);
            std::fs::write(path, decisions).map_err(failed)?;
        }
        Ok(files)
    }
}

/// The name of a folder where recorded games are looked for beside the program.
pub const LAB: &str = "rt3engine-lab";
/// How many files and folders are looked at for one place, so that a large one takes no time.
const MOST_LOOKED_AT: usize = 4_000;

/// A recorded game that was found, by what its files say. It is checked when it is watched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The shared file, or the recording's folder.
    pub path: PathBuf,
    pub map: String,
    /// The number of the bot's game.
    pub seed: Option<u64>,
    /// How it ended, as `gold in February 1968`.
    pub outcome: Option<String>,
    /// The content it was played with, by its profile's name.
    pub profile: Option<String>,
    /// The digests of its orders and of the state it ends with: two with the same are one game.
    pub digests: Option<[String; 2]>,
}

impl Found {
    /// What a shared file or a recording's folder says of itself; `None` for anything else.
    pub fn at(path: &Path) -> Option<Found> {
        let read = |path: &Path| serde_json::from_slice::<Value>(&std::fs::read(path).ok()?).ok();
        let (session, result) = if path.is_dir() {
            if !path.join("orders.jsonl").is_file() {
                return None;
            }
            (
                read(&path.join("session.json"))?,
                read(&path.join("result.json")),
            )
        } else {
            if path.extension()? != ENDING || std::fs::metadata(path).ok()?.len() > MOST_BYTES {
                return None;
            }
            let file = read(path).filter(|file| file["format"] == FORMAT)?;
            let part = |name: &str| serde_json::from_str::<Value>(file[name].as_str()?).ok();
            (part("session")?, part("result"))
        };
        let digest = |name: &str| session[name].as_str().map(str::to_string);
        let outcome = result.as_ref().and_then(|result| {
            let words = result["finish"]["scenario"].as_str()?;
            Some(words.to_string())
        });
        Some(Found {
            path: path.to_path_buf(),
            map: session["boot"]["map"].as_str()?.to_string(),
            seed: session["boot"]["seed"]
                .as_u64()
                .filter(|_| result.is_some()),
            outcome,
            profile: session["profile"]["id"].as_str().map(str::to_string),
            digests: digest("log_sha256")
                .zip(digest("state_sha256"))
                .map(Into::into),
        })
    }
}

/// The recorded games in some places and in each one's folder [`LAB`], wins first. In a place
/// itself they lie at once or one folder down, in the other as deep as four. A game that lies
/// there twice, as a file and as its folder, is one.
pub fn find(places: &[PathBuf]) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let labs = places.iter().map(|place| (place.join(LAB), 4));
    let own = places.iter().map(|place| (place.clone(), 1));
    for (place, depth) in labs.chain(own) {
        let mut left = MOST_LOOKED_AT;
        let mut folders = vec![(place, depth)];
        while let Some((folder, depth)) = folders.pop() {
            let Ok(all) = std::fs::read_dir(&folder) else {
                continue;
            };
            for entry in all.flatten() {
                if left == 0 {
                    break;
                }
                left -= 1;
                // A link is not followed: it can lead anywhere, and back.
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                let path = entry.path();
                if kind.is_symlink() {
                    continue;
                }
                match Found::at(&path) {
                    Some(one) => {
                        if seen.insert(path.canonicalize().unwrap_or(path)) {
                            found.push(one);
                        }
                    }
                    None if kind.is_dir() && depth > 0 => folders.push((path, depth - 1)),
                    None => {}
                }
            }
        }
    }
    let rank = |one: &Found| {
        let words = one.outcome.as_deref().unwrap_or("");
        let medals = ["gold", "silver", "bronze"];
        medals
            .iter()
            .position(|medal| words.starts_with(medal))
            .unwrap_or(medals.len())
    };
    found.sort_by(|a, b| {
        let by = rank(a).cmp(&rank(b)).then_with(|| a.map.cmp(&b.map));
        // A file before the folder it was made of.
        let place = |one: &Found| (one.seed, one.path.is_dir());
        by.then_with(|| place(a).cmp(&place(b)))
            .then_with(|| a.path.cmp(&b.path))
    });
    let mut games = std::collections::BTreeSet::new();
    found.retain(|one| match &one.digests {
        Some(digests) => games.insert((one.map.clone(), digests.clone())),
        None => true,
    });
    found
}

/// `rt3ctl experiment pack <game> <file>`: a file that is there is not written over.
pub(crate) fn pack(args: &[String]) -> Result<Value, String> {
    use std::io::Write;
    let [game, file] = args else {
        return Err(
            "pack takes a recording and the file to write: experiment pack \
                    <folder | game.json> <file.rt3game>"
                .to_string(),
        );
    };
    let file = Path::new(file);
    if file.extension().is_none_or(|ending| ending != ENDING) {
        return Err(format!("the file's name ends in .{ENDING}"));
    }
    crate::durable::refuse_file_in_an_installation(None, file)?;
    let bytes = Shared::read(Path::new(game))?.to_bytes();
    let failed = |error: std::io::Error| format!("{}: {error}", file.display());
    let mut out = std::fs::File::create_new(file).map_err(failed)?;
    out.write_all(&bytes).map_err(failed)?;
    Ok(json!({"file": file.display().to_string(), "bytes": bytes.len()}))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SESSION: &str = include_str!("../../../tools/fixtures/session-bridges-1/checkpoint.json");
    const ORDERS: &str = include_str!("../../../tools/fixtures/session-bridges-1/orders.jsonl");

    fn game() -> Shared {
        let game = Shared {
            session: SESSION.to_string(),
            orders: ORDERS.to_string(),
            decisions: Some("[]".to_string()),
            result: None,
            log: String::new(),
        };
        game.checked().expect("a whole game")
    }

    fn changed(name: &str, value: Value) -> Result<Shared, String> {
        let mut file: Value = serde_json::from_slice(&game().to_bytes()).expect("json");
        file[name] = value;
        Shared::from_bytes(file.to_string().as_bytes())
    }

    /// The session with a member changed, in the form it is written in.
    fn session(change: impl Fn(&mut Value)) -> Value {
        let mut value: Value = serde_json::from_str(SESSION).expect("json");
        change(&mut value);
        json!(serde_json::to_string_pretty(&value).expect("json") + "\n")
    }

    #[test]
    fn a_shared_game_is_the_same_game_again() {
        let shared = game();
        let again = Shared::from_bytes(&shared.to_bytes()).expect("it reads");
        assert_eq!(again, shared);
        let files = again.unpack(&std::env::temp_dir()).expect("a folder");
        assert_eq!(std::fs::read_to_string(&files.checkpoint).unwrap(), SESSION);
        assert_eq!(std::fs::read_to_string(&files.log).unwrap(), ORDERS);
        // Packed again from there it is the same file, whatever lies beside.
        std::fs::write(files.folder.join("walkthrough.md"), "words").unwrap();
        std::fs::write(files.folder.join(".a.lock"), "").unwrap();
        let packed = Shared::read(&files.folder).expect("it packs").to_bytes();
        assert_eq!(packed, shared.to_bytes());
        assert!(!String::from_utf8(packed).unwrap().contains("words"));
        let folder = files.folder.clone();
        drop(files);
        assert!(!folder.exists(), "nothing is left");
    }

    #[test]
    fn a_file_from_a_stranger_names_no_other_file() {
        assert!(changed("version", json!(1)).is_ok());
        assert!(changed("version", json!(2))
            .unwrap_err()
            .contains("another version"));
        assert!(changed("format", json!("x"))
            .unwrap_err()
            .contains("no shared game"));
        assert!(changed("run.exe", json!("x"))
            .unwrap_err()
            .contains("run.exe"));
        assert!(changed("orders", json!(3)).is_err());
        assert!(changed("orders", Value::Null).is_err());
        assert!(changed("decisions", json!("{}")).is_err(), "no list");
        assert!(changed("result", json!("[]")).is_err(), "no result");
        for log in [
            "../orders.jsonl",
            "/tmp/orders.jsonl",
            "a/orders.jsonl",
            ".orders.jsonl",
            "",
        ] {
            let session = session(|value| value["log"] = json!(log));
            let refused = changed("session", session).unwrap_err();
            assert!(refused.contains("list of orders"), "{log}: {refused}");
        }
        for map in ["../Go West!", "a/b", "C:\\b", "", "Go West!.gmp"] {
            let session = session(|value| value["boot"]["map"] = json!(map));
            let refused = changed("session", session).unwrap_err();
            assert!(refused.contains("no plain name"), "{map}: {refused}");
        }
        // One that was begun from a save would read a file by its path.
        let session = session(|value| {
            let boot = value["boot"].as_object_mut().expect("a boot");
            boot.remove("map");
            boot.insert("save".to_string(), json!("/home/somebody/a.gms"));
        });
        let refused = changed("session", session).unwrap_err();
        assert!(refused.contains("cannot be shared"), "{refused}");
    }

    #[test]
    fn packing_writes_one_new_file_and_says_why_it_does_not() {
        let files = game().unpack(&std::env::temp_dir()).expect("a folder");
        let words = |path: &Path| path.to_str().expect("a path").to_string();
        let (from, to) = (words(&files.folder), files.folder.join("win.rt3game"));
        let made = pack(&[from.clone(), words(&to)]).expect("it packs");
        assert_eq!(made["bytes"], json!(game().to_bytes().len()));
        assert_eq!(Shared::open(&to).expect("it reads"), game());

        std::fs::write(&to, "mine").unwrap();
        assert!(pack(&[from.clone(), words(&to)]).is_err());
        assert_eq!(
            std::fs::read(&to).unwrap(),
            b"mine",
            "it is not written over"
        );
        let other = files.folder.join("win.zip");
        let refused = pack(&[from.clone(), words(&other)]).unwrap_err();
        assert!(refused.contains(".rt3game"), "{refused}");
        assert!(pack(std::slice::from_ref(&from)).is_err(), "no file named");

        let new = words(&files.folder.join("new.rt3game"));
        std::fs::write(&files.log, "nothing").unwrap();
        assert!(pack(&[from.clone(), new.clone()]).is_err(), "a changed log");
        std::fs::remove_file(&files.log).unwrap();
        assert!(pack(&[from, new.clone()]).is_err(), "no log");
        assert!(!Path::new(&new).exists(), "nothing half made is left");
        assert!(!other.exists());
    }

    #[test]
    fn recorded_games_are_found_where_they_lie_wins_first() {
        let files = game().unpack(&std::env::temp_dir()).expect("a folder");
        let place = files.folder.join("place");
        // Two with the same orders and the same end are one game: these end otherwise.
        let ends_with = |figure: &str| {
            let mut session: Value = serde_json::from_str(SESSION).expect("a session");
            session["state_sha256"] = json!(figure.repeat(64));
            session.to_string()
        };
        let lab = place.join(LAB).join("wins").join("more");
        let folder = lab.join("a-recording");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(place.join("deep").join("down")).unwrap();
        let win = Shared {
            result: Some(r#"{"finish":{"scenario":"gold in May 1890"}}"#.to_string()),
            ..game()
        };
        let lost = Shared {
            session: ends_with("1"),
            result: Some(r#"{"finish":{"scenario":"lost in May 1890"}}"#.to_string()),
            ..game()
        };
        std::fs::write(place.join("lost.rt3game"), lost.to_bytes()).unwrap();
        std::fs::write(lab.join("win.rt3game"), win.to_bytes()).unwrap();
        std::fs::write(lab.join("not.rt3game"), "nothing").unwrap();
        std::fs::write(place.join("deep/down/far.rt3game"), win.to_bytes()).unwrap();
        std::fs::write(folder.join("session.json"), ends_with("2")).unwrap();
        assert_eq!(find(std::slice::from_ref(&place)).len(), 2, "no orders");
        std::fs::write(folder.join("orders.jsonl"), ORDERS).unwrap();
        // The same place twice is looked at once.
        let found = find(&[place.clone(), place.clone()]);
        let names: Vec<_> = found
            .iter()
            .map(|one| one.path.file_name().unwrap())
            .collect();
        assert_eq!(names, ["win.rt3game", "a-recording", "lost.rt3game"]);
        assert_eq!(found[0].map, "Germantown");
        assert_eq!(found[0].outcome.as_deref(), Some("gold in May 1890"));
        assert_eq!((found[0].seed, found[1].seed), (Some(100), None));
        assert_eq!(find(&[place.join("nowhere")]), []);
        // The folder that the file was made of is no other game, and the file stands for both.
        std::fs::write(folder.join("session.json"), SESSION).unwrap();
        let found = find(std::slice::from_ref(&place));
        let names = found.iter().map(|one| one.path.file_name().unwrap());
        assert_eq!(names.collect::<Vec<_>>(), ["win.rt3game", "lost.rt3game"]);
    }

    #[test]
    fn a_file_that_is_too_large_is_not_read() {
        let files = game().unpack(&std::env::temp_dir()).expect("a folder");
        let path = files.folder.join("large.rt3game");
        let file = std::fs::File::create(&path).unwrap();
        file.set_len(MOST_BYTES + 1).unwrap();
        assert!(Shared::open(&path).unwrap_err().contains("too large"));
    }

    #[test]
    fn a_game_that_was_changed_is_refused() {
        let orders = ORDERS.replacen("\"at_tick\":0", "\"at_tick\":1", 1);
        assert_ne!(orders, ORDERS);
        assert!(changed("orders", json!(orders)).is_err());
        // One order more than the session has.
        let last = ORDERS.lines().last().expect("an order");
        assert!(changed("orders", json!(format!("{ORDERS}{last}\n"))).is_err());
        assert!(changed("session", json!("{")).is_err(), "no session");
        let short = ORDERS.lines().next().expect("a header").to_string() + "\n";
        assert!(changed("orders", json!(short)).is_err());
    }
}
