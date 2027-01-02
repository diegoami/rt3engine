//! The window with its world on the graphics card (decision 0010,
//! `docs/evidence/gpu3d-v1.md`), over a map of the installation. Needs `RT3_HOME`, and a card
//! or a program that acts as one. With `RT3_FRAME_DUMP` it leaves pictures, which show the
//! original's art: keep them private.

mod common;

use client_core::Tool;
use common::*;
use rt3play::chrome::{Control, List};
use rt3play::{Poll, SessionHost};

/// The ground is the map's own, then a cargo's colours, then the map's own again, and nothing
/// of the game is changed by who draws it.
#[test]
fn a_cargos_map_colours_the_ground_on_the_card_and_leaves_it() {
    let dir = std::env::temp_dir().join(format!("rt3play-on-card-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let size = (1024, 768);
    let Some(mut window) = Installed::open_map(&dir, "Crossing the Alps", size, true) else {
        eprintln!("RT3_HOME unset; skipping the window on a card");
        return;
    };
    window.click_control(Control::Start, 50);
    settle(&mut window, 52);
    window.read_on(54);
    let digest = window.host.session().state_digest();
    let flat = window.host.frame().expect("a picture");
    match gpu3d::Card::find(gpu3d::Which::Any) {
        Ok(card) => window.host.draw_on(card),
        Err(reason) => {
            eprintln!("skipping the window on a card: {reason}");
            return;
        }
    }
    let dump = |name: &str, frame: &raster2d::Frame| {
        if let Some(dir) = std::env::var_os("RT3_FRAME_DUMP") {
            let dir = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&dir).expect("the dump directory");
            std::fs::write(dir.join(name), raster2d::png(frame)).expect("png");
        }
    };
    // Always at one moment of the sea's clock, for the sea moves.
    let seen = |host: &mut SessionHost| {
        host.poll(&Poll {
            t_ms: 50,
            ..Poll::default()
        });
        host.frame().expect("a picture")
    };
    let plain = seen(&mut window.host);
    dump("on-card.png", &window.frame());
    assert!(plain != flat, "the card has a picture of its own");
    window.click_control(Control::List(List::Cargoes), 100);
    settle(&mut window, 110);
    let names = window.host.railway().cargo_names.clone();
    let meat = names.iter().position(|name| name == "Meat").expect("meat");
    window.click_control(Control::MapCargo(Some(meat)), 200);
    settle(&mut window, 210);
    let coloured = seen(&mut window.host);
    dump("on-card-meat.png", &window.frame());
    let pairs = plain.rgba.chunks(4).zip(coloured.rgba.chunks(4));
    let changed = pairs.filter(|(one, two)| one != two).count();
    assert!(changed * 4 > plain.rgba.len() / 4, "{changed} pixels");
    window.host.read_cargo_map(None);
    assert!(seen(&mut window.host) == plain);
    // The towns have their names between two of the old steps of the zoom too.
    let town = window.host.session().places()[0].at;
    for zoom in [5.0, 5.5, 4.5, 3.5, 1.5] {
        window.host.look_from(town, zoom);
        let frame = seen(&mut window.host);
        let white = |pixel: &&[u8]| pixel[..3] == [250, 250, 246];
        let letters = frame.rgba.chunks(4).filter(white).count();
        assert!(letters > 60, "{letters} pixels of names at {zoom}");
    }
    // And stars under them, as many as the town is worth.
    let places = window.host.session().places().to_vec();
    let worth = |place: &engine::session::Place| window.host.session().town_stars(place.at);
    let stars: Vec<f64> = places.iter().filter_map(worth).collect();
    assert_eq!(stars.len(), places.len());
    assert!(
        stars.iter().all(|all| (0.0..=5.0).contains(all)),
        "{stars:?}"
    );
    let largest = (0..places.len()).max_by(|a, b| stars[*a].total_cmp(&stars[*b]));
    window
        .host
        .look_from(places[largest.expect("a town")].at, 40.0);
    let frame = seen(&mut window.host);
    let yellow = |pixel: &&[u8]| pixel[0] > 240 && pixel[1] > 225 && (100..190).contains(&pixel[2]);
    let dots = frame.rgba.chunks(4).filter(yellow).count();
    assert!(dots > 40, "{dots} dots of stars for {stars:?}");
    assert_eq!(window.host.card_failure(), None);
    assert_eq!(window.host.session().state_digest(), digest);
    let _ = std::fs::remove_dir_all(&dir);
    // A game begins at dawn. Half a year later it is noon, and the map is brighter.
    let light = |frame: &raster2d::Frame| -> u64 {
        let all = frame.rgba.chunks(4).map(|one| u64::from(one[1]));
        all.sum::<u64>() * 100 / (frame.rgba.len() as u64 / 4)
    };
    window.host.look_from(town, 5.0);
    let dawn = light(&seen(&mut window.host));
    let month = u64::from(window.host.session().rules().ticks_per_month);
    let mut steps = 0;
    while window.host.session().tick() < 6 * month && steps < 400 {
        window.host.advance(1);
        steps += 1;
    }
    assert!(window.host.session().tick() >= 6 * month, "half a year");
    // The light glides there within a second.
    for step in 1..=20 {
        window.host.poll(&Poll {
            t_ms: 50 + step * 100,
            ..Poll::default()
        });
    }
    let noon = light(&window.host.frame().expect("a picture"));
    assert!(noon * 10 > dawn * 12, "{dawn} at dawn and {noon} at noon");
    // Wheat stands on the fields of its farms, and corn, whose leaves all face away.
    let fields = window.host.session().fields();
    assert!(!fields.is_empty(), "no farm has a field");
    type Colour = fn([i32; 3]) -> bool;
    let wheat: Colour = |dot| dot[0] > 150 && dot[0] > dot[2] + 70 && dot[0] > dot[1] + 30;
    let corn: Colour = |dot| dot[1] > 120 && dot[1] > dot[2] + 70 && dot[1] > dot[0] + 5;
    window.host.set_light(Some(12), 0, Some(0));
    for (crop, colour) in [("wheat1", wheat), ("corn", corn)] {
        let Some((_, _, field)) = fields.iter().find(|(_, own, _)| own == crop) else {
            continue;
        };
        let sown: Vec<_> = field.sown().collect();
        let [col, row] = sown[sown.len() / 2].map(|cell| (f64::from(cell) + 0.5) * 92.0);
        window.host.look_from([col, row], 128.0);
        for step in 21..=40 {
            window.host.poll(&Poll {
                t_ms: 50 + step * 100,
                ..Poll::default()
            });
        }
        let frame = window.host.frame().expect("a picture");
        dump(&format!("on-card-{crop}.png"), &frame);
        let dots = frame
            .rgba
            .chunks(4)
            .filter(|dot| colour([0, 1, 2].map(|part| i32::from(dot[part]))))
            .count();
        assert!(dots > 2_000, "{dots} dots of {crop}");
    }
    // Trees make way for track where that is wanted, and stand again after.
    window.host.set_light(Some(12), 0, Some(0));
    window.host.look_from(town, 30.0);
    let mut look = |tool: Tool, aside: bool| {
        window.host.select_tool(tool);
        window.host.set_trees_aside(aside);
        window.host.frame().expect("a picture")
    };
    let _ = look(Tool::Select, false);
    let wooded = look(Tool::Track, false);
    let bare = look(Tool::Track, true);
    assert!(wooded != bare, "the trees are gone");
    let [with, without] = [false, true].map(|aside| look(Tool::Select, aside));
    assert!(with == without, "only while track is laid");
    assert_eq!(window.host.card_failure(), None);
}
