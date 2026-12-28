//! How the parts of the original's buildings move: the entries `<model>_anim.3dp` of the
//! archive of models (`docs/evidence/gpu3d-v1.md`, *What moves on buildings*).
//!
//! A header of four words (a mark, the bytes of a record, how many records, and how many
//! parts), three words for each part, and the records. A record is one step of one part: how
//! far it turns and goes each time, how far in all, and how many of the game's minutes a time takes. A
//! part is named by a checksum of its entry's name ([`part`]), and turns about the origin in
//! that entry's header.

const MAGIC: u32 = 0xbabe;
const RECORD: usize = 360;
const HEADER: usize = 16;
const PER_PART: usize = 12;

/// One step of a part. The axes are the model's own: across, along and up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// The part, as [`part`] names it.
    pub part: u32,
    /// Degrees that it turns each time, and in all; nought where it turns without an end.
    pub turn: [f32; 3],
    pub turns: [f32; 3],
    /// How far it goes each time, and in all.
    pub shift: [f32; 3],
    pub shifts: [f32; 3],
    /// Minutes of the game that a time takes, and in hundreds of them how long it rests.
    pub each: u32,
    pub rest: u32,
    pub flags: u32,
    /// The parts that it sets going when it has arrived; nought for none.
    pub begins: [u32; 4],
}

/// It goes back the way it came.
const BACK: u32 = 1;
/// A step waits until it is set going, goes once and then waits, hands on to its part's next
/// step, and sets others going.
const WAITS: u32 = 2;
const ONCE: u32 = 4;
const HANDS_ON: u32 = 16;
const BEGINS: u32 = 32;

impl Motion {
    pub fn goes_back(&self) -> bool {
        self.flags & BACK != 0
    }

    /// Whether it goes on for ever by itself, and not in turn with others.
    pub fn is_alone(&self) -> bool {
        self.flags & (WAITS | ONCE | HANDS_ON | BEGINS) == 0
    }

    /// Minutes that it rests when it has arrived. What is written is counted down by all that
    /// has passed since then, in every picture, so that the rest is over by the root of it.
    /// Declared: a picture every 22 minutes, as in a game at a middle pace.
    pub fn rests(&self) -> f64 {
        const PICTURE: f64 = 22.0;
        let written = f64::from(self.rest) * 100.0;
        (2.0 * written * PICTURE).sqrt().min(written)
    }

    /// How far one that is alone is turned, in degrees, and how far it has gone, so many
    /// minutes on. One that does not go back is home again before it rests.
    fn pose(&self, now: f64) -> [[f32; 3]; 2] {
        let Some(long) = self.long() else {
            let times = now / f64::from(self.each).max(1.0);
            let turn = self
                .turn
                .map(|turn| (f64::from(turn) * times).rem_euclid(360.0) as f32);
            return [turn, [0.0; 3]];
        };
        let round = long + self.rests();
        let gone = match self.goes_back() {
            true => {
                let now = now.rem_euclid(2.0 * round);
                let there = (now / long).min(1.0);
                there - ((now - round) / long).clamp(0.0, 1.0)
            }
            false => match now.rem_euclid(round) / long {
                gone if gone < 1.0 => gone,
                _ => 0.0,
            },
        };
        self.after(gone)
    }

    /// When it has gone so much of its way. An axis that it does not go along has none.
    fn after(&self, gone: f64) -> [[f32; 3]; 2] {
        let of = |each: [f32; 3], whole: [f32; 3]| {
            [0, 1, 2].map(|axis| match each[axis] == 0.0 {
                true => 0.0,
                false => whole[axis] * gone as f32,
            })
        };
        [of(self.turn, self.turns), of(self.shift, self.shifts)]
    }

    /// Minutes that it is under way; `None` where it goes without an end.
    pub fn long(&self) -> Option<f64> {
        let times = |(each, whole): (&f32, &f32)| {
            let times = f64::from(whole / each);
            (times.is_finite() && times > 0.0).then_some(times)
        };
        let turns = self.turn.iter().zip(&self.turns);
        let all = turns.chain(self.shift.iter().zip(&self.shifts));
        let most = all.filter_map(times).reduce(f64::max)?;
        Some(most * f64::from(self.each).max(1.0))
    }
}

