//! Scenarios beside *Go West!*, judged by their maps' own rules (#374): the
//! launcher's list against the installation's maps, *Eastern Canada* won in the
//! window with the mouse alone, and *Italy*'s lines laid so, over water (#377). They skip themselves without `RT3_HOME`.

mod common;
use client_core::Tool;
use common::*;
use engine::rules::Verdict;
use engine::session::Outcome;
use rt3_kit::events::kind::Medal;
use rt3play::chrome::Control;
use rt3play::launch::{Launcher, Play, Shelf, Started, Target, OFFERS};
use rt3play::Projection;
use std::path::{Path, PathBuf};

/// A launcher over an empty shelf.
fn launcher(dir: &Path, home: &Path) -> Launcher {
    let _ = std::fs::remove_dir_all(dir);
    let shelf = Shelf::new(dir.to_path_buf(), "the saves folder".to_string());
    let skin = std::rc::Rc::new(rt3play::skin::Skin::load(home).expect("the art"));
    Launcher::new((WIDTH, HEIGHT), skin, Some(shelf), Ok(home.to_path_buf()))
}

fn press(launcher: &mut Launcher, target: Target) {
    let (x, y) = launcher.rect_of(target).expect("a target").centre();
    for down in [false, true, false] {
        launcher.route(&pointer(Some((x as f32, y as f32)), down, 0.0, 0));
    }
}

/// Chooses the scenario after the one that is offered, from the list of all.
fn another(launcher: &mut Launcher) {
    let next = (launcher.offered() + 1) % rt3play::launch::OFFERS.len();
    press(launcher, Target::Another);
    press(launcher, Target::Offer(next));
}

fn start(launcher: &mut Launcher, target: Target) -> Window {
    start_with(launcher, target, false)
}

/// A game of the map without costs and with its goal, as *Play sandbox* began one before it
/// had the original's sandbox, which has none: lines are laid in it without a care for money.
fn without_costs(dir: &Path, home: &Path, map: &str) -> (Launcher, Window) {
    let _ = std::fs::remove_dir_all(dir);
    let shelf = Shelf::new(dir.to_path_buf(), "the saves folder".to_string());
    shelf.create(home, map, false).expect("a game");
    let skin = std::rc::Rc::new(rt3play::skin::Skin::load(home).expect("the art"));
    let root = Ok(home.to_path_buf());
    let mut launcher = Launcher::new((WIDTH, HEIGHT), skin, Some(shelf), root);
    let window = start(&mut launcher, Target::Continue);
    (launcher, window)
}

/// The same, with declared `boxes` for the models where nobody looks at the world.
fn start_with(launcher: &mut Launcher, target: Target, boxes: bool) -> Window {
    press(launcher, target);
    picture(&launcher.draw(), "opening");
    let play = Play {
        width: WIDTH,
        height: HEIGHT,
        projection: Projection::ThreeD,
        boxes,
        profile: Default::default(),
    };
    let Started { chrome, host, .. } = launcher
        .open(play)
        .unwrap_or_else(|| panic!("{:?}", launcher.words()));
    Window {
        chrome,
        host,
        clock: rt3play::clock::SessionClock::new(500, true),
    }
}

fn shot(window: &mut Window, name: &str) {
    if std::env::var_os("RT3_SCENARIO_SHOTS").is_none() {
        return;
    }
    picture(&window.frame(), name);
}

/// Writes a private picture when `RT3_SCENARIO_SHOTS` names a directory.
fn picture(frame: &raster2d::Frame, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_SCENARIO_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(frame)).expect("written");
    }
}

/// Every line of the briefing is on its page, under each profile: the community
/// patch's has a sentence of its own.
fn briefing_fits(window: &mut Window, map: &str) {
    let mut state = window.host.chrome_state(true);
    for profile in rt3_kit::profile::Profile::ALL {
        state.files.as_mut().expect("kept").profile = profile;
        let spare = window.chrome.briefing_spare(&state);
        assert!(spare >= 0, "{map}: a line of the briefing is cut");
        let words = window.chrome.briefing_text(&state);
        assert!(words.contains("The clock is paused."), "{map}: {words}");
    }
}

