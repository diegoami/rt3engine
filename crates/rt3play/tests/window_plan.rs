//! The plan of the month (#776) as it is designed: a made-up proposal over a real map, whose
//! lines are routed and priced by the game and whose earnings are invented. With
//! `RT3_PLAN_SHOTS` its pictures are kept there; they stay private.

mod common;

use common::*;
use engine::session::{Outcome, Session, SessionOrder, StationSize};
use engine::track::distance;
use rt3ctl::player::together::{
    Answer, Area, Choice, Id, Kind, Nudge, Proposal, Refused, TrainOf, Turn,
};
use rt3ctl::whose::{self, Played, Whose};
use rt3play::chrome::{Control, MenuDo, MenuPage, PlanDo, PlanOption, PlanView, Roll, Who};
use rt3play::host::planned::Planned;
use rt3play::keys::PlanKey;
use rt3play::options::{Asks, Decides};
use rt3play::together::{Beside, Partner};
use rt3play::HostKey;

fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_PLAN_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

/// The line between two towns as the game would lay it, its stations, and what all costs.
fn line(session: &Session, towns: [[f64; 2]; 2]) -> Option<(Planned, f64)> {
    line_on(&mut session.clone(), towns)
}

/// The same, built on this game.
fn line_on(copy: &mut Session, towns: [[f64; 2]; 2]) -> Option<(Planned, f64)> {
    let before = copy.player().cash;
    for town in towns {
        let sites = (-12..=12).flat_map(|x| (-12..=12).map(move |z| (x, z)));
        let sites = sites.map(|(x, z)| [town[0] + 46.0 * x as f64, town[1] + 46.0 * z as f64]);
        let sites = sites.filter(|at| copy.check_trackside_station(*at, 0.0).is_ok());
        let sites = sites.filter(|at| has_a_way_out(copy, *at));
        let at = sites.min_by(|a, b| distance(*a, town).total_cmp(&distance(*b, town)))?;
        let order = SessionOrder::BuildTracksideStation {
            at,
            heading: 0.0,
            size: StationSize::Small,
        };
        copy.apply(order).ok()?;
    }
    let stations: Vec<[f64; 2]> = copy.built_stations().iter().map(|one| one.at).collect();
    let many = stations.len();
    let (laying, look) = (Default::default(), engine::session::Look::Cheapest);
    let order = rt3ctl::session_cmd::route_order_by(copy, many - 1, many, laying, look).ok()?;
    let own = copy.network().paths().len();
    copy.apply(order).ok()?;
    let lines = copy.network().paths()[own..].to_vec();
    let planned = Planned {
        lines,
        stations: stations[many - 2..].to_vec(),
        ..Planned::default()
    };
    Some((planned, before - copy.player().cash))
}

fn figures(cost: f64, yearly: f64) -> Option<[String; 3]> {
    let thousands = |sum: f64| format!("${:.0}K", sum / 1_000.0);
    let years = (cost / yearly).round();
    Some([thousands(cost), thousands(yearly), format!("{years} years")])
}

fn proposal(session: &Session) -> (PlanView, Vec<Planned>) {
    let places = session.places();
    let start = std::env::var("PLAN_TOWN").unwrap_or("Birmingham".to_string());
    let hub = places.iter().find(|one| one.name == start).expect("a town");
    let mut near: Vec<_> = places.iter().filter(|one| one.name != hub.name).collect();
    near.sort_by(|a, b| distance(a.at, hub.at).total_cmp(&distance(b.at, hub.at)));
    let mut found = near.iter().take(7).filter_map(|one| {
        let (planned, cost) = line(session, [hub.at, one.at])?;
        println!("{} {:?} {cost}", one.name, distance(one.at, hub.at));
        Some((one.name.clone(), planned, cost))
    });
    let (first, second) = (found.next().expect("one"), found.next().expect("two"));
    let works = session.industries();
    let away = |at: [f64; 2]| distance(at, hub.at);
    let works = works
        .iter()
        .filter(|one| one.price.is_some())
        .min_by(|a, b| away(a.at).total_cmp(&away(b.at)))
        .expect("an industry");
    let knobs = |trains: &str| {
        [
            ["Locomotive", "Planet 2-2-0"],
            ["Cars", "4"],
            ["Carries", "What pays best"],
            ["Trains", trains],
            ["Stations", "Small"],
            ["Tracks", "One"],
        ]
        .map(|row| row.map(str::to_string))
        .to_vec()
    };
    let train = |cars: &[&str], trains| {
        let cars = cars.iter().map(|one| one.to_string()).collect();
        let name = "Planet 2-2-0".to_string();
        Some(("Planet Loco".to_string(), name, cars, trains))
    };
    let options = vec![
        PlanOption {
            what: format!("{} - {}", hub.name, first.0),
            figures: figures(first.2 + 15_000.0, 41_000.0),
            medal: "Medal: about 60 of the 2,000 loads a year.".to_string(),
            why: "The best return: the towns are near, and both send passengers and mail."
                .to_string(),
            of_the_bot: true,
            train: train(&["Passengers", "Passengers", "Mail", "Mail"], 1),
            knobs: knobs("1"),
            ..PlanOption::default()
        },
        PlanOption {
            what: format!("{} - {}", hub.name, second.0),
            figures: figures(second.2 + 30_000.0, 58_000.0),
            medal: "Medal: about 110 of the 2,000 loads a year.".to_string(),
            why: "Earns the most: coal goes one way and goods the other, with two trains."
                .to_string(),
            train: train(&["Coal", "Coal", "Coal", "Goods"], 2),
            knobs: knobs("2"),
            ..PlanOption::default()
        },
        PlanOption {
            what: format!("Buy the {}", works.label),
            figures: figures(works.price.expect("for sale") as f64, 19_000.0),
            medal: "Medal: nothing by itself.".to_string(),
            why: "Needs no line: it earned $19K last year, and a line past it would bring it more."
                .to_string(),
            late: true,
            building: Some([works.kind.clone(), works.label.clone()]),
            ..PlanOption::default()
        },
        PlanOption {
            what: "Wait".to_string(),
            why: "Keeps the money together. In about eight months there is enough for both lines."
                .to_string(),
            ..PlanOption::default()
        },
    ];
    let view = PlanView {
        when: session.date().expect("a date").to_string(),
        ask: "Where shall the first line go? You have $1,100K.".to_string(),
        nth: 1,
        cash: "$1,100K".to_string(),
        no_until: Some("March 1830".to_string()),
        note: String::new(),
        more: false,
        options,
    };
    let of_works = Planned {
        buildings: vec![works.at],
        ..Planned::default()
    };
    let all = vec![first.1, second.1, of_works, Planned::default()];
    (view, all)
}

/// A question as a map asks it, in words of our own.
fn question() -> PlanView {
    let answer = |what: &str, medal: &str, why: &str| PlanOption {
        what: what.to_string(),
        answers: true,
        medal: medal.to_string(),
        why: why.to_string(),
        ..PlanOption::default()
    };
    let options = vec![
        answer(
            "Yes. Pay the council $80K for the right to build there.",
            "Medal: one of its four towns lies there.",
            "The right costs $150K otherwise, and the third line needs it.",
        ),
        answer(
            "No. We have other plans this year, and the money is needed elsewhere.",
            "Medal: nothing now.",
            "Keeps $80K, which a second train would use at once.",
        ),
    ];
    PlanView {
        when: "March 1834".to_string(),
        ask: "The council of the next county offers you the right to build there at half its \
              price. It wants an answer before the month is over."
            .to_string(),
        nth: 2,
        cash: "$640K".to_string(),
        no_until: None,
        note: String::new(),
        more: false,
        options,
    }
}

fn settle_plan(window: &mut Window, all: &[Planned], t: u64) {
    window
        .host
        .show_planned(all.to_vec(), window.chrome.planned());
    settle(window, t);
}

