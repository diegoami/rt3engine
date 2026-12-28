//! Several trains in the window (#383), by mouse at 800 × 600: the list, a
//! train's pane, another purchase, new stops and retiring one; and the trains
//! drawn between two ticks of the clock.

mod common;
use client_core::session_scene::drawn_trains;
use client_core::Tool;
use common::*;
use engine::carriage::Extras;
use engine::session::Session;
use rt3play::chrome::{Control, List};
use rt3play::clock::Speed;

fn game() -> Session {
    session()
        .with_freight(ore())
        .and_then(Session::with_trains)
        .expect("a game with several trains")
}

/// Buys a train and sends it to the stations given by their place in the list.
fn buy(window: &mut Window, stops: &[usize], t_ms: u64) {
    window.click_control(Control::Tool(Tool::Train), t_ms);
    window.click_control(Control::Buy, t_ms + 100);
    send(window, stops, t_ms + 200);
}

fn send(window: &mut Window, stops: &[usize], t_ms: u64) {
    let stations = window.host.railway().stations;
    for (index, stop) in stops.iter().enumerate() {
        let control = Control::AddStop(stations[*stop].id);
        window.click_control(control, t_ms + 100 * index as u64);
    }
    window.click_control(Control::Dispatch, t_ms + 500);
    settle(window, t_ms + 550);
    if window.chrome.result_open() {
        // The first line wins the shared scenario.
        window.click_control(Control::Continue, t_ms + 600);
    }
}

fn two_trains() -> Window {
    let mut window = over(game());
    two_stations_and_route(&mut window);
    buy(&mut window, &[0, 1], 1_000);
    buy(&mut window, &[1, 0], 2_000);
    window
}

fn ids(window: &Window) -> Vec<usize> {
    let trains = window.host.session().trains();
    trains.iter().map(|train| train.id).collect()
}

#[test]
fn the_train_hammer_buys_another_and_the_list_shows_every_train() {
    let mut window = two_trains();
    assert_eq!(ids(&window), [1, 2]);
    // The one just sent has the pane, and the list is a click away.
    assert_eq!(window.host.player_train(), Some(2));
    assert_eq!(window.chrome.tool(), Tool::Select);
    window.click_control(Control::AllTrains, 3_000);
    settle(&mut window, 3_050);
    let rows = window.host.railway().trains;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].state, "At Westville Station");
    assert_eq!(rows[1].state, "At Eastburg Station");
    assert!(rows[0].load.ends_with(" Ore"), "{:?}", rows[0]);
    assert_eq!(rows[1].load, "empty");
    assert_eq!(rows[0].earned, "no trip yet");
    let list = window.frame();

    // Until each has made its round.
    while window
        .host
        .session()
        .trains()
        .iter()
        .any(|t| t.last.is_none())
    {
        window.host.advance(1);
    }
    settle(&mut window, 3_100);
    let rows = window.host.railway().trains;
    assert!(rows[0].earned.starts_with("last trip $"), "{:?}", rows[0]);
    let row = rect_of(&window.chrome, Control::Train(1));
    assert!(!changed(&list, &window.frame()).is_empty());
    assert!(row.bottom() <= i64::from(HEIGHT));

    // A train of the list has its pane, and the view goes to it.
    window.host.look_at([300.0, 300.0]);
    window.click_control(Control::Train(1), 3_200);
    settle(&mut window, 3_250);
    assert_eq!(window.host.player_train(), Some(1));
    let status = window.host.railway().status.expect("a status");
    assert!(status.starts_with("Train 1: "), "{status}");
    let at = window.host.train_at().expect("it is drawn");
    assert!(from_middle(&window, at) < 3.0);
    for control in [Control::FocusTrain, Control::PickTrain, Control::Retire] {
        let rect = rect_of(&window.chrome, control);
        assert!(rect.right() <= i64::from(WIDTH) && rect.bottom() <= i64::from(HEIGHT));
    }
    window.click_control(Control::Follow, 3_300);
    assert!(window.host.following());

    // The strip's own button goes back to the whole list.
    window.click_control(Control::List(List::Trains), 3_400);
    settle(&mut window, 3_450);
    assert!(window.chrome.rect_of(Control::Train(2)).is_some());
}

