//! Undo in the window while a train runs where two points of the track lie on one place
//! (`docs/evidence/several-trains-v1.md`).

mod common;

use client_core::Tool;
use common::*;
use engine::session::{Session, SessionOrder, BUILT_STATION_BASE};
use engine::track::{station_points, BuildTrackPath, Join};
use rt3play::chrome::Control;
use rt3play::{HostKey, Poll};

/// Two branches leave a line over the same first piece, and a train runs over the second to a
/// station on it.
fn railway() -> Session {
    let mut session = session().with_trains().expect("several trains");
    let mut order = |order: SessionOrder| session.apply(order).expect("applied");
    let [west, east] = [[700.0, 1500.0], [2200.0, 1500.0]];
    for at in [west, east] {
        order(SessionOrder::BuildStation { at, heading: 0.0 });
    }
    let [_, from] = station_points(west, 0.0);
    let [to, _] = station_points(east, 0.0);
    let join = |station: usize, point| {
        let station = BUILT_STATION_BASE + station;
        Some(Join::Station { station, point })
    };
    let leaves = [1400.0, 1500.0];
    order(SessionOrder::BuildTrackPath(BuildTrackPath {
        points: vec![from, leaves, to],
        joins: [join(0, 1), join(1, 0)],
    }));
    let off = |along: f64, aside: f64| [leaves[0] + along, leaves[1] + aside];
    for side in [1.0, -1.0] {
        order(SessionOrder::BuildTrackPath(BuildTrackPath {
            points: vec![
                leaves,
                off(46.0, 0.0),
                off(146.0, 30.0 * side),
                off(246.0, 100.0 * side),
                off(346.0, 200.0 * side),
            ],
            joins: [Some(Join::Branch { path: 0 }), None],
        }));
    }
    order(SessionOrder::BuildStationOnTrack {
        path: 2,
        at: off(296.0, -150.0),
        flipped: false,
        size: Default::default(),
    });
    order(SessionOrder::BuyTrain {
        locomotive: "Any".to_string(),
        cars: vec!["Boxcar".to_string()],
    });
    order(SessionOrder::AssignSchedule {
        train: 1,
        stops: vec![BUILT_STATION_BASE, BUILT_STATION_BASE + 2],
        dwell_ticks: 2,
    });
    session
}

fn head(session: &Session) -> [f64; 3] {
    let trains = session.trains();
    trains[0].drawn.expect("drawn").movement.position().1
}

#[test]
fn undo_takes_a_station_back_while_a_train_runs_elsewhere() {
    let mut session = railway();
    while head(&session)[0] < 1450.0 {
        session.step();
    }
    // One that no track leads to, by the key and by the button.
    let stations = session.built_stations().len();
    let aside = SessionOrder::BuildTracksideStation {
        at: [1900.0, 2300.0],
        heading: 0.0,
        size: Default::default(),
    };
    session.apply(aside).expect("a station apart");
    let place = head(&session);
    for by_key in [true, false] {
        let mut window = over(session.clone());
        window.click_control(Control::Start, 50);
        settle(&mut window, 1_000);
        assert_eq!(window.host.session().built_stations().len(), stations + 1);
        if by_key {
            window.poll(&Poll {
                keys: vec![HostKey::Undo],
                ..pointer(None, false, 0.0, 1_100)
            });
        } else {
            window.click_control(Control::Tool(Tool::Track), 1_050);
            window.click_control(Control::Undo, 1_100);
        }
        let now = window.host.session();
        assert_eq!(now.built_stations().len(), stations, "{by_key}");
        assert_eq!(head(now), place, "the train is where it was");
    }
}
