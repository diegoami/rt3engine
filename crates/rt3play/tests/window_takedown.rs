//! Taking down track and stations in the window (#425), by mouse at 800 × 600: the track
//! pane's bulldozer, what it says before anything goes, and what is left. Over an authored
//! map, and over *Poland* of the installation with its own art; that test skips itself
//! without `RT3_HOME`.

mod common;
use std::path::PathBuf;

use client_core::Tool;
use common::old_line::{game_over, said_at, Z};
use common::*;
use engine::prices::{LocomotivePrice, Prices};
use engine::session::{Session, SessionOrder, BUILT_STATION_BASE};
use rt3play::chrome::{Closed, Control, Only};
use rt3play::railway::TakeCard;

const WEST: usize = BUILT_STATION_BASE;

/// The game with costs: a hundred thousand dollars, and what the map's railway is worth is
/// nothing here.
fn costly() -> Session {
    let engine = LocomotivePrice {
        name: "Planet Loco".to_string(),
        price: 10_000.0,
        upkeep: 1_000.0,
    };
    let begun = session_with(100_000.0)
        .with_prices(Prices {
            station: 50_000.0,
            track_per_unit: 10.0,
            fare_per_car_unit: 20.0,
            upkeep_per_year: 0.05,
            locomotives: vec![engine],
        })
        .expect("before any order");
    game_over(begun)
}

/// The window with the bulldozer in hand, by three clicks.
fn at_work(session: Session) -> Window {
    let mut window = over(session);
    window.click_control(Control::Start, 50);
    window.read_on(60);
    window.click_control(Control::Tool(Tool::Track), 100);
    window.click_control(Control::TakeDown, 150);
    settle(&mut window, 200);
    window
}

fn card(window: &Window) -> TakeCard {
    window.host.railway().take.expect("it asks")
}

/// Presses at one place of the world and lets go at another.
fn drag(window: &mut Window, from: [f64; 2], to: [f64; 2], t_ms: u64) {
    window
        .host
        .look_at([0, 1].map(|axis| (from[axis] + to[axis]) / 2.0));
    let (from, to) = (pixel_in(window, from), pixel_in(window, to));
    window.poll(&pointer(Some(from), false, 0.0, t_ms));
    for (at, held) in [(from, true), (to, true), (to, true), (to, false)] {
        window.poll(&pointer(Some(at), held, 0.0, t_ms + 40));
    }
}

/// The question is whole: on the world, each button in it, and every line drawn.
fn whole(window: &Window) {
    let sheet = window.chrome.take_rect().expect("the question");
    let world = window.chrome.viewport();
    assert!(sheet.x >= world.x && sheet.right() <= world.right());
    assert!(sheet.y >= world.y && sheet.bottom() <= world.bottom());
    let mut last = sheet.x;
    let buttons = [Control::TakeNow, Control::TakeWhole, Control::LeaveTake];
    for button in buttons {
        let Some(rect) = window.chrome.rect_of(button) else {
            continue;
        };
        assert!(
            rect.x >= last && rect.right() <= sheet.right(),
            "{button:?}"
        );
        assert!(rect.bottom() <= sheet.bottom(), "{button:?}");
        last = rect.right();
    }
    assert!(window.chrome.take_spare() >= 0, "{:?}", card(window));
    let card = card(window);
    for words in card.lines.iter().chain([&card.title]) {
        for key in ["Esc", "Enter", "Space", "press", "key"] {
            assert!(!words.contains(key), "{key}: {words}");
        }
    }
}

