//! The words spoken for the maps of the original's campaign (`docs/evidence/sound-v1.md`):
//! before the game, after it was won, and after it was lost.

use std::path::{Path, PathBuf};

/// The campaign's maps in its order (`0x00621cf0`), by which the files are numbered.
const MAPS: [&str; 16] = [
    "Go West!",
    "Germantown",
    "Central Pacific",
    "Texas Tea",
    "War Effort",
    "State of Germany",
    "Britain",
    "Crossing the Alps",
    "Third Republic",
    "Orient Express",
    "Argentina Opens Up",
    "Rhodes Unfinished",
    "Japan Trembles",
    "Greenland Growing",
    "Dutchlantis",
    "California Island",
];
/// The words after a game that was lost, one of four (`0x00621de4`).
const LOST: [&str; 4] = ["045 Lose_a", "045 Lose_b", "045 Lose_c", "045 Lose_d"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    Begins,
    Won,
    Lost,
}

/// What a game has to say: its map, whether nothing was done in it yet, and how it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Story {
    pub map: String,
    pub fresh: bool,
    pub ended: Option<Moment>,
}

/// Remembers what was told of a game.
#[derive(Debug, Clone, Default)]
pub struct Teller {
    seen: Option<Option<Moment>>,
}

impl Teller {
    /// What there is to say now. A game that is opened again says nothing of its past.
    pub fn next(&mut self, story: &Story) -> Option<Moment> {
        let before = self.seen.replace(story.ended);
        match before {
            None => (story.fresh && story.ended.is_none()).then_some(Moment::Begins),
            Some(before) => story.ended.filter(|_| before.is_none()),
        }
    }
}

/// The file with the words, in an installation; `None` for a map that has none.
pub fn file(
    root: &Path,
    map: &str,
    moment: Moment,
    chance: &mut dyn FnMut(usize) -> usize,
) -> Option<PathBuf> {
    let number = 1 + MAPS.iter().position(|one| one.eq_ignore_ascii_case(map))?;
    let folder = root.join("Data").join("Voice");
    let ending = match moment {
        Moment::Begins => "_a.mp3",
        Moment::Won => "_b.mp3",
        Moment::Lost => {
            let file = folder.join(format!("{}.mp3", LOST[chance(LOST.len()) % LOST.len()]));
            return file.is_file().then_some(file);
        }
    };
    let number = format!("{number:03} ");
    let mut files = std::fs::read_dir(folder).ok()?.flatten();
    let found = files.find(|file| {
        let name = file.file_name().to_string_lossy().to_ascii_lowercase();
        name.starts_with(&number) && name.ends_with(ending)
    });
    found.map(|file| file.path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_tells_its_beginning_and_its_end_once() {
        let story = |fresh, ended| Story {
            map: MAPS[0].to_string(),
            fresh,
            ended,
        };
        let mut teller = Teller::default();
        assert_eq!(teller.next(&story(true, None)), Some(Moment::Begins));
        assert_eq!(teller.next(&story(true, None)), None);
        assert_eq!(teller.next(&story(false, None)), None);
        let won = story(false, Some(Moment::Won));
        assert_eq!(teller.next(&won), Some(Moment::Won));
        assert_eq!(teller.next(&won), None);
        assert_eq!(Teller::default().next(&won), None, "opened again");
        assert_eq!(Teller::default().next(&story(false, None)), None);
    }

    #[test]
    fn every_map_of_the_campaign_has_its_words() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the spoken words");
            return;
        };
        let home = Path::new(&home);
        let mut first = |_: usize| 0;
        for map in MAPS {
            for moment in [Moment::Begins, Moment::Won, Moment::Lost] {
                assert!(file(home, map, moment, &mut first).is_some(), "{map}");
            }
        }
        let west = file(home, "Go West!", Moment::Begins, &mut first).expect("one");
        assert!(west.ends_with("001 Go_West_a.mp3"), "{west:?}");
        assert_eq!(file(home, "Italy", Moment::Begins, &mut first), None);
    }
}
