//! `rt3ctl sim session` — a joined, resumable session (milestone 9, claim
//! C3; #160).
//!
//! - `init` boots one session from a save, as `sim boot` does, and publishes
//!   a joined checkpoint and an empty timed order log.
//! - `step` resumes, advances the clock and saves the checkpoint: time is part
//!   of the record through the checkpoint's tick.
//! - `set-horizon` resumes, applies `SetHorizon` at the current tick, commits a
//!   log line and then the checkpoint.
//! - `order` does the same for any session order given in its log form: the
//!   client's build, purchase, dispatch and undo (milestone 9 claim C5, #181).
//! - `resume` boots from the recorded inputs, replays each log line at its
//!   `at_tick`, steps to the checkpoint's tick and checks every digest.
//! - `recover` rolls the checkpoint forward over orders the log committed
//!   after it (#112).
//!
//! The formats, the commit order and the named refusals are in
//! `docs/evidence/session-checkpoint-v1.md`.

use std::collections::VecDeque;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;

use engine::carriage::{CarChoice, CargoChoice, Extras};
use engine::exact::Angles;
use engine::laying::{BridgeChoice, Laying, Tunnels};
use engine::level::Level;
use engine::money::{Deal, Loss, MoneyRefusal};
use engine::session::{
    ChairOutlook, Look, NoWay, Priority, Refusal as OrderRefusal, Sandbox, SavedPositionBasis,
    Session, SessionOrder, StationSize, TimedOrder, SESSION_VERSION,
};
use engine::site::{station_marks, StationMark};
use engine::track::{BuildTrackPath, Join, Stretch};
use rt3_kit::profile::{Identity, Installation, Profile, Rules, SCHEME};
use rt3_kit::save::{self, sha256};
use rt3_kit::sparse::SparseBlobCollection;
use rt3_kit::trade::{build_bars, limits_track, BuildBars};
use serde_json::{json, Map, Value};

use crate::boot_cmd::{
    has_own_rules, import_session, is_first_scenario, parse_named, rules_version,
    start_map_session, start_session, state_of, towns_version, BootInputs, MapGame, StartFailure,
};
use crate::durable::{
    lock_pair_no_follow, lock_path, pair_command, parent_directory, publish_new,
    refuse_inside_installation, replace_file, same_file_path, shell_quote, sync_existing, Lock,
    WriteFailure,
};
pub use crate::profile::Choice;
use crate::profile::{content_text, identity_json, report_json, Source};
use crate::sim_cmd::file_label;

/// The checkpoint format's name, so another JSON file is not mistaken for
/// one.
const FORMAT: &str = "rt3ctl-session-checkpoint";

/// The checkpoint format version.
///
/// Version 1 names no profile: a game of the vanilla installation, as every
/// one was. A game begun under a named profile is of the next version and
/// carries it (`docs/evidence/session-identity-v1.md`). Neither turns into the
/// other.
pub const CHECKPOINT_VERSION: u64 = 1;
/// The version of a checkpoint that carries its profile.
pub const PROFILE_CHECKPOINT_VERSION: u64 = 2;

/// The fields a checkpoint holds, in the order written.
const CHECKPOINT_FIELDS: [&str; 13] = [
    "format",
    "version",
    "session_version",
    "session_id",
    "log",
    "boot",
    "tick",
    "month",
    "horizon_months",
    "finished",
    "orders",
    "log_sha256",
    "state_sha256",
];

/// Since this one sines and angles are the engine's own and the same everywhere.
const ANGLES: &str = "angles";
/// The year a game begins in, where it is not the one its map proposes.
const START_YEAR: &str = "start_year";
/// What was chosen of a sandbox as it began, with the version of its rules.
const SANDBOX: &str = "sandbox";

/// The fields of the checkpoint's `boot` object.
const BOOT_FIELDS: [&str; 45] = [
    START_YEAR,
    SANDBOX,
    ANGLES,
    LEVEL,
    COUNTS,
    "save",
    "save_sha256",
    "save_state",
    "map",
    "map_sha256",
    "costs",
    "rules",
    "bridges",
    "freight",
    "trains",
    "territories",
    "industry",
    "market",
    "events",
    "express",
    "money",
    "pull",
    "services",
    "standing",
    "track_limit",
    "build_bars",
    "obstacles",
    "shared_track",
    "city_bonus",
    "weather",
    "map_upgrades",
    "first_loads",
    "rivals",
    COMPUTER_PLAYERS,
    "towns",
    OPENING,
    OPENING_NUMBER,
    "community",
    "months",
    "seed",
    "stations",
    "saved_consist",
    "saved_route",
    "saved_position",
    "saved_position_basis",
];

/// The facts a new game of *Go West!* is judged by. Later ones are about what it
/// does not have, and would only change its digests.
const FIRST_SCENARIO_RULES: u32 = 4;

/// The log format's name, in the header line that opens every log.
const LOG_FORMAT: &str = "rt3ctl-session-log";

/// The version of the declared costs a checkpoint names. Another set of rates
/// takes another number, so that a game is never resumed under changed ones.
const COSTS_VERSION: u64 = 1;
/// The log format version.
const LOG_VERSION: u64 = 1;
/// The version of a log beside a checkpoint that carries its profile.
const PROFILE_LOG_VERSION: u64 = 2;
/// A log header that also keeps the optional computer players chosen at setup.
const SEATING_LOG_VERSION: u64 = 3;
const COMPUTER_PLAYERS: &str = "computer_players";
/// The level of difficulty in a boot, by the original's number: 0 *Easy* to 3 *Expert*.
const LEVEL: &str = "level";
/// What the towns of a new game are drawn by, and the number where one was named.
const OPENING: &str = "opening";
const OPENING_NUMBER: &str = "opening_number";
/// The first version of a map's own rules that a game from a save goes on by.
const IMPORTED_RULES_SINCE: u32 = 10;
/// The boot field of what an imported game goes on counting from.
const COUNTS: &str = "counts";

/// The fields of the log's header line.
const HEADER_FIELDS: [&str; 5] = ["format", "session_id", "version", PROFILE, COMPUTER_PLAYERS];

/// The member both files of a pair carry their profile in, and its members.
const PROFILE: &str = "profile";
const PROFILE_FIELDS: [&str; 3] = ["content", "id", "rules"];

/// The fields of a log line.
const LINE_FIELDS: [&str; 5] = [
    "seq",
    "at_tick",
    "checkpoint_sha256",
    "order",
    "state_sha256",
];

/// Arguments of `rt3ctl sim session`.
pub struct SessionCommand {
    pub checkpoint: PathBuf,
    pub log: PathBuf,
    /// The installation root (`--path`, else `RT3_HOME`).
    pub path: Option<PathBuf>,
    pub json: bool,
    pub action: Action,
}

/// What a `sim session` command does.
pub enum Action {
    Init {
        save: PathBuf,
        inputs: BootInputs,
    },
    ImportSave {
        save: PathBuf,
        inputs: BootInputs,
    },
    /// Starts from a shipped map with no save (milestone 10, claim C4): the
    /// map's name, as `maps/<name>.gmp` of the installation.
    InitMap {
        map: String,
        months: u32,
        seed: u64,
        /// A game with costs; otherwise a sandbox, where building is free.
        costs: bool,
        /// How many optional computer seats the player chose to fill.
        computer_players: u8,
    },
    /// The same with costs, on a chosen level of difficulty. [`Action::InitMap`] starts on
    /// *Normal*, as the original does.
    InitMapOn {
        level: Level,
        map: String,
        months: u32,
        seed: u64,
        computer_players: u8,
    },
    /// Either of the two with its towns drawn from a named number, as an original game's
    /// were: for comparisons (`docs/evidence/new-game-openings-v1.md`).
    InitMapOpened {
        number: u32,
        level: Option<Level>,
        map: String,
        months: u32,
        seed: u64,
        costs: bool,
        computer_players: u8,
    },
    /// A new game with everything that can be chosen of it.
    InitMapChosen {
        map: String,
        months: u32,
        seed: u64,
        costs: bool,
        choices: Choices,
    },
    Step {
        ticks: u64,
    },
    SetHorizon {
        months: Option<u32>,
    },
    Order {
        order: SessionOrder,
    },
    /// Lays a path between two built stations, found by the declared route
    /// search (milestone 10, claim C6) and committed as one `BuildTrackPath`
    /// order. The stations are numbered from 1 in the order they were built.
    Route {
        from: usize,
        to: usize,
    },
    Resume,
    Recover,
}

/// A command and the profile it runs under.
struct Job {
    command: SessionCommand,
    choice: Choice,
}

impl std::ops::Deref for Job {
    type Target = SessionCommand;

    fn deref(&self) -> &SessionCommand {
        &self.command
    }
}

impl Job {
    /// The run's profile, named or not.
    fn profile(&self) -> Profile {
        self.choice.profile.unwrap_or_default()
    }

    /// The folder the run would read, unlooked at.
    fn named_root(&self) -> Option<PathBuf> {
        match self.choice.profile {
            None => crate::install_root(self.path.clone()),
            Some(profile) => self.path.clone().or_else(|| {
                std::env::var_os(profile.root_variable())
                    .filter(|root| !root.is_empty())
                    .map(PathBuf::from)
            }),
        }
    }

    /// The run's installation, checked.
    fn installation(&self) -> Result<Installation, Refusal> {
        let found = self.choice.installation(self.path.as_deref());
        found.map_err(|none| {
            if none.mismatch {
                Refusal::ProfileMismatch(none.message)
            } else {
                Refusal::InstallMissing(none.message)
            }
        })
    }

    /// Refuses a kept game of another profile than the run's. Nothing of an
    /// installation is read for it.
    fn check_profile(&self, kept: Option<&KeptProfile>) -> Result<(), Refusal> {
        let run = self.profile();
        let how = match self.choice.profile {
            Some(_) => format!("this run is {run}"),
            None => format!("this run names no profile and so is {run}"),
        };
        match kept {
            None if run != Profile::Vanilla105 => Err(Refusal::ProfileMismatch(format!(
                "this game was kept without a profile, as a game of {}, and {how}. Open it as \
                 {0}, or with no profile named; it is not converted",
                Profile::Vanilla105
            ))),
            Some(kept) if kept.profile != run => Err(Refusal::ProfileMismatch(format!(
                "this game was kept as {}, and {how}. Open it as {0} (--profile {0}), with an \
                 installation of {0}",
                kept.profile
            ))),
            _ => Ok(()),
        }
    }

    /// The root a kept game is played from. One that carries its profile needs
    /// the very content it was begun with, wherever that lies now; one that
    /// does not is read from the folder of the run, as it always was.
    fn source_of(&self, recorded: &Recorded) -> Result<Option<Source>, Refusal> {
        let Some(kept) = &recorded.profile else {
            return Ok(self.path.clone().map(Source::plain));
        };
        let installation = self.installation()?;
        let found = KeptProfile::of(installation.identity());
        if found.content != kept.content {
            return Err(Refusal::ProfileMismatch(format!(
                "the installation's data is not what this {} game was begun with: it was {}, and \
                 is {}. Name an installation with the earlier data, or undo the change",
                kept.profile, kept.content, found.content
            )));
        }
        // A map or a save that is not the game's is told before the data's faults.
        recorded_bytes(recorded, installation.root())?;
        checked(installation).map(Some)
    }
}

/// The typed data of a checked installation, read once.
fn checked(installation: Installation) -> Result<Source, Refusal> {
    Source::checked(installation).map_err(|broken| Refusal::BootFailed(broken.message))
}

/// The profile a pair carries: what is the same wherever the installation
/// lies. The rules follow from the profile.
#[derive(Debug, Clone, PartialEq, Eq)]
struct KeptProfile {
    profile: Profile,
    /// The fingerprint of the content, with its scheme before it.
    content: String,
}

impl KeptProfile {
    fn of(identity: Identity) -> KeptProfile {
        KeptProfile {
            profile: identity.profile(),
            content: content_text(identity),
        }
    }

    fn json(&self) -> Value {
        identity_json(self.profile, &self.content)
    }

    /// Reads the member of a checkpoint. A name or a scheme that is not known
    /// is a later program's; rules that are not the profile's are damage.
    fn from_checkpoint(object: &Map<String, Value>) -> Result<KeptProfile, Refusal> {
        let what = "the checkpoint's profile";
        let kept = object
            .get(PROFILE)
            .and_then(Value::as_object)
            .ok_or_else(|| corrupt("the checkpoint has no profile object"))?;
        only_fields(kept, &PROFILE_FIELDS, what)?;
        let profile: Profile = str_field(kept, "id", what)?
            .parse()
            .map_err(|unknown| Refusal::CheckpointVersion(format!("{what}: {unknown}")))?;
        let rules = str_field(kept, "rules", what)?;
        if rules != profile.rules().id() {
            return Err(corrupt(format!(
                "{what} has the rules {rules:?}, and those of {profile} are {:?}",
                profile.rules().id()
            )));
        }
        let content = str_field(kept, "content", what)?;
        match content.rsplit_once(':') {
            Some((SCHEME, digest)) if is_digest(digest) => {}
            Some((scheme, digest)) if is_digest(digest) => {
                return Err(Refusal::CheckpointVersion(format!(
                    "{what} has content of the scheme {scheme:?}; this rt3ctl reads {SCHEME:?}"
                )))
            }
            _ => return Err(corrupt(format!("{what} has no content fingerprint"))),
        }
        Ok(KeptProfile {
            profile,
            content: content.to_string(),
        })
    }
}

/// A named refusal. A refused command writes nothing.
#[derive(Debug)]
pub enum Refusal {
    /// The checkpoint cannot be read, is not a session checkpoint, or does
    /// not describe the state its inputs and log produce.
    CheckpointCorrupt(String),
    /// The checkpoint was written by another format or session version.
    CheckpointVersion(String),
    /// The log does not continue the checkpoint, or a line does not replay to
    /// its recorded digest; also the #112 case of committed lines after it.
    LogMismatch(String),
    /// The save the checkpoint was booted from is gone or differs.
    MapMismatch(String),
    /// The game belongs to another profile than the run, or the installation
    /// is not of the run's profile, or not the one the game was begun with.
    ProfileMismatch(String),
    /// No installation root, or the save's source map is not in it.
    InstallMissing(String),
    /// The recorded inputs no longer start a session.
    BootFailed(String),
    /// `SetHorizon` did not raise the horizon.
    HorizonNotRaised(String),
    /// The engine refused a `BuildTrackPath` (#181).
    TrackRefused(String),
    /// The engine refused an `AssignSchedule`.
    DispatchRefused(String),
    /// The engine refused a `BuyTrain`.
    BuyRefused(String),
    /// The engine refused a `RemoveLastBuild`.
    UndoRefused(String),
    /// The engine refused a `RetireTrain` or a `SetPriority`.
    RetireRefused(String),
    /// The engine refused a `ReplaceLocomotive`.
    ReplaceRefused(String),
    /// The engine refused a `SetSandbox`.
    SandboxRefused(String),
    /// The engine refused a `FoundCompany`.
    FoundingRefused(String),
    /// The engine refused a `HeadFor`.
    HeadRefused(String),
    /// The engine refused a `NameTrain` or a `NameStation`.
    NameRefused(String),
    /// The engine refused an order that takes something down.
    TakeDownRefused(String),
    /// The engine refused a `ChooseCargo`, a `WaitForCars` or a `TakeCars`.
    CargoRefused(String),
    /// The engine refused a `BuyAccess`.
    AccessRefused(String),
    /// The engine refused an order for an industry.
    IndustryRefused(String),
    /// The engine refused a deal with bonds or shares.
    MoneyRefused(String),
    /// A choice of the map is open, or its answer was refused.
    ChoiceRefused(String),
    /// The engine refused a `BuildStation`.
    StationRefused(String),
    /// Anything else (a file that cannot be written, a held lock); worded for
    /// the user.
    Failed(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (name, detail) = match self {
            Refusal::CheckpointCorrupt(detail) => ("CheckpointCorrupt", detail),
            Refusal::CheckpointVersion(detail) => ("CheckpointVersion", detail),
            Refusal::LogMismatch(detail) => ("LogMismatch", detail),
            Refusal::MapMismatch(detail) => ("MapMismatch", detail),
            Refusal::ProfileMismatch(detail) => ("ProfileMismatch", detail),
            Refusal::InstallMissing(detail) => ("InstallMissing", detail),
            Refusal::BootFailed(detail) => ("BootFailed", detail),
            Refusal::HorizonNotRaised(detail) => ("HorizonNotRaised", detail),
            Refusal::TrackRefused(detail) => ("TrackRefused", detail),
            Refusal::DispatchRefused(detail) => ("DispatchRefused", detail),
            Refusal::BuyRefused(detail) => ("BuyRefused", detail),
            Refusal::UndoRefused(detail) => ("UndoRefused", detail),
            Refusal::RetireRefused(detail) => ("RetireRefused", detail),
            Refusal::ReplaceRefused(detail) => ("ReplaceRefused", detail),
            Refusal::SandboxRefused(detail) => ("SandboxRefused", detail),
            Refusal::FoundingRefused(detail) => ("FoundingRefused", detail),
            Refusal::HeadRefused(detail) => ("HeadRefused", detail),
            Refusal::NameRefused(detail) => ("NameRefused", detail),
            Refusal::TakeDownRefused(detail) => ("TakeDownRefused", detail),
            Refusal::CargoRefused(detail) => ("CargoRefused", detail),
            Refusal::AccessRefused(detail) => ("AccessRefused", detail),
            Refusal::IndustryRefused(detail) => ("IndustryRefused", detail),
            Refusal::MoneyRefused(detail) => ("MoneyRefused", detail),
            Refusal::ChoiceRefused(detail) => ("ChoiceRefused", detail),
            Refusal::StationRefused(detail) => ("StationRefused", detail),
            Refusal::Failed(detail) => return f.write_str(detail),
        };
        write!(f, "{name}: {detail}")
    }
}

impl From<String> for Refusal {
    fn from(message: String) -> Refusal {
        Refusal::Failed(message)
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn digest_hex(bytes: &[u8]) -> String {
    hex(&sha256(bytes))
}

/// Parses the arguments after `sim session`.
pub fn parse<'a, I>(mut args: I) -> Result<SessionCommand, String>
where
    I: Iterator<Item = &'a String>,
{
    let name =
        match args.next().map(String::as_str) {
            Some(name @ ("init" | "step" | "set-horizon" | "order" | "route" | "resume" | "recover")) => {
                name
            }
            Some(other) => return Err(format!("unknown sim session subcommand: {other}")),
            None => return Err(
                "sim session needs a subcommand: init, step, set-horizon, order, route, resume, recover"
                    .into(),
            ),
        };
    let command = format!("sim session {name}");
    let mut checkpoint = None;
    let mut log = None;
    let mut path = None;
    let mut json = false;
    let mut ticks = None;
    let mut months = None;
    let mut costs = false;
    let mut import_state = false;
    let mut computer_players = None;
    let mut level = None;
    let mut opening = None;
    let mut start_year = None;
    let mut sandbox: Option<Sandbox> = None;
    let mut order = None;
    let mut route_from: Option<usize> = None;
    let mut route_to: Option<usize> = None;
    let mut boot_args: Vec<&'a String> = Vec::new();
    let mut map: Option<String> = None;
    let value = |rest: &mut I, option: &str| -> Result<&'a String, String> {
        rest.next()
            .filter(|value| !value.starts_with("--"))
            .ok_or_else(|| format!("{command}: {option} needs a value"))
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--checkpoint" => checkpoint = Some(PathBuf::from(value(&mut args, "--checkpoint")?)),
            "--log" => log = Some(PathBuf::from(value(&mut args, "--log")?)),
            "--path" => path = Some(PathBuf::from(value(&mut args, "--path")?)),
            "--json" if name == "resume" => json = true,
            "--ticks" if name == "step" => {
                let text = value(&mut args, "--ticks")?;
                let parsed = text
                    .parse::<u64>()
                    .ok()
                    .filter(|ticks| *ticks > 0)
                    .ok_or_else(|| {
                        format!("{command}: --ticks needs a whole number above 0, got {text}")
                    })?;
                ticks = Some(parsed);
            }
            "--months" if name == "set-horizon" => {
                let text = value(&mut args, "--months")?;
                let parsed = if text == "none" {
                    None
                } else {
                    Some(text.parse::<u32>().map_err(|_| {
                        format!("{command}: --months needs a whole number or none, got {text}")
                    })?)
                };
                months = Some(parsed);
            }
            "--from" | "--to" if name == "route" => {
                let text = value(&mut args, arg)?;
                let number = text
                    .parse::<usize>()
                    .ok()
                    .filter(|number| *number > 0)
                    .ok_or_else(|| {
                        format!(
                            "{command}: {arg} needs a station number from 1 (the order the \
                             stations were built in), got {text}"
                        )
                    })?;
                if arg == "--from" {
                    route_from = Some(number);
                } else {
                    route_to = Some(number);
                }
            }
            "--order" if name == "order" => {
                let text = value(&mut args, "--order")?;
                order = Some(
                    order_argument(text).map_err(|error| format!("{command}: --order: {error}"))?,
                );
            }
            "--map" if name == "init" => {
                map = Some(
                    map_name(value(&mut args, "--map")?)
                        .map_err(|error| format!("{command}: --map: {error}"))?,
                );
            }
            "--save" | "--months" | "--seed" | "--station" if name == "init" => {
                boot_args.push(arg);
                boot_args.push(value(&mut args, arg)?);
            }
            "--costs" if name == "init" => costs = true,
            "--import-state" if name == "init" => import_state = true,
            "--computer-players" if name == "init" => {
                let text = value(&mut args, "--computer-players")?;
                computer_players = Some(text.parse::<u8>().ok().filter(|count| *count <= 15).ok_or_else(|| {
                    format!("{command}: --computer-players needs a whole number from 0 to 15, got {text}")
                })?);
            }
            "--level" if name == "init" => {
                let text = value(&mut args, "--level")?;
                level = Some(Level::named(text).ok_or_else(|| {
                    format!("{command}: --level needs easy, normal, hard or expert, got {text}")
                })?);
            }
            "--start-year" if name == "init" => {
                let text = value(&mut args, "--start-year")?;
                start_year =
                    Some(text.parse::<u32>().map_err(|_| {
                        format!("{command}: --start-year needs a year, got {text}")
                    })?);
            }
            "--sandbox" if name == "init" => sandbox = Some(sandbox.unwrap_or_default()),
            "--any-locomotive" | "--breakdowns" | "--no-growth" if name == "init" => {
                let chosen = sandbox.get_or_insert_default();
                match arg.as_str() {
                    "--any-locomotive" => chosen.any_locomotive = true,
                    "--breakdowns" => chosen.breakdowns = true,
                    _ => chosen.no_growth = true,
                }
            }
            "--opening" if name == "init" => {
                let text = value(&mut args, "--opening")?;
                let (least, most) = engine::freight::OPENING_NUMBERS;
                let number = text.parse::<u32>().ok();
                let number = number.filter(|number| (least..=most).contains(number));
                opening = Some(number.ok_or_else(|| {
                    format!(
                        "{command}: --opening needs a whole number from {least} to {most}, got {text}"
                    )
                })?);
            }
            "--saved-consist" | "--saved-route" | "--saved-position" if name == "init" => {
                boot_args.push(arg)
            }
            other if other.starts_with("--") => {
                return Err(format!("{command}: unknown option {other}"));
            }
            other => return Err(format!("{command}: unexpected argument {other}")),
        }
    }
    let checkpoint = checkpoint.ok_or_else(|| format!("{command}: --checkpoint is required"))?;
    let log = log.ok_or_else(|| format!("{command}: --log is required"))?;
    let action = match name {
        "init" if map.is_some() => {
            if import_state {
                return Err(format!("{command}: --import-state goes with --save"));
            }
            if boot_args.iter().any(|arg| {
                matches!(
                    arg.as_str(),
                    "--save"
                        | "--station"
                        | "--saved-consist"
                        | "--saved-route"
                        | "--saved-position"
                )
            }) {
                return Err(format!(
                    "{command}: --map starts from a map alone: it takes no --save, --station or \
                     --saved-* option"
                ));
            }
            let mut months = None;
            let mut seed = 0u64;
            let mut rest = boot_args.into_iter();
            while let Some(option) = rest.next() {
                let text = rest.next().expect("a value follows its option");
                match option.as_str() {
                    "--months" => {
                        months = Some(
                            text.parse::<u32>()
                                .ok()
                                .filter(|months| *months > 0)
                                .ok_or_else(|| {
                                    format!(
                                    "{command}: --months needs a whole number above 0, got {text}"
                                )
                                })?,
                        )
                    }
                    _ => {
                        seed = text.parse::<u64>().map_err(|_| {
                            format!("{command}: --seed needs a whole number, got {text}")
                        })?
                    }
                }
            }
            let map = map.take().expect("checked");
            let months = months.ok_or_else(|| format!("{command} needs --months <n>"))?;
            let computer_players = computer_players.unwrap_or(0);
            match level {
                Some(_) if !costs => {
                    return Err(format!("{command}: --level goes with --costs"));
                }
                _ if sandbox.is_some() && costs => {
                    return Err(format!("{command}: --sandbox goes without --costs"));
                }
                _ if start_year.is_some() || sandbox.is_some() => Action::InitMapChosen {
                    map,
                    months,
                    seed,
                    costs,
                    choices: Choices {
                        computer_players,
                        level,
                        opening,
                        start_year,
                        sandbox,
                    },
                },
                _ if opening.is_some() => Action::InitMapOpened {
                    number: opening.expect("checked"),
                    level,
                    map,
                    months,
                    seed,
                    costs,
                    computer_players,
                },
                None => Action::InitMap {
                    map,
                    months,
                    seed,
                    costs,
                    computer_players,
                },
                Some(level) => Action::InitMapOn {
                    level,
                    map,
                    months,
                    seed,
                    computer_players,
                },
            }
        }
        "init" if level.is_some() => {
            return Err(format!("{command}: --level goes with --map alone"));
        }
        "init" if start_year.is_some() || sandbox.is_some() => {
            return Err(format!(
                "{command}: --start-year and --sandbox go with --map alone"
            ));
        }
        "init" if opening.is_some() => {
            return Err(format!("{command}: --opening goes with --map alone"));
        }
        "init" if computer_players.is_some() => {
            return Err(format!(
                "{command}: --computer-players goes with --map alone"
            ));
        }
        "init" if costs => {
            return Err(format!("{command}: --costs goes with --map alone"));
        }
        "init" => {
            let boot = parse_named(&command, boot_args.into_iter())?;
            let inputs = BootInputs {
                months: boot.months,
                seed: boot.seed,
                stations: boot.stations,
                saved_consist: boot.saved_consist,
                saved_route: boot.saved_route,
                saved_position: boot.saved_position,
                angles: Angles::default(),
            };
            if import_state {
                Action::ImportSave {
                    save: boot.save,
                    inputs,
                }
            } else {
                Action::Init {
                    save: boot.save,
                    inputs,
                }
            }
        }
        "step" => Action::Step {
            ticks: ticks.ok_or_else(|| format!("{command}: --ticks is required"))?,
        },
        "set-horizon" => Action::SetHorizon {
            months: months.ok_or_else(|| format!("{command}: --months is required"))?,
        },
        "order" => Action::Order {
            order: order.ok_or_else(|| format!("{command}: --order is required"))?,
        },
        "route" => {
            let from = route_from.ok_or_else(|| format!("{command}: --from is required"))?;
            let to = route_to.ok_or_else(|| format!("{command}: --to is required"))?;
            if from == to {
                return Err(format!("{command}: --from and --to are the same station"));
            }
            Action::Route { from, to }
        }
        "resume" => Action::Resume,
        _ => Action::Recover,
    };
    Ok(SessionCommand {
        checkpoint,
        log,
        path,
        json,
        action,
    })
}

/// The refusals every command makes before it locks, reads or writes
/// anything: a pair inside the installation (#163), a link for either file,
/// and a log directory that is missing or is not the checkpoint's (#162).
fn guard(command: &Job) -> Result<(), Refusal> {
    refuse_inside_installation(command.named_root(), &[&command.checkpoint, &command.log])
        .map_err(Refusal::Failed)
        .and_then(|()| refuse_links(command))
        .and_then(|()| require_log_directory(command))
}

