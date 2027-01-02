//! Sessions begun from the state of saves of 9801 and 9901 (#454,
//! `docs/evidence/save-formats-v1.md`): what the save says is what the session begins with,
//! it goes on and comes back, and what is not proven is refused with a reason.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use rt3_kit::companies::{Finance, Line};
use rt3_kit::profile::Profile;
use rt3_kit::{calendar, save};
use rt3ctl::profile::Choice;
use rt3ctl::session_cmd::SessionStore;
use serde_json::{json, Value};

const VANILLA: Profile = Profile::Vanilla105;
const CORE: Profile = Profile::Community106;
const FULL: Profile = Profile::Community106Full;

/// The state that the program of the first imports (#566) began `rt3c-bi-line-105.gms` with,
/// at seed 0 and for 24 months.
const FIRST: &str = "9567b4469264c4f576a0d6851eb6fef261930e4ad2327dfe496f066d100ef583";

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn named(variable: &str) -> Option<PathBuf> {
    let path = std::env::var_os(variable).filter(|path| !path.is_empty())?;
    Some(repository().join(path))
}

/// A file of `docs/evidence/original-railway-files-v1.md`, or a start of 1.06 beside the
/// vanilla one.
fn original(name: &str) -> Option<PathBuf> {
    let folder = named("RT3_RAILWAY_FILES")
        .unwrap_or_else(|| repository().join(".cache/research/original-railway-files-2026-12-24"));
    let starts = named("RT3_CONTROL_SAVE_105").map(|start| start.with_file_name(name));
    let found = [Some(folder.join(name)), starts].into_iter().flatten();
    let found = found
        .filter(|path| path.is_file())
        .find_map(|path| path.canonicalize().ok());
    if found.is_none() {
        eprintln!("{name} is not there; skipping what needs it");
    }
    found
}

/// A checkpoint and its log in a folder of their own.
struct Pair {
    dir: PathBuf,
    profile: Profile,
}

