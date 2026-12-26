//! Publish only complete runs. An interrupted attempt stays private and cannot
//! be mistaken for a resumable result.
use super::*;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

fn attempt(base: &Path) -> Result<PathBuf, String> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    fs::create_dir_all(base).map_err(err)?;
    loop {
        let path = base.join(format!(
            ".attempt-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(err(e)),
        }
    }
}
fn one(
    job: &Job,
    map: &str,
    seed: u64,
    record: bool,
    repeat: Option<usize>,
    expected: Option<&Value>,
) -> Result<Value, String> {
    let clock = Instant::now();
    let identity = job.identity(map, seed)?;
    let id = digest_hex(identity.to_string().as_bytes());
    let suffix = if record { "recorded" } else { "search" };
    let name = format!("{id}-{suffix}");
    let target = job.cfg.output.as_ref().map(|base| base.join(&name));
    if let Some(dir) = target.as_ref().filter(|d| d.exists() && repeat.is_none()) {
        let mut v: Value = serde_json::from_slice(&fs::read(dir.join("result.json")).map_err(err)?)
            .map_err(err)?;
        if v["configuration"] != identity
            || v["id"] != id
            || v["verified"] != record
            || !v["finish"]["result"].is_string()
        {
            return Err("invalid cached experiment".into());
        }
        if record {
            for (file, key) in [
                ("decisions.json", "decisions_sha256"),
                ("walkthrough.md", "guide_sha256"),
            ] {
                if (key == "decisions_sha256" || guide_candidate(&v))
                    && v[key] != digest_hex(&fs::read(dir.join(file)).map_err(err)?)
                {
                    return Err(format!("changed recording file {file}"));
                }
            }
            replay::verify(job, dir, &v)?;
        }
        if expected.is_some_and(|e| e != &v["finish"]) {
            return Err("cached replay differs from search".into());
        }
        v["resumed"] = json!(true);
        return Ok(v);
    }
    let (play, mut v) = job.play(map, seed, record)?;
    if expected.is_some_and(|e| e != &v["finish"]) {
        return Err("recording differs from search".into());
    }
    v["configuration"] = identity;
    v["id"] = json!(id);
    v["resumed"] = json!(false);
    v["walkthrough_eligible"] = json!(guide_candidate(&v));
    if let Some(base) = job.cfg.output.as_ref() {
        let dir = attempt(base)?;
        if record {
            let save = Instant::now();
            replay::save(job, &play, &dir)?;
            let diary = serde_json::to_vec(&play.decisions).map_err(err)?;
            v["decisions_sha256"] = json!(digest_hex(&diary));
            fs::write(dir.join("decisions.json"), diary).map_err(err)?;
            v["timing_s"]["persistence"] = json!(save.elapsed().as_secs_f64());
            let check = Instant::now();
            replay::verify(job, &dir, &v)?;
            v["timing_s"]["verification"] = json!(check.elapsed().as_secs_f64());
            v["verified"] = json!(true);
            if guide_candidate(&v) {
                let guide = guide::markdown(&v, &play.decisions, &play.steps)?;
                v["guide_sha256"] = json!(digest_hex(guide.as_bytes()));
                fs::write(dir.join("walkthrough.md"), guide).map_err(err)?;
            }
        }
        let dest = if let Some(n) = repeat {
            base.join(format!(
                "bench-{name}-{n}-{}",
                dir.file_name().unwrap().to_string_lossy()
            ))
        } else {
            base.join(name)
        };
        v["folder"] = json!(dest.file_name().unwrap().to_string_lossy());
        v["timing_s"]["total"] = json!(clock.elapsed().as_secs_f64());
        fs::write(
            dir.join("result.json"),
            serde_json::to_vec_pretty(&v).map_err(err)?,
        )
        .map_err(err)?;
        fs::rename(dir, dest).map_err(err)?;
    } else {
        v["timing_s"]["total"] = json!(clock.elapsed().as_secs_f64());
    }
    Ok(v)
}

// Linux reports the peak for this process, including startup and all repetitions.
fn field(path: &str, key: &str) -> Option<String> {
    fs::read_to_string(path).ok()?.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        (name.trim() == key).then(|| value.trim().to_owned())
    })
}