/// How each scenario starts with costs: made by the program with `RT3_STARTS_TABLE=<file>`
/// and looked through (`docs/evidence/scenario-starts-v1.md`).
const STARTS: &str = include_str!("../../../docs/evidence/scenario-starts-v1.tsv");
/// Those whose date and money were held against the original's own saves of the first day.
const COMPARED: [&str; 8] = [
    "Britain",
    "Crossing the Alps",
    "Germantown",
    "Germany",
    "Italy",
    "Orient Express",
    "Pacific Coastal",
    "South East USA",
];

/// The maps that are lost by more than a year without a medal, and what of it the briefing
/// says (#754).
const LOSSES: [(&str, &str); 14] = [
    (
        "Mexico",
        "Without a medal it is lost as 1890 ends, without industry profit",
    ),
    ("Mexico", "industry profit $7,500K by 1890"),
    (
        "Southern Pacific",
        "Without a medal it is lost as 1881 begins, without a line between",
    ),
    (
        "Germany",
        "Without a medal it is lost as 1902 ends, with fewer than 50 towns",
    ),
    (
        "Spanish Mainline",
        "lost in 1902; the 6th time that a year from 1881 on begins",
    ),
    (
        "Alternate USA",
        "10 points with each of 9 countries at once",
    ),
    (
        "California Island",
        "as a year begins, if you run no company",
    ),
    ("Dutchlantis", "as a year begins, if you run no company"),
    ("Italy", "as 1948 begins, if you run no company"),
    ("Orient Express", "from 1881, if you run no company"),
    ("Poland", "as a year begins, if you run no company"),
    ("Third Republic", "from 1876, if you run no company"),
    ("Central Pacific", "as a year begins, if no company is left"),
    (
        "Rhodes Unfinished",
        "as a year begins, if no company is left",
    ),
];

/// A line of that table: the map, whether it was compared, the date, the cash, the level, what
/// is to be done, the medals and the year it is lost in.
fn start_of(window: &Window, map: &str) -> String {
    let session = window.host.session();
    let goal = window.host.goal().expect("a goal");
    let or_none = |words: Option<String>| words.unwrap_or_else(|| "-".to_string());
    let compared = if COMPARED.contains(&map) { "yes" } else { "no" };
    [
        map.to_string(),
        compared.to_string(),
        session.date().expect("a date").to_string(),
        session.player().cash.to_string(),
        or_none(session.level().map(|level| format!("{level:?}"))),
        goal.objective,
        goal.medals.join("; "),
        or_none(goal.lost.map(|year| year.to_string())),
    ]
    .join("\t")
}

