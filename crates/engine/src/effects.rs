//! What the events of a scenario change for good or for a time
//! (`docs/evidence/scenario-effects-v1.md`, #397).
//!
//! The original keeps a table of 614 sums for the game and one for each company,
//! player and territory (`0x00434000`, `0x00424050`, `0x004760a0`,
//! `0x00487730`). An event adds to a sum or sets it, and whatever has a price or a
//! speed is multiplied by the sums of those it concerns (`0x00436590`). An effect
//! that lasts for a time is taken back by an event the game makes for it
//! ([`crate::rules`]).

use std::collections::BTreeMap;
use std::fmt::Write;

use rt3_kit::events::kind::{scope, Action, Belongings, Owner};
use rt3_kit::events::scenario::{Operation, Target};

use crate::freight::INNS;
use crate::rules::{Change, Subject};

/// The version of these rules a new game is started with. From the second on an event
/// destroys what is the player's or anybody's too, and not a rival's alone. From the third
/// on one hands property from company to company, and finds a train that waits for stops.
pub const EVENTS_VERSION: u32 = 3;
/// The first version by which *Destroy* is as the original has it
/// (`docs/evidence/event-property-v1.md`).
pub(crate) const DESTROYS: u32 = 2;
/// The first by which *Confiscate* is applied.
pub(crate) const SEIZES: u32 = 3;

/// Whose sum it is: 0 the game's, 1 a company's, 2 a player's, 3 a
/// territory's, and its id.
pub type Place = (u8, i32);

/// Where the original keeps a standing change (`0x004315d0`): with the target
/// `Tested` with the first of company, player and territory the kind can be kept
/// for, else with the game. `None` where it keeps none.
pub(crate) fn place(action: Action, target: Target, subject: Subject) -> Option<Place> {
    let company = subject.company.map(|party| (1, party.id));
    let player = subject.player.map(|party| (2, party.id));
    let territory = subject.territory.map(|id| (3, id));
    let can = |class: u8| action.scope() & class != 0;
    let game = can(scope::GAME).then_some((0, 0));
    if matches!(action, Action::Variable(Owner::Game, _)) {
        return game;
    }
    match target {
        Target::Tested => (company.filter(|_| can(scope::COMPANY)))
            .or(player.filter(|_| can(scope::PLAYER)))
            .or(territory.filter(|_| can(scope::TERRITORY)))
            .or(game),
        Target::Game => game,
        Target::AllCompanies | Target::HumanCompanies | Target::ComputerCompanies => company,
        Target::Territories => territory,
        Target::AllPlayers | Target::HumanPlayers | Target::ComputerPlayers => player,
        Target::Unknown(_) => None,
    }
}

/// What a sum is called, and whether it says that something is sold.
fn key(action: Action, name: Option<&[u8]>) -> Option<(String, bool)> {
    let named = |what: &str| {
        let name = String::from_utf8_lossy(name.unwrap_or_default());
        format!("{what} {}", name.to_ascii_lowercase())
    };
    Some(match action {
        Action::Modifier(what) => (what.to_string(), what.ends_with("-available")),
        Action::CargoPrice(_) => (named("price"), false),
        Action::CargoProduction(_) => (named("production"), false),
        Action::LocomotiveAvailable(_) => (named("available"), true),
        Action::LocomotiveCost(_) => (named("cost"), false),
        _ => return None,
    })
}

/// The sums that stand.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Standing {
    sums: BTreeMap<(String, Place), i32>,
    whose: Whose,
}

/// The company whose affairs are looked at, and its chairman: the sums of others do not
/// concern it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Whose {
    pub company: i32,
    /// 0 for a company nobody runs.
    pub player: i32,
}

impl Default for Whose {
    /// The player and their company, where there is no other.
    fn default() -> Whose {
        Whose {
            company: 1,
            player: 1,
        }
    }
}

impl Whose {
    /// Whether a sum is the game's, the company's or its chairman's.
    fn has(self, place: Place) -> bool {
        match place.0 {
            0 => true,
            1 => place.1 == self.company,
            2 => place.1 == self.player,
            _ => false,
        }
    }
}

/// Whom something concerns beside the game: the company and its chairman, and a
/// territory.
#[derive(Debug, Clone, Copy, Default)]
pub struct Concerns {
    pub company: bool,
    pub territory: Option<i32>,
}

impl Concerns {
    pub const GAME: Concerns = Concerns {
        company: false,
        territory: None,
    };
    pub const COMPANY: Concerns = Concerns {
        company: true,
        territory: None,
    };
}

