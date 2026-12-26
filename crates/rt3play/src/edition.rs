//! The installation profiles as the window speaks of them, and what the
//! community patch adds beside the game's own archives (#458,
//! `docs/compatibility-profiles.md`).

use std::path::{Path, PathBuf};

use rt3_kit::pk4::Pk4Archive;
use rt3_kit::profile::Profile;

/// The profile's name for the player.
pub fn name(profile: Profile) -> &'static str {
    match profile {
        Profile::Vanilla105 => "RT3 1.05",
        Profile::Community106 => "RT3 1.06",
        Profile::Community106Full => "RT3 1.06 full",
    }
}

/// What it is, in a few words.
pub fn about(profile: Profile) -> &'static str {
    match profile {
        Profile::Vanilla105 => "the original game",
        Profile::Community106 => "the community patch",
        Profile::Community106Full => "the patch with all it adds",
    }
}

/// What a player of 1.06 has to know of a game until all its rules are here (#455).
/// `community` is the version of 1.06's own rules the game is played by.
pub fn caution(profile: Profile, community: Option<u32>) -> Option<&'static str> {
    (profile != Profile::Vanilla105).then_some(match community {
        Some(1) => "Two of 1.06's rules apply here, else those of 1.05.",
        Some(2) => "Four of 1.06's rules apply here, else those of 1.05.",
        Some(3) => "Five of 1.06's rules apply here, else those of 1.05.",
        Some(4) => "Six of 1.06's rules apply here, else those of 1.05.",
        Some(_) => "Seven of 1.06's rules apply here, else those of 1.05.",
        None => "This game plays the data of 1.06 by the rules of 1.05.",
    })
}

/// The same before a game is chosen: new games have the rules, *Go West!* and games
/// kept earlier have not.
pub fn outlook(profile: Profile) -> Option<&'static str> {
    (profile != Profile::Vanilla105).then_some(
        "New games but Go West! have seven of 1.06's rules; the others are those of 1.05.",
    )
}

/// The next one, around.
pub fn next(profile: Profile) -> Profile {
    let place = Profile::ALL.iter().position(|one| *one == profile);
    Profile::ALL[(place.unwrap_or(0) + 1) % Profile::ALL.len()]
}

/// The folders whose files the original takes after its own, in its order.
const ADDED: [&str; 2] = ["PopTopExtraContent", "UserExtraContent"];

fn files(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut files: Vec<PathBuf> = entries.map(|entry| entry.path()).collect();
    files.sort_by_key(|path| {
        path.file_name()
            .map(|name| name.to_string_lossy().to_ascii_lowercase())
    });
    files
}

/// The archives that were added, in the order they are searched: after every
/// archive of the game's own. Vanilla has none.
pub(crate) fn added_archives(root: &Path) -> Vec<Pk4Archive> {
    let folders = ADDED.iter().map(|folder| root.join("Data").join(folder));
    let files = folders.flat_map(|folder| files(&folder));
    files
        .filter(|path| {
            path.extension()
                .is_some_and(|ending| ending.eq_ignore_ascii_case("pk4"))
        })
        .filter_map(|path| Pk4Archive::open(&path).ok())
        .collect()
}

/// A loose file that was added: the original takes it in place of any packed
/// one of its name, and the later folder's before the earlier's.
pub(crate) fn added_file(root: &Path, name: &str) -> Option<Vec<u8>> {
    let folders = ADDED.iter().rev();
    let mut files = folders.flat_map(|folder| files(&root.join("Data").join(folder)));
    let found = files.find(|path| {
        path.file_name()
            .is_some_and(|file| file.to_string_lossy().eq_ignore_ascii_case(name))
    })?;
    std::fs::read(found).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A newer version of 1.06's rules has to be counted here: A to G are seven.
    #[test]
    fn the_newest_rules_are_counted() {
        assert_eq!(engine::session::COMMUNITY_VERSION, 5);
        let told = |version| caution(Profile::Community106, Some(version)).expect("words");
        assert!(told(4).starts_with("Six of") && told(5).starts_with("Seven of"));
        assert!(outlook(Profile::Community106).is_some_and(|words| words.contains("seven of")));
    }
}