fn benchmark(job: &Job) -> Result<Value, String> {
    let c = job.cfg;
    let mut samples = Vec::new();
    let mut reference = None;
    let mut boot = None;
    for n in 0..c.repeats {
        let result = one(job, &c.maps[0], c.seeds[0], c.record, Some(n), None)?;
        if reference.get_or_insert_with(|| result["finish"].clone()) != &result["finish"] {
            return Err("benchmark runs diverged".into());
        }
        boot.get_or_insert_with(|| result["boot"].clone());
        samples.push(result["timing_s"].clone());
    }
    let mut stats = json!({});
    for part in [
        "loading",
        "simulation",
        "strategy",
        "persistence",
        "verification",
        "total",
    ] {
        let mut times: Vec<_> = samples.iter().map(|v| v[part].as_f64().unwrap()).collect();
        times.sort_by(f64::total_cmp);
        let n = times.len();
        stats[part] =
            json!({"median":(times[(n-1)/2]+times[n/2])/2.0,"p95":times[(95*n).div_ceil(100)-1]});
    }
    Ok(
        json!({"schema":1,"configuration":job.identity(&c.maps[0],c.seeds[0])?,"boot":boot,"finish":reference,"workers":1,"architecture":std::env::consts::ARCH,
          "cpu":field("/proc/cpuinfo","model name"),"peak_rss":field("/proc/self/status","VmHWM"),
          "available_workers":std::thread::available_parallelism().ok().map(usize::from),"record":c.record,"samples_s":samples,"statistics_s":stats,"games_per_hour":3600.0/stats["total"]["median"].as_f64().unwrap()}),
    )
}

fn failure(map: &str, seed: u64, why: String) -> Value {
    let status = if why.starts_with("unsupported:") {
        "unsupported"
    } else {
        "error"
    };
    json!({"configuration":{"map":map,"seed":seed,"git_commit":git_commit()},"boot":null,"finish":{"result":status},"detail":why})
}

fn batch(job: &Job) -> Result<Value, String> {
    let cfg = job.cfg;
    let started = Instant::now();
    let mut plan = Vec::new();
    for map in &cfg.maps {
        for &seed in &cfg.seeds {
            plan.push((map, seed))
        }
    }
    let next = AtomicUsize::new(0);
    let results = Mutex::new(vec![Value::Null; plan.len()]);
    let workers = cfg.workers.min(plan.len());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(&(map, seed)) = plan.get(i) else {
                    break;
                };
                let run = one(job, map, seed, cfg.record, None, None)
                    .unwrap_or_else(|e| failure(map, seed, e));
                results.lock().unwrap()[i] = run;
            });
        }
    });
    let mut runs = results.into_inner().unwrap();
    let fresh = runs.iter().filter(|v| v["resumed"] == false).count();
    if let Some(limit) = cfg.keep {
        for group in runs.chunks_mut(cfg.seeds.len()) {
            let mut winners: Vec<_> = group.iter_mut().filter(|v| guide_candidate(v)).collect();
            winners.sort_by_key(|v| {
                let f = &v["finish"];
                let tier = match f["result"].as_str() {
                    Some("silver") => 1,
                    Some("bronze") => 2,
                    _ => 0,
                };
                (
                    tier,
                    f["tick"].as_u64(),
                    f["orders"].as_u64(),
                    v["configuration"]["seed"].as_u64(),
                )
            });
            for v in winners.into_iter().take(limit) {
                let map = v["configuration"]["map"].as_str().unwrap();
                let seed = v["configuration"]["seed"].as_u64().unwrap();
                *v = one(job, map, seed, true, None, Some(&v["finish"]))?;
            }
        }
    }
    let mut counts = BTreeMap::new();
    for v in &runs {
        *counts
            .entry(v["finish"]["result"].as_str().unwrap())
            .or_insert(0usize) += 1;
    }
    let seconds = started.elapsed().as_secs_f64();
    Ok(
        json!({"schema":1,"workers":workers,"planned":plan.len(),"new_starts":fresh,"counts":counts,"seconds":seconds,"fresh_games_per_hour":3600.0*fresh as f64/seconds,"runs":runs}),
    )
}
pub(super) fn execute(job: &Job, mode: &str) -> Result<Value, String> {
    let c = job.cfg;
    match mode {
        "bench" => benchmark(job),
        "batch" => batch(job),
        _ => one(job, &c.maps[0], c.seeds[0], c.record, None, None),
    }
}
