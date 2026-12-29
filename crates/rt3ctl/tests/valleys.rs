//! Bridges over a dry valley where the original built them: two lines laid by hand in vanilla
//! 1.05, *Germantown*, January 1850 (`docs/evidence/building-structures-v1.md`).

use std::path::PathBuf;

use engine::laying::{Laying, Tunnels};
use engine::track::TrackWorld;

const CELL: f64 = 92.0;
const PIECE: f64 = 33.3;

#[test]
fn a_bridge_over_a_valley_lies_where_the_originals_does() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the bridges over a valley of Germantown");
        return;
    };
    let game = rt3ctl::session_cmd::new_map_session(&home, "Germantown", 12, 7, true);
    let game = game.expect("a game");
    // Each line from end to end in cells, its bridge's first and last piece and its deck.
    for (line, pieces, deck) in [
        ([[398.7, 43.2], [410.6, 43.0]], [7.0, 22.0], 515.4),
        ([[398.4, 43.4], [407.2, 35.8]], [6.0, 21.0], 538.1),
    ] {
        let line = line.map(|at| at.map(|cells| cells * CELL));
        let built = |valleys| {
            let laying = Laying {
                valleys,
                ..Laying::default()
            };
            game.track_world_for(laying).valleys(&line)
        };
        assert_eq!(built(Tunnels::Never), []);
        for often in [Tunnels::Average, Tunnels::Common] {
            let found = built(often);
            let [one] = found[..] else {
                panic!("{often:?}: {found:?}");
            };
            assert_eq!([one.from, one.to].map(|at| (at / PIECE).round()), pieces);
            assert!(
                (one.heights[0] - deck).abs() < 3.0,
                "{:?} {deck}",
                one.heights
            );
        }
    }
}
