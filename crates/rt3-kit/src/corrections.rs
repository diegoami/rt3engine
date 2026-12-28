//! What the original corrects of its own maps as it opens them for a new game
//! (`0x00442c30`, `docs/evidence/named-maps-v1.md`, #529, #604): each correction goes by the
//! map's name and only where the map still holds what it looks for. Here are those that a
//! map played as a single scenario gets. The program of the community patch 1.06 has the
//! same bytes there.

use crate::cities;
use crate::events::kind::Measure;
use crate::events::scenario::{Effect, Operand, Scenario, ScenarioEvent, Tested, Trigger};
use crate::terrain;
use crate::territories;
use crate::tiles;

/// A map is one of a campaign where this byte is set, and gets other corrections.
const CAMPAIGN_AT: usize = 0x28;

/// Whether a map is one of the campaign.
pub fn of_the_campaign(bytes: &[u8]) -> bool {
    bytes.get(CAMPAIGN_AT).is_some_and(|mark| *mark != 0)
}
/// Units along the side of a terrain cell.
const CELL: f32 = 92.0;

/// The bytes of a map as the original goes on with them, or `None` where they stay: a town
/// of *Chicago to New York* that is moved, and a border in *France*.
pub fn corrected(name: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    if *bytes.get(CAMPAIGN_AT)? != 0 {
        return None;
    }
    match name {
        "Chicago to New York" => louisville(bytes),
        "France" => border_of_the_east(bytes),
        _ => None,
    }
}

/// Corrects the events of a map, and says how many it changed.
pub fn correct_events(name: &str, bytes: &[u8], scenario: &mut Scenario) -> usize {
    let single = bytes.get(CAMPAIGN_AT) == Some(&0);
    let events = scenario.events.iter_mut();
    let changed = events.filter_map(|event| {
        match name {
            "New Beginnings" => a_medal_of_the_person(event),
            "Germany" if single => a_right_of_the_person(event),
            "South East Australia" if single => the_theme_after_the_second(event),
            "Germantown" => the_return_on_an_investment(event),
            _ => None,
        }
        .filter(|changed| *changed)
    });
    changed.count()
}

/// Whether the first condition of an event measures this against this value.
fn asks_first(event: &ScenarioEvent, measure: impl Fn(Measure) -> bool, value: i32) -> bool {
    let first = event.conditions.first();
    first.is_some_and(|one| measure(one.measure) && one.operand == Operand::Value(value))
}

/// `0x0044388c`: the three medals were tested for every player, so that a computer's could
/// win them for the person.
fn a_medal_of_the_person(event: &mut ScenarioEvent) -> Option<bool> {
    let worth = |measure| measure == Measure::PlayerNetWorth;
    let kind = event.conditions.first()?.kind;
    let shipped = match (event.id, event.name.as_slice(), event.trigger) {
        (1, b"Win - Gold", Trigger::WeekEnd) => {
            kind == 27 && event.conditions[0].operand == Operand::Value(1)
        }
        (2, b"Win - Silver", Trigger::YearEnd) => asks_first(event, worth, 10_000_000),
        (3, b"Win - Bronze", Trigger::YearEnd) => asks_first(event, worth, 5_000_000),
        _ => false,
    };
    if !shipped || event.players != Tested::All {
        return None;
    }
    event.players = Tested::Human;
    Some(true)
}

/// `0x00442c30`: the way into a neighbour was opened for every company.
fn a_right_of_the_person(event: &mut ScenarioEvent) -> Option<bool> {
    let shipped = event.id == 7
        && event.name == b"Open Aus"
        && event.conditions.first()?.kind == 27
        && event.companies == Tested::All;
    if shipped {
        event.companies = Tested::Human;
    }
    Some(shipped)
}

/// The effect at a place of a list, if it is of a kind and has a value.
fn effect(event: &mut ScenarioEvent, [list, at]: [usize; 2], kind: i32) -> Option<&mut Effect> {
    let effect = event.effects[list].effects.get_mut(at)?;
    (effect.kind == kind).then_some(effect)
}

/// `0x0044378f`: the event set the variable to what it was asked for.
fn the_theme_after_the_second(event: &mut ScenarioEvent) -> Option<bool> {
    let shipped = event.id == 8
        && event.name == b"a- Steam theme 2"
        && event.trigger == Trigger::YearBeginning
        && event.companies == Tested::Human;
    if !shipped {
        return None;
    }
    let effect = effect(event, [0, 1], 43).filter(|effect| effect.value == 2)?;
    effect.value = 3;
    Some(true)
}

/// `0x0044362e`: the second answer pays what its text says. This one alone does not ask
/// whether the map is of a campaign.
fn the_return_on_an_investment(event: &mut ScenarioEvent) -> Option<bool> {
    if event.name != b"The American" || event.trigger != Trigger::CompanyStarted {
        return None;
    }
    let effect = effect(event, [1, 0], 1).filter(|effect| effect.value == 180_000)?;
    effect.value = 170_000;
    Some(true)
}

