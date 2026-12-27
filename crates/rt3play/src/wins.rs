//! The page of the launcher with the recorded games that lie beside the program, to be watched
//! with two clicks and nothing typed (#673).

use std::path::PathBuf;

use rt3_kit::profile::Profile;
use rt3ctl::share::{self, Found};

use crate::edition;

/// How many games the page shows at once.
pub(crate) const ROWS: usize = 12;

/// The page while it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wins {
    found: Vec<Found>,
    chosen: usize,
    first: usize,
}

impl Wins {
    /// Looks for them where the program is and where it was started, and where the player's
    /// games are kept.
    pub(crate) fn look(shelf: Option<PathBuf>) -> Wins {
        let program = std::env::current_exe().ok();
        let program = program.and_then(|file| Some(file.parent()?.to_path_buf()));
        let mut places: Vec<PathBuf> = program.into_iter().collect();
        places.extend(std::env::current_dir().ok());
        places.extend(shelf);
        Wins {
            found: share::find(&places),
            chosen: 0,
            first: 0,
        }
    }

    pub fn found(&self) -> &[Found] {
        &self.found
    }

    pub fn chosen(&self) -> Option<&Found> {
        self.found.get(self.chosen)
    }

    pub(crate) fn is_chosen(&self, index: usize) -> bool {
        self.chosen == index
    }

    pub(crate) fn choose(&mut self, index: usize) {
        self.chosen = index;
    }

    /// The games of the page that shows, by their places in the list.
    pub(crate) fn shown(&self) -> impl Iterator<Item = (usize, &Found)> {
        self.found.iter().enumerate().skip(self.first).take(ROWS)
    }

    /// Whether there are games before those that show, and after.
    pub(crate) fn more(&self) -> [bool; 2] {
        [self.first > 0, self.first + ROWS < self.found.len()]
    }

    pub(crate) fn turn(&mut self, on: bool) {
        self.first = match on {
            true => self.first + ROWS,
            false => self.first.saturating_sub(ROWS),
        };
    }

    /// Why the chosen one cannot be watched with this version's installation, if so.
    pub(crate) fn other_version(&self, profile: Profile) -> Option<String> {
        let id = self.chosen()?.profile.as_deref().unwrap_or("vanilla-105");
        let its = Profile::ALL.into_iter().find(|one| one.id() == id)?;
        (its != profile).then(|| {
            format!(
                "This game was played with {0}. Change the version to {0} first.",
                edition::name(its)
            )
        })
    }

    /// What the page says under its list.
    pub(crate) fn words(&self) -> String {
        match self.chosen() {
            None => format!(
                "None was found. Put a file that ends in .{}, or the folder of a recording, \
                 beside the program or in a folder {} there. You can also drop such a file on \
                 the program itself.",
                share::ENDING,
                share::LAB
            ),
            Some(one) => {
                let name = one.path.file_name().unwrap_or_default().to_string_lossy();
                format!("{name}: it is only read, and shown from its beginning.")
            }
        }
    }
}

/// A row of the list: the scenario with the number of the game, and how it ended.
pub(crate) fn row(one: &Found) -> [String; 2] {
    let game = one.seed.map(|seed| format!(", game {seed}"));
    [
        format!("{}{}", one.map, game.unwrap_or_default()),
        one.outcome
            .clone()
            .unwrap_or_else(|| "a recording".to_string()),
    ]
}
