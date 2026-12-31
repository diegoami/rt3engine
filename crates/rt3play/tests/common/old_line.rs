//! A game that starts with a railway, over the shared map: the player's, with a bridge, a
//! tunnel, a tower and two trains, and another company's.

use engine::bridge::BridgeKind;
use engine::session::Session;
use engine::standing::{
    Building, Cargo, Carrier, Layout, Line, Piece, Railway, Railways, Service, Train,
};

use super::{ore, pixel, pointer, session, Window};

pub const Z: f64 = 1_500.0;

fn line(z: f64, of: impl Fn(f64) -> Carrier) -> Line {
    let x = |index: usize| 600.0 + 40.0 * index as f64;
    let kind = |index: usize| Piece::of(of(x(index)), Layout::Double, true);
    Line::new(
        (0..=40).map(|index| [x(index), z]).collect(),
        (0..=40)
            .map(|index| match of(x(index)) {
                Carrier::Built(BridgeKind::Steel) => 54.5,
                _ => 14.5,
            })
            .collect(),
        (0..40).map(kind).collect(),
        [None, None],
    )
    .expect("a line")
}

/// The two towns of the shared map on a line with a bridge and a tunnel, a train between
/// them and another without stops; and another company's line to the south.
pub fn game() -> Session {
    game_over(session())
}

/// The same over a game that has not begun.
pub fn game_over(session: Session) -> Session {
    let of = |x: f64| match x {
        x if (1_280.0..1_360.0).contains(&x) => Carrier::Built(BridgeKind::Steel),
        x if (1_560.0..1_680.0).contains(&x) => Carrier::Built(BridgeKind::Tunnel),
        _ => Carrier::Ground,
    };
    let building = |name: &str, service, x: f64| Building {
        name: name.to_string(),
        service,
        slot: 90,
        at: [x, Z - 50.0],
        heading: 0.0,
        on: Some((0, [x, Z])),
        built: 1_830,
    };
    let train = |stops: Vec<usize>| Train {
        locomotive: "Planet Loco".to_string(),
        cars: 3,
        cargo: vec![Cargo::Any; stops.len()],
        least: vec![0; stops.len()],
        stops,
        next: None,
        bought: 1_836,
        water: 1.0,
        sand: 1.0,
        oil: 1.0,
        at: None,
        paid: 0.0,
        speed: 0.0,
        run: 0.0,
        extras: Vec::new(),
        along: Default::default(),
        goods: Vec::new(),
        priority: Default::default(),
        trouble: None,
        famous: None,
        mean: 0.0,
        books: Default::default(),
    };
    let own = Railway {
        company: 1,
        name: "Old Line".to_string(),
        lines: vec![line(Z, of)],
        buildings: vec![
            building("Westville", Service::Station(1), 1_000.0),
            building("Eastburg", Service::Station(0), 1_880.0),
            building("Middle Tower", Service::Tower, 1_480.0),
        ],
        trains: vec![train(vec![0, 1]), train(Vec::new())],
        memories: Vec::new(),
        ..Railway::default()
    };
    let other = Railway {
        company: 2,
        name: "Rival & Sons".to_string(),
        lines: vec![line(Z - 400.0, |_| Carrier::Ground)],
        ..Railway::default()
    };
    session
        .with_freight(ore())
        .and_then(|session| session.with_trains())
        .and_then(|session| session.with_events())
        .and_then(|session| {
            session.with_railways(Railways {
                own: Some(own),
                others: vec![other],
                ..Railways::default()
            })
        })
        .expect("a game with a railway")
}

/// What stands beside the pointer over a place.
pub fn said_at(window: &mut Window, at: [f64; 2], t_ms: u64) -> Vec<String> {
    let spot = pixel(window, at);
    window.poll(&pointer(Some(spot), false, 0.0, t_ms));
    window.host.tool_panel().note
}
