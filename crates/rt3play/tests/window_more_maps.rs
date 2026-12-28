//! The maps that the start screen has offered last
//! (`docs/evidence/seven-maps-v1.md`): each is begun there with costs and played with the
//! mouse for some years. It skips itself without `RT3_HOME`.

mod common;
use client_core::Tool;
use common::*;
use engine::freight::CELL_UNITS;
use engine::money::Deal;
use engine::session::{Outcome, Session};
use engine::track::{distance, station_track};
use rt3play::chrome::{Camera, Control};
use rt3play::launch::{Launcher, Play, Shelf, Started, Target, OFFERS};
use rt3play::railway::BankPage;
use rt3play::{Ground, Projection};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::rc::Rc;

fn press(launcher: &mut Launcher, target: Target) {
    let (x, y) = launcher.rect_of(target).expect("a target").centre();
    for down in [false, true, false] {
        launcher.route(&pointer(Some((x as f32, y as f32)), down, 0.0, 0));
    }
}

fn open(launcher: &mut Launcher, target: Target) -> Window {
    press(launcher, target);
    launcher.draw();
    let play = Play {
        width: WIDTH,
        height: HEIGHT,
        projection: Projection::ThreeD,
        boxes: std::env::var_os("RT3_MORE_MAPS_SHOTS").is_none(),
        profile: Default::default(),
    };
    let Started { chrome, host, .. } = launcher
        .open(play)
        .unwrap_or_else(|| panic!("{:?}", launcher.words()));
    let clock = rt3play::clock::SessionClock::new(500, true);
    Window {
        chrome,
        host,
        clock,
    }
}

/// Writes a private picture when `RT3_MORE_MAPS_SHOTS` names a directory.
fn picture(frame: &raster2d::Frame, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_MORE_MAPS_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(frame)).expect("written");
    }
}

/// Pairs of open towns that a first line can be paid for between, those with the most
/// buildings first.
fn pairs(session: &Session) -> Vec<[[f64; 2]; 2]> {
    let freight = session.freight().expect("freight");
    let buildings: Vec<[f64; 2]> = freight.standing().map(|(_, one)| [one.x, one.z]).collect();
    let rights = session.rights();
    let open = |at: [f64; 2]| rights.is_none_or(|rights| rights.lacking(at).is_none());
    let towns = session.places().iter().filter(|one| open(one.at));
    let mut towns: Vec<(usize, [f64; 2])> = towns
        .map(|town| {
            let near = |one: &&[f64; 2]| distance(one.map(|at| at * CELL_UNITS), town.at) < 700.0;
            (buildings.iter().filter(near).count(), town.at)
        })
        .collect();
    towns.sort_by_key(|(many, _)| std::cmp::Reverse(*many));
    towns.dedup_by(|a, b| distance(a.1, b.1) < 1.0);
    if session.built_stations().is_empty() {
        towns.truncate(60);
    }
    let mut pairs = Vec::new();
    for (index, a) in towns.iter().enumerate() {
        for b in &towns[index + 1..] {
            if (16.0..80.0).contains(&(distance(a.1, b.1) / CELL_UNITS)) {
                pairs.push((a.0.min(b.0), [a.1, b.1]));
            }
        }
    }
    // Where a station stands already the line begins there.
    if let Some(one) = session.built_stations().first() {
        let from = one.at;
        let far = |town: &[f64; 2]| distance(*town, from) / CELL_UNITS;
        let others = towns
            .iter()
            .filter(|(_, town)| (16.0..80.0).contains(&far(town)));
        pairs = others.map(|(many, town)| (*many, [from, *town])).collect();
    }
    pairs.sort_by_key(|(many, _)| std::cmp::Reverse(*many));
    pairs.into_iter().map(|(_, pair)| pair).collect()
}

/// The pixel over a place, where the view as it is has it in the middle part.
fn seen(window: &Window, at: [f64; 2]) -> Option<(f32, f32)> {
    let terrain = window.host.terrain()?;
    let height = raster3d::ground_at(terrain, at[0], at[1])?;
    let [x, z] = client_core::scene::fixed_point(at);
    let height = (height * client_core::scene::HEIGHT_FIXED_PER_UNIT as f64).round() as i64;
    let (x, y) = window.host.camera().ok()?.pixel([x, height, z]);
    let v = window.chrome.viewport();
    let inside = (30.0..v.w as f64 - 30.0).contains(&x) && (30.0..v.h as f64 - 20.0).contains(&y);
    inside.then_some((x.round() as f32, (y + v.y as f64).round() as f32))
}

