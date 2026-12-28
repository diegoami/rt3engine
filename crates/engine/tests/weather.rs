//! Bad weather in a game (`docs/evidence/weather-v1.md`): it slows every train, and goes on
//! by the calendar.

mod ore;

use engine::session::{Session, SessionOrder};
use engine::weather::Spell;
use ore::*;

const MONTH: i64 = 40_320;

fn game() -> Session {
    let session = plain().with_freight(opening(400.0)).expect("goods");
    session.with_trains().expect("trains")
}

/// A spell from the start of the game's third month, for so many days.
fn spell(session: &Session, days: i64) -> Spell {
    let begins = session.calendar_minute().expect("a calendar") as i64 + 2 * MONTH;
    let lasts = days * 1_440;
    Spell {
        begins,
        full: begins + lasts * 28 / 100,
        fades: begins + lasts * 72 / 100,
        ends: begins + lasts,
        strength: 255,
    }
}

#[test]
fn the_weather_goes_by_the_calendar_and_comes_out_the_same_again() {
    let boot = game();
    let boot = boot
        .clone()
        .with_weather(Some(spell(&boot, 50)))
        .expect("before any order");
    let mut session = boot.clone();
    let month = u64::from(session.rules().ticks_per_month);
    let strength = |session: &Session| session.weather().expect("it has some").strength();
    assert_eq!(strength(&session), 0);
    session.step_ticks(2 * month);
    assert_eq!(strength(&session), 0);
    // Half way up after a tenth of its days and a little more, and at its full after a third.
    session.step_ticks(month * 7 / 28);
    assert!(
        (120..=135).contains(&strength(&session)),
        "{}",
        strength(&session)
    );
    session.step_ticks(month * 12 / 28);
    assert_eq!(strength(&session), 255);
    assert!(session.weather().expect("some").is_bad());
    let first = *session.weather().expect("some").spell();
    session.step_ticks(2 * month);
    assert_eq!(strength(&session), 0);
    let next = *session.weather().expect("some").spell();
    assert!(next.begins > first.ends + 12 * MONTH, "{next:?}");
    let again = Session::replay(boot, &[], session.tick()).expect("again");
    assert_eq!(again.state_digest(), session.state_digest());
    // Without weather it is another game, and has none.
    let mut without = game();
    without.step_ticks(session.tick());
    assert!(without.weather().is_none());
    assert_ne!(without.state_digest(), session.state_digest());
}

#[test]
fn no_game_gets_weather_once_it_has_begun() {
    let mut session = game();
    session.step_ticks(1);
    assert!(session.with_weather(None).is_none());
    let mut session = game();
    let order = SessionOrder::SetHorizon { months: None };
    session.apply(order).expect("an order");
    assert!(session.with_weather(None).is_none());
}
