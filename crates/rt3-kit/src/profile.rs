//! Installation profiles: which game a run plays, from which root, and what
//! that root holds (`docs/compatibility-profiles.md`, #452).
//!
//! A run names a [`Profile`] or gets [`Profile::Vanilla105`]. [`Resolver::resolve`]
//! finds the profile's root, reads its content, compares it with what was
//! recorded of the three supported installations ([`recorded`]) and gives one
//! immutable [`Installation`], or a [`Refusal`] that says what to do. Nothing
//! but the request selects a profile, no root stands in for another, and
//! nothing is written, kept between calls or started.
//!
//! [`Resolver::inspect`] says what any folder holds without judging it, for
//! finding out why one is refused.

mod content;
pub mod recorded;

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;

pub use content::{Content, Digest, Part, PartContent, SCHEME};
pub use recorded::{PartRecord, Record, Records};

/// One of the three supported installations (decision 0008).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Profile {
    /// Official 1.05. What a run that names no profile plays, permanently.
    #[default]
    Vanilla105,
    /// The community 1.06 patch without its optional content.
    Community106,
    /// The community 1.06 patch with all of its content.
    Community106Full,
}

impl Profile {
    pub const ALL: [Profile; 3] = [
        Profile::Vanilla105,
        Profile::Community106,
        Profile::Community106Full,
    ];

    /// The name it is chosen by, and written down as.
    pub fn id(self) -> &'static str {
        match self {
            Profile::Vanilla105 => "vanilla-105",
            Profile::Community106 => "community-106",
            Profile::Community106Full => "community-106-full",
        }
    }

    pub fn rules(self) -> Rules {
        match self {
            Profile::Vanilla105 => Rules::V105,
            Profile::Community106 | Profile::Community106Full => Rules::Community106,
        }
    }

    /// The variable that names its root. No profile reads another's.
    pub fn root_variable(self) -> &'static str {
        match self {
            Profile::Vanilla105 => "RT3_HOME",
            Profile::Community106 => "RT3_HOME_106",
            Profile::Community106Full => "RT3_HOME_106_FULL",
        }
    }
}

impl fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

/// A name that is none of the three profiles'.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownProfile(pub String);

impl fmt::Display for UnknownProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = Profile::ALL.map(Profile::id).join(", ");
        write!(f, "unknown profile {:?}: the profiles are {names}", self.0)
    }
}

impl std::error::Error for UnknownProfile {}

impl FromStr for Profile {
    type Err = UnknownProfile;

    /// Exact names only: no other case, no alias, no beginning of a name.
    fn from_str(name: &str) -> Result<Profile, UnknownProfile> {
        Profile::ALL
            .into_iter()
            .find(|profile| profile.id() == name)
            .ok_or_else(|| UnknownProfile(name.to_string()))
    }
}

/// Which mechanics a run applies. Both community profiles have one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rules {
    V105,
    Community106,
}

impl Rules {
    pub fn id(self) -> &'static str {
        match self {
            Rules::V105 => "1.05",
            Rules::Community106 => "community-1.06",
        }
    }
}

/// What one run asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Request {
    /// The profile the run names; none is vanilla 1.05.
    pub profile: Option<Profile>,
    /// The folder the run names (`--path`).
    pub path: Option<PathBuf>,
    /// A folder the caller remembers *for this profile*, used last.
    pub remembered: Option<PathBuf>,
}

/// Where a root came from, as messages name it: never the folder itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootSource {
    Path,
    Variable(&'static str),
    Remembered,
}

impl fmt::Display for RootSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            RootSource::Path => "--path",
            RootSource::Variable(name) => name,
            RootSource::Remembered => "the remembered folder",
        })
    }
}

/// What `RT3.exe` in a root is. It is evidence for the rules and is never
/// needed to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Executable {
    Absent,
    Recorded(Rules, Digest),
    Unrecorded(Digest),
}

