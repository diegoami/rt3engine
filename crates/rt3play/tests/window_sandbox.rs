//! The start of a game as the player likes it (#764): the year of a scenario whose map leaves
//! a choice, and a sandbox with its year and its rules, on the start screen and in the running
//! game. By the mouse, over the installation. With `RT3_SANDBOX_SHOTS` its pictures are kept
//! there; they stay private.

mod common;

use common::*;
use engine::session::{Sandbox, SessionOrder};
use rt3play::chrome::{Control, MenuDo, MenuPage};
use rt3play::launch::{Launcher, Play, Shelf, Started, Target, OFFERS};
use rt3play::Projection;
use std::path::{Path, PathBuf};

fn keep(name: &str, frame: &raster2d::Frame) {
    if let Some(dir) = std::env::var_os("RT3_SANDBOX_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(frame)).expect("written");
    }
}

fn launcher(dir: &Path, home: &Path, size: (u32, u32)) -> Launcher {
    let shelf = Shelf::new(dir.to_path_buf(), "the saves folder".to_string());
    let skin = std::rc::Rc::new(rt3play::skin::Skin::load(home).expect("the art"));
    Launcher::new(size, skin, Some(shelf), Ok(home.to_path_buf()))
}

fn press(screen: &mut Launcher, target: Target) {
    let at = screen.rect_of(target);
    let (x, y) = at.unwrap_or_else(|| panic!("{target:?}")).centre();
    for down in [false, true, false] {
        screen.route(&pointer(Some((x as f32, y as f32)), down, 0.0, 0));
    }
}

fn choose(screen: &mut Launcher, map: &str) {
    let at = OFFERS.iter().position(|offer| offer.map == map);
    press(screen, Target::Another);
    press(screen, Target::Offer(at.expect("offered")));
}

fn enabled(screen: &Launcher, target: Target) -> bool {
    let targets = screen.targets();
    let one = targets.iter().find(|placed| placed.target == target);
    one.expect("shown").enabled
}

fn open(screen: &mut Launcher) -> Window {
    let play = Play {
        width: WIDTH,
        height: HEIGHT,
        projection: Projection::ThreeD,
        boxes: false,
        profile: Default::default(),
    };
    let started = screen.open(play);
    let Started { chrome, host, .. } = started.unwrap_or_else(|| panic!("{:?}", screen.words()));
    let clock = rt3play::clock::SessionClock::new(500, true);
    Window {
        chrome,
        host,
        clock,
    }
}

fn setting(tag: &str) -> Option<(PathBuf, PathBuf)> {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the start of a game");
        return None;
    };
    let name = format!("rt3play-start-{tag}-{}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    Some((dir, home))
}

fn year(window: &Window) -> u32 {
    let start = window.host.session().scenario_start();
    start.expect("a start").year
}

