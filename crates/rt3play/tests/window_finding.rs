//! Finding places in the window (#387), by mouse at 800 × 600: the towns' names
//! from far away, and a condition of the goal that leads to where it is about.
//! The second is over the installation's maps and skips itself without `RT3_HOME`.

mod common;
use common::*;
use engine::session::Place;
use engine::territory::Way;
use rt3play::chrome::{Camera, Control};
use rt3play::goal::What;

/// Writes a private picture when `RT3_FINDING_SHOTS` names a directory.
fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_FINDING_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

/// From far away the goal's towns are named first, and another only where its name
/// touches none of theirs.
#[test]
fn far_away_a_town_is_named_where_there_is_room() {
    let picture = |others: &[(&str, [f64; 2])]| {
        let mut places = session().places().to_vec();
        places.extend(others.iter().map(|(name, at)| Place {
            name: name.to_string(),
            at: *at,
        }));
        let session = session().with_places(places).expect("places");
        let mut window = over(session);
        window.click_control(Control::Start, 50);
        window.click_control(Control::Camera(Camera::ZoomOut), 100);
        assert_eq!(window.host.view().px_per_cell(), 8);
        settle(&mut window, 200);
        // The world alone: the radar marks every town.
        window.host.frame().expect("a frame")
    };
    let plain = picture(&[]);
    let near = picture(&[("Nearby", [1_010.0, 1_460.0])]);
    // The plates under the names: a town also has houses, which are not its name.
    let plates = |frame: &raster2d::Frame| {
        let dots = frame.rgba.chunks(4);
        dots.filter(|dot| dot[..3] == [20, 25, 30]).count()
    };
    let two = plates(&plain);
    assert!(two > 500, "{two}");
    assert_eq!(plates(&near), two, "Westville's name is there");
    let apart = picture(&[("Southport", [700.0, 3_300.0])]);
    assert!(plates(&apart) > two + 200, "Southport is named");
}

#[test]
fn a_condition_of_the_goal_leads_to_its_places() {
    let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the places of the goals");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3play-finding-{}", std::process::id()));
    for map in ["Texas Tea", "War Effort"] {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a directory");
        let _ = rt3ctl::session_cmd::run(rt3ctl::session_cmd::SessionCommand {
            checkpoint: dir.join("session.json"),
            log: dir.join("orders.jsonl"),
            path: Some(home.clone()),
            json: false,
            action: rt3ctl::session_cmd::Action::InitMap {
                map: map.to_string(),
                months: 600,
                seed: 7,
                costs: true,
                computer_players: 0,
            },
        });
        let mut window = Installed::resume(&dir, WIDTH, HEIGHT).expect("the installation");
        settle(&mut window, 100);
        shot(&mut window, &format!("opening-{map}"));
        let digest = window.host.session().state_digest();
        let wants = window.host.goal().expect("a goal").wants;
        let mut t = 1_000;
        for (index, want) in wants.iter().enumerate() {
            let find = Control::FindGoal(index);
            assert_eq!(
                window.chrome.rect_of(find).is_some(),
                want.what.has_places(),
                "{want:?}"
            );
            if !want.what.has_places() {
                continue;
            }
            let mut seen: Vec<String> = Vec::new();
            for _ in 0..2 {
                t += 1_000;
                window.click_control(find, t);
                let said = window.chrome.banner().expect("it says where").to_string();
                seen.push(said);
            }
            println!("{map}, {:?}: {seen:?}", want.what);
            if index + 1 == wants.len() {
                shot(&mut window, &format!("found-{map}"));
            }
            let What::Loads { cargo, at, .. } = &want.what else {
                continue;
            };
            let cargo = cargo.as_ref().expect("a cargo").to_lowercase();
            if *at == Some((Way::To, 5)) && cargo != "weapons" {
                // The port, and at the next click goods to bring there: the map gives them once.
                assert!(seen[0].starts_with("Norfolk, in USRA Port"), "{seen:?}");
                let there = format!(" loads of {cargo} near ");
                assert!(seen[1].contains(&there), "{seen:?}");
            } else if map == "Texas Tea" {
                let has = |said: &String| said.contains(" loads of ") && said.contains(&cargo);
                assert!(seen.iter().all(has), "{seen:?}");
                assert_ne!(seen[0], seen[1], "another place at the next click");
            }
            if let Some((Way::From, id)) = at {
                let session = window.host.session();
                let own = session.territories().expect("a map of them");
                let found = own.counted_at(window.host.view().centre());
                assert_eq!(found, Some(*id), "{seen:?}");
            }
        }
        assert_eq!(window.host.session().state_digest(), digest);
        assert_eq!(window.host.orders().len(), 0, "looking orders nothing");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Once a scenario is decided its date has passed. The pane then keeps what the
/// medal asked, done, and does not start again with a line that is missing.
#[test]
fn a_scenario_that_is_won_keeps_its_conditions() {
    use engine::rules::Rules;
    use engine::session::{Outcome, ScenarioRules, Session, RULES_VERSION};
    use rt3_kit::events::kind::{Action, Measure, Medal};
    use rt3_kit::events::scenario::*;
    let condition = |measure, comparison, operand| Condition {
        kind: 0,
        measure,
        comparison,
        operand: Operand::Value(operand),
        join: Join::And,
        places: [0, 0],
        cargo: None,
    };
    let list = |effects| EffectList {
        target: Target::Tested,
        territory: 0,
        once_per_object: false,
        effects,
    };
    let win = Effect {
        kind: 0,
        action: Action::Win(Medal::Bronze),
        value: 1,
        operation: Operation::Flag,
        lasts: None,
        site: None,
        name: None,
    };
    let bronze = ScenarioEvent {
        id: 1,
        name: Vec::new(),
        text: Vec::new(),
        headline: Vec::new(),
        answers: Default::default(),
        display: Display::Dialog,
        trigger: Trigger::YearEnd,
        mode: Mode::SinglePlayer,
        once: true,
        companies: Tested::All,
        players: Tested::All,
        territory: Territory::All,
        conditions: vec![
            condition(Measure::CurrentYear, Comparison::Equal, 1840),
            condition(Measure::CompanyBookValue, Comparison::AtLeast, 100_000),
        ],
        effects: [win]
            .map(|one| list(vec![one]))
            .into_iter()
            .chain([list(Vec::new()), list(Vec::new()), list(Vec::new())])
            .collect::<Vec<_>>()
            .try_into()
            .expect("four lists"),
    };
    let shared = session();
    let mut rules = *shared.rules();
    rules.company.initial_cash = 250_000.0;
    let start = Session::from_map(shared.world().clone(), 1840, rules);
    let start = start.and_then(|session| {
        session.with_rules(ScenarioRules {
            version: RULES_VERSION,
            rules: Rules::new(Scenario {
                events: vec![bronze],
                end_offset: 0,
            }),
            cities: Default::default(),
            territories: Vec::new(),
        })
    });
    let mut window = over(start.expect("a map start"));
    let before = window.host.goal().expect("a goal");
    assert_eq!(before.objective, "Reach a book value of $100K");
    window.host.advance(12 * 50);
    let won = window.host.session().outcome();
    assert!(matches!(won, Outcome::Medal { .. }), "{}", won.describe());
    let after = window.host.goal().expect("a goal");
    assert_eq!(after.objective, before.objective);
    assert_eq!(after.steps, before.steps);
    assert!(after.steps[0].1, "{:?}", after.steps);
}
