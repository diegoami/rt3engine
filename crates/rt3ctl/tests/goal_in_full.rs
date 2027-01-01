//! What a map asks for is told in full (#754, `docs/evidence/goals-in-full-v1.md`): the standing
//! with countries that each year moves, and every way in which a map is lost. Needs `RT3_HOME`.

use std::path::PathBuf;

use engine::session::{Session, SessionOrder};
use rt3ctl::goal::{goal, goal_to_play, What};
use rt3ctl::session_cmd::new_map_session;

fn begin(map: &str) -> Option<Session> {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping what {map} asks for");
        return None;
    };
    Some(new_map_session(&home, map, 1_200, 7, true).expect("a game"))
}

#[test]
fn a_standing_with_nine_countries_is_told_year_by_year() {
    let Some(mut session) = begin("Alternate USA") else {
        return;
    };
    let told = goal(&session).expect("a goal");
    assert_eq!(
        told.medals,
        ["Gold from 1950, 10 points with each of 9 countries at once"]
    );
    let hint = told.unjudged.expect("how it is counted");
    assert!(hint.starts_with(
        "Loads count anew each year: enough of them add a point with a country, too few take one."
    ));
    let relations = told.relations.expect("a standing");
    assert_eq!((relations.points, relations.countries), (10, 9));
    assert_eq!((relations.partners.len(), relations.there()), (9, 0));
    assert_eq!((told.steps.len(), told.wants.len()), (9, 9));
    // Each country in words: what a year gives and what it takes.
    let year = |name: &str| -> Vec<String> {
        let mut all = relations.partners.iter();
        let one = all.find(|one| one.name == name).expect("a country");
        let told = one.yearly.iter().map(|yearly| {
            let needs = yearly.needs.iter().map(|need| match need.less {
                true => format!("less than {}", need.words),
                false => need.words.clone(),
            });
            let needs: Vec<String> = needs.collect();
            format!(
                "{:+} {:?} {}",
                yearly.points,
                yearly.years,
                needs.join(" and ")
            )
        });
        told.collect()
    };
    assert_eq!(
        year("Republic of Arizona"),
        [
            "+1 [None, None] 20 loads of milk to Republic of Arizona",
            "+1 [Some(1937), Some(1944)] 35 loads of milk to Republic of Arizona",
            "-1 [None, None] less than 5 loads of milk to Republic of Arizona",
        ]
    );
    assert_eq!(
        year("Pacifica")[0],
        "+1 [None, None] 20 loads of livestock to Pacifica and 20 loads of logs from Pacifica"
    );
    assert_eq!(
        year("Louisiana")[1],
        "-1 [None, None] less than 1 load of corn to Louisiana"
    );
    assert_eq!(
        year("New England"),
        [
            "+1 [None, None] $5,000 worth of goods to New England",
            "-1 [None, None] less than $1,000 worth of goods to New England",
        ]
    );
    // Who plays by the goal has the loads.
    let played = goal_to_play(&session).expect("a goal").wants;
    let loads = played
        .iter()
        .filter(|want| matches!(want.what, What::Loads { .. }));
    assert_eq!(loads.count(), 11);

    // A country counts from when the company may build there: a year without a load then takes a
    // point, and it takes none elsewhere.
    let louisiana = 7;
    let bought = SessionOrder::BuyAccess {
        territory: louisiana,
    };
    session.apply(bought).expect("the right to build there");
    while session.date().expect("a date").year < 1906 {
        session.step_ticks(30);
        if let Some(event) = session.asked().map(|asked| asked.event.id) {
            let answer = SessionOrder::AnswerChoice { event, answer: 1 };
            session.apply(answer).expect("answered");
        }
    }
    let relations = goal(&session)
        .expect("a goal")
        .relations
        .expect("a standing");
    for one in &relations.partners {
        let open = one.territory == louisiana;
        assert_eq!(
            (one.counts, one.points),
            (open, -i64::from(open)),
            "{}",
            one.name
        );
    }
}

/// Every map's losses beside those that the year alone brings, and none without a reason.
#[test]
fn every_way_to_lose_is_told() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping how maps are lost");
        return;
    };
    let mut maps: Vec<String> = std::fs::read_dir(home.join("maps"))
        .expect("the maps")
        .filter_map(|file| {
            let name = file.expect("a map").file_name().into_string().ok()?;
            Some(name.strip_suffix(".gmp")?.to_string())
        })
        .collect();
    maps.sort();
    let mut told = Vec::new();
    for map in &maps {
        let session = new_map_session(&home, map, 1_200, 7, true).expect("a game");
        let losses = goal(&session).expect("a goal").losses.into_iter();
        told.extend(losses.map(|loss| format!("{map}: {}", loss.words)));
    }
    assert_eq!(maps.len(), 41);
    assert_eq!(
        told,
        [
            "California Island: as a year begins, if you run no company",
            "Central Pacific: as a year begins, if no company is left",
            "Dutchlantis: as a year begins, if you run no company",
            "Germany: as 1902 ends, with fewer than 50 towns joined",
            "Italy: as 1948 begins, if you run no company",
            "Mexico: as 1890 ends, without industry profit $7,500K and a line between Mexico City \
             and Chihuahua",
            "Orient Express: from 1881, if you run no company",
            "Poland: as a year begins, if you run no company",
            "Rhodes Unfinished: as a year begins, if no company is left",
            "Southern Pacific: as 1885 begins, without a medal",
            "Southern Pacific: as 1881 begins, without a line between Los Angeles and El Paso",
            "Spanish Mainline: the 6th time that a year from 1881 on begins with less than $150K \
             in cash",
            "Third Republic: from 1876, if you run no company",
        ]
    );
}

/// What else was told too shortly.
#[test]
fn a_medal_says_all_that_it_asks() {
    let Some(session) = begin("Japan Trembles") else {
        return;
    };
    let told = goal(&session).expect("a goal");
    let words = "no more than 5 years from 1967 on ending with a line missing";
    assert!(told.medals[0].contains(words), "{}", told.medals[0]);
    let step = "0 of 5 years with a line missing".to_string();
    assert!(told.steps.contains(&(step, true)), "{:?}", told.steps);
    let told = goal(&begin("Mexico").expect("a game")).expect("a goal");
    assert!(told.medals[0].starts_with("Gold from 1895, industry profit $7,500K by 1890"));
    let told = goal(&begin("Southern Pacific").expect("a game")).expect("a goal");
    assert_eq!(told.medals.len(), 1);
    let hint = told.unjudged.expect("why");
    assert!(hint.contains("Silver and Bronze never come"), "{hint}");
}
