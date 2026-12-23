use super::kind::{scope, Action, Haul, Measure, Medal, Owner, Period};
use super::scenario::*;
use super::{read_scenario, EVENT_BLOB_BYTES};
use std::path::{Path, PathBuf};

fn words(out: &mut Vec<u8>, values: &[i32]) {
    for value in values {
        out.extend_from_slice(&value.to_le_bytes());
    }
}

fn named(out: &mut Vec<u8>, name: &[u8]) {
    let mut field = [0u8; 100];
    field[..name.len()].copy_from_slice(name);
    out.extend_from_slice(&field);
}

fn put_condition(out: &mut Vec<u8>, kind: i32, comparison: u8, value: i32, join: u8) {
    words(out, &[kind]);
    out.push(comparison);
    words(out, &[0, value]);
    out.push(join);
    words(out, &[25, 60]);
}

fn put_effect(out: &mut Vec<u8>, kind: i32, value: i32, operation: u8, lasts: [i32; 2]) {
    words(out, &[kind, value]);
    out.push(operation);
    words(out, &lasts);
    // Count 4, x 7, y 9, radius 3, each with the next field above it.
    words(out, &[0x0704, 0x0009_0007, 0x0003_0009, 3]);
    out.extend_from_slice(&[0; 12]);
}

fn blob(name: &[u8]) -> Vec<u8> {
    let mut blob = vec![0u8; EVENT_BLOB_BYTES];
    blob[0x18..0x18 + name.len()].copy_from_slice(name);
    blob[0xe0..0xe4].copy_from_slice(b"text");
    blob[0x401..0x405].copy_from_slice(b"head");
    blob[0x725..0x729].copy_from_slice(b"four");
    blob[0x7ee] = 1;
    blob[0x7ef] = 3;
    blob[0x7f0] = 2;
    blob[0x7f4] = 77;
    blob[0x7f5] = 1;
    blob[0x7f9] = 1;
    blob[0x7fa] = 2;
    blob[0x7fc] = 5;
    blob[0x803] = 1;
    blob[0x813] = 6;
    blob
}

/// Two events in slots 1 and 2, evaluated 2 then 1.
fn section() -> Vec<u8> {
    let mut out = vec![0u8; 0x3000];
    words(&mut out, &[0x32dc, 0x4e99, 1001, 0, 6, 10, 20, 3, 2, 0]);
    words(&mut out, &[1, 0, 0, 0, 0, 0, 1, 2, 1]);
    words(&mut out, &[0, 0, 0, 0, 2, 0, 0, 0, 1]); // level 2: slot, previous, next
    words(&mut out, &[0, 0, 0]);
    out.push(0b001);
    for name in [b"first", b"other"] {
        out.extend_from_slice(&[0; 6]);
        out.extend_from_slice(&(EVENT_BLOB_BYTES as u16).to_le_bytes());
        out.extend_from_slice(&blob(name));
    }
    words(&mut out, &[0x4e9a]);

    words(&mut out, &[0x526f, 4]);
    put_condition(&mut out, 864, 4, 1, 2);
    put_condition(&mut out, 339, 4, 50, 0);
    named(&mut out, b"Oil");
    put_condition(&mut out, 900, 9, -3, 7);
    words(&mut out, &[14]);
    out.push(3);
    words(&mut out, &[1, 43]);
    out.push(1);
    words(&mut out, &[0, 0]);
    words(&mut out, &[0x4eb8, 2]);
    put_effect(&mut out, 6, 1, 1, [-1, -1]);
    put_effect(&mut out, 548, 0, 8, [1, 6]);
    named(&mut out, b"Oil Well");
    words(&mut out, &[1]);
    put_effect(&mut out, 29, 5, 3, [-1, -1]);
    words(&mut out, &[0, 0, 0x4eb9]);

    words(&mut out, &[0x526e, 0, 0x4eb8, 0, 0, 0, 0, 0x4eb9, 0x4e9b]);
    out
}

