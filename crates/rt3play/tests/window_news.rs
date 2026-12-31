//! The map's news and choices in the window (#397), by mouse at 800 × 600: a sheet
//! for each thing said, the clock that waits, a long text turned by its arrows and by
//! the wheel, a choice and its answers, a message in the corner, and the list where it
//! is all read again. Over an authored map; and over two maps of the installation
//! with its art, a test that skips itself without `RT3_HOME`.

mod common;
use common::*;
use engine::rules::Rules;
use engine::session::{ScenarioRules, Session, RULES_VERSION};
use rt3_kit::events::kind::{Action, Belongings, Measure};
use rt3_kit::events::scenario::*;
use rt3play::chrome::{Control, Rect, Sheet};
use rt3play::clock::Speed;
use rt3play::news::Kind;

/// Ticks to a month of the shared map, and milliseconds to a tick of its clock.
const MONTH: u64 = 50;
const TICK: u64 = 500;

fn list(effects: Vec<(Action, i32)>) -> EffectList {
    let effect = |(action, value)| Effect {
        kind: 0,
        action,
        value,
        operation: Operation::Add,
        lasts: None,
        site: None,
        name: None,
    };
    EffectList {
        target: Target::Tested,
        territory: 0,
        once_per_object: false,
        effects: effects.into_iter().map(effect).collect(),
    }
}

fn event(id: usize, trigger: Trigger, display: Display, text: &str) -> ScenarioEvent {
    ScenarioEvent {
        id,
        name: Vec::new(),
        text: text.as_bytes().to_vec(),
        headline: Vec::new(),
        answers: Default::default(),
        display,
        trigger,
        mode: Mode::SinglePlayer,
        once: true,
        companies: Tested::All,
        players: Tested::All,
        territory: Territory::None,
        conditions: vec![Condition {
            kind: 0,
            measure: Measure::ForceCompanies,
            comparison: Comparison::Equal,
            operand: Operand::Value(1),
            join: Join::And,
            places: [0, 0],
            cargo: None,
        }],
        effects: std::array::from_fn(|_| list(Vec::new())),
    }
}

/// 60 sentences, each with its number, as long as the longest of the maps' texts.
fn long() -> String {
    let lines: Vec<String> = (1..=60).map(|n| format!("Line {n} ends.")).collect();
    lines.join(" ")
}

/// A map that tells and asks: at the founding a dialog and a long choice; as January
/// ends a newspaper and a message; and a status page.
fn told() -> Vec<ScenarioEvent> {
    let welcome = event(
        1,
        Trigger::CompanyStarted,
        Display::Dialog,
        "Welcome, [10125]!",
    );
    let mut choice = event(2, Trigger::CompanyStarted, Display::Choice, &long());
    choice.answers[0] = b"Take the gift, whatever it may cost us all in the end".to_vec();
    choice.answers[1] = b"Refuse it".to_vec();
    choice.effects[0] = list(vec![
        (Action::CompanyCash, 50_000),
        (Action::Modifier("fuel-cost"), 20),
    ]);
    let mut paper = event(
        3,
        Trigger::MonthEnd,
        Display::Newspaper,
        "Flood in [10007]!",
    );
    paper.headline = b"[10124] has [10014].\n\nAll is well.".to_vec();
    paper.effects[0] = list(vec![(Action::Destroy(Belongings::Track), 1)]);
    let note = event(
        4,
        Trigger::MonthEnd,
        Display::Message,
        "A word in the corner",
    );
    let page = event(
        5,
        Trigger::StatusPage,
        Display::Status,
        "Goal: [10031~~20004]",
    );
    vec![welcome, choice, paper, note, page]
}

fn game() -> Session {
    let shared = session();
    let mut rules = *shared.rules();
    rules.company.initial_cash = 250_000.0;
    Session::from_map(shared.world().clone(), 1840, rules)
        .and_then(Session::with_events)
        .and_then(|session| {
            session.with_rules(ScenarioRules {
                version: RULES_VERSION,
                rules: Rules::new(Scenario {
                    events: told(),
                    end_offset: 0,
                }),
                cities: Default::default(),
                territories: Vec::new(),
            })
        })
        .expect("a map start")
}

fn has(window: &Window, control: Control) -> bool {
    window.chrome.rect_of(control).is_some()
}