#[test]
fn a_train_gets_new_stops_while_the_other_runs_on() {
    let mut window = two_trains();
    window.host.advance(12);
    let trip = |window: &Window, id| {
        let trains = window.host.session().trains();
        let train = trains.iter().find(|train| train.id == id).expect("a train");
        train.trip.cloned()
    };
    let (before, other) = (trip(&window, 1), trip(&window, 2));
    window.click_control(Control::AllTrains, 3_000);
    window.click_control(Control::Train(1), 3_100);
    window.click_control(Control::PickTrain, 3_200);
    settle(&mut window, 3_250);
    let railway = window.host.railway();
    assert!(railway.drafting && railway.owned == Some(1));
    send(&mut window, &[1, 0], 3_300);
    assert_eq!(ids(&window), [1, 2], "nothing is bought");
    assert_ne!(trip(&window, 1), before);
    assert_eq!(trip(&window, 2), other);
    assert_eq!(window.host.player_train(), Some(1));
}

#[test]
fn a_train_bought_and_not_sent_is_taken_up_again_and_the_guide_says_so() {
    let mut window = over(game());
    two_stations_and_route(&mut window);
    buy(&mut window, &[0, 1], 1_000);
    window.click_control(Control::Tool(Tool::Train), 2_000);
    settle(&mut window, 2_050);
    assert!(!window.host.railway().drafting, "it offers another");
    window.click_control(Control::Buy, 2_100);
    window.click_control(Control::LeaveTrain, 2_200);
    settle(&mut window, 2_250);
    assert_eq!(ids(&window), [1, 2]);
    let next = window.host.guide().next;
    assert_eq!(next, "Next: give train 2 its stops (the train hammer).");
    assert_eq!(window.host.railway().trains[1].state, "Has no stops yet");
    window.click_control(Control::Tool(Tool::Train), 2_300);
    settle(&mut window, 2_350);
    let railway = window.host.railway();
    assert!(railway.drafting && railway.owned == Some(2));
    assert!(window.chrome.rect_of(Control::Buy).is_none());
}

#[test]
fn retiring_a_train_is_asked_once_more_and_leaves_the_other() {
    let mut window = two_trains();
    window.click_control(Control::AllTrains, 3_000);
    window.click_control(Control::Train(1), 3_100);
    window.click_control(Control::Retire, 3_200);
    settle(&mut window, 3_250);
    let sheet = window.chrome.retire_rect().expect("the question");
    let v = window.chrome.viewport();
    assert!(sheet.x >= v.x && sheet.y >= v.y && sheet.right() <= v.right());
    // The world under the question takes no click, and No is no order.
    let orders = window.host.orders().len();
    window.click((sheet.x as f32 + 150.0, sheet.y as f32 + 60.0), 3_300);
    assert!(window.chrome.retire_rect().is_some());
    window.click_control(Control::KeepTrain, 3_400);
    settle(&mut window, 3_450);
    assert!(window.chrome.retire_rect().is_none());
    assert_eq!(
        (window.host.orders().len(), ids(&window)),
        (orders, vec![1, 2])
    );
    window.click_control(Control::Retire, 3_500);
    window.click_control(Control::RetireNow, 3_600);
    settle(&mut window, 3_650);
    assert_eq!(ids(&window), [2]);
    assert_eq!(window.chrome.banner(), Some("Train 1 is retired"));
    assert!(window.chrome.rect_of(Control::Train(2)).is_some());
    // The last one too, and then the list says how to begin.
    window.click_control(Control::Train(2), 3_700);
    window.click_control(Control::Retire, 3_800);
    window.click_control(Control::RetireNow, 3_900);
    settle(&mut window, 3_950);
    assert!(ids(&window).is_empty());
    let next = window.host.guide().next;
    assert!(next.contains("buy a train"), "{next}");
    let digest = window.host.session().state_digest();
    let again = Session::replay(game(), window.host.orders(), window.host.session().tick());
    assert_eq!(again.expect("replayed").state_digest(), digest);
}