/// The part of an installation that is the same on every machine: what a
/// session, a checkpoint or a report may write down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Identity {
    profile: Profile,
    fingerprint: Digest,
}

impl Identity {
    pub fn profile(&self) -> Profile {
        self.profile
    }

    pub fn rules(&self) -> Rules {
        self.profile.rules()
    }

    /// The content's fingerprint, of scheme [`SCHEME`].
    pub fn fingerprint(&self) -> Digest {
        self.fingerprint
    }
}

impl fmt::Display for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} rules {} content {SCHEME}:{}",
            self.profile,
            self.rules().id(),
            self.fingerprint
        )
    }
}

/// A profile bound to a root whose content was checked. It cannot be changed:
/// another profile or root takes another call and another session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    identity: Identity,
    root: PathBuf,
    source: RootSource,
    inspection: Inspection,
    altered: Vec<Part>,
}

impl Installation {
    pub fn identity(&self) -> Identity {
        self.identity
    }

    pub fn profile(&self) -> Profile {
        self.identity.profile
    }

    /// The folder on this machine. It is not to be written down.
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn source(&self) -> RootSource {
        self.source
    }

    pub fn content(&self) -> &Content {
        &self.inspection.content
    }

    pub fn executable(&self) -> Executable {
        self.inspection.executable
    }

    /// The parts that are not as recorded: only ever of a vanilla root, as
    /// an edited 1.05 goes on working. Empty where all is as recorded.
    pub fn altered(&self) -> &[Part] {
        &self.altered
    }
}

/// What a folder holds, unjudged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspection {
    content: Content,
    executable: Executable,
    /// The profiles each part is recorded for, in the parts' order.
    known: Vec<(Part, Vec<Profile>)>,
}

impl Inspection {
    pub fn content(&self) -> &Content {
        &self.content
    }

    pub fn executable(&self) -> Executable {
        self.executable
    }

    /// The profiles a part's content is recorded for; none if unrecorded.
    pub fn recorded_for(&self, part: Part) -> &[Profile] {
        self.known
            .iter()
            .find(|(one, _)| *one == part)
            .map_or(&[], |(_, profiles)| profiles)
    }

    /// The profile whose whole content this is, with no executable that
    /// says otherwise.
    pub fn is(&self) -> Option<Profile> {
        (Profile::ALL.into_iter())
            .filter(|profile| self.executable_against(*profile).is_none())
            .find(|profile| self.known.iter().all(|(_, of)| of.contains(profile)))
    }

    /// The rules an executable was recorded for, where they are not the
    /// profile's.
    fn executable_against(&self, profile: Profile) -> Option<Rules> {
        match self.executable {
            Executable::Recorded(rules, _) if rules != profile.rules() => Some(rules),
            _ => None,
        }
    }
}

/// Why a root was not accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Nothing names a root for the profile. `research_only` when the
    /// research tools' variable is set, which the product does not read.
    NoRoot {
        research_only: bool,
    },
    NotAFolder,
    /// A file or folder of the root, by its path in it, and the reason.
    Unreadable {
        path: String,
        reason: String,
    },
    /// Folders that are missing or hold no record.
    Incomplete {
        missing: Vec<&'static str>,
    },
    /// Two files that are one to the original, in a folder of the root.
    Ambiguous {
        folder: &'static str,
        names: [String; 2],
    },
    /// The root is another profile's, whole.
    OtherProfile {
        found: Profile,
    },
    /// Parts that are recorded only for other profiles, and those recorded
    /// for none. `executable` when `RT3.exe` is another profile's.
    Mixed {
        foreign: Vec<(Part, Vec<Profile>)>,
        unrecorded: Vec<Part>,
        executable: Option<Rules>,
    },
    /// A community root with parts, or an executable, nobody recorded.
    Unrecorded {
        parts: Vec<Part>,
        executable: bool,
    },
}

/// A refused request. Its message names the source of the root and paths
/// inside it, never the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub profile: Profile,
    pub source: Option<RootSource>,
    pub problem: Problem,
}

