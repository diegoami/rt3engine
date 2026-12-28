//! Lets the scripted player (`rt3play::player`) play scenarios to their medals
//! (#387, `docs/evidence/scenario-plays-v1.md`):
//!
//! ```sh
//! cargo run --release -p rt3play --example play_scenarios -- \
//!     "Germantown" "Texas Tea" --seed 7,8,9 [--years] [--goods] [--diary] [--json | --csv] [--save <dir>]
//! ```
//!
//! Without a map it plays every scenario the launcher offers with goods. The
//! plays run beside each other. `--locomotive <name>` keeps it to one of the
//! locomotives while that is on sale, `--cars <n>` asks what longer trains would do,
//! `--trains <n>` what fewer trains come to. (`--track <dollars>`, another price of a
//! unit of track, was for games before the original's prices.) `--save` keeps each play as a
//! pair the window opens; keep them private. It needs `RT3_HOME`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use rt3ctl::session_cmd::{run, Action, SessionCommand, SessionStore};
use rt3play::launch::OFFERS;
use rt3play::player::{play, Play, Style};

struct Asked {
    maps: Vec<String>,
    seeds: Vec<u64>,
    style: Style,
    years: bool,
    diary: bool,
    goods: bool,
    json: bool,
    csv: bool,
    save: Option<PathBuf>,
}

fn arguments() -> Result<Asked, String> {
    let mut asked = Asked {
        maps: Vec::new(),
        seeds: vec![7],
        style: Style::default(),
        years: false,
        diary: false,
        goods: false,
        json: false,
        csv: false,
        save: None,
    };
    let mut rest = std::env::args().skip(1);
    while let Some(arg) = rest.next() {
        let mut value = || rest.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--seed" => {
                let seeds: Result<_, _> = value()?.split(',').map(str::parse).collect();
                asked.seeds = seeds.map_err(|error| format!("--seed: {error}"))?;
            }
            "--locomotive" => asked.style.locomotive = Some(value()?),
            "--cars" => {
                let cars = value()?
                    .parse()
                    .map_err(|error| format!("--cars: {error}"))?;
                asked.style.cars = Some(cars);
            }
            "--trains" => {
                let trains = value()?
                    .parse()
                    .map_err(|error| format!("--trains: {error}"))?;
                asked.style.trains = Some(trains);
            }
            "--track" => {
                let track = value()?
                    .parse()
                    .map_err(|error| format!("--track: {error}"))?;
                asked.style.track = Some(track);
            }
            "--save" => asked.save = Some(PathBuf::from(value()?)),
            "--years" => asked.years = true,
            "--goods" => asked.goods = true,
            "--diary" => asked.diary = true,
            "--json" => asked.json = true,
            "--csv" => asked.csv = true,
            other if other.starts_with("--") => return Err(format!("unknown option {other}")),
            _ => asked.maps.push(arg),
        }
    }
    if asked.maps.is_empty() {
        // The first, *Go West!*, has no goods.
        let maps = OFFERS[1..].iter().map(|offer| offer.map.to_string());
        asked.maps = maps.collect();
    }
    Ok(asked)
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn as_json(play: &Play) -> String {
    let years: Vec<String> = play
        .years
        .iter()
        .map(|year| {
            format!(
                "{{\"year\":{},\"cash\":{:.0},\"book_value\":{:.0},\"trains\":{},\"stations\":{},\
                 \"loads\":{:.1},\"revenue\":{:.0},\"express\":{:.0},\"industry\":{:.0},\"costs\":{:.0},\"built\":{:.0},\
                 \"debt\":{:.0},\"share_price\":{},\"net_worth\":{}}}",
                year.year,
                year.cash,
                year.book_value,
                year.trains,
                year.stations,
                year.loads,
                year.revenue,
                year.express,
                year.industry,
                year.costs,
                year.built,
                year.debt,
                year.share_price,
                year.net_worth
            )
        })
        .collect();
    let steps: Vec<String> = play.steps.iter().map(|(words, _)| quoted(words)).collect();
    format!(
        "{{\"map\":{},\"seed\":{},\"outcome\":{},\"orders\":{},\"steps\":[{}],\"years\":[{}]}}",
        quoted(&play.map),
        play.seed,
        quoted(&play.outcome.describe()),
        play.orders().len(),
        steps.join(","),
        years.join(",")
    )
}

