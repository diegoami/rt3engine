//! The year a scenario is decided in is one the window shows a person, on every map whose
//! best medal names none, and so is the one it is lost in. It needs `RT3_HOME` and skips without.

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

/// A map says so in different ways: from a year on, in one year, so many years after the start,
/// or either of that and something else.
#[test]
fn the_year_a_scenario_is_lost_in_is_told_wherever_its_map_names_one() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping");
        return;
    };
    let maps = [
        ("Go West!", 1866),
        ("Eastern Canada", 1918),
        // "In that year", which was not told before.
        ("Orient Express", 1914),
        ("Britain", 1866),
        ("British Isles", 1855),
        // Or without a company.
        ("Italy", 1971),
        ("Rhodes Unfinished", 1933),
        ("Dutchlantis", 2051),
        ("Central Pacific", 1876),
        ("California Island", 2081),
        ("Poland", 2019),
        // By year and month.
        ("Greenland Growing", 2053),
    ];
    for (map, year) in maps {
        let session = new_map_session(&home, map, 1_200, 7, true).expect("a new game");
        assert_eq!(goal(&session).expect("a goal").lost, Some(year), "{map}");
    }
    // These ask for something else beside the year.
    for map in ["Germany", "Mexico", "Southern Pacific", "Alternate USA"] {
        let session = new_map_session(&home, map, 1_200, 7, true).expect("a new game");
        assert_eq!(goal(&session).expect("a goal").lost, None, "{map}");
    }
}