/// The number by which an entry of the archive is meant: a CRC-32 of its name in capitals,
/// begun at nought, and mixed with one number that is the same for all.
pub fn part(entry: &str) -> u32 {
    let mut sum = 0u32;
    for byte in entry.bytes() {
        sum ^= u32::from(byte.to_ascii_uppercase());
        for _ in 0..8 {
            sum = sum >> 1 ^ if sum & 1 == 1 { 0xedb8_8320 } else { 0 };
        }
    }
    sum ^ 0x59be_c6da
}

/// The steps of all parts; `None` for what is no such file.
pub fn read(bytes: &[u8]) -> Option<Vec<Motion>> {
    let word = |at: usize| Some(u32::from_le_bytes(*bytes.get(at..)?.first_chunk()?));
    let [magic, size, count, parts] = [word(0)?, word(4)?, word(8)?, word(12)?];
    let first = HEADER.checked_add((parts as usize).checked_mul(PER_PART)?)?;
    let records = bytes.get(first..)?;
    if magic != MAGIC
        || size as usize != RECORD
        || records.len() != (count as usize).checked_mul(RECORD)?
    {
        return None;
    }
    let record = |record: &[u8]| {
        let word = |at: usize| Some(u32::from_le_bytes(*record.get(at..)?.first_chunk()?));
        // Along comes first there, then up, then across.
        let three = |at: usize| {
            let of = |at| word(at).map(f32::from_bits).filter(|part| part.is_finite());
            Some([of(at + 8)?, of(at)?, of(at + 4)?])
        };
        Some(Motion {
            part: word(0)?,
            turn: three(4)?,
            turns: three(16)?,
            shift: three(64)?,
            shifts: three(76)?,
            each: word(124)?,
            rest: word(144)?,
            flags: word(140)?,
            begins: [word(152)?, word(156)?, word(160)?, word(164)?],
        })
    };
    records.chunks(RECORD).map(record).collect()
}

/// How far a part is turned, in degrees across, along and up, once it has begun to move for a
/// reason of the game's: the arm of a service tower when a train stands there.
pub fn swings(steps: &[Motion], part: u32) -> Option<[f32; 3]> {
    let mut own = steps.iter().filter(|step| step.part == part);
    let one = own.next().filter(|step| !step.is_alone())?;
    own.next().is_none().then_some(one.turns)
}

/// All that moves on a building.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Works {
    /// What goes on by itself, and is in no cycle.
    alone: Vec<Motion>,
    cycles: Vec<Cycle>,
}

impl Works {
    pub fn new(steps: &[Motion]) -> Works {
        let cycles = cycles(steps);
        let alone = steps.iter().filter(|step| step.is_alone());
        let free = |step: &&Motion| !cycles.iter().any(|cycle| cycle.has(step.part));
        Works {
            alone: alone.filter(free).copied().collect(),
            cycles,
        }
    }

    /// Whether a part moves at all.
    pub fn moves(&self, part: u32) -> bool {
        self.alone.iter().any(|step| step.part == part)
            || self.cycles.iter().any(|cycle| cycle.has(part))
    }

    /// How far a part is turned, in degrees across, along and up, and how far it has gone, so
    /// many minutes of the game on.
    pub fn pose(&self, part: u32, now: f64) -> [[f32; 3]; 2] {
        let alone = self.alone.iter().filter(|step| step.part == part);
        let cycles = self.cycles.iter().filter(|cycle| cycle.has(part));
        let all = alone.map(|step| step.pose(now));
        all.chain(cycles.map(|cycle| cycle.pose(part, now)))
            .fold([[0.0; 3]; 2], added)
    }
}

fn added(a: [[f32; 3]; 2], b: [[f32; 3]; 2]) -> [[f32; 3]; 2] {
    [0, 1].map(|kind| [0, 1, 2].map(|axis| a[kind][axis] + b[kind][axis]))
}

