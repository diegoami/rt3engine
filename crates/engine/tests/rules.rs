//! The evaluation of a scenario's own rules (#372): the evaluator over authored
//! events, and the medals of the three reference scenarios from authored facts.
//! The latter need the installation and skip themselves without `RT3_HOME`.

use std::collections::HashMap;

use engine::rules::{Facts, Party, Question, Rules, State, Verdict};
use rt3_kit::events::kind::{Action, Haul, Measure, Medal, Owner, Period};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join, Mode, Operand, Operation, Scenario,
    ScenarioEvent, Target, Territory, Tested, Trigger,
};

/// Facts written down: a date and what each measure gives.
#[derive(Default)]
struct Book {
    start: i32,
    date: (i32, i32),
    companies: Vec<Party>,
    territories: Vec<i32>,
    values: HashMap<String, i64>,
}

impl Book {
    fn new(start: i32) -> Book {
        Book {
            start,
            date: (start, 1),
            companies: vec![Party { id: 1, human: true }],
            ..Book::default()
        }
    }

    fn at(mut self, year: i32, month: i32) -> Book {
        self.date = (year, month);
        self
    }

    fn with(mut self, measure: Measure, value: i64) -> Book {
        self.values.insert(format!("{measure:?}"), value);
        self
    }

    /// Loads of one cargo, from or to one territory.
    fn hauled(mut self, haul: Haul, cargo: &str, territory: Option<i32>, loads: i64) -> Book {
        self.values
            .insert(format!("{haul:?} {cargo} {territory:?}"), loads);
        self
    }
}

impl Facts for Book {
    fn start_year(&self) -> i32 {
        self.start
    }
    fn date(&self) -> (i32, i32) {
        self.date
    }
    fn companies(&self) -> Vec<Party> {
        self.companies.clone()
    }
    fn players(&self) -> Vec<Party> {
        vec![Party { id: 1, human: true }]
    }
    fn chairman(&self, company: i32) -> Option<Party> {
        (company == 1).then_some(Party { id: 1, human: true })
    }
    fn territories(&self) -> Vec<i32> {
        self.territories.clone()
    }
    fn value(&self, question: &Question) -> Option<i64> {
        let key = match question.measure {
            Measure::CargoLoads(haul, Period::LifeToDate, _) => {
                let cargo = String::from_utf8_lossy(question.cargo.expect("a cargo"));
                format!("{haul:?} {cargo} {:?}", question.subject.territory)
            }
            measure => format!("{measure:?}"),
        };
        self.values.get(&key).copied()
    }
}

fn condition(join: Join, measure: Measure, comparison: Comparison, operand: i32) -> Condition {
    Condition {
        kind: 0,
        measure,
        comparison,
        operand: Operand::Value(operand),
        join,
        places: [0, 0],
        cargo: None,
    }
}

fn list(target: Target, effects: &[(Action, Operation, i32)]) -> EffectList {
    EffectList {
        target,
        territory: 0,
        once_per_object: false,
        effects: effects
            .iter()
            .map(|(action, operation, value)| Effect {
                kind: 0,
                action: *action,
                value: *value,
                operation: *operation,
                lasts: None,
                site: None,
                name: None,
            })
            .collect(),
    }
}

/// A one-time event of the month's end, for all.
fn event(id: usize, conditions: Vec<Condition>, effects: EffectList) -> ScenarioEvent {
    let none = || list(Target::Tested, &[]);
    ScenarioEvent {
        id,
        name: Vec::new(),
        text: Vec::new(),
        headline: Vec::new(),
        answers: Default::default(),
        display: Display::Dialog,
        trigger: Trigger::MonthEnd,
        mode: Mode::SinglePlayer,
        once: true,
        companies: Tested::All,
        players: Tested::All,
        territory: Territory::All,
        conditions,
        effects: [effects, none(), none(), none()],
    }
}

fn rules(events: Vec<ScenarioEvent>) -> Rules {
    Rules::new(Scenario {
        events,
        end_offset: 0,
    })
}

const GOLD: Verdict = Verdict::Won(Medal::Gold);
const SILVER: Verdict = Verdict::Won(Medal::Silver);
const BRONZE: Verdict = Verdict::Won(Medal::Bronze);
const CASH: Measure = Measure::CompanyCash;
const DEBT: Measure = Measure::CompanyDebt;

fn win(medal: Medal) -> EffectList {
    list(Target::Tested, &[(Action::Win(medal), Operation::Flag, 1)])
}