fn folders(parts: &[Part]) -> String {
    let names: Vec<&str> = parts.iter().map(|part| part.folder()).collect();
    names.join(", ")
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Refusal {
            profile, source, ..
        } = self;
        let variable = profile.root_variable();
        write!(f, "{profile}")?;
        if let Some(source) = source {
            write!(f, " (root from {source})")?;
        }
        f.write_str(": ")?;
        match &self.problem {
            Problem::NoRoot { research_only } => {
                write!(
                    f,
                    "no installation root: pass --path or set {variable}. No other profile's root \
                     is used instead"
                )?;
                if *research_only {
                    f.write_str(
                        ". RT3_HOME_105 is set, but only the research tools read it: set RT3_HOME",
                    )?;
                }
                Ok(())
            }
            Problem::NotAFolder => write!(
                f,
                "the root is not a folder. Correct it; no other root was tried"
            ),
            Problem::Unreadable { path, reason } => {
                write!(f, "cannot read {path}: {reason}. Nothing was started")
            }
            Problem::Incomplete { missing } => write!(
                f,
                "not a whole installation: {} missing or empty. Name the folder that holds Data \
                 and maps, or install the game again",
                missing.join(", ")
            ),
            Problem::Ambiguous { folder, names } => write!(
                f,
                "{folder} holds both {} and {}, which are one file to the game. Remove one",
                names[0], names[1]
            ),
            Problem::OtherProfile { found } => write!(
                f,
                "this installation is {found}. Choose {found} for this run, or name a root of \
                 {profile}"
            ),
            Problem::Mixed {
                foreign,
                unrecorded,
                executable,
            } => {
                f.write_str("the installation mixes profiles:")?;
                let mut lead = " ";
                for (part, of) in foreign {
                    let of: Vec<&str> = of.iter().map(|profile| profile.id()).collect();
                    write!(f, "{lead}{} is that of {}", part.folder(), of.join(" and "))?;
                    lead = "; ";
                }
                if let Some(rules) = executable {
                    write!(f, "{lead}RT3.exe is that of {}", rules.id())?;
                    lead = "; ";
                }
                if !unrecorded.is_empty() {
                    write!(f, "{lead}{} is recorded for none", folders(unrecorded))?;
                }
                write!(
                    f,
                    ". Name a root that is {profile} alone, installed in a folder of its own"
                )
            }
            Problem::Unrecorded { parts, executable } => {
                f.write_str("not the content recorded for this profile:")?;
                if !parts.is_empty() {
                    write!(f, " {}", folders(parts))?;
                }
                if *executable {
                    let lead = if parts.is_empty() { " " } else { ", " };
                    write!(f, "{lead}RT3.exe")?;
                }
                write!(
                    f,
                    ". Only the patch's core alone (community-106) and all of its components \
                     (community-106-full) are supported: install one of them in a folder of its own"
                )
            }
        }
    }
}

impl std::error::Error for Refusal {}

/// Resolves requests against the recorded content of the three profiles.
#[derive(Debug, Clone)]
pub struct Resolver {
    records: Records,
}

impl Default for Resolver {
    /// Against the installations recorded in [`recorded`].
    fn default() -> Resolver {
        Resolver::new(recorded::RECORDS)
    }
}

impl Resolver {
    /// Against other records: made-up installations, in tests.
    pub fn new(records: Records) -> Resolver {
        Resolver { records }
    }

