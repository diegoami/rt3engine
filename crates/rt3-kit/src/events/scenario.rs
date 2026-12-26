//! The rules of a scenario: the fields of the 2,191-byte event record and the
//! conditions and effects stored after the collection
//! (`docs/evidence/scenario-events-v1.md`).
//!
//! Offsets are the record's, as the executable's loader (`0x0042db20`),
//! evaluator (`0x004323a0`) and event editor (`0x004d8ea0`) use them.

use super::kind::{condition_names_cargo, effect_has_name, Action, Measure};
use super::{EventCollection, EventRecord, EVENT_BLOB_BYTES};
use crate::formats::V9901;
use crate::map::GmpMap;

const NAME_BYTES: usize = 100;
const LISTS_TAG: u32 = 0x4eb8;
const LISTS_END: u32 = 0x4eb9;
const SECTION_END: u32 = 0x4e9b;
/// The two list layouts the shipped maps hold; their fields are the same.
const VERSIONS: [u32; 2] = [0x526e, 0x526f];
/// Offset of the first level triple from the section start.
const LEVELS: usize = 40;

/// Implements the byte-to-variant reading of a field, keeping other values.
macro_rules! byte_enum {
    ($(#[$doc:meta])* $name:ident { $($(#[$vdoc:meta])* $variant:ident = $value:literal,)+ }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($(#[$vdoc])* $variant,)+
            Unknown(u8),
        }

        impl From<u8> for $name {
            fn from(byte: u8) -> Self {
                match byte {
                    $($value => Self::$variant,)+
                    other => Self::Unknown(other),
                }
            }
        }
    };
}

byte_enum! {
    /// How the text is shown (`+0x7ee`).
    Display {
        Dialog = 0,
        /// A dialog with up to four answers; the answer picks the effect list.
        Choice = 1,
        Newspaper = 2,
        Message = 3,
        /// A line of the status page.
        Status = 4,
    }
}

byte_enum! {
    /// When the event is evaluated (`+0x7ef`). A week is seven days, a month
    /// four weeks. An `End` moment comes before the date advances, a
    /// `Beginning` moment after it.
    Trigger {
        YearBeginning = 0,
        YearEnd = 1,
        MonthBeginning = 2,
        MonthEnd = 3,
        WeekBeginning = 4,
        WeekEnd = 5,
        TrackOrStationPlaced = 6,
        CompanyStarted = 7,
        ScenarioStart = 8,
        StatusPage = 9,
        AfterChoice = 10,
    }
}

byte_enum! {
    /// The games the event is used in (`+0x7f4`).
    Mode {
        SinglePlayer = 0,
        Multiplayer = 1,
        Both = 2,
    }
}

byte_enum! {
    /// Which companies (`+0x7f9`) or players (`+0x7fa`) are tested in turn.
    Tested {
        None = 0,
        All = 1,
        Human = 2,
        Computer = 3,
        /// The one in `+0x82c` or `+0x830`; made by the game for a delayed
        /// effect, never by a shipped map.
        One = 99,
    }
}

byte_enum! {
    /// Which objects an effect list applies to (`+0x7fb`, one per list).
    Target {
        /// The company, player and territory the conditions held for.
        Tested = 0,
        Game = 1,
        AllCompanies = 2,
        HumanCompanies = 3,
        ComputerCompanies = 4,
        /// The one in [`EffectList::territory`]; all for 0 or less.
        Territories = 5,
        AllPlayers = 6,
        HumanPlayers = 7,
        ComputerPlayers = 8,
    }
}

byte_enum! {
    Comparison {
        Equal = 0,
        NotEqual = 1,
        Greater = 2,
        Less = 3,
        AtLeast = 4,
        AtMost = 5,
        /// The highest among all objects of the class tested; the operand is
        /// not used.
        Highest = 6,
        Lowest = 7,
    }
}

impl Comparison {
    /// `None` where the answer needs more than the two numbers.
    pub fn holds(self, actual: i32, operand: i32) -> Option<bool> {
        Some(match self {
            Self::Equal => actual == operand,
            Self::NotEqual => actual != operand,
            Self::Greater => actual > operand,
            Self::Less => actual < operand,
            Self::AtLeast => actual >= operand,
            Self::AtMost => actual <= operand,
            Self::Highest | Self::Lowest | Self::Unknown(_) => return None,
        })
    }
}

byte_enum! {
    /// How a condition joins the result of the ones before it. Evaluation is
    /// left to right with no precedence; the first condition's is not used.
    Join {
        And = 0,
        Or = 1,
        /// Drops the result so far.
        Start = 2,
    }
}

byte_enum! {
    /// How an effect's value is applied.
    Operation {
        /// On or off; the medals and the loss use it.
        Flag = 1,
        Add = 2,
        Set = 4,
        Build = 8,
    }
}

/// A territory to test (`+0x7f0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Territory {
    All,
    None,
    /// The territory's id.
    One(u32),
}