/// What the parts of a building do that wait for each other, over and over.
#[derive(Debug, Clone, PartialEq)]
struct Cycle {
    /// In minutes of the game.
    long: f64,
    steps: Vec<Track>,
}

/// One step within a cycle.
#[derive(Debug, Clone, PartialEq)]
struct Track {
    step: Motion,
    /// How much of its way it has gone at a moment, by moments. Between two of them it goes
    /// evenly; two at one moment are a leap. Empty for one without an end.
    gone: Vec<[f64; 2]>,
}

impl Track {
    fn at(&self, now: f64) -> f64 {
        let next = self.gone.partition_point(|[at, _]| *at <= now);
        let before = next.checked_sub(1).map(|before| self.gone[before]);
        match (before, self.gone.get(next).copied()) {
            (Some([from, a]), Some([to, b])) => a + (b - a) * (now - from) / (to - from),
            (Some([_, own]), None) | (None, Some([_, own])) => own,
            (None, None) => 0.0,
        }
    }
}

impl Cycle {
    /// Whether a part is one of these.
    fn has(&self, part: u32) -> bool {
        self.steps.iter().any(|track| track.step.part == part)
    }

    /// How far a part is turned, in degrees, and how far it has gone, so many minutes on.
    fn pose(&self, part: u32, now: f64) -> [[f32; 3]; 2] {
        let own = self.steps.iter().filter(|track| track.step.part == part);
        own.map(|track| match track.gone.is_empty() {
            true => track.step.pose(now),
            false => track.step.after(track.at(now.rem_euclid(self.long))),
        })
        .fold([[0.0; 3]; 2], added)
    }
}

/// The steps that wait for each other, as cycles, one for each group of parts that have to do
/// with each other. The rules are the original's (`0x0045a0d0`; `docs/evidence/gpu3d-v1.md`). A
/// group that never comes round again is left out.
fn cycles(steps: &[Motion]) -> Vec<Cycle> {
    // Which parts have to do with each other: each step is in the group of the first.
    let mut group: Vec<usize> = (0..steps.len()).collect();
    for (a, step) in steps.iter().enumerate() {
        for (b, other) in steps.iter().enumerate() {
            if step.part == other.part || step.begins.contains(&other.part) {
                let (to, from) = (group[a].min(group[b]), group[a].max(group[b]));
                let of_it = group.iter_mut().filter(|one| **one == from);
                of_it.for_each(|one| *one = to);
            }
        }
    }
    let mut all = Vec::new();
    for nth in 0..steps.len() {
        let own = steps.iter().zip(&group).filter(|(_, group)| **group == nth);
        let own: Vec<Motion> = own.map(|(step, _)| *step).collect();
        if own.iter().any(|step| !step.is_alone()) {
            all.extend(cycle(&own));
        }
    }
    all
}

/// A step while the cycle is worked out.
struct Running {
    /// When it sets out and when it arrives; `None` while it waits.
    way: Option<[f64; 2]>,
    /// Whether it goes back this time.
    back: bool,
}