/// Every train's id and where its head is drawn, in the world.
fn heads(window: &mut Window) -> Vec<(usize, [f64; 2])> {
    ids(window)
        .into_iter()
        .map(|id| {
            let drawn = drawn_trains(window.host.session(), window.host.between());
            let one = drawn.iter().find(|one| one.id == id).expect("drawn");
            let mut movement = one.train.movement.clone();
            movement.distance = one.distance;
            let (_, [x, z, _]) = movement.position();
            (id, [x, z])
        })
        .collect()
}

#[test]
fn trains_move_a_little_in_every_frame_at_every_speed_and_the_session_does_not_know() {
    for speed in [
        Speed::VerySlow,
        Speed::Slow,
        Speed::Normal,
        Speed::Fast,
        Speed::VeryFast,
    ] {
        let mut window = two_trains();
        let mut now = 3_000;
        let run = match speed {
            Speed::Normal => Control::Clock { paused: false },
            speed => Control::Speed(speed),
        };
        window.click_control(run, now);
        now += 40;
        let frame = match speed {
            Speed::VerySlow | Speed::Slow | Speed::Normal => 48,
            _ => 8,
        };
        let mut before = heads(&mut window);
        let mut moved = 0.0f64;
        let mut turned = false;
        let ticks = window.host.session().tick();
        while window.host.session().tick() < ticks + 260 {
            now += frame;
            window.poll(&pointer(None, false, 0.0, now));
            let after = heads(&mut window);
            for (from, to) in before.iter().zip(&after) {
                let far = (from.1[0] - to.1[0]).hypot(from.1[1] - to.1[1]);
                moved = moved.max(far);
                turned |= to.1[0] < from.1[0];
            }
            before = after;
        }
        // Never more than a tick's 12 units in the time a tick takes, at 30 ms
        // the shortest: no jump at a stop, a turn, or a new round.
        let tick = match speed {
            Speed::VerySlow => 2_000.0,
            Speed::Slow => 1_000.0,
            Speed::Normal => 500.0,
            Speed::Fast => 125.0,
            Speed::VeryFast => 31.0,
        };
        assert!(turned && moved > 0.0, "{speed:?}");
        assert!(
            moved <= 12.0 * frame as f64 / tick + 1e-6,
            "{speed:?}: {moved}"
        );
        let session = window.host.session();
        let again = Session::replay(game(), session.orders(), session.tick());
        assert_eq!(
            again.expect("replayed").state_digest(),
            session.state_digest(),
            "{speed:?}"
        );
    }
}

#[test]
fn a_paused_clock_leaves_every_train_where_it_is_and_running_goes_on_from_there() {
    let mut window = two_trains();
    window.click_control(Control::Clock { paused: false }, 3_000);
    // Well under way, and between two ticks.
    let mut now = 3_040;
    while window.host.session().tick() < 14 || window.host.between() < 0.4 {
        now += 16;
        window.poll(&pointer(None, false, 0.0, now));
    }
    window.click_control(Control::Clock { paused: true }, now);
    now += 40;
    settle(&mut window, now);
    let (still, motion) = (heads(&mut window), window.host.motion());
    let (between, digest) = (window.host.between(), window.host.session().state_digest());
    assert!(between > 0.3 && between < 1.0, "{between}");
    settle(&mut window, now + 2_000);
    let frame = window.frame();
    settle(&mut window, now + 60_000);
    assert_eq!(heads(&mut window), still);
    assert_eq!(window.host.motion(), motion, "no frame is drawn again");
    assert_eq!(window.frame().rgba, frame.rgba);
    assert_eq!(window.host.session().state_digest(), digest);
    // It goes on from there, not from the last tick.
    now += 61_000;
    window.click_control(Control::Clock { paused: false }, now);
    let on = heads(&mut window);
    for (from, to) in still.iter().zip(&on) {
        let far = (from.1[0] - to.1[0]).hypot(from.1[1] - to.1[1]);
        assert!(far < 1.5, "{far}");
    }
    settle(&mut window, now + 200);
    assert_ne!(window.host.motion(), motion);
}

