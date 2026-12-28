//! What a city pays to the first railroad that connects it (`city_bonus` 1,
//! `docs/evidence/city-bonus-v1.md`). Needs `RT3_HOME`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use engine::session::{CityNews, CityOffers, Session, SessionOrder, StationSize, Voice};
use engine::track::{distance, WorldPoint};
use rt3_kit::companies::Line;
use rt3ctl::session_cmd::{new_map_session, new_map_session_but_for};

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the bonus of cities");
    }
    home
}

fn told(session: &Session) -> Vec<(u32, u8, CityNews)> {
    let said = session.news().iter();
    said.filter_map(|one| match one.voice {
        Voice::City(news) => Some((one.date.year, one.date.month, news)),
        _ => None,
    })
    .collect()
}

/// Goes on for so many years, and answers whatever the map asks.
fn years(session: &mut Session, years: u32) {
    let end = session.month() + 12 * years;
    while session.month() < end && !session.finished() {
        if let Some(event) = session.asked().map(|asked| asked.event.id) {
            let order = SessionOrder::AnswerChoice { event, answer: 1 };
            session.apply(order).expect("an answer");
        }
        session.step();
    }
}

#[test]
fn cities_offer_as_often_and_as_much_as_in_the_original() {
    let Some(home) = home() else { return };
    let mut all = Vec::new();
    for seed in 1..=12 {
        let mut session = new_map_session(&home, "Ireland", 6_000, seed, true).expect("a game");
        years(&mut session, 20);
        let offers = told(&session);
        let mut cities = BTreeSet::new();
        for (year, month, news) in &offers {
            let CityNews::Offers { city, sum } = *news else {
                continue;
            };
            assert!(cities.insert(city), "a city offers once");
            assert!(sum % 100_000 == 0 && (100_000..=600_000).contains(&sum));
            // It is said as the next month has begun, or as the old one ends.
            assert!((*year, *month) > (1865, 6), "{year} {month}");
            all.push((*year, *month));
        }
        if seed == 1 {
            let again = new_map_session(&home, "Ireland", 6_000, seed, true).expect("a game");
            let again = Session::replay(again, session.orders(), session.tick()).expect("again");
            assert_eq!(again.state_digest(), session.state_digest());
        }
    }
    // By the rule 2.9 are to be expected in these twenty years, 35 in twelve games.
    assert!(
        (20..=54).contains(&all.len()),
        "{} offers: {all:?}",
        all.len()
    );
    let months: BTreeSet<u8> = all.iter().map(|(_, month)| *month).collect();
    println!("{} offers in months {months:?}", all.len());
}

#[test]
fn a_game_begun_without_it_offers_nothing() {
    let Some(home) = home() else { return };
    let mut session =
        new_map_session_but_for(&home, "Ireland", (12, 1), "city_bonus").expect("a game");
    assert!(!session.has_city_bonus());
    years(&mut session, 1);
    assert!(told(&session).is_empty());
}

/// A station that serves a city, as near to it as one can stand.
fn station_at(session: &mut Session, city: &str, at: WorldPoint) -> Option<usize> {
    for ring in 1..12 {
        for step in 0..16 {
            let angle = f64::from(step) * std::f64::consts::TAU / 16.0;
            let away = f64::from(ring) * 60.0;
            let order = SessionOrder::BuildTracksideStation {
                at: [at[0] + angle.cos() * away, at[1] + angle.sin() * away],
                heading: 0.0,
                size: StationSize::Large,
            };
            if session.apply(order).is_ok() {
                let built = session.built_stations().last().expect("just built");
                if built.serves.iter().any(|served| served == city) {
                    return Some(built.id);
                }
                session
                    .apply(SessionOrder::RemoveLastBuild)
                    .expect("undone");
            }
        }
    }
    None
}

#[test]
fn the_player_is_paid_once_when_the_city_is_joined_to_another() {
    let Some(home) = home() else { return };
    let begun = new_map_session(&home, "Ireland", 24, 1, true).expect("a game");
    let places = begun.places().to_vec();
    // Two cities near each other, of which the first offers $300,000.
    let mut pairs: Vec<(usize, usize)> = (0..places.len())
        .flat_map(|a| (0..places.len()).map(move |b| (a, b)))
        .filter(|(a, b)| (900.0..2_000.0).contains(&distance(places[*a].at, places[*b].at)))
        .collect();
    pairs.truncate(40);
    let laid = pairs.into_iter().find_map(|(a, b)| {
        let offers = CityOffers {
            open: vec![(a, 300_000)],
            paid: Vec::new(),
        };
        let mut session = begun.clone().with_city_bonus(offers)?;
        let first = station_at(&mut session, &places[a].name, places[a].at)?;
        // A station alone is not enough, and the player is told so once.
        let cash = session.player().cash;
        session.step_ticks(3);
        assert_eq!(session.player().cash, cash);
        let news = told(&session);
        assert_eq!(news.len(), 1, "{news:?}");
        assert!(matches!(news[0].2, CityNews::NotYet { city, sum: 300_000 } if city == a));
        let second = station_at(&mut session, &places[b].name, places[b].at)?;
        let way = session
            .way_between(first, second, Default::default())
            .ok()?;
        session.apply(SessionOrder::BuildTrackPath(way)).ok()?;
        Some((session, a))
    });
    let (mut session, city) = laid.expect("a line between two cities");
    let cash = session.player().cash;
    session.step_ticks(1);
    assert_eq!(session.player().cash, cash + 300_000.0);
    let line = |session: &Session| session.books().expect("books").line(Line::MiscRevenue, 0);
    assert_eq!(line(&session), Some(300_000.0));
    assert_eq!(session.city_offers().count(), 0);
    let paid = CityNews::Paid {
        city,
        sum: 300_000,
        company: None,
    };
    assert_eq!(told(&session).last().map(|one| one.2), Some(paid));
    session.step_ticks(60);
    assert_eq!(line(&session), Some(300_000.0), "it pays once");
}

/// *Germantown* has four other companies, which lay their first lines in its first years: each
/// that joins a city that offers something is paid as the player would be.
#[test]
fn another_company_is_paid_too() {
    let Some(home) = home() else { return };
    let begun = new_map_session(&home, "Germantown", 120, 1, true).expect("a game");
    let open = (0..begun.places().len()).map(|city| (city, 100_000));
    let offers = CityOffers {
        open: open.collect(),
        paid: Vec::new(),
    };
    let mut session = begun.with_city_bonus(offers).expect("a boot input");
    years(&mut session, 4);
    let news = told(&session);
    let paid: Vec<u32> = (news.iter())
        .filter_map(|(_, _, news)| match news {
            CityNews::Paid { company, .. } => Some(company.expect("not the player")),
            _ => None,
        })
        .collect();
    assert!(paid.len() >= 2, "a line joins two cities: {news:?}");
    for one in session.rivals() {
        let times = paid.iter().filter(|company| **company == one.id).count();
        let sum = (0..5).filter_map(|year| one.books.line(Line::MiscRevenue, year));
        assert_eq!(sum.sum::<f64>(), times as f64 * 100_000.0, "{}", one.name);
    }
}