#[test]
fn an_unknown_measure_answers_only_where_it_does_not_matter() {
    use Comparison::AtLeast;
    let judged = |join, book: Book| {
        let conditions = vec![
            condition(Join::Start, CASH, AtLeast, 10),
            condition(join, DEBT, AtLeast, 1),
        ];
        let rules = rules(vec![event(7, conditions, win(Medal::Gold))]);
        let mut state = State::default();
        rules.evaluate(Trigger::MonthEnd, &book, &mut state);
        (state.verdict(), state.unanswered().collect::<Vec<_>>())
    };
    let book = |cash| Book::new(1850).with(CASH, cash);
    assert_eq!(judged(Join::And, book(10)), (None, vec![7]));
    assert_eq!(judged(Join::And, book(9)), (None, vec![]));
    assert_eq!(judged(Join::Or, book(10)), (Some(GOLD), vec![]));
    assert_eq!(judged(Join::Or, book(9)), (None, vec![7]));
    assert_eq!(
        judged(Join::And, book(10).with(DEBT, 1)),
        (Some(GOLD), vec![])
    );
}

#[test]
fn conditions_fold_from_left_to_right() {
    use Comparison::Equal;
    // (no or yes) and no, where precedence would give no or (yes and no).
    let part =
        |join, yes: bool| condition(join, Measure::CurrentYear, Equal, 1850 + i32::from(!yes));
    let held = |parts: Vec<Condition>| {
        let mut state = State::default();
        let rules = rules(vec![event(1, parts, win(Medal::Gold))]);
        rules.evaluate(Trigger::MonthEnd, &Book::new(1850), &mut state);
        state.verdict().is_some()
    };
    assert!(!held(vec![
        part(Join::And, true),
        part(Join::Or, true),
        part(Join::And, false),
    ]));
    assert!(held(vec![
        part(Join::And, false),
        part(Join::And, false),
        part(Join::Start, true),
    ]));
}

#[test]
fn the_first_verdict_stands_and_ends_the_evaluation() {
    let always = || {
        vec![condition(
            Join::Start,
            Measure::Always,
            Comparison::Equal,
            0,
        )]
    };
    let rules = rules(vec![
        event(3, always(), win(Medal::Silver)),
        event(1, always(), win(Medal::Gold)),
    ]);
    let mut state = State::default();
    let book = Book::new(1850);
    assert!(rules
        .evaluate(Trigger::YearEnd, &book, &mut state)
        .is_empty());
    // An event of no territory at all is not tested where every class is asked
    // for, unless it leaves the territories out.
    rules.evaluate(Trigger::MonthEnd, &book, &mut state);
    assert_eq!(state.verdict(), None);
    let book = Book {
        territories: vec![1],
        ..book
    };
    let fired = rules.evaluate(Trigger::MonthEnd, &book, &mut state);
    assert_eq!(fired.len(), 1);
    assert_eq!(state.verdict(), Some(SILVER));
    assert!(rules
        .evaluate(Trigger::MonthEnd, &book, &mut state)
        .is_empty());
}

#[test]
fn variables_are_kept_by_owner_and_a_one_time_event_holds_once() {
    let year = |at| condition(Join::Start, Measure::CurrentYear, Comparison::AtLeast, at);
    let count = Action::Variable(Owner::Company, 1);
    let mut repeats = event(
        1,
        vec![
            year(1850),
            condition(Join::And, Measure::ForceCompanies, Comparison::Equal, 1),
        ],
        list(Target::Tested, &[(count, Operation::Add, 2)]),
    );
    repeats.once = false;
    let once = event(
        2,
        vec![year(1850)],
        list(
            Target::AllCompanies,
            &[
                (Action::Variable(Owner::Player, 3), Operation::Set, 9),
                (Action::CompanyCash, Operation::Add, 500),
            ],
        ),
    );
    let gold = event(
        3,
        vec![condition(
            Join::Start,
            Measure::Variable(Owner::Company, 1),
            Comparison::AtLeast,
            4,
        )],
        win(Medal::Gold),
    );
    let rules = rules(vec![repeats, once, gold]);
    let mut state = State::default();
    let mut book = Book::new(1850);
    book.companies.push(Party {
        id: 2,
        human: false,
    });
    let fired = rules.evaluate(Trigger::MonthEnd, &book, &mut state);
    // Once for each company, the last first; then once for all.
    assert_eq!(fired.iter().map(|f| f.event).collect::<Vec<_>>(), [1, 1, 2]);
    let left = &fired[2].changes;
    assert_eq!(left.len(), 2, "each company's cash is the caller's");
    assert_eq!(left[0].subject.company.map(|c| c.id), Some(2));
    assert_eq!(left[1].value, 500);
    assert_eq!(
        state.canonical(),
        "done 2\nvariable 1 1 1 2\nvariable 1 2 1 2\nvariable 2 1 3 9\n"
    );
    let fired = rules.evaluate(Trigger::MonthEnd, &book, &mut state);
    assert_eq!(fired.iter().map(|f| f.event).collect::<Vec<_>>(), [1, 1, 3]);
    assert_eq!(state.verdict(), Some(GOLD));
}