#[test]
fn a_click_asks_about_a_piece_and_a_second_takes_it() {
    let mut window = at_work(costly());
    let said = window.host.tool_panel().lines.join(" ");
    assert!(said.contains("costs $500 to take down"), "{said}");
    let note = said_at(&mut window, [2_020.0, Z], 300);
    assert_eq!(note, ["1 piece of track"]);
    let spot = pixel(&mut window, [2_060.0, Z]);
    window.click(spot, 400);
    settle(&mut window, 500);
    let asked = card(&window);
    assert_eq!(asked.title, "Take down 1 piece of track?");
    assert!(asked.sure && asked.line);
    let words = asked.lines.join(" ");
    assert!(words.starts_with("It costs $500. You have $"), "{words}");
    assert!(words.contains("No undo brings it back"), "{words}");
    whole(&window);
    assert!(window.host.orders().is_empty(), "nothing is done yet");
    // Not now, and then it is.
    window.click_control(Control::LeaveTake, 600);
    settle(&mut window, 650);
    assert!(window.host.railway().take.is_none());
    let spot = pixel(&mut window, [2_060.0, Z]);
    window.click(spot, 700);
    settle(&mut window, 750);
    let cash = window.host.session().player().cash;
    window.click_control(Control::TakeNow, 800);
    assert_eq!(window.host.orders().len(), 1);
    assert_eq!(window.host.session().player().cash, cash - 500.0);
    assert_eq!(window.chrome.banner(), Some("It is taken down"));
    assert_eq!(window.host.session().network().paths().len(), 2);
    // The bulldozer stays in hand, and laying is a click away.
    settle(&mut window, 850);
    assert!(window.host.taking_down());
    window.click_control(Control::LayTrack, 900);
    settle(&mut window, 950);
    assert!(!window.host.taking_down());
    assert!(window
        .chrome
        .rect_of(Control::Only(Only::SingleTrack))
        .is_some());
}

#[test]
fn a_drag_chooses_a_stretch_and_says_what_follows() {
    let mut window = at_work(costly());
    // Over the tunnel, which goes as a whole, and on toward the eastern station: that the
    // tower holds a part of it keeps it there.
    drag(&mut window, [1_620.0, Z], [1_660.0, Z], 210);
    settle(&mut window, 250);
    assert_eq!(card(&window).title, "Middle Tower stands at that track.");
    window.click_control(Control::LeaveTake, 260);
    let spot = pixel(&mut window, [1_480.0, Z - 50.0]);
    window.click(spot, 270);
    settle(&mut window, 280);
    window.click_control(Control::TakeNow, 285);
    drag(&mut window, [1_620.0, Z], [1_740.0, Z], 300);
    settle(&mut window, 500);
    let asked = card(&window);
    assert_eq!(asked.title, "Take down 5 pieces of track, 2 miles?");
    let words = asked.lines.join(" ");
    for said in [
        "It costs $2,500.",
        "Train 1 loses its way and its cargo, and waits for new stops.",
        "Westville and Eastburg have no line to another town any more.",
    ] {
        assert!(words.contains(said), "{said}: {words}");
    }
    whole(&window);
    window.click_control(Control::TakeNow, 600);
    settle(&mut window, 700);
    let session = window.host.session();
    assert_eq!(session.standing_count(None).tunnel, 0);
    assert_eq!(session.cities_connected(), 0);
    let railway = window.host.railway();
    assert_eq!(railway.trains.len(), 2, "no train is lost");
    let state = &railway.trains.iter().find(|one| one.id == 1).unwrap().state;
    assert_eq!(state, "Has no stops yet");
    // Undo does not reach it, nor what stood before.
    window.click_control(Control::Undo, 800);
    assert_eq!(window.host.orders().len(), 2);
    let notice = window.host.notice().expect("it says so");
    assert!(notice.contains("nothing to undo"), "{notice}");
}

