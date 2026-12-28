//! Track that joins another company's (#711, `docs/evidence/shared-track-v1.md`), over the
//! mine and the town of the other train tests and the old line between them, which is another
//! company's here.

mod beside;
mod old_line;
mod ore;

use beside::*;
use engine::money::Deal;
use engine::rivals::Rivals;
use engine::session::{Refusal, Session, SessionOrder};
use engine::standing::Railways;
use engine::track::{shared, BuildTrackPath, Join, Refusal as TrackRefusal, WorldPoint};
use old_line::*;
use ore::*;
use rt3_kit::events::kind::{Action, Belongings, Measure};
use rt3_kit::events::scenario::{
    Comparison, Effect, Operation, ScenarioEvent, Territory, Tested, Trigger,
};
use rt3_kit::money::Bars;

const THEIRS: Join = Join::Another { company: OTHERS };

fn without_joints(events: Vec<ScenarioEvent>) -> Session {
    let railways = Railways {
        others: vec![old_railway()],
        ..Railways::default()
    };
    let rivals = Rivals::new(others(200_000.0)).expect("one is there");
    begun_with((400_000, Bars::default()), Some(rivals), railways, events)
}

fn boot_of_joints(events: Vec<ScenarioEvent>) -> Session {
    without_joints(events)
        .with_shared_track()
        .expect("before any order")
}

/// Track off the old line at `x`, to the south and on to the east.
fn branch(x: f64, join: Option<Join>) -> SessionOrder {
    SessionOrder::BuildTrackPath(BuildTrackPath {
        points: vec![
            [x, Z],
            [x + 100.0, Z + 60.0],
            [x + 200.0, Z + 180.0],
            [x + 200.0, Z + 400.0],
        ],
        joins: [join, None],
    })
}

fn lay(session: &mut Session, order: SessionOrder) {
    let text = order.canonical();
    session
        .apply(order)
        .unwrap_or_else(|no| panic!("{text}: {no:?}"));
}

fn refused(session: &Session, order: SessionOrder) -> TrackRefusal {
    let mut tried = session.clone();
    let Err(Refusal::Track(refusal)) = tried.apply(order) else {
        panic!("it is laid");
    };
    assert_eq!(tried.state_digest(), session.state_digest());
    refusal
}

fn two_branches(events: Vec<ScenarioEvent>) -> (Session, Session) {
    let boot = boot_of_joints(events);
    let mut session = boot.clone();
    lay(&mut session, branch(700.0, Some(THEIRS)));
    lay(&mut session, branch(2_200.0, Some(THEIRS)));
    (boot, session)
}

fn replays(boot: &Session, session: &Session) {
    let again = Session::replay(boot.clone(), session.orders(), session.tick());
    let again = again.expect("it replays");
    assert_eq!(again.state_digest(), session.state_digest());
}

/// Whether the two branches hang together.
fn hang_together(session: &Session) -> bool {
    let own = session.together().own;
    assert_eq!(own.len(), 2, "each is a chain of its own");
    own[0] == own[1]
}

#[test]
fn a_game_without_it_joins_nobodys_track() {
    let session = without_joints(Vec::new());
    assert!(!session.shares_track());
    let others = |refusal| matches!(refusal, TrackRefusal::OthersTrack { .. });
    assert!(others(refused(&session, branch(700.0, None))));
    let mismatch = TrackRefusal::JoinMismatch { end: 0 };
    assert_eq!(refused(&session, branch(700.0, Some(THEIRS))), mismatch);
    let near = shared::joint_near(&session.track_world(), [700.0, Z + 20.0], 50.0);
    assert_eq!(near, None);
    let digest = session.state_digest();
    assert_ne!(boot_of_joints(Vec::new()).state_digest(), digest);
}

#[test]
fn a_branch_off_anothers_line_costs_what_its_track_does() {
    let boot = boot_of_joints(Vec::new());
    let mut session = boot.clone();
    let found = shared::joint_near(&session.track_world(), [700.0, Z + 20.0], 50.0);
    assert_eq!(found, Some(([700.0, Z], THEIRS)));
    let (before, theirs) = (session.player().cash, session.others().to_vec());
    let order = branch(700.0, Some(THEIRS));
    // The same track away from everything, as a first line that joins nothing.
    let SessionOrder::BuildTrackPath(mut alone) = order.clone() else {
        unreachable!("track");
    };
    alone.joins = [None, None];
    alone.points.iter_mut().for_each(|at| at[1] += 300.0);
    let mut elsewhere = boot.clone();
    lay(&mut elsewhere, SessionOrder::BuildTrackPath(alone));
    let price = before - elsewhere.player().cash;
    lay(&mut session, order);
    assert_eq!(before - session.player().cash, price);
    assert!(price > 0.0);
    assert_eq!(session.others(), theirs, "their line is as it was");
    replays(&boot, &session);

    // An undo takes it back, and what had no joint before has none again.
    let network = boot.network().clone();
    lay(&mut session, SessionOrder::RemoveLastBuild);
    assert_eq!(*session.network(), network);
    assert_eq!(session.player().cash, before);
}