/// The same of the real games with costs, whose medals ask for more than a
/// sandbox's; and each has the date, the cash, the level and the goals of the table.
#[test]
fn every_scenario_starts_with_costs_as_the_table_has_it_and_no_briefing_is_cut() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the briefings with costs");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3play-costly-{}", std::process::id()));
    let starts = std::sync::Mutex::new(std::collections::BTreeMap::new());
    let check = |part: usize| {
        let dir = dir.join(part.to_string());
        let mut launcher = launcher(&dir, &home);
        for (nth, offer) in OFFERS.iter().enumerate() {
            if nth % 3 == part {
                let mut window = start_with(&mut launcher, Target::New, true);
                assert!(window.chrome.briefing_open());
                settle(&mut window, 10);
                shot(&mut window, &format!("briefing-costs-{}", offer.map));
                assert!(window.host.chrome_state(true).costs, "{}", offer.map);
                assert_eq!(window.host.session().world().map_name, offer.map);
                briefing_fits(&mut window, offer.map);
                let state = window.host.chrome_state(true);
                let words = window.chrome.briefing_text(&state);
                let told = LOSSES.iter().filter(|(map, _)| *map == offer.map);
                for (map, loss) in told {
                    assert!(words.contains(loss), "{map}: {words}");
                }
                let line = start_of(&window, offer.map);
                starts.lock().expect("no other failed").insert(nth, line);
            }
            another(&mut launcher);
        }
    };
    std::thread::scope(|scope| {
        let check = &check;
        for part in 0..3 {
            scope.spawn(move || check(part));
        }
    });
    let starts: Vec<String> = starts
        .into_inner()
        .expect("none failed")
        .into_values()
        .collect();
    let head = "map\tcompared\tdate\tcash\tlevel\tto do\tmedals\tlost in";
    if let Some(file) = std::env::var_os("RT3_STARTS_TABLE") {
        let table = format!("{head}\n{}\n", starts.join("\n"));
        std::fs::write(file, table).expect("written");
    }
    let mut table = STARTS.lines();
    assert_eq!(table.next(), Some(head));
    assert_eq!(table.clone().count(), OFFERS.len());
    for (start, line) in starts.iter().zip(table) {
        assert_eq!(start, line);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_offered_scenario_starts_and_says_what_it_cannot_judge() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the offered scenarios");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3play-offers-{}", std::process::id()));
    let mut launcher = launcher(&dir, &home);
    for offer in OFFERS {
        let label = launcher.targets()[0].label.clone();
        assert_eq!(label, format!("Play {}", offer.map));
        let (_, mut window) = without_costs(&dir.join("one"), &home, offer.map);
        let session = window.host.session();
        assert_eq!(session.outcome(), Outcome::Pending, "{}", offer.map);
        if session.scenario_rules().is_some() {
            let cannot = [Medal::Gold, Medal::Silver, Medal::Bronze]
                .into_iter()
                .filter(|medal| {
                    let verdict = Verdict::Won(*medal);
                    let rules = &session.scenario_rules().expect("rules").rules;
                    rules.verdicts().contains(&verdict) && !session.can_judge(verdict)
                })
                .count();
            let said = match offer.in_a_sandbox {
                "" => 0,
                words if words.contains("Gold") => 1,
                words if words.contains("No medal") => 3,
                _ => 2,
            };
            assert_eq!(cannot, said, "{}", offer.map);
        }
        let goal = window.host.goal().expect("a goal");
        if offer.map == "Dutchlantis" {
            // Its two towns to join lie in countries that are closed.
            let rights = goal.rights.iter().map(|none| none.name.as_str());
            assert_eq!(rights.collect::<Vec<_>>(), ["Germania", "Britain"]);
        }
        // Lines to lay between two towns, or else goods, money or towns to
        // reach, some of them of a territory.
        let line = |words: &str| {
            let loads = words.starts_with(|first: char| first.is_ascii_digit());
            words.contains(" to ") && !loads && !words.contains(" joined to ")
        };
        let lines = goal.steps.iter().any(|(words, _)| line(words));
        println!("{}: {goal:?}, {}", offer.map, window.host.guide().next);
        let two = lines || session.scenario_rules().is_none();
        let pair = if two { 2 } else { 0 };
        assert_eq!(goal.pair.len(), pair, "{}: {goal:?}", offer.map);
        if pair == 0 {
            let order = goal.objective.split(' ').next().expect("a word");
            assert!(
                ["Haul", "Reach", "Join", "Lay", "Read", "Seed"].contains(&order),
                "{goal:?}"
            );
            assert!(!window.host.guide().next.is_empty(), "{}", offer.map);
        }
        let said = match offer.in_a_sandbox {
            "" => 3,
            words if words.contains("Gold") => 2,
            words if words.contains("No medal") => 0,
            _ => 1,
        };
        // One map has no silver, and one gives neither that nor bronze.
        let said = match offer.map {
            "Mexico" => 2,
            rt3play::launch::GOLD_OR_NOTHING => 1,
            _ => said,
        };
        assert_eq!(goal.medals.len(), said, "{}: {goal:?}", offer.map);
        let less = said < 3 && offer.map != "Mexico";
        assert_eq!(goal.unjudged.is_some(), less, "{}", offer.map);
        assert_eq!(window.host.objective_towns().len(), pair, "{}", offer.map);
        assert!(window.chrome.briefing_open());
        settle(&mut window, 10);
        shot(&mut window, &format!("briefing-{}", offer.map));
        briefing_fits(&mut window, offer.map);
        drop(window);
        another(&mut launcher);
    }
    assert!(
        launcher.targets()[0].label.ends_with("Go West!"),
        "round again"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// *Play sandbox* begins the original's on every map but *Go West!*: in 1930, at once, and with
/// nothing that is asked for. Every one is drawn.
#[test]
fn every_scenario_can_be_played_as_a_sandbox() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the sandboxes");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3play-sandboxes-{}", std::process::id()));
    let check = |part: usize| {
        let dir = dir.join(part.to_string());
        let mut launcher = launcher(&dir, &home);
        for (nth, offer) in OFFERS.iter().enumerate() {
            if nth % 3 == part {
                let mut window = start_with(&mut launcher, Target::Sandbox, true);
                let of_old = offer.map == rt3play::launch::SCENARIO;
                assert_eq!(window.chrome.briefing_open(), of_old, "{}", offer.map);
                settle(&mut window, 10);
                shot(&mut window, &format!("sandbox-{}", offer.map));
                let session = window.host.session();
                assert_eq!(session.sandbox().is_none(), of_old, "{}", offer.map);
                assert_eq!(window.host.goal().is_some(), of_old, "{}", offer.map);
                if !of_old {
                    let date = session.date().expect("a date").to_string();
                    assert_eq!(date, "January 1930", "{}", offer.map);
                    assert!(window.host.railway().founding.is_none());
                    assert!(!window.host.railway().may_found, "{}", offer.map);
                    let cut = window.chrome.skin().cut();
                    assert!(cut.is_empty(), "{}: {cut:?}", offer.map);
                    window.host.advance(40);
                    settle(&mut window, 1_000);
                    let outcome = window.host.session().outcome();
                    assert_eq!(outcome, Outcome::Pending, "{}", offer.map);
                    assert!(!window.chrome.result_open());
                }
            }
            another(&mut launcher);
        }
    };
    std::thread::scope(|scope| {
        let check = &check;
        for part in 0..3 {
            scope.spawn(move || check(part));
        }
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// The pixel nearest a town, in the view as it is, where a station would be
/// accepted.
fn site(window: &Window, near: [f64; 2]) -> (f32, f32) {
    use rt3play::Ground;
    let v = window.chrome.viewport();
    let ground = window.host.ground().expect("ground");
    (20..v.h - 80)
        .step_by(6)
        .flat_map(|y| (200..v.w - 200).step_by(6).map(move |x| (x, y)))
        .filter_map(|(x, y)| {
            let at = ground.world(x as f64, y as f64)?;
            let session = window.host.session();
            session.check_trackside_station(at, 0.0).ok()?;
            if !has_a_way_out(session, at) {
                return None;
            }
            let away = engine::track::distance(at, near);
            Some((away, ((x + v.x) as f32, (y + v.y) as f32)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("a site in view")
        .1
}

/// The conditions that hold.
fn done(window: &Window) -> usize {
    let steps = window.host.goal().expect("a goal").steps;
    steps.iter().filter(|(_, done)| *done).count()
}

/// Joins the two towns the window names next, with a station at each that has
/// none and the Route button: how many conditions hold then.
fn lay_next_line(window: &mut Window, click: &mut dyn FnMut(&mut Window, Control)) -> usize {
    let before = done(window);
    let pair = window.host.objective_towns();
    let guide = window.host.guide();
    assert!(!guide.joined, "the next two towns are not joined yet");
    for (index, town) in pair.iter().enumerate() {
        if guide.served[index] {
            continue;
        }
        click(window, Control::Tool(Tool::Station));
        assert!(
            window.host.guide().next.contains(&town.name),
            "{}",
            window.host.guide().next
        );
        click(window, Control::Focus(index));
        let at = site(window, town.at);
        window.click(at, 500_000 + before as u64 * 1_000 + index as u64 * 100);
        window.read_on(500_050 + before as u64 * 1_000 + index as u64 * 100);
        assert!(
            window.host.guide().served[index],
            "{}: {:?}",
            town.name,
            window.host.notice()
        );
    }
    click(window, Control::Tool(Tool::Track));
    assert!(window.host.guide().next.contains("Route"));
    click(window, Control::Route);
    let after = done(window);
    assert!(after > before, "{pair:?} {:?}", window.host.notice());
    after
}

#[test]
fn eastern_canada_is_won_with_the_mouse_by_what_the_window_says_next() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping Eastern Canada");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3play-canada-{}", std::process::id()));
    let (_, mut window) = without_costs(&dir, &home, "Eastern Canada");
    let goal = window.host.goal().expect("a goal");
    assert_eq!(
        goal.objective,
        "Connect Montreal to Ottawa, Detroit, Quebec, Boston and Toronto"
    );
    assert_eq!(goal.medals[0], "Gold by 1918");
    assert!(goal.medals[2].starts_with("Bronze in 1918: Montreal to "));
    assert_eq!(goal.steps.len(), 5);
    let mut t = 1_000;
    let mut click = |window: &mut Window, control: Control| {
        t += 1_000;
        window.click_control(control, t);
        window.read_on(t + 100);
    };
    click(&mut window, Control::Start);
    loop {
        let joined = lay_next_line(&mut window, &mut click);
        if joined == 2 {
            click(&mut window, Control::Tool(Tool::Select));
            shot(&mut window, "canada-two-lines");
        }
        if joined == 5 {
            break;
        }
    }
    // The last line can still be taken back: it counts as the clock runs (#576).
    assert_eq!(window.host.session().outcome(), Outcome::Pending);
    let next = window.host.guide().next;
    assert!(
        next.starts_with("Every line is there. Run the clock"),
        "{next}"
    );
    let run = Control::Clock { paused: false };
    window.click_control(run, 1_000_000);
    for beat in 1..100 {
        if window.host.session().outcome() != Outcome::Pending {
            break;
        }
        settle(&mut window, 1_000_000 + beat * 500);
    }
    assert!(window.host.session().tick() <= 2, "the first day it runs");
    assert!(window
        .host
        .session()
        .outcome()
        .describe()
        .starts_with("gold in January 1893"));
    assert!(window.chrome.result_open());
    shot(&mut window, "canada-gold");
    let digest = window.host.session().state_digest();
    window.host.save().expect("kept");
    drop(window);
    let mut launcher = Launcher::new(
        (WIDTH, HEIGHT),
        std::rc::Rc::new(rt3play::skin::Skin::plain()),
        Some(Shelf::new(dir.clone(), "the saves folder".to_string())),
        Ok(home),
    );
    let saved = launcher.chosen().expect("the saved game");
    assert!(saved.pair.name.starts_with("eastern-canada-"));
    assert!(saved
        .about
        .as_ref()
        .expect("read")
        .words()
        .contains("gold medal won"));
    let window = start(&mut launcher, Target::Continue);
    assert_eq!(window.host.session().state_digest(), digest);
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn italys_lines_are_laid_with_the_mouse_over_water() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping Italy");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3play-italy-{}", std::process::id()));
    let (_, mut window) = without_costs(&dir, &home, "Italy");
    let steps = window.host.goal().expect("a goal").steps;
    let lines: Vec<&str> = steps[..3].iter().map(|(words, _)| words.as_str()).collect();
    for town in ["Milan", "Venice", "Palermo"] {
        let line = format!("Rome to {town}");
        assert!(lines.contains(&line.as_str()), "{lines:?}");
    }
    assert!(steps[3].0.starts_with("Book value"), "{steps:?}");
    let mut t = 1_000;
    let mut click = |window: &mut Window, control: Control| {
        t += 1_000;
        window.click_control(control, t);
        window.read_on(t + 100);
    };
    click(&mut window, Control::Start);
    while done(&window) < 3 {
        let count = lay_next_line(&mut window, &mut click);
        shot(&mut window, &format!("italy-{count}"));
    }
    let steps = window.host.goal().expect("a goal").steps;
    assert!(steps[..3].iter().all(|(_, done)| *done), "{steps:?}");
    // The book value its gold asks for takes a game with costs.
    assert!(!steps[3].1);
    assert_eq!(window.host.session().outcome(), Outcome::Pending);
    let session = window.host.session();
    let world = session.track_world();
    let bridges: usize = session
        .network()
        .paths()
        .iter()
        .map(|path| engine::bridge::bridges(path, &world).len())
        .sum();
    assert!(bridges >= 2, "Venice and Palermo lie behind water");
    // The view over one of them, for a private picture.
    let bank = session
        .network()
        .paths()
        .iter()
        .flat_map(|path| engine::bridge::bridges(path, &world))
        .last()
        .expect("a bridge")
        .banks[0];
    window.host.look_at(bank);
    click(&mut window, Control::Tool(Tool::Select));
    shot(&mut window, "italy-bridge");
    let digest = window.host.session().state_digest();
    window.host.save().expect("kept");
    drop(window);
    let mut launcher = Launcher::new(
        (WIDTH, HEIGHT),
        std::rc::Rc::new(rt3play::skin::Skin::plain()),
        Some(Shelf::new(dir.clone(), "the saves folder".to_string())),
        Ok(home),
    );
    let window = start(&mut launcher, Target::Continue);
    assert_eq!(window.host.session().state_digest(), digest);
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}