#[test]
fn a_drag_past_a_station_leaves_its_track_and_the_whole_line_ends_there() {
    let mut window = at_work(costly());
    drag(&mut window, [1_140.0, Z], [2_140.0, Z], 300);
    settle(&mut window, 500);
    // 1,120 to 2,160 are 26 pieces. The tower holds 1,360 to 1,600 and with it the whole of
    // the tunnel, to 1,680; the station holds 1,760 to 2,000.
    assert_eq!(
        card(&window).title,
        "Take down 12 pieces of track, 6 miles?"
    );
    window.click_control(Control::LeaveTake, 600);
    let spot = pixel(&mut window, [2_100.0, Z]);
    window.click(spot, 700);
    settle(&mut window, 750);
    window.click_control(Control::TakeWhole, 800);
    settle(&mut window, 850);
    // From the station's own pieces to the end of the line.
    let asked = card(&window);
    assert_eq!(asked.title, "Take down 5 pieces of track, 2 miles?");
    assert!(asked.sure && !asked.line, "there is no more of it");
    // The track at a station says what to do.
    window.click_control(Control::LeaveTake, 900);
    let note = said_at(&mut window, [1_020.0, Z], 950);
    assert_eq!(note[1], "It stays while Westville stands");
    let spot = pixel(&mut window, [1_020.0, Z]);
    window.click(spot, 1_000);
    settle(&mut window, 1_050);
    let asked = card(&window);
    assert_eq!(asked.title, "The station Westville stands at that track.");
    let shown = [Control::TakeNow, Control::TakeWhole].map(|it| window.chrome.rect_of(it));
    assert!(
        !asked.sure && shown == [None, None],
        "neither would do anything"
    );
    whole(&window);
    assert!(window.host.orders().is_empty());
}

#[test]
fn stations_and_towers_go_by_a_click_and_others_do_not() {
    let mut window = at_work(costly());
    let spot = pixel(&mut window, [1_480.0, Z - 50.0]);
    window.click(spot, 300);
    settle(&mut window, 350);
    assert_eq!(card(&window).title, "Take down Middle Tower?");
    window.click_control(Control::TakeNow, 400);
    settle(&mut window, 450);
    let spot = pixel(&mut window, [1_000.0, Z - 50.0]);
    window.click(spot, 500);
    settle(&mut window, 550);
    let asked = card(&window);
    assert_eq!(asked.title, "Take down the station Westville?");
    assert!(!asked.line, "it is no line");
    let words = asked.lines.join(" ");
    assert!(words.contains("It costs $5,000."), "{words}");
    assert!(words.contains("Train 1 loses its way"), "{words}");
    whole(&window);
    window.click_control(Control::TakeNow, 600);
    settle(&mut window, 650);
    let orders: Vec<&SessionOrder> = window.host.orders().iter().map(|o| &o.order).collect();
    let gone = [
        &SessionOrder::TakeDownService { building: 2 },
        &SessionOrder::TakeDownStation { station: WEST },
    ];
    assert_eq!(orders, gone);
    assert_eq!(window.host.railway().stations.len(), 1);
    // Another company's track is named, and a click on it asks nothing.
    let note = said_at(&mut window, [1_200.0, Z - 400.0], 700);
    let words = ["The track of Rival & Sons", "It is not yours to take down"];
    assert_eq!(note, words);
    let spot = pixel(&mut window, [1_200.0, Z - 400.0]);
    window.click(spot, 750);
    settle(&mut window, 800);
    assert!(window.host.railway().take.is_none());
    assert_eq!(window.host.orders().len(), 2);
}

#[test]
fn a_drag_on_free_ground_moves_the_map_and_lays_nothing() {
    let mut window = at_work(costly());
    let before = window.host.view().centre();
    drag(&mut window, [1_200.0, Z + 500.0], [1_000.0, Z + 700.0], 300);
    settle(&mut window, 500);
    assert_ne!(window.host.view().centre(), before);
    assert!(window.host.railway().take.is_none());
    assert!(window.host.core().track().draft().is_none());
    // The bulldozer is lit in the pane, and dark while track is laid.
    let bulldozer = rect_of(&window.chrome, Control::TakeDown);
    let lit = window.frame();
    window.click_control(Control::LayTrack, 600);
    settle(&mut window, 650);
    let inside = |(x, y): &(i64, i64)| bulldozer.contains(*x as f64, *y as f64);
    let change = changed(&lit, &window.frame());
    assert!(change.iter().any(inside));
    // The bridges of a railway begun before there were any are closed beside it.
    let wood = Control::Closed(Closed::WoodenBridge);
    assert!(window.chrome.rect_of(wood).is_some());
}