/// Runs `rt3ctl sim session`, under no named profile.
pub fn run(command: SessionCommand) -> ExitCode {
    match run_as(command, Choice::default()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(refusal) => {
            eprintln!("rt3ctl: {refusal}");
            ExitCode::from(1)
        }
    }
}

/// Runs a command under a profile.
pub fn run_as(command: SessionCommand, choice: Choice) -> Result<(), Refusal> {
    dispatch(command, choice, true)
}
pub(crate) fn dispatch(
    command: SessionCommand,
    choice: Choice,
    report: bool,
) -> Result<(), Refusal> {
    let command = Job { command, choice };
    guard(&command)?;
    match &command.action {
        Action::Init { save, inputs } => init(&command, save, inputs, false),
        Action::ImportSave { save, inputs } => init(&command, save, inputs, true),
        Action::InitMap {
            map,
            months,
            seed,
            costs,
            computer_players,
        } => init_map(
            &command,
            map,
            *months,
            *seed,
            *costs,
            Choices {
                computer_players: *computer_players,
                ..Choices::default()
            },
            report,
        ),
        Action::InitMapOn {
            level,
            map,
            months,
            seed,
            computer_players,
        } => init_map(
            &command,
            map,
            *months,
            *seed,
            true,
            Choices {
                computer_players: *computer_players,
                level: Some(*level),
                ..Choices::default()
            },
            report,
        ),
        Action::InitMapOpened {
            number,
            level,
            map,
            months,
            seed,
            costs,
            computer_players,
        } => init_map(
            &command,
            map,
            *months,
            *seed,
            *costs,
            Choices {
                computer_players: *computer_players,
                level: *level,
                opening: Some(*number),
                ..Choices::default()
            },
            report,
        ),
        Action::InitMapChosen {
            map,
            months,
            seed,
            costs,
            choices,
        } => init_map(&command, map, *months, *seed, *costs, *choices, report),
        Action::Step { ticks } => step(&command, *ticks),
        Action::SetHorizon { months } => {
            commit_order(&command, SessionOrder::SetHorizon { months: *months })
        }
        Action::Order { order } => commit_order(&command, order.clone()),
        Action::Route { from, to } => route(&command, *from, *to),
        Action::Resume => resume(&command),
        Action::Recover => recover(&command),
    }
}

/// Refuses a checkpoint or log path that is a symbolic link, before
/// anything is locked, read or written: a link would let the file read, its
/// lock, the directory synced and the entry replaced disagree. Directories
/// on the way may be links; the file's own name may not.
fn refuse_links(command: &Job) -> Result<(), Refusal> {
    for path in [&command.checkpoint, &command.log] {
        if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
            return Err(format!(
                "{} is a symbolic link; rt3ctl reads and writes a session's checkpoint and log \
                 only at their own paths: give the file's real path",
                path.display()
            )
            .into());
        }
    }
    Ok(())
}

/// The `/`-separated path from directory `from` to `name` in directory
/// `to`, both directories canonical; `None` when they share no root or a
/// part is not UTF-8.
fn relative_path(from: &Path, to: &Path, name: &std::ffi::OsStr) -> Option<String> {
    use std::path::Component;
    let from: Vec<Component> = from.components().collect();
    let to: Vec<Component> = to.components().collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    if common == 0 {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for component in &from[common..] {
        match component {
            Component::Normal(_) => parts.push(".."),
            _ => return None,
        }
    }
    for component in &to[common..] {
        match component {
            Component::Normal(part) => parts.push(part.to_str()?),
            _ => return None,
        }
    }
    parts.push(name.to_str()?);
    Some(parts.join("/"))
}

/// The log's path relative to the checkpoint's directory, as a checkpoint
/// records it. Both directories must exist.
fn log_relative_to_checkpoint(command: &Job) -> Result<String, Refusal> {
    let directory = |path: &Path| {
        fs::canonicalize(parent_directory(path))
            .map_err(|error| Refusal::Failed(format!("{}: {error}", path.display())))
    };
    let name = command
        .log
        .file_name()
        .ok_or_else(|| Refusal::Failed(format!("{}: not a file path", command.log.display())))?;
    relative_path(
        &directory(&command.checkpoint)?,
        &directory(&command.log)?,
        name,
    )
    .ok_or_else(|| {
        Refusal::Failed(format!(
            "{}: the log's path relative to the checkpoint is not valid UTF-8, or they share no \
             root; put them where one names the other in UTF-8",
            command.log.display()
        ))
    })
}

/// Whether a file lies in the folder that the checkpoint is or will be in.
fn lies_beside(file: &Path, checkpoint: &Path) -> bool {
    let folder = |path: &Path| fs::canonicalize(parent_directory(path)).ok();
    folder(file).is_some_and(|one| Some(one) == folder(checkpoint))
}

/// Refuses a log whose directory is not there (#162). Such a log is not the
/// checkpoint's: a mismatch to name, not the plain error that resolving or
/// locking it would give. `init` has no checkpoint yet and is not asked.
fn require_log_directory(command: &Job) -> Result<(), Refusal> {
    if matches!(
        command.action,
        Action::Init { .. }
            | Action::InitMap { .. }
            | Action::InitMapOn { .. }
            | Action::InitMapChosen { .. }
            | Action::ImportSave { .. }
    ) {
        return Ok(());
    }
    match fs::canonicalize(parent_directory(&command.log)) {
        Ok(_) => Ok(()),
        Err(error) => Err(Refusal::LogMismatch(format!(
            "{}: the log's directory cannot be resolved ({error}); a checkpoint is used only \
             with its own log",
            command.log.display()
        ))),
    }
}

/// Refuses a log other than the one the checkpoint records: a copy of the
/// log elsewhere matches its header and prefix, and an order committed to
/// it would strand one committed to the real log.
fn check_log_binding(command: &Job, checkpoint: &Checkpoint) -> Result<(), Refusal> {
    let given = log_relative_to_checkpoint(command)?;
    if given != checkpoint.boot.log {
        return Err(Refusal::LogMismatch(format!(
            "the checkpoint's log is {:?} relative to its directory, and the log given is {:?}; \
             a checkpoint is used only with its own log (a pair may be moved, both files \
             together, keeping their relative places)",
            checkpoint.boot.log, given
        )));
    }
    Ok(())
}

/// The recorded boot: the session's identity, the inputs, the save's path
/// and its SHA-256.
#[derive(Debug, Clone)]
struct Recorded {
    /// Drawn once by `init` and kept by every later write, so two sessions
    /// booted alike still have different checkpoint files, and a log line
    /// bound to one never fits the other.
    session_id: String,
    /// The log's path relative to the checkpoint's directory, `/`-separated:
    /// the one log this checkpoint is resumed with.
    log: String,
    /// The profile it was begun under and keeps, or none for a game that
    /// names none (version 1).
    profile: Option<KeptProfile>,
    source: BootSource,
    inputs: BootInputs,
    saved_position_basis: SavedPositionBasis,
}

/// What a session was booted from.
#[derive(Debug, Clone)]
enum BootSource {
    /// An original save, by its absolute path and SHA-256.
    Save {
        path: PathBuf,
        sha256: String,
        /// Begun from the state the save has, by these rules; otherwise a trip on its map.
        imported: Option<ImportedRules>,
        /// It lies in the checkpoint's own folder, and is recorded by its name alone, so that
        /// the folder can be moved with both. For a game begun from its state only.
        beside: bool,
    },
    /// A map of the installation (`maps/<name>.gmp`), by name and SHA-256.
    /// `costs` makes it a game with costs instead of a sandbox, and `rules`
    /// one judged by the map's own rules, with the facts of that version.
    /// With `bridges`, track over water is a bridge, and with `freight` trains
    /// carry the map's. With `trains` a purchase adds a train, and with
    /// `territories` the company builds where it has the rights. With `industry`
    /// it can own the map's and build its own; with `market` it pays the original's
    /// prices and buys the locomotives of the date. With `events` it is told the
    /// map's news, asked its choices, and changed by what its events do. With
    /// `express` passengers, mail and troops travel, and a train can be told what to
    /// take on. With `money` the company has bonds and shares and the player a purse.
    /// With `pull` locomotives differ in what they pull, and slopes slow a train. With
    /// `services` towers and sheds alone give trains water, sand and oil. With
    /// `standing` the railways the map starts with stand, and the player runs their own.
    /// With `track_limit` the company lays no more track than the map's events let it, and
    /// with `build_bars` it builds what the map lets it alone. With `map_upgrades` the
    /// industries that stand upgraded on the map are so. With
    /// `rivals` the other companies of the map do business, and from version 2 on found
    /// others and lay lines, and from version 3 on everybody deals in their shares and the
    /// player can buy them. From version 2 of `money` on the player's own company can end.
    /// With `towns` they gain and lose buildings each month. With `community` the game
    /// is played by that version of 1.06's own rules, which only a community profile's is.
    Map {
        name: String,
        sha256: String,
        costs: bool,
        rules: Option<u32>,
        bridges: Option<u32>,
        freight: Option<u32>,
        trains: Option<u32>,
        territories: bool,
        industry: bool,
        market: bool,
        events: Option<u32>,
        express: bool,
        money: Option<u32>,
        pull: bool,
        services: Option<u32>,
        standing: bool,
        track_limit: bool,
        build_bars: Option<u32>,
        obstacles: bool,
        shared_track: bool,
        city_bonus: bool,
        weather: bool,
        map_upgrades: bool,
        first_loads: bool,
        rivals: Option<u32>,
        computer_players: u8,
        towns: Option<u32>,
        /// By what rules its towns are drawn as it opens, and the number they are drawn
        /// from where one was named; else the seed gives it.
        opening: Option<u32>,
        opening_number: Option<u32>,
        community: Option<u32>,
        level: Option<Level>,
        /// Absent where it is the year the map proposes.
        start_year: Option<u32>,
        sandbox: Option<Sandbox>,
    },
}

/// What is chosen of a new game beside its map, seed and length.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Choices {
    pub computer_players: u8,
    pub level: Option<Level>,
    /// The number its towns are drawn from, else the seed's.
    pub opening: Option<u32>,
    /// The year it begins in, else the one that is proposed: the map's, and for a sandbox
    /// [`engine::session::SANDBOX_YEAR`].
    pub start_year: Option<u32>,
    /// Makes a game without costs a sandbox as the original has it, which looks at no event of
    /// the map. Without it one without costs has the map's goal, as such games always had.
    pub sandbox: Option<Sandbox>,
}

/// The versions of the rules that a game begun from a save's state is played by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ImportedRules {
    /// How a save's state is taken over: since the second version its towns go on as dense
    /// as they are, and not from the map's density.
    pub state: u32,
    pub trains: u32,
    pub events: u32,
    pub towns: u32,
    pub money: u32,
    pub rivals: u32,
    pub bridges: u32,
    pub freight: u32,
    /// Trains are served at towers and sheds alone, else at every station too.
    pub services: Option<u32>,
    /// 1.06's own rules, in a run of a community profile.
    pub community: Option<u32>,
    /// The save's own level of difficulty.
    pub level: Option<Level>,
    /// What the companies have counted, and the territories it is counted by. Without it all
    /// counts begin at nothing and there are no territories.
    pub counts: Option<u32>,
    /// The scenario's own rules, which go on from where the save has them. Without them
    /// there is no goal, no news and no question.
    pub rules: Option<u32>,
}

/// What a player who runs no company can do, for somebody who reads the report alone: found
/// one, stand for the chair of another, deal in shares, or wait.
fn without_a_company(session: &Session, without: &engine::session::WithoutCompany) -> Value {
    let range = |one: rt3_kit::companies::Range| json!({"least": one.least, "most": one.most, "step": one.step});
    let found = match session.own_money_to_found_with() {
        Some(own) => {
            let outside = |own| rt3_kit::companies::Range::outside_for(own, session.reputation());
            json!({
                "order": "found-company",
                "own": range(own),
                "outside_for_the_least": range(outside(own.least)),
                "outside_for_the_most": range(outside(own.most)),
            })
        }
        None if without.founding_barred => json!("the map lets nobody found a second company"),
        None => json!("it takes $80,000 to spend, in cash and on shares"),
    };
    let chair = |(company, outlook, refused): &(u32, ChairOutlook, Option<MoneyRefusal>)| {
        json!({
            "company": company,
            "shares": outlook.shares,
            "yours": outlook.yours,
            "needed_to_ask": outlook.needed,
            "not_now": refused.as_ref().map(|why| format!("{why:?}")),
        })
    };
    json!({
        "since": without.since.to_string(),
        "how": match without.loss {
            Loss::Dismissed => "dismissed by the shareholders",
            Loss::WoundUp => "wound up by the creditors",
        },
        "reputation": session.reputation(),
        "found": found,
        "chairs": without.chairs.iter().map(chair).collect::<Vec<_>>(),
        "deal_in_shares": without.may_trade,
        "wait": "the scenario is judged on",
    })
}

/// The versions of how a save's state is taken over (`save_state`).
const STATE_VERSION: u32 = HELD_SINCE;
pub(crate) const DENSITY_SINCE: u32 = 2;
/// Since this one the industries keep the books they have in the save.
pub(crate) const BOOKS_SINCE: u32 = 3;
/// Since this one the economy goes on as it is driven in the save.
pub(crate) const ECONOMY_SINCE: u32 = 4;
/// Since this one what the scenario keeps the player from building holds.
pub(crate) const BARS_SINCE: u32 = 5;
/// Since this one an industry that was upgraded is so, and the others go on towards it.
pub(crate) const UPGRADES_SINCE: u32 = 6;
/// Since this one the save's buildings stop track (`obstacles` 1).
pub(crate) const OBSTACLES_SINCE: u32 = 7;
/// Since this one track may join another company's (`shared_track` 1), and does where it does
/// in the save, and what cities offer in it to who connects them stands (`city_bonus` 1),
/// the weather goes on from the spell it is in (`weather` 1),
/// and a map whose cargo was made once stays so (`first_loads` 1).
pub(crate) const SHARED_SINCE: u32 = 8;
/// Since this one trains keep the caboose and the dining car they were told to take along.
pub(crate) const EXTRAS_SINCE: u32 = 9;
/// Since this one a warning that the shareholders gave stands, so that they dismiss in the year
/// after it.
pub(crate) const WARNED_SINCE: u32 = 10;
/// Since this one a stop where each car is chosen by itself stays so.
pub(crate) const CARS_SINCE: u32 = 11;
/// Since this one trains keep their priority, those that the player stopped stay so, and one
/// that has broken down is not mended by the import.
pub(crate) const HELD_SINCE: u32 = 12;

/// The rules of an imported game that have had one version so far, by their names in a
/// boot. Its checkpoint has them all, so that the next version of one can tell its games.
const RULES_OF_ONE_VERSION: [(&str, u32); 5] = [
    ("express", engine::carriage::EXPRESS_VERSION),
    ("industry", engine::industry::INDUSTRY_VERSION),
    ("market", engine::market::MARKET_VERSION),
    ("pull", engine::pull::PULL_VERSION),
    ("standing", engine::standing::STANDING_VERSION),
];
/// Whoever gives one of these a second version makes it a field of [`ImportedRules`], 1 in
/// [`ImportedRules::UNNAMED`]: imported games are kept that name none.
const _: () = {
    let mut at = 0;
    while at < RULES_OF_ONE_VERSION.len() {
        assert!(RULES_OF_ONE_VERSION[at].1 == 1);
        at += 1;
    }
};

impl ImportedRules {
    /// Of a new game from a save's bytes, by the rules of a run.
    fn newest(
        rules: Rules,
        state: &save::SaveGame,
        bytes: &[u8],
    ) -> Result<ImportedRules, &'static str> {
        let level = save::level(bytes).and_then(|level| Level::of(u64::from(level)));
        let patched = rules != Rules::V105;
        // Kept games of these are opened as before: they are refused as they begin.
        if save::sandbox(bytes).ok_or("the saved settings do not read")? {
            return Err("this is a save of a sandbox game, and those are not played on yet");
        }
        let players = state.players.records.iter();
        if players
            .filter(|one| rt3_kit::players::is_a_person(one))
            .count()
            > 1
        {
            return Err("several persons play in this save, and only games of one are played on");
        }
        let start = rt3_kit::money::read_saved(bytes, state)
            .ok_or("the saved player and company accounts do not read")?;
        // A game founds the player's company as it begins, and no order founds one later.
        let calendar = rt3_kit::calendar::read(bytes).ok_or("the saved calendar does not read")?;
        if start.company.is_none() && calendar.current != calendar.start {
            return Err(
                "you have no company in this save, and one is founded here only as a game \
                 begins: found one in the original and save again",
            );
        }
        Ok(ImportedRules {
            state: STATE_VERSION,
            trains: engine::session::TRAINS_VERSION,
            events: engine::effects::EVENTS_VERSION,
            towns: towns_version(bytes),
            money: engine::money::MONEY_VERSION,
            rivals: engine::rivals::RIVALS_VERSION,
            bridges: engine::bridge::BRIDGES_VERSION,
            freight: engine::carriage::FREIGHT_VERSION,
            services: Some(engine::services::SERVICES_VERSION),
            community: patched.then_some(engine::session::COMMUNITY_VERSION),
            level: Some(level.ok_or("the saved level of difficulty does not read")?),
            counts: Some(engine::session::COUNTS_VERSION),
            rules: Some(rules_version(bytes)),
        })
    }

    /// Of a game whose checkpoint names none, as the first ones did not (#566).
    const UNNAMED: ImportedRules = ImportedRules {
        state: 1,
        trains: 2,
        events: 1,
        towns: 2,
        money: 2,
        rivals: engine::rivals::INDUSTRY_VERSION,
        bridges: 1,
        freight: 1,
        services: None,
        community: None,
        level: None,
        counts: None,
        rules: None,
    };
}

impl Recorded {
    fn computer_players(&self) -> u8 {
        match self.source {
            BootSource::Map {
                computer_players, ..
            } => computer_players,
            BootSource::Save { .. } => 0,
        }
    }

    /// Makes a new game one of a named profile. One of 1.06 is played by the newest
    /// version of its own rules, where the game has freight for them to act on: *Go
    /// West!* has its own fares, and stays with the rules of 1.05.
    fn play_as(&mut self, kept: KeptProfile) {
        let patched = kept.profile.rules() != Rules::V105;
        if let BootSource::Map {
            freight, community, ..
        } = &mut self.source
        {
            *community =
                (patched && freight.is_some()).then_some(engine::session::COMMUNITY_VERSION);
        }
        self.profile = Some(kept);
    }

    /// The version of 1.06's own rules it is played by.
    fn community(&self) -> Option<u32> {
        match &self.source {
            BootSource::Map { community, .. } => *community,
            BootSource::Save { imported, .. } => imported.and_then(|rules| rules.community),
        }
    }
}

/// A map name as `--map` takes it: a file stem of the installation's `maps`
/// directory, with or without the `.gmp` extension, never a path.
pub(crate) fn map_name(text: &str) -> Result<String, String> {
    let name = text.strip_suffix(".gmp").unwrap_or(text);
    if name.is_empty()
        || name.starts_with('.')
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\' | ':'))
    {
        return Err(format!(
            "{text:?} is not a map name: give a map of the installation's maps directory, as \
             in --map \"Go West!\""
        ));
    }
    Ok(name.to_string())
}

/// A loaded checkpoint.
#[derive(Debug, Clone)]
struct Checkpoint {
    boot: Recorded,
    tick: u64,
    month: u32,
    horizon_months: Option<u32>,
    finished: bool,
    orders: u64,
    log_sha256: String,
    state_sha256: String,
    /// SHA-256 of the checkpoint file's bytes, which a log line appended
    /// against it records.
    file_sha256: String,
}

/// `state_sha256` is the session's digest, in hex.
fn checkpoint_bytes(boot: &Recorded, session: &Session, log: &[u8], state_sha256: &str) -> Vec<u8> {
    canonical_checkpoint(&checkpoint_value(boot, session, log, state_sha256))
}

fn checkpoint_value(boot: &Recorded, session: &Session, log: &[u8], state_sha256: &str) -> Value {
    let stations: Vec<Value> = boot
        .inputs
        .stations
        .iter()
        .map(|(slot, label)| json!([slot, label]))
        .collect();
    let mut value = json!({
        "format": FORMAT,
        "version": CHECKPOINT_VERSION,
        "session_version": SESSION_VERSION,
        "session_id": boot.session_id,
        "log": boot.log,
        "boot": {
            "months": boot.inputs.months,
            "seed": boot.inputs.seed,
            "stations": stations,
            "saved_consist": boot.inputs.saved_consist,
            "saved_route": boot.inputs.saved_route,
        },
        "tick": session.tick(),
        "month": session.month(),
        "horizon_months": session.horizon_months(),
        "finished": session.finished(),
        "orders": session.orders().len(),
        "log_sha256": digest_hex(log),
        "state_sha256": state_sha256,
    });
    match &boot.source {
        BootSource::Save {
            path,
            sha256,
            imported,
            beside,
        } => {
            let whole = Some(path.as_os_str());
            let kept = path.file_name().filter(|_| *beside).or(whole);
            let kept = kept.and_then(|path| path.to_str());
            value["boot"]["save"] = json!(kept.expect("init records only UTF-8 save paths"));
            value["boot"]["save_sha256"] = json!(sha256);
            if let Some(rules) = imported {
                value["boot"]["save_state"] = json!(rules.state);
                value["boot"]["trains"] = json!(rules.trains);
                value["boot"]["events"] = json!(rules.events);
                value["boot"]["towns"] = json!(rules.towns);
                value["boot"]["money"] = json!(rules.money);
                value["boot"]["rivals"] = json!(rules.rivals);
                value["boot"]["bridges"] = json!(rules.bridges);
                value["boot"]["freight"] = json!(rules.freight);
                for (name, version) in RULES_OF_ONE_VERSION {
                    value["boot"][name] = json!(version);
                }
                if let Some(version) = rules.services {
                    value["boot"]["services"] = json!(version);
                }
                if let Some(version) = rules.community {
                    value["boot"]["community"] = json!(version);
                }
                if let Some(level) = rules.level {
                    value["boot"][LEVEL] = json!(level.number());
                }
                if let Some(version) = rules.counts {
                    value["boot"][COUNTS] = json!(version);
                }
                if let Some(version) = rules.rules {
                    value["boot"]["rules"] = json!(version);
                }
            }
        }
        BootSource::Map {
            name,
            sha256,
            costs,
            rules,
            bridges,
            freight,
            trains,
            territories,
            industry,
            market,
            events,
            express,
            money,
            pull,
            services,
            standing,
            track_limit,
            build_bars,
            obstacles,
            shared_track,
            city_bonus,
            weather,
            map_upgrades,
            first_loads,
            rivals,
            computer_players,
            towns,
            opening,
            opening_number,
            community,
            level,
            start_year,
            sandbox,
        } => {
            value["boot"]["map"] = json!(name);
            value["boot"]["map_sha256"] = json!(sha256);
            // Absent means a sandbox, as every map start was before.
            if *costs {
                value["boot"]["costs"] = json!(COSTS_VERSION);
            }
            // Absent in every map start made before there were any.
            if let Some(version) = rules {
                value["boot"]["rules"] = json!(version);
            }
            // Absent where track lies on the water, as it did before.
            if let Some(version) = bridges {
                value["boot"]["bridges"] = json!(version);
            }
            // Absent where a trip earns the declared fare.
            if let Some(version) = freight {
                value["boot"]["freight"] = json!(version);
            }
            // Absent where a purchase replaces the one train.
            if let Some(version) = trains {
                value["boot"]["trains"] = json!(version);
            }
            // Absent where the company builds anywhere.
            if *territories {
                value["boot"]["territories"] = json!(engine::territory::TERRITORIES_VERSION);
            }
            // Absent where nobody owns an industry.
            if *industry {
                value["boot"]["industry"] = json!(engine::industry::INDUSTRY_VERSION);
            }
            // Absent where track is $70 a unit and every locomotive is sold.
            if *market {
                value["boot"]["market"] = json!(engine::market::MARKET_VERSION);
            }
            // Absent where a choice is never asked and most effects pass.
            if let Some(version) = events {
                value["boot"]["events"] = json!(version);
            }
            // Absent where trains carry goods alone.
            if *express {
                value["boot"]["express"] = json!(engine::carriage::EXPRESS_VERSION);
            }
            // Absent where nothing is borrowed and nobody owns the company.
            if let Some(version) = money {
                value["boot"]["money"] = json!(version);
            }
            if *pull {
                value["boot"]["pull"] = json!(engine::pull::PULL_VERSION);
            }
            // Absent where every station serves the trains.
            if let Some(version) = services {
                value["boot"]["services"] = json!(version);
            }
            // Absent where a company the map has for the player gets its money alone.
            if *standing {
                value["boot"]["standing"] = json!(engine::standing::STANDING_VERSION);
            }
            // Absent where the map does not limit track, and where it was not heeded.
            if *track_limit {
                value["boot"]["track_limit"] = json!(engine::session::TRACK_LIMIT_VERSION);
            }
            // Absent where the map bars nothing, and where it was not heeded.
            if let Some(version) = build_bars {
                value["boot"]["build_bars"] = json!(version);
            }
            // Absent where track ran through the buildings a game drew.
            if *obstacles {
                value["boot"]["obstacles"] = json!(engine::freight::OBSTACLES_VERSION);
            }
            // Absent where no track may join another company's.
            if *shared_track {
                value["boot"]["shared_track"] = json!(engine::session::SHARED_TRACK_VERSION);
            }
            // Absent where no city offers anything to who connects it.
            if *city_bonus {
                value["boot"]["city_bonus"] = json!(engine::session::CITY_BONUS_VERSION);
            }
            // Absent where the weather slows nobody.
            if *weather {
                value["boot"]["weather"] = json!(engine::weather::WEATHER_VERSION);
            }
            // Absent where none stands on the map, and where it was not heeded.
            if *map_upgrades {
                value["boot"]["map_upgrades"] = json!(engine::carriage::MAP_UPGRADES_VERSION);
            }
            // Absent where the map gives no cargo once, and in games begun before.
            if *first_loads {
                value["boot"]["first_loads"] = json!(engine::carriage::FIRST_LOADS_VERSION);
            }
            // Absent where the map has nobody else, and where they stood idle.
            if let Some(version) = rivals {
                value["boot"]["rivals"] = json!(version);
            }
            if *computer_players > 0 {
                value["boot"][COMPUTER_PLAYERS] = json!(computer_players);
            }
            // Absent where the towns keep the buildings they open with.
            if let Some(version) = towns {
                value["boot"]["towns"] = json!(version);
            }
            // Absent where the engine's own generator drew the towns.
            if let Some(version) = opening {
                value["boot"][OPENING] = json!(version);
            }
            // Absent where the seed gives it.
            if let Some(number) = opening_number {
                value["boot"][OPENING_NUMBER] = json!(number);
            }
            // Absent in every game played by the rules of 1.05.
            if let Some(version) = community {
                value["boot"]["community"] = json!(version);
            }
            // Absent in a sandbox, and in every game made before there were levels.
            if let Some(level) = level {
                value["boot"][LEVEL] = json!(level.number());
            }
            // Absent in the year the map proposes, and in every game made before there was a
            // choice. The session's digest has the year of them all.
            if let Some(year) = start_year {
                value["boot"][START_YEAR] = json!(year);
            }
            // Absent with costs, and in games without them from before.
            if let Some(chosen) = sandbox {
                let mut chosen = sandbox_json(*chosen);
                chosen["version"] = json!(engine::session::SANDBOX_VERSION);
                value["boot"][SANDBOX] = chosen;
            }
        }
    }
    // Preserve the serialized basis of older checkpoints when updating them.
    if boot.inputs.saved_position {
        value["boot"]["saved_position"] = json!(true);
        if boot.saved_position_basis == SavedPositionBasis::LeadCar {
            value["boot"]["saved_position_basis"] = json!("lead_car");
        }
    }
    // Absent in every game begun before there were angles of our own.
    if boot.inputs.angles == Angles::Rounded {
        value["boot"][ANGLES] = json!(engine::exact::ANGLES_VERSION);
    }
    if let Some(profile) = &boot.profile {
        value["version"] = json!(PROFILE_CHECKPOINT_VERSION);
        value[PROFILE] = profile.json();
    }
    value
}

