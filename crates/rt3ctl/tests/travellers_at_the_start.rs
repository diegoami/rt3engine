//! Those who wait as a game begins (`freight` 4, `docs/evidence/express-v1.md`): on a map with
//! a railway as many as its track sends out, and from a save those of the save. Needs
//! `RT3_HOME`, and the saves theirs.

use std::path::PathBuf;

use engine::session::Session;
use rt3ctl::session_cmd::{new_imported_save_session, new_map_session};

fn named(variable: &str) -> Option<PathBuf> {
    let path = std::env::var_os(variable).filter(|path| !path.is_empty());
    let path = path.map(|path| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path)
    });
    let path = path.filter(|path| path.exists());
    if path.is_none() {
        eprintln!("{variable} unset; skipping who waits as its game begins");
    }
    path
}

fn waiting(session: &Session) -> usize {
    session.freight().expect("freight").parties().len()
}

/// The original has 4,347 on *Poland*, with 1,666 pieces of track, and 1,590 on *Japan
/// Trembles*. With the years before the game run as if they had none it was half of that.
#[test]
fn a_map_with_a_railway_has_as_many_as_its_track_sends_out() {
    let Some(home) = named("RT3_HOME") else {
        return;
    };
    for (map, theirs) in [("Poland", 4_347.0), ("Japan Trembles", 1_590.0)] {
        let session = new_map_session(&home, map, 24, 7, true).expect("a game");
        let part = waiting(&session) as f64 / theirs;
        assert!((0.9..1.1).contains(&part), "{map}: {part:.2}");
        // Its stations are the session's own alone.
        let own: Vec<usize> = session.built_stations().iter().map(|one| one.id).collect();
        let freight = session.freight().expect("freight");
        assert!(own.iter().all(|id| freight.stop_cell(*id).is_some()));
    }
}

#[test]
fn a_game_from_a_save_has_those_who_wait_in_it() {
    let Some(home) = named("RT3_HOME") else {
        return;
    };
    for variable in ["RT3_MISMATCH_SAVE", "RT3_TRACK_SAVE"] {
        let Some(save) = named(variable) else {
            continue;
        };
        let bytes = std::fs::read(&save).expect("the save");
        let groups = rt3_kit::express::read(&bytes).expect("its groups");
        let theirs: Vec<_> = groups.iter().filter(|one| one.train == 0).collect();
        assert!(theirs.len() > 100, "{variable}: {}", theirs.len());
        let session = new_imported_save_session(&home, &save, 24, 1).expect("a game");
        assert_eq!(waiting(&session), theirs.len(), "{variable}");
        let freight = session.freight().expect("freight");
        for (one, group) in freight.parties().iter().zip(&theirs) {
            let same = (usize::from(group.kind), group.used, group.value);
            assert_eq!((one.kind, one.used, one.value), same);
            assert_eq!(i16::from(one.patience), i16::from(group.patience));
        }
    }
}
