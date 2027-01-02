//! The page of how long things last (#556), in the list of the news: its numbers are those of
//! the game that is open. It needs `RT3_HOME` and skips without.

use std::path::PathBuf;
use std::rc::Rc;

use engine::freight::spoils_in_a_year;
use rt3play::chrome::{Control, Sheet};
use rt3play::clock::SessionClock;
use rt3play::launch::{Play, Setup, Shelf};
use rt3play::skin::Skin;
use rt3play::{Poll, Projection};

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_page_has_the_numbers_of_the_game_that_is_open() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping");
        return;
    };
    let name = format!("rt3play-lasting-{}", std::process::id());
    let folder = Temp(std::env::temp_dir().join(name));
    let shelf = Shelf::new(folder.0.clone(), "the folder".to_string());
    let setup = Setup {
        map: "Britain",
        level: Default::default(),
        computer_players: 0,
        start_year: None,
        seed: 7,
    };
    // Watched, for the page can be read then too.
    let play = Play {
        width: 1024,
        height: 768,
        projection: Projection::ThreeD,
        boxes: false,
        profile: Default::default(),
    };
    let skin = Rc::new(Skin::of(Some(&home), false));
    let mut shown = (shelf.let_the_bot_play(&home, setup, skin, play)).expect("a game");
    let mut clock = SessionClock::new(64, true);
    let mut now = 0;
    let mut poll = |shown: &mut rt3play::launch::Shown, at: Option<(f64, f64)>| {
        for primary in [false, true, false] {
            now += 20;
            let mut poll = Poll {
                t_ms: now,
                ..Poll::default()
            };
            poll.pointer.position = at.map(|(x, y)| (x as f32, y as f32));
            poll.pointer.primary = primary && at.is_some();
            shown.poll(&mut clock, &poll, false);
        }
    };
    for control in [Control::Fold(false), Control::News, Control::Lasting] {
        poll(&mut shown, None);
        let at = shown.chrome.rect_of(control);
        let at = at
            .unwrap_or_else(|| panic!("{control:?} is there"))
            .centre();
        poll(&mut shown, Some(at));
    }
    poll(&mut shown, None);
    assert_eq!(shown.chrome.news_sheet(), Some(Sheet::Lasting));
    let page = shown.chrome.news_words().join(" ");
    for words in [
        "Passengers wait at a station for 1 year and 6 months, mail for 1 year and 3 months",
        "after 5 years 1.4 times what it did when new, after 10 years 2, after 20 years 3.2",
        "Without oil it costs 3 times that",
        "At a stop, in 1840, a train takes 22 days to load 8 cars",
        "times 1.13 on Normal, the level of this game (1.37 on Easy",
    ] {
        assert!(page.contains(words), "{words}: {page}");
    }
    // What spoils is reckoned from the map's own cargo.
    let part = {
        let freight = shown.host.session().freight().expect("goods");
        let cargo = freight.map().cargo.iter().enumerate();
        let mut goods = cargo.filter(|(index, one)| !one.express && freight.is_traded(*index));
        let (_, one) = goods.next().expect("goods");
        (spoils_in_a_year(0, one.factor) * 100.0).round()
    };
    assert!(page.contains(&format!(" {part} %")), "{part}: {page}");
    println!("{page}");

    if let Some(dir) = std::env::var_os("RT3_FRAME_DUMP") {
        let state = shown.host.chrome_state(true);
        let world = shown.host.frame().expect("the world");
        let png = raster2d::png(&shown.chrome.compose(&world, &state));
        std::fs::create_dir_all(&dir).expect("a folder");
        std::fs::write(PathBuf::from(dir).join("lasting.png"), png).expect("written");
    }
}