/// The bytes a checkpoint value is written as: pretty JSON and a newline.
fn canonical_checkpoint(value: &Value) -> Vec<u8> {
    let mut text = serde_json::to_string_pretty(value).expect("checkpoint JSON");
    text.push('\n');
    text.into_bytes()
}

fn is_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn corrupt(detail: impl Into<String>) -> Refusal {
    Refusal::CheckpointCorrupt(detail.into())
}

fn only_fields(object: &Map<String, Value>, allowed: &[&str], what: &str) -> Result<(), Refusal> {
    match object.keys().find(|key| !allowed.contains(&key.as_str())) {
        Some(extra) => Err(corrupt(format!("{what} has an unexpected field {extra:?}"))),
        None => Ok(()),
    }
}

fn u64_field(object: &Map<String, Value>, name: &str, what: &str) -> Result<u64, Refusal> {
    object
        .get(name)
        .and_then(Value::as_u64)
        .ok_or_else(|| corrupt(format!("{what} has no whole-number {name}")))
}

fn u32_field(object: &Map<String, Value>, name: &str, what: &str) -> Result<u32, Refusal> {
    u32::try_from(u64_field(object, name, what)?)
        .map_err(|_| corrupt(format!("{what}'s {name} is too large")))
}

fn str_field<'v>(
    object: &'v Map<String, Value>,
    name: &str,
    what: &str,
) -> Result<&'v str, Refusal> {
    object
        .get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| corrupt(format!("{what} has no text {name}")))
}

fn bool_field(object: &Map<String, Value>, name: &str, what: &str) -> Result<bool, Refusal> {
    object
        .get(name)
        .and_then(Value::as_bool)
        .ok_or_else(|| corrupt(format!("{what} has no true/false {name}")))
}

fn digest_field(object: &Map<String, Value>, name: &str, what: &str) -> Result<String, Refusal> {
    let text = str_field(object, name, what)?;
    if !is_digest(text) {
        return Err(corrupt(format!(
            "{what}'s {name} is not a SHA-256 in lower-case hex"
        )));
    }
    Ok(text.to_string())
}

/// Reads and checks a checkpoint's form. Whether it describes the state its
/// inputs and log produce is checked by [`replay`].
fn load_checkpoint(path: &Path) -> Result<Checkpoint, Refusal> {
    let bytes = fs::read(path).map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            corrupt(format!("{}: no checkpoint there ({error})", path.display()))
        } else {
            Refusal::Failed(format!("{}: {error}", path.display()))
        }
    })?;
    parse_checkpoint(&bytes, path)
}

/// Whether a session and its log are whole and belong together, by their bytes alone, and
/// nothing was left half written: for a game that is given to others.
pub(crate) fn check_shared(checkpoint: &[u8], log: &[u8]) -> Result<(), Refusal> {
    let checkpoint = parse_checkpoint(checkpoint, Path::new("session.json"))?;
    let (lines, covered) = lines_of(&checkpoint, log)?;
    match lines.len() == covered {
        true => Ok(()),
        false => Err(Refusal::LogMismatch(
            "an order was given that the session does not have yet; open the game once first"
                .to_string(),
        )),
    }
}

/// The checkpoint in `bytes`, which lie at `path`.
fn parse_checkpoint(bytes: &[u8], path: &Path) -> Result<Checkpoint, Refusal> {
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|error| corrupt(format!("{}: not JSON ({error})", path.display())))?;
    // A checkpoint is exactly as written: its canonical rendering. This
    // refuses a member given twice, which a JSON reader would collapse to its
    // last value, before any member (the versions included) is read.
    if canonical_checkpoint(&value) != bytes {
        return Err(corrupt(
            "the checkpoint is not in the canonical form rt3ctl writes (a member given twice, \
             reordered or reformatted)",
        ));
    }
    let object = value
        .as_object()
        .ok_or_else(|| corrupt("the checkpoint is not a JSON object"))?;
    if object.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(corrupt(format!(
            "the checkpoint's format is not {FORMAT:?}"
        )));
    }
    // The versions are read before the other fields, so a checkpoint from
    // another version is named as such rather than as corrupt.
    let version = u64_field(object, "version", "the checkpoint")?;
    if ![CHECKPOINT_VERSION, PROFILE_CHECKPOINT_VERSION].contains(&version) {
        return Err(Refusal::CheckpointVersion(format!(
            "checkpoint format version {version}; this rt3ctl reads versions \
             {CHECKPOINT_VERSION} and {PROFILE_CHECKPOINT_VERSION}"
        )));
    }
    let session_version = u64_field(object, "session_version", "the checkpoint")?;
    if session_version != u64::from(SESSION_VERSION) {
        return Err(Refusal::CheckpointVersion(format!(
            "session version {session_version}; this rt3ctl's session is version {SESSION_VERSION}, \
             whose digests differ"
        )));
    }
    let profile = if version == CHECKPOINT_VERSION {
        only_fields(object, &CHECKPOINT_FIELDS, "the checkpoint")?;
        None
    } else {
        let fields: Vec<&str> = CHECKPOINT_FIELDS.into_iter().chain([PROFILE]).collect();
        only_fields(object, &fields, "the checkpoint")?;
        Some(KeptProfile::from_checkpoint(object)?)
    };
    let boot = object
        .get("boot")
        .and_then(Value::as_object)
        .ok_or_else(|| corrupt("the checkpoint has no boot object"))?;
    only_fields(boot, &BOOT_FIELDS, "the checkpoint's boot")?;
    let what = "the checkpoint's boot";
    let mut stations = Vec::new();
    for entry in boot
        .get("stations")
        .and_then(Value::as_array)
        .ok_or_else(|| corrupt(format!("{what} has no stations list")))?
    {
        let (slot, label) = entry
            .as_array()
            .filter(|pair| pair.len() == 2)
            .and_then(|pair| Some((pair[0].as_u64()?, pair[1].as_str()?)))
            .ok_or_else(|| corrupt(format!("{what} has a station that is not [slot, label]")))?;
        let slot =
            usize::try_from(slot).map_err(|_| corrupt(format!("{what} has a too large slot")))?;
        stations.push((slot, label.to_string()));
    }
    // Only inputs `init` accepts: stations on the slots 0 and 1, each once
    // and with a label, and none with the saved route.
    let mut slots: Vec<usize> = stations.iter().map(|(slot, _)| *slot).collect();
    slots.sort_unstable();
    slots.dedup();
    if slots.len() != stations.len()
        || slots.iter().any(|slot| *slot > 1)
        || stations.iter().any(|(_, label)| label.is_empty())
    {
        return Err(corrupt(format!(
            "{what}'s stations are not ones init accepts (on the slots 0 and 1, each once, with \
             a label)"
        )));
    }
    if bool_field(boot, "saved_route", what)? && !stations.is_empty() {
        return Err(corrupt(format!(
            "{what} combines the saved route with declared stations, which init refuses"
        )));
    }
    let months = u32_field(boot, "months", what)?;
    if months == 0 {
        return Err(corrupt(format!("{what}'s months is 0")));
    }
    let versioned = |field: &str, newest: u64| match boot.get(field) {
        None => Ok(None),
        Some(version) => match version.as_u64() {
            Some(number) if (1..=newest).contains(&number) => Ok(Some(number as u32)),
            _ => Err(Refusal::CheckpointVersion(format!(
                "{what} has {field} of version {version}; this rt3ctl reads version \
                     {newest}"
            ))),
        },
    };
    let patched = (profile.as_ref()).is_some_and(|kept| kept.profile.rules() != Rules::V105);
    let level = match boot.get(LEVEL) {
        None => None,
        Some(number) => Some(number.as_u64().and_then(Level::of).ok_or_else(|| {
            Refusal::CheckpointVersion(format!(
                "{what} has the level of difficulty {number}; this rt3ctl knows 0 to 3"
            ))
        })?),
    };
    let source = match (boot.get("save"), boot.get("map")) {
        (Some(_), None) => {
            let kept = PathBuf::from(str_field(boot, "save", what)?);
            // One beside the checkpoint is a name and nothing more.
            let beside = boot.contains_key("save_state")
                && kept
                    .file_name()
                    .is_some_and(|name| name == kept.as_os_str());
            let save = match beside {
                true => std::path::absolute(parent_directory(path))
                    .map(|folder| folder.join(&kept))
                    .map_err(|error| Refusal::Failed(format!("{}: {error}", path.display())))?,
                false => kept,
            };
            if !save.is_absolute() {
                return Err(corrupt(format!(
                    "{what}'s save {} is not an absolute path, which init always records",
                    save.display()
                )));
            }
            let map_only = [
                "map_sha256",
                "costs",
                "territories",
                "track_limit",
                COMPUTER_PLAYERS,
                OPENING,
                OPENING_NUMBER,
                START_YEAR,
                SANDBOX,
            ];
            // A game begun from a save's state names the rest too.
            let of_a_state = [
                "trains",
                "events",
                "towns",
                "money",
                "rivals",
                "services",
                "community",
                LEVEL,
                COUNTS,
                "rules",
            ];
            let trip = !boot.contains_key("save_state");
            let has = |field: &&str| boot.contains_key(*field);
            if map_only.iter().any(has)
                || trip && of_a_state.iter().any(has)
                || trip && RULES_OF_ONE_VERSION.iter().any(|(name, _)| has(name))
            {
                return Err(corrupt(format!(
                    "{what} has a map digest, costs, rules, bridges, freight, trains, \
                     territories, industry, a market, events, express, money, pull, \
                     standing railways, a limit to track, rivals, towns or rules of 1.06 \
                     and no map"
                )));
            }
            let state = match boot.get("save_state") {
                None => None,
                Some(revision)
                    if (1..=u64::from(STATE_VERSION)).contains(&revision.as_u64().unwrap_or(0)) =>
                {
                    revision.as_u64().map(|revision| revision as u32)
                }
                Some(_) => {
                    return Err(corrupt(format!(
                        "{what} has an unknown save-state revision"
                    )))
                }
            };
            if state.is_some()
                && (!stations.is_empty()
                    || bool_field(boot, "saved_consist", what)?
                    || bool_field(boot, "saved_route", what)?
                    || boot.contains_key("saved_position"))
            {
                return Err(corrupt(format!(
                    "{what} combines save-state import with trip options"
                )));
            }
            for (name, newest) in RULES_OF_ONE_VERSION {
                versioned(name, u64::from(newest))?;
            }
            let named = |field, newest: u32, unnamed| {
                versioned(field, u64::from(newest)).map(|version| version.unwrap_or(unnamed))
            };
            let first = ImportedRules::UNNAMED;
            let rules = ImportedRules {
                state: state.unwrap_or(first.state),
                trains: named("trains", engine::session::TRAINS_VERSION, first.trains)?,
                events: named("events", engine::effects::EVENTS_VERSION, first.events)?,
                towns: named("towns", engine::freight::TOWNS_NAMED_VERSION, first.towns)?,
                money: named("money", engine::money::MONEY_VERSION, first.money)?,
                rivals: named("rivals", engine::rivals::LATEST_VERSION, first.rivals)?,
                bridges: named("bridges", engine::bridge::BRIDGES_VERSION, first.bridges)?,
                freight: named("freight", engine::carriage::FREIGHT_VERSION, first.freight)?,
                services: versioned("services", u64::from(engine::services::SERVICES_VERSION))?,
                community: versioned("community", u64::from(engine::session::COMMUNITY_VERSION))?,
                level,
                counts: versioned(COUNTS, u64::from(engine::session::COUNTS_VERSION))?,
                rules: versioned("rules", u64::from(engine::session::RULES_COUNTING_POWER))?,
            };
            if rules.community.is_some() && !patched {
                return Err(corrupt(format!(
                    "{what} has rules of 1.06, and the game is of no community profile"
                )));
            }
            // The first games from saves had no rules, and those need what is counted.
            if rules
                .rules
                .is_some_and(|version| version < IMPORTED_RULES_SINCE)
                || rules.rules.is_some() && rules.counts.is_none()
            {
                return Err(corrupt(format!(
                    "{what} has rules of the map that no game from a save has"
                )));
            }
            let imported = state.map(|_| rules);
            BootSource::Save {
                path: save,
                sha256: digest_field(boot, "save_sha256", what)?,
                imported,
                beside,
            }
        }
        (None, Some(_)) => {
            let name = str_field(boot, "map", what)?;
            if map_name(name).as_deref() != Ok(name) || name.ends_with(".gmp") {
                return Err(corrupt(format!(
                    "{what}'s map {name:?} is not a map name as init records it"
                )));
            }
            if boot.contains_key("save_sha256")
                || boot.contains_key("save_state")
                || boot.contains_key(COUNTS)
                || !stations.is_empty()
                || bool_field(boot, "saved_consist", what)?
                || bool_field(boot, "saved_route", what)?
                || boot.contains_key("saved_position")
            {
                return Err(corrupt(format!(
                    "{what} combines a map start with an input only a save start takes"
                )));
            }
            let costs = versioned("costs", COSTS_VERSION)?.is_some();
            let community = versioned("community", u64::from(engine::session::COMMUNITY_VERSION))?;
            if community.is_some() && !patched {
                return Err(corrupt(format!(
                    "{what} has rules of 1.06, and the game is of no community profile"
                )));
            }
            let rules = versioned("rules", u64::from(engine::session::RULES_COUNTING_POWER))?;
            let rivals = versioned("rivals", u64::from(engine::rivals::LATEST_VERSION))?;
            let opening = versioned(OPENING, u64::from(engine::freight::OPENING_VERSION))?;
            let opening_number = match boot.get(OPENING_NUMBER) {
                None => None,
                Some(number) => {
                    let named = number
                        .as_u64()
                        .and_then(|number| u32::try_from(number).ok());
                    let drawn = opening.zip(named).and_then(|(version, number)| {
                        engine::freight::OpeningDraws::of(version, Some(number), 0)
                    });
                    Some(
                        drawn
                            .map(|drawn| drawn.number)
                            .ok_or_else(|| corrupt(format!("{what} has no opening {number}")))?,
                    )
                }
            };
            let computer_players = match boot.get(COMPUTER_PLAYERS) {
                None => 0,
                Some(count)
                    if costs && rivals.is_some_and(|v| v >= engine::rivals::SEATING_VERSION) =>
                {
                    count
                        .as_u64()
                        .filter(|n| (1..=15).contains(n))
                        .ok_or_else(|| {
                            corrupt(format!(
                                "{what} has an invalid computer player count: {count}"
                            ))
                        })? as u8
                }
                Some(_) => {
                    return Err(corrupt(format!(
                        "{what} has computer players but no seating rules"
                    )))
                }
            };
            let start_year = match boot.contains_key(START_YEAR) {
                true => Some(u32_field(boot, START_YEAR, what)?),
                false => None,
            };
            let sandbox = boot.get(SANDBOX).map(|kept| kept_sandbox(kept, what));
            let sandbox = sandbox.transpose()?;
            if sandbox.is_some() && costs {
                return Err(corrupt(format!("{what} is of a sandbox with costs")));
            }
            BootSource::Map {
                name: name.to_string(),
                sha256: digest_field(boot, "map_sha256", what)?,
                costs,
                rules,
                bridges: versioned("bridges", u64::from(engine::bridge::BRIDGES_VERSION))?,
                freight: versioned("freight", u64::from(engine::carriage::FREIGHT_VERSION))?,
                trains: versioned("trains", u64::from(engine::session::TRAINS_VERSION))?,
                territories: versioned(
                    "territories",
                    u64::from(engine::territory::TERRITORIES_VERSION),
                )?
                .is_some(),
                industry: versioned("industry", u64::from(engine::industry::INDUSTRY_VERSION))?
                    .is_some(),
                market: versioned("market", u64::from(engine::market::MARKET_VERSION))?.is_some(),
                events: versioned("events", u64::from(engine::effects::EVENTS_VERSION))?,
                express: versioned("express", u64::from(engine::carriage::EXPRESS_VERSION))?
                    .is_some(),
                money: versioned("money", u64::from(engine::money::MONEY_VERSION))?,
                pull: versioned("pull", u64::from(engine::pull::PULL_VERSION))?.is_some(),
                services: versioned("services", u64::from(engine::services::SERVICES_VERSION))?,
                standing: versioned("standing", u64::from(engine::standing::STANDING_VERSION))?
                    .is_some(),
                track_limit: versioned(
                    "track_limit",
                    u64::from(engine::session::TRACK_LIMIT_VERSION),
                )?
                .is_some(),
                build_bars: versioned(
                    "build_bars",
                    u64::from(engine::session::BUILD_BARS_VERSION),
                )?,
                obstacles: versioned("obstacles", u64::from(engine::freight::OBSTACLES_VERSION))?
                    .is_some(),
                shared_track: versioned(
                    "shared_track",
                    u64::from(engine::session::SHARED_TRACK_VERSION),
                )?
                .is_some(),
                city_bonus: versioned(
                    "city_bonus",
                    u64::from(engine::session::CITY_BONUS_VERSION),
                )?
                .is_some(),
                weather: versioned("weather", u64::from(engine::weather::WEATHER_VERSION))?
                    .is_some(),
                map_upgrades: versioned(
                    "map_upgrades",
                    u64::from(engine::carriage::MAP_UPGRADES_VERSION),
                )?
                .is_some(),
                first_loads: versioned(
                    "first_loads",
                    u64::from(engine::carriage::FIRST_LOADS_VERSION),
                )?
                .is_some(),
                rivals,
                computer_players,
                towns: versioned("towns", u64::from(engine::freight::TOWNS_NAMED_VERSION))?,
                opening,
                opening_number,
                community,
                level,
                start_year,
                sandbox,
            }
        }
        _ => {
            return Err(corrupt(format!(
                "{what} names exactly one of a save and a map"
            )))
        }
    };
    let log = str_field(object, "log", "the checkpoint")?;
    if log.is_empty()
        || log.starts_with('/')
        || log.split('/').any(|part| part.is_empty() || part == ".")
    {
        return Err(corrupt(format!(
            "the checkpoint's log {log:?} is not a relative path as init records it"
        )));
    }
    // An absent basis predates lead-car placement and must replay the old anchor.
    let saved_position = match boot.get("saved_position") {
        Some(_) => bool_field(boot, "saved_position", what)?,
        None => false,
    };
    let saved_position_basis = match boot.get("saved_position_basis") {
        None => SavedPositionBasis::TrainAnchor,
        Some(Value::String(basis)) if saved_position && basis == "lead_car" => {
            SavedPositionBasis::LeadCar
        }
        Some(_) => {
            return Err(corrupt(
                "the checkpoint has an invalid saved position basis",
            ))
        }
    };
    let angles = match versioned(ANGLES, u64::from(engine::exact::ANGLES_VERSION))? {
        None => Angles::Platform,
        Some(_) => Angles::Rounded,
    };
    let recorded = Recorded {
        session_id: digest_field(object, "session_id", "the checkpoint")?,
        log: log.to_string(),
        profile,
        source,
        inputs: BootInputs {
            months,
            seed: u64_field(boot, "seed", what)?,
            stations,
            saved_consist: bool_field(boot, "saved_consist", what)?,
            saved_route: bool_field(boot, "saved_route", what)?,
            saved_position,
            angles,
        },
        saved_position_basis,
    };
    let what = "the checkpoint";
    let horizon_months = match object.get("horizon_months") {
        Some(Value::Null) => None,
        Some(_) => Some(u32_field(object, "horizon_months", what)?),
        None => return Err(corrupt("the checkpoint has no horizon_months")),
    };
    Ok(Checkpoint {
        boot: recorded,
        tick: u64_field(object, "tick", what)?,
        month: u32_field(object, "month", what)?,
        horizon_months,
        finished: bool_field(object, "finished", what)?,
        orders: u64_field(object, "orders", what)?,
        log_sha256: digest_field(object, "log_sha256", what)?,
        state_sha256: digest_field(object, "state_sha256", what)?,
        file_sha256: digest_hex(bytes),
    })
}

/// Reads the log. A log is never optional: `init` creates it before the
/// checkpoint, and its header names the session, so a missing or other log
/// is never taken for this checkpoint's.
fn read_log(path: &Path) -> Result<Vec<u8>, Refusal> {
    fs::read(path).map_err(|error| {
        Refusal::LogMismatch(format!("{}: cannot read the log ({error})", path.display()))
    })
}

/// The header line that opens the log of a session. It carries the profile
/// its checkpoint carries, so neither is taken for a part of another pair.
fn log_version(profile: Option<&KeptProfile>, computer_players: u8) -> u64 {
    match (profile, computer_players) {
        (_, 1..) => SEATING_LOG_VERSION,
        (Some(_), 0) => PROFILE_LOG_VERSION,
        (None, 0) => LOG_VERSION,
    }
}

fn log_header(session_id: &str, profile: Option<&KeptProfile>, computer_players: u8) -> Vec<u8> {
    let mut value = json!({
        "format": LOG_FORMAT,
        "session_id": session_id,
        "version": log_version(profile, computer_players),
    });
    if let Some(profile) = profile {
        value[PROFILE] = profile.json();
    }
    if computer_players > 0 {
        value[COMPUTER_PLAYERS] = json!(computer_players);
    }
    let mut text = serde_json::to_string(&value).expect("header JSON");
    text.push('\n');
    text.into_bytes()
}

/// One parsed log line.
struct Line {
    seq: u64,
    at_tick: u64,
    /// SHA-256 of the checkpoint file the line was appended against.
    checkpoint_sha256: String,
    order: SessionOrder,
    state_sha256: String,
}

/// The log form of an order (#181): an object with one member named for the
/// order, as its canonical text names it, holding the order's fields. Every
/// order has exactly one form, which [`order_from_json`] reads back.
pub(crate) fn order_json(order: &SessionOrder) -> Value {
    match order {
        SessionOrder::SetHorizon { months } => json!({"set-horizon": {"months": months}}),
        SessionOrder::BuildTrackPath(path) => {
            let (joins, points) = path_json(path);
            json!({"build-track-path": {"joins": joins, "points": points}})
        }
        SessionOrder::LayTrack { path, laying } => {
            let (joins, points) = path_json(path);
            let mut order = json!({"lay-track": {
                "bridge": laying.bridge.name(),
                "double": laying.double,
                "joins": joins,
                "overpasses": laying.overpasses,
                "points": points,
                "tunnels": laying.tunnels.name(),
            }});
            // Each said only where it is so, as before there was any.
            if laying.valleys != Tunnels::Never {
                order["lay-track"]["valleys"] = json!(laying.valleys.name());
            }
            if laying.electric {
                order["lay-track"]["electric"] = json!(true);
            }
            order
        }
        SessionOrder::DoubleTrack { stretches } => {
            json!({"double-track": {"stretches": stretches_json(stretches)}})
        }
        SessionOrder::Electrify { stretches } => {
            json!({"electrify": {"stretches": stretches_json(stretches)}})
        }
        SessionOrder::AssignSchedule {
            train,
            stops,
            dwell_ticks,
        } => json!({"assign-schedule": {
            "dwell_ticks": dwell_ticks,
            "stops": stops,
            "train": train,
        }}),
        SessionOrder::BuyTrain { locomotive, cars } => {
            json!({"buy-train": {"cars": cars, "locomotive": locomotive}})
        }
        SessionOrder::RemoveLastBuild => json!({"remove-last-build": {}}),
        SessionOrder::RetireTrain { train } => json!({"retire-train": {"train": train}}),
        SessionOrder::ReplaceLocomotive { train, locomotive } => {
            json!({"replace-locomotive": {"locomotive": locomotive, "train": train}})
        }
        SessionOrder::SetPriority { train, priority } => {
            json!({"set-priority": {"priority": priority.word(), "train": train}})
        }
        SessionOrder::SetSandbox(chosen) => json!({"set-sandbox": sandbox_json(*chosen)}),
        SessionOrder::FoundCompany {
            own,
            outside,
            name,
            emblem,
        } => json!({"found-company": {
            "emblem": emblem,
            "name": name,
            "outside": outside,
            "own": own,
        }}),
        SessionOrder::HeadFor { train, stop } => {
            json!({"head-for": {"stop": stop, "train": train}})
        }
        SessionOrder::NameTrain { train, name } => {
            json!({"name-train": {"name": name, "train": train}})
        }
        SessionOrder::NameStation { station, name } => {
            json!({"name-station": {"name": name, "station": station}})
        }
        SessionOrder::TakeDownTrack { stretches } => {
            json!({"take-down-track": {"stretches": stretches_json(stretches)}})
        }
        SessionOrder::TakeDownStation { station } => {
            json!({"take-down-station": {"station": station}})
        }
        SessionOrder::BuildService {
            serves,
            path,
            at,
            flipped,
        } => json!({"build-service": {
            "at": at,
            "flipped": flipped,
            "path": path,
            "serves": serves.name(),
        }}),
        SessionOrder::TakeDownService { building } => {
            json!({"take-down-service": {"building": building}})
        }
        SessionOrder::TakeDownBuilding { building } => {
            json!({"take-down-building": {"building": building}})
        }
        SessionOrder::ChooseCargo {
            train,
            station,
            cargo,
        } => {
            let cargo = match cargo {
                CargoChoice::AsItComes => json!("any"),
                CargoChoice::Goods => json!("goods"),
                CargoChoice::Express => json!("express"),
                CargoChoice::Named(names) => json!(names),
                CargoChoice::Cars(cars) => {
                    let cars = cars.iter().map(|car| match car {
                        CarChoice::Any => "any",
                        CarChoice::Goods => "goods",
                        CarChoice::Express => "express",
                        CarChoice::One(name) => name,
                    });
                    json!({"cars": cars.collect::<Vec<_>>()})
                }
            };
            json!({"choose-cargo": {"cargo": cargo, "station": station, "train": train}})
        }
        SessionOrder::WaitForCars {
            train,
            station,
            cars,
        } => json!({"wait-for-cars": {"cars": cars, "station": station, "train": train}}),
        SessionOrder::TakeCars {
            train,
            station,
            cars,
        } => json!({"take-cars": {"cars": cars, "station": station, "train": train}}),
        SessionOrder::AddCars {
            train,
            station,
            extras,
        } => json!({"add-cars": {
            "caboose": extras.caboose,
            "dining": extras.dining,
            "station": station,
            "train": train,
        }}),
        SessionOrder::Deal(deal) => match deal {
            Deal::IssueBond => json!({"issue-bond": {}}),
            Deal::RepayBond(bond) => json!({"repay-bond": {"bond": bond}}),
            Deal::IssueShares => json!({"issue-shares": {}}),
            Deal::BuyBackShares => json!({"buy-back-shares": {}}),
            Deal::SetDividend(cents) => json!({"set-dividend": {"cents": cents}}),
            Deal::Bankruptcy => json!({"declare-bankruptcy": {}}),
            Deal::BuyShares(shares) => json!({"buy-shares": {"shares": shares}}),
            Deal::SellShares(shares) => json!({"sell-shares": {"shares": shares}}),
            Deal::BuySharesOf { company, shares } => {
                json!({"buy-shares-of": {"company": company, "shares": shares}})
            }
            Deal::SellSharesOf { company, shares } => {
                json!({"sell-shares-of": {"company": company, "shares": shares}})
            }
            Deal::OfferMerger { company, price } => {
                json!({"offer-merger": {"company": company, "price": price}})
            }
            Deal::BuyRailway { company } => json!({"buy-railway": {"company": company}}),
            Deal::TakeOver { company } => json!({"take-over": {"company": company}}),
        },
        SessionOrder::BuyAccess { territory } => {
            json!({"buy-access": {"territory": territory}})
        }
        SessionOrder::BuyIndustry { works } => json!({"buy-industry": {"works": works}}),
        SessionOrder::SellIndustry { works } => json!({"sell-industry": {"works": works}}),
        SessionOrder::UpgradeIndustry { works } => json!({"upgrade-industry": {"works": works}}),
        SessionOrder::AnswerChoice { event, answer } => {
            json!({"answer-choice": {"event": event, "answer": answer}})
        }
        SessionOrder::BuildIndustry { kind, at, heading } => json!({"build-industry": {
            "at": [at[0], at[1]],
            "heading": heading,
            "kind": kind,
        }}),
        SessionOrder::BuildStationOnTrack {
            path,
            at,
            flipped,
            size,
        } => sized(
            "build-station-on-track",
            json!({
                "at": [at[0], at[1]],
                "flipped": flipped,
                "path": path,
            }),
            *size,
        ),
        SessionOrder::BuildTracksideStation { at, heading, size } => sized(
            "build-trackside-station",
            json!({"at": [at[0], at[1]], "heading": heading}),
            *size,
        ),
        SessionOrder::EnlargeStation { station, size } => json!({"enlarge-station": {
            "size": size.name(),
            "station": station,
        }}),
        SessionOrder::BuildStation { at, heading } => {
            json!({"build-station": {"at": [at[0], at[1]], "heading": heading}})
        }
    }
}