fn within(window: &Window) {
    let v = window.chrome.viewport();
    let sheet = window.chrome.news_rect().expect("a sheet");
    let fits = |rect: Rect, room: Rect| {
        rect.x >= room.x
            && rect.right() <= room.right()
            && rect.y >= room.y
            && rect.bottom() <= room.bottom()
    };
    assert!(sheet.x >= 0 && sheet.y >= v.y, "{sheet:?}");
    assert!(sheet.bottom() <= i64::from(HEIGHT), "{sheet:?}");
    for (control, rect) in window.chrome.controls() {
        if matches!(
            control,
            Control::Answer(_)
                | Control::NewsScroll(_)
                | Control::CloseNews
                | Control::NewsRow(_)
                | Control::NewsStatus
        ) {
            assert!(fits(rect, sheet), "{control:?} {rect:?}");
        }
    }
}

/// The lines that show.
fn shown(window: &Window) -> Vec<String> {
    let (first, room) = window.chrome.news_part();
    let words = window.chrome.news_words().into_iter();
    words.skip(first).take(room).collect()
}

/// The window with the founding's dialog closed: the choice is open.
fn asked() -> Window {
    let mut window = over(game());
    settle(&mut window, 10);
    window.click_control(Control::CloseNews, 100);
    window
}

#[test]
fn a_dialog_and_a_choice_wait_one_after_another_and_stop_the_clock() {
    let mut window = over(game());
    settle(&mut window, 10);
    assert_eq!(window.chrome.news_sheet(), Some(Sheet::Card(0)));
    assert_eq!(shown(&window), ["January 1840", "Welcome, The Chairman!"]);
    within(&window);
    // The clock is set running and does not run.
    window.clock.run(Speed::Normal, 20);
    settle(&mut window, 20 + 40 * TICK);
    assert_eq!(window.host.session().tick(), 0);
    let t = 21_000;
    window.click_control(Control::CloseNews, t);
    assert_eq!(window.chrome.news_sheet(), Some(Sheet::Card(1)));
    assert!(
        !has(&window, Control::CloseNews),
        "it is answered, not closed"
    );
    let says = shown(&window).join(" ");
    assert!(
        says.starts_with("January 1840. The clock waits for your answer."),
        "{says}"
    );
    within(&window);
    settle(&mut window, t + 40 * TICK);
    assert_eq!(window.host.session().tick(), 0);
    // Nothing is built meanwhile with a tool taken before, and the window says why.
    window.host.select_tool(client_core::Tool::Station);
    let v = window.chrome.viewport();
    let beside = (0..v.h / 2).flat_map(|y| (4..190).map(move |x| (x, y)));
    let mut free = beside.filter(|(x, y)| {
        use rt3play::Ground;
        let ground = window.host.ground().expect("ground");
        let at = ground.world(*x as f64, *y as f64);
        at.is_some_and(|at| {
            let session = window.host.session();
            session.check_trackside_station(at, 0.0).is_ok()
        })
    });
    let (x, y) = free.next().expect("a place for a station");
    window.click((x as f32, (y + v.y) as f32), t + 21_100);
    assert_eq!(window.host.orders().len(), 0);
    let notice = window.host.notice().expect("a reason");
    assert!(notice.starts_with("You are asked something"), "{notice}");
    window.host.select_tool(client_core::Tool::Select);

    window.click_control(Control::Answer(1), t + 21_300);
    assert_eq!(window.chrome.news_sheet(), None);
    assert_eq!(window.host.orders().len(), 1);
    assert_eq!(window.host.session().asked(), None);
    settle(&mut window, t + 21_300 + 3 * TICK);
    assert!(window.host.session().tick() > 0, "and the clock runs again");
}