fn cycle(steps: &[Motion]) -> Option<Cycle> {
    // What goes on without an end arrives nowhere.
    let long = |nth: usize| steps[nth].long();
    let begun = |nth: usize, at: f64| long(nth).map(|long| [at, at + long]);
    let mut running: Vec<Running> = (0..steps.len())
        .map(|nth| Running {
            way: begun(nth, 0.0).filter(|_| steps[nth].flags & WAITS == 0),
            back: false,
        })
        .collect();
    let mut gone: Vec<Vec<[f64; 2]>> = vec![vec![[0.0, 0.0]]; steps.len()];
    // What there was after each arrival, to see when it comes again.
    let mut seen: Vec<(Vec<i64>, f64)> = Vec::new();
    for _ in 0..1000 {
        let arrives = |nth: &usize| running[*nth].way.map_or(f64::INFINITY, |[_, to]| to);
        // Of two that arrive at once the one that begins others comes last, for it finds them
        // busy else.
        let first = |a: &usize, b: &usize| {
            let begins = |nth: &usize| steps[*nth].flags & BEGINS;
            let sooner = arrives(a).round().total_cmp(&arrives(b).round());
            sooner.then(begins(a).cmp(&begins(b)))
        };
        let nth = (0..steps.len()).min_by(first)?;
        let [from, now] = running[nth].way?;
        let step = &steps[nth];
        let was = gone[nth].last()?[1];
        let way = if running[nth].back { -1.0 } else { 1.0 };
        gone[nth].extend([[from, was], [now, was + way]]);
        running[nth].back ^= step.goes_back();
        let next = now + step.rests();
        let mut home = false;
        if step.flags & HANDS_ON == 0 {
            home = !step.goes_back();
            running[nth].way = begun(nth, next).filter(|_| step.flags & ONCE == 0);
        } else {
            running[nth].way = None;
            let after = |other: &usize| {
                let other = &steps[*other];
                other.part == step.part && other.flags & HANDS_ON != 0
            };
            let round = (nth + 1..steps.len()).chain(0..nth);
            let to = round.into_iter().find(after).unwrap_or(nth);
            home = home || to < nth;
            let told = steps.iter().any(|other| other.begins.contains(&step.part));
            if to >= nth || !told {
                // One that is under way goes on.
                running[to].way = running[to].way.or_else(|| begun(to, next));
            }
        }
        if home {
            // By all that the part's steps go together, which is where it began.
            for (other, gone) in steps.iter().zip(&mut gone) {
                if other.part == step.part && other.long().is_some() {
                    let last = gone.last()?[1];
                    gone.extend([[now, last], [now, last - 1.0]]);
                }
            }
        }
        if step.flags & BEGINS != 0 {
            for part in step.begins.into_iter().take_while(|part| *part != 0) {
                for other in (0..steps.len()).filter(|other| steps[*other].part == part) {
                    let chained = |nth: usize| steps[nth].flags & HANDS_ON != 0;
                    let busy = (other + 1..steps.len())
                        .any(|later| steps[later].part == part && running[later].way.is_some());
                    if !chained(other) || !busy {
                        running[other].way = running[other].way.or_else(|| begun(other, next));
                    }
                    // Of a chain the first alone.
                    if chained(other) {
                        break;
                    }
                }
            }
        }
        // The same as after an arrival before: from there on it goes round.
        let whole = |value: f64| (value * 4.0).round() as i64;
        let mut state = Vec::new();
        for (one, gone) in running.iter().zip(&gone) {
            let left = one.way.map_or([-1.0; 2], |way| way.map(|at| at - now));
            state.extend([left[0], left[1], gone.last()?[1]].map(whole));
            state.push(i64::from(one.back));
        }
        let before = seen.iter().find(|(was, _)| *was == state);
        if let Some(began) = before
            .map(|(_, began)| *began)
            .filter(|began| now - began > 1.0)
        {
            let track = |((step, one), gone): ((&Motion, &Running), &Vec<[f64; 2]>)| {
                let mut track = Track {
                    step: *step,
                    gone: gone.clone(),
                };
                // What is under way at the end is so at the beginning too.
                if let Some([from, to]) = one.way {
                    let was = track.gone.last().map_or(0.0, |[_, own]| *own);
                    let way = if one.back { -1.0 } else { 1.0 };
                    track.gone.extend([[from, was], [to, was + way]]);
                }
                let ends = [began, now].map(|at| track.at(at));
                let mut within: Vec<[f64; 2]> = vec![[0.0, ends[0]]];
                let inside = track
                    .gone
                    .iter()
                    .filter(|[at, _]| *at > began && *at <= now);
                within.extend(inside.map(|[at, own]| [at - began, *own]));
                within.push([now - began, ends[1]]);
                track.gone = if step.long().is_some() {
                    within
                } else {
                    Vec::new()
                };
                track
            };
            let steps = steps.iter().zip(&running).zip(&gone).map(track).collect();
            return Some(Cycle {
                long: now - began,
                steps,
            });
        }
        seen.push((state, now));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(parts: u32, records: &[&[(usize, u32)]]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for word in [MAGIC, RECORD as u32, records.len() as u32, parts] {
            bytes.extend(word.to_le_bytes());
        }
        bytes.resize(bytes.len() + parts as usize * PER_PART, 7);
        for words in records {
            let mut record = vec![0; RECORD];
            for (at, word) in *words {
                record[*at..at + 4].copy_from_slice(&word.to_le_bytes());
            }
            bytes.extend(record);
        }
        bytes
    }

    #[test]
    fn a_part_is_named_by_its_entry_in_either_case() {
        assert_eq!(part("Windmill_Anim1.3dp"), 0xa11e_8851);
        assert_eq!(part("windmill_anim1.3DP"), 0xa11e_8851);
        assert_eq!(part("Port_anim1.3dp"), 0x2624_d9ad);
    }

    #[test]
    fn a_step_says_how_far_and_how_fast() {
        let turns: &[_] = &[(0, 9), (4, 3f32.to_bits()), (124, 48), (140, 0x300)];
        let goes: &[_] = &[
            (0, 8),
            (68, 0.5f32.to_bits()),
            (80, 6f32.to_bits()),
            (124, 60),
            (140, 0x281),
            (144, 20),
        ];
        let told: &[_] = &[(0, 8), (124, 60), (140, 0x296)];
        let all = read(&file(2, &[turns, goes, told])).unwrap();
        assert_eq!(
            (all[0].part, all[0].turn, all[0].each),
            (9, [0.0, 3.0, 0.0], 48)
        );
        assert!(all[0].is_alone() && !all[0].goes_back());
        assert_eq!(
            (all[1].shift, all[1].shifts),
            ([0.0, 0.0, 0.5], [0.0, 0.0, 6.0])
        );
        assert!(all[1].is_alone() && all[1].goes_back() && all[1].rest == 20);
        assert!(!all[2].is_alone());
    }

    #[test]
    fn an_arm_that_waits_swings_as_far_as_its_only_step() {
        let mut arm = step(3, WAITS, 0.0);
        arm.turns = [0.0, 0.0, -90.0];
        assert_eq!(swings(&[arm], 3), Some([0.0, 0.0, -90.0]));
        assert_eq!(swings(&[arm], 4), None);
        assert_eq!(swings(&[arm, arm], 3), None, "a cycle is no swing");
        arm.flags = 0;
        assert_eq!(swings(&[arm], 3), None, "it goes on by itself");
    }

    #[test]
    fn what_is_no_such_file_is_refused() {
        let good = file(1, &[&[(0, 1)]]);
        assert!(read(&good).is_some());
        assert!(read(&good[..good.len() - 1]).is_none());
        assert!(read(b"3DPF").is_none() && read(&[]).is_none());
        let mut large = good.clone();
        large[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(read(&large).is_none());
    }

    fn step(part: u32, flags: u32, up: f32) -> Motion {
        Motion {
            part,
            turn: [0.0; 3],
            turns: [0.0; 3],
            shift: [0.0, 0.0, up.signum()],
            shifts: [0.0, 0.0, up],
            each: 10,
            rest: 0,
            flags,
            begins: [0; 4],
        }
    }

    #[test]
    fn steps_of_a_part_follow_each_other_and_come_round() {
        // Up by six, and down by six.
        let steps = [step(1, 0x10, 6.0), step(1, 0x12, -6.0)];
        let all = cycles(&steps);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].long, 120.0);
        // Where the cycle begins is not told; it is at the top once and at the foot once.
        let height = |now: i32| all[0].pose(1, f64::from(now))[1][2];
        let heights: Vec<f32> = (0..120).map(height).collect();
        let [low, high] = [f32::min, f32::max].map(|of| heights.iter().copied().fold(3.0, of));
        assert!(
            (-0.01..0.2).contains(&low) && (5.8..6.01).contains(&high),
            "{heights:?}"
        );
        assert!(heights.windows(2).all(|two| (two[0] - two[1]).abs() < 0.21));
    }

    #[test]
    fn a_part_begins_another_which_goes_once() {
        // The first goes back and forth; at each end the second goes there and leaps home.
        let mut first = step(1, 0x21, 3.0);
        first.begins[0] = 2;
        let steps = [first, step(2, 0x06, 2.0)];
        let all = cycles(&steps);
        assert_eq!((all.len(), all[0].long), (1, 60.0));
        assert!(all[0].has(1) && all[0].has(2) && !all[0].has(3));
        let second: Vec<f32> = (0..60)
            .map(|now| all[0].pose(2, f64::from(now))[1][2])
            .collect();
        let under_way = second.iter().filter(|high| **high > 0.05).count();
        assert!(
            (36..=40).contains(&under_way),
            "twice twenty of sixty: {second:?}"
        );
        assert!(second.iter().all(|high| (-0.01..=2.01).contains(high)));
    }

    #[test]
    fn what_goes_on_alone_is_no_cycle_and_what_ends_is_none() {
        assert!(cycles(&[step(1, 0, 3.0), step(2, 1, 3.0)]).is_empty());
        assert!(cycles(&[step(1, 0x06, 3.0)]).is_empty(), "nobody begins it");
        assert!(cycles(&[]).is_empty());
    }

    #[test]
    fn one_that_is_alone_goes_and_rests_and_begins_again() {
        // Three units in thirty minutes, and then home, or back; and a hundred minutes written
        // are 66 in rest.
        let mut there = step(1, 0, 3.0);
        there.rest = 1;
        assert!((there.rests() - 66.33).abs() < 0.01);
        let works = Works::new(&[there]);
        let high = |works: &Works, now: f64| works.pose(1, now)[1][2];
        let all = [0.0, 15.0, 29.9, 30.1, 90.0, 111.34].map(|now| high(&works, now).round());
        assert_eq!(all, [0.0, 2.0, 3.0, 0.0, 0.0, 2.0]);
        there.flags = BACK;
        let works = Works::new(&[there]);
        let all = [0.0, 29.9, 90.0, 111.4, 126.4, 190.0].map(|now| high(&works, now).round());
        assert_eq!(all, [0.0, 3.0, 3.0, 1.0, 0.0, 0.0]);
        let round = Motion {
            turn: [0.0, 3.0, 0.0],
            shift: [0.0; 3],
            shifts: [0.0; 3],
            ..step(1, 0, 1.0)
        };
        let works = Works::new(&[round]);
        assert!(works.moves(1) && !works.moves(2));
        assert_eq!(works.pose(1, 1230.0)[0], [0.0, 9.0, 0.0]);
        assert_eq!(works.pose(2, 1230.0), [[0.0; 3]; 2]);
    }

    #[test]
    fn the_originals_works_come_round() {
        let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping the motions of the original");
            return;
        };
        let archive = home.join("Data").join("3D").join("rt3_3DPF.PK4");
        let archive = crate::pk4::Pk4Archive::open(&archive).expect("the archive");
        let mut counted = (0, 0);
        for entry in archive.entries() {
            if !entry.name.to_ascii_lowercase().ends_with("_anim.3dp") {
                continue;
            }
            let steps = read(&archive.read(entry).expect("the entry")).expect("its steps");
            let all = cycles(&steps);
            let waiting = steps.iter().filter(|step| !step.is_alone());
            let known = |step: &&Motion| all.iter().any(|cycle| cycle.has(step.part));
            let left: Vec<u32> = waiting
                .filter(|step| !known(step))
                .map(|step| step.part)
                .collect();
            // The service tower's water goes with its trains.
            let tower = entry.name.eq_ignore_ascii_case("Servicetower_anim.3dp");
            assert!(left.is_empty() || tower, "{} {left:x?}", entry.name);
            counted = (counted.0 + 1, counted.1 + all.len());
        }
        assert_eq!(counted, (26, 17));
    }
}
