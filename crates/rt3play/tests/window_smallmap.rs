//! The small map shows all that the player owns, each kind in a colour of its own, and other
//! companies' in theirs (#702, `docs/evidence/small-map-v1.md`). Over the installation's maps;
//! skips itself without `RT3_HOME`.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use engine::freight::CELL_UNITS;
use engine::session::{Session, SessionOrder};
use rt3ctl::session_cmd::{self, route_order, SessionStore};
use rt3play::chrome::Control;

const OWN_TRACK: [u8; 3] = [72, 104, 255];
const OTHERS: [u8; 3] = [206, 15, 15];
const OWN_WORKS: [u8; 3] = [214, 120, 255];
const STATION: [u8; 3] = [255, 206, 84];
const TRAIN: [u8; 3] = [120, 240, 232];

/// How many pixels of the small map have a colour.
fn on_map(window: &mut Window, colour: [u8; 3]) -> usize {
    let rect = window.chrome.overview_rect().expect("the small map");
    let frame = window.frame();
    let places = (rect.y..rect.bottom()).flat_map(|y| (rect.x..rect.right()).map(move |x| (x, y)));
    places
        .filter(|(x, y)| frame.pixel(*x as u32, *y as u32) == colour)
        .count()
}

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let name = format!("rt3play-smallmap-{tag}-{}", std::process::id());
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
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).expect("the dump directory");
        let png = raster2d::png(&window.frame());
        std::fs::write(dir.join(format!("{name}.png")), png).expect("png");
    }
}

/// The pointer on the small map: what the help strip says in its colours.
fn legend(window: &mut Window, name: &str) {
    let rect = window.chrome.overview_rect().expect("the small map");
    let over = (rect.x as f32 + 20.0, rect.y as f32 + 20.0);
    window.poll(&pointer(Some(over), false, 0.0, 9_000));
    dump(window, name);
    let frame = window.frame();
    for ink in [STATION, TRAIN, OWN_WORKS, [120, 140, 255], [255, 110, 100]] {
        let bottom = (rect.bottom() as u32 + 4..frame.height).flat_map(|y| {
            let row = 0..frame.width;
            row.map(move |x| (x, y))
        });
        let count = bottom.filter(|(x, y)| frame.pixel(*x, *y) == ink).count();
        assert!(count > 5, "{ink:?} is not told of");
    }
}

/// A railway of many trains that stands as the game begins.
#[test]
fn a_large_railway_is_told_by_its_colours() {
    for size in [(1024, 768), (1920, 1080)] {
        let dir = Dir::new(&format!("large-{}", size.0));
        let Some(mut window) = Installed::open_map(&dir.0, "Japan Trembles", size, true) else {
            eprintln!("RT3_HOME unset; skipping the small map");
            return;
        };
        window.click_control(Control::Start, 50);
        settle(&mut window, 52);
        window.read_on(54);
        dump(&mut window, &format!("smallmap-large-{}", size.0));
        println!("{} trains", window.host.session().trains().len());
        assert!(on_map(&mut window, OWN_TRACK) > 150);
        assert!(on_map(&mut window, STATION) >= 20);
        legend(&mut window, &format!("smallmap-legend-{}", size.0));
    }
}

/// A line of two stations with its train, an industry, and three years of other companies.
fn small(dir: &Path, home: &Path) {
    let [checkpoint, log] = ["session.json", "orders.jsonl"].map(|name| dir.join(name));
    let _ = session_cmd::run(session_cmd::SessionCommand {
        checkpoint: checkpoint.clone(),
        log: log.clone(),
        path: Some(home.to_path_buf()),
        json: false,
        action: session_cmd::Action::InitMap {
            map: "Germantown".to_string(),
            months: 600,
            seed: 7,
            costs: true,
            computer_players: 0,
        },
    });
    let opened = SessionStore::open(checkpoint, log, None);
    let mut opened = opened.map_err(|why| why.to_string()).expect("opens");
    let mut order = |session: &mut Session, order: SessionOrder| {
        session.apply(order.clone()).expect("applied");
        let kept = opened.store.commit(session, &order);
        kept.map_err(|why| why.to_string()).expect("kept");
    };
    let session = &mut opened.session;
    let answer = |session: &Session| {
        let event = session.asked()?.event.id;
        Some(SessionOrder::AnswerChoice { event, answer: 1 })
    };
    while let Some(said) = answer(session) {
        order(session, said);
    }
    let mut works = session.industries();
    works.retain(|one| session.check_buy_industry(one.works).is_ok());
    works.sort_by_key(|one| one.price);
    let works = works.first().expect("one it can pay").works;
    order(session, SessionOrder::BuyIndustry { works });
    // Two towns not far from each other.
    let towns: Vec<[f64; 2]> = session.places().iter().map(|town| town.at).collect();
    let pairs = towns
        .iter()
        .flat_map(|a| towns.iter().map(move |b| (*a, *b)));
    let far = |(a, b): &([f64; 2], [f64; 2])| engine::track::distance(*a, *b) / CELL_UNITS;
    let pair = pairs
        .filter(|pair| (15.0..60.0).contains(&far(pair)))
        .min_by(|a, b| far(a).total_cmp(&far(b)));
    let (a, b) = pair.expect("two towns");
    for town in [a, b] {
        // As near to it as one may stand and track can leave it.
        let steps = (0..41 * 41).map(|nth| [nth % 41 - 20, nth / 41 - 20].map(f64::from));
        let sites = steps.map(|[dx, dz]| [town[0] + dx * 23.0, town[1] + dz * 23.0]);
        let at = sites
            .filter(|at| session.check_trackside_station(*at, 0.0).is_ok())
            .min_by(|a, b| {
                let away = |at: &[f64; 2]| engine::track::distance(*at, town);
                away(a).total_cmp(&away(b))
            });
        let station = SessionOrder::BuildTracksideStation {
            at: at.expect("a site"),
            heading: 0.0,
            size: Default::default(),
        };
        order(session, station);
    }
    let way = route_order(session, 1, 2).expect("a way");
    order(session, way);
    while session.others().iter().all(|one| one.lines.is_empty()) {
        assert!(session.month() < 36, "nobody lays a line");
        if let Some(said) = answer(session) {
            order(session, said);
        }
        session.step();
    }
    let saved = opened.store.save(&opened.session);
    saved.map_err(|why| why.to_string()).expect("saved");
}

#[test]
fn a_small_railway_and_its_industry_are_told_from_others() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the small map");
        return;
    };
    let dir = Dir::new("small");
    small(&dir.0, &home);
    for (width, height) in [(1024, 768), (1920, 1080)] {
        let mut window = Installed::resume(&dir.0, width, height).expect("the installation");
        window.read_on(40);
        settle(&mut window, 100);
        dump(&mut window, &format!("smallmap-small-{width}"));
        assert!(on_map(&mut window, OWN_TRACK) >= 3, "its line");
        assert!(on_map(&mut window, STATION) >= 5, "its stations");
        assert!(on_map(&mut window, OWN_WORKS) >= 5, "its industry");
        assert!(on_map(&mut window, OTHERS) > 10, "what others have");
    }
}
