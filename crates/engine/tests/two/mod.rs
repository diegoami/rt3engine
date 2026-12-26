//! Two companies with a railway each, the player's to the north, for the tests of what events
//! do to property. No one file of tests uses all of it.
#![allow(dead_code)]

use engine::effects::EVENTS_VERSION;
use engine::rivals::Rivals;
use engine::session::Session;
use engine::standing::{Line as Track, Railway, Railways, Train};
use engine::track::WorldPoint;
use rt3_kit::companies::Line;
use rt3_kit::events::kind::{Action, Measure};
use rt3_kit::events::scenario::{Comparison, ScenarioEvent, Territory as Filter, Trigger};
use rt3_kit::money::Bars;

use crate::beside::*;
use crate::old_line::*;

pub const OWN: u32 = 3;
pub const EASTERN: u32 = 2;
/// The other company's line lies so far south of the player's.
pub const SOUTH: f64 = 600.0;

/// An event that does some things, for a company or for nobody, in a land or everywhere.
pub fn on(
    trigger: Trigger,
    actions: &[Action],
    company: Option<u32>,
    land: Option<u32>,
) -> ScenarioEvent {
    // *Always* would ask for each company in turn.
    let mut asked = vec![asks(Measure::CurrentYear, Comparison::Equal, 1_840)];
    asked.extend(company.map(|id| asks(Measure::CompanyId, Comparison::Equal, id as i32)));
    asked.extend(land.map(|_| asks(Measure::ForceTerritories, Comparison::Equal, 1)));
    let actions = actions.iter().map(|action| effect(*action, 1));
    let mut event = event(1, trigger, asked, actions.collect());
    event.territory = land.map_or(Filter::None, Filter::One);
    event
}

pub fn shifted(railway: Railway) -> Railway {
    let down = |[x, z]: WorldPoint| [x, z + SOUTH];
    let lines = railway.lines.iter().take(1).map(|line| {
        let pieces = (0..PIECES).map(|n| {
            engine::standing::Piece::of(
                carrier(WEST + LONG * n as f64),
                engine::standing::Layout::Single,
                false,
            )
        });
        let points: Vec<WorldPoint> = line.points().iter().copied().map(down).collect();
        let heights = vec![14.5; points.len()];
        Track::new(points, heights, pieces.collect(), [None, None]).expect("a line")
    });
    let lines = lines.collect();
    let buildings = railway.buildings.iter().cloned().map(|mut one| {
        one.at = down(one.at);
        one.on = one.on.map(|(line, at)| (line, down(at)));
        one.slot += 10;
        one
    });
    Railway {
        company: OTHERS,
        buildings: buildings.collect(),
        lines,
        ..railway
    }
}

/// Two companies with a line each, the northern one the player's.
pub fn two(trains: [Vec<Train>; 2], version: u32, events: Vec<ScenarioEvent>) -> Session {
    two_of(false, trains, version, events)
}

/// The same, where the map may bar the others from buying, replacing and retiring trains.
pub fn two_of(
    barred: bool,
    trains: [Vec<Train>; 2],
    version: u32,
    events: Vec<ScenarioEvent>,
) -> Session {
    let [own, theirs] = trains;
    let own = Railway {
        company: OWN,
        trains: own,
        ..old_line()
    };
    let theirs = Railway {
        trains: theirs,
        ..shifted(old_line())
    };
    two_with(barred, [own, theirs], version, events)
}

/// The same with railways of one's own making: the player's and the other's.
pub fn two_with(
    barred: bool,
    [own, theirs]: [Railway; 2],
    version: u32,
    events: Vec<ScenarioEvent>,
) -> Session {
    let railways = Railways {
        own: Some(own),
        others: vec![theirs],
        ..Railways::default()
    };
    let mut others = others(200_000.0);
    let bars = &mut others.bars;
    (bars.trains, bars.replacing, bars.retiring) = (barred, barred, barred);
    let rivals = Rivals::new(others).expect("one is there");
    begun_with((100_000, Bars::default()), Some(rivals), railways, events)
        .with_events_of(version)
        .expect("before any order")
}

pub fn game_of(events: Vec<ScenarioEvent>) -> Session {
    let one = || vec![train_to_town(None)];
    two([one(), one()], EVENTS_VERSION, events)
}

/// The books of the player's company and the other's, a line of them.
pub fn lines(session: &Session, line: Line) -> [f64; 2] {
    let own = session.books().expect("books");
    [own, only(session).books].map(|books| books.line(line, 0).unwrap())
}

pub fn pieces(session: &Session) -> [usize; 2] {
    let theirs = session.others()[0].count().pieces;
    [session.standing_count(None).pieces, theirs]
}

pub fn replays(boot: &Session, session: &Session) {
    let again = Session::replay(boot.clone(), session.orders(), session.tick()).expect("replays");
    assert_eq!(again.state_digest(), session.state_digest());
}