fn path_json(path: &BuildTrackPath) -> (Vec<Value>, Vec<Value>) {
    let points = path.points.iter().map(|[x, z]| json!([x, z])).collect();
    (path.joins.iter().map(join_json).collect(), points)
}

fn stretches_json(stretches: &[Stretch]) -> Vec<Value> {
    let stretches = stretches.iter();
    stretches
        .map(|one| json!([one.path, one.from, one.to]))
        .collect()
}

fn join_json(join: &Option<Join>) -> Value {
    match join {
        None => Value::Null,
        Some(Join::ChainEnd { piece, chain }) => {
            json!({"chain-end": {"chain": chain, "piece": piece}})
        }
        Some(Join::Station { station, point }) => {
            json!({"station": {"point": point, "station": station}})
        }
        Some(Join::CommittedEnd { path, end }) => {
            json!({"committed-end": {"end": end, "path": path}})
        }
        Some(Join::Branch { path }) => json!({"branch": {"path": path}}),
        Some(Join::Another { company }) => json!({"another": {"company": company}}),
    }
}

/// An order for a station, with its size where that is not small.
fn sized(name: &str, mut fields: Value, size: StationSize) -> Value {
    if size != StationSize::Small {
        fields["size"] = json!(size.name());
    }
    json!({ name: fields })
}

/// The fields of an order for a station without its size, and that: small where none is named.
fn size_of(fields: &Value) -> Result<(Value, StationSize), String> {
    let mut rest = fields.clone();
    let size = rest.as_object_mut().and_then(|all| all.remove("size"));
    let size = size.map_or(Ok(StationSize::Small), |size| named_size(&size))?;
    Ok((rest, size))
}

fn named_size(size: &Value) -> Result<StationSize, String> {
    size.as_str()
        .and_then(StationSize::named)
        .ok_or_else(|| format!("bad size {size}: small, medium or large"))
}

/// The one member of an object with exactly `names`, by name.
fn members<'v>(value: &'v Value, names: &[&str], what: &str) -> Result<Vec<&'v Value>, String> {
    let object = value
        .as_object()
        .ok_or_else(|| format!("{what} is not an object: {value}"))?;
    if object.len() != names.len() || names.iter().any(|name| !object.contains_key(*name)) {
        return Err(format!(
            "{what} must have exactly the members {names:?}: {value}"
        ));
    }
    Ok(names.iter().map(|name| &object[*name]).collect())
}

fn whole<T: TryFrom<u64>>(value: &Value, what: &str) -> Result<T, String> {
    value
        .as_u64()
        .and_then(|number| T::try_from(number).ok())
        .ok_or_else(|| format!("bad {what} {value}"))
}

/// The place of a building in an order.
fn point(at: &Value) -> Result<[f64; 2], String> {
    match at.as_array().map(Vec::as_slice) {
        Some([x, z]) => Ok([coordinate(x)?, coordinate(z)?]),
        _ => Err(format!("bad point {at} (an array of two coordinates)")),
    }
}

/// A coordinate: a JSON number written as a float (with a fraction or an
/// exponent), as the log writes every coordinate, so a point has one form.
fn coordinate(value: &Value) -> Result<f64, String> {
    value
        .as_number()
        .filter(|number| number.is_f64())
        .and_then(serde_json::Number::as_f64)
        .ok_or_else(|| format!("bad coordinate {value} (write it with a fraction, as 1.0)"))
}

fn join_from_json(value: &Value) -> Result<Option<Join>, String> {
    if value.is_null() {
        return Ok(None);
    }
    let object = value
        .as_object()
        .filter(|object| object.len() == 1)
        .ok_or_else(|| format!("bad join {value}"))?;
    let (kind, fields) = object.iter().next().expect("one member");
    Ok(Some(match kind.as_str() {
        "chain-end" => {
            let [chain, piece] = members(fields, &["chain", "piece"], "a chain-end join")?[..]
            else {
                unreachable!("two members")
            };
            Join::ChainEnd {
                piece: whole(piece, "piece")?,
                chain: whole(chain, "chain")?,
            }
        }
        "station" => {
            let [point, station] = members(fields, &["point", "station"], "a station join")?[..]
            else {
                unreachable!("two members")
            };
            Join::Station {
                station: whole(station, "station")?,
                point: whole(point, "station point")?,
            }
        }
        "committed-end" => {
            let [end, path] = members(fields, &["end", "path"], "a committed-end join")?[..] else {
                unreachable!("two members")
            };
            Join::CommittedEnd {
                path: whole(path, "path")?,
                end: whole(end, "path end")?,
            }
        }
        "branch" => {
            let [path] = members(fields, &["path"], "a branch join")?[..] else {
                unreachable!("one member")
            };
            Join::Branch {
                path: whole(path, "path")?,
            }
        }
        "another" => {
            let [company] = members(fields, &["company"], "a join with another's track")?[..]
            else {
                unreachable!("one member")
            };
            Join::Another {
                company: whole(company, "company")?,
            }
        }
        other => return Err(format!("unknown join kind {other:?}")),
    }))
}

fn strings(value: &Value, what: &str) -> Result<Vec<String>, String> {
    value
        .as_array()
        .ok_or_else(|| format!("{what} is not an array: {value}"))?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| format!("bad {what} entry {item}"))
        })
        .collect()
}

/// Reads `--order`: exactly the canonical text the log line will hold, so
/// the argument has one spelling, as the log does. `serde_json` reads a
/// repeated member as its last value and a bare `-0` or a whole number past
/// `u64` as a float, so the order read back is written again and compared
/// with the argument, which refuses those spellings too.
fn order_argument(text: &str) -> Result<SessionOrder, String> {
    let value: Value = serde_json::from_str(text).map_err(|error| format!("not JSON ({error})"))?;
    let order = order_from_json(&value)?;
    let canonical = serde_json::to_string(&order_json(&order)).expect("order JSON");
    if canonical != text {
        return Err(format!(
            "not in the canonical form the log holds (sorted keys, no spaces, no member \
             twice, coordinates as floats): write {canonical}"
        ));
    }
    Ok(order)
}

fn path_from_json(name: &str, joins: &Value, points: &Value) -> Result<BuildTrackPath, String> {
    let points = points
        .as_array()
        .ok_or_else(|| format!("{name} points is not an array: {points}"))?
        .iter()
        .map(|point| match point.as_array().map(Vec::as_slice) {
            Some([x, z]) => Ok([coordinate(x)?, coordinate(z)?]),
            _ => Err(format!("bad point {point} (an array of two coordinates)")),
        })
        .collect::<Result<Vec<_>, String>>()?;
    let joins = match joins.as_array().map(Vec::as_slice) {
        Some([start, end]) => [join_from_json(start)?, join_from_json(end)?],
        _ => return Err(format!("{name} joins must be two: {joins}")),
    };
    Ok(BuildTrackPath { points, joins })
}

fn stretches_from_json(name: &str, stretches: &Value) -> Result<Vec<Stretch>, String> {
    stretches
        .as_array()
        .ok_or_else(|| format!("{name} stretches is not an array: {stretches}"))?
        .iter()
        .map(|one| match one.as_array().map(Vec::as_slice) {
            Some([path, from, to]) => Ok(Stretch {
                path: whole(path, "path")?,
                from: whole(from, "piece")?,
                to: whole(to, "piece")?,
            }),
            _ => Err(format!("bad stretch {one} (a path and two of its pieces)")),
        })
        .collect()
}

/// Reads an order's log form, as [`order_json`] writes it: exactly the
/// members it writes, whole numbers in range, and float coordinates.
fn order_from_json(value: &Value) -> Result<SessionOrder, String> {
    let object = value
        .as_object()
        .filter(|object| object.len() == 1)
        .ok_or_else(|| format!("unknown order {value}"))?;
    let (name, fields) = object.iter().next().expect("one member");
    match name.as_str() {
        "set-horizon" => {
            let [months] = members(fields, &["months"], "set-horizon")?[..] else {
                unreachable!("one member")
            };
            let months = match months {
                Value::Null => None,
                other => Some(
                    other
                        .as_u64()
                        .and_then(|months| u32::try_from(months).ok())
                        .ok_or_else(|| format!("bad set-horizon months {other}"))?,
                ),
            };
            Ok(SessionOrder::SetHorizon { months })
        }
        "build-track-path" => {
            let [joins, points] = members(fields, &["joins", "points"], "build-track-path")?[..]
            else {
                unreachable!("two members")
            };
            let path = path_from_json(name, joins, points)?;
            Ok(SessionOrder::BuildTrackPath(path))
        }
        "lay-track" => {
            let names = [
                "bridge",
                "double",
                "joins",
                "overpasses",
                "points",
                "tunnels",
            ];
            let wired = fields.get("electric").is_some();
            let mut plain = fields.clone();
            if wired {
                let said = plain.as_object_mut().and_then(|all| all.remove("electric"));
                if said != Some(json!(true)) {
                    return Err("lay-track electric is true, or is not said".into());
                }
            }
            let valleys = plain.as_object_mut().and_then(|all| all.remove("valleys"));
            let valleys = match valleys {
                None => Tunnels::Never,
                Some(said) => {
                    let mut often = Tunnels::ALL.into_iter().skip(1);
                    let often = often.find(|one| Some(one.name()) == said.as_str());
                    often.ok_or("lay-track valleys is rare, average or common, or is not said")?
                }
            };
            let [bridge, double, joins, overpasses, points, tunnels] =
                members(&plain, &names, name)?[..]
            else {
                unreachable!("six members")
            };
            let flag = |value: &Value, what: &str| {
                let bad = || format!("bad lay-track {what} {value} (true or false)");
                value.as_bool().ok_or_else(bad)
            };
            let mut bridges = BridgeChoice::ALL.into_iter();
            let chosen = bridges.find(|one| Some(one.name()) == bridge.as_str());
            let mut often = Tunnels::ALL.into_iter();
            let often = often.find(|one| Some(one.name()) == tunnels.as_str());
            let laying = Laying {
                double: flag(double, "double")?,
                bridge: chosen.ok_or_else(|| {
                    format!("bad lay-track bridge {bridge} (wood, stone or steel)")
                })?,
                tunnels: often.ok_or_else(|| {
                    format!("bad lay-track tunnels {tunnels} (never, rare, average or common)")
                })?,
                valleys,
                overpasses: flag(overpasses, "overpasses")?,
                electric: wired,
                rivers: false,
            };
            if laying == Laying::default() {
                return Err("lay-track asks for nothing: write it as build-track-path".into());
            }
            Ok(SessionOrder::LayTrack {
                path: path_from_json(name, joins, points)?,
                laying,
            })
        }
        "double-track" => {
            let [stretches] = members(fields, &["stretches"], name)?[..] else {
                unreachable!("one member")
            };
            let stretches = stretches_from_json(name, stretches)?;
            Ok(SessionOrder::DoubleTrack { stretches })
        }
        "electrify" => {
            let [stretches] = members(fields, &["stretches"], name)?[..] else {
                unreachable!("one member")
            };
            let stretches = stretches_from_json(name, stretches)?;
            Ok(SessionOrder::Electrify { stretches })
        }
        "assign-schedule" => {
            let [dwell, stops, train] = members(
                fields,
                &["dwell_ticks", "stops", "train"],
                "assign-schedule",
            )?[..] else {
                unreachable!("three members")
            };
            let stops = stops
                .as_array()
                .ok_or_else(|| format!("assign-schedule stops is not an array: {stops}"))?
                .iter()
                .map(|stop| whole(stop, "stop"))
                .collect::<Result<Vec<usize>, String>>()?;
            Ok(SessionOrder::AssignSchedule {
                train: whole(train, "train")?,
                stops,
                dwell_ticks: whole(dwell, "dwell_ticks")?,
            })
        }
        "buy-train" => {
            let [cars, locomotive] = members(fields, &["cars", "locomotive"], "buy-train")?[..]
            else {
                unreachable!("two members")
            };
            Ok(SessionOrder::BuyTrain {
                locomotive: locomotive
                    .as_str()
                    .ok_or_else(|| format!("bad locomotive {locomotive}"))?
                    .to_string(),
                cars: strings(cars, "car")?,
            })
        }
        "take-down-track" => {
            let [stretches] = members(fields, &["stretches"], name)?[..] else {
                unreachable!("one member")
            };
            let stretches = stretches_from_json(name, stretches)?;
            Ok(SessionOrder::TakeDownTrack { stretches })
        }
        "take-down-station" => {
            let [station] = members(fields, &["station"], name)?[..] else {
                unreachable!("one member")
            };
            Ok(SessionOrder::TakeDownStation {
                station: whole(station, "station")?,
            })
        }
        "take-down-service" => {
            let [building] = members(fields, &["building"], name)?[..] else {
                unreachable!("one member")
            };
            Ok(SessionOrder::TakeDownService {
                building: whole(building, "building")?,
            })
        }
        "take-down-building" => {
            let [building] = members(fields, &["building"], name)?[..] else {
                unreachable!("one member")
            };
            Ok(SessionOrder::TakeDownBuilding {
                building: whole(building, "building")?,
            })
        }
        "retire-train" => {
            let [train] = members(fields, &["train"], name)?[..] else {
                unreachable!("one member")
            };
            Ok(SessionOrder::RetireTrain {
                train: whole(train, "train")?,
            })
        }
        "replace-locomotive" => {
            let [locomotive, train] = members(fields, &["locomotive", "train"], name)?[..] else {
                unreachable!("two members")
            };
            Ok(SessionOrder::ReplaceLocomotive {
                train: whole(train, "train")?,
                locomotive: locomotive
                    .as_str()
                    .ok_or_else(|| format!("bad locomotive {locomotive}"))?
                    .to_string(),
            })
        }
        "set-priority" => {
            let [priority, train] = members(fields, &["priority", "train"], name)?[..] else {
                unreachable!("two members")
            };
            let word = priority.as_str();
            let found = Priority::ALL
                .into_iter()
                .find(|one| Some(one.word()) == word);
            Ok(SessionOrder::SetPriority {
                train: whole(train, "train")?,
                priority: found.ok_or_else(|| {
                    format!("bad priority {priority}: stopped, low, normal or high")
                })?,
            })
        }
        "set-sandbox" => {
            let names = ["any_locomotive", "breakdowns", "no_growth"];
            let mut found = [false; 3];
            for ((value, called), found) in members(fields, &names, name)?
                .iter()
                .zip(names)
                .zip(&mut found)
            {
                let given = value.as_bool();
                *found = given.ok_or_else(|| format!("bad {called} {value}: true or false"))?;
            }
            let [any_locomotive, breakdowns, no_growth] = found;
            Ok(SessionOrder::SetSandbox(Sandbox {
                any_locomotive,
                breakdowns,
                no_growth,
            }))
        }
        "found-company" => {
            let [emblem, called, outside, own] =
                members(fields, &["emblem", "name", "outside", "own"], name)?[..]
            else {
                unreachable!("four members")
            };
            let dollars = |sum: &Value, what: &str| {
                let whole = sum.as_i64();
                whole.ok_or_else(|| format!("bad {what} {sum}: whole dollars"))
            };
            Ok(SessionOrder::FoundCompany {
                own: dollars(own, "own")?,
                outside: dollars(outside, "outside")?,
                name: called.as_str().ok_or("a name is text")?.to_string(),
                emblem: whole(emblem, "emblem")?,
            })
        }
        "head-for" => {
            let [stop, train] = members(fields, &["stop", "train"], name)?[..] else {
                unreachable!("two members")
            };
            Ok(SessionOrder::HeadFor {
                train: whole(train, "train")?,
                stop: whole(stop, "stop")?,
            })
        }
        "name-train" | "name-station" => {
            let what = name.trim_start_matches("name-");
            let [called, number] = members(fields, &["name", what], name)?[..] else {
                unreachable!("two members")
            };
            let called = called.as_str().ok_or("a name is text")?.to_string();
            let number = whole(number, what)?;
            Ok(match what {
                "train" => SessionOrder::NameTrain {
                    train: number,
                    name: called,
                },
                _ => SessionOrder::NameStation {
                    station: number,
                    name: called,
                },
            })
        }
        "choose-cargo" => {
            let [cargo, station, train] =
                members(fields, &["cargo", "station", "train"], name)?[..]
            else {
                unreachable!("three members")
            };
            Ok(SessionOrder::ChooseCargo {
                train: whole(train, "train")?,
                station: match station {
                    Value::Null => None,
                    station => Some(whole(station, "station")?),
                },
                cargo: match cargo.as_str() {
                    Some("any") => CargoChoice::AsItComes,
                    Some("goods") => CargoChoice::Goods,
                    Some("express") => CargoChoice::Express,
                    Some(other) => {
                        return Err(format!(
                            "bad cargo {other:?}: any, goods, express or a list of names"
                        ))
                    }
                    None if cargo.is_object() => {
                        let [cars] = members(cargo, &["cars"], "cargo")?[..] else {
                            unreachable!("one member")
                        };
                        let car = |name: String| match name.as_str() {
                            "any" => CarChoice::Any,
                            "goods" => CarChoice::Goods,
                            "express" => CarChoice::Express,
                            _ => CarChoice::One(name),
                        };
                        CargoChoice::Cars(strings(cars, "cars")?.into_iter().map(car).collect())
                    }
                    None => CargoChoice::Named(strings(cargo, "cargo")?),
                },
            })
        }
        "wait-for-cars" | "take-cars" => {
            let [cars, station, train] = members(fields, &["cars", "station", "train"], name)?[..]
            else {
                unreachable!("three members")
            };
            let train = whole(train, "train")?;
            let station = match station {
                Value::Null => None,
                station => Some(whole(station, "station")?),
            };
            let cars = whole(cars, "cars")?;
            Ok(match name.as_str() {
                "take-cars" => SessionOrder::TakeCars {
                    train,
                    station,
                    cars,
                },
                _ => SessionOrder::WaitForCars {
                    train,
                    station,
                    cars,
                },
            })
        }
        "add-cars" => {
            let names = ["caboose", "dining", "station", "train"];
            let [caboose, dining, station, train] = members(fields, &names, name)?[..] else {
                unreachable!("four members")
            };
            let flag = |value: &Value| {
                let bad = || format!("bad add-cars {value} (true or false)");
                value.as_bool().ok_or_else(bad)
            };
            Ok(SessionOrder::AddCars {
                train: whole(train, "train")?,
                station: match station {
                    Value::Null => None,
                    station => Some(whole(station, "station")?),
                },
                extras: Extras {
                    caboose: flag(caboose)?,
                    dining: flag(dining)?,
                },
            })
        }
        "issue-bond" | "issue-shares" | "buy-back-shares" | "declare-bankruptcy" => {
            members(fields, &[], name)?;
            Ok(SessionOrder::Deal(match name.as_str() {
                "issue-bond" => Deal::IssueBond,
                "issue-shares" => Deal::IssueShares,
                "buy-back-shares" => Deal::BuyBackShares,
                _ => Deal::Bankruptcy,
            }))
        }
        "repay-bond" => {
            let [bond] = members(fields, &["bond"], name)?[..] else {
                unreachable!("one member")
            };
            Ok(SessionOrder::Deal(Deal::RepayBond(whole(bond, "bond")?)))
        }
        "set-dividend" => {
            let [cents] = members(fields, &["cents"], name)?[..] else {
                unreachable!("one member")
            };
            Ok(SessionOrder::Deal(Deal::SetDividend(whole(
                cents, "cents",
            )?)))
        }
        "buy-shares" | "sell-shares" => {
            let [shares] = members(fields, &["shares"], name)?[..] else {
                unreachable!("one member")
            };
            let shares = whole(shares, "shares")?;
            Ok(SessionOrder::Deal(match name.as_str() {
                "buy-shares" => Deal::BuyShares(shares),
                _ => Deal::SellShares(shares),
            }))
        }
        "buy-shares-of" | "sell-shares-of" => {
            let [company, shares] = members(fields, &["company", "shares"], name)?[..] else {
                unreachable!("two members")
            };
            let (company, shares) = (whole(company, "company")?, whole(shares, "shares")?);
            Ok(SessionOrder::Deal(match name.as_str() {
                "buy-shares-of" => Deal::BuySharesOf { company, shares },
                _ => Deal::SellSharesOf { company, shares },
            }))
        }
        "offer-merger" => {
            let [company, price] = members(fields, &["company", "price"], name)?[..] else {
                unreachable!("two members")
            };
            Ok(SessionOrder::Deal(Deal::OfferMerger {
                company: whole(company, "company")?,
                price: whole(price, "price")?,
            }))
        }
        "buy-railway" | "take-over" => {
            let [company] = members(fields, &["company"], name)?[..] else {
                unreachable!("one member")
            };
            let company = whole(company, "company")?;
            Ok(SessionOrder::Deal(match name.as_str() {
                "buy-railway" => Deal::BuyRailway { company },
                _ => Deal::TakeOver { company },
            }))
        }
        "buy-access" => {
            let [territory] = members(fields, &["territory"], name)?[..] else {
                unreachable!("one member")
            };
            Ok(SessionOrder::BuyAccess {
                territory: whole(territory, "territory")?,
            })
        }
        "buy-industry" | "sell-industry" | "upgrade-industry" => {
            let [works] = members(fields, &["works"], name)?[..] else {
                unreachable!("one member")
            };
            let works = whole(works, "works")?;
            Ok(match name.as_str() {
                "buy-industry" => SessionOrder::BuyIndustry { works },
                "upgrade-industry" => SessionOrder::UpgradeIndustry { works },
                _ => SessionOrder::SellIndustry { works },
            })
        }
        "answer-choice" => {
            let [answer, event] = members(fields, &["answer", "event"], name)?[..] else {
                unreachable!("two members")
            };
            Ok(SessionOrder::AnswerChoice {
                answer: whole(answer, "answer")?,
                event: whole(event, "event")?,
            })
        }
        "build-industry" => {
            let [at, heading, kind] = members(fields, &["at", "heading", "kind"], name)?[..] else {
                unreachable!("three members")
            };
            Ok(SessionOrder::BuildIndustry {
                kind: kind
                    .as_str()
                    .ok_or_else(|| format!("bad kind {kind}"))?
                    .to_string(),
                at: point(at)?,
                heading: coordinate(heading)?,
            })
        }
        "remove-last-build" => {
            members(fields, &[], "remove-last-build")?;
            Ok(SessionOrder::RemoveLastBuild)
        }
        "build-station-on-track" => {
            let (fields, size) = size_of(fields)?;
            let [at, flipped, path] = members(&fields, &["at", "flipped", "path"], name)?[..]
            else {
                unreachable!("three members")
            };
            let at = point(at)?;
            Ok(SessionOrder::BuildStationOnTrack {
                size,
                path: path
                    .as_u64()
                    .and_then(|path| usize::try_from(path).ok())
                    .ok_or_else(|| format!("bad path {path}"))?,
                at,
                flipped: flipped
                    .as_bool()
                    .ok_or_else(|| format!("bad flipped {flipped}"))?,
            })
        }
        "build-service" => {
            let [at, flipped, path, serves] =
                members(fields, &["at", "flipped", "path", "serves"], name)?[..]
            else {
                unreachable!("four members")
            };
            Ok(SessionOrder::BuildService {
                serves: serves
                    .as_str()
                    .and_then(engine::services::Serves::named)
                    .ok_or_else(|| format!("bad serves {serves}: tower or shed"))?,
                path: whole(path, "path")?,
                at: point(at)?,
                flipped: flipped
                    .as_bool()
                    .ok_or_else(|| format!("bad flipped {flipped}"))?,
            })
        }
        "enlarge-station" => {
            let [size, station] = members(fields, &["size", "station"], name)?[..] else {
                unreachable!("two members")
            };
            Ok(SessionOrder::EnlargeStation {
                station: whole(station, "station")?,
                size: named_size(size)?,
            })
        }
        "build-station" => {
            let [at, heading] = members(fields, &["at", "heading"], name)?[..] else {
                unreachable!("two members")
            };
            Ok(SessionOrder::BuildStation {
                at: point(at)?,
                heading: coordinate(heading)?,
            })
        }
        "build-trackside-station" => {
            let (fields, size) = size_of(fields)?;
            let [at, heading] = members(&fields, &["at", "heading"], name)?[..] else {
                unreachable!("two members")
            };
            Ok(SessionOrder::BuildTracksideStation {
                at: point(at)?,
                heading: coordinate(heading)?,
                size,
            })
        }
        other => Err(format!("unknown order {other:?}")),
    }
}

/// A parsed log: the header line's bytes, then each order line's bytes and
/// fields.
type ParsedLog<'l> = (&'l [u8], Vec<(&'l [u8], Line)>);

/// Splits the log into its header and its order lines and parses each. The
/// header must be exactly [`log_header`] of `session_id`. Every order line
/// must end with `\n` and be exactly the canonical JSON an order command writes,
/// with its fields and well-formed digests. Order lines are numbered from 1
/// after the header, as their `seq`.
fn parse_log<'l>(
    log: &'l [u8],
    session_id: &str,
    profile: Option<&KeptProfile>,
    computer_players: u8,
) -> Result<ParsedLog<'l>, Refusal> {
    if !log.ends_with(b"\n") {
        return Err(Refusal::LogMismatch(
            "the log is empty or does not end with a complete line".into(),
        ));
    }
    let mut raw_lines = log.split_inclusive(|&byte| byte == b'\n');
    let header = raw_lines.next().expect("a non-empty log has a line");
    if header != log_header(session_id, profile, computer_players).as_slice() {
        let named = serde_json::from_slice::<Value>(header)
            .ok()
            .filter(|value| {
                value.as_object().is_some_and(|object| {
                    object
                        .keys()
                        .all(|key| HEADER_FIELDS.contains(&key.as_str()))
                        && object.get("format").and_then(Value::as_str) == Some(LOG_FORMAT)
                })
            })
            .and_then(|value| value["session_id"].as_str().map(str::to_string));
        return Err(Refusal::LogMismatch(match named {
            Some(other) if other != session_id => format!(
                "the log belongs to session {other}, not to this checkpoint's session {session_id}"
            ),
            _ => format!(
                "the log does not open with this session's header line (format {LOG_FORMAT:?}, \
                 version {}, session {session_id}{})",
                log_version(profile, computer_players),
                profile.map_or(String::new(), |kept| format!(
                    ", profile {} with {}",
                    kept.profile, kept.content
                ))
            ),
        }));
    }
    let mut lines = Vec::new();
    for (index, raw) in raw_lines.enumerate() {
        let number = index + 1;
        let bad = |detail: String| Refusal::LogMismatch(format!("log line {number}: {detail}"));
        let text =
            std::str::from_utf8(&raw[..raw.len() - 1]).map_err(|_| bad("not UTF-8".into()))?;
        if text.contains('\r') {
            return Err(bad("has a carriage return".into()));
        }
        let value: Value =
            serde_json::from_str(text).map_err(|error| bad(format!("not JSON ({error})")))?;
        if serde_json::to_string(&value).ok().as_deref() != Some(text) {
            return Err(bad(
                "not in the canonical form rt3ctl writes (a member given twice, reordered or \
                 reformatted)"
                    .into(),
            ));
        }
        let object = value
            .as_object()
            .ok_or_else(|| bad("not a JSON object".into()))?;
        if let Some(extra) = object
            .keys()
            .find(|key| !LINE_FIELDS.contains(&key.as_str()))
        {
            return Err(bad(format!("unexpected field {extra:?}")));
        }
        let field = |name: &str| {
            object
                .get(name)
                .and_then(Value::as_u64)
                .ok_or_else(|| bad(format!("no whole-number {name}")))
        };
        let digest = |name: &str| {
            object
                .get(name)
                .and_then(Value::as_str)
                .filter(|text| is_digest(text))
                .map(str::to_string)
                .ok_or_else(|| bad(format!("no SHA-256 {name} in lower-case hex")))
        };
        let line = Line {
            seq: field("seq")?,
            at_tick: field("at_tick")?,
            checkpoint_sha256: digest("checkpoint_sha256")?,
            order: order_from_json(object.get("order").ok_or_else(|| bad("no order".into()))?)
                .map_err(bad)?,
            state_sha256: digest("state_sha256")?,
        };
        if line.seq != number as u64 {
            return Err(bad(format!("seq {} where {number} was expected", line.seq)));
        }
        lines.push((raw, line));
    }
    Ok((header, lines))
}

