//! What a save knows of its scenario's events (`docs/evidence/events-in-saves-v1.md`): which
//! are done, what stands of their effects, the events that will end an effect, the outcome.
//! A map of a new game has the same places, with nothing in them.

use super::kind::{scope, Action, Measure, Medal};
use super::scenario::{read_scenario, Effect, Operand, Territory, Tested, Trigger};
use crate::calendar::Date;

const DONE: usize = 0x81f;
const ENDS_ONE: usize = 0x82b;
const COMPANY: usize = 0x82c;
const PLAYER: usize = 0x830;
/// Entries of a table of effects, one for each kind.
const KINDS: i32 = 614;
/// Where the tables lie in the scenario object and in a record of each class.
const OF_THE_GAME: usize = 0x8a;
const OF_A_COMPANY: usize = 0x35b;
const OF_A_PLAYER: usize = 0x2ab;
const OF_A_TERRITORY: usize = 0x3b5;
/// The outcome and the minute it came at, in the scenario object. A payload begins four
/// bytes into it.
const OUTCOME: usize = 0x4a73;
const OUTCOME_AT: usize = 0x4c88;
const INTO_THE_OBJECT: usize = 4;

/// Whose table: 0 the game's, 1 a company's, 2 a player's, 3 a territory's, and its id.
pub type Holder = (u8, i32);

/// An entry of a table that is not 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sum {
    pub holder: Holder,
    /// The kind of effect that changes it ([`Action::from_kind`]).
    pub kind: i32,
    pub value: i32,
}

/// An event the game made to take back an effect as its time is over (`0x00430b50`).
#[derive(Debug, Clone, PartialEq)]
pub struct End {
    /// Its id. It stands among the map's events.
    pub event: usize,
    /// Not before this year and, in a year, this month.
    pub year: i32,
    pub month: i32,
    /// As that month ends, else as it begins.
    pub at_end: bool,
    pub company: Option<i32>,
    pub player: Option<i32>,
    pub territory: Option<i32>,
    /// What takes it back.
    pub effect: Effect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    Lost,
    Won(Medal),
}

/// How far a scenario has come.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Progress {
    /// The events that hold no more, by their ids.
    pub done: Vec<usize>,
    /// Those that end an effect and did not yet.
    pub ends: Vec<End>,
    /// Every event the game made, done or not: no rule of the map's.
    pub made: Vec<usize>,
    pub sums: Vec<Sum>,
    pub outcome: Option<(Ended, Date)>,
}

impl Progress {
    /// Whether anything that stands is of one locomotive.
    pub fn names_a_locomotive(&self) -> bool {
        self.sums.iter().any(|sum| {
            matches!(
                Action::from_kind(sum.kind),
                Action::LocomotiveAvailable(_) | Action::LocomotiveCost(_)
            )
        })
    }
}

fn word(data: &[u8], at: usize) -> Option<i32> {
    let bytes = data.get(at..at.checked_add(4)?)?;
    Some(i32::from_le_bytes(bytes.try_into().ok()?))
}

fn table(data: &[u8], at: usize, holder: Holder, sums: &mut Vec<Sum>) -> Option<()> {
    for kind in 0..KINDS {
        let value = word(data, at + 4 * kind as usize)?;
        if value != 0 {
            sums.push(Sum {
                holder,
                kind,
                value,
            });
        }
    }
    Some(())
}

/// Whether an effect of a kind is kept in a table: whatever is a sum or a variable.
pub fn stands(action: Action) -> bool {
    matches!(
        action,
        Action::Variable(..)
            | Action::Modifier(_)
            | Action::CargoPrice(_)
            | Action::CargoProduction(_)
            | Action::LocomotiveAvailable(_)
            | Action::LocomotiveCost(_)
    )
}

/// Reads how far the scenario of a save or a map has come. `None` where a part of it does
/// not read or says something that is not known.
pub fn read(bytes: &[u8]) -> Option<Progress> {
    let records = super::read(bytes)?.records;
    let scenario = read_scenario(bytes)?;
    let payload = crate::map::scenario_payload(bytes)?;
    let mut progress = Progress::default();
    for record in &records {
        let data = &record.data;
        let done = word(data, DONE)? != 0;
        if *data.get(ENDS_ONE)? != 0 {
            progress.made.push(record.slot);
            if !done {
                let event = scenario.events.iter().find(|one| one.id == record.slot)?;
                let asked = |wanted: Measure| {
                    let mut all = event.conditions.iter();
                    match all.find(|one| one.measure == wanted)?.operand {
                        Operand::Value(value) => Some(value),
                        Operand::Current(_) => None,
                    }
                };
                let [effect] = event.effects[0].effects.as_slice() else {
                    return None;
                };
                let one = |tested: Tested, at| match tested {
                    Tested::One => Some(Some(word(data, at)?)),
                    _ => Some(None),
                };
                progress.ends.push(End {
                    event: record.slot,
                    year: asked(Measure::CurrentYear)?,
                    month: asked(Measure::CurrentMonth)?,
                    at_end: match event.trigger {
                        Trigger::MonthBeginning => false,
                        Trigger::MonthEnd => true,
                        _ => return None,
                    },
                    company: one(event.companies, COMPANY)?,
                    player: one(event.players, PLAYER)?,
                    territory: match event.territory {
                        Territory::One(id) => Some(id as i32),
                        Territory::All | Territory::None => None,
                    },
                    effect: effect.clone(),
                });
            }
        } else if done {
            progress.done.push(record.slot);
        }
    }
    let sums = &mut progress.sums;
    table(payload, OF_THE_GAME - INTO_THE_OBJECT, (0, 0), sums)?;
    for record in crate::companies::read(bytes)?.records {
        let id = word(&record.data, 0)?;
        table(&record.data, OF_A_COMPANY, (1, id), sums)?;
    }
    for record in crate::players::read(bytes)?.records {
        let id = word(&record.data, 0)?;
        table(&record.data, OF_A_PLAYER, (2, id), sums)?;
    }
    for record in crate::territories::read(bytes)? {
        table(record.bytes(), OF_A_TERRITORY, (3, record.id()), sums)?;
    }
    // What is written to a table of another class than its kind's is read by nobody.
    let class = [scope::GAME, scope::COMPANY, scope::PLAYER, scope::TERRITORY];
    sums.retain(|sum| {
        let action = Action::from_kind(sum.kind);
        stands(action) && action.scope() & class[usize::from(sum.holder.0)] != 0
    });
    let outcome = word(payload, OUTCOME - INTO_THE_OBJECT)?;
    let ended = match outcome {
        0 => None,
        1 => Some(Ended::Lost),
        2 => Some(Ended::Won(Medal::Bronze)),
        3 => Some(Ended::Won(Medal::Silver)),
        4 => Some(Ended::Won(Medal::Gold)),
        _ => return None,
    };
    if let Some(ended) = ended {
        let minutes = u32::try_from(word(payload, OUTCOME_AT - INTO_THE_OBJECT)?).ok()?;
        progress.outcome = Some((ended, Date::of_minutes(minutes)?));
    }
    Some(progress)
}