/// Thirteen maps leave a choice, and there alone a row stands for it: what lies on the others
/// stays where it was.
#[test]
fn a_scenario_begins_in_the_year_that_is_chosen() {
    let Some((dir, home)) = setting("year") else {
        return;
    };
    let mut screen = launcher(&dir, &home, (WIDTH, HEIGHT));
    let (mut open_maps, mut lower_maps) = (0, 0);
    let mut usual = None;
    for offer in OFFERS.iter().skip(1) {
        choose(&mut screen, offer.map);
        let new = screen.rect_of(Target::New).expect("New");
        match screen.rect_of(Target::Earlier) {
            Some(_) => open_maps += 1,
            None => {
                // Beside computer players there is no room for who plays, which has a row of its
                // own then: New stands one row lower, and nowhere else.
                let who = screen.rect_of(Target::WithTheBot).expect("who plays");
                let own = screen.rect_of(Target::MoreComputerPlayers).is_some();
                let lower = if own { who.h + 3 } else { 0 };
                let level = screen.rect_of(Target::Level).expect("a level");
                assert_eq!(who.y - level.y, lower, "{}", offer.map);
                let new = new.y - lower;
                assert_eq!(*usual.get_or_insert(new), new, "{}", offer.map);
                lower_maps += usize::from(own);
            }
        }
    }
    assert_eq!(open_maps, 13);
    assert!(lower_maps > 0);
    choose(&mut screen, "Germany");
    keep("germany", &screen.draw());
    let years = rt3ctl::session_cmd::map_start_years(&home, "Germany").expect("its years");
    assert_eq!([years.least, years.most], [1872, 1882]);
    while enabled(&screen, Target::Earlier) {
        press(&mut screen, Target::Earlier);
    }
    press(&mut screen, Target::Later);
    press(&mut screen, Target::Later);
    assert!(!enabled(&screen, Target::Later));
    keep("germany-later", &screen.draw());
    press(&mut screen, Target::New);
    let window = open(&mut screen);
    assert_eq!(year(&window), 1882);
    assert!(window.host.goal().is_some() && window.chrome.briefing_open());
    drop(window);
    // Another map has its own year again.
    let mut screen = launcher(&dir, &home, (WIDTH, HEIGHT));
    choose(&mut screen, "Germany");
    press(&mut screen, Target::New);
    assert_eq!(year(&open(&mut screen)), years.proposed);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_sandbox_begins_as_the_player_likes_and_its_rules_can_be_changed() {
    let Some((dir, home)) = setting("sandbox") else {
        return;
    };
    for size in [(640, 480), (1024, 768), (2560, 1440)] {
        let mut screen = launcher(&dir, &home, size);
        choose(&mut screen, "Germany");
        keep(&format!("start-{}", size.0), &screen.draw());
        press(&mut screen, Target::SandboxRules);
        press(&mut screen, Target::Breakdowns);
        keep(&format!("rules-{}", size.0), &screen.draw());
    }
    let mut screen = launcher(&dir, &home, (WIDTH, HEIGHT));
    assert!(screen.rect_of(Target::SandboxRules).is_none(), "Go West!");
    choose(&mut screen, "Germany");
    press(&mut screen, Target::SandboxRules);
    assert_eq!(screen.sandbox(), Some((1930, Sandbox::default())));
    press(&mut screen, Target::Later);
    press(&mut screen, Target::AnyLocomotive);
    press(&mut screen, Target::Back);
    assert_eq!(screen.sandbox(), None);
    // It opens as it is proposed, each time.
    press(&mut screen, Target::SandboxRules);
    assert_eq!(screen.sandbox(), Some((1930, Sandbox::default())));
    let years = rt3ctl::session_cmd::map_start_years(&home, "Germany").expect("its years");
    press(&mut screen, Target::Year(years.proposed));
    press(&mut screen, Target::Earlier);
    press(&mut screen, Target::NoGrowth);
    press(&mut screen, Target::BeginSandbox);
    let mut window = open(&mut screen);
    settle(&mut window, 10);
    assert_eq!(year(&window), years.proposed - 5);
    let still = Sandbox {
        no_growth: true,
        ..Sandbox::default()
    };
    assert_eq!(window.host.session().sandbox(), Some(still));
    assert!(!window.chrome.briefing_open() && window.chrome.open().is_empty());
    let state = window.host.chrome_state(true);
    assert_eq!(state.cash.as_deref(), Some("05:30"), "the time of day");
    keep("sandbox", &window.frame());
    // The three are changed in the options, each by an order of the game's.
    let show = |page| Control::Menu(MenuDo::Show(page));
    rt3play::launch::resize(&mut window.chrome, &mut window.host, (640, 480));
    window.click_control(Control::File, 900);
    window.click_control(Control::Settings, 1_000);
    window.click_control(show(MenuPage::Options), 1_100);
    settle(&mut window, 1_150);
    let menu = window.chrome.menu_rect().expect("the options");
    assert!(menu.y >= 0 && menu.bottom() <= 480, "{menu:?}");
    keep("options", &window.frame());
    window.click_control(show(MenuPage::Sandbox), 1_200);
    window.click_control(Control::Menu(MenuDo::AnyLocomotive), 1_300);
    window.click_control(Control::Menu(MenuDo::NoGrowth), 1_400);
    settle(&mut window, 1_450);
    keep("options-rules", &window.frame());
    let cut = window.chrome.skin().cut();
    assert!(cut.is_empty(), "{cut:?}");
    let any = Sandbox {
        any_locomotive: true,
        ..Sandbox::default()
    };
    assert_eq!(window.host.session().sandbox(), Some(any));
    let last = window.host.orders().last().expect("an order");
    assert_eq!(last.order, SessionOrder::SetSandbox(any));
    // The bot is told no goal here, and says that it cannot play.
    window.click_control(show(MenuPage::Main), 1_500);
    window.click_control(show(MenuPage::Bot), 1_600);
    settle(&mut window, 1_650);
    keep("bot", &window.frame());
    let hands = Control::Menu(MenuDo::LetTheBot);
    assert!(window.chrome.rect_of(hands).is_none());
    window.click_control(Control::Menu(MenuDo::GoOn), 1_700);
    window.host.advance(60);
    window.host.save().expect("kept");
    let digest = window.host.session().state_digest();
    drop(window);
    // It goes on as it was, and can be watched from its beginning.
    let mut screen = launcher(&dir, &home, (WIDTH, HEIGHT));
    keep("listed", &screen.draw());
    press(&mut screen, Target::Continue);
    let window = open(&mut screen);
    assert_eq!(window.host.session().state_digest(), digest);
    assert_eq!(window.host.session().sandbox(), Some(any));
    drop(window);
    let mut screen = launcher(&dir, &home, (WIDTH, HEIGHT));
    press(&mut screen, Target::Watch);
    let play = Play {
        width: WIDTH,
        height: HEIGHT,
        projection: Projection::ThreeD,
        boxes: false,
        profile: Default::default(),
    };
    assert!(screen.open(play).is_none());
    let shown = screen.take_shown();
    let mut shown = shown.unwrap_or_else(|| panic!("{:?}", screen.words()));
    assert!(shown.host.session().orders().is_empty());
    let world = shown.host.frame().expect("drawable");
    let state = shown.host.chrome_state(false);
    keep("watched", &shown.chrome.compose(&world, &state));
    drop(shown);
    let _ = std::fs::remove_dir_all(&dir);
}