/// The pixel nearest a town where a station may stand, in the view as it is.
fn site(window: &Window, near: [f64; 2]) -> Option<(f32, f32)> {
    let v = window.chrome.viewport();
    let ground = window.host.ground().ok()?;
    let session = window.host.session();
    let spots = (20..v.h - 80).step_by(6);
    let spots = spots.flat_map(|y| (200..v.w - 200).step_by(6).map(move |x| (x, y)));
    let sites = spots.filter_map(|(x, y)| {
        let at = ground.world(x as f64, y as f64)?;
        session.check_trackside_station(at, 0.0).ok()?;
        let away = distance(at, near);
        (away < 600.0 && has_a_way_out(session, at))
            .then_some((away, ((x + v.x) as f32, (y + v.y) as f32)))
    });
    sites.min_by(|a, b| a.0.total_cmp(&b.0)).map(|one| one.1)
}

/// Has a place in the middle of the view, on high ground too.
fn look(window: &mut Window, at: [f64; 2]) {
    window.host.look_at(at);
    for _ in 0..4 {
        let v = window.chrome.viewport();
        let middle = (v.w as f64 / 2.0, v.h as f64 / 2.0);
        let ground = window.host.ground().ok();
        let Some(shown) = ground.and_then(|ground| ground.world(middle.0, middle.1)) else {
            return;
        };
        let centre = window.host.view().centre();
        let to = [0, 1].map(|axis| centre[axis] + at[axis] - shown[axis]);
        window.host.look_at(to);
    }
}

/// So many stations and lines there are.
fn laid(window: &Window) -> usize {
    let session = window.host.session();
    session.built_stations().len() + session.network().paths().len()
}

/// Takes back what was built since there were so many. Always `false`.
fn back(window: &mut Window, begun: usize) -> bool {
    window.click_control(Control::Tool(Tool::Track), 4_900);
    while laid(window) > begun && window.chrome.rect_of(Control::Undo).is_some() {
        window.click_control(Control::Undo, 5_000);
    }
    false
}

fn joined(window: &Window) -> usize {
    let stations = window.host.railway().stations;
    stations.iter().filter(|one| one.joined).count()
}

/// Clicks the buttons of the zoom until a cell has so many pixels.
fn zoom(window: &mut Window, pixels: u32) {
    for _ in 0..12 {
        let by = match window.host.view().px_per_cell().cmp(&pixels) {
            Ordering::Less => Camera::ZoomIn,
            Ordering::Equal => break,
            Ordering::Greater => Camera::ZoomOut,
        };
        window.click_control(Control::Camera(by), 0);
    }
}

/// A click by a town with the Station tool. `false` where none may stand.
fn station(window: &mut Window, town: [f64; 2]) -> bool {
    zoom(window, 32);
    window.click_control(Control::Tool(Tool::Station), 0);
    look(window, town);
    let before = window.host.session().built_stations().len();
    if let Some(site) = site(window, town) {
        window.click(site, 100);
    }
    window.host.session().built_stations().len() > before
}

/// A station at each of two towns and the Route button.
fn route(window: &mut Window, towns: [[f64; 2]; 2]) -> bool {
    let begun = laid(window);
    if !towns.into_iter().all(|town| station(window, town)) {
        return back(window, begun);
    }
    window.click_control(Control::Tool(Tool::Track), 200);
    window.click_control(Control::Route, 300);
    settle(window, 400);
    joined(window) >= 2 || back(window, begun)
}