#[test]
fn reads_every_field_and_keeps_unknown_kinds() {
    let bytes = section();
    let scenario = read_scenario(&bytes).expect("scenario");
    assert_eq!(scenario.end_offset, bytes.len());
    let ids: Vec<_> = scenario.events.iter().map(|e| e.id).collect();
    assert_eq!(ids, [2, 1], "evaluation order");

    let event = &scenario.events[1];
    assert_eq!(event.name, b"first");
    assert_eq!(event.text, b"text");
    assert_eq!(event.headline, b"head");
    assert_eq!(event.answers[3], b"four");
    assert_eq!(event.display, Display::Choice);
    assert_eq!(event.trigger, Trigger::MonthEnd);
    assert_eq!(event.mode, Mode::Unknown(77));
    assert!(event.once);
    assert_eq!(event.companies, Tested::All);
    assert_eq!(event.players, Tested::Human);
    assert_eq!(event.territory, Territory::One(2));

    let [link, oil, odd, cash] = &event.conditions[..] else {
        panic!("four conditions");
    };
    assert_eq!(link.measure, Measure::CityToCity { by_company: true });
    assert_eq!(link.places, [25, 60]);
    assert_eq!(link.comparison, Comparison::AtLeast);
    assert_eq!(link.effective_comparison(), Comparison::Equal);
    assert_eq!(
        oil.measure,
        Measure::CargoLoads(Haul::Company, Period::LifeToDate, 25)
    );
    assert_eq!(oil.cargo.as_deref(), Some(&b"Oil"[..]));
    assert_eq!(oil.operand, Operand::Value(50));
    assert_eq!(odd.measure, Measure::Unknown(900));
    assert_eq!(odd.comparison, Comparison::Unknown(9));
    assert_eq!(odd.join, Join::Unknown(7));
    assert_eq!(cash.measure, Measure::CompanyCash);
    assert_eq!(
        cash.operand,
        Operand::Current(Action::Variable(Owner::Company, 1))
    );

    let [gold, well] = &event.effects[0].effects[..] else {
        panic!("two effects");
    };
    assert_eq!(gold.action, Action::Win(Medal::Gold));
    assert_eq!(gold.operation, Operation::Flag);
    assert_eq!((gold.lasts, gold.site), (None, None));
    assert_eq!(well.name.as_deref(), Some(&b"Oil Well"[..]));
    assert_eq!(well.lasts, Some((1, 6)));
    let site = Site {
        count: 4,
        x: 7,
        y: 9,
        radius: 3,
    };
    assert_eq!(well.site, Some(site));
    let second = &event.effects[1];
    assert_eq!(second.target, Target::Territories);
    assert_eq!(second.territory, 6);
    assert!(second.once_per_object && !event.effects[0].once_per_object);
    assert_eq!(second.effects[0].action, Action::Unknown(29));
    assert_eq!(second.effects[0].operation, Operation::Unknown(3));
}

#[test]
fn rejects_truncated_and_misframed_sections() {
    let bytes = section();
    let lists = bytes.windows(4).position(|w| w == 0x526fu32.to_le_bytes());
    let lists = lists.unwrap();
    for end in lists - 8..bytes.len() {
        assert!(read_scenario(&bytes[..end]).is_none(), "accepted {end}");
    }
    let changed = |at: usize, value: u32| {
        let mut broken = bytes.clone();
        broken[at..at + 4].copy_from_slice(&value.to_le_bytes());
        read_scenario(&broken)
    };
    assert!(changed(lists, 0x5270).is_none(), "unknown list version");
    assert!(changed(lists + 4, u32::MAX).is_none(), "condition count");
    assert!(changed(bytes.len() - 8, 0).is_none(), "end of lists");
    assert!(changed(bytes.len() - 4, 0).is_none(), "end of section");
    // Slot 2's link back to slot 1 turned on itself: a loop, not an order.
    let next_of_2 = 0x3000 + 40 + 36 + 2 * 12 + 8;
    assert!(changed(next_of_2, 2).is_none(), "looping order");
}

#[test]
fn conditions_join_left_to_right() {
    use Join::*;
    assert_eq!(combine(&[]), Some(true));
    // The first join is not used.
    assert_eq!(combine(&[(And, false)]), Some(false));
    assert_eq!(combine(&[(Or, false), (And, true)]), Some(false));
    // (true or false) and false: no precedence of "and".
    let mixed = [(Start, true), (Or, false), (And, false)];
    assert_eq!(combine(&mixed), Some(false));
    assert_eq!(combine(&[(And, false), (Start, true)]), Some(true));
    assert_eq!(combine(&[(And, true), (Unknown(3), true)]), None);
}

#[test]
fn comparisons_hold_as_the_evaluator_decides() {
    use Comparison::*;
    let held = |c: Comparison| [1, 2, 3].map(|n| c.holds(n, 2).unwrap());
    assert_eq!(held(Equal), [false, true, false]);
    assert_eq!(held(NotEqual), [true, false, true]);
    assert_eq!(held(Greater), [false, false, true]);
    assert_eq!(held(Less), [true, false, false]);
    assert_eq!(held(AtLeast), [false, true, true]);
    assert_eq!(held(AtMost), [true, true, false]);
    assert_eq!(Highest.holds(1, 1), None);
}