/// Replays lines one after another as [`replay_line`] does. The digests are taken
/// on the machine's other cores while the session goes on. A failure is the one
/// that comes first in the log, as if each line had waited for its digest.
fn replay_lines(
    session: &mut Session,
    lines: &[(&[u8], Line)],
    refusal: fn(String) -> Refusal,
    progress: &Progress,
) -> Result<(), Refusal> {
    let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
    let most = cores.clamp(1, 8);
    std::thread::scope(|scope| {
        let mut open = VecDeque::new();
        for (_, line) in lines {
            if let Err(refused) = replay_order(session, line, refusal, progress) {
                // An earlier line's digest may be wrong already.
                for (line, digest) in open {
                    check_digest(line, joined(digest), refusal)?;
                }
                return Err(refused);
            }
            if open.len() == most {
                let (line, digest) = open.pop_front().expect("it is full");
                check_digest(line, joined(digest), refusal)?;
            }
            if progress.keeps_to_one_core() {
                for (line, digest) in open.drain(..) {
                    check_digest(line, joined(digest), refusal)?;
                }
                check_digest(line, session.state_digest(), refusal)?;
                continue;
            }
            let state = session.unhashed_state();
            open.push_back((line, scope.spawn(move || state.digest())));
        }
        for (line, digest) in open {
            check_digest(line, joined(digest), refusal)?;
        }
        Ok(())
    })
}

fn joined(digest: std::thread::ScopedJoinHandle<'_, [u8; 32]>) -> [u8; 32] {
    digest.join().expect("hashing does not fail")
}

/// Steps `session` to `line`'s tick, applies its order and checks the digest.
/// `refusal` names a failure: a line the checkpoint covers is already known
/// to be the recorded one (its bytes hash to `log_sha256`), so its failure
/// convicts the checkpoint's inputs; a line after the checkpoint convicts the
/// log.
fn replay_line(
    session: &mut Session,
    line: &Line,
    refusal: fn(String) -> Refusal,
) -> Result<(), Refusal> {
    replay_order(session, line, refusal, &Progress::default())?;
    check_digest(line, session.state_digest(), refusal)
}

fn check_digest(
    line: &Line,
    digest: [u8; 32],
    refusal: fn(String) -> Refusal,
) -> Result<(), Refusal> {
    let digest = hex(&digest);
    if digest != line.state_sha256 {
        return Err(refusal(format!(
            "log line {}: replayed state {digest} does not match the recorded {}",
            line.seq, line.state_sha256
        )));
    }
    Ok(())
}

/// Steps `session` to `line`'s tick and applies its order.
fn replay_order(
    session: &mut Session,
    line: &Line,
    refusal: fn(String) -> Refusal,
    progress: &Progress,
) -> Result<(), Refusal> {
    let bad = |detail: String| refusal(format!("log line {}: {detail}", line.seq));
    if line.at_tick < session.tick() {
        return Err(bad(format!(
            "at_tick {} is before the session's tick {}",
            line.at_tick,
            session.tick()
        )));
    }
    progress.go_to(session, line.at_tick)?;
    if let Some(asked) = session.asked().filter(|_| session.tick() != line.at_tick) {
        return Err(bad(format!(
            "the choice of event {} stopped the session at tick {} before at_tick {}",
            asked.event.id,
            session.tick(),
            line.at_tick
        )));
    }
    if session.tick() != line.at_tick {
        return Err(bad(format!(
            "the horizon stopped the session at tick {} before at_tick {}",
            session.tick(),
            line.at_tick
        )));
    }
    session
        .apply(line.order.clone())
        .map_err(|refusal| bad(format!("the order was refused: {refusal:?}")))?;
    progress.show(session);
    Ok(())
}

/// A resumed session.
struct Resumed {
    /// The session at the checkpoint, verified against it.
    session: Session,
    /// The session after the log's lines past the checkpoint, if any.
    ahead: Option<Session>,
    /// How many log lines follow the checkpoint.
    ahead_lines: usize,
    /// The installation it was booted from, else `RT3_HOME`.
    source: Option<Source>,
}

/// Boots the session the checkpoint records, replays the log's lines it
/// covers, steps to its tick and checks its digest and summary fields; then
/// replays any lines the log holds after it.
///
/// A game by the first rules of freight could go otherwise by when its freight was looked at,
/// and a window looks after each tick. So where such a game does not come to its digests, it
/// is played once more as a window played it.
fn replay(
    command: &Job,
    checkpoint: &Checkpoint,
    log: &[u8],
    progress: &Progress,
) -> Result<Resumed, Refusal> {
    let first = replay_once(command, checkpoint, log, progress);
    let of_old = match &checkpoint.boot.source {
        BootSource::Map { freight, .. } => *freight == Some(1),
        BootSource::Save { imported, .. } => imported.is_some_and(|rules| rules.freight == 1),
    };
    match first {
        Err(refusal @ Refusal::CheckpointCorrupt(_)) if of_old => {
            progress.looks.store(true, Ordering::Relaxed);
            let again = replay_once(command, checkpoint, log, progress);
            progress.looks.store(false, Ordering::Relaxed);
            again.map_err(|_| refusal)
        }
        first => first,
    }
}

/// An order line of a log: its bytes, and what they say.
type RawLine<'a> = (&'a [u8], Line);

/// The log's order lines, and how many of them the checkpoint covers: those are the very
/// lines it was written with.
fn lines_of<'a>(
    checkpoint: &Checkpoint,
    log: &'a [u8],
) -> Result<(Vec<RawLine<'a>>, usize), Refusal> {
    let (header, lines) = parse_log(
        log,
        &checkpoint.boot.session_id,
        checkpoint.boot.profile.as_ref(),
        checkpoint.boot.computer_players(),
    )?;
    let covered = usize::try_from(checkpoint.orders)
        .ok()
        .filter(|covered| *covered <= lines.len())
        .ok_or_else(|| {
            Refusal::LogMismatch(format!(
                "the log has {} lines but the checkpoint covers {} orders",
                lines.len(),
                checkpoint.orders
            ))
        })?;
    let prefix: Vec<u8> = std::iter::once(header)
        .chain(lines[..covered].iter().map(|(raw, _)| *raw))
        .flat_map(|raw| raw.iter().copied())
        .collect();
    if digest_hex(&prefix) != checkpoint.log_sha256 {
        return Err(Refusal::LogMismatch(format!(
            "the log's header and first {covered} order line(s) do not match the checkpoint's \
             log_sha256"
        )));
    }
    Ok((lines, covered))
}

fn replay_once(
    command: &Job,
    checkpoint: &Checkpoint,
    log: &[u8],
    progress: &Progress,
) -> Result<Resumed, Refusal> {
    let (lines, covered) = lines_of(checkpoint, log)?;

    // The files are sound, so the installation is looked at: once, and what is
    // booted is read from the folder that was.
    let source = command.source_of(&checkpoint.boot)?;
    progress.begin(checkpoint.tick);
    engine::freight::keep_to_one_core(progress.keeps_to_one_core());
    let mut session = boot(&checkpoint.boot, source.clone())?;
    progress.show(&session);
    let broken = |detail| {
        corrupt(format!(
            "its boot inputs do not reproduce the log it covers: {detail}"
        ))
    };
    replay_lines(&mut session, &lines[..covered], broken, progress)?;
    if checkpoint.tick < session.tick() {
        return Err(corrupt(format!(
            "tick {} is before its last order's tick {}",
            checkpoint.tick,
            session.tick()
        )));
    }
    progress.go_to(&mut session, checkpoint.tick)?;
    if session.tick() != checkpoint.tick {
        return Err(corrupt(format!(
            "tick {} is past the horizon, which stops the session at tick {}",
            checkpoint.tick,
            session.tick()
        )));
    }
    let digest = hex(&session.state_digest());
    if digest != checkpoint.state_sha256 {
        return Err(corrupt(format!(
            "the session its inputs and log produce at tick {} has state_sha256 {digest}, \
             not the recorded {}",
            checkpoint.tick, checkpoint.state_sha256
        )));
    }
    if (
        checkpoint.month,
        checkpoint.horizon_months,
        checkpoint.finished,
    ) != (
        session.month(),
        session.horizon_months(),
        session.finished(),
    ) {
        return Err(corrupt(format!(
            "its month, horizon or finished flag ({}, {:?}, {}) disagrees with the session's \
             ({}, {:?}, {})",
            checkpoint.month,
            checkpoint.horizon_months,
            checkpoint.finished,
            session.month(),
            session.horizon_months(),
            session.finished()
        )));
    }

    // A line after the checkpoint is only an interrupted commit: one line,
    // appended against this very checkpoint file at its tick. Anything else
    // (another session's log, a second line) is not rolled forward.
    let ahead_lines = lines.len() - covered;
    let ahead = match &lines[covered..] {
        [] => None,
        [(_, line)] => {
            if line.checkpoint_sha256 != checkpoint.file_sha256 || line.at_tick != checkpoint.tick {
                return Err(Refusal::LogMismatch(format!(
                    "log line {} follows the checkpoint but was not appended against it \
                     (it names checkpoint {} at tick {}; this checkpoint is {} at tick {})",
                    line.seq,
                    line.checkpoint_sha256,
                    line.at_tick,
                    checkpoint.file_sha256,
                    checkpoint.tick
                )));
            }
            let mut ahead = session.clone();
            replay_line(&mut ahead, line, Refusal::LogMismatch)?;
            Some(ahead)
        }
        [..] => {
            return Err(Refusal::LogMismatch(format!(
                "the log holds {ahead_lines} lines after the checkpoint; an interrupted command \
                 leaves at most one"
            )))
        }
    };
    Ok(Resumed {
        session,
        ahead,
        ahead_lines,
        source,
    })
}

/// Boots the recorded session: the installation must be there, and the
/// save or map must be the one recorded.
fn boot(recorded: &Recorded, source: Option<Source>) -> Result<Session, Refusal> {
    let source = source
        .or_else(|| crate::install_root(None).map(Source::plain))
        .ok_or_else(|| {
            Refusal::InstallMissing("no installation root: pass --path or set RT3_HOME".into())
        })?;
    let root = source.root();
    if !root.is_dir() {
        return Err(Refusal::InstallMissing(format!(
            "{} is not a directory",
            root.display()
        )));
    }
    let bytes = recorded_bytes(recorded, root)?;
    match &recorded.source {
        BootSource::Save { path, imported, .. } => {
            let label = file_label(path);
            if let Some(rules) = imported {
                let save = state_of(source.rules(), &bytes)
                    .map_err(|why| Refusal::BootFailed(format!("{label}: {why}")))?;
                return import_session(
                    &source,
                    path,
                    &save,
                    &bytes,
                    *rules,
                    (
                        recorded.inputs.months,
                        recorded.inputs.seed,
                        recorded.inputs.angles,
                    ),
                )
                .map_err(|failure| Refusal::BootFailed(failure.message().to_string()));
            }
            let save = save::from_bytes_or_why(&bytes).map_err(|why| {
                Refusal::BootFailed(format!("{label}: {}", crate::save_cmd::refusal(why)))
            })?;
            start_session(
                &source,
                &label,
                &save,
                &bytes,
                &recorded.inputs,
                recorded.saved_position_basis,
            )
            .map(|started| started.session)
            .map_err(|failure| match failure {
                StartFailure::MapNotInstalled(message) => Refusal::InstallMissing(message),
                StartFailure::Other(message) => Refusal::BootFailed(message),
            })
        }
        BootSource::Map {
            name,
            sha256: _,
            costs,
            rules,
            bridges,
            freight,
            trains,
            territories,
            industry,
            market,
            events,
            express,
            money,
            pull,
            services,
            standing,
            track_limit,
            build_bars,
            obstacles,
            shared_track,
            city_bonus,
            weather,
            map_upgrades,
            first_loads,
            rivals,
            computer_players,
            towns,
            opening,
            opening_number,
            community,
            level,
            start_year,
            sandbox,
        } => start_map_session(
            &source,
            name,
            &bytes,
            recorded.inputs.months,
            recorded.inputs.seed,
            MapGame {
                angles: recorded.inputs.angles,
                costs: *costs,
                rules: *rules,
                bridges: *bridges,
                freight: *freight,
                trains: *trains,
                territories: *territories,
                industry: *industry,
                market: *market,
                events: *events,
                express: *express,
                money: *money,
                pull: *pull,
                services: *services,
                standing: *standing,
                track_limit: *track_limit,
                build_bars: *build_bars,
                obstacles: *obstacles,
                shared_track: *shared_track,
                city_bonus: *city_bonus,
                weather: *weather,
                map_upgrades: *map_upgrades,
                first_loads: *first_loads,
                rivals: *rivals,
                computer_players: *computer_players,
                towns: *towns,
                opening: opening.and_then(|version| {
                    let seed = recorded.inputs.seed;
                    engine::freight::OpeningDraws::of(version, *opening_number, seed)
                }),
                community: *community,
                level: *level,
                start_year: *start_year,
                sandbox: *sandbox,
            },
        )
        .map_err(|failure| match failure {
            StartFailure::MapNotInstalled(message) => Refusal::InstallMissing(message),
            StartFailure::Other(message) => Refusal::BootFailed(message),
        }),
    }
}

/// The save or the map a game was booted from, which is still the one it was.
fn recorded_bytes(recorded: &Recorded, root: &Path) -> Result<Vec<u8>, Refusal> {
    match &recorded.source {
        BootSource::Save { path, sha256, .. } => {
            let bytes = fs::read(path).map_err(|error| {
                Refusal::MapMismatch(format!(
                    "cannot read the recorded save {} ({error})",
                    path.display()
                ))
            })?;
            let digest = digest_hex(&bytes);
            if &digest != sha256 {
                return Err(Refusal::MapMismatch(format!(
                    "{} has SHA-256 {digest}; the session was booted from {sha256}",
                    file_label(path)
                )));
            }
            Ok(bytes)
        }
        BootSource::Map { name, sha256, .. } => {
            let bytes = read_map(root, name)?;
            let digest = digest_hex(&bytes);
            if &digest != sha256 {
                return Err(Refusal::MapMismatch(format!(
                    "the installation's map {name} has SHA-256 {digest}; the session was booted \
                     from {sha256}"
                )));
            }
            Ok(bytes)
        }
    }
}

/// The bytes of the installation's `maps/<name>.gmp`.
pub(crate) fn read_map(root: &Path, name: &str) -> Result<Vec<u8>, Refusal> {
    let file = root.join("maps").join(format!("{name}.gmp"));
    fs::read(&file).map_err(|error| {
        Refusal::InstallMissing(format!(
            "the installation has no readable map {name} ({error})"
        ))
    })
}

/// The command's one-line report.
fn summary(recorded: &Recorded, session: &Session) -> Value {
    let mut value = json!({
        "tick": session.tick(),
        "month": session.month(),
        "horizon_months": session.horizon_months(),
        "finished": session.finished(),
        "orders": session.orders().len(),
        "state_sha256": hex(&session.state_digest()),
    });
    if let BootSource::Save {
        imported: Some(rules),
        ..
    } = &recorded.source
    {
        let left_out = [
            (rules.rules.is_none(), "scenario event history"),
            (
                rules.rules.is_none(),
                "temporary effects and victory progress",
            ),
            (true, "a choice that was open"),
            (true, "original random number state"),
            (
                rules.counts.is_none() || rules.state < BOOKS_SINCE,
                "industry profit history",
            ),
            (rules.state < UPGRADES_SINCE, "industry upgrade progress"),
            (true, "the rivals' industry look dates"),
            (
                rules.counts < Some(engine::session::TOWNS_COUNT_SINCE),
                "previous-year town loads",
            ),
            (
                rules.trains < engine::session::KEEPS_ITS_GOODS,
                "individual car models, onboard cargo and in-progress stops or service",
            ),
            (
                rules.trains >= engine::session::KEEPS_ITS_GOODS,
                "individual car models and in-progress service",
            ),
            (
                rules.freight < engine::carriage::TRAVELLERS_VERSION,
                "express destinations and journeys in progress",
            ),
            (
                rules.freight >= engine::carriage::TRAVELLERS_VERSION,
                "the ways stations know, and journeys in progress",
            ),
            (rules.counts.is_none(), "territory access"),
            (rules.rules.is_none(), "track limits"),
            (
                rules.money < engine::money::SHORT_VERSION,
                "personal stock history and short positions outside the player's company",
            ),
            (
                rules.money >= engine::money::SHORT_VERSION,
                "personal stock history",
            ),
            (
                true,
                "the historical date of a company already inactive at import",
            ),
        ];
        let left_out = left_out.iter().filter(|(out, _)| *out);
        let left_out: Vec<_> = left_out.map(|(_, what)| *what).collect();
        value["save_import"] = json!({
            "calendar_minute": session.calendar_minute(),
            "buildings": session.freight().map(|freight| freight.standing().count()),
            "player_cash": session.purse().map(|purse| purse.cash),
            "not_imported": left_out,
            "railway": "standing geometry and routes, subject to the railway reconstruction report",
        });
        value["date"] = json!(session.date().map(|date| date.to_string()));
    }
    // A scenario with an objective or rules also reports its date and how it
    // stands, and which of its medals this version cannot judge.
    if session.objective().is_some() || session.scenario_rules().is_some() {
        if let Some(date) = session.date() {
            value["date"] = json!(date.to_string());
        }
        value["outcome"] = json!(session.outcome().describe());
        if let Some(scenario) = session.scenario_rules() {
            let unknown: Vec<&str> = scenario
                .rules
                .verdicts()
                .into_iter()
                .filter(|verdict| !session.can_judge(*verdict))
                .map(|verdict| match verdict {
                    engine::rules::Verdict::Won(medal) => engine::rules::medal_name(medal),
                    engine::rules::Verdict::Lost => "loss",
                })
                .collect();
            value["not_judged"] = json!(unknown);
        }
    }
    // What the map asks: the clock stands still until an order answers it. The
    // texts are the map's own.
    if let Some(asked) = session.asked() {
        let text = |bytes: &[u8]| bytes.iter().map(|b| char::from(*b)).collect::<String>();
        let answers = asked.event.answers.iter().take(asked.answers);
        value["asked"] = json!({
            "event": asked.event.id,
            "text": text(&asked.event.text),
            "answers": answers.map(|answer| text(answer)).collect::<Vec<_>>(),
        });
    }
    // What the company's shares are worth, and the player.
    if let (Some(price), Some(purse), Some(rating)) = (
        session.share_price(),
        session.purse(),
        session.credit_rating(),
    ) {
        value["money"] = json!({
            "share_price": price,
            "credit_rating": rating,
            "debt": session.assets().bonds,
            "shares": purse.shares,
            "cash": purse.cash,
            "net_worth": session.net_worth(),
        });
    }
    if let Some(chosen) = session.sandbox() {
        value[SANDBOX] = sandbox_json(chosen);
        value["date"] = json!(session.date().map(|date| date.to_string()));
    }
    if let Some(lost) = session.company_lost_on() {
        value["company_lost"] = json!(lost.to_string());
    }
    if let Some(without) = session.without_a_company() {
        value["without_a_company"] = without_a_company(session, &without);
    }
    // What the map lets the company lay yet, a double piece twice.
    if let Some(left) = session.track_left() {
        value["track_left"] = json!(left);
    }
    // The other companies, in a game where they do business.
    if session.has_rivals() {
        let rival = |one: engine::session::RivalView| {
            let mut shown = json!({
                "id": one.id,
                "company": one.name,
                "chairman": one.chairman,
                "yours": session.shares_of(one.id),
                "bought": one.bought,
                "wound_up": one.ended.map(|date| date.to_string()),
                "trains": one.trains.len(),
                "stations": one.stations.len(),
                "miles": one.miles,
                "cash": one.books.cash() as i64,
                "debt": one.books.debt() as i64,
                "book_value": one.books.book_value(0).map(|value| value as i64),
                "revenue": one.books.revenue(0).map(|value| value as i64),
                "share_price": one.share_price,
                "loads": one.loads as i64,
            });
            if one.inactive_at_import {
                shown["wound_up"] = Value::Null;
                shown["inactive_at_import"] = json!(true);
            }
            if let Some(date) = one.industry_look {
                shown["industry_last_look"] = json!(date.to_string());
                shown["industry_value"] = json!(one
                    .books
                    .line(rt3_kit::companies::Line::IndustryBuildings, 0));
            }
            shown
        };
        value["rivals"] = json!(session.rivals().into_iter().map(rival).collect::<Vec<_>>());
    }
    // What stood on the map as the game began: the player's own, and the others'; and what
    // of the player's was left out or taken otherwise.
    if let Some(railways) = session.railways() {
        let railway = |one: &engine::standing::Railway| {
            let count = one.count();
            json!({
                "company": one.name,
                "pieces": count.pieces,
                "double": count.double,
                "electric": count.electric,
                "bridge": count.bridge,
                "tunnel": count.tunnel,
                "overpass": count.overpass,
                "stations": one.stations().count(),
                "towers_and_sheds": one.buildings.len() - one.stations().count(),
                "trains": one.trains.len(),
            })
        };
        let left = session.not_taken_over().into_iter();
        let left: serde_json::Map<String, Value> = left
            .map(|(what, count)| (what.name().to_string(), json!(count)))
            .collect();
        value["railway"] = json!({
            "taken_over": railways.own.as_ref().map(railway),
            "of_others": railways.others.iter().map(railway).collect::<Vec<_>>(),
            "not_as_on_the_map": left,
        });
    }
    // What its events did that this version has nothing for, and how often.
    if let Some(left_out) = session.left_out().filter(|left_out| !left_out.is_empty()) {
        value["not_applied"] = json!(left_out);
    }
    if let Some(kept) = &recorded.profile {
        value["profile"] = report_json(kept.profile, &kept.content, session.community());
    }
    value
}

/// The recovery command for the pair, with the installation root when it
/// was given explicitly, so the advice works as printed.
fn recover_command(command: &Job) -> String {
    let mut text = pair_command("sim session recover", &command.checkpoint, &command.log);
    if let Some(root) = &command.path {
        text.push_str(" --path ");
        text.push_str(&shell_quote(root));
    }
    if let Some(profile) = command.choice.profile {
        text.push_str(&format!(" --profile {profile}"));
    }
    text
}

/// Loads the pair and resumes it; refuses when the log holds committed lines
/// past the checkpoint, which only `recover` rolls forward.
fn resume_current(
    command: &Job,
    progress: &Progress,
) -> Result<(Resumed, Vec<u8>, Checkpoint), Refusal> {
    let checkpoint = load_checkpoint(&command.checkpoint)?;
    command.check_profile(checkpoint.boot.profile.as_ref())?;
    check_log_binding(command, &checkpoint)?;
    let log = read_log(&command.log)?;
    let resumed = replay(command, &checkpoint, &log, progress)?;
    if resumed.ahead_lines > 0 {
        return Err(Refusal::LogMismatch(format!(
            "the log holds {} committed order(s) after the checkpoint (log seq {} to {}), from \
             an earlier command whose checkpoint was not updated; this command changed \
             nothing. Run `{}`",
            resumed.ahead_lines,
            checkpoint.orders + 1,
            checkpoint.orders + resumed.ahead_lines as u64,
            recover_command(command)
        )));
    }
    Ok((resumed, log, checkpoint))
}

/// Takes the pair's locks, after refusing a checkpoint or log path that is
/// one of the lock files' own paths: opening that lock would create or touch
/// the data file before anything is read.
fn lock_session(command: &Job) -> Result<Vec<Lock>, Refusal> {
    let locks = [lock_path(&command.checkpoint), lock_path(&command.log)];
    for data in [&command.checkpoint, &command.log] {
        if locks.iter().any(|lock| same_file_path(data, lock)) {
            return Err(format!(
                "{} is the path of the lock file rt3ctl keeps beside the pair; choose another \
                 name for the checkpoint or the log",
                data.display()
            )
            .into());
        }
    }
    Ok(lock_pair_no_follow(&command.checkpoint, &command.log)?)
}

