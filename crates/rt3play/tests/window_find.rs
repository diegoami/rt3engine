//! A town found by its first letters, ten views of one's own, and the next train, station or
//! company by a key (#764). With `RT3_FIND_SHOTS=<folder>` it leaves pictures there; they hold
//! the original's art: look at them, never commit them.

mod common;

use client_core::Tool;
use common::{settle, Installed, Window};
use engine::track::distance;
use rt3play::chrome::{Control, List, MenuDo, MenuPage, Typed};
use rt3play::{window, HostKey, Poll};

fn press(window: &mut Window, key: HostKey, t_ms: u64) {
    window.poll(&Poll {
        keys: vec![key],
        t_ms,
        ..Poll::default()
    });
    settle(window, t_ms + 5);
}

fn write(window: &mut Window, typed: Typed, t_ms: u64) {
    let mut poll = Poll {
        t_ms,
        ..Poll::default()
    };
    assert!(window::type_in(
        &mut window.chrome,
        &mut window.host,
        &mut window.clock,
        &mut poll,
        &typed
    ));
    window.poll(&poll);
}

fn letters(text: &str) -> Typed {
    Typed {
        text: text.to_string(),
        ..Typed::default()
    }
}

fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_FIND_SHOTS") {
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

#[test]
fn a_town_is_found_by_its_first_letters() {
    let mut window = Window::new();
    let towns = window.host.town_names();
    let (town, _) = towns.last().expect("a town").clone();
    let at = window.host.session().places().iter();
    let at = at.clone().find(|one| one.name == town).expect("it").at;
    window.host.look_at([200.0, 200.0]);
    press(&mut window, HostKey::FindTown, 100);
    assert!(window.chrome.is_typing());
    // The key itself is no letter of it.
    let done = Typed {
        done: true,
        ..Typed::default()
    };
    write(&mut window, done.clone(), 200);
    assert!(window.chrome.is_typing(), "nothing was typed");
    write(&mut window, letters("zzz"), 300);
    write(&mut window, done.clone(), 400);
    assert!(window.chrome.is_typing(), "no town is called so");
    let back = Typed {
        back: 3,
        ..Typed::default()
    };
    write(&mut window, back, 500);
    let first: String = town.to_lowercase().chars().take(4).collect();
    write(&mut window, letters(&first), 600);
    write(&mut window, done, 700);
    assert!(!window.chrome.is_typing());
    let looks = window.host.view().centre();
    assert!(distance(looks, at) < 150.0, "{looks:?} {at:?}");
    assert!(window.host.orders().is_empty(), "it is no order");
}

#[test]
fn a_view_is_kept_under_a_figure_and_called_back() {
    let mut window = Window::new();
    press(&mut window, HostKey::LookAgain(3), 100);
    let banner = window.chrome.banner().expect("it is said").to_string();
    assert!(banner.contains("Shift+3"), "{banner}");
    window.host.look_at([900.0, 700.0]);
    window.click_control(Control::Camera(rt3play::chrome::Camera::ZoomIn), 150);
    window.click_control(Control::Camera(rt3play::chrome::Camera::MapLeft), 160);
    settle(&mut window, 3_000);
    let (view, lens) = (*window.host.view(), window.host.lens());
    press(&mut window, HostKey::KeepView(3), 3_200);
    window.host.look_at([300.0, 300.0]);
    window.click_control(Control::Camera(rt3play::chrome::Camera::ZoomOut), 3_300);
    settle(&mut window, 6_000);
    assert_ne!(*window.host.view(), view);
    press(&mut window, HostKey::LookAgain(3), 6_100);
    let near = |window: &Window| {
        let now = *window.host.view();
        let steps =
            |view: &client_core::view::ViewState| (view.zoom_level(), view.yaw(), view.pitch());
        distance(now.centre(), view.centre()) < 1e-6 && steps(&now) == steps(&view)
    };
    assert!(near(&window) && window.host.lens() == lens);
    // They are the game's: another window over it has them from their file.
    let text = window.host.views_text();
    let mut other = Window::new();
    other
        .host
        .read_views(&format!("{text}4 nonsense\n77 1 2\n"));
    assert_eq!(other.host.views_text(), text);
    assert!(other.host.look_again(3) && !other.host.look_again(4));
    assert!(near(&other));
    // In the train window a figure is a stop.
    window.click_control(Control::Tool(Tool::Train), 6_200);
    window.host.look_at([300.0, 300.0]);
    let before = *window.host.view();
    press(&mut window, HostKey::LookAgain(3), 6_300);
    assert_eq!(*window.host.view(), before);
}

/// The key for the next goes round the stations and the companies, and the page of shortcuts
/// that names all of these is whole in the smallest window.
#[test]
fn the_next_one_is_a_key_away() {
    let dir = std::env::temp_dir().join(format!("rt3play-find-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let Some(mut window) = Installed::open_map(&dir, "France", (640, 480), true) else {
        eprintln!("RT3_HOME unset; skipping the next one");
        return;
    };
    window.click_control(Control::Start, 10);
    window.read_on(20);
    let mut now = 1_000;
    press(&mut window, HostKey::Beside(1), now);
    let banner = window.chrome.banner().expect("it is said");
    assert!(banner.starts_with("Look at a train"), "{banner}");
    window.click_control(Control::Tool(Tool::Station), 1_600);
    let places = window.host.session().places();
    let of = |name: &str| {
        places
            .iter()
            .find(|one| one.name == name)
            .expect("a town")
            .at
    };
    let towns = ["Paris", "Amiens"].map(of);
    for at in towns {
        window.host.look_at(at);
        settle(&mut window, 1_700);
        let pixel = common::in_view(&window, at, true);
        window.click(pixel, 1_800);
    }
    window.click_control(Control::List(List::Stations), 1_900);
    settle(&mut window, 2_000);
    now = 2_100;
    let mut seen = Vec::new();
    for by in [1, 1, 1, -1] {
        press(&mut window, HostKey::Beside(by), now);
        now += 100;
        seen.push(window.host.inspected().expect("one is looked at"));
    }
    assert_ne!(seen[0], seen[1]);
    assert_eq!((seen[0], seen[1]), (seen[2], seen[3]), "{seen:?}");
    press(&mut window, HostKey::FindTown, now);
    write(&mut window, letters("ma"), now + 50);
    shot(&mut window, "find");
    window.click_control(Control::LeaveName, now + 100);
    window.click_control(Control::File, now + 200);
    window.click_control(Control::Settings, now + 300);
    let page = Control::Menu(MenuDo::Show(MenuPage::Shortcuts));
    window.click_control(page, now + 400);
    settle(&mut window, now + 450);
    shot(&mut window, "shortcuts");
    let menu = window.chrome.menu_rect().expect("the page");
    assert!(menu.y >= 0 && menu.bottom() <= 480, "{menu:?}");
    let cut = window.chrome.skin().cut();
    assert!(cut.is_empty(), "{cut:?}");
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}
