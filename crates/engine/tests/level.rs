//! The four levels of difficulty in a game (#577, `docs/evidence/difficulty-v1.md`): what a
//! person's company and another pay and are paid on each.

mod beside;
mod old_line;
mod ore;

use beside::*;
use engine::level::Level;
use engine::session::Session;
use ore::*;
use rt3_kit::companies::Line;
use rt3_kit::events::kind::{Action, Measure};
use rt3_kit::events::scenario::{Comparison, Tested, Trigger};

fn on(level: Option<Level>) -> Session {
    let session = game(others(100_000.0));
    match level {
        Some(level) => session.with_level(level).expect("a level"),
        None => session,
    }
}

fn near(one: f64, other: f64) {
    assert!((one - other).abs() < 1e-6 * other.abs(), "{one} {other}");
}

fn line(session: &Session, line: Line) -> f64 {
    only(session).books.line(line, 0).expect("this year's")
}

/// How much of a computer's row a company of the map has after some months.
fn leans(months: i32) -> f64 {
    1.0 - 0.8 * 0.92f64.powi(months)
}

#[test]
fn the_player_is_paid_and_pays_by_a_persons_row() {
    let rows = [(1.37, 0.90), (1.13, 1.00), (1.03, 1.05), (0.93, 1.10)];
    let normal = on(Some(Level::Normal)).track_per_unit();
    for (level, (pays, lays)) in Level::ALL.into_iter().zip(rows) {
        let mut session = on(Some(level));
        assert_eq!(session.level(), Some(level));
        assert_eq!(session.freight_pays(), pays);
        // The original drops what is less than a dollar for each piece.
        let track = session.track_per_unit() / normal;
        assert!((track - lays).abs() < 0.01, "{track} for {lays}");
        session.step_ticks(TPM * 3);
        assert_eq!(session.freight_pays(), pays, "a person's stays");
    }
}

/// A company that nobody runs begins a fifth of the way to the computers' row, and goes on
/// by the month, before the month's charges.
#[test]
fn another_company_pays_between_the_rows() {
    // Its books three weeks after the start, and as the month turns.
    let month = |level| {
        let mut session = on(level);
        [21, TPM - 21].map(|ticks| {
            session.step_ticks(ticks);
            let of = |what| line(&session, what);
            [
                Line::TrackMaintenance,
                Line::StationMaintenance,
                Line::TrainMaintenance,
                Line::Fuel,
            ]
            .map(of)
        })
    };
    let before = month(None);
    assert!(before[1].iter().all(|sum| *sum < 0.0), "{before:?}");
    for (level, person, computer) in [
        (Level::Easy, 0.90, 1.00),
        (Level::Normal, 1.00, 1.00),
        (Level::Hard, 1.05, 0.95),
        (Level::Expert, 1.10, 0.90),
    ] {
        let keeps = |months| person + (computer - person) * leans(months);
        let [weeks, [track, stations, trains, fuel]] = month(Some(level));
        near(track, before[1][0] * keeps(1));
        near(stations, before[1][1] * keeps(1));
        // Trains and their fuel by the week: three before the company leans on, and one after.
        for (kind, sum) in [(2, trains), (3, fuel)] {
            near(weeks[kind], before[0][kind] * keeps(0));
            near(
                sum - weeks[kind],
                (before[1][kind] - before[0][kind]) * keeps(1),
            );
        }
    }
}

#[test]
fn another_company_is_paid_between_the_rows() {
    let first = |level| {
        let mut session = on(level);
        while line(&session, Line::FreightRevenue) == 0.0 {
            session.step();
            assert!(session.tick() < 2 * TPM, "within two months");
        }
        line(&session, Line::FreightRevenue)
    };
    // A game without a level gives everybody a person's on *Easy*.
    let before = first(None) / 1.37;
    for (level, person, computer) in [
        (Level::Easy, 1.37, 1.12),
        (Level::Normal, 1.13, 1.19),
        (Level::Hard, 1.03, 1.24),
        (Level::Expert, 0.93, 1.30),
    ] {
        near(first(Some(level)), before * (person * 0.8 + computer * 0.2));
    }
}

#[test]
fn a_map_can_ask_for_the_level() {
    let cash = |level: Option<Level>| {
        let here = asks(Measure::CompanyId, Comparison::Equal, OTHERS as i32);
        let asks = asks(Measure::Difficulty, Comparison::Equal, 3);
        let gives = effect(Action::CompanyCash, 7_000);
        let mut event = event(1, Trigger::MonthEnd, vec![here, asks], vec![gives]);
        event.companies = Tested::Computer;
        let session = begun(Some(others(100_000.0)), old_railway(), vec![event]);
        let mut session = match level {
            Some(level) => session.with_level(level).expect("a level"),
            None => session,
        };
        let before = only(&session).books.cash();
        session.step_ticks(TPM);
        only(&session).books.cash() - before
    };
    let (normal, expert) = (cash(Some(Level::Normal)), cash(Some(Level::Expert)));
    assert_eq!(cash(None), normal, "a game without a level has no answer");
    assert!(expert - normal > 6_000.0, "{expert} {normal}");
}

#[test]
fn a_level_is_chosen_before_a_game_with_costs_begins() {
    let normal = on(Some(Level::Normal));
    assert_ne!(normal.state_digest(), on(None).state_digest());
    assert_ne!(normal.state_digest(), on(Some(Level::Hard)).state_digest());
    assert_eq!(on(None).level(), None);
    assert_eq!(on(None).freight_pays(), 1.37);
    let mut begun = on(None);
    begun.step();
    assert!(begun.with_level(Level::Normal).is_none(), "too late");
    // The same after a restart.
    let mut again = on(Some(Level::Expert));
    let first = again.state_digest();
    again.step_ticks(TPM * 2);
    let later = again.state_digest();
    again.reset();
    assert_eq!(again.state_digest(), first);
    again.step_ticks(TPM * 2);
    assert_eq!(again.state_digest(), later);
}