#[test]
fn the_view_follows_a_train_between_the_ticks() {
    let mut window = two_trains();
    window.click_control(Control::Follow, 3_000);
    window.click_control(Control::Clock { paused: false }, 3_100);
    let mut now = 3_140;
    let mut centres = Vec::new();
    while window.host.session().tick() < 30 {
        now += 100;
        settle(&mut window, now);
        let at = window.host.train_at().expect("drawn");
        assert!(from_middle(&window, at) < 2.0, "it stays in the middle");
        centres.push(window.host.view().centre());
    }
    centres.dedup();
    let ticks = window.host.session().tick() as usize;
    assert!(centres.len() > 2 * ticks, "{} views", centres.len());
}

#[test]
fn a_game_with_one_train_moves_as_smoothly_and_keeps_its_pane() {
    let mut window = Window::opened();
    two_stations_and_route(&mut window);
    window.click_control(Control::Tool(Tool::Train), 1_000);
    window.click_control(Control::Buy, 1_100);
    send(&mut window, &[0, 1, 0], 1_200);
    assert_eq!(window.chrome.tool(), Tool::Train, "its pane stays");
    assert!(window.chrome.rect_of(Control::Retire).is_none());
    window.click_control(Control::List(List::Trains), 2_000);
    settle(&mut window, 2_050);
    assert!(window.chrome.rect_of(Control::FocusTrain).is_some());
    window.click_control(Control::Clock { paused: false }, 2_100);
    let mut now = 2_140;
    let mut before = heads(&mut window);
    while window.host.session().player().trips < 2 {
        now += 100;
        settle(&mut window, now);
        let after = heads(&mut window);
        let far = (before[0].1[0] - after[0].1[0]).hypot(before[0].1[1] - after[0].1[1]);
        assert!(far <= 12.0 / 5.0 + 1e-6, "{far}, and it is always drawn");
        before = after;
    }
}