#[test]
fn a_verdict_needs_what_its_variables_need() {
    let set = event(
        1,
        vec![condition(Join::Start, DEBT, Comparison::Equal, 0)],
        list(
            Target::Game,
            &[(Action::Variable(Owner::Game, 2), Operation::Set, 1)],
        ),
    );
    let gold = event(
        2,
        vec![
            condition(Join::Start, Measure::YearsElapsed, Comparison::AtLeast, 5),
            condition(
                Join::And,
                Measure::Variable(Owner::Game, 2),
                Comparison::Equal,
                1,
            ),
            condition(Join::And, CASH, Comparison::AtLeast, 1),
        ],
        win(Medal::Gold),
    );
    let rules = rules(vec![set, gold]);
    assert_eq!(rules.verdicts(), [GOLD]);
    assert_eq!(rules.needs(GOLD), [CASH, DEBT]);
    assert!(rules.needs(Verdict::Lost).is_empty());
}

#[test]
fn a_choice_is_reported_and_answers_nothing() {
    let mut asked = event(
        1,
        vec![condition(
            Join::Start,
            Measure::CurrentYear,
            Comparison::Equal,
            1850,
        )],
        win(Medal::Gold),
    );
    asked.display = Display::Choice;
    let mut state = State::default();
    let fired = rules(vec![asked]).evaluate(Trigger::MonthEnd, &Book::new(1850), &mut state);
    assert!(fired[0].choice && fired[0].changes.is_empty());
    assert_eq!(state.verdict(), None);
}

/// A medal behind a variable that only the answer to a choice would set cannot be
/// won while no choice is answered, and is not said to be within reach.
#[test]
fn a_medal_behind_a_choice_is_not_answerable() {
    let company = |number| Measure::Variable(Owner::Company, number);
    let asks = |measure, value| condition(Join::And, measure, Comparison::Equal, value);
    let sets = |number, value| {
        let action = Action::Variable(Owner::Company, number);
        list(Target::Tested, &[(action, Operation::Set, value)])
    };
    let known = |_: Measure, _: Option<&[u8]>| true;
    let medal = event(1, vec![asks(company(2), 1)], win(Medal::Silver));
    let line = event(2, vec![asks(company(1), 3)], sets(2, 1));
    let mut start = event(3, vec![asks(Measure::Always, 0)], sets(1, 3));
    let silver = Verdict::Won(Medal::Silver);
    let all = |start: &ScenarioEvent| rules(vec![medal.clone(), line.clone(), start.clone()]);
    assert!(all(&start).answerable(silver, known));
    start.display = Display::Choice;
    assert!(!all(&start).answerable(silver, known));
    // A dialog's further lists are an unanswered choice's too.
    start.display = Display::Dialog;
    start.effects.swap(0, 1);
    assert!(!all(&start).answerable(silver, known));
}

fn shipped(map: &str) -> Option<Rules> {
    let home = std::env::var_os("RT3_HOME")?;
    let path = std::path::Path::new(&home).join(format!("maps/{map}.gmp"));
    let bytes = std::fs::read(path).expect("a shipped map");
    Some(Rules::new(
        rt3_kit::events::read_scenario(&bytes).expect("its events"),
    ))
}

/// The verdict of one moment from a fresh state.
fn judge(rules: &Rules, trigger: Trigger, book: &Book) -> Option<Verdict> {
    let mut state = State::default();
    rules.evaluate(trigger, book, &mut state);
    state.verdict()
}

const JOINED: Measure = Measure::CityToCity { by_company: true };