impl Standing {
    /// Looks at another company's affairs from now on. Whose they were.
    pub(crate) fn look_at(&mut self, whose: Whose) -> Whose {
        std::mem::replace(&mut self.whose, whose)
    }

    /// The sums as another company's affairs hang on them.
    pub(crate) fn seen_by(&self, whose: Option<Whose>) -> std::borrow::Cow<'_, Standing> {
        use std::borrow::Cow;
        match whose.filter(|whose| *whose != self.whose && !self.is_empty()) {
            None => Cow::Borrowed(self),
            Some(whose) => Cow::Owned(Standing {
                sums: self.sums.clone(),
                whose,
            }),
        }
    }

    /// Whether anything stands at all.
    pub(crate) fn is_empty(&self) -> bool {
        self.sums.is_empty()
    }

    /// Keeps a change with whom it is for. `false` for one that is no sum.
    pub fn take(&mut self, change: &Change, place: Place) -> bool {
        let Some((key, sells)) = key(change.action, change.name.as_deref()) else {
            return false;
        };
        // Not to sell is stored as less than nothing.
        let value = match change.value {
            0 if sells => -1,
            value => value,
        };
        let sum = self.sums.entry((key, place)).or_insert(0);
        *sum = match change.operation {
            Operation::Add => sum.saturating_add(value),
            _ => value,
        };
        true
    }

    /// What a price, a speed or an output is multiplied by.
    pub fn factor(&self, key: &str, concerns: Concerns) -> f64 {
        let own = |place: &Place| match place.0 {
            0 => true,
            1 | 2 => concerns.company && self.whose.has(*place),
            _ => concerns.territory == Some(place.1),
        };
        self.sums
            .iter()
            .filter(|((one, place), _)| one == key && own(place))
            .map(|(_, sum)| f64::from((*sum).max(-99)) / 100.0 + 1.0)
            .product::<f64>()
            .max(0.01)
    }

    /// What is added where a thing is not multiplied (`0x00436710`): the sums of the game
    /// and the player, and the company's where it `concerns` it.
    pub fn sum(&self, key: &str, company: bool) -> i32 {
        let own = |place: &Place| self.whose.has(*place) && (company || place.0 != 1);
        let sums = self
            .sums
            .iter()
            .filter(|((one, at), _)| one == key && own(at));
        sums.map(|(_, sum)| *sum).fold(0, i32::saturating_add)
    }

    /// The sums of the game, its company and its player, by their names.
    pub(crate) fn sums(&self) -> impl Iterator<Item = (&str, Place, i32)> {
        let all = self.sums.iter();
        all.map(|((key, place), sum)| (key.as_str(), *place, *sum))
    }

    /// Those of them that concern the company looked at.
    pub(crate) fn own_sums(&self) -> impl Iterator<Item = (&str, Place, i32)> {
        self.sums().filter(|(_, place, _)| self.whose.has(*place))
    }

    /// The territories that have a sum of their own of a name that `wanted` holds
    /// for.
    pub(crate) fn territories(&self, wanted: impl Fn(&str) -> bool) -> Vec<i32> {
        let mut ids: Vec<i32> = self
            .sums()
            .filter(|(key, place, sum)| place.0 == 3 && *sum != 0 && wanted(key))
            .map(|(_, place, _)| place.1)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// The sums as text for a digest.
    pub fn canonical(&self) -> String {
        let mut out = String::new();
        // Those on hotels and the like were not kept before a company could have one. What they
        // do shows in the money it earns.
        let told = self.sums.iter().filter(|((key, _), _)| !of_inns(key));
        for ((key, (owner, id)), sum) in told {
            writeln!(out, "standing {owner} {id} {} {sum}", key.replace(' ', "_")).unwrap();
        }
        out
    }
}

/// An effect of an event that this engine has nothing for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    pub action: Action,
    /// The cargo, locomotive or building it names.
    pub name: Option<Vec<u8>>,
}

impl LeftOut {
    /// Its name for a developer.
    pub fn name(&self) -> String {
        let what = match self.action {
            Action::Modifier(what) => return what.to_string(),
            Action::CargoPrice(_) => "cargo-price",
            Action::CargoProduction(_) => "cargo-production",
            Action::AddBuilding(_) => "add-building",
            Action::PlayerCash => "player-cash",
            Action::CompanyTrackPiecesBuildable => "track-pieces-buildable",
            Action::Confiscate(what) => return format!("confiscate-{}", belongings(what)),
            Action::Destroy(what) => return format!("destroy-{}", belongings(what)),
            Action::DeactivateCompany => "deactivate-company",
            Action::DeactivatePlayer => "deactivate-player",
            Action::RetireTrains => "retire-trains",
            Action::StartStorm => "storm",
            Action::HumanControl => "human-control",
            Action::Earthquake(_) => "earthquake",
            other => return format!("{other:?}"),
        };
        match &self.name {
            Some(name) => format!("{what} {}", String::from_utf8_lossy(name)),
            None => what.to_string(),
        }
    }
}

