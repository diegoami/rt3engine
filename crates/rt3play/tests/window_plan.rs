//! The plan of the month (#776) as it is designed: a made-up proposal over a real map, whose
//! lines are routed and priced by the game and whose earnings are invented. With
//! `RT3_PLAN_SHOTS` its pictures are kept there; they stay private.

mod common;

use common::*;
use engine::session::{Session, SessionOrder, StationSize};
use engine::track::distance;
use rt3play::chrome::{Control, PlanDo, PlanOption, PlanView};
use rt3play::host::planned::Planned;

fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_PLAN_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

/// The line between two towns as the game would lay it, its stations, and what all costs.
fn line(session: &Session, towns: [[f64; 2]; 2]) -> Option<(Planned, f64)> {
    let mut copy = session.clone();
    let before = copy.player().cash;
    for town in towns {
        let sites = (-12..=12).flat_map(|x| (-12..=12).map(move |z| (x, z)));
        let sites = sites.map(|(x, z)| [town[0] + 46.0 * x as f64, town[1] + 46.0 * z as f64]);
        let sites = sites.filter(|at| copy.check_trackside_station(*at, 0.0).is_ok());
        let sites = sites.filter(|at| has_a_way_out(&copy, *at));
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
    let order = rt3ctl::session_cmd::route_order_by(&copy, many - 1, many, laying, look).ok()?;
    let own = copy.network().paths().len();
    copy.apply(order).ok()?;
    let lines = copy.network().paths()[own..].to_vec();
    let planned = Planned {
        lines,
        stations: stations[many - 2..].to_vec(),
        building: None,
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
        options,
    };
    let of_works = Planned {
        building: Some(works.at),
        ..Planned::default()
    };
    let all = vec![first.1, second.1, of_works, Planned::default()];
    (view, all)
}

/// A question as a map asks it, in words of our own.
fn question() -> PlanView {
    let answer = |what: &str, medal: &str, why: &str| PlanOption {
        what: what.to_string(),
        medal: medal.to_string(),
        why: why.to_string(),
        ..PlanOption::default()
    };
    let mut options = vec![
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
    options[0].of_the_bot = true;
    PlanView {
        when: "March 1834".to_string(),
        ask: "The council of the next county offers you the right to build there at half its \
              price. It wants an answer before the month is over."
            .to_string(),
        nth: 2,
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
        window.host.look_over_planned(free);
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
        window.chrome.set_plan(None);
        window.chrome.bot_thinks(true);
        settle_plan(&mut window, &[], t + 950);
        shot(&mut window, &format!("thinks-{tag}"));
        window.chrome.bot_thinks(false);
        let cut = window.chrome.skin().cut();
        assert!(cut.is_empty(), "{size:?}: {cut:?}");
    }
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}