#[test]
fn many_trains_stand_line_by_line_and_can_be_read_to_the_end() {
    let dir = std::env::temp_dir().join(format!("rt3play-lines-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let Some(mut window) = Installed::open_map(&dir, "British Isles", (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping the lines of a plan");
        return;
    };
    settle(&mut window, 10);
    window.click_control(Control::Start, 20);
    window.read_on(50);
    let (mut view, all) = proposal(window.host.session());
    let told =
        |nth| format!("Train {nth}, Ayr - Dundee, left $20K in a year: send it Dumfries - Ayr");
    view.options.truncate(1);
    view.options[0].lines = (1..=14).map(told).collect();
    view.options[0].train = None;
    view.options[0].knobs.clear();
    view.note = "The bot found no line that this money can pay for.".to_string();
    let mut t = 1_000;
    for size in [(640, 480), (1366, 768)] {
        t += 10_000;
        rt3play::launch::resize(&mut window.chrome, &mut window.host, size);
        window.chrome.set_plan(Some(view.clone()));
        settle_plan(&mut window, &all, t);
        shot(&mut window, &format!("lines-{}", size.0));
        let bar = |window: &Window| {
            let all = window.chrome.bars();
            *all.iter()
                .find(|one| one.roll == Roll::Plan)
                .expect("more than has room")
        };
        let down = |window: &Window| {
            let bar = bar(window);
            let step = (bar.shown - 1).max(1) as i32;
            bar.leads(true)
                .then_some(Control::Plan(PlanDo::Scroll(step)))
        };
        let mut clicks = 0;
        while let Some(control) = down(&window) {
            clicks += 1;
            assert!(clicks < 40, "it comes to an end");
            window.click_control(control, t + 100 * clicks);
        }
        settle_plan(&mut window, &all, t + 5_000);
        let bar = bar(&window);
        assert_eq!(bar.first + bar.shown, bar.all);
        let panel = window.chrome.plan_rect().expect("open");
        let last = window.chrome.rect_of(Control::Plan(PlanDo::TakeAll));
        assert!(last.expect("shown").bottom() <= panel.bottom(), "{size:?}");
        shot(&mut window, &format!("lines-end-{}", size.0));
        let cut = window.chrome.skin().cut();
        assert!(cut.is_empty(), "{size:?}: {cut:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_plan_of_the_month_is_drawn_at_three_sizes() {
    let dir = std::env::temp_dir().join(format!("rt3play-plan-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let map = "British Isles";
    let Some(mut window) = Installed::open_map(&dir, map, (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping the plan of the month");
        return;
    };
    settle(&mut window, 10);
    window.click_control(Control::Start, 20);
    window.read_on(50);
    let (view, all) = proposal(window.host.session());
    // The graphics card has another camera; RT3_PLAN_RENDERER=software draws without one.
    if let Ok(name) = std::env::var("RT3_PLAN_RENDERER") {
        let renderer: rt3play::drawing::Renderer = name.parse().expect("one who draws");
        println!("{}", renderer.draw(&mut window.host));
    }
    println!("{view:#?}");
    let mut t = 1_000;
    for size in [(640, 480), (1366, 768), (2560, 1440)] {
        t += 10_000;
        rt3play::launch::resize(&mut window.chrome, &mut window.host, size);
        window.chrome.set_plan(Some(view.clone()));
        settle_plan(&mut window, &all, t);
        // All of them beside the panel and over the small map.
        let v = window.chrome.viewport();
        let panel = window.chrome.plan_rect().expect("the panel");
        let (x, h) = (v.w as f64 * 0.06, v.h as f64 * 0.5);
        let free = [x, v.h as f64 * 0.08, (panel.x - v.x) as f64 - 2.0 * x, h];
        window.host.look_over_planned(free, None);
        settle_plan(&mut window, &all, t + 50);
        let tag = size.0;
        shot(&mut window, &format!("a-{tag}"));
        for nth in [1, 2, 3] {
            window.click_control(Control::Plan(PlanDo::Show(nth)), t + 100);
            settle_plan(&mut window, &all, t + 200);
            shot(&mut window, &format!("show-{nth}-{tag}"));
        }
        window.click_control(Control::Plan(PlanDo::Show(1)), t + 300);
        window.click_control(Control::Plan(PlanDo::Change), t + 400);
        settle_plan(&mut window, &all, t + 500);
        shot(&mut window, &format!("change-{tag}"));
        let mut changed = view.clone();
        let one = &mut changed.options[1];
        one.before = one.figures.clone();
        one.figures = Some(["$431K", "$71K", "6 years"].map(str::to_string));
        one.knobs[1][1] = "6".to_string();
        if let Some((_, _, cars, _)) = &mut one.train {
            cars.extend(["Goods", "Goods"].map(str::to_string));
        }
        window.chrome.set_plan(Some(changed));
        window.click_control(Control::Plan(PlanDo::Show(1)), t + 510);
        window.click_control(Control::Plan(PlanDo::Change), t + 520);
        settle_plan(&mut window, &all, t + 530);
        shot(&mut window, &format!("changed-{tag}"));
        window.click_control(Control::Plan(PlanDo::Myself), t + 540);
        settle_plan(&mut window, &all, t + 550);
        shot(&mut window, &format!("mine-{tag}"));
        window.click_control(Control::Plan(PlanDo::Fold), t + 560);
        window.click_control(Control::Plan(PlanDo::Fold), t + 600);
        settle_plan(&mut window, &all, t + 700);
        shot(&mut window, &format!("folded-{tag}"));
        window.click_control(Control::Plan(PlanDo::Fold), t + 800);
        // A question of the map in the same window, and the strip while the bot thinks.
        window.chrome.set_plan(Some(question()));
        settle_plan(&mut window, &[], t + 900);
        shot(&mut window, &format!("question-{tag}"));
        window.click_control(Control::Plan(PlanDo::Show(1)), t + 910);
        settle_plan(&mut window, &[], t + 920);
        shot(&mut window, &format!("answer-{tag}"));
        window.chrome.set_plan(None);
        window.chrome.bot_thinks(true, Some((12, true)));
        settle_plan(&mut window, &[], t + 950);
        shot(&mut window, &format!("thinks-{tag}"));
        window.chrome.bot_thinks(false, None);
        let cut = window.chrome.skin().cut();
        assert!(cut.is_empty(), "{size:?}: {cut:?}");
    }
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the partner was told, kept for the test to read.
type Heard = std::sync::Arc<std::sync::Mutex<Vec<(Asks, [Decides; 7])>>>;

/// A partner that is made up: it asks for the first line, and then does two small things by
/// itself each month. Its lines are the game's, and its forecasts invented.
struct MadeUp {
    asked: usize,
    choices: Vec<Choice>,
    thought: std::time::Duration,
    /// Choices that come one by one after the first and waiting.
    later: Vec<Choice>,
    /// What it was told of how much it asks, and who decides.
    told: Heard,
}

/// The orders that [`line`] gave, and what they come to.
fn choice(session: &Session, towns: [(&str, [f64; 2]); 2], yearly: f64) -> Option<Choice> {
    let mut copy = session.clone();
    let before = copy.player().cash;
    line_on(&mut copy, towns.map(|(_, at)| at))?;
    let given = session.orders().len();
    let orders = copy.orders()[given..].iter().map(|one| one.order.clone());
    let price = before - copy.player().cash;
    let train = TrainOf {
        locomotive: "Planet Loco".to_string(),
        cars: 4,
        carries: vec!["Passengers".to_string(), "Mail".to_string()],
        trains: 1,
    };
    let ends = towns.map(|(name, at)| (name.to_string(), at));
    let many = |most: usize| 2..=most;
    Some(Choice {
        kind: Kind::Own,
        name: format!("{} - {}", ends[0].0, ends[1].0),
        industry: None,
        lines: Vec::new(),
        words: format!("{} - {}", ends[0].0, ends[1].0),
        why: "The towns are near each other.".to_string(),
        price,
        a_year: Some(yearly),
        years_back: Some(price / yearly),
        medal: None,
        train: Some(train),
        ends: Some(ends),
        place: None,
        orders: orders.collect(),
        nudges: (many(8).map(Nudge::Cars))
            .chain((1..=3).map(Nudge::Trains))
            .collect(),
    })
}

impl MadeUp {
    fn of(session: &Session) -> MadeUp {
        let places = session.places();
        let hub = places.iter().find(|one| one.name == "Birmingham");
        let hub = hub.expect("a town");
        let to = |name: &str, yearly| {
            let other = places.iter().find(|one| one.name == name).expect("a town");
            let towns = [(hub.name.as_str(), hub.at), (name, other.at)];
            choice(session, towns, yearly).expect("a line")
        };
        let wait = Choice {
            kind: Kind::Wait,
            name: "Wait".to_string(),
            words: "Wait".to_string(),
            why: "Keeps the money together.".to_string(),
            price: 0.0,
            a_year: None,
            years_back: None,
            train: None,
            ends: None,
            orders: Vec::new(),
            nudges: Vec::new(),
            ..to("Northampton", 1.0)
        };
        MadeUp {
            asked: 0,
            choices: vec![
                to("Northampton", 41_000.0),
                to("Nottingham", 58_000.0),
                wait,
            ],
            thought: std::time::Duration::from_millis(30),
            told: Default::default(),
            later: Vec::new(),
        }
    }

    fn own(session: &Session) -> Vec<SessionOrder> {
        let stations = session.built_stations();
        let names = stations.iter().take(2).enumerate();
        let named = names.map(|(nth, station)| SessionOrder::NameStation {
            station: station.id,
            name: format!("Bot {} {nth}", session.month()),
        });
        named.collect()
    }
}

impl Partner for MadeUp {
    const LEVELS: bool = true;

    fn decide(&mut self, asks: Asks, areas: [Decides; 7]) {
        self.told.lock().expect("whole").push((asks, areas));
    }

    fn go_on(&mut self, session: &Session) -> Turn {
        std::thread::sleep(self.thought);
        self.asked += 1;
        let asks = session.built_stations().is_empty();
        let orders = MadeUp::own(session);
        let did = orders.iter().map(|_| "A station has a name".to_string());
        Turn {
            goes_on: false,
            says: Vec::new(),
            did: did.collect(),
            orders,
            proposal: asks.then(|| Proposal {
                id: Id {
                    month: session.month(),
                    place: 0,
                    about: "first line".to_string(),
                },
                area: Area::Lines,
                more: !self.later.is_empty(),
                no_until: Some((1830, 3)),
                title: "Where shall the first line go?".to_string(),
                choices: self.choices.clone(),
            }),
        }
    }

    fn more(&mut self, id: &Id) -> Result<Proposal, Refused> {
        std::thread::sleep(self.thought * 10);
        self.choices.push(self.later.remove(0));
        Ok(Proposal {
            id: id.clone(),
            area: Area::Lines,
            no_until: None,
            title: "Where shall the first line go?".to_string(),
            choices: self.choices.clone(),
            more: !self.later.is_empty(),
        })
    }

    fn nudge(&self, _: &Id, nth: usize, nudges: &[Nudge]) -> Result<Choice, Refused> {
        let mut choice = self.choices.get(nth).ok_or(Refused::NoSuchChoice)?.clone();
        for nudge in nudges {
            let train = choice.train.as_mut().ok_or(Refused::NoSuchChoice)?;
            match nudge {
                Nudge::Cars(8) => return Err(Refused::CannotBe("No engine pulls eight.".into())),
                Nudge::Cars(cars) => train.cars = *cars,
                Nudge::Trains(trains) => train.trains = *trains,
                _ => return Err(Refused::NoSuchChoice),
            }
        }
        let train = choice.train.as_ref().expect("a train");
        let share = (train.cars * train.trains) as f64 / 4.0;
        choice.a_year = choice.a_year.map(|yearly| yearly * share.sqrt());
        Ok(choice)
    }

    fn answer(&mut self, _: &Session, _: &Id, answer: Answer) -> Result<Turn, Refused> {
        let orders = match answer {
            Answer::Take(nth) | Answer::Changed(nth, _) => self.choices[nth].orders.clone(),
            Answer::No => Vec::new(),
        };
        Ok(Turn {
            orders,
            goes_on: false,
            says: Vec::new(),
            did: Vec::new(),
            proposal: None,
        })
    }
}

/// A window with the partner beside it, polled as the program polls it.
struct Both {
    window: Window,
    beside: Beside,
    now: u64,
}

impl Both {
    fn poll(&mut self, keys: Vec<HostKey>) {
        self.now += 40;
        let poll = rt3play::Poll {
            keys,
            t_ms: self.now,
            ..Default::default()
        };
        self.window.poll(&poll);
        let Window {
            chrome,
            host,
            clock,
        } = &mut self.window;
        self.beside.step(chrome, host, clock, self.now);
    }

    fn until(&mut self, what: &str, done: impl Fn(&Both) -> bool) {
        for _ in 0..4_000 {
            if done(self) {
                return;
            }
            self.poll(Vec::new());
            if self.window.chrome.news_sheet().is_some() {
                self.window.read_on(self.now);
            }
            // While it thinks no time passes in the game.
            let busy = |one: &Beside| one.thinks() || one.reckons() || one.more_come();
            while busy(&self.beside) {
                std::thread::sleep(std::time::Duration::from_millis(1));
                self.poll(Vec::new());
            }
        }
        panic!("never: {what}; open: {:?}", self.window.chrome.open());
    }

    fn click(&mut self, control: Control) {
        self.now += 40;
        self.window.click_control(control, self.now);
        self.poll(Vec::new());
    }

    /// Takes the one in hand, once the list has stood still for as long as a click needs.
    fn take(&mut self) {
        self.now += 600;
        if self.window.chrome.rect_of(TAKE).is_none() {
            // An answer to the map is chosen first.
            self.click(Control::Plan(PlanDo::Show(0)));
        }
        self.click(TAKE);
    }

    fn built(&self) -> usize {
        self.window.host.session().built_stations().len()
    }

    /// Whether it asks, with all of its choices there: a test that answers before plays another
    /// game each time.
    fn asks(&self) -> bool {
        let chrome = &self.window.chrome;
        // What the map tells lies over the plan, and is read first.
        let free = chrome.news_sheet().is_none();
        let busy = self.beside.thinks() || self.beside.reckons() || self.beside.more_come();
        free && chrome.plan_in_hand().is_some() && !busy
    }
}

fn both(tag: &str) -> Option<(Both, std::path::PathBuf)> {
    let name = format!("rt3play-together-{tag}-{}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&dir).expect("a directory");
    let Some(window) = Installed::open_map(&dir, "British Isles", (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping the game together");
        return None;
    };
    let session = window.host.session().clone();
    let beside = Beside::with(move || MadeUp::of(&session));
    let now = 0;
    let mut both = Both {
        window,
        beside,
        now,
    };
    // It waits until the briefing is read.
    both.poll(Vec::new());
    assert!(!both.beside.thinks());
    both.click(Control::Start);
    both.now += 100;
    both.window.read_on(both.now);
    both.poll(Vec::new());
    both.until("the bot asks", Both::asks);
    Some((both, dir))
}

const TAKE: Control = Control::Plan(PlanDo::Take);

#[test]
fn a_line_is_changed_and_taken_and_the_game_goes_on() {
    let Some((mut both, dir)) = both("taken") else {
        return;
    };
    let view = |both: &Both| both.window.chrome.plan().expect("a plan").clone();
    assert_eq!(view(&both).options.len(), 3);
    // Its lines are drawn as they would be laid.
    let drawn = both.window.host.planned();
    assert!(drawn[0].lines[0].len() > 2, "{drawn:?}");
    // The clock stands while it asks.
    both.click(Control::Clock { paused: false });
    for _ in 0..50 {
        both.poll(Vec::new());
    }
    assert_eq!(both.window.host.session().tick(), 0);
    // One car more: the figures follow, and say what they were.
    both.click(Control::Plan(PlanDo::Show(1)));
    let first = view(&both).options[1].figures.clone();
    both.click(Control::Plan(PlanDo::Change));
    both.click(Control::Plan(PlanDo::More(0)));
    both.until("it is reckoned", Both::asks);
    let one = view(&both).options[1].clone();
    assert_eq!(one.knobs[0], ["Cars", "5"]);
    assert_eq!(one.before, first);
    assert_ne!(one.figures, first);
    shot(&mut both.window, "wired-changed");
    // What cannot be is said, and changes nothing.
    for _ in 0..3 {
        both.click(Control::Plan(PlanDo::More(0)));
        both.until("it is reckoned", Both::asks);
    }
    assert_eq!(view(&both).options[1].knobs[0], ["Cars", "7"]);
    let said = both.window.chrome.banner().expect("why not").to_string();
    assert_eq!(said, "No engine pulls eight.");
    both.click(TAKE);
    both.until("the line is built", |both| both.built() == 2);
    assert!(!both.window.host.session().network().paths().is_empty());
    assert!(both.window.chrome.plan().is_none());
    // The clock runs on, to the first of the next month and over it.
    let month = |both: &Both| both.window.host.session().month();
    both.until("a month passes", |both| month(both) == 2);
    both.until("it did something", |both| {
        both.window
            .chrome
            .rect_of(Control::Plan(PlanDo::Did))
            .is_some()
    });
    both.click(Control::Plan(PlanDo::Did));
    shot(&mut both.window, "wired-did");
    drop(both);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The bot's own choice comes at once and the others after it: no number changes and no button
/// moves while they come, and one can answer before they are there.
#[test]
fn the_others_come_one_by_one() {
    let Some((mut both, dir)) = both("more") else {
        return;
    };
    let made = MadeUp::of(both.window.host.session());
    both.beside = Beside::with(move || {
        let [first, second, wait] = made.choices.try_into().expect("three");
        MadeUp {
            later: vec![second.clone(), second],
            choices: vec![first, wait],
            ..made
        }
    });
    both.window.chrome.set_plan(None);
    let asks = |both: &Both, many: usize| {
        let plan = both.window.chrome.plan();
        plan.is_some_and(|plan| plan.options.len() == many)
    };
    let wait = |both: &mut Both, many: usize| {
        for _ in 0..2_000 {
            if asks(both, many) && !both.beside.thinks() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
            both.poll(Vec::new());
        }
        panic!("never {many}: {:?}", both.window.chrome.plan());
    };
    wait(&mut both, 2);
    assert!(both.beside.more_come());
    let take = both.window.chrome.rect_of(TAKE);
    shot(&mut both.window, "more-2");
    wait(&mut both, 3);
    shot(&mut both.window, "more-3");
    assert_eq!(both.window.chrome.rect_of(TAKE), take, "no button moves");
    // Waiting is the nought, and the second way is number 2.
    both.poll(vec![HostKey::LookAgain(0)]);
    assert_eq!(both.window.chrome.plan_in_hand(), Some(1));
    both.poll(vec![HostKey::LookAgain(2)]);
    assert_eq!(both.window.chrome.plan_in_hand(), Some(2));
    wait(&mut both, 4);
    assert!(!both.beside.more_come());
    assert_eq!(
        both.window.chrome.plan_in_hand(),
        Some(2),
        "it stays in hand"
    );
    shot(&mut both.window, "more-4");
    // The list closes up now: a click that was meant for what stood there does nothing.
    both.click(TAKE);
    assert!(both.asks() && both.built() == 0);
    both.now += 600;
    both.click(TAKE);
    both.until("the line is built", |both| both.built() == 2);
    drop(both);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A partner that is brought down, at once, in the middle of a question or at an answer: the
/// window says so, the game is kept as it is and goes on, and the player plays it alone.
#[test]
fn the_game_goes_on_where_the_bot_is_brought_down() {
    struct Falls(MadeUp, &'static str);
    impl Partner for Falls {
        fn go_on(&mut self, session: &Session) -> Turn {
            assert!(self.1 != "at once", "brought down by the test");
            self.0.go_on(session)
        }
        fn nudge(&self, id: &Id, nth: usize, nudges: &[Nudge]) -> Result<Choice, Refused> {
            self.0.nudge(id, nth, nudges)
        }
        fn more(&mut self, _: &Id) -> Result<Proposal, Refused> {
            panic!("brought down by the test, while it looked for more");
        }
        fn answer(&mut self, _: &Session, _: &Id, _: Answer) -> Result<Turn, Refused> {
            panic!("brought down by the test, at an answer");
        }
    }
    for when in ["at once", "more", "answer"] {
        let Some((mut both, dir)) = both(&format!("falls-{}", when.replace(' ', "-"))) else {
            return;
        };
        let mut made = MadeUp::of(both.window.host.session());
        if when == "more" {
            made.later = vec![made.choices[1].clone()];
        }
        let notes = rt3play::fell::path_beside(&dir.join("germany-001.json"));
        both.beside = Beside::with(move || Falls(made, when)).with_notes(Some(notes.clone()));
        both.window.chrome.set_plan(None);
        let digest = both.window.host.session().state_digest();
        for _ in 0..3_000 {
            if both.beside.has_stopped() {
                break;
            }
            if when == "answer" && both.asks() {
                both.take();
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
            both.poll(Vec::new());
        }
        assert!(both.beside.has_stopped(), "{when}");
        let said = both.window.chrome.banner().expect("it is said");
        let told = "The bot has stopped. You play on alone. What happened is written in \
                    germany-001.bot-stopped.txt.";
        assert_eq!(said, told);
        let written = std::fs::read_to_string(&notes).expect("written");
        println!("{written}");
        for words in [
            "what: brought down by the test",
            "where: crates/rt3play/tests/window_plan.rs:",
            "version: rt3engine ",
            "map: British Isles",
            "seed: 7",
            "date: January 1829, tick 0, ",
        ] {
            assert!(written.contains(words), "{words}: {written}");
        }
        assert!(!written.contains(&*dir.to_string_lossy()));
        // It can be read at every size.
        for size in [(640, 480), (1366, 768), (WIDTH, HEIGHT)] {
            let (chrome, host) = (&mut both.window.chrome, &mut both.window.host);
            rt3play::launch::resize(chrome, host, size);
            shot(&mut both.window, &format!("fell-{}", size.0));
            let cut = both.window.chrome.skin().cut();
            assert!(cut.is_empty(), "{size:?}: {cut:?}");
        }
        assert!(both.window.chrome.plan().is_none(), "{when}");
        // The window lets go of it, as where one says that one plays alone.
        assert_eq!(both.window.chrome.take_who(), Some(Who::Player));
        both.window.chrome.play_together(false);
        assert_eq!(both.window.host.session().state_digest(), digest);
        // Time goes on, and the game can be opened again as it was kept.
        both.click(Control::Speed(rt3play::clock::Speed::VeryFast));
        for _ in 0..400 {
            both.now += 40;
            let poll = pointer(None, false, 0.0, both.now);
            both.window.poll(&poll);
            both.window.read_on(both.now);
        }
        assert!(both.window.host.session().month() > 0, "{when}");
        drop(both);
        let window = Installed::resume(&dir, WIDTH, HEIGHT).expect("it opens");
        assert_eq!(window.host.session().state_digest(), digest, "{when}: kept");
        drop(window);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The bot looks at a month on its first day, also where a newspaper lay over that day and however
/// slow the machine is: a game must not go by that. It once did.
#[test]
fn a_paper_over_the_first_of_a_month_costs_no_day() {
    struct Notes(MadeUp, std::sync::Arc<std::sync::Mutex<Vec<u64>>>);
    impl Partner for Notes {
        fn go_on(&mut self, session: &Session) -> Turn {
            self.1.lock().expect("whole").push(session.tick());
            self.0.go_on(session)
        }
        fn nudge(&self, id: &Id, nth: usize, nudges: &[Nudge]) -> Result<Choice, Refused> {
            self.0.nudge(id, nth, nudges)
        }
        fn answer(&mut self, game: &Session, id: &Id, a: Answer) -> Result<Turn, Refused> {
            self.0.answer(game, id, a)
        }
    }
    // So many milliseconds from one picture to the next, and until the paper is closed.
    for (pace, reads) in [(5, 10), (40, 400), (700, 9_000)] {
        let Some((mut both, dir)) = both(&format!("paper-{pace}")) else {
            return;
        };
        let looked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (made, heard) = (MadeUp::of(both.window.host.session()), looked.clone());
        both.beside = Beside::with(move || Notes(made, heard));
        both.window.chrome.set_plan(None);
        both.until("it asks", Both::asks);
        both.take();
        both.until("it is done", |both| !both.beside.thinks());
        both.click(Control::Speed(rt3play::clock::Speed::VeryFast));
        let month = |both: &Both| both.window.host.session().month();
        for nth in 1..=3 {
            // The window comes to the first of the month, and the paper lies there before the
            // bot was asked.
            let mut count = 0;
            while month(&both) < nth {
                both.now += pace;
                both.window.poll(&pointer(None, false, 0.0, both.now));
                count += 1;
                assert!(count < 100_000, "the month comes");
            }
            both.window.click_control(Control::News, both.now + 1);
            assert!(both.window.chrome.news_sheet().is_some());
            both.poll(Vec::new());
            assert!(!both.beside.thinks(), "it waits until the paper is read");
            both.now += reads;
            both.window.click_control(Control::CloseNews, both.now);
            // Two pictures of a slow machine: the clock would have days to make up for.
            for _ in 0..2 {
                both.now += pace;
                both.window.poll(&pointer(None, false, 0.0, both.now));
            }
            both.poll(Vec::new());
            both.until("it has looked", |both| !both.beside.thinks());
        }
        let looked = looked.lock().expect("whole").clone();
        assert_eq!(
            looked[looked.len() - 3..],
            [30, 60, 90],
            "at {pace}: {looked:?}"
        );
        drop(both);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Where the bot thinks long the window says so, the map can be looked at, and the player can play
/// the month without it: what it thought of is passed by, and it is there again on the first of
/// the next month that finds it ready.
#[test]
fn one_need_not_wait_for_the_bot() {
    let Some((mut both, dir)) = both("without") else {
        return;
    };
    let without = Control::Plan(PlanDo::Without);
    // What it thinks of comes when the test lets it.
    struct Slow(MadeUp, std::sync::mpsc::Receiver<()>);
    impl Partner for Slow {
        fn go_on(&mut self, session: &Session) -> Turn {
            // Where the test is over nobody lets it go.
            let _ = self.1.recv();
            self.0.go_on(session)
        }
        fn nudge(&self, id: &Id, nth: usize, nudges: &[Nudge]) -> Result<Choice, Refused> {
            self.0.nudge(id, nth, nudges)
        }
        fn answer(&mut self, game: &Session, id: &Id, a: Answer) -> Result<Turn, Refused> {
            // What was taken comes at once, and what it thinks next by itself.
            let turn = self.0.answer(game, id, a)?;
            Ok(Turn {
                goes_on: true,
                ..turn
            })
        }
    }
    let (go, wait) = std::sync::mpsc::channel();
    let made = MadeUp::of(both.window.host.session());
    both.beside = Beside::with(move || Slow(made, wait));
    both.window.chrome.set_plan(None);
    both.click(Control::Speed(rt3play::clock::Speed::VeryFast));
    let polls = |both: &mut Both, many: usize| {
        for _ in 0..many {
            both.poll(Vec::new());
        }
    };
    let tick = |both: &Both| both.window.host.session().tick();
    // Less than a second needs no word.
    polls(&mut both, 20);
    assert!(both.window.chrome.plan_rect().is_none());
    polls(&mut both, 30);
    assert!(both.beside.thinks() && tick(&both) == 0, "the clock stands");
    for size in [(640, 480), (1366, 768), (WIDTH, HEIGHT)] {
        let (chrome, host) = (&mut both.window.chrome, &mut both.window.host);
        rt3play::launch::resize(chrome, host, size);
        both.poll(Vec::new());
        shot(&mut both.window, &format!("thinks-{}", size.0));
        let skin = both.window.chrome.skin();
        assert!(
            skin.cut().is_empty() && skin.cramped().is_empty(),
            "{size:?}"
        );
    }
    // The map can be moved meanwhile.
    let zoom = both.window.host.view().world_per_px();
    both.now += 40;
    both.window
        .poll(&pointer(Some((300.0, 200.0)), false, 1.0, both.now));
    assert_ne!(both.window.host.view().world_per_px(), zoom);
    both.click(without);
    assert!(!both.beside.thinks() && both.beside.is_late());
    let written = both.beside.take_written();
    assert!(
        written.iter().any(|line| line.contains("\"without\"")),
        "{written:?}"
    );
    // Two months go by while it still thinks, and nobody waits for it.
    let month = |both: &Both| both.window.host.session().month();
    both.until("two months go by", |both| month(both) == 2);
    assert!(both.beside.is_late() && both.window.chrome.plan_rect().is_none());
    // What it thought of comes late, and is passed by.
    go.send(()).expect("it waits");
    for _ in 0..200 {
        std::thread::sleep(std::time::Duration::from_millis(1));
        both.poll(Vec::new());
        if !both.beside.is_late() {
            break;
        }
    }
    assert!(!both.beside.is_late() && both.window.host.session().orders().is_empty());
    assert!(
        both.window.chrome.plan().is_none(),
        "not in the middle of a month"
    );
    // On the next first it asks again.
    go.send(()).expect("it waits");
    both.until("it asks", Both::asks);
    assert_eq!(tick(&both) % 30, 0);
    // What is taken is built at once; what comes next need not be waited for either, and nothing
    // of what was taken is lost by that.
    both.take();
    for _ in 0..200 {
        std::thread::sleep(std::time::Duration::from_millis(1));
        both.poll(Vec::new());
        if both.built() == 2 {
            break;
        }
    }
    assert!(
        both.built() == 2 && both.beside.thinks(),
        "it stands while it thinks"
    );
    let orders = both.window.host.session().orders().len();
    polls(&mut both, 60);
    assert_eq!(tick(&both) % 30, 0, "the clock stands");
    both.click(without);
    assert!(!both.beside.thinks());
    let now = month(&both);
    both.until("the month goes on", |both| month(both) == now + 1);
    assert_eq!(both.window.host.session().orders().len(), orders);
    drop(both);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The same with the bot itself: it finds its way after a month that was played without it.
#[test]
fn the_bot_goes_on_after_a_month_without_it() {
    let dir = std::env::temp_dir().join(format!("rt3play-late-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let Some(window) = Installed::open_map(&dir, "British Isles", (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping a month without the bot");
        return;
    };
    let beside = Beside::of_the_bot(window.host.session(), None).expect("it can play along");
    let mut both = Both {
        window,
        beside,
        now: 0,
    };
    let options = rt3play::options::Options {
        new_engines: false,
        new_industry: false,
        new_recipes: false,
        records: false,
        yearly_ledger: false,
        ..both.window.chrome.options()
    };
    both.window.chrome.set_options(options);
    both.click(Control::Start);
    both.click(Control::Speed(rt3play::clock::Speed::VeryFast));
    let month = |both: &Both| both.window.host.session().month();
    let (mut left, mut asked) = (0, 0);
    // What is kept of the bot, as the program writes it beside the game.
    let (mut kept, mut refused, mut opened) = (None, false, false);
    let mut orders = 0;
    while month(&both) < 60 {
        both.now += 40;
        both.poll(Vec::new());
        both.window.read_on(both.now);
        // One look in three is not waited for.
        if both.beside.thinks()
            && both
                .window
                .chrome
                .rect_of(Control::Plan(PlanDo::Without))
                .is_some()
        {
            if month(&both) % 3 == 1 {
                both.click(Control::Plan(PlanDo::Without));
                left += 1;
                // Once the game is closed in such a month, and opened in the next but one.
                if refused && !opened {
                    opened = true;
                    let now = month(&both);
                    both.until("two months go by", |both| month(both) == now + 2);
                    kept = both.beside.take_kept().or(kept);
                    both.window.host.save().expect("kept");
                    both.window = Window::new();
                    both.window = Installed::resume(&dir, WIDTH, HEIGHT).expect("it opens");
                    let session = both.window.host.session();
                    let known: &String = kept.as_ref().expect("it had a turn");
                    assert!(!known.contains("\"no\":[]"), "it knows the No");
                    both.beside = Beside::of_the_bot(session, Some(known)).expect("it plays on");
                    both.window.chrome.set_options(options);
                    both.click(Control::Speed(rt3play::clock::Speed::VeryFast));
                    let again = (0..2_000).find_map(|_| {
                        std::thread::sleep(std::time::Duration::from_millis(2));
                        both.poll(Vec::new());
                        both.beside.take_kept()
                    });
                    let again = again.expect("it has looked");
                    assert!(!again.contains("\"no\":[]"), "it still knows the No");
                    kept = Some(again);
                    orders = both.window.host.session().orders().len();
                }
            }
        } else if both.asks() {
            asked += 1;
            kept = both.beside.take_kept().or(kept);
            if refused {
                both.take();
            } else {
                refused = true;
                both.now += 600;
                both.click(Control::Plan(PlanDo::None));
            }
            let said = both.window.chrome.banner().unwrap_or_default();
            assert!(!said.starts_with("The bot could not"), "{said}");
        }
        if both.beside.thinks() {
            // The window's time goes faster than the bot's.
            both.now += 600;
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    println!("{left} months without it, {asked} questions");
    assert!(opened && left > 5 && asked > 3 && !both.beside.has_stopped());
    let session = both.window.host.session();
    assert!(session.orders().len() > orders, "it does something still");
    drop(both);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the map asks is the player's to answer: nothing is starred or chosen, no key and no month
/// that is left to the bot answers it. And the bot's word that it saves is told, as no deed.
#[test]
fn no_answer_to_the_map_is_chosen_beforehand() {
    /// It asks for a line in the first month, and in the second what a map would ask.
    struct Asks(MadeUp, u32);
    const SAYS: &str =
        "The bot keeps money together for the medal: $2.0M of $15.0M so far, 1840 at this pace";
    impl Asks {
        fn question(&self, month: u32, place: u32) -> Option<Proposal> {
            let answer = |nth, words: &str| Choice {
                kind: Kind::Answer(nth),
                name: words.to_string(),
                words: words.to_string(),
                why: "The bot does not weigh this.".to_string(),
                ..self.0.choices[2].clone()
            };
            Some(Proposal {
                id: Id {
                    month,
                    place,
                    about: "question".to_string(),
                },
                area: Area::MapQuestion,
                more: false,
                no_until: None,
                title: "Shall the bridge be built?".to_string(),
                choices: vec![answer(1, "Yes"), answer(2, "No")],
            })
        }
    }
    impl Partner for Asks {
        fn go_on(&mut self, session: &Session) -> Turn {
            let turn = self.0.go_on(session);
            if session.month() == self.1 {
                return turn;
            }
            Turn {
                proposal: self
                    .question(session.month(), 0)
                    .filter(|_| self.1 != u32::MAX),
                says: vec![SAYS.to_string()],
                ..turn
            }
        }
        fn nudge(&self, id: &Id, nth: usize, nudges: &[Nudge]) -> Result<Choice, Refused> {
            self.0.nudge(id, nth, nudges)
        }
        fn answer(&mut self, game: &Session, id: &Id, a: Answer) -> Result<Turn, Refused> {
            if id.about == "question" {
                self.1 = u32::MAX;
                return Ok(Turn {
                    goes_on: false,
                    says: Vec::new(),
                    did: Vec::new(),
                    orders: Vec::new(),
                    proposal: None,
                });
            }
            // The map asks because of what was taken, in a month that is the bot's.
            let proposal = self.question(id.month, 1);
            Ok(Turn {
                proposal,
                ..self.0.answer(game, id, a)?
            })
        }
    }
    let Some((mut both, dir)) = both("unchosen") else {
        return;
    };
    let session = both.window.host.session().clone();
    both.beside = Beside::with(move || Asks(MadeUp::of(&session), session.month()));
    both.window.chrome.set_plan(None);
    both.until("the bot asks", Both::asks);
    let whole = Control::Plan(PlanDo::TakeAll);
    both.now += 600;
    both.click(whole);
    both.now += 600;
    both.click(whole);
    let maps = |both: &Both| {
        let plan = both.window.chrome.plan();
        both.asks() && plan.is_some_and(|plan| plan.options.iter().all(|one| one.answers))
    };
    both.until("the map asks, in the bot's month", maps);
    assert_eq!(both.built(), 2);
    let plan = both.window.chrome.plan().expect("asked").clone();
    assert!(plan.options.iter().all(|one| !one.of_the_bot), "no star");
    assert!(both.window.chrome.rect_of(TAKE).is_none());
    assert!(both.window.chrome.rect_of(whole).is_none());
    for _ in 0..3 {
        both.now += 600;
        both.poll(vec![HostKey::Enter]);
    }
    assert!(maps(&both), "Enter answers nothing that was not chosen");
    both.click(Control::Plan(PlanDo::Show(1)));
    assert!(both.window.chrome.rect_of(TAKE).is_some());
    both.now += 600;
    both.click(TAKE);
    both.until("it is answered", |both| {
        !maps(both) && !both.beside.thinks()
    });
    let written = both.beside.take_written().join("\n");
    assert!(written.contains("{\"take\":1}"), "{written}");
    // The clock runs again, and in the next month it says that it saves.
    let month = both.window.host.session().month();
    both.click(Control::Speed(rt3play::clock::Speed::VeryFast));
    both.until("the next month", |both| {
        both.window.host.session().month() == month + 1 && !both.beside.thinks()
    });
    both.poll(Vec::new());
    let latest = both.window.chrome.latest();
    assert!(latest.iter().any(|one| one == SAYS), "{latest:?}");
    let log = both.window.host.log();
    let all = log
        .borrow()
        .events()
        .iter()
        .filter(|one| one.words == SAYS)
        .count();
    assert_eq!(all, 1, "once in the log");
    drop(both);
    let _ = std::fs::remove_dir_all(&dir);
}

/// While the bot sits beside the player what is new is told in the corner, and a click opens its
/// window; who plays alone has the window at once, and so has who asks for it in the options.
#[test]
fn what_is_new_waits_in_the_corner_while_the_bot_is_there() {
    use rt3play::novelty::{About, Novelty};
    let Some((mut both, dir)) = both("new") else {
        return;
    };
    let new = |title: &str, about| Novelty {
        about,
        title: title.to_string(),
        painting: None,
        words: vec!["It pulls more than the others.".to_string()],
        figures: Vec::new(),
        slower: 0,
        on_sale: format!("{title} for $12K"),
    };
    let engine = || new("Planet 2-2-0", About::Engine("Planet Loco".to_string()));
    let record = new("A record", About::Record(1));
    both.take();
    both.until("the line is built", |both| both.built() == 2);
    let now = both.now;
    both.window.chrome.tell_new(vec![engine()], now);
    assert!(both.window.chrome.novelty().is_none());
    for size in [(640, 480), (1366, 768), (WIDTH, HEIGHT)] {
        let (chrome, host) = (&mut both.window.chrome, &mut both.window.host);
        rt3play::launch::resize(chrome, host, size);
        settle(&mut both.window, both.now);
        shot(&mut both.window, &format!("new-{}", size.0));
        assert!(both.window.chrome.skin().cut().is_empty(), "{size:?}");
    }
    both.click(Control::SeeNew(0));
    assert_eq!(
        both.window.chrome.novelty().map(|one| one.title.as_str()),
        Some("Planet 2-2-0")
    );
    both.click(Control::LeaveNew);
    assert!(both.window.chrome.rect_of(Control::SeeNew(0)).is_none());
    // It goes by itself.
    let now = both.now;
    both.window.chrome.tell_new(vec![engine()], now);
    both.now += 30_000;
    both.poll(Vec::new());
    assert!(both.window.chrome.rect_of(Control::SeeNew(0)).is_none());
    // A record of speed is the player's: it has its window as ever.
    let now = both.now;
    both.window.chrome.tell_new(vec![record], now);
    assert!(both.window.chrome.novelty().is_some());
    both.click(Control::LeaveNew);
    let options = rt3play::options::Options {
        new_together: true,
        ..both.window.chrome.options()
    };
    both.window.chrome.set_options(options);
    let now = both.now;
    both.window.chrome.tell_new(vec![engine()], now);
    assert!(both.window.chrome.novelty().is_some(), "as the options say");
    both.click(Control::LeaveNew);
    both.window.chrome.set_options(rt3play::options::Options {
        new_together: false,
        ..options
    });
    both.window.chrome.play_together(false);
    let now = both.now;
    both.window.chrome.tell_new(vec![engine()], now);
    assert!(both.window.chrome.novelty().is_some(), "who plays alone");
    drop(both);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The bot itself keeps to who decides, either way round: in a year and a half it does nothing
/// and asks of nothing where the player does that, and does the other without a word. And what it
/// builds to look and takes back stands in no log.
#[test]
fn the_bot_keeps_to_who_decides() {
    let (me, ask, bot) = (Decides::Me, Decides::Ask, Decides::Bot);
    who_decides([me, bot, bot, ask, bot, bot, bot], |session| {
        assert!(session.built_stations().is_empty() && session.trains().is_empty());
        assert!(session.industries().iter().any(|one| one.owned.is_some()));
    });
    who_decides([bot, bot, me, ask, bot, bot, bot], |session| {
        assert!(session.industries().iter().all(|one| one.owned.is_none()));
        assert!(session.built_stations().len() > 1 && !session.trains().is_empty());
        let orders = || session.orders().iter().map(|one| &one.order);
        let back = orders().filter(|one| **one == SessionOrder::RemoveLastBuild);
        assert!(back.count() > 0, "it looked somewhere");
    });
}

fn who_decides(decides: [Decides; 7], holds: impl Fn(&Session)) {
    let dir = std::env::temp_dir().join(format!("rt3play-who-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let Some(window) = Installed::open_map(&dir, "British Isles", (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping who decides");
        return;
    };
    let beside = Beside::of_the_bot(window.host.session(), None).expect("it can play along");
    let mut both = Both {
        window,
        beside,
        now: 0,
    };
    let options = rt3play::options::Options {
        new_engines: false,
        new_industry: false,
        new_recipes: false,
        records: false,
        yearly_ledger: false,
        decides,
        ..both.window.chrome.options()
    };
    both.window.chrome.set_options(options);
    both.click(Control::Start);
    both.click(Control::Speed(rt3play::clock::Speed::VeryFast));
    let month = |both: &Both| both.window.host.session().month();
    while month(&both) < 18 {
        both.until("it asks, or the time is over", |both| {
            both.asks() || month(both) >= 18
        });
        if both.asks() {
            let view = both.window.chrome.plan().expect("asked");
            println!("{} {}", view.when, view.ask);
            let words = ["Where to put", "An industry", "Trains"];
            assert!(!words.iter().any(|one| view.ask.starts_with(one)));
            both.take();
        }
    }
    let game = dir.join("session.json");
    whose::append(&game, &both.beside.take_written()).expect("written");
    both.window.host.tell_hands(whose::hands(&game));
    both.window.host.read_log();
    let session = both.window.host.session();
    holds(session);
    let log = both.window.host.log();
    let log = log.borrow();
    let told = log.events().iter().map(|one| &one.words);
    let told = told
        .filter(|words| words.starts_with("A station at"))
        .count();
    assert_eq!(told, session.built_stations().len());
    // What it did without a word.
    let mut whose = log.events().iter().filter_map(|one| log.whose(one));
    assert!(whose.any(|one| one == "By the bot itself."));
    drop(log);
    drop(both);
    let _ = std::fs::remove_dir_all(&dir);
}

/// How much the bot asks, and who decides what, is set from the plan, from the bar and from
/// the options; the bot is told, and the question that is open stays.
#[test]
fn one_says_what_the_bot_asks_about() {
    let Some((mut both, dir)) = both("asks") else {
        return;
    };
    let told = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let (made, heard) = (
        MadeUp::of(both.window.host.session()),
        std::sync::Arc::clone(&told),
    );
    both.beside = Beside::with(move || MadeUp {
        told: heard,
        ..made
    });
    both.window.chrome.set_plan(None);
    both.until("the bot asks", Both::asks);
    let last = || *told.lock().expect("whole").last().expect("told");
    let first = both.window.chrome.options().decides;
    assert_eq!(first[..6], [Decides::Ask; 6]);
    assert_eq!(last(), (Asks::Large, first));
    let deciding = Control::Plan(PlanDo::Deciding);
    let words = both.window.chrome.label_of(deciding).expect("at the foot");
    assert_eq!(words, "Asks about: the large things");
    both.click(deciding);
    for size in [(640, 480), (1366, 768), (2560, 1440), (WIDTH, HEIGHT)] {
        let (chrome, host) = (&mut both.window.chrome, &mut both.window.host);
        rt3play::launch::resize(chrome, host, size);
        for page in ["asks", "areas"] {
            settle(&mut both.window, both.now);
            shot(&mut both.window, &format!("{page}-{}", size.0));
            let cut = both.window.chrome.skin().cut();
            assert!(cut.is_empty(), "{page} at {size:?}: {cut:?}");
            let cramped = both.window.chrome.skin().cramped();
            assert!(cramped.is_empty(), "{page} at {size:?}: {cramped:?}");
            let panel = both.window.chrome.plan_rect().expect("open");
            assert!(panel.bottom() <= both.window.chrome.viewport().bottom());
            both.now += 100;
            both.click(deciding);
        }
    }
    both.click(Control::Plan(PlanDo::About(Asks::Medal)));
    both.click(deciding);
    both.click(Control::Plan(PlanDo::Decide(1, Decides::Bot)));
    both.click(Control::Plan(PlanDo::Decide(3, Decides::Me)));
    both.click(Control::Plan(PlanDo::Decided));
    let mut areas = first;
    (areas[1], areas[3]) = (Decides::Bot, Decides::Me);
    both.poll(Vec::new());
    let options = both.window.chrome.options();
    assert_eq!((options.asks, options.decides), (Asks::Medal, areas));
    // The bot hears it, and asks again what it still has to.
    both.until("it asks again", Both::asks);
    assert!(both.window.chrome.rect_of(TAKE).is_some());
    both.take();
    both.until("the line is built", |both| both.built() == 2);
    assert_eq!(last(), (Asks::Medal, areas));
    // The bar's button leads there too where nothing is asked, and Esc closes it.
    rt3play::launch::resize(&mut both.window.chrome, &mut both.window.host, (1366, 768));
    both.window.chrome.tell_partner(true);
    both.click(Control::Who(Who::Together));
    assert!(both.window.chrome.label_of(deciding).is_some());
    both.poll(vec![HostKey::Escape]);
    assert!(both.window.chrome.label_of(deciding).is_none());
    // And the options.
    for page in [MenuPage::Main, MenuPage::Options, MenuPage::Windows] {
        both.click(Control::Menu(MenuDo::Show(page)));
    }
    settle(&mut both.window, both.now);
    shot(&mut both.window, "asks-options");
    both.click(Control::Menu(MenuDo::Deciding));
    assert!(!both.window.chrome.menu_open());
    assert!(both.window.chrome.label_of(deciding).is_some());
    drop(both);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_keys_answer_and_nothing_is_bought_by_accident() {
    let Some((mut both, dir)) = both("keys") else {
        return;
    };
    // The first Enter may have been meant for something else.
    both.poll(vec![HostKey::Enter]);
    both.poll(Vec::new());
    assert!(both.asks() && both.built() == 0);
    // Esc folds the panel and decides nothing.
    both.poll(vec![HostKey::Escape]);
    assert!(both.window.chrome.rect_of(TAKE).is_none() && both.asks());
    both.poll(vec![HostKey::Enter]);
    both.poll(Vec::new());
    assert!(
        both.asks() && both.built() == 0,
        "a folded panel takes no Enter"
    );
    both.click(Control::Plan(PlanDo::Fold));
    both.poll(vec![HostKey::LookAgain(2)]);
    assert_eq!(both.window.chrome.plan_in_hand(), Some(1));
    // I do it myself: the tool is in hand, and the bot looks again when it is told to.
    both.poll(vec![HostKey::Plan(PlanKey::Myself)]);
    both.poll(Vec::new());
    assert_eq!(both.window.host.core().tool(), client_core::Tool::Station);
    shot(&mut both.window, "wired-mine");
    both.poll(vec![HostKey::Plan(PlanKey::GoOn)]);
    both.until("it asks again", Both::asks);
    assert_eq!(both.window.chrome.plan_in_hand(), Some(0));
    // All of the month is asked for twice, and something else between takes it back.
    let all = Control::Plan(PlanDo::TakeAll);
    both.click(all);
    assert!(both.asks() && both.built() == 0);
    let label = both.window.chrome.label_of(all).expect("shown");
    assert_eq!(label, "Yes, all: up to $1,100K");
    shot(&mut both.window, "wired-sure");
    both.click(Control::Plan(PlanDo::Show(0)));
    let label = both.window.chrome.label_of(all).expect("shown");
    assert_eq!(label, "Let it decide this month");
    both.poll(vec![HostKey::Plan(PlanKey::None)]);
    both.until("it is done", |both| both.window.chrome.plan().is_none());
    let said = both.window.chrome.banner().expect("until when");
    assert_eq!(said, "Not again before March 1830");
    assert_eq!(both.built(), 0);
    drop(both);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_game_goes_on_beside_a_plan_where_that_is_wanted() {
    let Some((mut both, dir)) = both("waits") else {
        return;
    };
    let options = rt3play::options::Options {
        plan_waits: true,
        ..both.window.chrome.options()
    };
    both.window.chrome.set_options(options);
    both.click(Control::Clock { paused: false });
    let month = |both: &Both| both.window.host.session().month();
    both.until("a month passes", |both| month(both) == 2 && both.asks());
    // What it asked a month ago went by itself, and the new one is a strip.
    assert!(both.window.chrome.rect_of(TAKE).is_none());
    shot(&mut both.window, "wired-waits");
    both.click(Control::Plan(PlanDo::Fold));
    both.take();
    both.until("the line is built", |both| both.built() == 2);
    drop(both);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Five years with the bot itself, every answer given by the mouse: what it offers can be had,
/// fits the panel, and the railway grows. `RT3_PLAN_MAP` names another map, and
/// `RT3_PLAN_YEARS` another time.
#[test]
fn five_years_are_played_together_with_the_bot() {
    let map = std::env::var("RT3_PLAN_MAP").unwrap_or("British Isles".to_string());
    let years = std::env::var("RT3_PLAN_YEARS").ok();
    let years: u32 = years.and_then(|years| years.parse().ok()).unwrap_or(5);
    let dir = std::env::temp_dir().join(format!("rt3play-five-years-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let Some(window) = Installed::open_map(&dir, &map, (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping five years together");
        return;
    };
    let beside = Beside::of_the_bot(window.host.session(), None).expect("it can play along");
    let mut both = Both {
        window,
        beside,
        now: 0,
    };
    both.click(Control::Start);
    // No window opens by itself but the papers, which are read.
    let options = rt3play::options::Options {
        new_engines: false,
        new_industry: false,
        new_recipes: false,
        records: false,
        yearly_ledger: false,
        ..both.window.chrome.options()
    };
    both.window.chrome.set_options(options);
    both.click(Control::Speed(rt3play::clock::Speed::VeryFast));
    let mut changed = false;
    let (mut asked, mut kinds) = (0, std::collections::BTreeSet::new());
    let month = |both: &Both| both.window.host.session().month();
    while month(&both) < years * 12 {
        both.until("it asks, or the time is over", |both| {
            both.asks() || month(both) >= years * 12
        });
        // What the map has to tell may open only now.
        both.poll(Vec::new());
        if !both.asks() {
            continue;
        }
        asked += 1;
        let view = both.window.chrome.plan().expect("asked").clone();
        for size in [(640, 480), (1366, 768), (WIDTH, HEIGHT)] {
            let (chrome, host) = (&mut both.window.chrome, &mut both.window.host);
            rt3play::launch::resize(chrome, host, size);
            settle(&mut both.window, both.now);
            let free = both.window.chrome.beside_the_plan();
            both.window.host.leave_room(free);
            let chrome = &both.window.chrome;
            let (panel, pane) = (chrome.plan_rect().expect("open"), chrome.viewport());
            let take = chrome.rect_of(TAKE).expect("shown");
            assert!(take.bottom() <= panel.bottom(), "{size:?}: {view:#?}");
            assert!(panel.bottom() <= pane.bottom(), "{size:?}: {view:#?}");
            let last = chrome.rect_of(Control::Plan(PlanDo::TakeAll));
            let last = last.expect("shown").bottom();
            assert!(last <= panel.bottom(), "{size:?}: {view:#?}");
            let cut = chrome.names_cut();
            assert!(cut.is_empty(), "{size:?}: {cut:?}");
            // One picture of each kind of question.
            let words: String = view.ask.chars().take(22).collect();
            let name = format!("real-{map}-{words}-{}", size.0);
            if kinds.insert((name.clone(), view.options.len())) {
                shot(&mut both.window, &format!("{name}-{}", view.options.len()));
            }
            let cut = both.window.chrome.skin().cut();
            assert!(cut.is_empty(), "{size:?}: {cut:?}");
        }
        both.now += 100;
        if asked == 4 {
            // The game is closed while it asks, and comes back to the same question.
            let known = (0..200).find_map(|_| {
                both.poll(Vec::new());
                std::thread::sleep(std::time::Duration::from_millis(5));
                both.beside.take_kept()
            });
            let known = known.expect("what it knows");
            both.window.host.save().expect("kept");
            let digest = both.window.host.session().state_digest();
            drop(both);
            let window = Installed::resume(&dir, WIDTH, HEIGHT).expect("it opens again");
            assert_eq!(window.host.session().state_digest(), digest);
            let beside = Beside::of_the_bot(window.host.session(), Some(&known));
            both = Both {
                window,
                beside: beside.expect("it plays on"),
                now: 0,
            };
            both.window.chrome.set_options(options);
            both.click(Control::Speed(rt3play::clock::Speed::VeryFast));
            both.until("it asks again", Both::asks);
            let again = both.window.chrome.plan().expect("asked");
            assert_eq!(again.options, view.options);
            assert_eq!(again.ask, view.ask);
        }
        // Each third time another than the bot's.
        let count = view.options.len();
        let knobs = view.options.iter().position(|one| !one.knobs.is_empty());
        let nth = match knobs.filter(|_| !changed) {
            Some(nth) => nth,
            None if asked % 3 == 0 => 2.min(count - 1),
            None => 0,
        };
        both.click(Control::Plan(PlanDo::Show(nth)));
        // And the first that can be changed is, before it is taken.
        if !changed && !view.options[nth].knobs.is_empty() {
            changed = true;
            both.click(Control::Plan(PlanDo::Change));
            let knobs = &view.options[nth].knobs;
            let cars = knobs.iter().position(|[what, _]| what == "Cars");
            let knob = Control::Plan(PlanDo::Less(cars.expect("a train has cars")));
            both.click(knob);
            both.click(knob);
            both.until("it is reckoned", |both| !both.beside.reckons());
            let now = both.window.chrome.plan().expect("asked").options[nth].clone();
            println!(
                "{:?} -> {:?}, {:?}",
                view.options[nth].figures, now.figures, now.knobs
            );
            assert!(now.before.is_some(), "{:?}", both.window.chrome.banner());
            shot(&mut both.window, &format!("real-changed-{map}-{asked}"));
            for size in [(640, 480), (WIDTH, HEIGHT)] {
                let (chrome, host) = (&mut both.window.chrome, &mut both.window.host);
                rt3play::launch::resize(chrome, host, size);
                settle(&mut both.window, both.now);
                shot(&mut both.window, &format!("real-changed-{map}-{}", size.0));
                let chrome = &both.window.chrome;
                let panel = chrome.plan_rect().expect("open");
                let last = chrome.rect_of(Control::Plan(PlanDo::TakeAll));
                let last = last.expect("shown");
                assert!(
                    last.bottom() <= panel.bottom(),
                    "{size:?}: {last:?} {panel:?}"
                );
            }
            both.now += 100;
        }
        let before = both.window.host.session().orders().len();
        let since = std::time::Instant::now();
        both.take();
        both.until("it goes on", |both| !both.beside.thinks());
        let waited = since.elapsed().as_secs_f64();
        let given = both.window.host.session().orders().len() - before;
        let banner = both.window.chrome.banner().unwrap_or_default().to_string();
        println!(
            "{} {} -> {} ({given} orders, {waited:.1} s) {banner}",
            view.when, view.ask, view.options[nth].what
        );
        assert!(!banner.starts_with("The bot could not"), "{banner}");
    }
    let session = both.window.host.session();
    println!(
        "{asked} times asked; {} stations, {} trains, {} industries, {:?}",
        session.built_stations().len(),
        session.trains().len(),
        session
            .industries()
            .iter()
            .filter(|one| one.owned.is_some())
            .count(),
        session.outcome(),
    );
    assert!(asked > 0);
    drop(both);
    let _ = std::fs::remove_dir_all(&dir);
}

impl Both {
    /// Closes the game while it asks, and opens it again: the bot is there with the same question.
    fn close_and_open(&mut self, dir: &std::path::Path) {
        let asked = self.window.chrome.plan().expect("asked").clone();
        let known = (0..400).find_map(|_| {
            self.poll(Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.beside.take_kept()
        });
        let known = known.expect("what it knows");
        let options = self.window.chrome.options();
        self.click(Control::Save);
        let digest = self.window.host.session().state_digest();
        // The old window goes first: its locks are on the game.
        self.window = Window::new();
        self.window = Installed::resume(dir, WIDTH, HEIGHT).expect("it opens again");
        let session = self.window.host.session();
        assert_eq!(session.state_digest(), digest);
        self.beside = Beside::of_the_bot(session, Some(&known)).expect("it plays on");
        self.window.chrome.set_options(options);
        self.click(Control::Speed(rt3play::clock::Speed::VeryFast));
        self.until("it asks again", Both::asks);
        let again = self.window.chrome.plan().expect("asked");
        assert_eq!(
            (&again.ask, &again.options),
            (&asked.ask, &asked.options),
            "the same question"
        );
    }

    /// Builds the line of an option by hand: two stations, the track between them and a train,
    /// all with the mouse.
    fn build_it(&mut self, nth: usize) {
        let planned = self.window.host.planned()[nth].clone();
        let (stations, trains) = {
            let session = self.window.host.session();
            (session.built_stations().len(), session.trains().len())
        };
        self.click(Control::Plan(PlanDo::Show(nth)));
        self.click(Control::Plan(PlanDo::Myself));
        assert_eq!(self.window.host.core().tool(), client_core::Tool::Station);
        for at in &planned.stations {
            let there = self.window.chrome.overview_pixel(*at);
            let (x, y) = there.expect("on the small map");
            self.now += 100;
            self.window.click((x as f32, y as f32), self.now);
            self.poll(Vec::new());
            let at = in_view(&self.window, *at, true);
            self.now += 100;
            self.window.click(at, self.now);
            self.poll(Vec::new());
        }
        let session = self.window.host.session();
        assert_eq!(session.built_stations().len(), stations + 2);
        let ids: Vec<usize> = session.built_stations()[stations..]
            .iter()
            .map(|one| one.id)
            .collect();
        shot(&mut self.window, "won-mine");
        self.click(Control::Tool(client_core::Tool::Track));
        self.click(Control::Route);
        let paths = self.window.host.session().network().paths().len();
        assert!(paths > 0, "{:?}", self.window.host.notice());
        self.click(Control::Tool(client_core::Tool::Train));
        self.click(Control::Buy);
        for id in ids {
            self.click(Control::AddStop(id));
        }
        self.click(Control::Dispatch);
        let bought = self.window.host.session().trains().len();
        assert_eq!(bought, trains + 1, "{:?}", self.window.host.notice());
        self.click(Control::Plan(PlanDo::GoOn));
    }
}

/// A scenario is won together with the bot, from its first day to the medal, by the mouse
/// alone. On the way the player builds a line of their own, takes what the bot would not,
/// changes a train, says No, and closes the game at a question; then they take what the bot
/// says. `RT3_WON_MAP` and `RT3_WON_SEED` name another game.
#[test]
fn a_scenario_is_won_together_with_the_bot() {
    let map = std::env::var("RT3_WON_MAP").unwrap_or("South East USA".to_string());
    let seed = std::env::var("RT3_WON_SEED").ok();
    let seed: u64 = seed.and_then(|seed| seed.parse().ok()).unwrap_or(301);
    let dir = std::env::temp_dir().join(format!("rt3play-won-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let Some(window) = Installed::open_map_of(&dir, &map, (WIDTH, HEIGHT), (true, seed)) else {
        eprintln!("RT3_HOME unset; skipping a scenario won together");
        return;
    };
    let beside = Beside::of_the_bot(window.host.session(), None).expect("it can play along");
    let mut both = Both {
        window,
        beside,
        now: 0,
    };
    let options = rt3play::options::Options {
        new_engines: false,
        new_industry: false,
        new_recipes: false,
        records: false,
        yearly_ledger: false,
        asks: Asks::Everything,
        ..both.window.chrome.options()
    };
    both.window.chrome.set_options(options);
    both.click(Control::Start);
    both.click(Control::Speed(rt3play::clock::Speed::VeryFast));
    // What is still to be done once, in this order, each as soon as a question allows it.
    let mut to_do = vec!["build", "close", "another", "change", "no"];
    let mut asked = 0;
    let mut written = Vec::new();
    let over = |both: &Both| both.window.host.session().outcome() != Outcome::Pending;
    loop {
        both.until("it asks, or the game is decided", |both| {
            both.asks() || over(both)
        });
        both.poll(Vec::new());
        if over(&both) {
            break;
        }
        if !both.asks() {
            continue;
        }
        asked += 1;
        written.extend(both.beside.take_written());
        let view = both.window.chrome.plan().expect("asked").clone();
        let lines: Vec<bool> = (both.window.host.planned().iter())
            .map(|one| !one.lines.is_empty() && one.stations.len() == 2)
            .collect();
        let line = lines.iter().position(|line| *line);
        let knobs = view.options.iter().position(|one| !one.knobs.is_empty());
        let money = view.options.len() > 2;
        let done = match to_do.first().copied() {
            Some("build") if line.is_some() => {
                both.build_it(line.expect("a line"));
                "build"
            }
            Some("close") => {
                both.close_and_open(&dir);
                both.take();
                "close"
            }
            Some("another") if money => {
                both.click(Control::Plan(PlanDo::Show(2)));
                shot(&mut both.window, "won-another");
                both.take();
                "another"
            }
            Some("change") if knobs.is_some() => {
                let nth = knobs.expect("a train");
                both.click(Control::Plan(PlanDo::Show(nth)));
                both.click(Control::Plan(PlanDo::Change));
                let all = &view.options[nth].knobs;
                let cars = all.iter().position(|[what, _]| what == "Cars");
                let cars = cars.expect("a train has cars");
                both.click(Control::Plan(PlanDo::Less(cars)));
                both.until("it is reckoned", |both| !both.beside.reckons());
                let now = both.window.chrome.plan().expect("asked").options[nth].clone();
                assert_ne!(
                    now.knobs[cars],
                    all[cars],
                    "{:?}",
                    both.window.chrome.banner()
                );
                shot(&mut both.window, "won-changed");
                both.take();
                "change"
            }
            Some("no") if money => {
                both.now += 600;
                both.click(Control::Plan(PlanDo::None));
                "no"
            }
            _ => {
                both.take();
                ""
            }
        };
        both.until("it goes on", |both| !both.beside.thinks());
        let banner = both.window.chrome.banner().unwrap_or_default().to_string();
        assert!(!banner.starts_with("The bot could not"), "{banner}");
        if !done.is_empty() {
            to_do.remove(0);
            println!("{done}: {}, {} {banner}", view.when, view.ask);
        }
    }
    let session = both.window.host.session();
    println!(
        "{map} {seed}: {}; {asked} times asked, {} stations, {} trains; left to do {to_do:?}",
        session.outcome().describe(),
        session.built_stations().len(),
        session.trains().len(),
    );
    assert!(matches!(session.outcome(), Outcome::Medal { .. }));
    assert!(to_do.is_empty(), "{to_do:?}");
    // Who gave each order is written down, and the log says it.
    written.extend(both.beside.take_written());
    both.window.host.save().expect("kept");
    let game = dir.join("session.json");
    whose::append(&game, &written).expect("written");
    if let Some(to) = std::env::var_os("RT3_WON_KEPT") {
        for file in ["session.json", "orders.jsonl", "played-together.jsonl"] {
            std::fs::copy(dir.join(file), std::path::Path::new(&to).join(file)).expect("kept");
        }
    }
    assert_eq!(whose::played(&game), Played::Together);
    let hands = whose::hands(&game);
    let orders = both.window.host.session().orders();
    let count = |whose| {
        let of = (0..orders.len()).filter(|one| hands.of(*one) == Some(whose));
        of.collect::<Vec<usize>>()
    };
    let many = [Whose::You, Whose::Taken, Whose::Bot].map(|whose| count(whose).len());
    println!("by you, taken, by the bot: {many:?} of {}", orders.len());
    // Two stations, track, a train and where it goes: these the player gave by hand.
    let of_mine = count(Whose::You);
    assert_eq!(of_mine.len(), 5, "{of_mine:?}");
    assert!(many[1] > 50 && many[2] > 50, "{many:?}");
    let lines = whose::lines(&game);
    let answers = lines.iter().filter(|one| one["what"] == "asked");
    let answers: Vec<String> = answers.map(|one| one["answer"].to_string()).collect();
    assert!(answers.iter().any(|one| one == "\"no\""));
    assert!(answers.iter().any(|one| one.contains("changed")));
    assert!(answers.iter().any(|one| one == "{\"take\":2}"));
    both.window.host.tell_hands(hands);
    both.window.host.read_log();
    {
        let log = both.window.host.log();
        let log = log.borrow();
        let told = |begins: &str| {
            let event = log
                .events()
                .iter()
                .find(|one| one.words.starts_with(begins));
            event.and_then(|one| log.whose(one))
        };
        assert_eq!(told("A station at"), Some("By you."));
        let taken = log.events().iter().filter_map(|one| log.whose(one));
        assert!(taken.filter(|one| one.starts_with("Proposed")).count() > 20);
        // Each train was told by its own number as it was bought, also where several were at once.
        let bought = log.events().iter().filter_map(|one| {
            let (train, rest) = one.words.split_once(" is bought")?;
            train.starts_with("Train ").then_some((train, rest))
        });
        let bought: Vec<(&str, &str)> = bought.collect();
        let each: std::collections::BTreeSet<_> = bought.iter().map(|one| one.0).collect();
        assert_eq!(each.len(), bought.len(), "{bought:?}");
        assert!(
            bought.iter().all(|one| one.1.starts_with(", from ")),
            "{bought:?}"
        );
        // A train that arrives was ordered by nobody.
        let arrives = log
            .events()
            .iter()
            .find(|one| one.words.contains("arrives"));
        assert_eq!(arrives.and_then(|one| log.whose(one)), None);
    }
    both.poll(Vec::new());
    assert!(both.window.chrome.result_open());
    shot(&mut both.window, "won-medal");
    both.click(Control::Continue);
    both.click(Control::Log);
    settle(&mut both.window, both.now);
    shot(&mut both.window, "won-log");
    drop(both);
    let _ = std::fs::remove_dir_all(&dir);
}