#[test]
fn a_joint_is_on_the_line_on_the_ground_and_leaves_it_gently() {
    let session = boot_of_joints(Vec::new());
    let mismatch = TrackRefusal::JoinMismatch { end: 0 };
    let from = |at: WorldPoint, to: WorldPoint, company| {
        SessionOrder::BuildTrackPath(BuildTrackPath {
            points: vec![at, to],
            joins: [Some(Join::Another { company }), None],
        })
    };
    // Beside it; another's than named; on the bridge.
    let beside = from([700.0, Z + 5.0], [900.0, Z + 105.0], OTHERS);
    assert_eq!(refused(&session, beside), mismatch);
    let nobodys = from([700.0, Z], [900.0, Z + 100.0], OTHERS + 1);
    assert_eq!(refused(&session, nobodys), mismatch);
    let bridge = from([1_520.0, Z], [1_720.0, Z + 100.0], OTHERS);
    assert_eq!(refused(&session, bridge), mismatch);
    // Straight off it.
    let across = from([700.0, Z], [700.0, Z + 300.0], OTHERS);
    let sharp = refused(&session, across);
    assert!(
        matches!(sharp, TrackRefusal::TooSharp { vertex: 0, .. }),
        "{sharp:?}"
    );
    // One leads off its end, straight on.
    let mut session = session;
    lay(&mut session, from([WEST, Z], [WEST - 200.0, Z], OTHERS));
}

#[test]
fn two_branches_hang_together_by_the_line_between_them() {
    let (boot, session) = two_branches(Vec::new());
    assert!(hang_together(&session));
    let together = session.together();
    assert_eq!(together.own[0], together.others[0][0]);
    replays(&boot, &session);

    // One that joins nothing of theirs does not hang there.
    let mut session = boot.clone();
    lay(&mut session, branch(700.0, Some(THEIRS)));
    let alone = SessionOrder::BuildTracksideStation {
        at: [900.0, 2_300.0],
        heading: 0.0,
        size: Default::default(),
    };
    lay(&mut session, alone);
    assert!(!hang_together(&session));
}

#[test]
fn a_company_that_is_bought_makes_its_joints_ones_own() {
    let (boot, mut session) = two_branches(Vec::new());
    for _ in 0..10 {
        let price = session.outlook(OTHERS, 1).expect("it can be asked").most;
        let company = OTHERS;
        lay(
            &mut session,
            SessionOrder::Deal(Deal::OfferMerger { company, price }),
        );
        if session.last_vote().expect("a vote").carried {
            break;
        }
        session.step_ticks(YEAR);
    }
    assert!(session.last_vote().expect("a vote").carried);
    let joins: Vec<Join> = session
        .network()
        .joins()
        .iter()
        .flatten()
        .flatten()
        .copied()
        .collect();
    assert!(!joins.contains(&THEIRS));
    let onto = |join: &&Join| matches!(join, Join::Branch { path: 0 });
    assert_eq!(joins.iter().filter(onto).count(), 3, "and the old branch");
    assert_eq!(session.chains().len(), 1);
    replays(&boot, &session);
}

fn on_theirs(trigger: Trigger, action: Action) -> ScenarioEvent {
    let one = Effect {
        operation: Operation::Set,
        ..effect(action, 1)
    };
    let here = asks(Measure::CompanyId, Comparison::Equal, OTHERS as i32);
    ScenarioEvent {
        companies: Tested::Computer,
        ..event(1, trigger, vec![here], vec![one])
    }
}

#[test]
fn a_joint_outlives_the_company() {
    let end = on_theirs(Trigger::MonthBeginning, Action::DeactivateCompany);
    let (boot, mut session) = two_branches(vec![end]);
    session.step_ticks(TPM);
    assert!(only(&session).ended.is_some());
    assert!(hang_together(&session));
    replays(&boot, &session);
}

#[test]
fn a_joint_ends_with_the_track_it_is_on() {
    // All of their track east of the border goes.
    let mut quake = on_theirs(Trigger::MonthBeginning, Action::Destroy(Belongings::Track));
    quake
        .conditions
        .push(asks(Measure::ForceTerritories, Comparison::Equal, 1));
    quake.territory = Territory::One(2);
    let (boot, mut session) = two_branches(vec![quake]);
    let ends = |session: &Session| session.network().all_free_ends().len();
    assert_eq!(ends(&session), 2);
    session.step_ticks(TPM);
    let joins = session.network().joins();
    assert_eq!([joins[0][0], joins[1][0]], [Some(THEIRS), None]);
    assert_eq!(ends(&session), 3, "track can go on from there");
    assert!(!hang_together(&session));
    replays(&boot, &session);
}
