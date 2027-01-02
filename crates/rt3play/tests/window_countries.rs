//! What a goal says in full (#764). The nine countries of *Alternate USA* in the window (#764): a click on a condition opens
//! what a year gives and takes there. Over the installation. With `RT3_COUNTRY_SHOTS` its
//! pictures are kept there; they stay private.

mod common;

use common::*;
use rt3play::chrome::Control;
use rt3play::railway::BankPage;

fn shot(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_COUNTRY_SHOTS") {
        std::fs::create_dir_all(&dir).expect("a directory");
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        std::fs::write(path, raster2d::png(&window.frame())).expect("written");
    }
}

#[test]
fn a_click_on_a_country_says_what_its_year_gives_and_takes() {
    let dir = std::env::temp_dir().join(format!("rt3play-countries-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a directory");
    let map = rt3play::launch::GOLD_OR_NOTHING;
    let Some(mut window) = Installed::open_map(&dir, map, (WIDTH, HEIGHT), true) else {
        eprintln!("RT3_HOME unset; skipping the nine countries");
        return;
    };
    settle(&mut window, 10);
    window.click_control(Control::Start, 20);
    window.read_on(50);
    settle(&mut window, 100);
    shot(&mut window, "pane");
    let goal = window.host.goal().expect("a goal");
    let all = goal.relations.expect("nine countries");
    assert_eq!(all.partners.len(), 9);
    let country = |index: u8| BankPage::Country(index);
    // Eight rows have room, and the last of them stands for the rest.
    assert!(window.chrome.rect_of(Control::Bank(country(7))).is_some());
    assert!(window.chrome.rect_of(Control::Bank(country(8))).is_none());
    let mut t = 1_000;
    window.click_control(Control::Bank(country(0)), t);
    for (index, one) in all.partners.iter().enumerate() {
        for size in [(640, 480), (WIDTH, HEIGHT), (1920, 1080)] {
            t += 100;
            rt3play::launch::resize(&mut window.chrome, &mut window.host, size);
            settle(&mut window, t);
            let view = window.host.railway().bank.expect("its page");
            assert_eq!(view.title, one.name);
            assert_eq!(view.words.len(), one.yearly.len() + 1);
            if size.0 == WIDTH {
                println!("{view:#?}");
            }
            if index < 9 {
                shot(&mut window, &format!("{index}-{}", size.0));
            }
            let (shown, rows) = window.chrome.bank_rows();
            assert_eq!(shown, rows, "{size:?}: {}", one.name);
            let cut = window.chrome.skin().cut();
            assert!(cut.is_empty(), "{size:?}: {cut:?}");
        }
        let next = (index + 1) % all.partners.len();
        window.click_control(Control::TurnTo(country(next as u8)), t + 50);
    }
    // Round to the first again, which is found on the map.
    settle(&mut window, t + 60);
    let before = window.host.view().centre();
    window.click_control(Control::FindGoal(0), t + 70);
    assert!(window.chrome.wants_bank().0.is_none());
    assert_ne!(window.host.view().centre(), before);
    drop(window);
    let _ = std::fs::remove_dir_all(&dir);
}
