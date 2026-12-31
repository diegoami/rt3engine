//! The player says how their company is founded (#764, `docs/evidence/found-a-company-v1.md`):
//! before anything else, with what the original's window offers. Needs the installation
//! (`RT3_HOME`) and skips itself without.

use std::path::PathBuf;

use engine::session::{ChoiceRefusal, FoundingRefusal, Refusal, Session, SessionOrder};
use rt3ctl::session_cmd::new_map_session;

fn begun(map: &str) -> Option<Session> {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the founding of a company");
        return None;
    };
    Some(new_map_session(&home, map, 24, 7, true).expect(map))
}

fn order(own: i64, outside: i64, name: &str, emblem: u8) -> SessionOrder {
    let name = name.to_string();
    SessionOrder::FoundCompany {
        own,
        outside,
        name,
        emblem,
    }
}

/// The numbers are the original's own, from a save of its first minute: $80,000 of $100,000 and
/// $430,000 of the public make $510,000 in 10,000 shares at $51. Of these the founder has 2,000,
/// which cost $102,000.
#[test]
fn a_company_is_founded_with_what_the_player_chooses() {
    let Some(mut session) = begun("British Isles") else {
        return;
    };
    let proposed = session.state_line();
    assert_eq!(session.books().expect("books").cash(), 1_100_000.0);
    assert_eq!(session.company_name(), None);
    let own = session.own_money_to_found_with().expect("it may");
    assert_eq!((own.least, own.most, own.step), (80_000, 100_000, 10_000));
    let refused = |session: &mut Session, order| match session.apply(order) {
        Err(Refusal::Founding(why)) => why,
        other => panic!("{other:?}"),
    };
    for (own, outside) in [
        (70_000, 700_000),
        (110_000, 1_000_000),
        (85_000, 800_000),
        (80_000, 390_000),
        (80_000, 810_000),
        (80_000, 435_000),
    ] {
        let why = refused(&mut session, order(own, outside, "", 0));
        assert_eq!(why, FoundingRefusal::NotOffered { own, outside });
    }
    let why = refused(&mut session, order(80_000, 430_000, "", 36));
    assert_eq!(why, FoundingRefusal::NoSuchEmblem { emblem: 36 });
    assert_eq!(session.state_line(), proposed, "nothing has changed");

    let chosen = order(80_000, 430_000, " Night Mail ", 5);
    session.apply(chosen.clone()).expect("a company");
    let books = session.books().expect("books");
    assert_eq!((books.cash(), books.shares), (510_000.0, 10_000));
    assert_eq!((books.first_share_price, books.share_price), (51.0, 51.0));
    let purse = session.purse().expect("a purse");
    assert_eq!((purse.cash, purse.shares), (-2_000, 2_000));
    assert_eq!(session.company_name(), Some("Night Mail"));
    assert_eq!(session.emblem(), Some(5));
    // It stands now, and is not founded once more.
    assert!(!session.may_found());
    assert_eq!(refused(&mut session, chosen), FoundingRefusal::TooLate);
    session.step_ticks(90);
    let boot = begun("British Isles").expect("the installation");
    let again = Session::replay(boot, session.orders(), session.tick()).expect("replays");
    assert_eq!(again.state_digest(), session.state_digest());

    // Who takes what is proposed has the game as it was, and later there is no choice.
    let mut other = begun("British Isles").expect("the installation");
    other.apply(order(100_000, 1_000_000, "", 0)).expect("so");
    assert_eq!(other.books().expect("books").cash(), 1_100_000.0);
    let mut late = begun("British Isles").expect("the installation");
    assert_eq!(late.state_line(), proposed);
    late.step();
    let why = refused(&mut late, order(80_000, 430_000, "", 0));
    assert_eq!(why, FoundingRefusal::TooLate);
}

/// On every map where the player has no company they can choose, also where the map asks them
/// something first, and with the least there is. Where they have one they cannot.
#[test]
fn a_company_is_founded_on_every_map_without_one() {
    let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
        eprintln!("RT3_HOME unset; skipping the founding of a company");
        return;
    };
    let mut maps: Vec<String> = std::fs::read_dir(home.join("maps"))
        .expect("the maps")
        .map(|one| one.expect("a map").path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "gmp"))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    maps.sort();
    let (mut founded, mut had, mut asked) = (0, Vec::new(), 0);
    for map in maps {
        let Ok(mut session) = new_map_session(&home, &map, 24, 7, true) else {
            continue;
        };
        let Some(own) = session.own_money_to_found_with() else {
            had.push(map);
            continue;
        };
        let outside = rt3_kit::companies::Range::outside(own.least);
        asked += usize::from(session.asked().is_some());
        let before = session.asked().map(|asked| asked.event.id);
        let least = order(own.least, outside.least, "The Least", 1);
        session
            .apply(least)
            .unwrap_or_else(|why| panic!("{map}: {why:?}"));
        let sum = (own.least + outside.least) as f64;
        let cash = session.books().expect("books").cash();
        // By whole shares, and with what the events of the founding give.
        println!("{map}: {} and {} make {cash}", own.least, outside.least);
        assert!(cash > 0.9 * sum, "{map}: {cash} of {sum}");
        // The map's question is open as before.
        assert_eq!(session.asked().map(|asked| asked.event.id), before, "{map}");
        if let Some(event) = before {
            let step = SessionOrder::SetPriority {
                train: 1,
                priority: Default::default(),
            };
            let open = Refusal::Choice(ChoiceRefusal::Open { event });
            assert_eq!(session.apply(step), Err(open), "{map}");
        }
        founded += 1;
    }
    println!("founded on {founded}, {asked} of them ask first; with a company: {had:?}");
    assert!(founded > 25 && !had.is_empty());
}