/// A new session identity: SHA-256 over the system's random source where
/// there is one, the clock, the process and the checkpoint's path.
fn new_session_id(checkpoint: &Path) -> String {
    let mut seed = Vec::new();
    #[cfg(unix)]
    {
        use std::io::Read;
        let mut random = [0u8; 32];
        if fs::File::open("/dev/urandom")
            .and_then(|mut source| source.read_exact(&mut random))
            .is_ok()
        {
            seed.extend_from_slice(&random);
        }
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    seed.extend_from_slice(&now.to_le_bytes());
    seed.extend_from_slice(&std::process::id().to_le_bytes());
    seed.extend_from_slice(checkpoint.as_os_str().as_encoded_bytes());
    digest_hex(&seed)
}

fn init(
    command: &Job,
    save_path: &Path,
    inputs: &BootInputs,
    import_state: bool,
) -> Result<(), Refusal> {
    if import_state
        && (!inputs.stations.is_empty()
            || inputs.saved_consist
            || inputs.saved_route
            || inputs.saved_position)
    {
        return Err("init: --import-state cannot be combined with trip options"
            .to_owned()
            .into());
    }
    if same_file_path(&command.checkpoint, &command.log) {
        return Err("init: the checkpoint and the log must be different files"
            .to_string()
            .into());
    }
    let _locks = lock_session(command)?;
    for path in [&command.checkpoint, &command.log] {
        if fs::symlink_metadata(path).is_ok() {
            return Err(format!(
                "init: {} exists; refusing to replace a session",
                path.display()
            )
            .into());
        }
    }
    // The save is recorded by its absolute path, so later commands find it
    // from any working directory.
    let save =
        fs::canonicalize(save_path).map_err(|error| format!("{}: {error}", save_path.display()))?;
    if save.to_str().is_none() {
        return Err(format!(
            "init: the save's path {} is not valid UTF-8, so the checkpoint could not record \
             it; use a save whose real path is UTF-8",
            save.display()
        )
        .into());
    }
    let label = file_label(&save);
    let bytes = fs::read(&save).map_err(|error| format!("cannot read {label}: {error}"))?;
    let begun = begin(command)?;
    let rules = begun.as_ref().map_or(Rules::V105, Source::rules);
    let failed = |why: &str| Refusal::BootFailed(format!("{label}: {why}"));
    let (read, imported) = if import_state {
        let read = state_of(rules, &bytes).map_err(|why| failed(&why))?;
        let rules = ImportedRules::newest(rules, &read, &bytes).map_err(failed)?;
        (Some(read), Some(rules))
    } else {
        (save::from_bytes(&bytes), None)
    };
    if let (Some(source), Some(save)) = (&begun, read) {
        let strange = source.refuse_strange(&save, &bytes, &label);
        strange.map_err(Refusal::ProfileMismatch)?;
    }
    let recorded = Recorded {
        profile: begun
            .as_ref()
            .and_then(Source::identity)
            .map(KeptProfile::of),
        session_id: new_session_id(&command.checkpoint),
        log: log_relative_to_checkpoint(command)?,
        source: BootSource::Save {
            beside: imported.is_some() && lies_beside(&save, &command.checkpoint),
            path: save,
            sha256: digest_hex(&bytes),
            imported,
        },
        inputs: inputs.clone(),
        saved_position_basis: SavedPositionBasis::LeadCar,
    };
    if let Some(source) = &begun {
        source.announce(recorded.community());
    }
    let source = begun.or_else(|| command.path.clone().map(Source::plain));
    publish_init(command, recorded, source, true)
}

/// What a new game under a named profile begins with: the installation, checked
/// and read once; [`Source::announce`] is the caller's. None for a run that names no profile, whose games carry none.
fn begin(command: &Job) -> Result<Option<Source>, Refusal> {
    if command.choice.profile.is_none() {
        return Ok(None);
    }
    checked(command.installation()?).map(Some)
}

/// `init --map`: a session from a map of the installation, with no save.
fn init_map(
    command: &Job,
    map: &str,
    months: u32,
    seed: u64,
    costs: bool,
    setup: Choices,
    report: bool,
) -> Result<(), Refusal> {
    if same_file_path(&command.checkpoint, &command.log) {
        return Err("init: the checkpoint and the log must be different files"
            .to_string()
            .into());
    }
    let _locks = lock_session(command)?;
    for path in [&command.checkpoint, &command.log] {
        if fs::symlink_metadata(path).is_ok() {
            return Err(format!(
                "init: {} exists; refusing to replace a session",
                path.display()
            )
            .into());
        }
    }
    let begun = begin(command)?;
    let kept = begun
        .as_ref()
        .and_then(Source::identity)
        .map(KeptProfile::of);
    let source = match begun {
        Some(source) => source,
        None => Source::plain(crate::install_root(command.path.clone()).ok_or_else(|| {
            Refusal::InstallMissing("no installation root: pass --path or set RT3_HOME".into())
        })?),
    };
    let id = new_session_id(&command.checkpoint);
    let log = log_relative_to_checkpoint(command)?;
    let mut recorded = new_map_game(source.root(), map, months, seed, costs, setup, (id, log))?;
    if let Some(kept) = kept {
        recorded.play_as(kept);
        source.announce(recorded.community());
    }
    publish_init(command, recorded, Some(source), report)
}

/// What a new game of a map records of its boot, with its id and its log's name.
fn new_map_game(
    root: &Path,
    map: &str,
    months: u32,
    seed: u64,
    costs: bool,
    Choices {
        computer_players,
        level,
        opening,
        start_year,
        sandbox,
    }: Choices,
    (session_id, log): (String, String),
) -> Result<Recorded, Refusal> {
    let bytes = read_map(root, map)?;
    let own_rules = has_own_rules(&bytes);
    // *Go West!* keeps its fares and its one train.
    let whole = own_rules && !is_first_scenario(&bytes);
    if level.is_some() && !(whole && costs) {
        return Err(format!(
            "init: {map} without costs or with fares of its own has no level of difficulty"
        )
        .into());
    }
    if computer_players > 0 && !costs {
        return Err("init: computer players require a game with costs"
            .to_string()
            .into());
    }
    if opening.is_some() && !whole {
        return Err(format!("init: {map} draws no towns from a number").into());
    }
    let limit = if whole {
        rt3_kit::rivals::computer_player_limit(&bytes).unwrap_or(0)
    } else {
        0
    };
    if computer_players > limit {
        return Err(format!(
            "init: {map} allows at most {limit} optional computer players, got {computer_players}"
        )
        .into());
    }
    if sandbox.is_some() && (costs || !whole) {
        return Err(format!("init: {map} with costs or fares of its own is no sandbox").into());
    }
    let years = years_of(&bytes, map)?;
    let start_year = chosen_year(map, start_year, years, sandbox.is_some())?;
    let rivals = if whole && costs {
        let version = engine::rivals::RIVALS_VERSION;
        let start = rt3_kit::rivals::read_start(&bytes, computer_players);
        if computer_players > 0 && start.is_none() {
            return Err(Refusal::BootFailed(format!(
                "{map}: the computer player seats do not read"
            )));
        }
        start
            .and_then(|start| engine::rivals::Rivals::of_version(start, version))
            .map(|_| version)
    } else {
        None
    };
    Ok(Recorded {
        session_id,
        log,
        profile: None,
        source: BootSource::Map {
            name: map.to_string(),
            sha256: digest_hex(&bytes),
            costs,
            rules: own_rules.then_some(if whole {
                rules_version(&bytes)
            } else {
                FIRST_SCENARIO_RULES
            }),
            // *Go West!* keeps its own economy, and lakes that track lies on.
            bridges: Some(if whole {
                engine::bridge::BRIDGES_VERSION
            } else {
                1
            }),
            freight: whole.then_some(engine::carriage::FREIGHT_VERSION),
            trains: whole.then_some(engine::session::TRAINS_VERSION),
            territories: whole,
            industry: whole,
            market: whole,
            events: whole.then_some(engine::effects::EVENTS_VERSION),
            express: whole,
            // Nothing costs anything in a sandbox.
            money: (whole && costs).then_some(engine::money::MONEY_VERSION),
            pull: whole,
            services: whole.then_some(engine::services::SERVICES_VERSION),
            standing: whole,
            // As the map's bans on deals, in a game with money alone.
            track_limit: whole && costs && limits_track(&bytes) == Some(true),
            build_bars: build_bars(&bytes)
                .filter(|bars| whole && costs && *bars != BuildBars::default())
                .map(engine::session::build_bars_version),
            obstacles: whole,
            shared_track: whole,
            // A sandbox has no money to offer.
            city_bonus: whole && costs,
            weather: whole,
            map_upgrades: whole && rt3_kit::buildings::any_upgraded(&bytes),
            first_loads: whole && rt3_kit::buildings::any_first_loads(&bytes),
            // A sandbox has no companies with money.
            rivals,
            computer_players,
            towns: whole.then(|| towns_version(&bytes)),
            opening: whole.then_some(engine::freight::OPENING_VERSION),
            opening_number: opening,
            community: None,
            // A sandbox has no costs, and *Go West!* fares of its own.
            level: (whole && costs).then(|| level.unwrap_or_default()),
            start_year,
            sandbox,
        },
        inputs: BootInputs {
            months,
            seed,
            stations: Vec::new(),
            saved_consist: false,
            saved_route: false,
            saved_position: false,
            angles: Angles::default(),
        },
        saved_position_basis: SavedPositionBasis::TrainAnchor,
    })
}

/// The years a game can begin in, and the one that is proposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartYears {
    pub least: u32,
    pub most: u32,
    pub proposed: u32,
}

impl StartYears {
    /// Of a sandbox, on every map.
    pub const SANDBOX: StartYears = StartYears {
        least: engine::session::SANDBOX_YEARS[0],
        most: engine::session::SANDBOX_YEARS[1],
        proposed: engine::session::SANDBOX_YEAR,
    };

    /// The year one step of the original's arrows from another, later or earlier. It stops at
    /// the ends.
    pub fn step(self, year: u32, later: bool) -> u32 {
        let step = engine::session::YEAR_STEP;
        match later {
            true => year.saturating_add(step).min(self.most),
            false => year.saturating_sub(step).max(self.least),
        }
    }
}

fn years_of(bytes: &[u8], map: &str) -> Result<StartYears, Refusal> {
    let read = rt3_kit::map::year_words_of(bytes);
    let unread = || Refusal::BootFailed(format!("{map}: its years do not read"));
    let [least, most, proposed] = read.ok_or_else(unread)?;
    Ok(StartYears {
        least,
        most,
        proposed,
    })
}

/// The years a scenario of the installation leaves open. A sandbox's are
/// [`StartYears::SANDBOX`].
pub fn map_start_years(root: &Path, map: &str) -> Result<StartYears, Refusal> {
    let name = map_name(map).map_err(Refusal::Failed)?;
    years_of(&read_map(root, &name)?, &name)
}

/// What a new game records of its year: nothing where it is the one its map proposes, so that
/// it is the same game whether that was named or not.
fn chosen_year(
    map: &str,
    named: Option<u32>,
    of_the_map: StartYears,
    sandbox: bool,
) -> Result<Option<u32>, Refusal> {
    let open = match sandbox {
        true => StartYears::SANDBOX,
        false => of_the_map,
    };
    let year = named.unwrap_or(open.proposed);
    if named.is_some() && !(open.least..=open.most).contains(&year) {
        let kind = if sandbox { "a sandbox on " } else { "" };
        return Err(format!(
            "init: {kind}{map} begins from {} to {}, not in {year}",
            open.least, open.most
        )
        .into());
    }
    Ok((year != of_the_map.proposed).then_some(year))
}

/// What is chosen of a sandbox, as reports, kept games and orders have it.
fn sandbox_json(chosen: Sandbox) -> Value {
    json!({
        "any_locomotive": chosen.any_locomotive,
        "breakdowns": chosen.breakdowns,
        "no_growth": chosen.no_growth,
    })
}

fn kept_sandbox(kept: &Value, what: &str) -> Result<Sandbox, Refusal> {
    let version = u64::from(engine::session::SANDBOX_VERSION);
    let what = &format!("{what}'s sandbox");
    let fields = kept
        .as_object()
        .ok_or_else(|| corrupt(format!("{what} is not an object")))?;
    let named = u64_field(fields, "version", what)?;
    if named != version {
        return Err(Refusal::CheckpointVersion(format!(
            "{what} is of version {named}; this rt3ctl reads version {version}"
        )));
    }
    let all = ["version", "any_locomotive", "breakdowns", "no_growth"];
    only_fields(fields, &all, what)?;
    Ok(Sandbox {
        any_locomotive: bool_field(fields, "any_locomotive", what)?,
        breakdowns: bool_field(fields, "breakdowns", what)?,
        no_growth: bool_field(fields, "no_growth", what)?,
    })
}

/// The number of optional computer players offered by a scenario's setup.
pub fn map_computer_player_limit(root: &Path, map: &str) -> Result<u8, Refusal> {
    let name = map_name(map).map_err(Refusal::Failed)?;
    let bytes = read_map(root, &name)?;
    Ok(if has_own_rules(&bytes) && !is_first_scenario(&bytes) {
        rt3_kit::rivals::computer_player_limit(&bytes).unwrap_or(0)
    } else {
        0
    })
}

/// The game [`Action::InitMap`] starts, without its files.
pub fn new_map_session(
    root: &Path,
    map: &str,
    months: u32,
    seed: u64,
    costs: bool,
) -> Result<Session, String> {
    map_session(root, map, months, seed, costs, Choices::default())
}

/// [`new_map_session`] with everything that can be chosen.
pub fn new_map_session_chosen(
    root: &Path,
    map: &str,
    months: u32,
    seed: u64,
    costs: bool,
    choices: Choices,
) -> Result<Session, String> {
    map_session(root, map, months, seed, costs, choices)
}

/// [`new_map_session`] with the towns drawn from a named number, as those of an original
/// game were.
pub fn new_map_session_opened(
    root: &Path,
    map: &str,
    months: u32,
    seed: u64,
    costs: bool,
    number: u32,
) -> Result<Session, String> {
    let setup = Choices {
        opening: Some(number),
        ..Choices::default()
    };
    map_session(root, map, months, seed, costs, setup)
}

fn map_session(
    root: &Path,
    map: &str,
    months: u32,
    seed: u64,
    costs: bool,
    setup: Choices,
) -> Result<Session, String> {
    let no_files = (String::new(), String::new());
    new_map_game(root, map, months, seed, costs, setup, no_files)
        .and_then(|recorded| boot(&recorded, Some(Source::plain(root.to_path_buf()))))
        .map_err(|refusal| refusal.to_string())
}

/// A session that goes on from a save of the original, as `init --import-state` begins one, and
/// is written nowhere. The save is only read. It is played by the rules of the profile that is
/// chosen, and of 1.05 where none is: the session, and the name of those rules.
pub fn saved_session(
    choice: &Choice,
    root: Option<&Path>,
    save: &Path,
    months: u32,
    seed: u64,
) -> Result<(Session, &'static str), String> {
    let path = fs::canonicalize(save).map_err(|error| format!("{}: {error}", save.display()))?;
    let label = file_label(&path);
    let bytes = fs::read(&path).map_err(|error| format!("cannot read {label}: {error}"))?;
    let source = match choice.profile {
        Some(_) => {
            let found = choice.installation(root).map_err(|none| none.message)?;
            checked(found).map_err(|refusal| refusal.to_string())?
        }
        None => {
            let root = crate::install_root(root.map(Path::to_path_buf));
            Source::plain(root.ok_or("no installation root: pass --path or set RT3_HOME")?)
        }
    };
    let rules = source.rules();
    let read = state_of(rules, &bytes).map_err(|why| format!("{label}: {why}"))?;
    source.refuse_strange(&read, &bytes, &label)?;
    let imported = ImportedRules::newest(rules, &read, &bytes)?;
    let named = if rules == Rules::V105 { "1.05" } else { "1.06" };
    let recorded = Recorded {
        profile: None,
        session_id: String::new(),
        log: String::new(),
        source: BootSource::Save {
            beside: false,
            path,
            sha256: digest_hex(&bytes),
            imported: Some(imported),
        },
        inputs: BootInputs {
            months,
            seed,
            stations: Vec::new(),
            saved_consist: false,
            saved_route: false,
            saved_position: false,
            angles: Angles::default(),
        },
        saved_position_basis: SavedPositionBasis::LeadCar,
    };
    let session = boot(&recorded, Some(source)).map_err(|refusal| refusal.to_string())?;
    Ok((session, named))
}

/// The same by the rules of money of a version, to hold two of them side by side.
pub fn new_map_session_of_money(
    root: &Path,
    map: &str,
    seed: u64,
    version: u32,
) -> Result<Session, String> {
    let no_files = (String::new(), String::new());
    let begun = new_map_game(root, map, 6_000, seed, true, Choices::default(), no_files);
    begun
        .and_then(|mut recorded| {
            if let BootSource::Map { money, .. } = &mut recorded.source {
                *money = Some(version);
            }
            boot(&recorded, Some(Source::plain(root.to_path_buf())))
        })
        .map_err(|refusal| refusal.to_string())
}

/// [`new_map_session`] without one of the rules that a new game has since shared track, by
/// its field in the record: a game to hold beside one that has it.
pub fn new_map_session_but_for(
    root: &Path,
    map: &str,
    (months, seed): (u32, u64),
    rule: &str,
) -> Result<Session, String> {
    let no_files = (String::new(), String::new());
    let begun = new_map_game(root, map, months, seed, true, Choices::default(), no_files);
    let mut recorded = begun.map_err(|refusal| refusal.to_string())?;
    if let BootSource::Map {
        shared_track,
        city_bonus,
        weather,
        towns,
        ..
    } = &mut recorded.source
    {
        if rule == "town_names" {
            // As a map without such a name has it, and as all had it before.
            *towns = Some(engine::freight::TOWNS_VERSION);
            return boot(&recorded, Some(Source::plain(root.to_path_buf())))
                .map_err(|refusal| refusal.to_string());
        }
        *match rule {
            "shared_track" => shared_track,
            "city_bonus" => city_bonus,
            "weather" => weather,
            other => return Err(format!("{other} is no such rule")),
        } = false;
    }
    boot(&recorded, Some(Source::plain(root.to_path_buf()))).map_err(|refusal| refusal.to_string())
}

/// The same by the rules of the other companies of a version, to hold two of them side by side.
pub fn new_map_session_of_rivals(
    root: &Path,
    map: &str,
    seed: u64,
    version: u32,
) -> Result<Session, String> {
    let no_files = (String::new(), String::new());
    let begun = new_map_game(root, map, 6_000, seed, true, Choices::default(), no_files);
    begun
        .and_then(|mut recorded| {
            if let BootSource::Map { rivals, .. } = &mut recorded.source {
                *rivals = rivals.map(|_| version);
            }
            boot(&recorded, Some(Source::plain(root.to_path_buf())))
        })
        .map_err(|refusal| refusal.to_string())
}

/// A session as started by `init --save --import-state`, without checkpoint files.
pub fn new_imported_save_session(
    root: &Path,
    path: &Path,
    months: u32,
    seed: u64,
) -> Result<Session, String> {
    let label = file_label(path);
    let bytes = fs::read(path).map_err(|why| format!("cannot read {label}: {why}"))?;
    let source = Source::plain(root.to_path_buf());
    imported_session(&source, path, &bytes, (months, seed))
}

/// The same from the bytes of a save, under a profile or none: what a game begun from them
/// would be, or why there can be none. Nothing is written.
pub fn try_import(
    choice: &Choice,
    root: &Path,
    path: &Path,
    bytes: &[u8],
    (months, seed): (u32, u64),
) -> Result<Session, String> {
    let source = match choice.profile {
        None => Source::plain(root.to_path_buf()),
        Some(_) => {
            let installation = choice
                .installation(Some(root))
                .map_err(|none| none.message)?;
            checked(installation).map_err(|refusal| refusal.to_string())?
        }
    };
    imported_session(&source, path, bytes, (months, seed))
}

fn imported_session(
    source: &Source,
    path: &Path,
    bytes: &[u8],
    (months, seed): (u32, u64),
) -> Result<Session, String> {
    let label = file_label(path);
    let named = |why: &str| format!("{label}: {why}");
    let save = state_of(source.rules(), bytes).map_err(|why| named(&why))?;
    source.refuse_strange(&save, bytes, &label)?;
    let rules = ImportedRules::newest(source.rules(), &save, bytes).map_err(named)?;
    let angles = Angles::default();
    import_session(source, path, &save, bytes, rules, (months, seed, angles))
        .map_err(|why| why.message().to_string())
}

/// Use the same profile-specific boot as a durable session and report its inputs.
pub(crate) fn experiment_session(
    source: &Source,
    map: &str,
    months: u32,
    seed: u64,
    computers: u8,
) -> Result<(Session, Value), String> {
    let mut recorded = new_map_game(
        source.root(),
        map,
        months,
        seed,
        true,
        Choices {
            computer_players: computers,
            ..Choices::default()
        },
        Default::default(),
    )
    .map_err(|e| e.to_string())?;
    if let Some(identity) = source.identity() {
        recorded.play_as(KeptProfile::of(identity));
    }
    let session = boot(&recorded, Some(source.clone())).map_err(|e| e.to_string())?;
    let checkpoint = checkpoint_value(&recorded, &session, &[], "");
    Ok((session, checkpoint["boot"].clone()))
}

/// Boots `recorded` and publishes its log and then its checkpoint.
fn publish_init(
    command: &Job,
    recorded: Recorded,
    source: Option<Source>,
    report: bool,
) -> Result<(), Refusal> {
    let session = boot(&recorded, source)?;
    // The log first: it opens with the session's header, and a checkpoint is
    // never published without the log it belongs to. A log left without a
    // checkpoint belongs to nothing and is removed by hand.
    let recover = recover_command(command);
    let log = log_header(
        &recorded.session_id,
        recorded.profile.as_ref(),
        recorded.computer_players(),
    );
    publish_new(&command.log, &log).map_err(|failure| match failure {
        WriteFailure::NotReplaced(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            format!(
                "{}: a log appeared there while the session was being created; it was not \
                 overwritten, and nothing was created",
                command.log.display()
            )
        }
        WriteFailure::NotReplaced(error) => {
            format!("{}: {error}; nothing was created", command.log.display())
        }
        WriteFailure::NotDurable(error) => format!(
            "{}: the log was created but its directory could not be synced ({error}), and the \
             checkpoint was not created. Remove {} and run init again",
            command.log.display(),
            shell_quote(&command.log)
        ),
    })?;
    publish_new(
        &command.checkpoint,
        &checkpoint_bytes(&recorded, &session, &log, &hex(&session.state_digest())),
    )
    .map_err(|failure| match failure {
        WriteFailure::NotReplaced(error) => format!(
            "{}: {error}; the checkpoint was not created, and the log was. That log belongs to \
             no checkpoint: remove {} and run init again",
            command.checkpoint.display(),
            shell_quote(&command.log)
        ),
        WriteFailure::NotDurable(error) => format!(
            "{}: the checkpoint was created but its directory could not be synced ({error}); \
             run `{recover}` to make it durable",
            command.checkpoint.display()
        ),
    })?;
    if report {
        println!("{}", summary(&recorded, &session));
    }
    Ok(())
}

fn step(command: &Job, ticks: u64) -> Result<(), Refusal> {
    let _locks = lock_session(command)?;
    let (resumed, log, checkpoint) = resume_current(command, &Progress::default())?;
    let mut session = resumed.session;
    let wanted = session.tick().saturating_add(ticks);
    session.step_ticks(ticks);
    write_checkpoint(command, &checkpoint.boot, &session, &log)?;
    if let Some(asked) = session.asked().filter(|_| session.tick() < wanted) {
        eprintln!(
            "the clock stands at tick {}: event {} asks for an answer from 1 to {}. Give it with \
             order --order '{{\"answer-choice\":{{\"answer\":1,\"event\":{}}}}}'",
            session.tick(),
            asked.event.id,
            asked.answers,
            asked.event.id
        );
    }
    println!("{}", summary(&checkpoint.boot, &session));
    Ok(())
}

/// Writes the checkpoint of `session` over the pair's (time is part of the
/// record through its tick), returning the new file's SHA-256, which a later
/// log line is appended against.
fn write_checkpoint(
    command: &Job,
    boot: &Recorded,
    session: &Session,
    log: &[u8],
) -> Result<String, Refusal> {
    let recover = recover_command(command);
    let bytes = checkpoint_bytes(boot, session, log, &hex(&session.state_digest()));
    replace_file(&command.checkpoint, &bytes).map_err(|failure| match failure {
        WriteFailure::NotReplaced(error) => format!(
            "{}: {error}; the checkpoint is unchanged and the session was not saved at tick {}",
            command.checkpoint.display(),
            session.tick()
        ),
        WriteFailure::NotDurable(error) => format!(
            "{}: the checkpoint was saved at tick {} but its directory could not be synced \
             ({error}); run `{recover}` to make it durable",
            command.checkpoint.display(),
            session.tick()
        ),
    })?;
    Ok(digest_hex(&bytes))
}

/// The CLI's name for the engine's refusal of an order.
fn order_refusal(refusal: OrderRefusal) -> Refusal {
    match refusal {
        OrderRefusal::HorizonNotRaised { current, requested } => {
            let text = |months: Option<u32>| {
                months.map_or("unbounded".to_string(), |m| format!("{m} months"))
            };
            Refusal::HorizonNotRaised(format!(
                "the horizon is {}; {} does not raise it",
                text(current),
                text(requested)
            ))
        }
        OrderRefusal::Track(refusal) => Refusal::TrackRefused(format!("{refusal:?}")),
        OrderRefusal::Dispatch(refusal) => Refusal::DispatchRefused(format!("{refusal:?}")),
        OrderRefusal::Buy(refusal) => Refusal::BuyRefused(format!("{refusal:?}")),
        OrderRefusal::Undo(refusal) => Refusal::UndoRefused(format!("{refusal:?}")),
        OrderRefusal::Retire(refusal) => Refusal::RetireRefused(format!("{refusal:?}")),
        OrderRefusal::Replace(refusal) => Refusal::ReplaceRefused(format!("{refusal:?}")),
        OrderRefusal::Sandbox(refusal) => Refusal::SandboxRefused(format!("{refusal:?}")),
        OrderRefusal::Founding(refusal) => Refusal::FoundingRefused(format!("{refusal:?}")),
        OrderRefusal::Head(refusal) => Refusal::HeadRefused(format!("{refusal:?}")),
        OrderRefusal::Name(refusal) => Refusal::NameRefused(format!("{refusal:?}")),
        OrderRefusal::Double(refusal) => {
            Refusal::TrackRefused(format!("{}: {refusal:?}", refusal.name()))
        }
        OrderRefusal::Wire(refusal) => {
            Refusal::TrackRefused(format!("{}: {refusal:?}", refusal.name()))
        }
        OrderRefusal::TakeDown(refusal) => Refusal::TakeDownRefused(format!("{refusal:?}")),
        OrderRefusal::Cargo(refusal) => Refusal::CargoRefused(format!("{refusal:?}")),
        OrderRefusal::Industry(refusal) => {
            Refusal::IndustryRefused(format!("{}: {refusal:?}", refusal.name()))
        }
        OrderRefusal::Money(refusal) => {
            Refusal::MoneyRefused(format!("{}: {refusal:?}", refusal.name()))
        }
        OrderRefusal::NoCompany => {
            Refusal::MoneyRefused("NoCompany: the player runs no company any more".to_string())
        }
        OrderRefusal::Choice(refusal) => {
            Refusal::ChoiceRefused(format!("{}: {refusal:?}", refusal.name()))
        }
        OrderRefusal::Access(refusal) => Refusal::AccessRefused(format!("{refusal:?}")),
        OrderRefusal::Station(refusal) => Refusal::StationRefused(format!("{refusal:?}")),
    }
}

/// `set-horizon` and `order`: resumes, applies `order` at the current tick
/// and commits it, the log line first and then the checkpoint (#112).
fn commit_order(command: &Job, order: SessionOrder) -> Result<(), Refusal> {
    let _locks = lock_session(command)?;
    let (resumed, log, checkpoint) = resume_current(command, &Progress::default())?;
    let mut session = resumed.session;
    session.apply(order.clone()).map_err(order_refusal)?;
    write_order(
        command,
        &checkpoint.boot,
        &checkpoint.file_sha256,
        log,
        &session,
        &order,
    )?;
    println!("{}", summary(&checkpoint.boot, &session));
    Ok(())
}

/// `route`: resumes, finds a path between two built stations with the
/// declared route search from the nearest pair of their free connection
/// points, and commits it as a `BuildTrackPath` order at the current tick.
/// Nothing is written when there is no route or the session refuses it.
fn route(command: &Job, from: usize, to: usize) -> Result<(), Refusal> {
    let _locks = lock_session(command)?;
    let (resumed, log, checkpoint) = resume_current(command, &Progress::default())?;
    let mut session = resumed.session;
    let order = route_order(&session, from, to).map_err(Refusal::Failed)?;
    session.apply(order.clone()).map_err(order_refusal)?;
    write_order(
        command,
        &checkpoint.boot,
        &checkpoint.file_sha256,
        log,
        &session,
        &order,
    )?;
    if let SessionOrder::BuildTrackPath(path) | SessionOrder::LayTrack { path, .. } = &order {
        eprintln!(
            "route: {} vertices, {:.0} world units",
            path.points.len(),
            path.points
                .windows(2)
                .map(|pair| engine::track::distance(pair[0], pair[1]))
                .sum::<f64>()
        );
    }
    println!("{}", summary(&checkpoint.boot, &session));
    Ok(())
}

/// Plan the `BuildTrackPath` between two built stations, numbered from one.
/// The caller commits the order through its own session persistence path.
pub fn route_order(session: &Session, from: usize, to: usize) -> Result<SessionOrder, String> {
    route_order_for(session, from, to, Laying::default())
}

/// The same for track laid in a way of its own: the way is looked for at its prices, over
/// land and water.
pub fn route_order_for(
    session: &Session,
    from: usize,
    to: usize,
    laying: Laying,
) -> Result<SessionOrder, String> {
    route_order_by(session, from, to, laying, Look::Exact)
}

/// The same, looked for as `look` says.
pub fn route_order_by(
    session: &Session,
    from: usize,
    to: usize,
    laying: Laying,
    look: Look,
) -> Result<SessionOrder, String> {
    if from == to {
        return Err("route: --from and --to are the same station".to_string());
    }
    let stations = session.built_stations();
    let station = |number: usize| {
        number
            .checked_sub(1)
            .and_then(|index| stations.get(index))
            .ok_or_else(|| {
                format!(
                    "route: there is no station {number}: {} built",
                    stations.len()
                )
            })
    };
    let (a, b) = (station(from)?.id, station(to)?.id);
    let path = session.way_between_by([a, b], laying, look);
    let path = path.map_err(|why| match why {
        NoWay::Joined => format!("route: stations {from} and {to} are already joined"),
        NoWay::Taken { first } => format!(
            "route: station {} already has track at its connection point",
            if first { from } else { to }
        ),
        NoWay::NotFound => {
            let ways = match engine::track::TrackWorld::bridge_year(&session.track_world()) {
                None => "over the map's land (the search keeps out of water and off buildings)",
                Some(year) if year < engine::bridge::SUSPENSION_YEAR => {
                    "over land or a river (open water is bridged from 1895)"
                }
                Some(_) => "over land or by bridge",
            };
            format!("route: no route from station {from} to station {to} {ways}")
        }
    })?;
    Ok(session.order_for(path, laying))
}