#[test]
fn go_west_gives_its_medals_before_each_deadline_year() {
    let Some(rules) = shipped("Go West!") else {
        eprintln!("RT3_HOME unset; skipping the rules of Go West!");
        return;
    };
    for verdict in [GOLD, SILVER, BRONZE] {
        assert_eq!(rules.needs(verdict), [JOINED]);
    }
    let end = |year, joined| {
        let book = Book::new(1840).at(year, 12).with(JOINED, joined);
        judge(&rules, Trigger::MonthEnd, &book)
    };
    assert_eq!(end(1840, 1), Some(GOLD));
    assert_eq!(end(1855, 1), Some(GOLD));
    assert_eq!(end(1856, 1), Some(SILVER));
    assert_eq!(end(1860, 1), Some(SILVER));
    assert_eq!(end(1861, 1), Some(BRONZE));
    assert_eq!(end(1865, 1), Some(BRONZE));
    assert_eq!(end(1866, 1), None);
    assert_eq!(end(1855, 0), None);
    let begin = |year| {
        let book = Book::new(1840).at(year, 1).with(JOINED, 0);
        judge(&rules, Trigger::MonthBeginning, &book)
    };
    assert_eq!(begin(1865), None);
    assert_eq!(begin(1866), Some(Verdict::Lost));
}

#[test]
fn germantown_asks_for_value_profit_and_the_last_company() {
    let Some(rules) = shipped("Germantown") else {
        eprintln!("RT3_HOME unset; skipping the rules of Germantown");
        return;
    };
    let profit = Measure::CompanyIndustryProfit(Period::LifeToDate);
    let book = |year, value: i64, earned: i64, left| {
        Book::new(1850)
            .at(year, 12)
            .with(JOINED, 1)
            .with(Measure::CityToCity { by_company: false }, 1)
            .with(Measure::CompanyBookValue, value * 1_000_000)
            .with(profit, earned * 1_000_000)
            .with(Measure::Companies, left)
    };
    let end = |book: Book| judge(&rules, Trigger::YearEnd, &book);
    assert_eq!(end(book(1872, 216, 145, 1)), Some(GOLD));
    assert_eq!(end(book(1872, 216, 145, 2)), None);
    assert_eq!(end(book(1880, 216, 145, 2)), Some(SILVER));
    assert_eq!(end(book(1880, 40, 9, 1)), Some(SILVER));
    assert_eq!(end(book(1880, 25, 4, 1)), Some(BRONZE));
    assert_eq!(end(book(1880, 9, 145, 1)), None);
    assert_eq!(
        judge(&rules, Trigger::YearBeginning, &book(1881, 9, 0, 1)),
        Some(Verdict::Lost)
    );
    // Without the number of companies gold is not given, and that is known.
    let mut unknown = book(1872, 216, 145, 1);
    unknown.values.remove(&format!("{:?}", Measure::Companies));
    let mut state = State::default();
    rules.evaluate(Trigger::YearEnd, &unknown, &mut state);
    assert_eq!(state.verdict(), None);
    assert_eq!(state.unanswered().count(), 1);
}

#[test]
fn texas_tea_counts_loads_cash_and_the_owners_worth() {
    let Some(rules) = shipped("Texas Tea") else {
        eprintln!("RT3_HOME unset; skipping the rules of Texas Tea");
        return;
    };
    const MILLION: i64 = 1_000_000;
    let book = |year, cash, oil, coffee, worth| {
        let mut book = Book::new(1888)
            .at(year, 12)
            .with(CASH, cash)
            .with(Measure::PlayerNetWorth, worth);
        book.territories = vec![1, 2];
        for haul in [Haul::Company, Haul::Game] {
            for territory in [None, Some(1), Some(2)] {
                book = book.hauled(haul, "Oil", territory, oil);
            }
        }
        // Only what left Mexico counts, wherever else coffee was loaded.
        book.hauled(Haul::FromTerritory, "Coffee", Some(1), 99)
            .hauled(Haul::FromTerritory, "Coffee", Some(2), coffee)
    };
    let week = |book: Book| judge(&rules, Trigger::WeekEnd, &book);
    let year = |book: Book| judge(&rules, Trigger::YearEnd, &book);
    let worth = 15 * MILLION;
    assert_eq!(week(book(1910, worth, 50, 30, worth)), Some(GOLD));
    assert_eq!(week(book(1910, worth - 1, 50, 30, worth)), None);
    assert_eq!(week(book(1910, worth, 49, 30, worth)), None);
    assert_eq!(week(book(1910, worth, 50, 29, worth)), None);
    assert_eq!(week(book(1910, worth, 50, 30, worth - 1)), None);
    assert_eq!(year(book(1917, worth, 50, 30, 0)), None);
    assert_eq!(year(book(1918, worth, 50, 30, 0)), Some(SILVER));
    assert_eq!(year(book(1918, worth, 50, 29, 0)), Some(BRONZE));
    assert_eq!(year(book(1918, worth, 49, 30, 0)), None);
    assert_eq!(
        judge(&rules, Trigger::YearBeginning, &book(1919, 0, 0, 0, 0)),
        Some(Verdict::Lost)
    );
}
