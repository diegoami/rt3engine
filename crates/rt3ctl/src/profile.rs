//! `--profile`: which installation profile a command runs under, and the data
//! it then reads (#457, `docs/compatibility-profiles.md`).
//!
//! The option is taken before a command parses its own. A named profile's root
//! is checked by the one resolver, and its typed data read once. A run that
//! names none is a vanilla run and reads its folder as it always did; it is
//! only refused where that folder is known to be another profile's.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use engine::freight::Loaded;
use engine::site::Extents;
use engine::world::{self, World, WorldError};
use rt3_kit::catalogue::{Catalogue, Family};
use rt3_kit::profile::{
    Identity, Installation, Problem, Profile, Request, Resolver, Rules, SCHEME,
};
use rt3_kit::save::SaveGame;
use rt3_kit::typed::{scan_family, CarType, CargoType, FamilyScan, Locomotive};
use serde_json::{json, Value};

/// Which profile a run plays, and what tells installations apart. The default
/// names none: a run of vanilla 1.05 (decision 0008).
#[derive(Debug, Clone, Default)]
pub struct Choice {
    pub profile: Option<Profile>,
    pub resolver: Resolver,
}

/// Why a command got no installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoInstallation {
    pub message: String,
    /// The folder is of another profile than the run.
    pub mismatch: bool,
    /// None was named, which is a mistake in the command line.
    pub usage: bool,
}

impl NoInstallation {
    fn new(message: String) -> NoInstallation {
        NoInstallation {
            message,
            mismatch: false,
            usage: false,
        }
    }

    pub fn exit_code(&self) -> u8 {
        if self.usage {
            2
        } else {
            1
        }
    }
}

impl Choice {
    pub fn of(profile: Profile) -> Choice {
        Choice {
            profile: Some(profile),
            ..Choice::default()
        }
    }

    /// Takes `--profile <id>` out of a command line, wherever it stands.
    pub fn take(args: &mut Vec<String>) -> Result<Choice, String> {
        let mut choice = Choice::default();
        while let Some(at) = args.iter().position(|arg| arg == "--profile") {
            args.remove(at);
            let value = args.get(at).filter(|value| !value.starts_with("--"));
            if value.is_none() {
                let names = Profile::ALL.map(Profile::id).join(", ");
                return Err(format!("--profile needs a value: {names}"));
            }
            let named: Profile = args
                .remove(at)
                .parse()
                .map_err(|unknown: rt3_kit::profile::UnknownProfile| unknown.to_string())?;
            if choice.profile.replace(named).is_some() {
                return Err("--profile is given twice".to_string());
            }
        }
        Ok(choice)
    }

    /// The run's installation, read and compared with its profile.
    pub fn installation(&self, path: Option<&Path>) -> Result<Installation, NoInstallation> {
        let request = Request {
            profile: Some(self.profile.unwrap_or_default()),
            path: path.map(Path::to_path_buf),
            remembered: None,
        };
        let found = (self.resolver).resolve(&request, |name| std::env::var_os(name));
        found.map_err(|refusal| {
            let mut failure = NoInstallation::new(refusal.to_string());
            failure.usage = matches!(refusal.problem, Problem::NoRoot { .. });
            failure.mismatch = matches!(
                refusal.problem,
                Problem::OtherProfile { .. } | Problem::Mixed { .. } | Problem::Unrecorded { .. }
            );
            if let Problem::OtherProfile { found } = refusal.problem {
                failure
                    .message
                    .push_str(&format!(". The option for it is --profile {found}"));
            }
            failure
        })
    }

    /// The installation a world is made from. With a profile named it is the
    /// checked one, and standard error says which. With none it is the run's
    /// folder, unless that is known to be another profile's.
    pub fn open(&self, path: Option<PathBuf>) -> Result<Source, NoInstallation> {
        if self.profile.is_some() {
            let source = Source::checked(self.installation(path.as_deref())?)?;
            source.announce(None);
            return Ok(source);
        }
        self.refuse_another(path.as_deref())?;
        let root = crate::install_root(path).ok_or_else(|| NoInstallation {
            usage: true,
            ..NoInstallation::new("no installation root: pass --path or set RT3_HOME".to_string())
        })?;
        Ok(Source::plain(root))
    }

    /// Refuses a run that names no profile on a folder recognised as another
    /// profile's, or as a mixture. Anything else goes on as it always did: a
    /// part of an installation, an edited one, none at all.
    pub fn refuse_another(&self, path: Option<&Path>) -> Result<(), NoInstallation> {
        match self.installation(path) {
            Err(failure) if failure.mismatch => Err(failure),
            _ => Ok(()),
        }
    }