/// Commits `order`, which `session` has just applied: the log's line first,
/// bound to the checkpoint file `file_sha256` it is appended against, and then
/// the checkpoint (#112). `log` is the log as it is; returns the new log and
/// the new checkpoint file's SHA-256.
fn write_order(
    command: &Job,
    boot: &Recorded,
    file_sha256: &str,
    log: Vec<u8>,
    session: &Session,
    order: &SessionOrder,
) -> Result<(Vec<u8>, String), Refusal> {
    let seq = session.orders().len() as u64;
    let digest = hex(&session.state_digest());
    let line = json!({
        "seq": seq,
        "at_tick": session.tick(),
        "checkpoint_sha256": file_sha256,
        "order": order_json(order),
        "state_sha256": digest,
    });
    let mut new_log = log;
    new_log.extend_from_slice(serde_json::to_string(&line).expect("line JSON").as_bytes());
    new_log.push(b'\n');
    let recover = recover_command(command);
    // The line is bound to this checkpoint file, so the file must be durable
    // first: a crash must not leave the line beside an older checkpoint it
    // was not appended against (an earlier step or order may have left this
    // one visible but unsynced).
    sync_existing(&command.checkpoint).map_err(|error| {
        format!(
            "{}: the checkpoint could not be made durable before the order ({error}); the order \
             was not committed and both files are unchanged. Run `{recover}` once the \
             directory can be synced, then repeat the order",
            command.checkpoint.display()
        )
    })?;
    // The log is the commit point: it is replaced atomically and its
    // directory synced before the checkpoint is written, so a durable
    // checkpoint never runs ahead of its log.
    replace_file(&command.log, &new_log).map_err(|failure| match failure {
        WriteFailure::NotReplaced(error) => format!(
            "{}: {error}; the order was not committed and both files are unchanged",
            command.log.display()
        ),
        WriteFailure::NotDurable(error) => format!(
            "{}: order seq {seq} was written to the log, but the log's directory could not be \
             synced ({error}), so it may not survive a power loss, and the checkpoint was not \
             advanced. Do not repeat the order: run `{recover}`, which makes the log durable \
             before advancing the checkpoint",
            command.log.display()
        ),
    })?;
    let checkpoint_file = checkpoint_bytes(boot, session, &new_log, &digest);
    replace_file(&command.checkpoint, &checkpoint_file).map_err(|failure| match failure {
        WriteFailure::NotReplaced(error) => format!(
            "{}: {error}; order seq {seq} is committed to the log but the checkpoint was not \
             updated. Do not repeat the order: run `{recover}`",
            command.checkpoint.display()
        ),
        WriteFailure::NotDurable(error) => format!(
            "{}: order seq {seq} is committed and the checkpoint was updated, but the \
             checkpoint's directory could not be synced ({error}). Do not repeat the order: \
             run `{recover}` to make the checkpoint durable",
            command.checkpoint.display()
        ),
    })?;
    Ok((new_log, digest_hex(&checkpoint_file)))
}

fn resume(command: &Job) -> Result<(), Refusal> {
    let (resumed, _, checkpoint) = resume_current(command, &Progress::default())?;
    let session = resumed.session;
    if command.json {
        println!("{}", summary(&checkpoint.boot, &session));
    } else {
        println!(
            "tick {} month {} horizon {} orders {}",
            session.tick(),
            session.month(),
            session
                .horizon_months()
                .map_or("none".to_string(), |months| months.to_string()),
            session.orders().len()
        );
        if session.finished() {
            println!("finished");
        }
        if let Some(kept) = &checkpoint.boot.profile {
            println!("profile {} with {}", kept.profile, kept.content);
        }
        println!("state_sha256 {}", hex(&session.state_digest()));
    }
    Ok(())
}

/// Rolls the checkpoint forward over orders the log committed after it. The
/// log is made durable first; with nothing to roll forward the checkpoint is
/// made durable, so a retry completes an interrupted recovery.
fn recover(command: &Job) -> Result<(), Refusal> {
    let _locks = lock_session(command)?;
    let checkpoint = load_checkpoint(&command.checkpoint)?;
    command.check_profile(checkpoint.boot.profile.as_ref())?;
    check_log_binding(command, &checkpoint)?;
    let log = read_log(&command.log)?;
    let resumed = replay(command, &checkpoint, &log, &Progress::default())?;
    // The log always exists here (it was just read), so failing to make it
    // durable, for whatever reason, leaves the checkpoint as it is.
    sync_existing(&command.log).map_err(|error| {
        format!(
            "{}: could not make the log durable ({error}); the checkpoint is unchanged",
            command.log.display()
        )
    })?;
    let session = match resumed.ahead {
        Some(ahead) => {
            replace_file(
                &command.checkpoint,
                &checkpoint_bytes(&checkpoint.boot, &ahead, &log, &hex(&ahead.state_digest())),
            )
            .map_err(|failure| match failure {
                WriteFailure::NotReplaced(error) => format!(
                    "{}: {error}; the checkpoint is unchanged",
                    command.checkpoint.display()
                ),
                WriteFailure::NotDurable(error) => format!(
                    "{}: the checkpoint was advanced but its directory could not be synced \
                     ({error}); run this command again",
                    command.checkpoint.display()
                ),
            })?;
            ahead
        }
        None => {
            sync_existing(&command.checkpoint).map_err(|error| {
                format!(
                    "{}: could not make the checkpoint durable ({error})",
                    command.checkpoint.display()
                )
            })?;
            resumed.session
        }
    };
    let mut report = summary(&checkpoint.boot, &session);
    report["recovered"] = json!(resumed.ahead_lines);
    println!("{report}");
    Ok(())
}

/// A session pair open for play, as the window host holds it (#197): the
/// pair's locks held for as long as the store lives, so no other writer
/// touches it, and the checkpoint and log as last written, so each commit
/// appends a line and rewrites the checkpoint without replaying the log
/// again. The writes are the CLI's: [`write_order`] and [`write_checkpoint`],
/// the log line first (the commit point), then the checkpoint (#112).
pub struct SessionStore {
    command: Job,
    boot: Recorded,
    /// SHA-256 of the checkpoint file as last written: a log line is
    /// appended against it.
    file_sha256: String,
    /// The tick the checkpoint file records.
    saved_tick: u64,
    /// The log as last written.
    log: Vec<u8>,
    /// Set when a write failed part-way: the files may no longer be what
    /// this store last wrote, so it writes nothing more.
    stopped: bool,
    /// Set when the pair's locks were released and another program took
    /// them: this store writes nothing more.
    lost_lock: bool,
    _locks: Vec<Lock>,
}

/// A session loaded from its pair.
pub struct Opened {
    pub store: SessionStore,
    /// The session at the checkpoint, verified against it.
    pub session: Session,
    /// The save's track collection, for drawing its pieces.
    pub track: SparseBlobCollection,
    /// The save's station buildings, for drawing (not obstacles).
    pub stations: Vec<StationMark>,
    /// The installation's folder it was booted from, for its pictures.
    pub root: Option<PathBuf>,
}

/// How far a game has been worked out, for whoever waits for it on another thread, and the
/// way to stop that.
#[derive(Debug, Default)]
pub struct Progress {
    tick: AtomicU64,
    end: AtomicU64,
    /// The scenario's year it has come to, 0 where there is none yet.
    year: AtomicU32,
    stopped: AtomicBool,
    one_core: AtomicBool,
    /// It looks at the freight after each tick, as a window does that shows the game.
    looks: AtomicBool,
    listener: Listening,
}

/// Whoever is shown the game as it is worked out.
#[derive(Default)]
struct Listening(Mutex<Option<Listener>>);
type Listener = Box<dyn FnMut(&Session) + Send>;

impl std::fmt::Debug for Listening {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Listening")
    }
}

/// The ticks after which it looks whether it was stopped: a month.
const LOOKS_EVERY: u64 = 30;

impl Progress {
    /// Lets the work end soon. What it comes to then is a refusal nobody has to read.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    /// Whether the work keeps to one core of the machine, or uses all. It can be changed
    /// while it goes on, and comes to the same.
    pub fn keep_to_one_core(&self, one: bool) {
        self.one_core.store(one, Ordering::Relaxed);
    }

    /// Has `listener` shown the game as it goes on: at its beginning, after each order and
    /// each tick. If the game is worked out twice it begins again.
    pub fn listen(&self, listener: impl FnMut(&Session) + Send + 'static) {
        *self.listener() = Some(Box::new(listener));
    }

    fn listener(&self) -> std::sync::MutexGuard<'_, Option<Listener>> {
        let place = self.listener.0.lock();
        place.unwrap_or_else(|one| one.into_inner())
    }

    fn listened(&self) -> bool {
        self.listener().is_some()
    }

    fn show(&self, session: &Session) {
        let mut place = self.listener();
        if let Some(listener) = place.as_mut() {
            listener(session);
        }
    }

    fn keeps_to_one_core(&self) -> bool {
        self.one_core.load(Ordering::Relaxed)
    }

    /// The part that is done, from 0 to 1, and the year it has come to.
    pub fn so_far(&self) -> (f64, Option<u32>) {
        let [tick, end] = [&self.tick, &self.end].map(|one| one.load(Ordering::Relaxed));
        let year = Some(self.year.load(Ordering::Relaxed)).filter(|year| *year > 0);
        (tick as f64 / end.max(1) as f64, year)
    }

    fn begin(&self, end: u64) {
        self.end.store(end, Ordering::Relaxed);
    }

    /// Steps a session to a tick as [`Session::step_ticks`] does, and stops where that does.
    fn go_to(&self, session: &mut Session, tick: u64) -> Result<(), Refusal> {
        let listened = self.listened();
        loop {
            if self.stopped.load(Ordering::Relaxed) {
                return Err(Refusal::Failed(
                    "nobody waits for this game any more".into(),
                ));
            }
            engine::freight::keep_to_one_core(self.keeps_to_one_core());
            let before = session.tick();
            let looks = self.looks.load(Ordering::Relaxed);
            // Whoever listens is shown each tick, as a window does that shows the game.
            let steps = match looks || listened {
                true => 1,
                false => LOOKS_EVERY - before % LOOKS_EVERY,
            };
            session.step_ticks(tick.saturating_sub(before).min(steps));
            if looks {
                drop(session.freight());
            }
            self.tick.store(session.tick(), Ordering::Relaxed);
            let year = session.date().map_or(0, |date| date.year);
            self.year.store(year, Ordering::Relaxed);
            self.show(session);
            if session.tick() == before || session.tick() >= tick {
                return Ok(());
            }
        }
    }
}

/// The number a kept game's chance is drawn from, by its checkpoint alone; `None` for a file
/// that is none.
pub fn seed_of(checkpoint: &Path) -> Option<u64> {
    Some(load_checkpoint(checkpoint).ok()?.boot.inputs.seed)
}

/// A kept game as it began, with all it was given, to be watched from there. The pair is
/// only read.
pub struct Recording {
    /// The session before its first order.
    pub start: Session,
    pub orders: Vec<TimedOrder>,
    /// Where the kept game stands, and its digest there.
    pub end: u64,
    pub digest: [u8; 32],
    /// What a window draws with, as in [`Opened`].
    pub track: SparseBlobCollection,
    pub stations: Vec<StationMark>,
    pub root: Option<PathBuf>,
}

/// A digest from its sixty-four figures.
fn digest_of(figures: &str) -> Option<[u8; 32]> {
    let mut digest = [0; 32];
    if figures.len() != 64 || !figures.is_ascii() {
        return None;
    }
    for (index, byte) in digest.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&figures[2 * index..2 * index + 2], 16).ok()?;
    }
    Some(digest)
}

impl Recording {
    /// Reads a pair and plays it through, with every check and refusal of
    /// [`SessionStore::open_as`], and begins it anew.
    pub fn read(
        checkpoint: PathBuf,
        log: PathBuf,
        path: Option<PathBuf>,
        choice: Choice,
    ) -> Result<Recording, Refusal> {
        let progress = Progress::default();
        let worked = WorkedOut::of(checkpoint, log, path, choice, &progress)?;
        let (played, source) = (worked.resumed.session, worked.resumed.source);
        let orders = played.orders().to_vec();
        Recording::of(&worked.checkpoint, orders, played.state_digest(), source)
    }

    /// The same, but at once: its files are checked, and that its orders come to the state
    /// that was kept is for whoever plays them to see.
    pub fn begin(
        checkpoint: PathBuf,
        log: PathBuf,
        path: Option<PathBuf>,
        choice: Choice,
    ) -> Result<Recording, Refusal> {
        let command = SessionCommand {
            checkpoint,
            log,
            path,
            json: false,
            action: Action::Resume,
        };
        let command = Job { command, choice };
        guard(&command)?;
        let kept = load_checkpoint(&command.checkpoint)?;
        command.check_profile(kept.boot.profile.as_ref())?;
        check_log_binding(&command, &kept)?;
        let log = read_log(&command.log)?;
        let (mut lines, covered) = lines_of(&kept, &log)?;
        lines.truncate(covered);
        let orders = lines.into_iter().map(|(_, line)| TimedOrder {
            at_tick: line.at_tick,
            order: line.order,
        });
        let digest = digest_of(&kept.state_sha256)
            .ok_or_else(|| corrupt("its state_sha256 is no digest"))?;
        let source = command.source_of(&kept.boot)?;
        Recording::of(&kept, orders.collect(), digest, source)
    }

    fn of(
        checkpoint: &Checkpoint,
        orders: Vec<TimedOrder>,
        digest: [u8; 32],
        source: Option<Source>,
    ) -> Result<Recording, Refusal> {
        let recorded = &checkpoint.boot;
        let start = boot(recorded, source.clone())?;
        let root = source.as_ref().map_or_else(
            || crate::install_root(None),
            |source| Some(source.root().to_path_buf()),
        );
        let (track, stations) = saved_track(recorded, source)?;
        Ok(Recording {
            start,
            orders,
            end: checkpoint.tick,
            digest,
            track,
            stations,
            root,
        })
    }
}

/// A pair that was read and worked out, and is not kept yet: nothing was locked and nothing
/// written.
pub struct WorkedOut {
    command: Job,
    resumed: Resumed,
    log: Vec<u8>,
    checkpoint: Checkpoint,
}

impl WorkedOut {
    /// Reads a pair and works its game out, as [`SessionStore::open_as`] does and with the
    /// same refusals, but for another program that has the pair.
    pub fn of(
        checkpoint: PathBuf,
        log: PathBuf,
        path: Option<PathBuf>,
        choice: Choice,
        progress: &Progress,
    ) -> Result<WorkedOut, Refusal> {
        let command = SessionCommand {
            checkpoint,
            log,
            path,
            json: false,
            action: Action::Resume,
        };
        let command = Job { command, choice };
        guard(&command)?;
        let (resumed, log, checkpoint) = resume_current(&command, progress)?;
        Ok(WorkedOut {
            command,
            resumed,
            log,
            checkpoint,
        })
    }

    /// Takes the pair's locks and keeps the game. If a file of the pair is not what the game
    /// was worked out from, it is opened anew.
    pub fn keep(self) -> Result<Opened, Refusal> {
        let locks = lock_session(&self.command)?;
        let same = fs::read(&self.command.checkpoint)
            .is_ok_and(|now| digest_hex(&now) == self.checkpoint.file_sha256)
            && fs::read(&self.command.log).is_ok_and(|now| now == self.log);
        if !same {
            drop(locks);
            let Job { command, choice } = self.command;
            return SessionStore::open_as(command.checkpoint, command.log, command.path, choice);
        }
        SessionStore::keep(self.command, locks, self.resumed, self.log, self.checkpoint)
    }
}

impl SessionStore {
    /// Whether nobody has the pair now, or the refusal to open it. It is not held.
    pub fn is_free(checkpoint: &Path, log: &Path) -> Result<(), Refusal> {
        lock_pair_no_follow(checkpoint, log)?;
        Ok(())
    }

    /// Opens a pair the way `rt3ctl sim session resume` does, and keeps it
    /// locked: the same refusals (a pair inside the installation, a link, a
    /// log in another directory, a corrupt checkpoint, a log that does not
    /// continue it, a save that changed, no installation), and, for a log
    /// that holds a committed order after the checkpoint, the `recover`
    /// advice. `path` is the installation root, else `RT3_HOME`.
    pub fn open(
        checkpoint: PathBuf,
        log: PathBuf,
        path: Option<PathBuf>,
    ) -> Result<Opened, Refusal> {
        SessionStore::open_as(checkpoint, log, path, Choice::default())
    }

    /// [`SessionStore::open`] under a profile, which the store keeps for
    /// [`SessionStore::reopen`]. Without `path` the root is that of the
    /// profile's own variable.
    pub fn open_as(
        checkpoint: PathBuf,
        log: PathBuf,
        path: Option<PathBuf>,
        choice: Choice,
    ) -> Result<Opened, Refusal> {
        SessionStore::open_seen(checkpoint, log, path, choice, &Progress::default())
    }

    /// [`SessionStore::open_as`], and whoever listens to `progress` sees the game go on.
    pub fn open_seen(
        checkpoint: PathBuf,
        log: PathBuf,
        path: Option<PathBuf>,
        choice: Choice,
        progress: &Progress,
    ) -> Result<Opened, Refusal> {
        let command = SessionCommand {
            checkpoint,
            log,
            path,
            json: false,
            action: Action::Resume,
        };
        let command = Job { command, choice };
        guard(&command)?;
        let locks = lock_session(&command)?;
        let (resumed, log, checkpoint) = resume_current(&command, progress)?;
        SessionStore::keep(command, locks, resumed, log, checkpoint)
    }

    /// Begins a game of its own from a kept one, as far as `session` was played by its
    /// orders: a new pair, whose log has those orders. The kept one is only read. `from` and
    /// `to` are each a checkpoint and its log; what lies at `to` already is not replaced.
    pub fn branch(
        from: [PathBuf; 2],
        to: [PathBuf; 2],
        session: &Session,
        path: Option<PathBuf>,
        choice: Choice,
    ) -> Result<SessionStore, Refusal> {
        let job = |[checkpoint, log]: [PathBuf; 2]| Job {
            command: SessionCommand {
                checkpoint,
                log,
                path: path.clone(),
                json: false,
                action: Action::Resume,
            },
            choice: choice.clone(),
        };
        let (old, new) = (job(from), job(to));
        guard(&old)?;
        refuse_links(&new)?;
        let kept = load_checkpoint(&old.checkpoint)?;
        old.check_profile(kept.boot.profile.as_ref())?;
        check_log_binding(&old, &kept)?;
        let whole = read_log(&old.log)?;
        let (lines, covered) = lines_of(&kept, &whole)?;
        let given = session.orders();
        let same = lines[..covered].iter().zip(given);
        if given.len() > covered
            || !same
                .into_iter()
                .all(|((_, line), one)| (line.at_tick, &line.order) == (one.at_tick, &one.order))
        {
            return Err(Refusal::LogMismatch(
                "the session was not played by this log's orders".to_string(),
            ));
        }
        let locks = lock_session(&new)?;
        let mut boot = kept.boot;
        boot.session_id = new_session_id(&new.checkpoint);
        boot.log = log_relative_to_checkpoint(&new)?;
        let failed = |path: &Path, why: WriteFailure| {
            let (WriteFailure::NotReplaced(error) | WriteFailure::NotDurable(error)) = why;
            Refusal::Failed(format!("{}: {error}; no game was begun", path.display()))
        };
        // The save it was begun from goes with it.
        if let BootSource::Save {
            path, beside: true, ..
        } = &mut boot.source
        {
            let copy = new.checkpoint.with_extension("gms");
            let bytes =
                fs::read(&*path).map_err(|error| failed(path, WriteFailure::NotReplaced(error)))?;
            publish_new(&copy, &bytes).map_err(|why| failed(&copy, why))?;
            *path = copy;
        }
        let mut log = log_header(
            &boot.session_id,
            boot.profile.as_ref(),
            boot.computer_players(),
        );
        for (raw, _) in &lines[..given.len()] {
            log.extend_from_slice(raw);
        }
        publish_new(&new.log, &log).map_err(|why| failed(&new.log, why))?;
        let checkpoint = checkpoint_bytes(&boot, session, &log, &hex(&session.state_digest()));
        publish_new(&new.checkpoint, &checkpoint).map_err(|why| failed(&new.checkpoint, why))?;
        Ok(SessionStore {
            boot,
            file_sha256: digest_hex(&checkpoint),
            saved_tick: session.tick(),
            log,
            command: new,
            stopped: false,
            lost_lock: false,
            _locks: locks,
        })
    }

    /// The store of a pair that was worked out and is locked.
    fn keep(
        command: Job,
        locks: Vec<Lock>,
        resumed: Resumed,
        log: Vec<u8>,
        checkpoint: Checkpoint,
    ) -> Result<Opened, Refusal> {
        let session = resumed.session;
        let source = resumed.source.as_ref();
        let root = source.map_or_else(
            || crate::install_root(None),
            |source| Some(source.root().to_path_buf()),
        );
        let (track, stations) = saved_track(&checkpoint.boot, resumed.source)?;
        Ok(Opened {
            store: SessionStore {
                boot: checkpoint.boot,
                file_sha256: checkpoint.file_sha256,
                saved_tick: checkpoint.tick,
                log,
                command,
                stopped: false,
                lost_lock: false,
                _locks: locks,
            },
            session,
            track,
            stations,
            root,
        })
    }

    /// The pair this store keeps.
    pub fn command(&self) -> &SessionCommand {
        &self.command
    }

    /// The profile the game carries; none for one kept without.
    pub fn profile(&self) -> Option<Profile> {
        self.boot.profile.as_ref().map(|kept| kept.profile)
    }

    /// Opens the same pair again, as [`SessionStore::open`] does and with
    /// the same refusals, for a session that is reopened in place (the
    /// window's Reopen). The store that is returned holds the locks;
    /// release this one's with [`SessionStore::release_locks`] first.
    pub fn reopen(&self) -> Result<Opened, Refusal> {
        SessionStore::open_as(
            self.command.checkpoint.clone(),
            self.command.log.clone(),
            self.command.path.clone(),
            self.command.choice.clone(),
        )
    }

    /// Releases the pair's locks, so that the pair can be opened again.
    /// The store keeps what it last wrote and writes nothing until
    /// [`SessionStore::lock_again`] has taken the locks back.
    pub fn release_locks(&mut self) {
        self._locks = Vec::new();
    }

    /// Takes the pair's locks again after [`SessionStore::release_locks`].
    /// On refusal another program holds the pair: the store writes nothing
    /// more.
    pub fn lock_again(&mut self) -> Result<(), Refusal> {
        match lock_session(&self.command) {
            Ok(locks) => {
                self._locks = locks;
                Ok(())
            }
            Err(refusal) => {
                self.lost_lock = true;
                Err(refusal)
            }
        }
    }

    /// Writes the checkpoint at `session`'s tick, when it is not at the
    /// tick the file records: time is part of the record. Call it before
    /// applying an order, so the order's log line is appended against a
    /// checkpoint at the order's own tick, which is what `recover` rolls
    /// forward from; and when quitting.
    pub fn save(&mut self, session: &Session) -> Result<(), Refusal> {
        self.running()?;
        if session.tick() == self.saved_tick {
            return Ok(());
        }
        match write_checkpoint(&self.command, &self.boot, session, &self.log) {
            Ok(file_sha256) => {
                self.file_sha256 = file_sha256;
                self.saved_tick = session.tick();
                Ok(())
            }
            Err(refusal) => {
                self.stopped = true;
                Err(refusal)
            }
        }
    }

    fn running(&self) -> Result<(), Refusal> {
        if self.lost_lock {
            return Err(Refusal::Failed(
                "the pair is locked by another program; nothing more is written. Reopen the \
                 pair when it is free"
                    .into(),
            ));
        }
        if self._locks.is_empty() {
            return Err(Refusal::Failed(
                "the pair's locks were released and not taken back; nothing is written. Reopen \
                 the pair"
                    .into(),
            ));
        }
        if self.stopped {
            return Err(Refusal::Failed(
                "an earlier write failed, so the files may not be what this session last \
                 wrote; nothing more is written. Run the recovery command that error named, \
                 then resume the session"
                    .into(),
            ));
        }
        Ok(())
    }

    /// Commits `order`, which `session` has just applied at its current tick:
    /// the log's line, then the checkpoint. `session`'s tick must be the one
    /// the checkpoint records (call [`SessionStore::save`] before applying
    /// the order). If it is not, nothing is written.
    pub fn commit(&mut self, session: &Session, order: &SessionOrder) -> Result<(), Refusal> {
        self.running()?;
        if session.tick() != self.saved_tick {
            return Err(Refusal::Failed(format!(
                "the checkpoint records tick {} but the order was applied at tick {}; save the \
                 session before applying an order. Nothing was written",
                self.saved_tick,
                session.tick()
            )));
        }
        let log = std::mem::take(&mut self.log);
        let before = log.clone();
        match write_order(
            &self.command,
            &self.boot,
            &self.file_sha256,
            log,
            session,
            order,
        ) {
            Ok((log, file_sha256)) => {
                self.log = log;
                self.file_sha256 = file_sha256;
                Ok(())
            }
            Err(refusal) => {
                // The files may have moved on (a line committed, a checkpoint
                // not updated): this store no longer knows them. The error
                // names the `recover` command; reopen the pair after it.
                self.log = before;
                self.stopped = true;
                Err(refusal)
            }
        }
    }
}