#[test]
fn a_long_text_is_read_by_its_arrows_and_by_the_wheel() {
    let mut window = asked();
    let words = window.chrome.news_words();
    let whole = words.join(" ");
    for n in 1..=60 {
        assert!(whole.contains(&format!("Line {n} ends.")), "{n}");
    }
    assert!(
        whole.contains("Answer 1. Not in this version: the cost of fuel."),
        "said before it is chosen: {whole}"
    );
    let (first, room) = window.chrome.news_part();
    assert!(first == 0 && room >= 5 && words.len() > room, "{room}");
    let down = |window: &Window| {
        let controls = window.chrome.controls().into_iter();
        let mut arrows = controls.filter_map(|(control, _)| match control {
            Control::NewsScroll(by) => Some(by),
            _ => None,
        });
        arrows.find(|by| *by > 0)
    };
    assert!(
        !has(&window, Control::NewsScroll(-(room as i32 - 1))),
        "at the top"
    );
    // Page by page, every line is seen, and the next page begins with the last line.
    let mut seen = shown(&window);
    let mut t = 1_000;
    while let Some(by) = down(&window) {
        let last = seen.last().cloned();
        window.click_control(Control::NewsScroll(by), t);
        within(&window);
        let page = shown(&window);
        assert!(page.contains(&last.expect("a line")));
        let new = page.into_iter().filter(|line| !seen.contains(line));
        seen.extend(new.collect::<Vec<_>>());
        t += 100;
    }
    assert!(words.iter().all(|line| seen.contains(line)));
    // The wheel over the sheet goes back, and leaves the world as it is.
    let view = *window.host.view();
    let sheet = window.chrome.news_rect().expect("a sheet").centre();
    let at = (sheet.0 as f32, sheet.1 as f32);
    for step in 0..60 {
        window.poll(&pointer(Some(at), false, 1.0, t + step));
    }
    assert_eq!(window.chrome.news_part().0, 0);
    window.poll(&pointer(Some(at), false, -1.0, t + 100));
    assert!(window.chrome.news_part().0 > 0);
    assert_eq!(*window.host.view(), view);
}

#[test]
fn news_stops_the_clock_a_message_does_not_and_both_are_read_again() {
    let mut window = asked();
    window.click_control(Control::Answer(0), 1_000);
    assert_eq!(window.host.session().player().cash, 300_000.0);
    window.clock.run(Speed::VeryFast, 2_000);
    // Two months of clock: it stops as January ends.
    let mut t = 2_000;
    while window.chrome.news_sheet().is_none() {
        t += 100;
        settle(&mut window, t);
        assert!(t < 60_000, "news comes");
    }
    settle(&mut window, t + 5_000);
    assert_eq!(window.host.session().tick(), MONTH);
    let words = shown(&window);
    assert_eq!(
        words[..3],
        [
            "January 1840",
            "Flood in 1840!",
            "Your Railroad has $300,000."
        ]
    );
    let note = words.last().expect("a note");
    assert_eq!(note, "Not in this version: damage to track.");
    assert_eq!(window.chrome.corner_words(), None, "its turn comes");
    window.click_control(Control::CloseNews, t + 6_000);
    assert_eq!(window.chrome.news_sheet(), None);
    assert_eq!(window.chrome.corner_words(), Some("A word in the corner"));
    settle(&mut window, t + 8_000);
    assert!(
        window.host.session().tick() > MONTH,
        "a message stops nothing"
    );
    settle(&mut window, t + 16_000);
    assert_eq!(window.chrome.corner_words(), None);

    // The list, from the objective's pane.
    window.clock.set_paused(true, t + 16_000);
    window.click_control(Control::News, t + 17_000);
    settle(&mut window, t + 17_100);
    assert_eq!(window.chrome.news_sheet(), Some(Sheet::List));
    within(&window);
    let rows: Vec<Control> = (window.chrome.controls().into_iter())
        .map(|(control, _)| control)
        .filter(|control| matches!(control, Control::NewsRow(_) | Control::NewsStatus))
        .collect();
    let newest = [3, 2, 1, 0].map(Control::NewsRow);
    assert_eq!(rows[0], Control::NewsStatus);
    assert_eq!(rows[1..], newest);
    window.click_control(Control::NewsStatus, t + 18_000);
    settle(&mut window, t + 18_100);
    let words = shown(&window);
    assert_eq!(words[0], "How the game stands");
    assert!(
        words.contains(&"Goal: Unconnected".to_string()),
        "{words:?}"
    );
    window.click_control(Control::News, t + 19_000);
    window.click_control(Control::NewsRow(1), t + 20_000);
    let words = window.chrome.news_words().join(" ");
    assert!(words.contains("Your answer: Take the gift"), "{words}");
    assert!(!has(&window, Control::Answer(0)), "it was answered");
    window.click_control(Control::CloseNews, t + 21_000);
    assert_eq!(window.chrome.news_sheet(), None);
    // The sheet did not take a click that was not for it.
    assert_eq!(window.host.orders().len(), 1);
}