/// A line for each year, in thousands of dollars, and the outcome in the last.
fn as_csv(play: &Play) -> String {
    let thousands = |sum: f64| (sum / 1_000.0).round() as i64;
    let last = play.years.len().saturating_sub(1);
    let line = |(index, year): (usize, &rt3play::player::Year)| {
        let [cash, book, revenue, express, industry, costs, built, debt, worth] = [
            year.cash,
            year.book_value,
            year.revenue,
            year.express,
            year.industry,
            year.costs,
            year.built,
            year.debt,
            year.net_worth as f64,
        ]
        .map(thousands);
        let outcome = play.outcome.describe();
        let outcome = if index == last { outcome.as_str() } else { "" };
        let [all, fast, slow] = year.speeds;
        format!(
            "\"{}\",{},{},{cash},{book},{},{},{:.0},{revenue},{express},{industry},{costs},{built},{debt},{},{worth},{},{all:.1},{fast:.1},{slow:.1},{outcome}\n",
            play.map, play.seed, year.year, year.trains, year.stations, year.loads, year.share_price, year.miles
        )
    };
    play.years.iter().enumerate().map(line).collect()
}

fn as_text(play: &Play, asked: &Asked, seconds: f64) -> String {
    let millions = |sum: f64| format!("{:.2}M", sum / 1e6);
    let last = play.years.last();
    let mut out = format!(
        "{} seed {}: {}; cash {}, book value {}, own worth {}, {} trains, {} stations, {} orders, {seconds:.0} s\n",
        play.map,
        play.seed,
        play.outcome.describe(),
        last.map_or(String::new(), |year| millions(year.cash)),
        last.map_or(String::new(), |year| millions(year.book_value)),
        last.map_or(String::new(), |year| millions(year.net_worth as f64)),
        last.map_or(0, |year| year.trains),
        last.map_or(0, |year| year.stations),
        play.orders().len(),
    );
    for (words, done) in &play.steps {
        out.push_str(&format!(
            "  {} {words}\n",
            if *done { "done" } else { "open" }
        ));
    }
    if let Some(left_out) = play.session.left_out() {
        let left: Vec<String> = left_out
            .iter()
            .map(|(name, times)| format!("{name} ({times})"))
            .collect();
        let told = play.session.news().len();
        let answers = play.orders().iter().filter(|timed| {
            let order = &timed.order;
            matches!(order, engine::session::SessionOrder::AnswerChoice { .. })
        });
        out.push_str(&format!(
            "  told {told} things, answered {} questions; not applied: {}\n",
            answers.count(),
            left.join(", ")
        ));
    }
    if asked.years {
        out.push_str(
            "  year   cash    book  trains stations loads revenue express industry   costs   built    debt share   worth miles   mph\n",
        );
        for year in &play.years {
            out.push_str(&format!(
                "  {} {:>7} {:>7} {:>5} {:>6} {:>8.1} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>5} {:>7} {:>5} {:>5.1}\n",
                year.year,
                millions(year.cash),
                millions(year.book_value),
                year.trains,
                year.stations,
                year.loads,
                millions(year.revenue),
                millions(year.express),
                millions(year.industry),
                millions(year.costs),
                millions(year.built),
                millions(year.debt),
                year.share_price,
                millions(year.net_worth as f64),
                year.miles,
                year.speeds[0]
            ));
        }
    }
    if asked.goods {
        let mut goods: Vec<_> = play.goods.iter().collect();
        goods.sort_by(|a, b| b.1 .1.total_cmp(&a.1 .1));
        for (cargo, (loads, dollars)) in goods {
            let each = dollars / loads / 1_000.0;
            let sum = millions(*dollars);
            out.push_str(&format!(
                "  {cargo}: {loads:.0} loads, {sum}, ${each:.0}K each\n"
            ));
        }
        out.push_str(&format!(
            "  trains waited {:.0} % of the time\n",
            play.waiting * 100.0
        ));
    }
    if asked.diary {
        for line in &play.diary {
            out.push_str(&format!("  {line}\n"));
        }
    }
    out
}

