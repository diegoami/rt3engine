//! A scenario that goes on from a save (#605, `docs/evidence/events-in-saves-v1.md`): what
//! its events did before the save stands, what they have still to do they do, and those of
//! the start do not come a second time.

use std::sync::Arc;

use rt3_kit::catalogue::Catalogue;
use rt3_kit::events::kind::Action;
use rt3_kit::events::progress::{Ended, Progress};
use rt3_kit::events::scenario::Operation;
use rt3_kit::profile::Rules;

use super::{Outcome, ScenarioDate, ScenarioRules, Session};
use crate::effects::Place;
use crate::rules::{Change, Party, State, Subject, Verdict};

/// How far a scenario had come when its game was saved, in this engine's words.
#[derive(Debug, Clone, PartialEq)]
pub struct Before {
    progress: Progress,
    /// What stands of the effects, with whose it is.
    sums: Vec<(Change, Place)>,
    /// The player has no company yet, and founds one as the game begins. Whether the
    /// scenario limits the track it may lay.
    founds: Option<bool>,
}

impl Before {
    /// `None` where an effect stands for a cargo or a locomotive that the installation does
    /// not have.
    ///
    /// A number is what the program of `rules` takes it for. 1.06 leaves those of a save of
    /// 1.05 as they are, so that an effect stands for another locomotive there.
    pub fn of(progress: Progress, catalogue: &Catalogue, rules: Rules) -> Option<Before> {
        let mut sums = Vec::new();
        for sum in &progress.sums {
            let (action, name) = match by_1_06(sum.kind).filter(|_| rules != Rules::V105) {
                Some(action) => {
                    let one = catalogue.locomotive_numbered_by_1_06(number_of(action));
                    (action, Some(one.map(|one| one.name.as_bytes())))
                }
                None => {
                    let action = Action::from_kind(sum.kind);
                    (action, named(action, catalogue))
                }
            };
            if matches!(action, Action::Variable(..)) {
                continue;
            }
            let change = Change {
                action,
                value: sum.value,
                operation: Operation::Set,
                lasts: None,
                name: match name {
                    Some(name) => Some(name?.to_vec()),
                    None => None,
                },
                subject: Subject::default(),
            };
            sums.push((change, sum.holder));
        }
        Some(Before {
            progress,
            sums,
            founds: None,
        })
    }

    /// The same for a player who has no company yet: it is founded as in a new game of the
    /// map, with what the original's window proposes. `limits` is whether the scenario
    /// limits its track.
    pub fn and_found_a_company(self, limits: bool) -> Before {
        Before {
            founds: Some(limits),
            ..self
        }
    }
}

/// What a kind of effect is in 1.06, where it is of a locomotive: 240 and 351 and its number
/// (`0x00442a85`, `0x00442aac`), where 1.05 has 251 and 352. What it has for more than a
/// hundred is not read: no installation has them.
fn by_1_06(kind: i32) -> Option<Action> {
    let number = |base: i32| u8::try_from(kind - base).ok();
    match kind {
        0xf1..=0x15f => number(0xf0).map(Action::LocomotiveAvailable),
        0x160..=0x1c4 => number(0x15f).map(Action::LocomotiveCost),
        _ => None,
    }
}

fn number_of(action: Action) -> usize {
    match action {
        Action::LocomotiveAvailable(number) | Action::LocomotiveCost(number) => number.into(),
        _ => 0,
    }
}

/// The cargo or the locomotive that a kind of effect names, by its number in the
/// installation. `None` for a kind that names none.
pub fn named(action: Action, catalogue: &Catalogue) -> Option<Option<&[u8]>> {
    match action {
        Action::CargoPrice(number) | Action::CargoProduction(number) => {
            let one = catalogue.cargo_numbered(usize::from(number));
            Some(one.map(|one| one.name.as_bytes()))
        }
        Action::LocomotiveAvailable(number) | Action::LocomotiveCost(number) => {
            let one = catalogue.locomotive_numbered(usize::from(number));
            Some(one.map(|one| one.name.as_bytes()))
        }
        _ => None,
    }
}

impl Session {
    /// The map's rules as [`Session::with_rules`] gives them, in a game from a save whose
    /// scenario had come so far, a boot input: before any order, in a game that goes on from
    /// the counts of the save too, or `None`.
    pub fn with_rules_of_the_save(
        mut self,
        scenario: ScenarioRules,
        before: Before,
    ) -> Option<Session> {
        if self.goes_on.is_none() || !self.has_events() {
            return None;
        }
        self.before = Some(Arc::new(before));
        if self.founds_a_company().is_some() {
            // The money was made for a company of the save.
            let money = self.money.take()?;
            self.rules.company.initial_cash = money.founds_with();
            self.money = Some(money);
        }
        let made = self.before.as_ref()?.progress.made.clone();
        let rules = scenario.rules.without(&made);
        self.with_rules(ScenarioRules { rules, ..scenario })
    }

    /// The sums that stand, by what they are called and whose they are.
    pub fn standing_sums(&self) -> Vec<(String, Place, i32)> {
        let events = self.events.iter();
        let all = events.flat_map(|events| events.standing.sums());
        all.map(|(key, place, sum)| (key.to_string(), place, sum))
            .collect()
    }

    /// Whether the player founds their company as the game begins, and then whether its track
    /// is limited.
    pub(super) fn founds_a_company(&self) -> Option<bool> {
        self.before.as_ref()?.founds
    }

    /// Whether what stood when the game was saved is kept with the events, and not in the
    /// books of the companies.
    pub(super) fn keeps_what_stood(&self) -> bool {
        self.before.is_some()
    }

    /// Lets everything stand that stood when the game was saved. `false` in a game that
    /// begins at its map's start.
    pub(super) fn go_on_with_the_scenario(&mut self) -> bool {
        let Some(before) = self.before.clone() else {
            return false;
        };
        let ended = before.progress.outcome;
        let verdict = ended.map(|(ended, _)| match ended {
            Ended::Lost => Verdict::Lost,
            Ended::Won(medal) => Verdict::Won(medal),
        });
        let own = self.own_party();
        self.rules_state = State::of_a_save(&before.progress, verdict, |id| Party {
            id,
            human: id == own.id,
        });
        if let Some(events) = &mut self.events {
            for (change, place) in &before.sums {
                events.standing.take(change, *place);
            }
        }
        self.let_it_stand();
        if let Some((_, date)) = ended {
            self.outcome = Outcome::Pending;
            self.settle_outcome(ScenarioDate {
                year: u32::from(date.year),
                month: date.month,
            });
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_another_locomotive_in_1_06() {
        // The Firefly is the 48th file of the full patch, and 288 in a save of it.
        assert_eq!(by_1_06(288), Some(Action::LocomotiveAvailable(48)));
        // In one of 1.05 it is 286, which 1.06 takes for the 46th.
        assert_eq!(by_1_06(286), Some(Action::LocomotiveAvailable(46)));
        assert_eq!(by_1_06(0x160), Some(Action::LocomotiveCost(1)));
        assert_eq!((by_1_06(240), by_1_06(453)), (None, None));
    }
}