/// A game that is opened shows the question that is open and not the news again; one
/// without the map's news has no button for it.
#[test]
fn an_opened_game_asks_again_and_tells_nothing_twice() {
    let mut boot = game();
    boot.apply(engine::session::SessionOrder::AnswerChoice {
        event: 2,
        answer: 2,
    })
    .expect("answered");
    boot.step_ticks(MONTH);
    let mut window = over(boot);
    settle(&mut window, 10);
    assert_eq!(window.chrome.news_sheet(), None);
    assert!(has(&window, Control::News));

    let mut waiting = told();
    waiting[1].trigger = Trigger::MonthEnd;
    let shared = session();
    let start = Session::from_map(shared.world().clone(), 1840, *shared.rules())
        .and_then(Session::with_events)
        .and_then(|session| {
            session.with_rules(ScenarioRules {
                version: RULES_VERSION,
                rules: Rules::new(Scenario {
                    events: waiting,
                    end_offset: 0,
                }),
                cities: Default::default(),
                territories: Vec::new(),
            })
        });
    let mut start = start.expect("a start");
    start.step_ticks(10 * MONTH);
    assert_eq!(start.tick(), MONTH);
    let mut window = over(start);
    settle(&mut window, 10);
    assert!(has(&window, Control::Answer(1)));
    window.click_control(Control::Answer(1), 100);
    // The rest of the month's news is new.
    let kind = |window: &Window| window.host.news(false).cards.last().expect("one").kind;
    assert_eq!(kind(&window), Kind::Message);
    assert_eq!(shown(&window)[1], "Flood in 1840!");

    let mut plain = over(session());
    settle(&mut plain, 10);
    assert!(!has(&plain, Control::News));
    assert_eq!(plain.chrome.news_sheet(), None);
}

/// Writes a private picture when `RT3_NEWS_SHOTS` names a directory.
fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_NEWS_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