    /// The folder of a command that only lists files. With no profile named it
    /// is not looked at, so that a folder the resolver refuses can be listed.
    pub fn listed(&self, path: Option<PathBuf>) -> Result<Option<PathBuf>, NoInstallation> {
        if self.profile.is_none() {
            return Ok(path);
        }
        let installation = self.installation(path.as_deref())?;
        eprintln!("rt3ctl: {}", installation.identity());
        Ok(Some(installation.root().to_path_buf()))
    }
}

/// The identity as files and reports have it: no path.
pub fn identity_json(profile: Profile, content: &str) -> Value {
    json!({
        "content": content,
        "id": profile.id(),
        "rules": profile.rules().id(),
    })
}

/// The content as it is written down: its scheme and its fingerprint.
pub fn content_text(identity: Identity) -> String {
    format!("{SCHEME}:{}", identity.fingerprint())
}

/// The same in a report, which also says whose rules the run applied: those of 1.05, and
/// with `community` that version of 1.06's own beside them (#455).
pub fn report_json(profile: Profile, content: &str, community: Option<u32>) -> Value {
    let mut value = identity_json(profile, content);
    let base = Rules::V105.id();
    value["rules_applied"] = match community {
        Some(version) => json!(format!("{base}, community {version}")),
        None => json!(base),
    };
    value
}

/// An installation's folder and, in a run that names its profile, the typed
/// data that was read of it once.
#[derive(Debug, Clone)]
pub struct Source {
    root: PathBuf,
    checked: Option<Arc<Checked>>,
}

#[derive(Debug)]
struct Checked {
    installation: Installation,
    catalogue: Catalogue,
}

/// A family in the order a folder is scanned in, by the bytes of the names,
/// which the catalogue's order is not. Positions and digests rest on it.
fn as_scanned<T: Clone>(family: &Family<T>) -> FamilyScan<T> {
    let mut records = family.clone();
    records.sort_by(|(a, _), (b, _)| a.cmp(b));
    FamilyScan {
        records,
        failures: Vec::new(),
    }
}

impl Source {
    /// A folder nobody looked at.
    pub fn plain(root: PathBuf) -> Source {
        Source {
            root,
            checked: None,
        }
    }