    /// The installation of one run. `variable` reads the environment. The
    /// first root that is named is the only one looked at.
    pub fn resolve(
        &self,
        request: &Request,
        variable: impl Fn(&str) -> Option<OsString>,
    ) -> Result<Installation, Refusal> {
        let profile = request.profile.unwrap_or_default();
        let set = |name: &str| variable(name).filter(|value| !value.is_empty());
        let named = (request.path.clone())
            .map(|path| (path, RootSource::Path))
            .or_else(|| {
                let name = profile.root_variable();
                Some((PathBuf::from(set(name)?), RootSource::Variable(name)))
            })
            .or_else(|| Some((request.remembered.clone()?, RootSource::Remembered)));
        let Some((root, source)) = named else {
            let research_only = profile == Profile::Vanilla105 && set("RT3_HOME_105").is_some();
            return Err(Refusal {
                profile,
                source: None,
                problem: Problem::NoRoot { research_only },
            });
        };
        let refused = |problem| Refusal {
            profile,
            source: Some(source),
            problem,
        };
        let inspection = self.inspect(&root).map_err(refused)?;
        let altered = accept(profile, &inspection).map_err(refused)?;
        // One folder however the working directory changes afterwards.
        let root = std::path::absolute(&root).unwrap_or(root);
        Ok(Installation {
            identity: Identity {
                profile,
                fingerprint: inspection.content.fingerprint(),
            },
            root,
            source,
            inspection,
            altered,
        })
    }

    /// What a folder holds. It fails only where that cannot be told: no
    /// folder, no installation, unreadable, or two names for one file.
    pub fn inspect(&self, root: &Path) -> Result<Inspection, Problem> {
        let content = Content::read(root)?;
        let executable = match content::file_digest(root, "RT3.exe")? {
            None => Executable::Absent,
            Some(digest) => (self.records.executables.iter())
                .find(|(_, recorded)| *recorded == digest)
                .map_or(Executable::Unrecorded(digest), |(rules, _)| {
                    Executable::Recorded(*rules, digest)
                }),
        };
        let known = content.parts().iter().map(|held| {
            let of = Profile::ALL.into_iter().filter(|profile| {
                let record = self.records.of(*profile).part(held.part());
                record.files == held.files() && record.sha256 == held.sha256()
            });
            (held.part(), of.collect())
        });
        let known = known.collect();
        Ok(Inspection {
            content,
            executable,
            known,
        })
    }
}

/// Whether what a root holds may run as `profile`, and the parts of it that
/// are altered.
fn accept(profile: Profile, held: &Inspection) -> Result<Vec<Part>, Problem> {
    if let Some(found) = held.is().filter(|found| *found != profile) {
        return Err(Problem::OtherProfile { found });
    }
    let unrecorded: Vec<Part> = (held.known.iter())
        .filter(|(_, of)| of.is_empty())
        .map(|(part, _)| *part)
        .collect();
    let foreign: Vec<(Part, Vec<Profile>)> = (held.known.iter())
        .filter(|(_, of)| !of.is_empty() && !of.contains(&profile))
        .cloned()
        .collect();
    let executable = held.executable_against(profile);
    if !foreign.is_empty() || executable.is_some() {
        return Err(Problem::Mixed {
            foreign,
            unrecorded,
            executable,
        });
    }
    let odd = matches!(held.executable, Executable::Unrecorded(_));
    if profile != Profile::Vanilla105 && (!unrecorded.is_empty() || odd) {
        return Err(Problem::Unrecorded {
            parts: unrecorded,
            executable: odd,
        });
    }
    Ok(unrecorded)
}

impl Record {
    fn part(&self, part: Part) -> &PartRecord {
        &self.parts[part as usize]
    }
}

impl Records {
    fn of(&self, profile: Profile) -> &Record {
        &self.profiles[profile as usize]
    }

    /// Records of three folders, for tests with made-up installations.
    pub fn read(roots: [&Path; 3], executables: [(Rules, Digest); 2]) -> Result<Records, Problem> {
        let mut profiles = Vec::new();
        for root in roots {
            let content = Content::read(root)?;
            let parts = Part::ALL.map(|part| PartRecord {
                files: content.part(part).files(),
                sha256: content.part(part).sha256(),
            });
            profiles.push(Record { parts });
        }
        Ok(Records {
            profiles: profiles.try_into().expect("three roots"),
            executables,
        })
    }
}