fn install() -> Option<PathBuf> {
    let home = std::env::var("RT3_HOME").ok();
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping install-backed event check");
    }
    home.map(PathBuf::from)
}

fn shipped_maps(home: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<_> = ["maps", "Data/Tutorial"]
        .iter()
        .flat_map(|dir| std::fs::read_dir(home.join(dir)).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "gmp"))
        .collect();
    paths.sort();
    paths
}

#[test]
fn decodes_every_shipped_scenario_to_the_next_section() {
    let Some(home) = install() else { return };
    let maps = shipped_maps(&home);
    assert_eq!(maps.len(), 43);
    let (mut events, mut conditions, mut effects) = (0, 0, 0);
    let mut unknown_actions = Vec::new();
    for path in &maps {
        let bytes = std::fs::read(path).unwrap();
        let scenario = read_scenario(&bytes).unwrap_or_else(|| panic!("{}", path.display()));
        // The next section's tag follows, so no byte is left over.
        let next = &bytes[scenario.end_offset..scenario.end_offset + 4];
        assert_eq!(next, 0x32e6u32.to_le_bytes(), "{}", path.display());
        for event in &scenario.events {
            events += 1;
            assert!(!matches!(event.trigger, Trigger::Unknown(_)));
            assert!(!matches!(event.display, Display::Unknown(_)));
            assert!(!matches!(event.mode, Mode::Unknown(_)));
            for tested in [event.companies, event.players] {
                assert!(!matches!(tested, Tested::Unknown(_) | Tested::One));
            }
            for condition in &event.conditions {
                conditions += 1;
                assert!(!matches!(condition.measure, Measure::Unknown(_)));
                assert!(!matches!(condition.comparison, Comparison::Unknown(_)));
                assert!(!matches!(condition.join, Join::Unknown(_)));
                assert!(condition.cargo.as_ref().is_none_or(|n| !n.is_empty()));
            }
            for list in &event.effects {
                assert!(!matches!(list.target, Target::Unknown(_)));
                for effect in &list.effects {
                    effects += 1;
                    assert!(!matches!(effect.operation, Operation::Unknown(_)));
                    assert!(effect.name.as_ref().is_none_or(|n| !n.is_empty()));
                    if let Action::Unknown(kind) = effect.action {
                        unknown_actions.push(kind);
                    }
                }
            }
        }
    }
    assert_eq!((events, conditions, effects), (1_169, 2_036, 1_487));
    assert_eq!(unknown_actions, [29], "effect kinds without a meaning");
}

/// A medal rule as measure, comparison and value; all joined by "and".
type Rule = (Trigger, Vec<(Measure, Comparison, i32)>);

fn rule(scenario: &Scenario, outcome: Action) -> Rule {
    let mut found = scenario.events.iter().filter(|event| {
        let list = &event.effects[0].effects;
        list.iter().any(|effect| effect.action == outcome)
    });
    let event = found.next().expect("an event with the outcome");
    assert!(found.next().is_none(), "one event with the outcome");
    assert!(event.once);
    let conditions = event.conditions.iter().enumerate().map(|(i, c)| {
        assert!(i == 0 || c.join == Join::And);
        let Operand::Value(value) = c.operand else {
            panic!("a plain value")
        };
        (c.measure, c.effective_comparison(), value)
    });
    (event.trigger, conditions.collect())
}