fn belongings(what: Belongings) -> &'static str {
    match what {
        Belongings::All => "all",
        Belongings::Track => "track",
        Belongings::Trains => "trains",
        Belongings::Stations => "stations",
        Belongings::Buildings => "buildings",
    }
}

/// Whether an effect is on what locomotives make of their cars and the line, or on what
/// trains use up, which only a game where they differ in pull has ([`crate::pull`]).
pub fn of_pull(modifier: &str) -> bool {
    let kinds = ["engine", "steam", "diesel", "electric"];
    let of = |what: &str| {
        kinds
            .iter()
            .any(|kind| modifier == format!("{kind}-{what}"))
    };
    of("power")
        || of("acceleration")
        || of("reliability")
        || of("fuel-cost")
        || matches!(
            modifier,
            "fuel-cost" | "load-unload-time" | "oil-use" | "sand-use" | "water-use"
        )
}

/// Whether an effect is on what passengers leave at hotels, taverns and restaurants.
pub fn of_inns(modifier: &str) -> bool {
    INNS.iter().any(|(key, _)| *key == modifier)
}

/// Whether the engine has the thing a standing change changes. Those of one cargo
/// and of buildings are the session's to say. An earthquake and the cost of electric
/// track change nothing in the original either (`0x0043bc00`, `0x0048ad72`), so there is
/// nothing to have (`docs/evidence/event-property-v1.md`).
pub fn has(action: Action) -> bool {
    match action {
        Action::CompanyCash
        | Action::PlayerCash
        | Action::TerritoryAccess
        | Action::Win(_)
        | Action::Lose
        | Action::EconomyState
        | Action::Variable(..)
        | Action::CargoPrice(_)
        | Action::CargoProduction(_)
        | Action::LocomotiveAvailable(_)
        | Action::LocomotiveCost(_)
        | Action::CompanyTrackPiecesBuildable
        | Action::AddBuilding(_)
        | Action::Earthquake(_) => true,
        Action::Modifier(what) => {
            matches!(
                what,
                "station-build-cost"
                    | "industry-buy-build-cost"
                    | "track-cost"
                    | "graded-track-cost"
                    | "electric-track-cost"
                    | "bridge-cost"
                    | "tunnel-cost"
                    | "track-maintenance"
                    | "station-maintenance"
                    | "engine-cost"
                    | "steam-engine-cost"
                    | "diesel-engine-cost"
                    | "electric-engine-cost"
                    | "engine-maintenance"
                    | "steam-maintenance"
                    | "diesel-maintenance"
                    | "electric-maintenance"
                    | "engine-speed"
                    | "steam-speed"
                    | "diesel-speed"
                    | "electric-speed"
                    | "all-cargo-prices"
                    | "all-cargo-production"
                    | "factory-production"
                    | "farm-mine-production"
                    | "territory-access-cost"
                    | "stock-price"
                    | "merger-premium"
                    | "credit-rating"
                    | "prime-rate"
                    | "company-overhead"
                    | "steam-available"
                    | "diesel-available"
                    | "electric-available"
            ) || of_pull(what)
                || of_inns(what)
        }
        _ => false,
    }
}

/// How the economy stands and where it is going (`0x00434aa0`). The original
/// draws at the ends of February and August whether it takes a step, from the
/// tenth month of a game on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Economy {
    /// 0 to 4, from depression to boom.
    pub state: usize,
    /// How hard it is driven up or down, −5 to 5.
    drive: i32,
    /// What the months since have left of it.
    felt: i32,
}

/// Months between two draws, and the first month there is one in.
const HALF_A_YEAR: i32 = 6;
const FIRST_DRAW: i32 = 10;
/// Up to this month a young game is held back.
const YOUNG: i32 = 22;

impl Economy {
    pub fn new(state: usize) -> Economy {
        Economy {
            state: state.min(4),
            drive: 0,
            felt: 0,
        }
    }

    /// The economy of a save, which goes on as it was driven and felt.
    pub fn driven(state: usize, [drive, felt]: [i32; 2]) -> Economy {
        Economy {
            drive,
            felt,
            ..Economy::new(state)
        }
    }