/// Where all track has to join what there is: a station at the first town, where the company
/// has none yet, a line dragged out of it to the second in stretches, each led round what is
/// in the way, and a station put on its end.
fn line(window: &mut Window, [from, to]: [[f64; 2]; 2]) -> bool {
    let begun = laid(window);
    if window.host.session().built_stations().is_empty() && !station(window, from) {
        return back(window, begun);
    }
    let first = window.host.session().built_stations()[0].clone();
    let [west, _, east] = station_track(first.at, first.heading);
    let near = |a: &[f64; 2], b: &[f64; 2]| distance(*a, to).total_cmp(&distance(*b, to));
    let mut end = [west, east].into_iter().min_by(near).expect("two ends");
    window.click_control(Control::Tool(Tool::Track), 200);
    zoom(window, 8);
    let mut t = 1_000;
    // The last stretch ends short of the houses.
    while distance(end, to) > 700.0 {
        let left = distance(end, to) - 500.0;
        let straight = (to[1] - end[1]).atan2(to[0] - end[0]);
        let mut ways = [left.min(1_800.0), left.min(900.0)]
            .into_iter()
            .flat_map(|long| {
                let turns = [0.0, 20.0, -20.0, 40.0, -40.0, 60.0, -60.0f64];
                turns.map(|turn| {
                    let way = straight + turn.to_radians();
                    [end[0] + way.cos() * long, end[1] + way.sin() * long]
                })
            });
        let dragged = ways.find(|goal| {
            look(window, [0, 1].map(|axis| (end[axis] + goal[axis]) / 2.0));
            let Some((a, b)) = seen(window, end).zip(seen(window, *goal)) else {
                return false;
            };
            let paths = window.host.session().network().paths().len();
            t += 1_000;
            window.poll(&pointer(Some(a), true, 0.0, t));
            let half = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            window.poll(&pointer(Some(half), true, 0.0, t + 100));
            window.poll(&pointer(Some(b), true, 0.0, t + 200));
            window.poll(&pointer(Some(b), false, 0.0, t + 300));
            settle(window, t + 400);
            window.host.session().network().paths().len() > paths
        });
        if dragged.is_none() {
            return back(window, begun);
        }
        let paths = window.host.session().network().paths();
        let last = paths.last().expect("a line").as_slice();
        end = *last.last().expect("its end");
    }
    let paths = window.host.session().network().paths();
    let (path, last) = (paths.len() - 1, paths[paths.len() - 1].to_vec());
    zoom(window, 32);
    window.click_control(Control::Tool(Tool::Station), t + 1_100);
    let built = window.host.session().built_stations().len();
    // Half a cell apart, from its end back.
    let spots = last.windows(2).rev().flat_map(|pair| {
        let steps = (distance(pair[0], pair[1]) / 46.0).ceil().max(1.0);
        (0..steps as usize).map(move |step| {
            let part = 1.0 - (step as f64 + 0.5) / steps;
            let at = [0, 1].map(|axis| pair[0][axis] + (pair[1][axis] - pair[0][axis]) * part);
            (pair, at)
        })
    });
    for (pair, at) in spots {
        let long = distance(pair[0], pair[1]).max(1.0);
        let along = [0, 1].map(|axis| (pair[1][axis] - pair[0][axis]) / long);
        for side in [45.0, -45.0] {
            let session = window.host.session();
            let stands = |flipped| session.check_station_on_track(path, at, flipped).is_ok();
            if !stands(true) && !stands(false) {
                continue;
            }
            let beside = [at[0] - along[1] * side, at[1] + along[0] * side];
            look(window, beside);
            let Some(pixel) = seen(window, beside) else {
                continue;
            };
            window.poll(&pointer(Some(pixel), false, 0.0, t + 1_900));
            let shown = window.host.station_preview();
            if !shown.is_some_and(|one| one.stands_at.is_some() && one.refusal.is_none()) {
                continue;
            }
            window.click(pixel, t + 2_000);
            settle(window, t + 2_100);
            if window.host.session().built_stations().len() > built {
                return joined(window) >= 2 || back(window, begun);
            }
        }
    }
    back(window, begun)
}

