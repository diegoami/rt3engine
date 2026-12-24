//! What a file of an installation is, by where it sits.
//!
//! The installation's evidence counts what the game ships. A user's saves,
//! screenshots and logs, and this project's own programs beside the game
//! ([`tools/play.cmd`] puts them there) are left out of it, so that the
//! evidence describes the installation and not the machine it lies on.
//!
//! The classes and their rules are those of `tools/install-audit.py`, and
//! both are held to one list of examples,
//! `tests/fixtures/install-classes.txt`: a change to a rule here is a change
//! there. A path is taken from the installation root with `/` separators,
//! whatever the platform writes.
//!
//! [`tools/play.cmd`]: https://github.com/diegoami/rt3engine/blob/main/tools/play.cmd

/// A file of an installation, by where it sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    /// The game's programs and the libraries they load.
    Executable,
    /// Settings and text the game reads when it runs.
    Configuration,
    /// Shipped scenario files.
    Map,
    /// Art, sound, models, typed data: what the game draws and reads.
    Resource,
    /// What an installer left beside the game: its own folder, the files it
    /// replaced, a kept copy of an older executable.
    PatchArtefact,
    /// Uninstaller, manual, redistributables, vendor extras.
    InstallerSupport,
    /// This project's own programs, copied into the game folder.
    ProjectTooling,
    /// What playing produces: saves, screenshots, logs.
    UserGenerated,
    /// No rule places it.
    Unclassified,
}

impl Class {
    /// The name the tools and the artifacts use.
    pub fn name(self) -> &'static str {
        match self {
            Class::Executable => "executable",
            Class::Configuration => "configuration",
            Class::Map => "map",
            Class::Resource => "resource",
            Class::PatchArtefact => "patch-artefact",
            Class::InstallerSupport => "installer-support",
            Class::ProjectTooling => "project-tooling",
            Class::UserGenerated => "user-generated",
            Class::Unclassified => "unclassified",
        }
    }

    /// Whether the installation's inventory counts it: everything but the
    /// user's files and this project's own.
    pub fn is_counted(self) -> bool {
        !matches!(self, Class::ProjectTooling | Class::UserGenerated)
    }

    /// Whether the game reads it when it runs: the four classes whose bytes
    /// decide what a session holds.
    pub fn is_game_data(self) -> bool {
        matches!(
            self,
            Class::Executable | Class::Configuration | Class::Map | Class::Resource
        )
    }
}