#[test]
fn a_train_close_by_is_waited_for() {
    let mut window = at_work(costly());
    let near = |window: &Window| {
        let trains = window.host.session().trains();
        trains[0].trip.map_or([0.0; 2], |trip| {
            let [x, z, _] = trip.movement.position().1;
            // Its middle, when that has left the station.
            [x - 20.0, z]
        })
    };
    // Until the train is well on its way.
    for _ in 0..4_000 {
        if (1_160.0..1_260.0).contains(&near(&window)[0]) {
            break;
        }
        window.host.advance(1);
    }
    let at = near(&window);
    assert!((1_160.0..1_260.0).contains(&at[0]), "{at:?}");
    let spot = pixel(&mut window, at);
    window.click(spot, 300);
    settle(&mut window, 350);
    let asked = card(&window);
    assert_eq!(asked.title, "Train 1 is on that track or close to it.");
    assert_eq!(asked.lines, ["Let the clock run until it has gone by."]);
    whole(&window);
    // It goes by, and the same question can be answered.
    for _ in 0..4_000 {
        if card(&window).sure {
            break;
        }
        window.host.advance(1);
    }
    assert!(card(&window).sure);
}

/// A directory of its own for a pair, gone with it.
struct Dir(PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A viewing aid when a directory is named; never committed.
fn dump(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_FRAME_DUMP") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("the dump directory");
        let png = raster2d::png(&window.frame());
        std::fs::write(dir.join(format!("{name}.png")), png).expect("png");
    }
}