/// The save's track collection and station buildings, for a session's
/// drawing. A map start has no track: an empty collection, and the map's
/// own station buildings.
fn saved_track(
    recorded: &Recorded,
    source: Option<Source>,
) -> Result<(SparseBlobCollection, Vec<StationMark>), Refusal> {
    let source = source.or_else(|| crate::install_root(None).map(Source::plain));
    let (bytes, label) = match &recorded.source {
        BootSource::Save { path, .. } => (
            fs::read(path).map_err(|error| {
                Refusal::MapMismatch(format!(
                    "cannot read the recorded save {} ({error})",
                    path.display()
                ))
            })?,
            file_label(path),
        ),
        BootSource::Map { name, .. } => {
            let source = source.as_ref().ok_or_else(|| {
                Refusal::InstallMissing("no installation root: pass --path or set RT3_HOME".into())
            })?;
            (read_map(source.root(), name)?, format!("{name}.gmp"))
        }
    };
    let track = match &recorded.source {
        BootSource::Save { imported, .. } => {
            let rules = source.as_ref().map_or(Rules::V105, Source::rules);
            let read = match imported {
                Some(_) => state_of(rules, &bytes),
                None => save::from_bytes_or_why(&bytes).map_err(crate::save_cmd::refusal),
            };
            read.map(|save| save.track)
                .map_err(|why| Refusal::BootFailed(format!("{label}: {why}")))?
        }
        BootSource::Map { .. } => SparseBlobCollection {
            section_offset: 0,
            capacity: 0,
            records: Vec::new(),
            end_offset: 0,
            trailer: Vec::new(),
        },
    };
    // Station extents come from the installation's grids, as the site's do.
    let extents = source.map(|source| source.extents()).unwrap_or_default();
    let stations = station_marks(&bytes, &extents)
        .ok_or_else(|| Refusal::BootFailed(format!("{label}: the building markers do not read")))?;
    Ok((track, stations))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|arg| arg.to_string()).collect()
    }

    #[test]
    fn init_takes_the_boot_options() {
        let list = args(&[
            "init",
            "--checkpoint",
            "c.json",
            "--log",
            "l.jsonl",
            "--save",
            "s.gms",
            "--months",
            "2",
            "--seed",
            "7",
            "--station",
            "0:A",
            "--station",
            "1:B",
        ]);
        let command = parse(list.iter()).expect("parse");
        let Action::Init { save, inputs } = command.action else {
            panic!("init");
        };
        assert_eq!(save, PathBuf::from("s.gms"));
        assert_eq!(inputs.months, 2);
        assert_eq!(inputs.seed, 7);
        assert_eq!(inputs.stations.len(), 2);
    }

    #[test]
    fn route_takes_two_different_station_numbers() {
        let command = parse(
            args(&[
                "route",
                "--checkpoint",
                "c",
                "--log",
                "l",
                "--from",
                "1",
                "--to",
                "2",
            ])
            .iter(),
        )
        .expect("parse");
        assert!(matches!(command.action, Action::Route { from: 1, to: 2 }));
        for list in [
            &["route", "--checkpoint", "c", "--log", "l", "--from", "1"][..],
            &[
                "route",
                "--checkpoint",
                "c",
                "--log",
                "l",
                "--from",
                "1",
                "--to",
                "1",
            ][..],
            &[
                "route",
                "--checkpoint",
                "c",
                "--log",
                "l",
                "--from",
                "0",
                "--to",
                "1",
            ][..],
            &[
                "route",
                "--checkpoint",
                "c",
                "--log",
                "l",
                "--from",
                "x",
                "--to",
                "1",
            ][..],
            &[
                "step",
                "--checkpoint",
                "c",
                "--log",
                "l",
                "--ticks",
                "1",
                "--from",
                "1",
            ][..],
        ] {
            let list = args(list);
            assert!(parse(list.iter()).is_err(), "{list:?}");
        }
    }

    #[test]
    fn options_belong_to_their_subcommand() {
        for list in [
            &["step", "--checkpoint", "c", "--log", "l", "--months", "2"][..],
            &["resume", "--checkpoint", "c", "--log", "l", "--ticks", "2"][..],
            &[
                "init",
                "--checkpoint",
                "c",
                "--log",
                "l",
                "--save",
                "s",
                "--months",
                "1",
                "--calendar",
            ][..],
            &["step", "--checkpoint", "c", "--log", "l", "--ticks", "0"][..],
            &[
                "set-horizon",
                "--checkpoint",
                "c",
                "--log",
                "l",
                "--months",
                "-1",
            ][..],
        ] {
            let list = args(list);
            assert!(parse(list.iter()).is_err(), "{list:?}");
        }
        let list = args(&[
            "set-horizon",
            "--checkpoint",
            "c",
            "--log",
            "l",
            "--months",
            "none",
        ]);
        let command = parse(list.iter()).expect("parse");
        assert!(matches!(
            command.action,
            Action::SetHorizon { months: None }
        ));
    }

    #[test]
    fn log_lines_are_strict() {
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        let good = format!(
            "{{\"at_tick\":3,\"checkpoint_sha256\":\"{a}\",\"order\":{{\"set-horizon\":{{\"months\":4}}}},\"seq\":1,\"state_sha256\":\"{b}\"}}\n"
        );
        let id = "c".repeat(64);
        let header = String::from_utf8(log_header(&id, None, 0)).unwrap();
        let with_header = |line: &str| format!("{header}{line}");
        assert_eq!(
            parse_log(with_header(&good).as_bytes(), &id, None, 0)
                .expect("good")
                .1
                .len(),
            1
        );
        assert_eq!(
            parse_log(header.as_bytes(), &id, None, 0)
                .expect("header only")
                .1
                .len(),
            0
        );
        // The header is required, and must name this session.
        for log in [
            String::new(),
            good.clone(),
            with_header(&good).replace(&id, &"d".repeat(64)),
            with_header(&good).replace("\"version\":1", "\"version\":2"),
            with_header(&good).replace("rt3ctl-session-log", "rt3ctl-order-log"),
        ] {
            assert!(
                matches!(
                    parse_log(log.as_bytes(), &id, None, 0),
                    Err(Refusal::LogMismatch(_))
                ),
                "{log}"
            );
        }
        let bad = [
            good.trim_end().to_string(),
            good.replace("\"seq\":1", "\"seq\":2"),
            good.replace("\"seq\":1", "\"seq\":1,\"seq\":1"),
            good.replace("}\n", ",\"extra\":1}\n"),
            good.replace("{\"months\":4}", "{\"months\":4},\"other\":{}"),
            good.replace("\"months\":4", "\"months\":-4"),
            good.replace("\n", "\r\n"),
            good.replace("{\"at_tick\":3,", "{\"seq\":1,\"at_tick\":3,")
                .replace(",\"seq\":1,", ","),
            good.replace(":3,", ": 3,"),
            good.replace(&b, &b[..63]),
            good.replace(&a, &a.to_uppercase()),
        ];
        for line in bad {
            assert!(
                matches!(
                    parse_log(with_header(&line).as_bytes(), &id, None, 0),
                    Err(Refusal::LogMismatch(_))
                ),
                "{line}"
            );
        }
    }

    #[test]
    fn the_log_is_recorded_relative_to_the_checkpoint() {
        let name = std::ffi::OsStr::new("orders.jsonl");
        let at = |from: &str, to: &str| relative_path(Path::new(from), Path::new(to), name);
        assert_eq!(at("/a/b", "/a/b").as_deref(), Some("orders.jsonl"));
        assert_eq!(at("/a/b", "/a/c").as_deref(), Some("../c/orders.jsonl"));
        assert_eq!(at("/a/b/c", "/a").as_deref(), Some("../../orders.jsonl"));
        assert_eq!(at("/a", "/a/b c/d").as_deref(), Some("b c/d/orders.jsonl"));
        assert_eq!(at("/", "/").as_deref(), Some("orders.jsonl"));
        assert_eq!(at("a", "/a"), None);
    }

    /// Every order, with each join kind and a coordinate that needs all its
    /// digits.
    fn every_order() -> Vec<SessionOrder> {
        vec![
            SessionOrder::SetHorizon { months: Some(4) },
            SessionOrder::SetHorizon { months: None },
            SessionOrder::BuildTrackPath(BuildTrackPath {
                points: vec![[0.1 + 0.2, -0.0], [1e21, 2.5], [-1045.0, 2000.0]],
                joins: [
                    Some(Join::ChainEnd {
                        piece: 60,
                        chain: 0,
                    }),
                    None,
                ],
            }),
            SessionOrder::BuildTrackPath(BuildTrackPath {
                points: vec![[1.0, 2.0], [3.0, 4.0]],
                joins: [
                    Some(Join::Station {
                        station: 1,
                        point: 0,
                    }),
                    Some(Join::CommittedEnd { path: 2, end: 1 }),
                ],
            }),
            SessionOrder::BuildTrackPath(BuildTrackPath {
                points: vec![[1.0, 2.0], [3.0, 4.0]],
                joins: [
                    Some(Join::Branch { path: 2 }),
                    Some(Join::Another { company: 3 }),
                ],
            }),
            SessionOrder::AssignSchedule {
                train: 1,
                stops: vec![0, 1],
                dwell_ticks: 5,
            },
            SessionOrder::BuyTrain {
                locomotive: "Planet \"L\"".to_string(),
                cars: vec!["Flatbed".to_string(), "Boxcar".to_string()],
            },
            SessionOrder::BuyTrain {
                locomotive: "Planet".to_string(),
                cars: Vec::new(),
            },
            SessionOrder::RemoveLastBuild,
            SessionOrder::RetireTrain { train: 3 },
            SessionOrder::ReplaceLocomotive {
                train: 3,
                locomotive: "Planet \"L\"".to_string(),
            },
            SessionOrder::TakeDownTrack {
                stretches: vec![
                    Stretch {
                        path: 2,
                        from: 0,
                        to: 17,
                    },
                    Stretch {
                        path: 5,
                        from: 3,
                        to: 3,
                    },
                ],
            },
            SessionOrder::TakeDownStation { station: 1_000_004 },
            SessionOrder::TakeDownService { building: 6 },
            SessionOrder::ChooseCargo {
                train: 3,
                station: Some(1_000_001),
                cargo: CargoChoice::Named(vec!["Meat".to_string(), "Goods".to_string()]),
            },
            SessionOrder::ChooseCargo {
                train: 3,
                station: None,
                cargo: CargoChoice::Named(Vec::new()),
            },
            SessionOrder::ChooseCargo {
                train: 3,
                station: None,
                cargo: CargoChoice::Goods,
            },
            SessionOrder::WaitForCars {
                train: 3,
                station: Some(1_000_001),
                cars: 4,
            },
            SessionOrder::WaitForCars {
                train: 3,
                station: None,
                cars: 0,
            },
            SessionOrder::TakeCars {
                train: 3,
                station: Some(1_000_001),
                cars: 8,
            },
            SessionOrder::TakeCars {
                train: 3,
                station: None,
                cars: 0,
            },
            SessionOrder::SetPriority {
                train: 3,
                priority: Priority::Stopped,
            },
            SessionOrder::HeadFor { train: 3, stop: 1 },
            SessionOrder::SetSandbox(Sandbox {
                any_locomotive: true,
                breakdowns: false,
                no_growth: true,
            }),
            SessionOrder::FoundCompany {
                own: 80_000,
                outside: 420_000,
                name: "Grand \"Northern\"".to_string(),
                emblem: 35,
            },
            SessionOrder::NameTrain {
                train: 3,
                name: "The \"Flyer\" | 1".to_string(),
            },
            SessionOrder::NameStation {
                station: 1_000_001,
                name: String::new(),
            },
            SessionOrder::BuyAccess { territory: 2 },
            SessionOrder::Deal(Deal::IssueBond),
            SessionOrder::Deal(Deal::RepayBond(3)),
            SessionOrder::Deal(Deal::IssueShares),
            SessionOrder::Deal(Deal::BuyBackShares),
            SessionOrder::Deal(Deal::SetDividend(125)),
            SessionOrder::Deal(Deal::Bankruptcy),
            SessionOrder::Deal(Deal::BuyShares(2_000)),
            SessionOrder::Deal(Deal::SellShares(1_000)),
            SessionOrder::Deal(Deal::BuySharesOf {
                company: 2,
                shares: 1_000,
            }),
            SessionOrder::Deal(Deal::SellSharesOf {
                company: 2,
                shares: 1_000,
            }),
            SessionOrder::Deal(Deal::OfferMerger {
                company: 3,
                price: 71,
            }),
            SessionOrder::Deal(Deal::BuyRailway { company: 4 }),
            SessionOrder::BuyIndustry { works: 41 },
            SessionOrder::SellIndustry { works: 41 },
            SessionOrder::UpgradeIndustry { works: 41 },
            SessionOrder::AnswerChoice {
                event: 5,
                answer: 2,
            },
            SessionOrder::BuildIndustry {
                kind: "Textile Mill".to_string(),
                at: [0.1 + 0.2, 1200.0],
                heading: -0.5,
            },
            SessionOrder::BuildStation {
                at: [0.1 + 0.2, 1e21],
                heading: -2.5,
            },
            SessionOrder::BuildStation {
                at: [1200.0, 3400.5],
                heading: 0.0,
            },
            SessionOrder::BuildStationOnTrack {
                path: 3,
                at: [0.1 + 0.2, 1200.0],
                flipped: true,
                size: Default::default(),
            },
            SessionOrder::BuildTracksideStation {
                at: [1200.0, 3400.5],
                heading: 0.1 + 0.2,
                size: Default::default(),
            },
        ]
    }

    /// #181: every order's log form reads back as the same order, bit for
    /// bit, and its text is canonical, as `parse_log` demands.
    #[test]
    fn every_order_round_trips_through_its_log_form() {
        for order in every_order() {
            let value = order_json(&order);
            let text = serde_json::to_string(&value).unwrap();
            let read: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(serde_json::to_string(&read).unwrap(), text, "canonical");
            let back = order_from_json(&read).unwrap_or_else(|error| panic!("{text}: {error}"));
            assert_eq!(back.canonical(), order.canonical(), "{text}");
            if let (SessionOrder::BuildTrackPath(a), SessionOrder::BuildTrackPath(b)) =
                (&back, &order)
            {
                let bits = |path: &BuildTrackPath| -> Vec<u64> {
                    path.points.iter().flatten().map(|v| v.to_bits()).collect()
                };
                assert_eq!(bits(a), bits(b), "{text}");
            }
        }
        assert_eq!(
            serde_json::to_string(&order_json(&SessionOrder::RemoveLastBuild)).unwrap(),
            r#"{"remove-last-build":{}}"#
        );
        assert_eq!(
            serde_json::to_string(&order_json(&SessionOrder::BuildStation {
                at: [1200.0, 3400.5],
                heading: 0.0,
            }))
            .unwrap(),
            r#"{"build-station":{"at":[1200.0,3400.5],"heading":0.0}}"#
        );
        assert_eq!(
            serde_json::to_string(&order_json(&SessionOrder::AssignSchedule {
                train: 1,
                stops: vec![0, 1],
                dwell_ticks: 5,
            }))
            .unwrap(),
            r#"{"assign-schedule":{"dwell_ticks":5,"stops":[0,1],"train":1}}"#
        );
    }

    /// #181: another spelling of an order is refused, so each order has one
    /// form in the log.
    #[test]
    fn other_spellings_of_an_order_are_refused() {
        for text in [
            // Laid in no way of its own, and on a bridge nobody chooses.
            r#"{"lay-track":{"bridge":"wood","double":false,"joins":[null,null],"overpasses":false,"points":[[1.0,2.0],[3.0,4.0]],"tunnels":"never"}}"#,
            r#"{"lay-track":{"bridge":"wood","double":false,"joins":[null,null],"overpasses":false,"points":[[1.0,2.0],[3.0,4.0]],"tunnels":"never","valleys":"never"}}"#,
            r#"{"lay-track":{"bridge":"suspension","double":true,"joins":[null,null],"overpasses":false,"points":[[1.0,2.0],[3.0,4.0]],"tunnels":"never"}}"#,
            // An integer coordinate: the log writes 1.0.
            r#"{"build-track-path":{"joins":[null,null],"points":[[1,2.0],[3.0,4.0]]}}"#,
            r#"{"build-track-path":{"joins":[null,null],"points":[[1.0,2.0,0.0],[3.0,4.0]]}}"#,
            r#"{"build-track-path":{"joins":[null],"points":[[1.0,2.0],[3.0,4.0]]}}"#,
            r#"{"build-track-path":{"joins":[null,{"junction":{"piece":1}}],"points":[[1.0,2.0]]}}"#,
            r#"{"build-track-path":{"joins":[null,{"chain-end":{"piece":1}}],"points":[[1.0,2.0]]}}"#,
            r#"{"build-track-path":{"joins":[null,{"station":{"point":256,"station":0}}],"points":[]}}"#,
            r#"{"build-track-path":{"joins":[null,null],"points":[[1.0,2.0]],"cost":1}}"#,
            r#"{"assign-schedule":{"dwell_ticks":5,"stops":[0,-1],"train":1}}"#,
            r#"{"assign-schedule":{"dwell_ticks":5.0,"stops":[0,1],"train":1}}"#,
            r#"{"assign-schedule":{"stops":[0,1],"train":1}}"#,
            r#"{"buy-train":{"cars":["Boxcar",1],"locomotive":"Planet"}}"#,
            r#"{"buy-train":{"locomotive":"Planet"}}"#,
            r#"{"remove-last-build":null}"#,
            r#"{"remove-last-build":{"path":0}}"#,
            r#"{"set-horizon":{"months":4},"remove-last-build":{}}"#,
            r#"{"sell-train":{}}"#,
            r#"["remove-last-build"]"#,
        ] {
            let value: Value = serde_json::from_str(text).unwrap();
            assert!(order_from_json(&value).is_err(), "{text} must be refused");
        }
    }

    /// #181 round 1: `--order` has one spelling, the log's. Repeated
    /// members, a bare `-0`, a whole number past `u64`, spaces and other key
    /// orders are refused; the canonical text is accepted.
    #[test]
    fn the_order_argument_is_the_canonical_text() {
        let canonical =
            r#"{"build-track-path":{"joins":[null,null],"points":[[-0.0,2.0],[3.0,4.0]]}}"#;
        assert!(order_argument(canonical).is_ok());
        for text in [
            r#"{"set-horizon":{"months":1,"months":2}}"#,
            r#"{"set-horizon":{"months":2},"set-horizon":{"months":4}}"#,
            r#"{"build-track-path":{"joins":[null,null],"points":[[-0,2.0],[3.0,4.0]]}}"#,
            r#"{"build-track-path":{"joins":[null,null],"points":[[18446744073709551616,2.0],[3.0,4.0]]}}"#,
            r#"{"build-track-path":{"joins":[null,{"station":{"point":0,"point":1,"station":0}}],"points":[[1.0,2.0],[3.0,4.0]]}}"#,
            r#"{"buy-train":{"locomotive":"Planet","cars":[]}}"#,
            r#"{"remove-last-build": {}}"#,
            r#"{"build-track-path":{"joins":[null,null],"points":[[1.50,2.0],[3.0,4.0]]}}"#,
        ] {
            let error = order_argument(text).expect_err(text);
            assert!(error.contains("canonical form"), "{text}: {error}");
        }
    }

    /// #181 round 1: the version 1 vocabulary, pinned as literal text in
    /// both directions, so renaming a member in the writer and the reader
    /// together still fails.
    #[test]
    fn the_log_forms_are_pinned() {
        let pinned = [
            (
                SessionOrder::BuildTrackPath(BuildTrackPath {
                    points: vec![[1.5, -2.0], [3.0, 4.25]],
                    joins: [None, Some(Join::Branch { path: 2 })],
                }),
                r#"{"build-track-path":{"joins":[null,{"branch":{"path":2}}],"points":[[1.5,-2.0],[3.0,4.25]]}}"#,
            ),
            (
                SessionOrder::BuildTrackPath(BuildTrackPath {
                    points: vec![[1.5, -2.0], [3.0, 4.25]],
                    joins: [
                        Some(Join::Station {
                            station: 3,
                            point: 1,
                        }),
                        Some(Join::CommittedEnd { path: 2, end: 1 }),
                    ],
                }),
                r#"{"build-track-path":{"joins":[{"station":{"point":1,"station":3}},{"committed-end":{"end":1,"path":2}}],"points":[[1.5,-2.0],[3.0,4.25]]}}"#,
            ),
            (
                SessionOrder::BuildTrackPath(BuildTrackPath {
                    points: vec![[1.0, 2.0], [3.0, 4.0]],
                    joins: [
                        Some(Join::ChainEnd {
                            piece: 60,
                            chain: 0,
                        }),
                        None,
                    ],
                }),
                r#"{"build-track-path":{"joins":[{"chain-end":{"chain":0,"piece":60}},null],"points":[[1.0,2.0],[3.0,4.0]]}}"#,
            ),
            (
                SessionOrder::AssignSchedule {
                    train: 1,
                    stops: vec![0, 1],
                    dwell_ticks: 5,
                },
                r#"{"assign-schedule":{"dwell_ticks":5,"stops":[0,1],"train":1}}"#,
            ),
            (
                SessionOrder::BuyTrain {
                    locomotive: "PlanetL".to_string(),
                    cars: vec!["Flatbed".to_string(), "Boxcar".to_string()],
                },
                r#"{"buy-train":{"cars":["Flatbed","Boxcar"],"locomotive":"PlanetL"}}"#,
            ),
            (SessionOrder::RemoveLastBuild, r#"{"remove-last-build":{}}"#),
            (
                SessionOrder::TakeDownTrack {
                    stretches: vec![Stretch {
                        path: 2,
                        from: 4,
                        to: 9,
                    }],
                },
                r#"{"take-down-track":{"stretches":[[2,4,9]]}}"#,
            ),
            (
                SessionOrder::DoubleTrack {
                    stretches: vec![Stretch {
                        path: 2,
                        from: 4,
                        to: 9,
                    }],
                },
                r#"{"double-track":{"stretches":[[2,4,9]]}}"#,
            ),
            (
                SessionOrder::Electrify {
                    stretches: vec![Stretch {
                        path: 2,
                        from: 4,
                        to: 9,
                    }],
                },
                r#"{"electrify":{"stretches":[[2,4,9]]}}"#,
            ),
            (
                SessionOrder::LayTrack {
                    path: BuildTrackPath {
                        points: vec![[1.5, -2.0], [3.0, 4.25]],
                        joins: [None, None],
                    },
                    laying: Laying {
                        valleys: Tunnels::Common,
                        ..Laying::default()
                    },
                },
                concat!(
                    r#"{"lay-track":{"bridge":"wood","double":false,"#,
                    r#""joins":[null,null],"overpasses":false,"#,
                    r#""points":[[1.5,-2.0],[3.0,4.25]],"tunnels":"never","valleys":"common"}}"#
                ),
            ),
            (
                SessionOrder::LayTrack {
                    path: BuildTrackPath {
                        points: vec![[1.5, -2.0], [3.0, 4.25]],
                        joins: [None, None],
                    },
                    laying: Laying {
                        electric: true,
                        ..Laying::default()
                    },
                },
                concat!(
                    r#"{"lay-track":{"bridge":"wood","double":false,"electric":true,"#,
                    r#""joins":[null,null],"overpasses":false,"#,
                    r#""points":[[1.5,-2.0],[3.0,4.25]],"tunnels":"never"}}"#
                ),
            ),
            (
                SessionOrder::LayTrack {
                    path: BuildTrackPath {
                        points: vec![[1.5, -2.0], [3.0, 4.25]],
                        joins: [None, Some(Join::Branch { path: 2 })],
                    },
                    laying: Laying {
                        double: true,
                        bridge: BridgeChoice::Steel,
                        tunnels: Tunnels::Average,
                        valleys: Tunnels::Never,
                        overpasses: true,
                        electric: false,
                        rivers: false,
                    },
                },
                r#"{"lay-track":{"bridge":"steel","double":true,"joins":[null,{"branch":{"path":2}}],"overpasses":true,"points":[[1.5,-2.0],[3.0,4.25]],"tunnels":"average"}}"#,
            ),
            (
                SessionOrder::TakeDownStation { station: 7 },
                r#"{"take-down-station":{"station":7}}"#,
            ),
            (
                SessionOrder::TakeDownService { building: 3 },
                r#"{"take-down-service":{"building":3}}"#,
            ),
            (
                SessionOrder::RetireTrain { train: 2 },
                r#"{"retire-train":{"train":2}}"#,
            ),
            (
                SessionOrder::ReplaceLocomotive {
                    train: 2,
                    locomotive: "Planet Loco".to_string(),
                },
                r#"{"replace-locomotive":{"locomotive":"Planet Loco","train":2}}"#,
            ),
            (
                SessionOrder::ChooseCargo {
                    train: 2,
                    station: Some(1_000_000),
                    cargo: CargoChoice::Named(vec!["Meat".to_string()]),
                },
                r#"{"choose-cargo":{"cargo":["Meat"],"station":1000000,"train":2}}"#,
            ),
            (
                SessionOrder::ChooseCargo {
                    train: 2,
                    station: Some(1_000_000),
                    cargo: CargoChoice::Cars(vec![
                        CarChoice::One("Oil".to_string()),
                        CarChoice::Any,
                        CarChoice::Goods,
                        CarChoice::Express,
                    ]),
                },
                concat!(
                    r#"{"choose-cargo":{"cargo":{"cars":["Oil","any","goods","express"]},"#,
                    r#""station":1000000,"train":2}}"#
                ),
            ),
            (
                SessionOrder::ChooseCargo {
                    train: 2,
                    station: None,
                    cargo: CargoChoice::AsItComes,
                },
                r#"{"choose-cargo":{"cargo":"any","station":null,"train":2}}"#,
            ),
            (
                SessionOrder::WaitForCars {
                    train: 2,
                    station: Some(1_000_000),
                    cars: 3,
                },
                r#"{"wait-for-cars":{"cars":3,"station":1000000,"train":2}}"#,
            ),
            (
                SessionOrder::TakeCars {
                    train: 2,
                    station: Some(1_000_000),
                    cars: 0,
                },
                r#"{"take-cars":{"cars":0,"station":1000000,"train":2}}"#,
            ),
            (
                SessionOrder::AddCars {
                    train: 2,
                    station: None,
                    extras: Extras {
                        caboose: true,
                        dining: false,
                    },
                },
                r#"{"add-cars":{"caboose":true,"dining":false,"station":null,"train":2}}"#,
            ),
            (
                SessionOrder::SetPriority {
                    train: 2,
                    priority: Priority::High,
                },
                r#"{"set-priority":{"priority":"high","train":2}}"#,
            ),
            (
                SessionOrder::SetSandbox(Sandbox {
                    any_locomotive: false,
                    breakdowns: true,
                    no_growth: false,
                }),
                r#"{"set-sandbox":{"any_locomotive":false,"breakdowns":true,"no_growth":false}}"#,
            ),
            (
                SessionOrder::HeadFor { train: 2, stop: 1 },
                r#"{"head-for":{"stop":1,"train":2}}"#,
            ),
            (
                SessionOrder::FoundCompany {
                    own: 80_000,
                    outside: 420_000,
                    name: "Grand Northern".to_string(),
                    emblem: 3,
                },
                r#"{"found-company":{"emblem":3,"name":"Grand Northern","outside":420000,"own":80000}}"#,
            ),
            (
                SessionOrder::NameStation {
                    station: 1_000_000,
                    name: "Main".to_string(),
                },
                r#"{"name-station":{"name":"Main","station":1000000}}"#,
            ),
            (
                SessionOrder::BuyAccess { territory: 2 },
                r#"{"buy-access":{"territory":2}}"#,
            ),
            (SessionOrder::Deal(Deal::IssueBond), r#"{"issue-bond":{}}"#),
            (
                SessionOrder::Deal(Deal::BuySharesOf {
                    company: 2,
                    shares: 1_000,
                }),
                r#"{"buy-shares-of":{"company":2,"shares":1000}}"#,
            ),
            (
                SessionOrder::Deal(Deal::OfferMerger {
                    company: 3,
                    price: 71,
                }),
                r#"{"offer-merger":{"company":3,"price":71}}"#,
            ),
            (
                SessionOrder::Deal(Deal::BuyRailway { company: 4 }),
                r#"{"buy-railway":{"company":4}}"#,
            ),
            (
                SessionOrder::Deal(Deal::TakeOver { company: 5 }),
                r#"{"take-over":{"company":5}}"#,
            ),
            (
                SessionOrder::Deal(Deal::RepayBond(3)),
                r#"{"repay-bond":{"bond":3}}"#,
            ),
            (
                SessionOrder::Deal(Deal::SetDividend(125)),
                r#"{"set-dividend":{"cents":125}}"#,
            ),
            (
                SessionOrder::Deal(Deal::BuyShares(2_000)),
                r#"{"buy-shares":{"shares":2000}}"#,
            ),
            (
                SessionOrder::BuyIndustry { works: 41 },
                r#"{"buy-industry":{"works":41}}"#,
            ),
            (
                SessionOrder::SellIndustry { works: 41 },
                r#"{"sell-industry":{"works":41}}"#,
            ),
            (
                SessionOrder::UpgradeIndustry { works: 41 },
                r#"{"upgrade-industry":{"works":41}}"#,
            ),
            (
                SessionOrder::AnswerChoice {
                    event: 5,
                    answer: 2,
                },
                r#"{"answer-choice":{"answer":2,"event":5}}"#,
            ),
            (
                SessionOrder::BuildIndustry {
                    kind: "FarmCattle".to_string(),
                    at: [10.0, 20.5],
                    heading: 0.0,
                },
                r#"{"build-industry":{"at":[10.0,20.5],"heading":0.0,"kind":"FarmCattle"}}"#,
            ),
            (
                SessionOrder::SetHorizon { months: None },
                r#"{"set-horizon":{"months":null}}"#,
            ),
        ];
        for (order, text) in pinned {
            assert_eq!(serde_json::to_string(&order_json(&order)).unwrap(), text);
            let read = order_argument(text).unwrap_or_else(|error| panic!("{text}: {error}"));
            assert_eq!(read.canonical(), order.canonical(), "{text}");
        }
    }
}
