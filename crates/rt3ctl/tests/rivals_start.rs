//! Who else is there as a new game begins, and when they found a company, held against the
//! original's own new games of *British Isles* (`docs/evidence/rivals-building-v1.md`, *How a
//! new game seats its players*). Needs `RT3_HOME`.
//!
//! These fail on the engine as it is: a change of rules that is not made yet. They run with
//! `cargo test -p rt3ctl --test rivals_start -- --ignored`.

use std::path::Path;

use engine::session::Session;
use rt3ctl::session_cmd::new_map_session;

fn british_isles(seed: u64) -> Option<Session> {
    let Some(home) = std::env::var_os("RT3_HOME") else {
        eprintln!("RT3_HOME unset; skipping the start of British Isles");
        return None;
    };
    Some(new_map_session(Path::new(&home), "British Isles", 1_200, seed, true).expect("a start"))
}

/// The wait of 45 days at the least is a chairman's own (`+0x1e5`), and the end of a company
/// does not shorten it. Two of the map's are wound up as the game begins; in the original's saves
/// the chairman of one keeps his 62 days.
#[test]
#[ignore = "fails: a chairman whose company is wound up founds another on the sixth day"]
fn nobody_founds_a_company_in_the_first_45_days() {
    for seed in [7, 8, 9] {
        let Some(mut session) = british_isles(seed) else {
            return;
        };
        while session.month() < 1 {
            session.step();
        }
        let names: Vec<&str> = session.rivals().iter().map(|one| one.name).collect();
        assert!(names.is_empty(), "seed {seed}: {names:?} after 28 days");
    }
}

/// A seat that the map calls optional is empty unless the player fills it (`0x004374ba`): in the
/// original's new games of the map its third chairman is not in use.
#[test]
#[ignore = "fails: everybody the map names takes part"]
fn an_optional_chairman_is_not_there() {
    let Some(mut session) = british_isles(7) else {
        return;
    };
    while session.month() < 24 {
        session.step();
        let all = session.rivals();
        let there = all
            .iter()
            .any(|one| one.chairman == Some("Sir John Forrest"));
        assert!(!there, "month {}", session.month());
    }
}