/// *Greenland Growing* from the start screen to bronze with the mouse. A railway of two parts
/// stands there with one train, and no other can be bought: a drag joins the parts, the train is
/// sent round to all the stations but one, and it sows the land it passes.
#[test]
fn greenland_growing_is_won_with_the_mouse() {
    let Some(home) = home() else { return };
    let map = "Greenland Growing";
    let dir = std::env::temp_dir().join(format!("rt3play-more-{}-{map}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let shelf = || Some(Shelf::new(dir.clone(), "the saves folder".to_string()));
    let skin = Rc::new(rt3play::skin::Skin::load(&home).expect("the art"));
    let size = (WIDTH, HEIGHT);
    let mut launcher = Launcher::new(size, skin, shelf(), Ok(home.clone()));
    let nth = OFFERS.iter().position(|offer| offer.map == map);
    press(&mut launcher, Target::Another);
    press(&mut launcher, Target::Offer(nth.expect("it is offered")));
    let mut window = open(&mut launcher, Target::New);
    settle(&mut window, 10);
    picture(&window.frame(), &format!("{map}-1-briefing"));
    let state = window.host.chrome_state(true);
    let words = window.chrome.briefing_text(&state);
    for said in [
        "Seed 23,000 square miles",
        "nobody can build stations, buy trains",
        "Nothing is hauled or paid for here.",
    ] {
        assert!(words.contains(said), "{words}");
    }
    window.click_control(Control::Start, 50);
    window.read_on(100);
    let [a, b] = [2, 1].map(|path| {
        let paths = window.host.session().network().paths();
        paths[path].as_slice()[0]
    });
    window.click_control(Control::Tool(Tool::Track), 200);
    zoom(&mut window, 32);
    look(&mut window, [0, 1].map(|axis| (a[axis] + b[axis]) / 2.0));
    settle(&mut window, 300);
    let [from, to] = [a, b].map(|end| seen(&window, end).expect("in the view"));
    let half = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    let left = window.host.session().track_left().expect("a limit");
    let drag = [(from, false), (from, true), (half, true), (to, true)];
    for (nth, (at, down)) in drag.into_iter().enumerate() {
        window.poll(&pointer(Some(at), down, 0.0, 1_000 + 100 * nth as u64));
    }
    picture(&window.frame(), &format!("{map}-2-drag"));
    window.poll(&pointer(Some(to), false, 0.0, 1_400));
    settle(&mut window, 1_500);
    let joins = window.host.session().network().joins().last().copied();
    assert!(joins.expect("laid").iter().all(Option::is_some));
    assert!(window.host.session().track_left().expect("a limit") < left);
    let tour = [
        "Fiskenaesset",
        "Avigaat",
        "Neria",
        "Ivittuut Junction",
        "Qassimiut",
        "Narsaq",
        "Tuapaat",
        "Nanortalik",
        "Nuuk",
        "Ninnak Observatory",
        "Glydenlove Labs",
        "Research Station - Charlie",
        "Research Station - Alpha",
        "Research Station -  Bravo",
    ];
    // The train there is, not another.
    window.click_control(Control::Tool(Tool::Train), 2_000);
    settle(&mut window, 2_100);
    for name in tour {
        let session = window.host.session();
        let mut stations = session.built_stations().iter();
        let id = stations.find(|one| one.label == name).expect(name).id;
        window.click_control(Control::AddStop(id), 2_200);
        settle(&mut window, 2_300);
    }
    picture(&window.frame(), &format!("{map}-3-stops"));
    window.click_control(Control::Dispatch, 2_400);
    settle(&mut window, 2_500);
    let advance = |window: &mut Window, ticks| {
        window.host.advance(ticks);
        settle(window, 20_000);
        window.read_on(20_200);
    };
    advance(&mut window, 45);
    let place = {
        let trains = window.host.session().trains();
        let trip = trains[0].trip.expect("it runs");
        let pose = trip.movement.path.pose_at(trip.movement.distance - 200.0);
        let [x, z, _] = trip.movement.path.points[pose.segment];
        [x, z]
    };
    look(&mut window, place);
    picture(&window.frame(), &format!("{map}-4-under-way"));
    let next = window.host.guide().next;
    assert!(next.contains("where it has not been yet"), "{next}");
    // Closed and gone on with, it is the same.
    let digest = window.host.session().state_digest();
    window.host.save().expect("kept");
    drop(window);
    let skin = Rc::new(rt3play::skin::Skin::load(&home).expect("the art"));
    let mut launcher = Launcher::new(size, skin, shelf(), Ok(home.clone()));
    let mut window = open(&mut launcher, Target::Continue);
    assert_eq!(window.host.session().state_digest(), digest);
    let mut before = 0;
    while window.host.session().outcome() == Outcome::Pending {
        advance(&mut window, 30);
        let seeded = window.host.session().seeded().expect("land to sow");
        assert!(seeded >= before);
        before = seeded;
    }
    picture(&window.frame(), &format!("{map}-5-won"));
    println!("{map}: {before} square miles");
    let outcome = window.host.session().outcome().describe();
    assert_eq!(outcome, "bronze in June 2053");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the train sows on the way that the map gives it: the original's own game has 1,100
/// square miles on its status page, and the same 550 cells in its save.
#[test]
fn the_first_way_of_the_train_in_greenland_sows_what_it_does_in_the_original() {
    let Some(home) = home() else { return };
    let map = "Greenland Growing";
    let mut session =
        rt3ctl::session_cmd::new_map_session(&home, map, 1_200, 7, true).expect("a game");
    assert_eq!(
        (session.seeded(), session.track_left()),
        (Some(0), Some(250))
    );
    session.step_ticks(150);
    assert_eq!(session.seeded(), Some(1_100));
    let other = rt3ctl::session_cmd::new_map_session(&home, "France", 1_200, 7, true);
    assert_eq!(other.expect("a game").seeded(), None);
}

/// Begins a map from the start screen, gives it a line and a train with the mouse and lets
/// it run for so many years; then it is closed and goes on where it was.
fn played(home: &Path, map: &str, years: u32) {
    let dir = std::env::temp_dir().join(format!("rt3play-more-{}-{map}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let shelf = || Some(Shelf::new(dir.clone(), "the saves folder".to_string()));
    let skin = Rc::new(rt3play::skin::Skin::load(home).expect("the art"));
    let size = (WIDTH, HEIGHT);
    let mut launcher = Launcher::new(size, skin, shelf(), Ok(home.to_path_buf()));
    let nth = OFFERS.iter().position(|offer| offer.map == map);
    press(&mut launcher, Target::Another);
    press(&mut launcher, Target::Offer(nth.expect("it is offered")));
    picture(&launcher.draw(), &format!("{map}-0-start-screen"));
    let mut window = open(&mut launcher, Target::New);
    let name = window.host.session().world().map_name.clone();
    assert_eq!(name.trim_end_matches(".gmp"), map);
    settle(&mut window, 10);
    picture(&window.frame(), &format!("{map}-1-briefing"));
    window.click_control(Control::Start, 50);
    if map == "State of Germany" {
        settle(&mut window, 60);
        picture(&window.frame(), &format!("{map}-1-question"));
        // The second country.
        window.click_control(Control::Answer(1), 80);
    }
    window.read_on(100);
    // A question of the map's is answered with the first answer.
    while window.host.session().asked().is_some() {
        window.click_control(Control::Answer(1), 200);
        window.read_on(300);
    }
    let seat = window.host.session().seat().map(|seat| seat.name.clone());
    let hannover = Some("Hannover National Railway");
    assert_eq!(seat.as_deref().or(hannover), hannover, "the second answer");
    assert_eq!(seat.is_some(), map == "State of Germany");
    // One that begins with less than a line costs borrows the rest.
    if window.host.session().player().cash < 500_000.0 {
        window.click_control(Control::Bank(BankPage::Company), 400);
        window.click_control(Control::TurnTo(BankPage::Bonds), 410);
        while window.host.session().player().cash < 1_000_000.0 {
            window.click_control(Control::AskDeal(Deal::IssueBond), 420);
            if window.chrome.rect_of(Control::MakeDeal).is_none() {
                break;
            }
            window.click_control(Control::MakeDeal, 430);
        }
        window.click_control(Control::CloseBank, 440);
    }
    let pairs = pairs(window.host.session());
    assert!(!pairs.is_empty(), "{map}: no towns to join");
    let mut tried = pairs.into_iter().take(40);
    let apart = window.host.session().build_bars().apart;
    let there = tried.any(|pair| match apart {
        true => line(&mut window, pair),
        false => route(&mut window, pair),
    });
    assert!(there, "{map}: {:?}", window.host.notice());
    picture(&window.frame(), &format!("{map}-2-line"));
    window.click_control(Control::Tool(Tool::Train), 10_000);
    window.click_control(Control::Buy, 10_100);
    let stations = window.host.railway().stations;
    for one in stations.iter().filter(|one| one.joined) {
        window.click_control(Control::AddStop(one.id), 10_200);
    }
    window.click_control(Control::Dispatch, 10_300);
    window.read_on(10_400);
    settle(&mut window, 10_500);
    let start = window.host.session().date().expect("a date").year;
    let (mut served, mut revenue) = (0, 0.0_f64);
    while window.host.session().date().expect("a date").year < start + years {
        assert_eq!(window.host.session().outcome(), Outcome::Pending, "{map}");
        window.host.advance(30);
        // Of the year.
        revenue = revenue.max(window.host.session().player().revenue);
        settle(&mut window, 20_000);
        while window.host.session().asked().is_some() {
            window.click_control(Control::Answer(1), 20_100);
        }
        window.read_on(20_200);
        if served == 0 {
            served = serve_the_trains(&mut window, 30_000);
        }
    }
    picture(&window.frame(), &format!("{map}-3-later"));
    let session = window.host.session();
    let trips = session.player().trips;
    println!("{map}: {trips} trips, ${revenue:.0}, {served} towers and sheds");
    assert!(
        trips > 4 && revenue > 0.0,
        "{map}: {trips} trips, {revenue}"
    );
    let digest = session.state_digest();
    window.host.save().expect("kept");
    drop(window);
    let plain = Rc::new(rt3play::skin::Skin::plain());
    let mut launcher = Launcher::new(size, plain, shelf(), Ok(home.to_path_buf()));
    let window = open(&mut launcher, Target::Continue);
    assert_eq!(window.host.session().state_digest(), digest, "{map}");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the maps offered last");
    }
    home
}

#[test]
fn mexico_is_played_with_the_mouse() {
    home().inspect(|home| played(home, "Mexico", 4));
}

#[test]
fn southern_pacific_is_played_with_the_mouse() {
    home().inspect(|home| played(home, "Southern Pacific", 4));
}

#[test]
fn alternate_usa_is_played_with_the_mouse() {
    home().inspect(|home| played(home, "Alternate USA", 4));
}

/// Each answer of *State of Germany* gives the player the company of that country, which may
/// build there and nowhere else, as in the original. A replay of the orders comes to the same.
#[test]
fn a_country_is_chosen_with_the_company_that_stands_there() {
    let Some(home) = home() else { return };
    let begin = || {
        let map = "State of Germany";
        rt3ctl::session_cmd::new_map_session(&home, map, 1_200, 7, true).expect("a game")
    };
    for (answer, name, territory) in [
        (1, "Prussian National Railway", 1),
        (2, "Hannover National Railway", 3),
        (3, "Bavarian National Railway", 2),
    ] {
        let mut session = begin();
        assert!(session.seat().is_none());
        assert_eq!(session.rivals().len(), 2);
        let event = session.asked().expect("the question").event.id;
        let order = engine::session::SessionOrder::AnswerChoice { event, answer };
        session.apply(order).expect("an answer");
        let seat = session.seat().expect("a company");
        assert_eq!((seat.name.as_str(), seat.company), (name, answer as u32));
        let rights = session.rights().expect("rights");
        let open: Vec<i32> = (1..=23)
            .filter(|id| rights.lacking_in(*id).is_none())
            .collect();
        assert_eq!(open, [territory]);
        assert!(session.left_out().is_some_and(|left| left.is_empty()));
        // Nobody else runs a company or has shares of one: the two others ended.
        let standings = session.personal_standings();
        assert_eq!(standings.len(), 1, "{standings:?}");
        assert!(session.rivals().is_empty());
        session.step_ticks(40);
        let again = Session::replay(begin(), session.orders(), 40).expect("a replay");
        assert_eq!(again.state_digest(), session.state_digest());
        assert_eq!(again.rivals().len(), 0);
    }
}

/// The question of a country is answered with *Hannover*, and the first line is laid there.
#[test]
fn state_of_germany_is_played_with_the_mouse() {
    home().inspect(|home| played(home, "State of Germany", 4));
}

#[test]
fn pacific_coastal_is_played_with_the_mouse() {
    home().inspect(|home| played(home, "Pacific Coastal", 4));
}

#[test]
fn france_is_played_with_the_mouse() {
    home().inspect(|home| played(home, "France", 4));
}