/// *Poland*, whose railway costs more to keep than it brings: a line of it goes by mouse,
/// and the game is saved and opened again without it.
#[test]
fn a_line_of_poland_goes_by_mouse() {
    let name = format!("rt3play-takedown-{}", std::process::id());
    let dir = Dir(std::env::temp_dir().join(name));
    let _ = std::fs::remove_dir_all(&dir.0);
    std::fs::create_dir_all(&dir.0).expect("temp dir");
    let Some(mut window) = Installed::open_map(&dir.0, "Poland", (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping Poland");
        return;
    };
    window.click_control(Control::Start, 50);
    window.read_on(100);
    window.click_control(Control::Tool(Tool::Track), 200);
    settle(&mut window, 220);
    dump(&mut window, "1-laying");
    window.click_control(Control::TakeDown, 250);
    settle(&mut window, 300);
    dump(&mut window, "2-bulldozer");
    let upkeep = window.host.session().yearly_upkeep();
    let miles = window.host.session().track_pieces(None) / 2;
    // The longest line that no station holds, by a click on its middle and one more.
    let session = window.host.session();
    let pieces = session.pieces();
    let held = session.pieces_held(&pieces);
    let line = |piece: usize| pieces.line_through(piece, |at| held.contains_key(&at));
    let free = (0..pieces.count()).filter(|piece| !held.contains_key(piece));
    let longest = free.step_by(7).max_by_key(|piece| line(*piece).len());
    let whole_line = line(longest.expect("a line"));
    let all: Vec<usize> = whole_line.iter().copied().collect();
    let middle = |piece: usize| {
        let (path, piece) = pieces.place(piece);
        let one = engine::track::Stretch {
            path,
            from: piece,
            to: piece,
        };
        let line = pieces.line(one);
        [0, 1].map(|axis| (line[0][axis] + line[line.len() - 1][axis]) / 2.0)
    };
    // One that no hill hides from this side.
    let mut t_ms = 400;
    let mut said = Vec::new();
    let seen = all.iter().skip(all.len() / 3).step_by(3).find(|piece| {
        t_ms += 50;
        said = said_at(&mut window, middle(**piece), t_ms);
        said.first().is_some_and(|words| words.contains("of track"))
    });
    let at = middle(*seen.expect("one in sight"));
    dump(&mut window, "3-pointed-at");
    let spot = pixel(&mut window, at);
    window.click(spot, t_ms + 50);
    settle(&mut window, t_ms + 100);
    dump(&mut window, "4-asked-about-one");
    whole(&window);
    window.click_control(Control::TakeWhole, t_ms + 200);
    settle(&mut window, t_ms + 250);
    let asked = card(&window);
    dump(&mut window, "5-asked-about-the-line");
    whole(&window);
    assert!(asked.sure, "{asked:?}");
    window.click_control(Control::TakeNow, t_ms + 300);
    settle(&mut window, t_ms + 350);
    dump(&mut window, "6-gone");
    let session = window.host.session();
    assert!(session.yearly_upkeep() < upkeep - 10_000.0);
    assert!(session.track_pieces(None) / 2 < miles - 50);
    let count = window.host.orders().len();
    assert_eq!(count, 1);
    // A station by its building.
    let station = session.built_stations()[0].clone();
    let spot = pixel(&mut window, station.at);
    window.poll(&pointer(Some(spot), false, 0.0, t_ms + 380));
    dump(&mut window, "7-a-station-pointed-at");
    window.click(spot, t_ms + 400);
    settle(&mut window, t_ms + 450);
    let asked = card(&window);
    dump(&mut window, "8-asked-about-a-station");
    assert!(
        asked.title.starts_with("Take down the station"),
        "{asked:?}"
    );
    whole(&window);
    window.click_control(Control::TakeNow, t_ms + 500);
    settle(&mut window, t_ms + 550);
    dump(&mut window, "9-station-gone");
    window.click_control(Control::Save, t_ms + 600);
    let digest = window.host.session().state_digest();
    drop(window);
    let again = Installed::resume(&dir.0, WIDTH, HEIGHT).expect("it opens");
    assert_eq!(again.host.session().state_digest(), digest);
    assert!(again
        .host
        .session()
        .built_stations()
        .iter()
        .all(|one| one.id != station.id));
}

/// A house that a new game drew, taken down by mouse in the installed *Britain*: the pointer
/// names it and its price, the question says what is left and that nothing brings it back,
/// and then its ground is free.
#[test]
fn a_house_is_named_priced_and_taken_down() {
    let dir = std::env::temp_dir().join(format!("rt3play-house-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let size = (WIDTH, HEIGHT);
    let Some(mut window) = Installed::open_map(&dir, "Britain", size, true) else {
        eprintln!("RT3_HOME unset; skipping the house that is taken down");
        return;
    };
    window.click_control(Control::Start, 50);
    settle(&mut window, 52);
    window.read_on(54);
    let session = window.host.session();
    // The first house that costs what the original asked for one.
    let house = (0..2_000).find_map(|building| {
        let (kind, corners) = session.building_ground(building)?;
        let middle = [0, 1].map(|axis| corners.iter().map(|at| at[axis]).sum::<f64>() / 4.0);
        let there = session.building_at(middle)?;
        let fits = kind == "House" && there.building == building && there.cost == Some(20_000.0);
        fits.then_some(middle)
    });
    let house = house.expect("a house");
    window.click_control(Control::Tool(Tool::Track), 100);
    window.click_control(Control::TakeDown, 150);
    settle(&mut window, 200);
    let lines = window.host.tool_panel().lines.join(" ");
    assert!(lines.contains("Click track or a building"), "{lines}");
    assert_eq!(said_at(&mut window, house, 300), ["The House", "$20K"]);
    let spot = pixel(&mut window, house);
    window.click(spot, 400);
    settle(&mut window, 500);
    dump(&mut window, "take-house");
    let asked = card(&window);
    assert_eq!(asked.title, "Take down the House?");
    let words = asked.lines.join(" ");
    assert!(words.starts_with("It costs $20K. You have $"), "{words}");
    assert!(words.contains("No undo brings it back"), "{words}");
    whole(&window);
    assert!(window.host.session().building_at(house).is_some());
    let cash = window.host.session().player().cash;
    window.click_control(Control::TakeNow, 600);
    settle(&mut window, 700);
    assert_eq!(window.host.session().player().cash, cash - 20_000.0);
    assert_eq!(window.host.session().building_at(house), None);
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}
