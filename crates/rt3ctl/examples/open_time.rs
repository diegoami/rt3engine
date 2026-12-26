//! Measures how long a kept game takes to open, what the time goes on, and how long
//! an order takes to place in it (#391, `docs/evidence/open-time-v1.md`):
//!
//! ```sh
//! cargo run --release -p rt3play --example play_scenarios -- Germantown --seed 8 --save <dir>
//! cargo run --release -p rt3ctl --example open_time -- <checkpoint> <log> [--parts]
//! ```
//!
//! Without `--parts` it opens the pair as the window does, prints the state's digest,
//! and places orders in a copy of it. With `--parts` it does the same work on one core
//! and times each part: only how they compare is of interest there. The pair is
//! only read. It needs `RT3_HOME`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use engine::session::{Session, SessionOrder};
use rt3ctl::session_cmd::{new_map_session, SessionStore};

/// The ticks of a year.
const A_YEAR: u64 = 12 * 30;
/// How many orders are placed to time one.
const PLACED: u32 = 10;

fn seconds(name: &str, took: Duration) {
    println!("{name:<34} {:>8.2} s", took.as_secs_f64());
}

fn each(name: &str, took: Duration, times: u32) {
    let one = took.as_secs_f64() * 1e3 / f64::from(times.max(1));
    println!("{name:<34} {one:>8.1} ms each of {times}");
}

fn timed<T>(sum: &mut Duration, work: impl FnOnce() -> T) -> T {
    let began = Instant::now();
    let done = work();
    *sum += began.elapsed();
    done
}

fn hex(digest: &[u8; 32]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn open(checkpoint: &Path, log: &Path) -> rt3ctl::session_cmd::Opened {
    SessionStore::open(checkpoint.to_path_buf(), log.to_path_buf(), None)
        .unwrap_or_else(|refusal| panic!("{refusal}"))
}

/// Opens a copy of the pair, so that the orders are placed in no kept game.
fn whole(checkpoint: &Path, log: &Path) {
    let dir = std::env::temp_dir().join(format!("rt3-open-time-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory for the copy");
    let copy = |file: &Path| -> PathBuf {
        let to = dir.join(file.file_name().expect("a file"));
        std::fs::copy(file, &to).expect("a copy");
        to
    };
    let (checkpoint, log) = (copy(checkpoint), copy(log));
    let mut opening = Duration::ZERO;
    let mut opened = timed(&mut opening, || open(&checkpoint, &log));
    seconds("open", opening);
    println!("orders {}", opened.session.orders().len());
    println!("state_sha256 {}", hex(&opened.session.state_digest()));

    // As the window places one: the checkpoint at the order's tick, the order on a
    // copy of the session, its line and the checkpoint.
    let mut placing = Duration::ZERO;
    let horizon = opened.session.horizon_months().unwrap_or(1_200);
    for more in 1..=PLACED {
        opened.session.step();
        let order = SessionOrder::SetHorizon {
            months: Some(horizon + more),
        };
        let store = &mut opened.store;
        let session = &opened.session;
        let next = timed(&mut placing, || {
            store.save(session).expect("saved");
            let mut next = session.clone();
            next.apply(order.clone()).expect("applied");
            store.commit(&next, &order).expect("kept");
            next
        });
        opened.session = next;
    }
    each("an order in the window", placing, PLACED);
    drop(opened);
    std::fs::remove_dir_all(&dir).ok();
}

/// The map and the seed the checkpoint names.
fn begun(checkpoint: &Path) -> Session {
    let text = std::fs::read_to_string(checkpoint).expect("the checkpoint");
    let value: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    let boot = &value["boot"];
    let root = PathBuf::from(std::env::var_os("RT3_HOME").expect("RT3_HOME"));
    let number = |name: &str| boot[name].as_u64().expect("a number");
    new_map_session(
        &root,
        boot["map"].as_str().expect("a game of a map"),
        number("months") as u32,
        number("seed"),
        true,
    )
    .expect("the map's game")
}

fn parts(checkpoint: &Path, log: &Path) {
    let opened = open(checkpoint, log).session;
    let (orders, end) = (opened.orders().to_vec(), opened.tick());
    drop(opened);
    let [mut boot, mut step, mut apply, mut copy, mut hash] = [Duration::ZERO; 5];
    let mut session = timed(&mut boot, || begun(checkpoint));
    let count = orders.len() as u32;
    let mut years: Vec<(f64, usize, usize)> = Vec::new();
    // A tick at a time where a year ends, so that each has its own time.
    let mut go_on = |session: &mut Session, to: u64, step: &mut Duration| {
        while session.tick() < to {
            let year = (session.tick() / A_YEAR + 1) * A_YEAR;
            let before = *step;
            timed(step, || session.step_ticks(year.min(to) - session.tick()));
            let index = ((session.tick() - 1) / A_YEAR) as usize;
            years.resize(years.len().max(index + 1), (0.0, 0, 0));
            let others = session.rivals();
            let others = others.iter().map(|one| one.trains.len()).sum();
            let took = years[index].0 + (*step - before).as_secs_f64();
            years[index] = (took, session.trains().len(), others);
        }
    };
    for one in orders {
        go_on(&mut session, one.at_tick, &mut step);
        timed(&mut apply, || session.apply(one.order)).expect("applied");
        let state = timed(&mut copy, || session.unhashed_state());
        timed(&mut hash, || state.digest());
    }
    go_on(&mut session, end, &mut step);
    seconds("boot", boot);
    seconds("ticks", step);
    seconds("orders", apply);
    seconds("the state copied for its digest", copy);
    seconds("the digests", hash);
    each("a digest", copy + hash, count);
    println!("year: seconds of ticks, own trains, others' trains");
    for (year, (took, own, others)) in years.iter().enumerate() {
        println!("{:>4}: {took:>6.2} {own:>4} {others:>4}", year + 1);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [checkpoint, log] => whole(Path::new(checkpoint), Path::new(log)),
        [checkpoint, log, "--parts"] => parts(Path::new(checkpoint), Path::new(log)),
        _ => {
            eprintln!("usage: open_time <checkpoint> <log> [--parts]");
            std::process::exit(2);
        }
    }
}