/// A person who sends a new train to two stations and then thinks better of it, all by mouse:
/// it goes to the other one first, at its own speed (#634).
#[test]
fn a_new_train_whose_stops_are_changed_goes_at_its_own_speed() {
    let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the train whose stops are changed");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rt3play-changed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    use engine::session::SessionOrder;
    let files = ["session.json", "orders.jsonl"].map(|name| dir.join(name));
    let [checkpoint, log] = files.clone();
    let _ = rt3ctl::session_cmd::run(rt3ctl::session_cmd::SessionCommand {
        checkpoint,
        log,
        path: Some(home),
        json: false,
        action: rt3ctl::session_cmd::Action::InitMap {
            map: "Louisiana".to_string(),
            months: 600,
            // Here no house stands where its stations go.
            seed: 10,
            costs: true,
            computer_players: 0,
        },
    });
    {
        let [checkpoint, log] = files;
        let opened = rt3ctl::session_cmd::SessionStore::open(checkpoint, log, None);
        let mut opened = opened.map_err(|why| why.to_string()).expect("opens");
        let mut order = |session: &mut Session, order: SessionOrder| {
            session.apply(order.clone()).expect("applied");
            let kept = opened.store.commit(session, &order);
            kept.map_err(|why| why.to_string()).expect("kept");
        };
        // Beaumont and Houston.
        for at in [
            [19471.611328125, 4822.07958984375],
            [15149.087890625, 3328.453369140625],
        ] {
            let build = SessionOrder::BuildTracksideStation {
                at,
                heading: 0.0,
                size: Default::default(),
            };
            order(&mut opened.session, build);
        }
        let way = rt3ctl::session_cmd::route_order(&opened.session, 1, 2).expect("a way");
        order(&mut opened.session, way);
    }
    let mut window = Installed::resume(&dir, 800, 600).expect("the installation");
    buy(&mut window, &[0, 1], 1_000);
    let train = window.host.player_train().expect("a train");
    window.click_control(Control::AllTrains, 2_000);
    window.click_control(Control::Train(train), 2_100);
    window.click_control(Control::PickTrain, 2_200);
    settle(&mut window, 2_250);
    send(&mut window, &[1, 0], 2_300);
    assert_eq!(ids(&window), [train], "the same train");
    let mut fastest = 0.0_f64;
    for _ in 0..40 {
        window.host.advance(1);
        let pace = window.host.session().pace(train).expect("a train");
        fastest = fastest.max(pace.speed);
    }
    assert!(fastest > 20.0, "{fastest}");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A train like another goes by the same stops at the same price, once the player says so; and
/// a train gets another locomotive in the train window, and keeps its stops.
#[test]
fn a_train_is_copied_and_gets_another_locomotive() {
    let mut window = two_trains();
    window.click_control(Control::AllTrains, 3_000);
    window.click_control(Control::Train(1), 3_100);
    settle(&mut window, 3_150);
    let stops = |window: &Window, id: usize| {
        let stops = window.host.session().stops_of(id);
        stops.map(|(stops, dwell)| (stops.to_vec(), dwell))
    };
    let caboose = Extras {
        caboose: true,
        dining: false,
    };
    let both = Extras {
        dining: true,
        ..caboose
    };
    let first = stops(&window, 1).expect("stops").0[0];
    window.host.add_cars(1, None, caboose).expect("a caboose");
    window.host.add_cars(1, Some(first), both).expect("a diner");
    window.click_control(Control::Copy, 3_200);
    settle(&mut window, 3_250);
    let orders = window.host.orders().len();
    window.click_control(Control::KeepTrain, 3_300);
    settle(&mut window, 3_350);
    assert_eq!(window.host.orders().len(), orders, "Close is no order");
    window.click_control(Control::Copy, 3_400);
    settle(&mut window, 3_450);
    window.click_control(Control::CopyNow, 3_500);
    settle(&mut window, 3_550);
    assert_eq!(ids(&window), [1, 2, 3]);
    assert!(stops(&window, 1).is_some());
    assert_eq!(stops(&window, 3), stops(&window, 1));
    let trains = window.host.session().trains();
    let extra = |id| {
        let train = trains.iter().find(|train| train.id == id);
        train
            .and_then(|train| train.choices)
            .map(|told| &told.extra)
    };
    let told = extra(3).expect("it was told");
    assert_eq!((told.all, told.at(first)), (caboose, both));
    assert_eq!(extra(3), extra(1));
    assert_eq!(window.host.player_train(), Some(3));

    window.click_control(Control::Replace, 3_600);
    settle(&mut window, 3_650);
    let (words, refused) = window.host.railway().replacing.expect("it is told");
    assert!(
        words.starts_with("For Train 3. ") && refused.is_none(),
        "{words}"
    );
    for control in [Control::Buy, Control::AddNext, Control::Cars(1)] {
        assert_eq!(window.chrome.rect_of(control), None);
    }
    // Cancel goes back to the train.
    window.click_control(Control::LeaveTrain, 3_700);
    settle(&mut window, 3_750);
    assert!(window.host.railway().replacing.is_none());
    window.click_control(Control::Replace, 3_800);
    settle(&mut window, 3_850);
    window.click_control(Control::ReplaceNow, 3_900);
    settle(&mut window, 3_950);
    assert_eq!(ids(&window), [1, 2, 3]);
    assert_eq!(stops(&window, 3), stops(&window, 1));
    let log = window.host.log();
    let log = log.borrow();
    let last = &log.events().last().expect("an event").words;
    assert!(last.starts_with("Train 3 has a new locomotive: "), "{last}");
    drop(log);
    let digest = window.host.session().state_digest();
    let again = Session::replay(game(), window.host.orders(), window.host.session().tick());
    assert_eq!(again.expect("replayed").state_digest(), digest);
}