/// `0x00443005`: Louisville stood 17.7 cells too far north. It moves, and every town has
/// its cells counted out anew.
fn louisville(bytes: &[u8]) -> Option<Vec<u8>> {
    const SLOT: usize = 0x4b;
    const NOW: f32 = 18_124.0;
    let towns = cities::read(bytes)?;
    let at = |record: &cities::CityRecord| {
        let place = record.data.get(POSITION..POSITION + 12)?;
        let word = |at: usize| Some(f32::from_le_bytes(place[at..at + 4].try_into().ok()?));
        Some([word(0)?, word(8)?])
    };
    let town = towns.records.iter().find(|one| one.slot == SLOT)?;
    if at(town)?.map(|at| (at / CELL) as i32) != [208, 214] {
        return None;
    }
    // Its record has the place, and its marker behind all records has it again. Two copies
    // before it in the record stay, as they do in the original's saves.
    let place = town.data.get(POSITION..POSITION + 12)?;
    let find = |from: usize, what: &[u8]| {
        let next = bytes.get(from..)?.windows(what.len());
        Some(from + next.into_iter().position(|window| window == what)?)
    };
    let in_record = find(towns.section_offset, &town.data)? + POSITION;
    let in_marker = find(towns.end_offset, place)?;
    let mut out = bytes.to_vec();
    for at in [in_record, in_marker] {
        out[at + 8..at + 12].copy_from_slice(&NOW.to_le_bytes());
    }
    count_out_the_cells(&mut out)?;
    Some(out)
}

/// Where a town's record has its place.
const POSITION: usize = 0x1e2;

/// Gives each coarse cell to the nearest town that reaches it (`0x00421730`); the region
/// painted under it stays.
fn count_out_the_cells(bytes: &mut [u8]) -> Option<()> {
    let grid = terrain::read_framed(bytes)?;
    let sections = tiles::read(bytes, &grid)?;
    let towns = cities::read(bytes)?;
    let markers = cities::read_markers(bytes, &towns)?;
    let (cols, rows) = ((grid.cols - 1) / 4, (grid.rows - 1) / 4);
    let count = sections.records.len();
    if count != cols * rows {
        return None;
    }
    let mut nearest: Vec<Option<(f32, u16)>> = vec![None; count];
    for (town, marker) in towns.records.iter().zip(&markers) {
        let Some(place) = town.place().filter(|place| !place.region) else {
            continue;
        };
        let reach = ((f64::from(place.reach) + 2.5) / 4.0) as f32;
        let middle = [marker.position[0], marker.position[2]]
            .map(|at| (f64::from(at / CELL - 2.0) / 4.0) as f32);
        let ends = |middle: f32, side: usize| {
            let first = ((middle - reach) as i32).max(0) as usize;
            first..=((middle + reach + 1.0) as usize).min(side - 1)
        };
        for row in ends(middle[1], rows) {
            for col in ends(middle[0], cols) {
                let [x, z] = [col as f32 - middle[0], row as f32 - middle[1]];
                let away = x * x + z * z;
                let cell = &mut nearest[row * cols + col];
                if away < reach * reach && cell.is_none_or(|(least, _)| away < least) {
                    *cell = Some((away, place.id));
                }
            }
        }
    }
    let start = sections.section_offset.checked_sub(count * 4)?;
    for (cell, nearest) in nearest.into_iter().enumerate() {
        let town = nearest.map_or(0, |(_, town)| town);
        let at = start + cell * 4 + 1;
        bytes[at..at + 2].copy_from_slice(&town.to_le_bytes());
    }
    Some(())
}

/// `0x00443190`: a strip along a border was painted with a neighbour's territory.
fn border_of_the_east(bytes: &[u8]) -> Option<Vec<u8>> {
    const SIDE: usize = 448;
    const FIRST: [usize; 2] = [350, 277];
    const WRONG: u8 = 5;
    const RIGHT: u8 = 1;
    /// The last column of each row, from the first row north (`0x005ee508`).
    #[rustfmt::skip]
    const LAST: [usize; 98] = [
        413, 413, 413, 413, 413, 413, 412, 411, 411, 411, 411, 411, 411, 411, 411, 411, 411, 412,
        412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 412, 413, 413, 414, 414,
        415, 416, 417, 418, 419, 419, 420, 421, 421, 422, 422, 423, 423, 423, 423, 423, 424, 424,
        425, 425, 425, 427, 427, 428, 428, 429, 429, 430, 426, 421, 420, 417, 416, 413, 407, 404,
        401, 399, 397, 396, 395, 394, 393, 390, 389, 389, 388, 388, 387, 387, 386, 385, 384, 383,
        382, 381, 380, 378, 377, 374, 372, 372,
    ];
    let events = crate::events::read(bytes)?;
    let named = events.records.iter().any(|event| {
        let name = crate::events::name_bytes(event);
        event.slot == 27 && name.is_some_and(|name| name.starts_with(b"5th Republic - 1958\0"))
    });
    let map = territories::read_map(bytes).filter(|_| named)?;
    if (map.cols, map.rows) != (SIDE, SIDE) {
        return None;
    }
    let mut out = bytes.to_vec();
    let mut changed = false;
    for (row, last) in LAST.into_iter().enumerate() {
        for col in FIRST[0]..=last {
            let cell = &mut out[map.offset + (FIRST[1] + row) * map.cols + col];
            if *cell >> 3 == WRONG {
                *cell = *cell & 7 | RIGHT << 3;
                changed = true;
            }
        }
    }
    changed.then_some(out)
}