    /// An event sets the state, or moves it (`0x004339b0`). To set it below nothing
    /// changes nothing, but `by_1_06` makes a depression (`0x00431d81`).
    pub(crate) fn set(&mut self, value: i32, operation: Operation, by_1_06: bool) {
        let state = match operation {
            Operation::Add => self.state as i32 + value,
            _ if value < 0 && !by_1_06 => return,
            _ => value,
        };
        self.state = state.clamp(0, 4) as usize;
    }

    /// The half-yearly draw, `months` after the start of the game.
    pub(crate) fn draw(&mut self, months: i32, mut between: impl FnMut(i32, i32) -> i32) {
        if months < FIRST_DRAW {
            return;
        }
        let whole = |value: f64| value as i32;
        let away = self.state as i32 - 2;
        self.felt = HALF_A_YEAR * away - whole(f64::from(self.felt) * -0.8);
        let push = f64::from(between(-5, 5) + 2) - f64::from(self.felt) / 10.0;
        self.drive = whole(push + f64::from(self.drive));
        if months < YOUNG && between(0, 24) > months {
            self.drive = whole(f64::from(self.drive) * 0.75);
        }
        self.drive = self.drive.clamp(-5, 5);
        if self.drive.abs() > between(0, 10) {
            let state = self.state as i32 + self.drive.signum();
            self.state = state.clamp(0, 4) as usize;
        }
    }

    /// What track costs for it (`0x005f3390`).
    pub(crate) fn of_track(&self) -> f64 {
        [0.8, 0.9, 1.0, 1.1, 1.2][self.state]
    }

    pub(crate) fn canonical(&self) -> String {
        format!(
            "economy-state {} {} {}\n",
            self.state, self.drive, self.felt
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Party;

    #[test]
    fn a_change_is_kept_with_the_first_its_kind_can_be_kept_for() {
        let party = Party { id: 1, human: true };
        let all = Subject {
            company: Some(party),
            player: Some(party),
            territory: Some(5),
        };
        let land = Subject {
            territory: Some(5),
            ..Subject::default()
        };
        let price = Action::Modifier("all-cargo-prices");
        let made = Action::Modifier("all-cargo-production");
        let engines = Action::Modifier("engine-cost");
        let tested = Target::Tested;
        assert_eq!(place(price, tested, all), Some((0, 0)));
        assert_eq!(place(made, tested, all), Some((1, 1)));
        assert_eq!(place(made, tested, land), Some((3, 5)));
        assert_eq!(place(engines, tested, land), Some((0, 0)));
        // A target that is a company takes it, whether anything reads it or not.
        assert_eq!(place(price, Target::HumanCompanies, all), Some((1, 1)));
        let ours = Action::Variable(Owner::Game, 1);
        assert_eq!(place(ours, Target::HumanPlayers, all), Some((0, 0)));
    }

    /// By a save of *Crossing the Alps*: in January 1877 it stood below normal and was driven
    /// down as hard as can be, and it stayed there in four games of four. Begun at nothing it
    /// rose in a third of ours.
    #[test]
    fn a_saves_economy_goes_on_as_it_is_driven() {
        let rises = |mut economy: Economy, draw: i32| {
            // The chance is as good as it gets: a step is taken if it is driven at all.
            economy.draw(25, |low, _| if low < 0 { draw } else { 0 });
            economy.state
        };
        assert_eq!(rises(Economy::new(1), 0), 2);
        assert_eq!(rises(Economy::driven(1, [-5, 0]), 0), 0);
        // It takes a draw of 3 and more to turn it.
        assert_eq!(rises(Economy::driven(1, [-5, 0]), 3), 1);
        assert_eq!(rises(Economy::driven(1, [-5, 0]), 4), 2);
        assert_eq!(
            Economy::driven(3, [4, -10]).canonical(),
            "economy-state 3 4 -10\n"
        );
    }

    #[test]
    fn the_economy_moves_by_a_step_at_a_time() {
        let mut economy = Economy::new(2);
        economy.draw(7, |_, _| panic!("too early"));
        // +5 and 2: driven up as far as it goes, and up it goes.
        economy.draw(25, |low, high| if low < 0 { high } else { low });
        assert_eq!((economy.state, economy.drive, economy.felt), (3, 5, 0));
        economy.draw(31, |low, high| if low < 0 { 0 } else { high });
        assert_eq!((economy.state, economy.drive, economy.felt), (3, 5, 6));
        economy.set(-1, Operation::Set, false);
        assert_eq!(economy.state, 3);
        economy.set(-2, Operation::Add, false);
        assert_eq!(economy.state, 1);
        economy.set(9, Operation::Set, false);
        assert_eq!(economy.state, 4);
        economy.set(-1, Operation::Set, true);
        assert_eq!(economy.state, 0);
    }
}
