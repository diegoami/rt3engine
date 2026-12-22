//! The original's controls bound to their art and help (U1), against the
//! installation and, where it was pulled, the private gallery of original
//! captures. Both checks skip themselves without their files.

use raster2d::Frame;
use rt3play::skin::{Board, Face, Skin};
use std::path::{Path, PathBuf};

fn skin() -> Option<Skin> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    let Some(home) = home.filter(|home| home.is_dir()) else {
        eprintln!("RT3_HOME unset; skipping the installed art check");
        return None;
    };
    Some(Skin::load(&home).expect("the installation's art"))
}

/// The three hammer buttons: the control's id, the first words of its
/// help, and its images' positions in the bag.
const HAMMERS: [(u16, &str, usize, usize); 3] = [
    (2011, "Lay track", 10, 11),
    (2012, "Build station", 12, 13),
    (2013, "Add train", 14, 15),
];

#[test]
fn the_hammers_bind_their_place_their_images_and_their_help() {
    let Some(skin) = skin() else { return };
    let board = Board::of(800, 600);
    for (index, (id, help, up, down)) in HAMMERS.into_iter().enumerate() {
        let (bag, images) = skin.images("Game", id).expect("art");
        assert_eq!(bag, "GameWindow.imb");
        assert_eq!((images.rest, images.down), (up, Some(down)), "{id}");
        assert!(skin.help("Game", id).expect("help").starts_with(help));
        let [x, y, w, h] = board.place(skin.rect("Game", id).expect("a place"));
        assert_eq!((y, w, h), (402, 39, 39), "{id}");
        assert_eq!(x, [191, 229, 268][index], "{id}");
        // Two scales: the art is drawn at both, and *Down* is not *Up*.
        for (width, height) in [(800, 600), (1600, 1200)] {
            let board = Board::of(width, height);
            let rect = board.place(skin.rect("Game", id).unwrap());
            let draw = |down| {
                let mut frame = Frame::new(width, height, [0, 0, 0]);
                assert!(skin.control(&mut frame, &board, ("Game", id), rect, down));
                frame.rgba
            };
            assert_ne!(draw(false), draw(true), "{id} at {width}");
        }
    }
    // A control that is not there, a bag without the image, and the two
    // hammers' art told apart.
    assert!(skin.images("Game", 1).is_none());
    let mut frame = Frame::new(100, 100, [0, 0, 0]);
    assert!(!skin.image(&mut frame, &board, ("GameWindow.imb", 9_999), (0, 0), None));
    assert!(!skin.image(&mut frame, &board, ("NoSuch.imb", 0), (0, 0), None));
    assert_ne!(skin.images("Game", 2012), skin.images("Game", 2013));
    assert_ne!(skin.help("Game", 2012), skin.help("Game", 2013));
    // The help's lettering is the installation's, narrower than the plain
    // dots.
    let words = "Click to place this building here.";
    let plain = Skin::plain().width(&board, Face::Body, words);
    assert!((150..plain).contains(&skin.width(&board, Face::Body, words)));
}

/// A capture of the gallery as `width`, `height` and RGB rows, read with
/// the workspace's own tools: the gallery is PNG, which the workspace does
/// not decode, so the test takes a raw `.ppm` beside it made on request.
fn capture(name: &str) -> Option<(usize, usize, Vec<u8>)> {
    let dir = std::env::var_os("RT3_UI_CAPTURES_PPM")?;
    let bytes = std::fs::read(Path::new(&dir).join(format!("{name}.ppm"))).ok()?;
    let mut fields = bytes.splitn(4, |byte| byte.is_ascii_whitespace());
    assert_eq!(fields.next(), Some(&b"P6"[..]));
    let mut number = || {
        std::str::from_utf8(fields.next().unwrap())
            .unwrap()
            .parse::<usize>()
            .unwrap()
    };
    let (width, height) = (number(), number());
    let pixels = width * height * 3;
    Some((width, height, bytes[bytes.len() - pixels..].to_vec()))
}

/// The original window at 800 × 600 against the same controls drawn here:
/// each hammer correlates with its own picture in the capture far better
/// than with another's, at the place the layout gives.
#[test]
fn the_hammers_match_the_original_capture() {
    let (Some(skin), Some((width, _, capture))) = (skin(), capture("69-go-west-ready")) else {
        eprintln!("RT3_HOME or RT3_UI_CAPTURES_PPM unset; skipping the capture comparison");
        return;
    };
    // The client area inside the captured desktop window.
    const CLIENT: (usize, usize) = (3, 29);
    let board = Board::of(800, 600);
    let grey = |r: u8, g: u8, b: u8| f64::from(r) + f64::from(g) + f64::from(b);
    let seen = |rect: [i64; 4]| -> Vec<f64> {
        (0..rect[3])
            .flat_map(|row| (0..rect[2]).map(move |col| (row, col)))
            .map(|(row, col)| {
                let x = CLIENT.0 + (rect[0] + col) as usize;
                let y = CLIENT.1 + (rect[1] + row) as usize;
                let at = (y * width + x) * 3;
                grey(capture[at], capture[at + 1], capture[at + 2])
            })
            .collect()
    };
    let drawn = |id: u16, rect: [i64; 4], down: bool| -> Vec<f64> {
        let mut frame = Frame::new(800, 600, [0, 0, 0]);
        assert!(skin.control(&mut frame, &board, ("Game", id), rect, down));
        (0..rect[3])
            .flat_map(|row| (0..rect[2]).map(move |col| (row, col)))
            .map(|(row, col)| {
                let [r, g, b] = frame.pixel((rect[0] + col) as u32, (rect[1] + row) as u32);
                grey(r, g, b)
            })
            .collect()
    };
    let correlation = |a: &[f64], b: &[f64]| {
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let (ma, mb) = (mean(a), mean(b));
        let sum = |f: &dyn Fn(f64, f64) -> f64| {
            a.iter().zip(b).map(|(x, y)| f(x - ma, y - mb)).sum::<f64>()
        };
        sum(&|x, y| x * y) / (sum(&|x, _| x * x) * sum(&|_, y| y * y)).sqrt()
    };
    for (id, ..) in HAMMERS {
        let rect = board.place(skin.rect("Game", id).unwrap());
        let original = seen(rect);
        let scores: Vec<(u16, f64)> = HAMMERS
            .iter()
            .map(|(other, ..)| (*other, correlation(&original, &drawn(*other, rect, false))))
            .collect();
        println!("{id}: {scores:?}");
        let own = scores.iter().find(|(other, _)| *other == id).unwrap().1;
        assert!(own > 0.9, "{id}: {scores:?}");
        for (other, score) in &scores {
            assert!(*other == id || *score < own - 0.2, "{id}: {scores:?}");
        }
    }
}
