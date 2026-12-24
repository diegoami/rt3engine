//! The content of a root that decides what a simulation does, and its
//! fingerprint (`docs/compatibility-profiles.md`, *The content fingerprint*).

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::Problem;
use crate::save::sha256;

/// The fingerprint's scheme. A change of what is covered, or how, is another.
pub const SCHEME: &str = "rt3-content/v1";

/// A root is hundreds of small files, and waiting for them is all the work:
/// 4 s one by one over the WSL mount, under 1 s with this many readers.
const READERS: usize = 16;

/// A SHA-256.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Digest(pub [u8; 32]);

impl Digest {
    pub fn of(bytes: &[u8]) -> Digest {
        Digest(sha256(bytes))
    }

    /// From 64 hexadecimal digits; anything else does not compile where the
    /// digest is a constant.
    pub const fn from_hex(text: &str) -> Digest {
        const fn digit(byte: u8) -> u8 {
            match byte {
                b'0'..=b'9' => byte - b'0',
                b'a'..=b'f' => byte - b'a' + 10,
                _ => panic!("a digest has lower-case hexadecimal digits"),
            }
        }
        let text = text.as_bytes();
        assert!(text.len() == 64, "a digest has 64 digits");
        let mut out = [0; 32];
        let mut at = 0;
        while at < 32 {
            out[at] = digit(text[2 * at]) << 4 | digit(text[2 * at + 1]);
            at += 1;
        }
        Digest(out)
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl fmt::Debug for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// A part of the content, in the fingerprint's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    Cargo,
    Buildings,
    Vehicles,
    /// What patches add beside the original's folders.
    Extra,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::Cargo, Part::Buildings, Part::Vehicles, Part::Extra];

    pub fn name(self) -> &'static str {
        match self {
            Part::Cargo => "cargo",
            Part::Buildings => "buildings",
            Part::Vehicles => "vehicles",
            Part::Extra => "extra",
        }
    }

    /// Its folder in the root.
    pub fn folder(self) -> &'static str {
        match self {
            Part::Cargo => "Data/CargoTypes",
            Part::Buildings => "Data/BuildingTypes",
            Part::Vehicles => "Data/EngineTypes",
            Part::Extra => "Data/PopTopExtraContent",
        }
    }

    /// The endings of its files, in either case. Others are not content.
    fn endings(self) -> &'static [&'static str] {
        match self {
            Part::Cargo => &["cty"],
            Part::Buildings => &["bca", "bty"],
            Part::Vehicles => &["lco", "car", "cgo", "cct"],
            Part::Extra => &["pk4", "win", "wav", "imb", "dds", "tga"],
        }
    }

    /// Vanilla has nothing extra, and an installation without the rest is none.
    fn required(self) -> bool {
        self != Part::Extra
    }
}

/// How many files a part has, and the digest of their names and contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartContent {
    part: Part,
    files: usize,
    text: Vec<u8>,
}

impl PartContent {
    pub fn part(&self) -> Part {
        self.part
    }

    pub fn files(&self) -> usize {
        self.files
    }

    pub fn sha256(&self) -> Digest {
        Digest::of(&self.text)
    }
}

/// The content of a root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Content {
    parts: Vec<PartContent>,
}

