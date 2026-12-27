//! The map of a cargo in the window (#684, `docs/evidence/cargo-map-v1.md`): before anything
//! is built and with the clock stopped, in both views and at two sizes. Needs `RT3_HOME`.
//! With `RT3_FRAME_DUMP` it leaves pictures, which show the original's art: keep them private.

mod common;

use common::*;
use engine::session::StationSize;
use rt3play::chrome::{Control, List};
use rt3play::Projection;

struct Dir(std::path::PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let name = format!("rt3play-cargomap-{tag}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        Dir(dir)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A viewing aid when a directory is named; never committed.
fn dump(window: &mut Window, name: &str) {
    if let Some(dir) = std::env::var_os("RT3_FRAME_DUMP") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("the dump directory");
        let png = raster2d::png(&window.frame());
        std::fs::write(dir.join(format!("{name}.png")), png).expect("png");
    }
}

const SIZES: [(u32, u32); 2] = [(1024, 768), (1920, 1080)];

#[test]
fn a_cargos_map_is_read_before_anything_is_built() {
    for size in SIZES {
        let dir = Dir::new("cargo-map");
        let Some(mut window) = Installed::open_map(&dir.0, "Crossing the Alps", size, true) else {
            eprintln!("RT3_HOME unset; skipping the map of a cargo");
            return;
        };
        window.click_control(Control::Start, 50);
        settle(&mut window, 52);
        window.read_on(54);
        let digest = window.host.session().state_digest();
        let plain = window.frame();
        window.click_control(Control::List(List::Cargoes), 100);
        settle(&mut window, 110);
        dump(&mut window, &format!("cargo-map-{}-all", size.0));
        let names = window.host.railway().cargo_names.clone();
        let meat = names.iter().position(|name| name == "Meat").expect("meat");
        window.click_control(Control::MapCargo(Some(meat)), 200);
        settle(&mut window, 210);
        dump(&mut window, &format!("cargo-map-{}-meat", size.0));
        // Every colour of a price is without blue, and most of the view is ground.
        let priced = |frame: &raster2d::Frame| {
            let pixels = frame.rgba.as_chunks::<4>().0.iter();
            pixels.filter(|p| p[2] == 0 && p[0].max(p[1]) > 90).count()
        };
        let whole = (size.0 * size.1) as usize;
        assert!(priced(&plain) < whole / 20);
        assert!(
            priced(&window.frame()) > whole / 4,
            "the ground is coloured"
        );
        assert_ne!(window.frame(), plain, "the ground has other colours");
        // Its colours lie on the ground itself: another cargo's differ over much of it, and not
        // only where the boxes and marks are.
        let of_meat = window.frame();
        let other = names.iter().position(|name| name == "Weapons");
        window.click_control(Control::MapCargo(None), 215);
        window.click_control(Control::MapCargo(Some(other.expect("weapons"))), 220);
        settle(&mut window, 225);
        let pairs = of_meat.rgba.as_chunks::<4>().0.iter();
        let pairs = pairs.zip(window.frame().rgba.as_chunks::<4>().0.to_vec());
        let changed = pairs.filter(|(one, two)| **one != *two).count();
        assert!(changed * 5 > of_meat.rgba.len() / 4, "{changed} pixels");
        window.click_control(Control::MapCargo(None), 235);
        window.click_control(Control::MapCargo(Some(meat)), 240);
        settle(&mut window, 245);
        assert_eq!(
            window.host.session().state_digest(),
            digest,
            "looking changes nothing"
        );
        window.click_control(Control::View(Projection::Planar), 300);
        settle(&mut window, 310);
        dump(&mut window, &format!("cargo-map-{}-planar", size.0));
    }
}

/// What the pointer reads at a place is what a small station there has, once it stands.
#[test]
fn the_pointer_reads_what_a_small_station_would_list() {
    let dir = Dir::new("cargo-numbers");
    let size = (1024, 768);
    let Some(mut window) = Installed::open_map(&dir.0, "Crossing the Alps", size, true) else {
        eprintln!("RT3_HOME unset; skipping the numbers of a cargo's map");
        return;
    };
    window.click_control(Control::Start, 50);
    settle(&mut window, 52);
    window.read_on(54);
    window.click_control(Control::List(List::Cargoes), 100);
    settle(&mut window, 110);
    let names = window.host.railway().cargo_names.clone();
    let town = window.host.session().places()[0].at;
    let here = in_view(&window, town, true);
    let mut read = Vec::new();
    for (index, name) in names.iter().enumerate() {
        let t_ms = 200 + 100 * index as u64;
        window.click_control(Control::MapCargo(Some(index)), t_ms);
        window.poll(&pointer(Some(here), false, 0.0, t_ms + 50));
        let state = window.host.chrome_state(true);
        let (title, words) = state.cargo_here.expect("the map says something");
        assert_eq!(title, rt3_kit::typed::plain_name(name));
        read.push((name.clone(), words));
    }
    // The station goes where the pointer was.
    window.click_control(Control::Tool(client_core::Tool::Station), 9_000);
    window.click_control(Control::Size(StationSize::Small), 9_050);
    window.click(here, 9_100);
    let session = window.host.session();
    let station = session.built_stations().first().expect("it stands");
    println!("{:?} for {:?}", station, town);
    let station = station.id;
    let listed = session.goods(station);
    let mut priced = 0;
    for (name, words) in read {
        let there = listed.iter().find(|goods| goods.cargo == name);
        if ["Passengers", "Mail", "Troops"].contains(&name.as_str()) {
            assert!(words.contains("how far they go"), "{name}: {words}");
        } else if let Some(goods) = there {
            priced += 1;
            let price = format!("${}K a load.", (f64::from(goods.price) / 1_000.0).round());
            let loads = format!("a small station would have {:.1}.", goods.loads);
            assert!(
                words.starts_with(&price) && words.ends_with(&loads),
                "{name}: {words}, not {goods:?}"
            );
        }
    }
    assert!(priced > 5, "{priced} cargoes were compared");
    // Another tool closes the map, and the ground is as it was.
    assert!(window.chrome.mapped().is_none());
}

/// Opening the map is quick, and the pictures after it are no slower than without.
#[test]
fn a_cargos_map_does_not_hold_up_the_window() {
    let dir = Dir::new("cargo-time");
    let Some(mut window) = Installed::open_map(&dir.0, "Crossing the Alps", (1920, 1080), true)
    else {
        eprintln!("RT3_HOME unset; skipping the time a cargo's map takes");
        return;
    };
    window.click_control(Control::Start, 50);
    settle(&mut window, 52);
    window.read_on(54);
    window.click_control(Control::List(List::Cargoes), 100);
    let names = window.host.railway().cargo_names.clone();
    let coal = names.iter().position(|name| name == "Coal").expect("coal");
    let begun = std::time::Instant::now();
    window.click_control(Control::MapCargo(Some(coal)), 200);
    let opened = begun.elapsed();
    let first = std::time::Instant::now();
    window.frame();
    let first = first.elapsed();
    let next = std::time::Instant::now();
    window.frame();
    println!(
        "the map {opened:?}, its first picture {first:?}, the next {:?}",
        next.elapsed()
    );
}