#[test]
fn reads_the_medal_rules_of_the_three_reference_scenarios() {
    use Comparison::*;
    use Measure::*;
    let Some(home) = install() else { return };
    let load = |name: &str| {
        let bytes = std::fs::read(home.join("maps").join(name)).unwrap();
        read_scenario(&bytes).unwrap()
    };
    let win = Action::Win;
    let linked = (CityToCity { by_company: true }, Equal, 1);

    let map = load("Go West!.gmp");
    for (medal, last_year) in [
        (Medal::Gold, 1855),
        (Medal::Silver, 1860),
        (Medal::Bronze, 1865),
    ] {
        let expected = vec![linked, (CurrentYear, AtMost, last_year)];
        assert_eq!(rule(&map, win(medal)), (Trigger::MonthEnd, expected));
    }
    let lose = vec![(CurrentYear, AtLeast, 1866)];
    assert_eq!(rule(&map, Action::Lose), (Trigger::MonthBeginning, lose));

    let map = load("Germantown.gmp");
    let industry = CompanyIndustryProfit(Period::LifeToDate);
    let gold = vec![
        (YearsElapsed, AtMost, 30),
        linked,
        (CompanyBookValue, AtLeast, 40_000_000),
        (industry, AtLeast, 10_000_000),
        (Companies, Equal, 1),
    ];
    let silver = vec![
        (YearsElapsed, AtLeast, 30),
        (CompanyBookValue, AtLeast, 25_000_000),
        linked,
        (industry, AtLeast, 5_000_000),
    ];
    let bronze = vec![
        (CityToCity { by_company: false }, Equal, 1),
        (YearsElapsed, Equal, 30),
        (CompanyBookValue, AtLeast, 10_000_000),
    ];
    for (medal, expected) in [
        (Medal::Gold, gold),
        (Medal::Silver, silver),
        (Medal::Bronze, bronze),
    ] {
        assert_eq!(rule(&map, win(medal)), (Trigger::YearEnd, expected));
    }
    let lose = vec![(YearsElapsed, Greater, 30)];
    assert_eq!(rule(&map, Action::Lose), (Trigger::YearBeginning, lose));

    let map = load("Texas Tea.gmp");
    let cash = (CompanyCash, AtLeast, 15_000_000);
    let oil = CargoLoads(Haul::Company, Period::LifeToDate, 25);
    let coffee = CargoLoads(Haul::FromTerritory, Period::LifeToDate, 10);
    let (oil, coffee) = ((oil, AtLeast, 50), (coffee, AtLeast, 30));
    let end = (YearsElapsed, AtLeast, 30);
    let worth = (PlayerNetWorth, AtLeast, 15_000_000);
    assert_eq!(
        rule(&map, win(Medal::Bronze)),
        (Trigger::YearEnd, vec![cash, oil, end])
    );
    assert_eq!(
        rule(&map, win(Medal::Silver)),
        (Trigger::YearEnd, vec![cash, oil, coffee, end])
    );
    assert_eq!(
        rule(&map, win(Medal::Gold)),
        (Trigger::WeekEnd, vec![cash, oil, coffee, worth])
    );
    let lose = vec![(YearsElapsed, AtLeast, 31)];
    assert_eq!(rule(&map, Action::Lose), (Trigger::YearBeginning, lose));
}

/// The executable's own table says which classes each condition kind reads and
/// which kinds are yes-or-no, and whom each effect kind can be kept for.
#[test]
fn condition_kinds_match_the_table_in_the_executable() {
    let Some(home) = install() else { return };
    let exe = std::fs::read(home.join("RT3.exe")).unwrap();
    let u32_at = |at: usize| u32::from_le_bytes(exe[at..at + 4].try_into().unwrap()) as usize;
    let pe = u32_at(0x3c);
    let sections = pe + 24 + (u32_at(pe + 20) & 0xffff);
    let count = u32_at(pe + 6) & 0xffff;
    let base = u32_at(pe + 24 + 28);
    let place = |address: usize| {
        let table = address - base;
        (0..count)
            .map(|i| sections + 40 * i)
            .map(|s| (u32_at(s + 12), u32_at(s + 16), u32_at(s + 20)))
            .find(|(start, size, _)| (*start..start + size).contains(&table))
            .map(|(start, _, raw)| table - start + raw)
            .expect("the section of the table")
    };
    let offset = place(0x5f3d98);
    for kind in 1..=872 {
        let row = offset + kind * 129;
        assert_eq!(u32_at(row), kind, "row number");
        let measure = Measure::from_kind(kind as i32);
        assert_eq!(measure.scope(), Some(exe[row + 0x6c]), "scope of {kind}");
        let flag = matches!(u32_at(row + 0x4c), 0 | 2 | 3);
        assert_eq!(measure.is_flag(), flag, "class of {kind}");
    }
    assert_eq!(Measure::Always.scope().unwrap() & scope::COMPANY, 1);
    let effects = place(0x61039c);
    for kind in (1..=0x265).filter(|kind| !matches!(Action::from_kind(*kind), Action::Unknown(_))) {
        let row = effects + kind as usize * 110;
        assert_eq!(u32_at(row), kind as usize, "row number");
        let scope = Action::from_kind(kind).scope();
        assert_eq!(scope, exe[row + 0x61], "scope of effect {kind}");
    }
}