    /// A resolved installation, whose data has to fit together.
    pub fn checked(installation: Installation) -> Result<Source, NoInstallation> {
        let catalogue = Catalogue::of(&installation)
            .map_err(|refused| NoInstallation::new(refused.to_string()))?;
        Ok(Source {
            root: installation.root().to_path_buf(),
            checked: Some(Arc::new(Checked {
                installation,
                catalogue,
            })),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn catalogue(&self) -> Option<&Catalogue> {
        self.checked.as_ref().map(|checked| &checked.catalogue)
    }

    pub fn identity(&self) -> Option<Identity> {
        let checked = self.checked.as_ref();
        checked.map(|checked| checked.installation.identity())
    }

    /// What a report says of the run; none where no profile was named.
    pub fn report(&self) -> Option<Value> {
        let identity = self.identity()?;
        Some(report_json(
            identity.profile(),
            &content_text(identity),
            None,
        ))
    }

    /// Says on standard error what is played, and by which rules: `community` is the
    /// version of 1.06's own.
    pub fn announce(&self, community: Option<u32>) {
        let Some(checked) = &self.checked else {
            return;
        };
        let installation = &checked.installation;
        eprintln!("rt3ctl: {}", installation.identity());
        if installation.identity().rules() != Rules::V105 {
            eprintln!(
                "rt3ctl: note: {}",
                match community {
                    Some(1) =>
                        "two of the rules that are 1.06's own are applied: a station's price is \
                         not held to where its cargo went, and goods that lose cost the company \
                         money. All others are those of 1.05",
                    Some(2) =>
                        "four of the rules that are 1.06's own are applied: a station's price is \
                         not held to where its cargo went, goods that lose cost the company \
                         money, what an event sets for a time goes back to what it was, and an \
                         economy set below nothing is a depression. All others are those of 1.05",
                    Some(3) =>
                        "five of the rules that are 1.06's own are applied: a station's price is \
                         not held to where its cargo went, goods that lose cost the company \
                         money, what an event sets for a time goes back to what it was, an \
                         economy set below nothing is a depression, and another company's train \
                         waits for a car at its first stop. All others are those of 1.05",
                    Some(4) =>
                        "six of the rules that are 1.06's own are applied: a station's price is \
                         not held to where its cargo went, goods that lose cost the company \
                         money, what an event sets for a time goes back to what it was, an \
                         economy set below nothing is a depression, another company's train \
                         waits for a car at its first stop, and a train told to take one cargo \
                         alone takes it at a loss too. All others are those of 1.05",
                    Some(_) =>
                        "this game uses 1.06 rules for station prices, loss-making freight, \
                         temporary events, depression, rival loading, named-cargo loading, \
                         and monthly rival industry looks. Other rules follow 1.05",
                    None =>
                        "the rules that are 1.06's own are not applied here; this data is played \
                         by those of 1.05",
                }
            );
        }
        if !installation.altered().is_empty() {
            let folders: Vec<&str> = (installation.altered().iter())
                .map(|part| part.folder())
                .collect();
            eprintln!(
                "rt3ctl: note: this {} installation is not as recorded in {}",
                installation.profile(),
                folders.join(", ")
            );
        }
    }

    /// Refuses a save that names what the installation does not have. Only a
    /// run that names its profile asks.
    pub fn refuse_strange(&self, save: &SaveGame, bytes: &[u8], label: &str) -> Result<(), String> {
        let Some(checked) = &self.checked else {
            return Ok(());
        };
        let unknown = rt3_kit::formats::unknown_to(&checked.catalogue, save, bytes);
        if unknown.is_empty() {
            return Ok(());
        }
        let names: Vec<String> = unknown.iter().map(ToString::to_string).collect();
        Err(format!(
            "{label} names what the {} installation does not have: {}. It is a save of another \
             installation",
            checked.installation.profile(),
            names.join(", ")
        ))
    }

    /// The rules whose maps are played: 1.05's where no profile was named.
    pub fn rules(&self) -> Rules {
        let checked = self.checked.as_ref();
        checked.map_or(Rules::V105, |known| known.installation.profile().rules())
    }

    pub fn world(&self, map: &Path) -> Result<World, WorldError> {
        match self.catalogue() {
            None => world::load(map, &self.root),
            Some(catalogue) => {
                let mut world = world::load_map_by(self.rules(), map)?;
                world.cargo = world::cargo_of(catalogue);
                Ok(world)
            }
        }
    }

    pub fn cargo(&self) -> Result<Vec<CargoType>, WorldError> {
        match self.catalogue() {
            None => world::load_cargo(&self.root),
            Some(catalogue) => Ok(world::cargo_of(catalogue)),
        }
    }

    pub fn freight(&self, map: &Path) -> Result<Loaded, WorldError> {
        match self.catalogue() {
            None => engine::freight::load(map, &self.root),
            Some(catalogue) => engine::freight::load_with(self.rules(), map, catalogue),
        }
    }

    pub fn extents(&self) -> Extents {
        match self.catalogue() {
            None => Extents::load(&self.root),
            Some(catalogue) => Extents::from_building_types(&catalogue.buildings),
        }
    }

    pub fn locomotives(&self) -> FamilyScan<Locomotive> {
        match self.catalogue() {
            None => scan_family(&self.engine_types(), "lco", Locomotive::parse),
            Some(catalogue) => as_scanned(&catalogue.locomotives),
        }
    }

    pub fn cars(&self) -> FamilyScan<CarType> {
        match self.catalogue() {
            None => scan_family(&self.engine_types(), "car", CarType::parse),
            Some(catalogue) => as_scanned(&catalogue.vehicles),
        }
    }

    fn engine_types(&self) -> PathBuf {
        self.root.join("Data/EngineTypes")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take(text: &str) -> Result<(Option<Profile>, String), String> {
        let mut args: Vec<String> = text.split_whitespace().map(str::to_owned).collect();
        let choice = Choice::take(&mut args)?;
        Ok((choice.profile, args.join(" ")))
    }

    #[test]
    fn the_option_is_taken_wherever_it_stands() {
        let full = Some(Profile::Community106Full);
        for text in [
            "--profile community-106-full sim run X --json",
            "sim --profile community-106-full run X --json",
            "sim run X --json --profile community-106-full",
        ] {
            assert_eq!(take(text), Ok((full, "sim run X --json".to_owned())));
        }
        assert_eq!(take("sim run X"), Ok((None, "sim run X".to_owned())));
        let error = |text: &str| take(text).expect_err("refused");
        assert!(error("sim run --profile").contains("needs a value: vanilla-105"));
        assert!(error("sim --profile --json").contains("needs a value"));
        assert!(error("--profile vanilla-105 x --profile vanilla-105").contains("twice"));
        let unknown = error("sim run X --profile 1.06");
        assert!(unknown.contains("vanilla-105, community-106, community-106-full"));
    }
}
