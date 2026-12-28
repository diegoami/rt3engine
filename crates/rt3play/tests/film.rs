//! A kept game is filmed: played again from its first order in the window's picture, and
//! only read. It needs `RT3_HOME` and skips without.

use std::fs;
use std::path::PathBuf;

use rt3play::film::{film, Film, RATE};

struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_film_shows_a_kept_game_to_its_end_and_leaves_it_as_it_is() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping");
        return;
    };
    let folder = Temp(std::env::temp_dir().join(format!("rt3play-film-{}", std::process::id())));
    fs::create_dir_all(&folder.0).expect("a folder");
    let pair = [
        (
            "checkpoint.json",
            &include_bytes!("../../../tools/fixtures/session-bridges-1/checkpoint.json")[..],
        ),
        (
            "orders.jsonl",
            &include_bytes!("../../../tools/fixtures/session-bridges-1/orders.jsonl")[..],
        ),
    ];
    let [checkpoint, log] = pair.map(|(name, bytes)| {
        let path = folder.0.join(name);
        fs::write(&path, bytes).expect("written");
        path
    });
    let what = |months| Film {
        checkpoint: checkpoint.clone(),
        log: log.clone(),
        path: Some(home.clone()),
        profile: None,
        width: 640,
        height: 480,
        ticks: 30,
        months,
        renderer: rt3play::drawing::Renderer::Cpu,
        bare: false,
    };
    let mut sizes = Vec::new();
    let mut last = Vec::new();
    // It is refused where it does not end in the state that was kept.
    let filmed = film(what(None), &mut |frame| {
        sizes.push((frame.width, frame.height));
        last.clone_from(&frame.rgba);
        Ok(())
    })
    .expect("a film");
    assert_eq!(filmed.frames as usize, sizes.len());
    assert!(sizes.iter().all(|size| *size == (640, 480)));
    assert_eq!(filmed.orders, 4);
    // Two seconds of the map, some for the line and for the train, and the end.
    assert!(
        (10 * RATE..25 * RATE).contains(&filmed.frames),
        "{filmed:?}"
    );
    assert_eq!(last.len(), 640 * 480 * 4);

    for (path, (_, bytes)) in [&checkpoint, &log].into_iter().zip(pair) {
        assert_eq!(fs::read(path).expect("it"), bytes);
    }
    assert_eq!(
        fs::read_dir(&folder.0).expect("it").count(),
        2,
        "no lock is left"
    );

    let first = film(what(Some(1)), &mut |_| Ok(())).expect("a film");
    assert!(first.frames <= filmed.frames, "{first:?}");

    let stopped = film(what(None), &mut |_| Err("full".to_string()));
    assert_eq!(stopped, Err("full".to_string()));
}