/// The right side of a condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operand {
    Value(i32),
    /// The current value of what an effect of this kind changes: a variable
    /// or a modifier of the object tested, or of the game.
    Current(Action),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    pub kind: i32,
    pub measure: Measure,
    /// As stored; [`Condition::effective_comparison`] is the one that counts.
    pub comparison: Comparison,
    pub operand: Operand,
    pub join: Join,
    /// City or territory ids of a connection. Other kinds leave stale or
    /// uninitialized words here.
    pub places: [i32; 2],
    /// The cargo's name, for a kind that has one.
    pub cargo: Option<Vec<u8>>,
}

impl Condition {
    pub fn effective_comparison(&self) -> Comparison {
        if self.measure.is_flag() {
            Comparison::Equal
        } else {
            self.comparison
        }
    }
}

/// Joins the results of an event's conditions as the evaluator does. `None`
/// for a join it does not know, which the evaluator itself skips.
pub fn combine(results: &[(Join, bool)]) -> Option<bool> {
    let mut all = true;
    for (index, &(join, result)) in results.iter().enumerate() {
        all = match (index, join) {
            (0, _) | (_, Join::Start) => result,
            (_, Join::And) => all & result,
            (_, Join::Or) => all | result,
            (_, Join::Unknown(_)) => return None,
        };
    }
    Some(all)
}

/// Where a building effect builds, in map cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Site {
    pub count: u8,
    pub x: u16,
    pub y: u16,
    pub radius: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    pub kind: i32,
    pub action: Action,
    pub value: i32,
    pub operation: Operation,
    /// Years and months after which the effect is undone; `None` when it stays.
    pub lasts: Option<(i32, i32)>,
    /// For [`Action::AddBuilding`] only.
    pub site: Option<Site>,
    /// The cargo, locomotive or building, for a kind that has one.
    pub name: Option<Vec<u8>>,
}

