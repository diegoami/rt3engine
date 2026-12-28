//! The companies a map lets the player choose from (`docs/evidence/seven-maps-v1.md`).

use crate::companies::{self, Finance};
use crate::events::kind::Action;
use crate::events::read_scenario;

/// One of them: its number, that of its chairman, its name, and in which territories it may
/// build, by their numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seat {
    pub company: u32,
    pub player: u32,
    pub name: String,
    pub access: Vec<bool>,
}

/// Those of a map with an event that hands a company to the player. `None` for any other map.
pub fn read(bytes: &[u8]) -> Option<Vec<Seat>> {
    let scenario = read_scenario(bytes)?;
    let effects = scenario.events.iter().flat_map(|event| &event.effects);
    let mut effects = effects.flat_map(|list| &list.effects);
    if !effects.any(|effect| effect.action == Action::HumanControl) {
        return None;
    }
    let all = companies::read(bytes)?.records;
    let seats = all.iter().filter_map(|record| {
        let books = Finance::read(record)?;
        let player = u32::try_from(books.chairman).ok()?;
        (books.active && player > 0).then(|| Seat {
            company: books.id,
            player,
            name: companies::name(record).unwrap_or_default().to_string(),
            access: books.territories.iter().map(|one| one.access).collect(),
        })
    });
    let seats: Vec<Seat> = seats.collect();
    (seats.len() > 1).then_some(seats)
}
