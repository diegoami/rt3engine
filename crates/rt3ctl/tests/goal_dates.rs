//! The year a scenario is decided in is one the window shows a person, on every map whose
//! best medal names none. It needs `RT3_HOME` and skips without.

use std::path::PathBuf;

use rt3ctl::goal::goal;
use rt3ctl::session_cmd::new_map_session;

#[test]
fn where_the_best_medal_names_no_year_the_year_taken_is_shown_with_another() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping");
        return;
    };
    // The best medal names no year, and the scenario does not end thirty years after its
    // start.
    let maps = [
        ("Italy", 1970),
        ("Crossing the Alps", 1910),
        ("Coast to Coast", 1915),
        ("Chicago to New York", 1930),
        ("Pacific NW", 1956),
        ("South East USA", 1850),
        ("Russia", 1878),
        ("Germany", 1902),
        ("East of Mississippi", 2015),
        ("Mississippi Valley", 1925),
    ];
    for (map, year) in maps {
        let session = new_map_session(&home, map, 1_200, 7, true).expect("a new game");
        let goal = goal(&session).expect("a goal");
        assert_eq!((goal.first_year, goal.last_year), (None, None), "{map}");
        assert_eq!(goal.decided, Some(year), "{map}");
        let year = year.to_string();
        assert!(!goal.medals[0].contains(&year), "{map}: {:?}", goal.medals);
        assert!(
            goal.medals[1..].iter().any(|medal| medal.contains(&year)),
            "{map}: {:?}",
            goal.medals
        );
    }
}
