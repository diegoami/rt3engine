//! The box that asks for the name of a train or a station (#693,
//! `docs/evidence/train-priority-v1.md`), or of the game as it is now. While it is open the keys write in it and do nothing
//! else.

use engine::session::LONGEST_NAME;

use super::*;

/// What gets a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    Train(usize),
    Station(usize),
    /// The game as it is now, to be kept beside itself.
    State,
    /// Nothing: a town is looked for by its first letters.
    Town,
}

/// The box while it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Naming {
    pub what: Named,
    pub text: String,
    /// The names of that kind there are, each with its date.
    pub taken: Vec<(String, String)>,
}

impl Naming {
    /// The towns that begin with what was typed, or else have it in their names.
    fn towns(&self) -> Vec<&str> {
        let typed = self.text.trim().to_lowercase();
        if typed.is_empty() {
            return Vec::new();
        }
        let names = || self.taken.iter().map(|one| one.0.as_str());
        let begin: Vec<&str> = names()
            .filter(|name| name.to_lowercase().starts_with(&typed))
            .collect();
        match begin.is_empty() {
            true => names()
                .filter(|name| name.to_lowercase().contains(&typed))
                .collect(),
            false => begin,
        }
    }

    /// The first of them.
    pub fn found(&self) -> Option<&str> {
        self.towns().first().copied()
    }
}

/// What was typed since the last look.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Typed {
    /// The letters, in their order.
    pub text: String,
    /// How many letters are taken back before them.
    pub back: usize,
    /// The name is done, or given up.
    pub done: bool,
    pub gives_up: bool,
}

impl Chrome {
    /// Whether the keys write a name now.
    pub fn is_typing(&self) -> bool {
        self.name_rect().is_some() || self.founding.is_some()
    }

    /// Writes in the box, and says which of its buttons the keys stand for, if any.
    pub fn type_name(&mut self, typed: &Typed) -> Option<Control> {
        let founds = self.naming.is_none();
        let text = match (&mut self.naming, &mut self.founding) {
            (Some(naming), _) => &mut naming.text,
            (None, Some(draft)) => &mut draft.name,
            (None, None) => return None,
        };
        for _ in 0..typed.back {
            text.pop();
        }
        let room = LONGEST_NAME.saturating_sub(text.chars().count());
        let letters = typed.text.chars().filter(|one| !one.is_control());
        text.extend(letters.take(room));
        match (typed.gives_up, typed.done) {
            (true, _) if founds => Some(Control::LeaveFounding),
            (_, true) if founds => Some(Control::FoundNow),
            (true, _) => Some(Control::LeaveName),
            (_, true) => Some(Control::NameNow),
            _ => None,
        }
    }

    /// The box, while a name is asked for.
    pub fn name_rect(&self) -> Option<Rect> {
        self.naming.as_ref().map(|_| self.sheet(110.0))
    }

    /// Its two buttons, side by side over the sheet's lower edge.
    pub(super) fn name_buttons(&self) -> Vec<Placed> {
        let Some(sheet) = self.name_rect() else {
            return Vec::new();
        };
        let aside = self.art(105.0);
        [(Control::NameNow, -aside), (Control::LeaveName, aside)]
            .into_iter()
            .map(|(control, by)| {
                let mut placed = self.sheet_button(sheet, control);
                placed.rect.x += by;
                let town = self
                    .naming
                    .as_ref()
                    .is_some_and(|one| one.what == Named::Town);
                if town && control == Control::NameNow {
                    placed.label = "Go there".to_string();
                }
                placed
            })
            .collect()
    }

    /// What stands in it: what is asked, the name so far, and what an empty one does.
    pub(super) fn name_words(&self) -> Option<[String; 3]> {
        let naming = self.naming.as_ref()?;
        let (asks, empty) = match naming.what {
            Named::Train(train) => (
                format!("A name for train {train}"),
                match self.railway.trains.iter().find(|one| one.id == train) {
                    Some(one) if one.look.famous => {
                        "With none it goes by the name its record gave it.".to_string()
                    }
                    _ => "With none it goes by its number.".to_string(),
                },
            ),
            Named::Station(_) => (
                "A name for this station".to_string(),
                "With none it goes by the name it was built with.".to_string(),
            ),
            // `RT3.lng` has nearly these words for it.
            Named::Town => (
                "The first letters of the town you look for".to_string(),
                match naming.towns().as_slice() {
                    [] if naming.text.trim().is_empty() => String::new(),
                    [] => "No town is called so.".to_string(),
                    [one] => (*one).to_string(),
                    [one, more @ ..] if more.len() < 4 => format!("{one}, {}", more.join(", ")),
                    [one, more @ ..] => format!("{one}, and {} more", more.len()),
                },
            ),
            Named::State => {
                let same = naming.taken.iter().find(|one| one.0 == naming.text.trim());
                (
                    "Keep the game as it is now, as".to_string(),
                    match same {
                        Some((_, date)) => format!("It takes the place of the one of {date}."),
                        None => "This game goes on. Load begins another from there.".to_string(),
                    },
                )
            }
        };
        Some([asks, format!("{}_", naming.text), empty])
    }
}