/// The effects of one answer; an event without a choice uses the first list.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectList {
    pub target: Target,
    pub territory: i32,
    /// Each object is changed once per event, however many tests held.
    pub once_per_object: bool,
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioEvent {
    /// The event's id: its slot in the collection.
    pub id: usize,
    /// Raw bytes up to the first zero, as every text here.
    pub name: Vec<u8>,
    /// Message text. `[10014]` stands for the current value of the measure of
    /// kind 14, and so for every kind; `~~20000` to `~~20005` in it choose a
    /// form.
    pub text: Vec<u8>,
    /// The second text of a newspaper.
    pub headline: Vec<u8>,
    pub answers: [Vec<u8>; 4],
    pub display: Display,
    pub trigger: Trigger,
    pub mode: Mode,
    /// Stops after the first time its conditions hold.
    pub once: bool,
    pub companies: Tested,
    pub players: Tested,
    pub territory: Territory,
    pub conditions: Vec<Condition>,
    pub effects: [EffectList; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scenario {
    /// In the order the game evaluates them within one trigger.
    pub events: Vec<ScenarioEvent>,
    /// Offset after the section's closing tag.
    pub end_offset: usize,
}

struct Reader<'a> {
    bytes: &'a [u8],
    off: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Option<&'a [u8]> {
        let end = self.off.checked_add(len)?;
        let out = self.bytes.get(self.off..end)?;
        self.off = end;
        Some(out)
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    fn u32(&mut self) -> Option<u32> {
        self.i32().map(|value| value as u32)
    }

    fn tag(&mut self, expected: u32) -> Option<()> {
        (self.u32()? == expected).then_some(())
    }

    /// A count of entries of at least `size` bytes, bounded by what is left.
    fn count(&mut self, size: usize) -> Option<usize> {
        let count = self.u32()? as usize;
        (count.checked_mul(size)? <= self.bytes.len() - self.off).then_some(count)
    }

    fn name(&mut self, present: bool) -> Option<Option<Vec<u8>>> {
        if present {
            self.take(NAME_BYTES).map(|raw| Some(text(raw)))
        } else {
            Some(None)
        }
    }
}

fn text(field: &[u8]) -> Vec<u8> {
    let end = field.iter().position(|b| *b == 0).unwrap_or(field.len());
    field[..end].to_vec()
}

fn condition(r: &mut Reader) -> Option<Condition> {
    let kind = r.i32()?;
    let comparison = Comparison::from(r.u8()?);
    let is_current = r.i32()? != 0;
    let value = r.i32()?;
    let join = Join::from(r.u8()?);
    let places = [r.i32()?, r.i32()?];
    Some(Condition {
        kind,
        measure: Measure::from_kind(kind),
        comparison,
        operand: if is_current {
            Operand::Current(Action::from_kind(value))
        } else {
            Operand::Value(value)
        },
        join,
        places,
        cargo: r.name(condition_names_cargo(kind))?,
    })
}

fn effect(r: &mut Reader) -> Option<Effect> {
    let kind = r.i32()?;
    let value = r.i32()?;
    let operation = Operation::from(r.u8()?);
    let (years, months) = (r.i32()?, r.i32()?);
    // Written as words from the byte and half-word fields at `+0x11`, so only
    // the low part of each belongs to the field.
    let site = Site {
        count: r.u32()? as u8,
        x: r.u32()? as u16,
        y: r.u32()? as u16,
        radius: r.u32()? as u16,
    };
    r.take(12)?;
    let action = Action::from_kind(kind);
    Some(Effect {
        kind,
        action,
        value,
        operation,
        lasts: (years != -1 || months != -1).then_some((years, months)),
        site: matches!(action, Action::AddBuilding(_)).then_some(site),
        name: r.name(effect_has_name(kind))?,
    })
}

fn event(record: &EventRecord, r: &mut Reader) -> Option<ScenarioEvent> {
    if record.data.len() != EVENT_BLOB_BYTES || !VERSIONS.contains(&r.u32()?) {
        return None;
    }
    let conditions = (0..r.count(22)?)
        .map(|_| condition(r))
        .collect::<Option<Vec<_>>>()?;
    r.tag(LISTS_TAG)?;
    let mut lists: [Vec<Effect>; 4] = Default::default();
    for list in &mut lists {
        *list = (0..r.count(45)?)
            .map(|_| effect(r))
            .collect::<Option<Vec<_>>>()?;
    }
    r.tag(LISTS_END)?;

    let data = &record.data;
    let word = |off: usize| i32::from_le_bytes(std::array::from_fn(|i| data[off + i]));
    let field = |off: usize, len: usize| text(&data[off..off + len]);
    let mut index = 0;
    let effects = lists.map(|effects| {
        let list = EffectList {
            target: Target::from(data[0x7fb + index]),
            territory: word(0x80f + 4 * index),
            once_per_object: word(0x7ff + 4 * index) != 0,
            effects,
        };
        index += 1;
        list
    });
    Some(ScenarioEvent {
        id: record.slot,
        name: field(0x18, 200),
        text: field(0xe0, 801),
        headline: field(0x401, 201),
        answers: std::array::from_fn(|i| field(0x4ca + 201 * i, 201)),
        display: Display::from(data[0x7ee]),
        trigger: Trigger::from(data[0x7ef]),
        mode: Mode::from(data[0x7f4]),
        once: word(0x7f5) != 0,
        companies: Tested::from(data[0x7f9]),
        players: Tested::from(data[0x7fa]),
        territory: match word(0x7f0) {
            0 => Territory::All,
            99 => Territory::None,
            id => Territory::One(id as u32),
        },
        conditions,
        effects,
    })
}

/// The slots in evaluation order: the list of level 2, which the loop at
/// `0x00432f40` walks. Each level is a triple (present, first slot, last slot)
/// followed, when present, by a triple (unused, previous, next) per slot.
fn order(bytes: &[u8], collection: &EventCollection) -> Option<Vec<usize>> {
    let mut r = Reader {
        bytes,
        off: collection.section_offset.checked_add(LEVELS)?,
    };
    r.take(12)?;
    let table = collection.capacity.checked_mul(12)?;
    if r.i32()? != 0 {
        r.take(table)?;
    }
    r.take(8)?;
    if r.i32()? == 0 {
        // No list: the slots as they lie. No shipped map with events does this.
        return Some(collection.records.iter().map(|rec| rec.slot).collect());
    }
    let mut slot = r.u32()? as usize;
    let last = r.u32()? as usize;
    let links = r.take(table)?;
    let mut slots = Vec::with_capacity(collection.records.len());
    while slot != 0 {
        if slots.len() == collection.records.len() {
            return None;
        }
        slots.push(slot);
        let next = links.get(slot.checked_mul(12)? + 8..slot * 12 + 12)?;
        slot = u32::from_le_bytes(next.try_into().ok()?) as usize;
    }
    (slots.len() == collection.records.len() && slots.last().copied().unwrap_or(0) == last)
        .then_some(slots)
}

/// Reads the events with their conditions and effects. `None` when the section
/// is missing or any byte of it does not fit the layout.
pub fn read_scenario(bytes: &[u8]) -> Option<Scenario> {
    crate::formats::meaning(bytes)?;
    read_any(bytes)
}

/// The same of any version, for whoever asks what a file has.
pub(crate) fn read_any(bytes: &[u8]) -> Option<Scenario> {
    let collection = super::read(bytes)?;
    let mut r = Reader {
        bytes,
        off: collection.end_offset.checked_add(4)?,
    };
    let mut events = collection
        .records
        .iter()
        .map(|record| event(record, &mut r).map(Some))
        .collect::<Option<Vec<_>>>()?;
    r.tag(SECTION_END)?;
    if GmpMap::peek_version(bytes) == Some(V9901) {
        let all = events.iter_mut().flatten();
        let lists = all.flat_map(|event| &mut event.effects);
        for effect in lists.flat_map(|list| &mut list.effects) {
            if let Some(action) = Action::of_a_locomotive_in_1_06(effect.kind) {
                effect.action = action;
            }
        }
    }
    let events = order(bytes, &collection)?
        .into_iter()
        .map(|slot| {
            let at = collection.records.iter().position(|rec| rec.slot == slot)?;
            events[at].take()
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Scenario {
        events,
        end_offset: r.off,
    })
}