impl Content {
    pub(super) fn read(root: &Path) -> Result<Content, Problem> {
        match fs::metadata(root) {
            Ok(found) if found.is_dir() => {}
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                return Err(unreadable("the root", error));
            }
            _ => return Err(Problem::NotAFolder),
        }
        let mut listed = Vec::new();
        let mut missing = Vec::new();
        for part in Part::ALL {
            let names = names(root, part)?;
            if names.is_empty() && part.required() {
                missing.push(part.folder());
            }
            listed.push((part, names));
        }
        if !root.join("maps").is_dir() {
            missing.push("maps");
        }
        if !missing.is_empty() {
            return Err(Problem::Incomplete { missing });
        }
        let files: Vec<String> = (listed.iter())
            .flat_map(|(part, names)| names.iter().map(|name| format!("{}/{name}", part.folder())))
            .collect();
        let mut digests = digests(root, &files)?.into_iter();
        let parts = listed.into_iter().map(|(part, names)| {
            let mut text = format!("part {} {}\n", part.name(), names.len()).into_bytes();
            for (name, digest) in names.iter().zip(&mut digests) {
                // No file name holds a NUL, so no name can pass for two.
                text.extend_from_slice(format!("{name}\0{digest}\n").as_bytes());
            }
            PartContent {
                part,
                files: names.len(),
                text,
            }
        });
        let parts = parts.collect();
        Ok(Content { parts })
    }

    /// Every part, in the fingerprint's order.
    pub fn parts(&self) -> &[PartContent] {
        &self.parts
    }

    pub fn part(&self, part: Part) -> &PartContent {
        &self.parts[part as usize]
    }

    /// The identity of the content: the same for a copy anywhere, and
    /// another for any changed, added, removed or renamed file.
    pub fn fingerprint(&self) -> Digest {
        let mut text = format!("{SCHEME}\n").into_bytes();
        for part in &self.parts {
            text.extend_from_slice(&part.text);
        }
        Digest::of(&text)
    }
}

fn unreadable(path: &str, reason: impl fmt::Display) -> Problem {
    Problem::Unreadable {
        path: path.to_string(),
        reason: reason.to_string(),
    }
}

/// A part's files in the order the game numbers them: by name, letters of
/// either case alike. A folder that is not there has none.
fn names(root: &Path, part: Part) -> Result<Vec<String>, Problem> {
    let failed = |error| unreadable(part.folder(), error);
    let entries = match fs::read_dir(root.join(part.folder())) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(failed(error)),
    };
    let mut names = Vec::new();
    for entry in entries {
        let path = entry.map_err(failed)?.path();
        let ending = path.extension().and_then(|ending| ending.to_str());
        let counts = |ending: &str| (part.endings().iter()).any(|e| e.eq_ignore_ascii_case(ending));
        if !ending.is_some_and(counts) {
            continue;
        }
        let name = path.file_name().unwrap_or_default();
        let Some(name) = name.to_str() else {
            let shown = format!("{}/{}", part.folder(), name.to_string_lossy());
            return Err(unreadable(&shown, "its name is not Unicode"));
        };
        names.push(name.to_string());
    }
    names.sort_by_cached_key(|name| (name.to_ascii_lowercase(), name.clone()));
    if let Some(two) = names
        .windows(2)
        .find(|two| two[0].eq_ignore_ascii_case(&two[1]))
    {
        return Err(Problem::Ambiguous {
            folder: part.folder(),
            names: [two[0].clone(), two[1].clone()],
        });
    }
    Ok(names)
}

/// The digest of a file of the root, or none if it is not there.
pub(super) fn file_digest(root: &Path, file: &str) -> Result<Option<Digest>, Problem> {
    match fs::read(root.join(file)) {
        Ok(bytes) => Ok(Some(Digest::of(&bytes))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(unreadable(file, error)),
    }
}

/// The digests of `files`, in their order; the first that fails, in that
/// order, is the failure, whichever reader met it first.
fn digests(root: &Path, files: &[String]) -> Result<Vec<Digest>, Problem> {
    let next = AtomicUsize::new(0);
    let read = || {
        let mut done = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(file) = files.get(at) else {
                return done;
            };
            let digest = file_digest(root, file)
                .and_then(|digest| digest.ok_or_else(|| unreadable(file, "it is gone")));
            done.push((at, digest));
        }
    };
    let mut done: Vec<_> = std::thread::scope(|scope| {
        let readers: Vec<_> = (0..READERS.min(files.len()))
            .map(|_| scope.spawn(read))
            .collect();
        (readers.into_iter())
            .flat_map(|reader| reader.join().expect("a reader does not panic"))
            .collect()
    });
    done.sort_by_key(|(at, _)| *at);
    done.into_iter().map(|(_, digest)| digest).collect()
}