/// Two maps with the installation's art: *South East Australia* asks at its
/// founding, is closed while it asks and opens at its question, and its answer puts
/// locomotives on sale; *Coast to Coast* asks for a route, tells its first news, and
/// writes long.
#[test]
fn maps_of_the_installation_ask_and_tell_with_the_mouse() {
    if std::env::var_os("RT3_HOME").is_none() {
        eprintln!("RT3_HOME unset; skipping the maps that ask");
        return;
    }
    let dir = std::env::temp_dir().join(format!("rt3play-news-{}", std::process::id()));
    let fresh = |name: &str| {
        let dir = dir.join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a directory");
        dir
    };
    let own = fresh("australia");
    let size = (WIDTH, HEIGHT);
    let mut window = Installed::open_map(&own, "South East Australia", size, true).expect("a game");
    settle(&mut window, 10);
    assert_eq!(window.chrome.news_sheet(), None, "the briefing comes first");
    window.click_control(Control::Start, 50);
    settle(&mut window, 100);
    assert!(has(&window, Control::Answer(1)) && !has(&window, Control::Answer(2)));
    within(&window);
    shot(&mut window, "choice");
    let digest = window.host.session().state_digest();
    window.host.save().expect("kept");
    drop(window);
    let mut window = Installed::resume(&own, WIDTH, HEIGHT).expect("opens");
    settle(&mut window, 10);
    assert_eq!(window.host.session().state_digest(), digest);
    assert!(has(&window, Control::Answer(1)), "it asks again");
    window.click_control(Control::Answer(1), 200);
    let sold = window.host.session().on_sale().expect("a market");
    let steam = |offer: &engine::market::Offer| offer.power == rt3_kit::typed::Power::Steam;
    assert!(!sold.is_empty() && sold.iter().all(steam), "{sold:?}");
    drop(window);

    let own = fresh("coast");
    let mut window = Installed::open_map(&own, "Coast to Coast", size, true).expect("a game");
    window.click_control(Control::Start, 50);
    let mut t = 100;
    settle(&mut window, t);
    assert!(has(&window, Control::Answer(2)), "one of three routes");
    shot(&mut window, "choice-of-three");
    window.click_control(Control::Answer(0), 200);
    let goal = window.host.goal().expect("a goal");
    let lines = goal
        .steps
        .iter()
        .filter(|(words, _)| words.contains(" to "));
    assert_eq!(
        lines.count(),
        2,
        "of the route chosen alone: {:?}",
        goal.steps
    );
    window.clock.run(Speed::VeryFast, 300);
    let mut told = 0;
    while told < 2 {
        t += 400;
        settle(&mut window, t);
        assert!(t < 4_000_000, "news comes");
        window.leave_new(t);
        if window.chrome.news_sheet().is_none() {
            continue;
        }
        within(&window);
        let news = window.host.news(false);
        let card = news.cards.last().expect("one");
        if card.kind == Kind::Newspaper {
            told += 1;
            shot(&mut window, &format!("newspaper-{told}"));
        }
        window.read_on(t + 10);
    }
    window.clock.set_paused(true, t + 100);
    window.click_control(Control::News, t + 200);
    settle(&mut window, t + 300);
    within(&window);
    shot(&mut window, "earlier-news");
    window.click_control(Control::NewsStatus, t + 400);
    settle(&mut window, t + 500);
    shot(&mut window, "how-it-stands");
    // The papers are turned to the issue before and back, at every size.
    window.click_control(Control::News, t + 600);
    let cards = window.host.news(false).cards;
    let papers = (0..cards.len()).filter(|nth| cards[*nth].kind == Kind::Newspaper);
    let papers: Vec<usize> = papers.collect();
    let [before, last] = papers[papers.len() - 2..] else {
        panic!("two papers: {papers:?}");
    };
    window.click_control(Control::NewsRow(last), t + 700);
    for size in [(640, 480), (800, 600), (1366, 768), (2560, 1440)] {
        rt3play::launch::resize(&mut window.chrome, &mut window.host, size);
        settle(&mut window, t + 800);
        let sheet = window.chrome.news_rect().expect("the paper");
        assert!(sheet.x >= 0 && sheet.bottom() <= i64::from(size.1));
        assert!(!has(&window, Control::Issue(1)), "the last issue");
        shot(&mut window, &format!("paper-{}", size.0));
        window.click_control(Control::Issue(-1), t + 900);
        settle(&mut window, t + 1_000);
        assert_eq!(window.chrome.news_sheet(), Some(Sheet::Card(before)));
        shot(&mut window, &format!("paper-before-{}", size.0));
        window.click_control(Control::Issue(1), t + 1_100);
        assert_eq!(window.chrome.news_sheet(), Some(Sheet::Card(last)));
        t += 1_000;
    }
    window.click_control(Control::CloseNews, t + 200);
    settle(&mut window, t + 300);
    assert_eq!(window.chrome.news_sheet(), None);
    drop(window);

    // The southern route's question of the first week is one of the longest texts of
    // the maps offered, with a word on what its answers cannot do here.
    let own = fresh("long");
    let mut window = Installed::open_map(&own, "Coast to Coast", size, true).expect("a game");
    window.click_control(Control::Start, 50);
    settle(&mut window, 100);
    window.click_control(Control::Answer(2), 200);
    window.clock.run(Speed::Normal, 300);
    let mut t = 300;
    while !(has(&window, Control::Answer(1)) && !has(&window, Control::Answer(2))) {
        t += 200;
        settle(&mut window, t);
        if has(&window, Control::CloseNews) {
            window.click_control(Control::CloseNews, t + 10);
        }
        assert!(t < 200_000, "it is asked");
    }
    within(&window);
    shot(&mut window, "long-text");
    let (_, room) = window.chrome.news_part();
    let lines = window.chrome.news_words().len();
    assert!(lines > room, "{lines} lines and room for {room}");
    let more = window.chrome.controls().into_iter();
    let mut more = more.filter_map(|(control, _)| match control {
        Control::NewsScroll(by) if by > 0 => Some(control),
        _ => None,
    });
    let more = more.next().expect("an arrow");
    while has(&window, more) {
        t += 200;
        window.click_control(more, t);
    }
    let (first, room) = window.chrome.news_part();
    assert_eq!(first + room, lines, "to its last line");
    shot(&mut window, "long-text-end");
    let _ = std::fs::remove_dir_all(&dir);
}