/// The class of the file at `path`, taken from the installation root with `/`
/// separators. The first rule that matches wins.
pub fn classify(path: &str) -> Class {
    if is_project_tooling(path) {
        Class::ProjectTooling
    } else if is_patch_artefact(path) {
        Class::PatchArtefact
    } else if under_download_folder(path) {
        Class::InstallerSupport
    } else if is_user_generated(path) {
        Class::UserGenerated
    } else if is_executable(path) {
        Class::Executable
    } else if is_configuration(path) {
        Class::Configuration
    } else if path.starts_with("maps/") {
        Class::Map
    } else if is_installer_support(path) {
        Class::InstallerSupport
    } else if is_resource(path) {
        Class::Resource
    } else {
        Class::Unclassified
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn is_project_tooling(path: &str) -> bool {
    matches!(file_name(path), "rt3ctl.exe" | "rt3play.exe" | "play.cmd")
}

fn is_patch_artefact(path: &str) -> bool {
    path.starts_with("Patches/")
        || path.starts_with("backup/")
        || path.starts_with("RT3.exe.")
        || (!path.contains('/') && numbered_uninstaller(path))
}

/// `uninst` and at least one digit, then `.exe`: the community patch's own
/// uninstaller, whatever number it carries.
fn numbered_uninstaller(path: &str) -> bool {
    match path
        .strip_prefix("uninst")
        .and_then(|rest| rest.strip_suffix(".exe"))
    {
        Some(digits) => !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    }
}

/// A file under a folder the browser's download left, named by its date:
/// the prefix, anything but a separator, then a separator.
fn under_download_folder(path: &str) -> bool {
    path.strip_prefix("drive-download-")
        .is_some_and(|rest| rest.contains('/'))
}

fn is_user_generated(path: &str) -> bool {
    path.starts_with("Saved Games/")
        || path.starts_with("Screenshots/")
        || path.starts_with("Data/Saved Games/")
        || path.starts_with("Data/Screenshots/")
        || path.ends_with(".log")
        || path == "goglog.ini"
}

fn is_executable(path: &str) -> bool {
    !path.contains('/') && (path == "RT3.exe" || path == "CPUInfo.exe" || path.ends_with(".dll"))
}

fn is_configuration(path: &str) -> bool {
    path.starts_with("Data/Configuration/")
        || path.starts_with("Data/Language/")
        || path.starts_with("Data/Shaders/")
        || path.starts_with("HotKeys/")
}

fn is_installer_support(path: &str) -> bool {
    ["__redist/", "__support/", "Support/", "_Extras/"]
        .iter()
        .any(|prefix| path.starts_with(prefix))
        || path.starts_with("unins000.")
        || matches!(
            path,
            "Support.ico" | "webcache.zip" | "manual.pdf" | "Readme.rtf" | "History.rtf"
        )
        || path.ends_with(".lnk")
        || path.starts_with("goggame")
}

fn is_resource(path: &str) -> bool {
    path.starts_with("Data/")
        || path.starts_with("UserSkinningTools/")
        || path.starts_with("Movies/")
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLES: &str = include_str!("../tests/fixtures/install-classes.txt");

    #[test]
    fn every_example_of_the_shared_list_takes_its_class() {
        let mut checked = 0;
        for line in EXAMPLES
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
        {
            let (class, path) = line.split_once('\t').expect("class, a tab, a path");
            let expected = match class {
                "executable" => Class::Executable,
                "configuration" => Class::Configuration,
                "map" => Class::Map,
                "resource" => Class::Resource,
                "patch-artefact" => Class::PatchArtefact,
                "installer-support" => Class::InstallerSupport,
                "project-tooling" => Class::ProjectTooling,
                "user-generated" => Class::UserGenerated,
                "unclassified" => Class::Unclassified,
                other => panic!("no class named {other}"),
            };
            assert_eq!(classify(path), expected, "{path}");
            assert_eq!(expected.name(), class);
            checked += 1;
        }
        assert!(checked >= 71, "the list lost examples: {checked}");
    }

    #[test]
    fn only_the_user_s_files_and_this_project_s_programs_are_left_out() {
        for class in [
            Class::Executable,
            Class::Configuration,
            Class::Map,
            Class::Resource,
            Class::PatchArtefact,
            Class::InstallerSupport,
            Class::Unclassified,
        ] {
            assert!(class.is_counted(), "{}", class.name());
        }
        assert!(!Class::ProjectTooling.is_counted());
        assert!(!Class::UserGenerated.is_counted());
        for class in [
            Class::Executable,
            Class::Configuration,
            Class::Map,
            Class::Resource,
        ] {
            assert!(class.is_game_data(), "{}", class.name());
        }
        for class in [
            Class::PatchArtefact,
            Class::InstallerSupport,
            Class::ProjectTooling,
            Class::UserGenerated,
            Class::Unclassified,
        ] {
            assert!(!class.is_game_data(), "{}", class.name());
        }
    }

    #[test]
    fn separators_are_the_installation_s_not_the_platform_s() {
        // The caller hands over `/`; a Windows separator is no separator here.
        assert_eq!(classify("Saved Games/a.gms"), Class::UserGenerated);
        assert_eq!(classify("Saved Games\\a.gms"), Class::Unclassified);
        assert_eq!(classify(""), Class::Unclassified);
        assert_eq!(classify("play.cmd"), Class::ProjectTooling);
        assert_eq!(classify("x/play.cmd.bak"), Class::Unclassified);
    }
}