impl Drop for Pair {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Pair {
    fn new(tag: &str, profile: Profile) -> Pair {
        let dir = std::env::temp_dir().join(format!("rt3ctl-state-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a folder");
        Pair { dir, profile }
    }

    fn files(&self) -> [PathBuf; 2] {
        ["session.json", "orders.jsonl"].map(|name| self.dir.join(name))
    }

    fn output(&self, args: &[&str]) -> Output {
        let [checkpoint, log] = self.files();
        let mut command = Command::new(env!("CARGO_BIN_EXE_rt3ctl"));
        command.args(["--profile", self.profile.id(), "sim", "session"]);
        command.args(args).arg("--checkpoint").arg(checkpoint);
        command.arg("--log").arg(log).output().expect("rt3ctl runs")
    }

    fn run(&self, args: &[&str]) -> Value {
        let output = self.output(args);
        let said = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(output.status.success(), "{args:?}: {said}");
        let text = String::from_utf8(output.stdout).expect("text");
        serde_json::from_str(text.lines().last().expect("a report")).expect("JSON")
    }

    fn begin(&self, save: &Path) -> Output {
        let save = save.to_str().expect("UTF-8");
        self.output(&["init", "--save", save, "--import-state", "--months", "24"])
    }

    /// Why no session begins from a save.
    fn refusal(&self, save: &Path) -> String {
        let output = self.begin(save);
        assert!(!output.status.success(), "it was taken");
        assert!(self.files().iter().all(|file| !file.exists()));
        String::from_utf8_lossy(&output.stderr).into_owned()
    }

    fn checkpoint(&self) -> Value {
        let text = fs::read(&self.files()[0]).expect("the checkpoint");
        serde_json::from_slice(&text).expect("JSON")
    }

    fn open(&self) -> engine::session::Session {
        let [checkpoint, log] = self.files();
        let home = named(self.profile.root_variable());
        SessionStore::open_as(checkpoint, log, home, Choice::of(self.profile))
            .unwrap_or_else(|refusal| panic!("{refusal}"))
            .session
    }
}

/// Whether the profile's installation is there.
fn installed(profile: Profile) -> bool {
    let there = named(profile.root_variable()).is_some();
    if !there {
        eprintln!("{} unset; skipping {profile}", profile.root_variable());
    }
    there
}

#[test]
fn a_session_begins_with_what_a_save_says() {
    // Its version, the pieces of its railway, and its companies that are no more.
    for (name, profile, version, pieces, gone) in [
        ("rt3c-ec-line-105.gms", VANILLA, 9801, 99, 0),
        ("rt3c-bi-line-105.gms", VANILLA, 9701, 33, 2),
        // One of 1.05 goes on by the rules of 1.06, with either content.
        ("rt3c-bi-line-105.gms", CORE, 9701, 33, 2),
        ("rt3c-bi-line-105.gms", FULL, 9701, 33, 2),
        ("rt3c-bi-1829-106.gms", CORE, 9901, 0, 2),
        ("rt3c-bi-1829-106-full.gms", FULL, 9901, 0, 2),
        ("rt3c-bi-line-106-full.gms", FULL, 9901, 33, 2),
    ] {
        let Some(path) = original(name).filter(|_| installed(profile)) else {
            continue;
        };
        let bytes = fs::read(&path).expect("the save");
        let read = save::inventory(&bytes).expect("it is listed");
        assert_eq!(read.version, version);
        let read = read.save;
        let pair = Pair::new(name, profile);
        let begun = pair.begin(&path);
        assert!(begun.status.success(), "{name}: {begun:?}");
        let session = pair.open();

        // Every cell's price, demand and stock, of every cargo.
        let freight = session.freight().expect("freight");
        let cargoes = freight.map().cargo.len();
        assert!(read.tiles.records.len() > 1_000 && cargoes > 30);
        for (cell, tile) in read.tiles.records.iter().enumerate() {
            for cargo in 0..cargoes {
                let told = format!("{name}: cargo {cargo} in cell {cell}");
                // A save counts cargoes from 1.
                let slot = cargo + 1;
                let price = i32::from(tile.first_u16[slot]) * 16;
                assert_eq!(freight.price(cell, cargo), price, "{told}");
                let demand = f64::from(tile.second_u16[slot]) / 1_024.0;
                assert_eq!(freight.demand(cell, cargo), demand, "{told}");
                let stock = f64::from(tile.values_f32[slot]);
                assert_eq!(freight.stock(cell, cargo), stock, "{told}");
            }
        }
        let standing = freight.standing().count();
        assert_eq!(standing, read.buildings.records.len(), "{name}");
        drop(freight);

        let saved = calendar::read(&bytes).expect("a calendar");
        let date = session.date().expect("a date");
        let when = (u32::from(saved.current.year), saved.current.month);
        assert_eq!(
            (date.year, u32::from(date.month)),
            (when.0, u32::from(when.1))
        );
        assert_eq!(session.level().map(|one| one.number()), Some(1));

        // The company's books, line by line, this year's and what was before.
        let books = session.books().expect("books");
        let of = |record| Finance::read(record).filter(|one| one.active);
        let own = read.companies.records.iter().find_map(of).expect("one");
        let lines = [
            Line::FreightRevenue,
            Line::Fuel,
            Line::TrainMaintenance,
            Line::TrackMaintenance,
            Line::StationMaintenance,
            Line::Overhead,
            Line::Salaries,
            Line::Interest,
            Line::Cash,
            Line::Track,
            Line::Stations,
            Line::Trains,
            Line::Bonds,
        ];
        for line in lines {
            for year in 0..3 {
                let (ours, theirs) = (books.line(line, year), own.line(line, year));
                let near = ours.zip(theirs).is_some_and(|(a, b)| (a - b).abs() < 0.01);
                assert!(
                    near,
                    "{name}: {line:?} {year} years ago: {ours:?} {theirs:?}"
                );
            }
        }
        assert_eq!(books.shares, own.shares);

        let railway = session.track_count(None);
        assert_eq!(railway.pieces, pieces, "{name}");
        assert_eq!(read.track.records.len(), pieces, "{name}");
        assert_eq!(session.trains().len(), read.trains.records.len(), "{name}");
        let others = session.rivals();
        assert_eq!(others.len(), gone, "{name}");
        assert!(others.iter().all(|one| one.ended.is_some()));
    }
}

/// The Class A1 of the save of 9801, which 1.05 writes so for its sake, pulls its train.
#[test]
fn the_train_of_a_save_of_9801_runs() {
    let Some(path) = original("rt3c-ec-line-105.gms").filter(|_| installed(VANILLA)) else {
        return;
    };
    let pair = Pair::new("a1", VANILLA);
    assert!(pair.begin(&path).status.success());
    let mut session = pair.open();
    let train = |session: &engine::session::Session| {
        let trains = session.trains();
        let one = &trains[0];
        (
            one.consist.locomotive.clone(),
            one.drawn.is_some(),
            one.operating.expect("its account"),
        )
    };
    let (locomotive, drawn, before) = train(&session);
    assert!(locomotive.contains("A1"), "{locomotive}");
    assert!(drawn, "it has a way");
    session.step_ticks(180);
    let (_, _, after) = train(&session);
    assert!(
        after.fuel > before.fuel && after.upkeep > before.upkeep,
        "{after:?}"
    );
}

/// A train that the player stopped stays, and one that has broken down stands for the time it has
/// left, or is gone: what the original has at `+0xd8`, `+0xe8` and `+0xec` of a train, written
/// into copies of a save. A game begun before that goes on as if none of it were there.
#[test]
fn what_holds_a_train_of_a_save_holds_it_here() {
    let Some(path) = original("rt3c-bi-line-105.gms").filter(|_| installed(VANILLA)) else {
        return;
    };
    let plain = fs::read(&path).expect("the save");
    let record = &rt3_kit::rail::trains(&plain).expect("trains").records[0].data;
    let at = plain
        .windows(record.len())
        .position(|bytes| bytes == record.as_slice())
        .expect("the train");
    let with = |tag: &str, priority: i32, doing: Option<(i32, f32)>| {
        let mut bytes = plain.clone();
        bytes[at + 0xd8..at + 0xdc].copy_from_slice(&priority.to_le_bytes());
        if let Some((doing, minutes)) = doing {
            bytes[at + 0xe8..at + 0xec].copy_from_slice(&doing.to_le_bytes());
            bytes[at + 0xec..at + 0xf0].copy_from_slice(&minutes.to_le_bytes());
            // One that has run out has no speed, in the three saves at hand with one.
            if doing != 17 {
                bytes[at + 0xcc..at + 0xd0].copy_from_slice(&0_f32.to_le_bytes());
            }
        }
        let pair = Pair::new(&format!("held-{tag}"), VANILLA);
        let save = pair.dir.join("held.gms");
        fs::write(&save, bytes).expect("a copy");
        let begun = pair.begin(&save);
        let said = String::from_utf8_lossy(&begun.stderr).into_owned();
        assert!(begun.status.success(), "{tag}: {said}");
        pair
    };
    let moves = |session: &mut engine::session::Session, ticks: u64| {
        let mut far = 0.0;
        for _ in 0..ticks {
            session.step();
            far += session.trains().iter().map(|one| one.moved).sum::<f64>();
        }
        far
    };
    use engine::session::Priority;
    let plain = with("plain", 2, None);
    assert!(moves(&mut plain.open(), 60) > 0.0);
    let stopped = with("stopped", 0, None);
    let mut session = stopped.open();
    assert_eq!(session.trains()[0].priority, Some(Priority::Stopped));
    assert_eq!(moves(&mut session, 60), 0.0);
    for (number, priority) in [(1, Priority::Low), (3, Priority::High)] {
        let session = with(priority.word(), number, None).open();
        assert_eq!(session.trains()[0].priority, Some(priority));
    }

    // Three days and a half to stand, of 1,440 minutes each.
    let broken = with("broken", 2, Some((11, 5_040.0)));
    let mut session = broken.open();
    let trouble = |session: &engine::session::Session| {
        let trains = session.trains();
        trains[0].haul.expect("what it pulls").trouble
    };
    let begun = trouble(&session).expect("it is broken down");
    assert_eq!(
        (begun.crash, begun.runs_out, begun.stands),
        (false, 0.0, 5_040.0)
    );
    assert_eq!(moves(&mut session, 1), 0.0);
    let mut ticks = 1;
    while trouble(&session).is_some() {
        assert!(ticks < 60, "it stands on");
        assert_eq!(moves(&mut session, 1), 0.0);
        ticks += 1;
    }
    assert!(moves(&mut session, 60) > 0.0, "and goes on");
    // Running out: it stands for its time after that.
    let runs_out = with("runs-out", 2, Some((17, 900.0)));
    let begun = trouble(&runs_out.open()).expect("trouble");
    assert_eq!((begun.runs_out, begun.stands), (900.0, 23_040.0));
    let mut crashed = with("crashed", 2, Some((12, 900.0))).open();
    assert_eq!(crashed.trains().len(), 1);
    crashed.step_ticks(10);
    assert!(crashed.trains().is_empty(), "a crashed train is gone");

    // The first eleven versions of an import took none of it.
    let first = plain.checkpoint()["state_sha256"].clone();
    for pair in [stopped, runs_out] {
        let mut kept = pair.checkpoint();
        assert_ne!(kept["state_sha256"], first);
        assert_eq!(kept["boot"]["save_state"], 12);
        kept["boot"]["save_state"] = json!(11);
        kept["state_sha256"] = first.clone();
        let text = serde_json::to_string_pretty(&kept).expect("JSON") + "\n";
        fs::write(&pair.files()[0], text).expect("written");
        assert_eq!(pair.run(&["resume", "--json"])["state_sha256"], first);
    }
}

/// A train that comes to its stop faster than its company's record allows gets a name, and its
/// passengers pay a fifth more from then on (#764): in a save of *Britain* of 1854 with 32
/// trains, whose record is set low or high in a copy. The two games are one until then.
#[test]
fn a_record_makes_a_train_famous_and_its_passengers_pay_more() {
    use engine::session::{Session, SessionOrder};
    let runs = named("RT3_RIVALS_RUNS")
        .unwrap_or_else(|| repository().join(".cache/research/original-rivals-2026-12-25/saves"));
    let path = runs.join("first-line/b5-1854.gms");
    if !path.is_file() || !installed(VANILLA) {
        eprintln!("first-line/b5-1854.gms is not there; skipping");
        return;
    }
    let plain = fs::read(&path).expect("the save");
    let save = rt3_kit::save::from_bytes_or_why(&plain).expect("a save");
    let place = |record: &[u8]| {
        let mut found = plain.windows(record.len());
        found.position(|bytes| bytes == record).expect("it")
    };
    let standing = rt3_kit::standing::read(&plain).expect("its railways");
    let player = standing.player.expect("a company");
    let mut companies = save.companies.records.iter();
    let own = companies.find(|one| one.data[..4] == player.to_le_bytes());
    let company = place(&own.expect("its record").data);
    let begin = |tag: &str, bytes: &[u8]| {
        let pair = Pair::new(&format!("fame-{tag}"), VANILLA);
        let copy = pair.dir.join("fame.gms");
        fs::write(&copy, bytes).expect("a copy");
        assert!(pair.begin(&copy).status.success());
        pair.open()
    };
    let with = |tag: &str, record: f32| {
        let mut bytes = plain.clone();
        bytes[company + 0x347..company + 0x34b].copy_from_slice(&record.to_le_bytes());
        begin(tag, &bytes)
    };
    let famous = |session: &Session| session.trains().iter().filter(|one| one.famous).count();
    let known = standing.trains.iter().filter(|one| one.owner == player);
    let known = known.filter(|one| one.famous.is_some()).count();
    let (mut low, mut high) = (with("low", 12.0), with("high", 90.0));
    assert_eq!(low.speed_record(), Some(12.0));
    assert_eq!([famous(&low), famous(&high)], [known; 2]);
    let mut ticks = 0;
    while low.fames().is_empty() {
        assert!(ticks < 200, "no record in all that time");
        assert_eq!(low.player().revenue, high.player().revenue);
        low.step();
        high.step();
        ticks += 1;
    }
    let fame = low.fames()[0].clone();
    let train = fame.train;
    assert!(fame.speed > 17.0, "{fame:?}");
    let words = ["Bullet", "Zephyr", "Rocket", "Cannonball", "Flyer"];
    let last = fame.name.rsplit(' ').next().expect("a word");
    assert!(words.contains(&last), "{}", fame.name);
    assert_eq!(low.train_name(train), Some(fame.name.as_str()));
    assert!(high.fames().is_empty() && high.speed_record() == Some(90.0));
    assert_eq!(famous(&high), known);
    // Those who board such a train pay a fifth more, on the same day and way. The first record
    // may be of a train that goes on with mail or freight, so any will do.
    let passengers = |session: &Session, train: usize| {
        let aboard = session.aboard_train(train).into_iter();
        let mut found = aboard.filter(|line| line.cargo == "Passengers");
        found.next().map(|line| (line.loads, line.dollars))
    };
    let mut more = None;
    for _ in 0..500 {
        more = low.fames().iter().find_map(|fame| {
            let one = passengers(&low, fame.train)?;
            let other = passengers(&high, fame.train)?;
            (one.0 == other.0).then_some(one.1 / other.1)
        });
        if more.is_some() {
            break;
        }
        low.step();
        high.step();
    }
    let more = more.expect("somebody boards");
    assert!((more - 1.2).abs() < 1e-3, "{more}");
    // The player may name it anew.
    let name = "Night Mail".to_string();
    low.apply(SessionOrder::NameTrain { train, name })
        .expect("a name");
    assert_eq!(low.train_name(train), Some("Night Mail"));

    // One that is famous in the save is so here, by its name there.
    let one = standing.trains.iter().position(|one| one.owner == player);
    let one = place(&save.trains.records[one.expect("a train")].data);
    let mut bytes = plain.clone();
    bytes[one + 0x1a1] = 1;
    bytes[one + 0x69..one + 0x75].copy_from_slice(b"Bath Flyer|\0");
    let session = begin("named", &bytes);
    let first = session.trains()[0].id;
    assert!(session.trains()[0].famous);
    assert_eq!(session.train_name(first), Some("Bath Flyer"));
}

/// A train that is sent to another of its stops turns where it is, and what it has aboard loses
/// by it (#764). The numbers are the original's own, from saves before and after a click on the
/// arrow (`docs/evidence/send-a-train-v1.md`): of the clothing, 0.98344 is kept, then 0.89493 and
/// 0.81438, and it is worth $12,457.5, nothing where it came from, and $8,256 to Gloucester again.
#[test]
fn a_train_sent_to_another_stop_turns_and_its_load_loses() {
    use engine::session::{HeadRefusal, Refusal, SessionOrder};
    let Some(path) = original("rt3c-bi-line-105.gms").filter(|_| installed(VANILLA)) else {
        return;
    };
    let pair = Pair::new("head-for", VANILLA);
    assert!(pair.begin(&path).status.success());
    let mut session = pair.open();
    let train = session.trains()[0].id;
    let worth = |session: &engine::session::Session| {
        let aboard = session.aboard_train(train);
        assert_eq!((aboard.len(), aboard[0].cargo.as_str()), (1, "Clothing"));
        aboard[0].dollars
    };
    let head = |session: &mut engine::session::Session, stop: usize| {
        session.apply(SessionOrder::HeadFor { train, stop })
    };
    let refused = |why: HeadRefusal| Err(Refusal::Head(why));
    let near = |a: f64, b: f64| assert!((a - b).abs() < 2.0, "{a} and not {b}");
    // It is on its way from Bath to Gloucester.
    assert_eq!(session.bound_for(train), Some(1));
    near(worth(&session), 12_457.5 * 0.983_44);
    assert_eq!(head(&mut session, 1), refused(HeadRefusal::BoundForIt));
    let unknown = HeadRefusal::UnknownStop { stop: 2, count: 2 };
    assert_eq!(head(&mut session, 2), refused(unknown));
    let before = session.trains()[0].drawn.expect("a trip").movement.clone();
    assert!(before.speed > 0.0);

    head(&mut session, 0).expect("back to Bath");
    assert_eq!(session.bound_for(train), Some(0));
    near(worth(&session), 0.0);
    let now = session.trains()[0].drawn.expect("a trip").movement.clone();
    let place = |movement: &engine::movement::Movement| movement.position().1;
    assert_eq!(place(&now), place(&before));
    assert_eq!(now.speed, before.speed, "it keeps its speed");
    head(&mut session, 1).expect("and on to Gloucester");
    near(worth(&session), 8_256.0 * 0.814_38);

    // Back again it brings nothing, and is on its rounds as before.
    head(&mut session, 0).expect("back to Bath");
    let revenue = session.player().revenue;
    let mut ticks = 0;
    while session.bound_for(train) == Some(0) {
        session.step();
        ticks += 1;
        assert!(ticks < 60, "it does not come to Bath");
    }
    assert_eq!(session.player().revenue, revenue);
    let stands = session.trains()[0].trip.expect("a trip").dwelling();
    assert!(stands);
    assert_eq!(head(&mut session, 0), refused(HeadRefusal::StandsThere));
    while session.player().revenue == revenue {
        session.step();
        ticks += 1;
        assert!(ticks < 600, "it brings nothing in all that time");
    }
}

/// Who is dismissed goes on without a company, and the report says so, with what is open to
/// them (#764): in a save of *Crossing the Alps* of 1880, whose map lets them found another, and
/// in one of *Britain* of 1854, whose map does not. Who sees the report alone has enough to go
/// on by: the numbers in it are taken by the order that it names.
#[test]
fn the_report_says_that_there_is_no_company_and_what_is_open() {
    let runs = named("RT3_RIVALS_RUNS")
        .unwrap_or_else(|| repository().join(".cache/research/original-rivals-2026-12-25/saves"));
    for (name, lost) in [("p4-1880", "December 1880"), ("b5-1854", "December 1854")] {
        let path = runs.join(format!("first-line/{name}.gms"));
        if !path.is_file() || !installed(VANILLA) {
            eprintln!("first-line/{name}.gms is not there; skipping");
            continue;
        }
        let pair = Pair::new(&format!("without-{name}"), VANILLA);
        let save = path.canonicalize().expect("the save");
        let save = save.to_str().expect("UTF-8");
        // As `openings.rs` has them, where the original dismissed the player in the same year.
        let begun = [
            "init",
            "--save",
            save,
            "--import-state",
            "--months",
            "24",
            "--seed",
            "7",
        ];
        assert!(pair.output(&begun).status.success());
        let mut report = pair.run(&["resume", "--json"]);
        assert!(report["without_a_company"].is_null(), "it has one");
        for _ in 0..24 {
            if !report["company_lost"].is_null() {
                break;
            }
            report = pair.run(&["step", "--ticks", "30"]);
        }
        assert_eq!(report["company_lost"], lost);
        // The scenario is open: nothing but the company is lost.
        assert_eq!(report["outcome"], "pending");
        let without = &report["without_a_company"];
        assert_eq!(without["since"], lost);
        assert_eq!(without["how"], "dismissed by the shareholders");
        assert_eq!(without["wait"], "the scenario is judged on");
        assert_eq!(without["deal_in_shares"], true);
        let chairs = without["chairs"].as_array().expect("a list");
        let rivals = report["rivals"].as_array().map_or(0, |all| {
            // One that was wound up before the save has no chair to ask for.
            let goes_on =
                |one: &&Value| one["wound_up"].is_null() && one["inactive_at_import"] != true;
            all.iter().filter(goes_on).count()
        });
        assert_eq!(chairs.len(), rivals);
        for chair in chairs {
            let [shares, needed] = ["shares", "needed_to_ask"].map(|name| chair[name].as_i64());
            assert_eq!(needed.unwrap(), (shares.unwrap() + 9) / 10);
            // Nobody has a tenth of one for nothing.
            assert!(chair["not_now"].as_str().unwrap().contains("FewShares"));
        }
        // An order for a company is refused by name.
        let refused = pair.output(&["order", "--order", r#"{"issue-bond":{}}"#]);
        let said = String::from_utf8_lossy(&refused.stderr).into_owned();
        assert!(
            !refused.status.success() && said.contains("NoCompany"),
            "{said}"
        );
        let found = &without["found"];
        if name == "b5-1854" {
            assert_eq!(found, "the map lets nobody found a second company");
            continue;
        }
        let order = json!({found["order"].as_str().unwrap(): {
            "own": found["own"]["most"],
            "outside": found["outside_for_the_most"]["most"],
            "name": "Second Try",
            "emblem": 1,
        }});
        let report = pair.run(&["order", "--order", &order.to_string()]);
        assert!(report["without_a_company"].is_null() && report["company_lost"].is_null());
        assert!(report["cash"].as_f64().is_none_or(|cash| cash > 0.0));
        assert_eq!(pair.open().company_name(), Some("Second Try"));
    }
}

/// One kept game of each kind goes on to the state it came to when it was made.
#[test]
fn kept_games_from_saves_go_on_as_they_were() {
    for (kept, name, profile, community, state) in [
        (
            "session-state-9801",
            "rt3c-ec-line-105.gms",
            VANILLA,
            None,
            "fd53421d113fe4eba3120b626ac6a50c1a64ac5bd596ddee3262048e31d12b5c",
        ),
        (
            "session-state-9901",
            "rt3c-bi-line-106-full.gms",
            FULL,
            Some(5),
            "e7a29668926807594f44b9439ee53bb9fbf0c0a22653b60159ea63184f1e215d",
        ),
    ] {
        let Some(path) = original(name).filter(|_| installed(profile)) else {
            continue;
        };
        let pair = Pair::new(kept, profile);
        let folder = repository().join("tools/fixtures").join(kept);
        let text = fs::read(folder.join("session.json")).expect("the kept game");
        let mut game: Value = serde_json::from_slice(&text).expect("JSON");
        // A checkpoint has its save by the path of the machine it was made on.
        game["boot"]["save"] = json!(path);
        let [checkpoint, log] = pair.files();
        let text = serde_json::to_string_pretty(&game).expect("JSON") + "\n";
        fs::write(checkpoint, text).expect("written");
        fs::copy(folder.join("orders.jsonl"), log).expect("copied");
        assert_eq!(
            pair.run(&["resume", "--json"])["state_sha256"],
            game["state_sha256"]
        );
        let later = pair.run(&["step", "--ticks", "60"]);
        assert_eq!(later["state_sha256"], state, "{kept}");
        let boot = &pair.checkpoint()["boot"];
        assert_eq!(boot, &game["boot"]);
        // By 1.06's own rules where 1.06 made it, and each version is named.
        assert_eq!(
            boot.get("community"),
            community.map(|one| json!(one)).as_ref()
        );
        for name in ["trains", "towns", "money", "rivals", "pull", "events"] {
            assert!(boot[name].is_u64(), "{name}");
        }
    }
}

/// The first imported games named no version but that of the save's state: they are of the
/// versions of then.
#[test]
fn an_import_that_names_no_rules_has_those_of_the_first() {
    let Some(path) = original("rt3c-bi-line-105.gms").filter(|_| installed(VANILLA)) else {
        return;
    };
    let pair = Pair::new("unnamed", VANILLA);
    assert!(pair.begin(&path).status.success());
    let mut kept = pair.checkpoint();
    let boot = kept["boot"].as_object_mut().expect("a boot");
    // Those that changed since are 2 for trains, 1 for bridges, no level and no counts.
    let named = [
        "towns", "money", "rivals", "bridges", "freight", "express", "industry", "market",
        "events", "pull", "standing",
    ];
    boot.insert("towns".to_string(), json!(2));
    boot.insert("money".to_string(), json!(2));
    boot.insert("rivals".to_string(), json!(6));
    boot.insert("trains".to_string(), json!(2));
    boot.insert("events".to_string(), json!(1));
    boot.insert("bridges".to_string(), json!(1));
    boot.insert("freight".to_string(), json!(1));
    boot.insert("save_state".to_string(), json!(1));
    boot.remove("services");
    boot.remove("level");
    assert_eq!(boot.remove("counts"), Some(json!(2)));
    assert_eq!(boot.remove("rules"), Some(json!(11)));
    let write = |kept: &Value| {
        let text = serde_json::to_string_pretty(kept).expect("JSON") + "\n";
        fs::write(&pair.files()[0], text).expect("written");
    };
    // The state of the first program, from its own start of this save.
    kept["state_sha256"] = json!(FIRST);
    write(&kept);
    assert_eq!(pair.run(&["resume", "--json"])["state_sha256"], FIRST);
    let boot = kept["boot"].as_object_mut().expect("a boot");
    for name in named {
        assert!(boot.remove(name).is_some(), "{name}");
    }
    boot.remove("trains");
    write(&kept);
    assert_eq!(pair.run(&["resume", "--json"])["state_sha256"], FIRST);
    // A version of the counts that is not known is refused.
    kept["boot"]["counts"] = json!(3);
    write(&kept);
    assert!(!pair.output(&["resume"]).status.success());
    kept["boot"]
        .as_object_mut()
        .expect("a boot")
        .remove("counts");
    // What only a map's game has is still refused.
    kept["boot"]["rules"] = json!(9);
    write(&kept);
    assert!(!pair.output(&["resume"]).status.success());
}

#[test]
fn a_save_that_is_not_proven_is_refused_with_the_reason() {
    let of_1_06 = original("rt3c-bi-line-106-full.gms");
    if let Some(path) = of_1_06.as_ref().filter(|_| installed(VANILLA)) {
        let said = Pair::new("under-105", VANILLA).refusal(path);
        assert!(said.contains("name a profile of 1.06"), "{said}");
    }
    if let Some(path) = original("rt3c-ec-line-105.gms").filter(|_| installed(FULL)) {
        let said = Pair::new("old-under-106", FULL).refusal(&path);
        assert!(said.contains("a save of 1.05"), "{said}");
    }
    // The full patch has types that the minimal one has not.
    if let Some(path) = original("rt3c-bi-1829-106-full.gms").filter(|_| installed(CORE)) {
        let said = Pair::new("other-content", CORE).refusal(&path);
        assert!(said.contains("does not have"), "{said}");
    }
    let Some(path) = of_1_06.filter(|_| installed(FULL)) else {
        return;
    };
    let whole = fs::read(path).expect("the save");
    let altered = |tag: &str, change: &dyn Fn(&mut Vec<u8>)| {
        let pair = Pair::new(tag, FULL);
        let mut bytes = whole.clone();
        change(&mut bytes);
        let file = pair.dir.join("altered.gms");
        fs::write(&file, bytes).expect("written");
        pair.refusal(&file)
    };
    let locked = altered("locked", &|bytes| bytes[974 + 0x39] = 1);
    assert!(locked.contains("a locked economy"), "{locked}");
    let cut = altered("cut", &|bytes| bytes.truncate(whole.len() / 2));
    assert!(cut.contains("cannot be read"), "{cut}");
    let strange = altered("strange", &|bytes| {
        bytes[..4].copy_from_slice(&9902_u32.to_le_bytes());
    });
    assert!(strange.contains("not a supported"), "{strange}");
}

/// A save of 1.05 under 1.06 is played by 1.06's rules, for a year, and comes back.
#[test]
fn a_save_of_1_05_goes_on_under_1_06() {
    let Some(path) = original("rt3c-bi-line-105.gms").filter(|_| installed(FULL)) else {
        return;
    };
    let pair = Pair::new("year-under-106", FULL);
    assert!(pair.begin(&path).status.success());
    assert_eq!(pair.checkpoint()["boot"]["community"], 5);
    let later = pair.run(&["step", "--ticks", "360"]);
    assert_eq!(
        pair.run(&["resume", "--json"])["state_sha256"],
        later["state_sha256"]
    );
    assert_eq!(pair.open().tick(), 360);
}

/// The Firefly that an event of *Germantown* put on sale has a number in the save, which 1.06
/// leaves as it is and takes for another locomotive: the F3.
#[test]
fn a_locomotive_on_sale_is_another_one_under_1_06() {
    let runs = named("RT3_RIVALS_RUNS")
        .unwrap_or_else(|| repository().join(".cache/research/original-rivals-2026-12-25/saves"));
    let save = runs.join("germantown/g1/month-120.gms");
    if !save.is_file() {
        eprintln!("the saves of germantown/g1 are not there; skipping");
        return;
    }
    let save = save.canonicalize().expect("the save");
    for (profile, sold) in [(VANILLA, "available fireflyl"), (FULL, "available f3l")] {
        if !installed(profile) {
            continue;
        }
        let pair = Pair::new(sold.split(' ').next_back().unwrap(), profile);
        let begun = pair.begin(&save);
        assert!(begun.status.success(), "{begun:?}");
        let sums = pair.open().standing_sums();
        let of_one = sums.iter().filter(|(key, ..)| key.starts_with("available"));
        let of_one: Vec<_> = of_one
            .map(|(key, at, sum)| (key.as_str(), *at, *sum))
            .collect();
        assert_eq!(of_one, [(sold, (1, 1), 1)]);
    }
}

/// Games begun with the first version of the counts go on as their programs played them: the
/// first had no rules of the map, the second had.
#[test]
fn a_game_with_the_first_counts_goes_on_as_it_was() {
    let Some(path) = original("rt3c-bi-line-105.gms").filter(|_| installed(VANILLA)) else {
        return;
    };
    for (rules, first, later) in [
        (
            None,
            "89f4c9e420e51e80e5aec24e10b06975cc222c3080d45c7321ebd2e71f23b97a",
            "47e36f6576fae6118633b8898d3237f149c5d41fac8f8b0b082b45d7aa3964d4",
        ),
        (
            Some(10),
            "54a523f2ce16adae4ffc586c5799c73b948baa72e3d66af2753e001db1cdaa68",
            "a2b563f70a4d26b5b53684d38ebe4271e9858098f86fe6a7fe3da9ae7e5815f0",
        ),
    ] {
        let pair = Pair::new(&format!("counts-1-{}", rules.is_some()), VANILLA);
        assert!(pair.begin(&path).status.success());
        let mut kept = pair.checkpoint();
        assert_ne!(
            kept["state_sha256"], first,
            "a new one has the newest counts"
        );
        let boot = kept["boot"].as_object_mut().expect("a boot");
        for (name, version) in [
            ("bridges", 1),
            ("counts", 1),
            ("events", 3),
            ("freight", 1),
            ("money", 2),
            ("rivals", 7),
            ("save_state", 1),
            ("trains", 4),
        ] {
            boot.insert(name.to_string(), json!(version));
        }
        boot.remove("services");
        match rules {
            Some(version) => boot.insert("rules".to_string(), json!(version)),
            None => boot.remove("rules"),
        };
        kept["state_sha256"] = json!(first);
        let text = serde_json::to_string_pretty(&kept).expect("JSON") + "\n";
        fs::write(&pair.files()[0], text).expect("written");
        let resumed = pair.run(&["resume", "--json"]);
        assert_eq!(resumed["state_sha256"], first);
        let left_out = resumed["save_import"]["not_imported"].to_string();
        assert!(left_out.contains("previous-year town loads"), "{left_out}");
        let stepped = pair.run(&["step", "--ticks", "60"]);
        assert_eq!(stepped["state_sha256"], later, "{rules:?}");
    }
}

/// A save of 1.06 whose events put a locomotive on sale: the *Firefly* is on sale, by the
/// number that 1.06 has for it, and ten months on the events stand as in the original.
#[test]
fn a_locomotive_on_sale_in_a_save_of_1_06_is_that_one() {
    let runs = named("RT3_RIVALS_RUNS")
        .unwrap_or_else(|| repository().join(".cache/research/original-rivals-2026-12-25/saves"));
    let runs = runs.join("germantown/h1");
    let there = runs.is_dir() && installed(FULL);
    if !there {
        eprintln!("the saves of germantown/h1 are not there; skipping");
        return;
    }
    let pair = Pair::new("firefly-of-106", FULL);
    let begun = pair.begin(&runs.join("start.gms"));
    assert!(begun.status.success(), "{begun:?}");
    let mut session = pair.open();
    let sold = |session: &engine::session::Session| session.standing_sums();
    let firefly = [("available fireflyl".to_string(), (1, 1), 1)];
    assert_eq!(sold(&session), firefly);
    session.step_ticks(10 * 30);
    assert_eq!(sold(&session), firefly);
    let later = fs::read(runs.join("month-10.gms")).expect("the save");
    let theirs = rt3_kit::events::progress::read(&later).expect("it reads");
    assert_eq!(theirs.sums.len(), 1);
    let done = format!("done {} {}", theirs.done[0], theirs.done[1]);
    assert!(session.rules_state().canonical().contains(&done), "{done}");
}

/// The beginning of every save at hand names its map and its date, as the whole does.
#[test]
fn the_beginning_of_a_save_is_its_heading() {
    let mut read = 0;
    for name in [
        "rt3c-bi-line-105.gms",
        "rt3c-ec-line-105.gms",
        "rt3c-bi-line-106-full.gms",
        "rt3c-bi-1829-106.gms",
    ] {
        let Some(path) = original(name) else {
            continue;
        };
        let bytes = fs::read(path).expect("the save");
        let heading = save::heading(&bytes[..save::HEADING_BYTES]).expect("a heading");
        let whole = save::inventory(&bytes).expect("a save");
        assert_eq!(heading.version, whole.version);
        assert_eq!(heading.source_map, whole.save.source_map);
        assert_eq!(heading.date, calendar::read(&bytes).unwrap().current);
        assert_eq!(save::heading(&bytes[..4_000]), None);
        read += 1;
    }
    eprintln!("{read} headings");
}

/// A game whose save lies beside its checkpoint moves with its folder. One whose save lies
/// elsewhere keeps the whole path, as ever.
#[test]
fn a_game_moves_with_the_save_beside_it() {
    let Some(path) = original("rt3c-bi-line-105.gms").filter(|_| installed(VANILLA)) else {
        return;
    };
    let away = Pair::new("save-elsewhere", VANILLA);
    assert!(away.begin(&path).status.success());
    assert_eq!(away.checkpoint()["boot"]["save"], json!(path));

    let pair = Pair::new("save-beside", VANILLA);
    let beside = pair.dir.join("game-001.gms");
    fs::copy(&path, &beside).expect("copied");
    assert!(pair.begin(&beside).status.success());
    assert_eq!(pair.checkpoint()["boot"]["save"], "game-001.gms");
    assert_eq!(
        pair.checkpoint()["state_sha256"],
        away.checkpoint()["state_sha256"]
    );
    let later = pair.run(&["step", "--ticks", "3"]);
    let moved = Pair::new("save-moved", VANILLA);
    for file in ["session.json", "orders.jsonl", "game-001.gms"] {
        fs::rename(pair.dir.join(file), moved.dir.join(file)).expect("moved");
    }
    assert_eq!(
        moved.run(&["resume", "--json"])["state_sha256"],
        later["state_sha256"]
    );
    // The name leads nowhere else.
    for name in ["../game-001.gms", "folder/game-001.gms", ".."] {
        let mut kept = moved.checkpoint();
        kept["boot"]["save"] = json!(name);
        let text = serde_json::to_string_pretty(&kept).expect("JSON") + "\n";
        fs::write(&moved.files()[0], text).expect("written");
        assert!(!moved.output(&["resume"]).status.success(), "{name}");
    }
}