/// Plays a play's orders again into a pair of files in `dir`.
fn keep(play: &Play, root: &Path, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let name = format!("{}-{}", play.map.replace([' ', ',', '!'], "-"), play.seed);
    let [checkpoint, log] = [".json", ".orders.jsonl"].map(|end| dir.join(format!("{name}{end}")));
    for file in [&checkpoint, &log] {
        let _ = std::fs::remove_file(file);
    }
    let _ = run(SessionCommand {
        checkpoint: checkpoint.clone(),
        log: log.clone(),
        path: Some(root.to_path_buf()),
        json: false,
        action: Action::InitMap {
            map: play.map.clone(),
            months: 1_200,
            seed: play.seed,
            costs: true,
            computer_players: 0,
        },
    });
    let opened = SessionStore::open(checkpoint, log, Some(root.to_path_buf()));
    let mut opened = opened.map_err(|refusal| refusal.to_string())?;
    let (session, store) = (&mut opened.session, &mut opened.store);
    for timed in play.orders() {
        session.step_ticks(timed.at_tick - session.tick());
        store.save(session).map_err(|refusal| refusal.to_string())?;
        let done = session.apply(timed.order.clone());
        done.map_err(|refusal| refusal.name().to_string())?;
        let kept = store.commit(session, &timed.order);
        kept.map_err(|refusal| refusal.to_string())?;
    }
    session.step_ticks(play.session.tick() - session.tick());
    store.save(session).map_err(|refusal| refusal.to_string())
}

fn main() {
    let asked = arguments().unwrap_or_else(|error| {
        eprintln!("play_scenarios: {error}");
        std::process::exit(2);
    });
    let root = PathBuf::from(std::env::var_os("RT3_HOME").expect("RT3_HOME"));
    let plays: Vec<(&String, u64)> = asked
        .maps
        .iter()
        .flat_map(|map| asked.seeds.iter().map(move |seed| (map, *seed)))
        .collect();
    let next = AtomicUsize::new(0);
    let told: Mutex<Vec<Option<String>>> = Mutex::new(vec![None; plays.len()]);
    let hands = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..hands.min(plays.len()) {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                let Some((map, seed)) = plays.get(index) else {
                    break;
                };
                let began = std::time::Instant::now();
                let words = match play(&root, map, *seed, &asked.style) {
                    Err(error) => format!("{map} seed {seed}: {error}\n"),
                    Ok(play) => {
                        let seconds = began.elapsed().as_secs_f64();
                        let kept = asked.save.as_ref().map(|dir| keep(&play, &root, dir));
                        if let Some(Err(error)) = kept {
                            eprintln!("{map} seed {seed} was not kept: {error}");
                        }
                        if asked.json {
                            as_json(&play)
                        } else if asked.csv {
                            as_csv(&play)
                        } else {
                            as_text(&play, &asked, seconds)
                        }
                    }
                };
                told.lock().expect("no panic")[index] = Some(words);
            });
        }
    });
    let told = told.into_inner().expect("no panic");
    let told: Vec<String> = told.into_iter().flatten().collect();
    if asked.json {
        println!("[{}]", told.join(",\n"));
    } else {
        if asked.csv {
            println!(
                "map,seed,year,cash,book_value,trains,stations,loads,revenue,express,industry,costs,built,debt,share_price,net_worth,miles,mph,express_mph,freight_mph,outcome"
            );
        }
        print!("{}", told.concat());
    }
}
