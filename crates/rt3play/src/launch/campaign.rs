//! The campaign (#529, `docs/evidence/campaign-v1.md`): the original's sixteen maps in their
//! rooms, all open from the start, and the best that was reached on each in a game begun here.
//!
//! In the original it is a museum with a case for each map, and a medal or a black ribbon on
//! it. Here it is a page of the start screen. Between two maps nothing goes along but that.

use super::*;

/// A map of the campaign: its file, and what its case is called where the language file does
/// not say it.
pub struct Stage {
    pub map: &'static str,
    title: &'static str,
}

const fn stage(map: &'static str, title: &'static str) -> Stage {
    Stage { map, title }
}

/// The original's order (`0x00621cf0`), which is the order the maps are proposed in.
pub const STAGES: [Stage; 16] = [
    stage("Go West!", "Go West!"),
    stage("Germantown", "Germantown, USA"),
    stage("Central Pacific", "Central Pacific"),
    stage("Texas Tea", "Texas Tea"),
    stage("War Effort", "The War Effort"),
    stage("State of Germany", "The State of Germany"),
    stage("Britain", "Flying Scotsman"),
    stage("Crossing the Alps", "Crossing the Alps"),
    stage("Third Republic", "The Third Republic"),
    stage("Orient Express", "Orient Express"),
    stage("Argentina Opens Up", "Argentina"),
    stage("Rhodes Unfinished", "Rhodes Unfinished"),
    stage("Japan Trembles", "Japan Quakes"),
    stage("Greenland Growing", "The Seeder"),
    stage("Dutchlantis", "Dutchlantis"),
    stage("California Island", "A Chip off the Old Block"),
];
/// The string of the first one's title; the others' follow.
const TITLES: i64 = 2_959;
/// The rooms of the museum: what they are called, the first map in each, and how many.
const ROOMS: [(&str, usize, usize); 4] = [
    ("American room", 0, 5),
    ("European room", 5, 5),
    ("World room", 10, 3),
    ("Futuristic room", 13, 3),
];

/// The best that was reached on a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    Lost,
    Bronze,
    Silver,
    Gold,
}

impl Mark {
    const ALL: [Mark; 4] = [Mark::Lost, Mark::Bronze, Mark::Silver, Mark::Gold];

    /// How a game ended; `None` for one that goes on.
    pub fn of(outcome: Outcome) -> Option<Mark> {
        match outcome {
            Outcome::Pending => None,
            Outcome::Lost { .. } => Some(Mark::Lost),
            Outcome::Medal { medal, .. } => Some(match medal {
                Medal::Bronze => Mark::Bronze,
                Medal::Silver => Mark::Silver,
                Medal::Gold => Mark::Gold,
            }),
        }
    }

    pub fn name(self) -> &'static str {
        ["lost", "bronze", "silver", "gold"][self as usize]
    }

    /// What the original says of a map with it (strings 2975 to 2978).
    fn words(self) -> (i64, &'static str) {
        let words = [
            "You have lost this scenario. You can replay it, or go on to another.",
            "You have won bronze here. Replay it for a better medal.",
            "You have won silver here. Replay it for the gold.",
            "You have won gold here. Replay it whenever you like.",
        ];
        (2_975 + self as i64, words[self as usize])
    }

    /// The colour of the coin; `None` for a ribbon without one.
    fn coin(self) -> Option<Rgb> {
        match self {
            Mark::Lost => None,
            Mark::Bronze => Some([186, 118, 62]),
            Mark::Silver => Some([204, 208, 214]),
            Mark::Gold => Some([244, 200, 66]),
        }
    }
}

/// Whether a game of the campaign counts, by who played it. This is the only place that says so.
/// The owner decided on 2027-01-02 that one won together with the bot counts, and is marked (#776).
pub(super) fn counts_for_the_campaign(played: Played) -> bool {
    match played {
        Played::Alone | Played::Together => true,
        Played::Bot => false,
    }
}

/// The best that was reached on a map: by the player alone, and with the bot beside them where
/// that was better.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Best {
    alone: Option<Mark>,
    together: Option<Mark>,
}

impl Best {
    /// Puts another end of a game beside these. Declared: what was better before stays.
    fn with(self, mark: Mark, played: Played) -> Best {
        let mut best = self;
        // A loss is one, whoever sat there: only a medal is marked.
        match played == Played::Together && mark > Mark::Lost {
            true => best.together = best.together.max(Some(mark)),
            false => best.alone = best.alone.max(Some(mark)),
        }
        // Won alone as well or better: the mark goes.
        best.together = best.together.filter(|_| best.together > best.alone);
        best
    }

    /// What counts: the better of the two.
    pub fn mark(self) -> Option<Mark> {
        self.together.max(self.alone)
    }

    /// Whether that was reached with the bot beside the player.
    pub fn is_together(self) -> bool {
        self.together.is_some()
    }

    /// `gold, together; silver alone`; `None` without a medal.
    pub fn words(self) -> Option<String> {
        let medal = |mark: Option<Mark>| mark.filter(|mark| *mark > Mark::Lost).map(Mark::name);
        match (medal(self.together), medal(self.alone)) {
            (Some(best), Some(alone)) => Some(format!("{best}, together; {alone} alone")),
            (Some(best), None) => Some(format!("{best}, together")),
            (None, alone) => alone.map(str::to_string),
        }
    }
}

/// What was reached on this machine, in two files beside the saved games. The medals are in the
/// one that every version has had, in its own form: whoever goes back to an older version, and
/// comes again, loses none. How they were won stands in the other, which no older one knows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    dir: PathBuf,
    marks: BTreeMap<String, Best>,
    /// The maps of whose medal it is not written how it was won, or of another one: those are
    /// taken for won alone until somebody looks.
    unknown: BTreeSet<String>,
}

/// The medals: a line for each map, `gold Go West!`.
pub const RECORD: &str = "campaign.txt";
/// What was won alone, and what together: `silver gold Go West!`, and `-` where there is nothing.
pub const MARKS: &str = "campaign-together.txt";

/// The map with a name, as far as it is one of the campaign's.
fn known(map: &str) -> Option<String> {
    let map = map.trim();
    (STAGES.iter().any(|stage| stage.map == map)).then(|| map.to_string())
}

fn marked(word: &str) -> Option<Mark> {
    Mark::ALL.into_iter().find(|mark| mark.name() == word)
}

impl Record {
    /// Reads both. A line that says nothing is passed by. Where they do not agree the medal is
    /// that of the first file.
    pub fn beside(dir: &Path) -> Record {
        let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap_or_default();
        let mut medals = BTreeMap::<String, Mark>::new();
        for line in read(RECORD).lines() {
            let Some((word, map)) = line.trim().split_once(' ') else {
                continue;
            };
            if let Some((mark, map)) = marked(word).zip(known(map)) {
                let best = medals.entry(map).or_insert(mark);
                *best = mark.max(*best);
            }
        }
        let mut told = BTreeMap::<String, Best>::new();
        for line in read(MARKS).lines() {
            let mut words = line.trim().splitn(3, ' ');
            let (alone, together) = (words.next(), words.next());
            if let Some(map) = words.next().and_then(known) {
                let [alone, together] = [alone, together].map(|word| word.and_then(marked));
                told.insert(map, Best { alone, together });
            }
        }
        let (mut marks, mut unknown) = (BTreeMap::new(), BTreeSet::new());
        for (map, medal) in medals {
            let told = told.get(&map).copied();
            let best = match told.filter(|best| best.mark() == Some(medal)) {
                Some(best) => best,
                None => {
                    unknown.insert(map.clone());
                    Best::default().with(medal, Played::Alone)
                }
            };
            marks.insert(map, best);
        }
        Record {
            dir: dir.to_path_buf(),
            marks,
            unknown,
        }
    }

    /// Looks for how the medals were won of which that is not written, as far as the games that
    /// are still there show it, and writes it down. What nobody knows of stands unmarked. It
    /// reads those games, and so is no thing to do at each picture.
    pub fn settle(&mut self) {
        if self.unknown.is_empty() {
            return;
        }
        let all = fs::read_dir(&self.dir).into_iter().flatten().flatten();
        let signs = all.map(|one| one.path());
        let signs = signs.filter(|path| path.extension().is_some_and(|end| end == "campaign"));
        // Each game with a medal: the map, the medal, and who played it.
        let won: Vec<(String, Mark, Played)> = signs
            .filter_map(|sign| {
                let pair = Pair::new(&self.dir, sign.file_stem()?.to_str()?);
                let about = pair.noted()?;
                let mark = marked(about.outcome.strip_suffix(" medal won")?)?;
                Some((about.scenario, mark, pair.played()))
            })
            .collect();
        for map in std::mem::take(&mut self.unknown) {
            let best = self.marks.entry(map.clone()).or_default();
            let Some(medal) = best.alone.filter(|mark| *mark > Mark::Lost) else {
                continue;
            };
            let of = |played: Played| {
                let own = won.iter().filter(|one| one.0 == map && one.2 == played);
                own.map(|one| one.1).max()
            };
            let (alone, together) = (of(Played::Alone), of(Played::Together));
            if together == Some(medal) && alone < Some(medal) {
                *best = Best { alone, together };
            }
        }
        // That it cannot be written is no failure: it is looked for again.
        let _ = self.write(MARKS);
    }

    /// The best on a map, whoever sat there.
    pub fn mark(&self, map: &str) -> Option<Mark> {
        self.best(map).mark()
    }

    pub fn best(&self, map: &str) -> Best {
        self.marks.get(map).copied().unwrap_or_default()
    }

    /// Notes how a game of the campaign ended, and who played it.
    pub fn note(&mut self, map: &str, mark: Mark, played: Played) -> Result<(), String> {
        self.settle();
        let before = self.best(map);
        let best = before.with(mark, played);
        if best == before {
            return Ok(());
        }
        self.marks.insert(map.to_string(), best);
        if best.mark() != before.mark() {
            self.write(RECORD)?;
        }
        self.write(MARKS)
    }

    fn write(&self, name: &str) -> Result<(), String> {
        let known = STAGES.iter().filter_map(|stage| {
            let best = self.best(stage.map);
            let medal = best.mark()?.name();
            let word = |mark: Option<Mark>| mark.map_or("-", Mark::name);
            Some(match name {
                MARKS => format!(
                    "{} {} {}\n",
                    word(best.alone),
                    word(best.together),
                    stage.map
                ),
                _ => format!("{medal} {}\n", stage.map),
            })
        });
        let text: String = known.collect();
        // Whole or not at all: a file that is half written would take medals away.
        let file = self.dir.join(name);
        let whole = file.with_extension("new");
        fs::write(&whole, text)
            .and_then(|()| rt3ctl::durable::rename_over(&whole, &file))
            .map_err(|error| format!("{name} could not be written: {error}"))
    }

    /// The map that is proposed next: the first without a medal that can be played. `None`
    /// when all have one.
    pub fn next(&self) -> Option<usize> {
        let open = |stage: &Stage| self.mark(stage.map).is_none_or(|mark| mark == Mark::Lost);
        STAGES.iter().position(open)
    }

    fn medals(&self) -> usize {
        let medal = |best: &&Best| best.mark() > Some(Mark::Lost);
        self.marks.values().filter(medal).count()
    }
}

/// The file beside a game that says it is of the campaign.
fn sign(checkpoint: &Path) -> PathBuf {
    checkpoint.with_extension("campaign")
}

impl Pair {
    /// Whether the game was begun from the campaign's page, or from a state of such a one.
    pub fn is_of_the_campaign(&self) -> bool {
        sign(&self.checkpoint).is_file()
    }

    pub(super) fn sign_for_the_campaign(&self) -> Result<(), String> {
        fs::write(sign(&self.checkpoint), "of the campaign\n").map_err(|error| error.to_string())
    }

    /// The campaign does not count a game that the bot plays a part of.
    pub(super) fn leave_the_campaign(&self) -> Result<(), String> {
        match self.is_of_the_campaign() {
            true => fs::remove_file(sign(&self.checkpoint)).map_err(|error| error.to_string()),
            false => Ok(()),
        }
    }

    /// Has what is written of a game that this one is made from.
    pub(super) fn write_as(&self, other: &Path, session: &Session) {
        let _ = whose::copy(other, &self.checkpoint);
        let written = Diary::of(other);
        if Diary::is_beside(other) {
            let _ = written.save(&self.checkpoint, session.orders().len());
        }
    }

    /// Writes down that a person plays from here, where the bot had the game last.
    pub fn is_played_by_you(&self, host: &SessionHost) {
        let mut written = Diary::of(&self.checkpoint);
        if Diary::is_beside(&self.checkpoint) && written.is_in_the_bots_hands() {
            written.hand(host.session(), diary::YOU_PLAY);
            let _ = written.save(&self.checkpoint, host.orders().len());
            if let Some(entry) = written.entries().last() {
                host.explain(entry);
            }
        }
    }

    /// The same as a game that it is made from.
    pub(super) fn sign_as(&self, other: &Path) -> Result<(), String> {
        match sign(other).is_file() {
            true => self.sign_for_the_campaign(),
            false => Ok(()),
        }
    }

    pub(super) fn forget_its_sign(&self) {
        let _ = fs::remove_file(sign(&self.checkpoint));
    }

    /// Notes how the game stands beside its folder's other results, if it is of the campaign.
    pub fn note_for_the_campaign(&self, session: &Session, mark: Mark) -> Result<(), String> {
        let dir = self
            .checkpoint
            .parent()
            .filter(|_| self.is_of_the_campaign() && counts_for_the_campaign(self.played()));
        let Some(dir) = dir else { return Ok(()) };
        let map = session.world().map_name.trim_end_matches(".gmp");
        Record::beside(dir).note(map, mark, self.played())
    }

    /// What the campaign's page keeps of the map of such a game: `gold, together`.
    pub fn kept_by_the_campaign(&self, session: &Session) -> Option<String> {
        let dir = self.checkpoint.parent();
        let dir = dir.filter(|_| self.is_of_the_campaign())?;
        let map = session.world().map_name.trim_end_matches(".gmp");
        let mut record = Record::beside(dir);
        record.settle();
        record.best(map).words()
    }
}

/// The campaign's page, while it is open.
#[derive(Debug, Clone)]
pub(super) struct Museum {
    record: Record,
    pub chosen: usize,
}

/// The layout, in pixels of the 800 × 600 window, as the launcher's own.
const LEVELS: [i64; 4] = [232, 168, 150, 24];
const WHO: [i64; 4] = [386, 168, 182, 24];
const FIRST_ROOM: i64 = 200;
const LINE: i64 = 18;
/// Between two rooms of a column.
const APART: i64 = 8;
/// The words under the rooms, over the buttons.
const WORDS: i64 = 396;

impl Launcher {
    /// Opens the campaign's page, with the map that is proposed next.
    pub fn show_the_campaign(&mut self) {
        let Some(shelf) = &self.shelf else { return };
        let mut record = Record::beside(shelf.dir());
        record.settle();
        let chosen = record.next().unwrap_or(0);
        if self.level == Level::Expert {
            // The campaign has none.
            self.level = Level::Hard;
        }
        self.campaign = Some(Museum { record, chosen });
    }

    /// The map that is chosen on the page, while it is open.
    pub fn stage(&self) -> Option<&'static Stage> {
        STAGES.get(self.campaign.as_ref()?.chosen)
    }

    /// The button that leads there.
    pub(super) fn campaign_words(&self) -> String {
        let shelf = self.shelf.as_ref();
        let record = shelf.map(|shelf| Record::beside(shelf.dir()));
        match record.map_or(0, |record| record.medals()) {
            0 => "Campaign: 16 scenarios".to_string(),
            medals => format!("Campaign: medals on {medals} of 16"),
        }
    }

    fn title_of(&self, index: usize) -> String {
        let own = self.skin.string(TITLES + index as i64);
        own.unwrap_or_else(|| STAGES[index].title.to_string())
    }

    /// The column and the row of a room's heading.
    fn place_of(&self, room: usize) -> [i64; 2] {
        let [x, _, w, _] = PAGE_OF_A_SAVE;
        let below = if room >= 2 { 6 * LINE + APART } else { 0 };
        let column = (room % 2) as i64;
        [x + 6 + column * (w - 12) / 2, FIRST_ROOM + below]
    }

    pub(super) fn targets_of_the_campaign(&self) -> Vec<Placed> {
        let ready = self.root.is_ok();
        let placed = |target, rect, label: String, enabled| Placed {
            target,
            rect: self.place(rect),
            label,
            detail: String::new(),
            enabled,
        };
        let wide = (PAGE_OF_A_SAVE[2] - 12) / 2;
        let mut targets = Vec::new();
        for (room, (_, first, count)) in ROOMS.into_iter().enumerate() {
            let [x, y] = self.place_of(room);
            for nth in 0..count {
                let rect = [x, y + (nth as i64 + 1) * LINE, wide, LINE];
                let index = first + nth;
                targets.push(placed(
                    Target::Stage(index),
                    rect,
                    self.title_of(index),
                    true,
                ));
            }
        }
        let level = format!("Level: {}", self.level.name());
        let has_level = self.stage().is_some_and(|stage| stage.map != SCENARIO);
        targets.push(placed(Target::Level, LEVELS, level, ready && has_level));
        let words = match (self.bot_can(), self.with_the_bot()) {
            (false, _) => "The bot cannot play it",
            (true, true) => "Play with the bot: yes",
            (true, false) => "Play with the bot: no",
        };
        let who = placed(
            Target::WithTheBot,
            WHO,
            words.to_string(),
            ready && self.bot_can(),
        );
        targets.push(who);
        targets.push(placed(Target::Play, BEGIN, "Play".to_string(), ready));
        targets.push(placed(Target::Back, BACK, "Back".to_string(), true));
        targets.push(placed(Target::Quit, QUIT, "Quit".to_string(), true));
        targets
    }

    /// What is said of the chosen map.
    pub fn words_of_the_campaign(&self) -> Vec<(String, Rgb)> {
        if let Some(why) = &self.failure {
            return vec![(why.clone(), REFUSED)];
        }
        if let Err(missing) = &self.root {
            return vec![(missing.clone(), NOTE)];
        }
        let (Some(museum), Some(stage)) = (&self.campaign, self.stage()) else {
            return Vec::new();
        };
        let title = self.title_of(museum.chosen);
        let mut about = match museum.record.mark(stage.map) {
            Some(mark) => {
                let (id, words) = mark.words();
                let own = self.skin.string(id);
                // The file ends the sentence with a sign for a new line.
                let own = own.map(|own| own.replace("\\n", " ").trim().to_string());
                own.unwrap_or_else(|| words.to_string())
            }
            None if museum.record.next() == Some(museum.chosen) => {
                "This one is next, but you can play any.".to_string()
            }
            None => "You have not finished this one yet.".to_string(),
        };
        let best = museum.record.best(stage.map);
        if let Some(words) = best.words().filter(|_| best.is_together()) {
            about.push_str(&format!(" Won: {words}."));
        }
        if stage.map == SCENARIO {
            about.push_str(" It has rules of its own here, and no level.");
        }
        let heading = match title.contains(stage.map) {
            true => title,
            false => format!("{title} (map {})", stage.map),
        };
        vec![(heading, NOTE), (about, INK)]
    }

    /// Its lines, each in its place.
    fn lines_of_the_campaign(&self) -> Vec<(String, Rect, Rgb)> {
        let [x, _, w, _] = PAGE_OF_A_SAVE;
        let mut line = self.place([x + MARGIN, WORDS, w - 2 * MARGIN, 0]);
        line.h = self.skin.line(&self.board, Face::Body);
        let mut lines = Vec::new();
        for (words, ink) in self.words_of_the_campaign() {
            for text in self.wrap(&words, line.w) {
                lines.push((text, line, ink));
                line.y += line.h;
            }
        }
        lines
    }

    /// Whether all that the page says stands above its buttons.
    pub fn has_room_for_the_campaign(&self) -> bool {
        let last = self.lines_of_the_campaign().pop();
        last.is_none_or(|(_, line, _)| line.bottom() <= self.place(BEGIN).y)
    }

    pub(super) fn draw_campaign(&self, frame: &mut Frame, museum: &Museum) {
        let [x, y, w, _] = PAGE_OF_A_SAVE;
        self.felt(frame, self.place(PAGE_OF_A_SAVE));
        let title = self.place([x + MARGIN, y + 4, w - 2 * MARGIN, 34]);
        self.centred(frame, Face::Large, "Campaign", title, NOTE);
        for (room, (name, ..)) in ROOMS.into_iter().enumerate() {
            let [x, y] = self.place_of(room);
            let line = self.place([x + MARGIN / 2, y, w / 2 - MARGIN, LINE]);
            self.left(frame, Face::Body, name, line, NOTE);
        }
        for (text, line, ink) in self.lines_of_the_campaign() {
            self.left(frame, Face::Body, &text, line, ink);
        }
        let margin = self.place([0, 0, MARGIN, 0]).w;
        for placed in self.targets_of_the_campaign() {
            let Target::Stage(index) = placed.target else {
                self.draw_button(frame, &placed);
                continue;
            };
            let placed = Placed {
                label: self.title_in_its_row(index),
                ..placed
            };
            self.draw_game(frame, &placed, margin);
            if let Some(mark) = museum.record.mark(STAGES[index].map) {
                self.draw_mark(frame, placed.rect, mark);
            }
            if let Some((words, rect)) = self.together_at(index) {
                self.left(frame, Face::Body, words, rect, NOTE);
            }
        }
    }

    /// What stands beside the medal of a map that was won together with the bot, and where.
    fn together_at(&self, index: usize) -> Option<(&'static str, Rect)> {
        const WORDS: &str = "together";
        let museum = self.campaign.as_ref()?;
        let won = museum.record.best(STAGES[index].map).is_together();
        let targets = self.targets_of_the_campaign().into_iter();
        let mut rows = targets.filter(|one| one.target == Target::Stage(index));
        let row = rows.next().filter(|_| won)?.rect;
        let w = self.skin.width(&self.board, Face::Body, WORDS);
        // The ribbon and its margin take as much as `draw_mark` gives them.
        let x = row.right() - row.h * 3 / 4 - row.h / 2 - w;
        Some((WORDS, Rect { x, w, ..row }))
    }

    /// A map's title as its row has room for it: shorter where that word stands beside it. The
    /// whole of it is said under the rooms.
    pub fn title_in_its_row(&self, index: usize) -> String {
        let title = self.title_of(index);
        let Some((_, beside)) = self.together_at(index) else {
            return title;
        };
        let [x, _] = self.place_of(ROOMS.iter().rposition(|room| room.1 <= index).unwrap_or(0));
        let margin = self.place([0, 0, MARGIN, 0]).w;
        let room = beside.x - self.place([x, 0, 0, 0]).x - margin;
        let title = self.skin.cut_short(&self.board, Face::Body, &title, room);
        title.into_owned()
    }

    /// A ribbon at the end of a row with the medal on it, or a black one.
    fn draw_mark(&self, frame: &mut Frame, row: Rect, mark: Mark) {
        const BLUE: Rgb = [70, 104, 210];
        const BLACK: Rgb = [12, 12, 12];
        const RIM: Rgb = [150, 160, 150];
        let side = row.h * 3 / 4;
        let (x, y) = (row.right() - side - row.h / 3, row.y + (row.h - side) / 2);
        let ribbon = if mark == Mark::Lost { BLACK } else { BLUE };
        let radius = side as f64 / 2.0;
        for down in 0..side {
            for along in 0..side {
                let at = [along, down].map(|at| at as f64 + 0.5);
                let (left, up) = (at[0] - radius, at[1]);
                // Two bands that meet in the middle, where the coin hangs.
                let half = radius * 0.7 * (1.0 - up / side as f64);
                let far = (left.abs() - half).abs();
                let thick = (radius / 4.0).max(1.0);
                // A black one has a pale rim, for the felt is dark.
                let rim = mark == Mark::Lost && far < thick + (radius / 6.0).max(1.0);
                let band = far < thick;
                let coin = left.hypot(up - side as f64 * 0.66) < radius * 0.68;
                let ink = match mark.coin().filter(|_| coin) {
                    Some(coin) => coin,
                    None if band => ribbon,
                    None if rim => RIM,
                    None => continue,
                };
                fill(
                    frame,
                    Rect {
                        x: x + along,
                        y: y + down,
                        w: 1,
                        h: 1,
                    },
                    ink,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stage_is_offered_and_stands_in_one_room() {
        for stage in &STAGES {
            let offered = OFFERS.iter().any(|offer| offer.map == stage.map);
            assert!(offered, "{}", stage.map);
        }
        let mut next = 0;
        for (_, first, count) in ROOMS {
            assert_eq!(first, next);
            next += count;
        }
        assert_eq!(next, STAGES.len());
    }

    /// The owner's rules of 2027-01-02, one after another.
    #[test]
    fn a_medal_won_together_counts_and_is_marked() {
        use Mark::{Bronze, Gold, Lost, Silver};
        use Played::{Alone, Together};
        let of = |ends: &[(Mark, Played)]| {
            let add = |best: Best, (mark, played): &(Mark, Played)| best.with(*mark, *played);
            ends.iter().fold(Best::default(), add)
        };
        for (ends, mark, words) in [
            (&[(Gold, Together)][..], Gold, Some("gold, together")),
            (&[(Silver, Alone)], Silver, Some("silver")),
            // Won alone later as well, or better: the mark goes.
            (&[(Gold, Together), (Gold, Alone)], Gold, Some("gold")),
            (&[(Silver, Together), (Gold, Alone)], Gold, Some("gold")),
            // And does not come back.
            (&[(Gold, Alone), (Gold, Together)], Gold, Some("gold")),
            (&[(Gold, Alone), (Silver, Together)], Gold, Some("gold")),
            // Better together: what was won alone stands beside it.
            (
                &[(Silver, Alone), (Gold, Together)],
                Gold,
                Some("gold, together; silver alone"),
            ),
            (
                &[(Gold, Together), (Silver, Alone), (Bronze, Alone)],
                Gold,
                Some("gold, together; silver alone"),
            ),
            // A loss takes nothing away, and is not marked.
            (
                &[(Lost, Alone), (Bronze, Together)],
                Bronze,
                Some("bronze, together"),
            ),
            (
                &[(Bronze, Together), (Lost, Together)],
                Bronze,
                Some("bronze, together"),
            ),
            (&[(Lost, Together)], Lost, None),
        ] {
            let best = of(ends);
            assert_eq!(best.mark(), Some(mark), "{ends:?}");
            assert_eq!(best.words().as_deref(), words, "{ends:?}");
            let marked = words.is_some_and(|words| words.contains("together"));
            assert_eq!(best.is_together(), marked, "{ends:?}");
        }
        assert!(!counts_for_the_campaign(Played::Bot));
        // It stands in the file, and unlocks what a medal unlocks.
        let dir = std::env::temp_dir().join(format!("rt3play-marked-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut record = Record::beside(&dir);
        record.note("Go West!", Silver, Alone).unwrap();
        record.note("Go West!", Gold, Together).unwrap();
        let read = Record::beside(&dir);
        assert_eq!(read, record);
        assert_eq!((read.next(), read.medals()), (Some(1), 1));
        let words = read.best("Go West!").words();
        assert_eq!(words.as_deref(), Some("gold, together; silver alone"));
        fs::remove_dir_all(&dir).unwrap();
    }

    /// How v0.12.0 reads and writes its medals: its code, from the tag.
    mod v0_12_0 {
        use super::super::{Mark, RECORD, STAGES};
        use std::collections::BTreeMap;
        use std::fs;
        use std::path::{Path, PathBuf};

        pub struct Record {
            file: PathBuf,
            marks: BTreeMap<String, Mark>,
        }

        impl Record {
            pub fn beside(dir: &Path) -> Record {
                let file = dir.join(RECORD);
                let text = fs::read_to_string(&file).unwrap_or_default();
                let line = |line: &str| {
                    let (word, map) = line.trim().split_once(' ')?;
                    let mark = Mark::ALL.into_iter().find(|mark| mark.name() == word)?;
                    let known = STAGES.iter().any(|stage| stage.map == map.trim());
                    known.then(|| (map.trim().to_string(), mark))
                };
                let mut marks = BTreeMap::new();
                for (map, mark) in text.lines().filter_map(line) {
                    let best = marks.entry(map).or_insert(mark);
                    *best = mark.max(*best);
                }
                Record { file, marks }
            }

            pub fn mark(&self, map: &str) -> Option<Mark> {
                self.marks.get(map).copied()
            }

            pub fn note(&mut self, map: &str, mark: Mark) -> Result<(), String> {
                if self.mark(map).is_some_and(|before| before >= mark) {
                    return Ok(());
                }
                self.marks.insert(map.to_string(), mark);
                let known = STAGES.iter().filter_map(|stage| {
                    let mark = self.mark(stage.map)?;
                    Some(format!("{} {}\n", mark.name(), stage.map))
                });
                let text: String = known.collect();
                let whole = self.file.with_extension("new");
                fs::write(&whole, text)
                    .and_then(|()| rt3ctl::durable::rename_over(&whole, &self.file))
                    .map_err(|error| format!("{RECORD} could not be written: {error}"))
            }
        }
    }

    /// Whoever goes back and forth between v0.12.0 and this version loses no medal, whichever
    /// of them writes; of the marks those hold whose medal is still the same.
    #[test]
    fn no_version_loses_a_medal() {
        use Mark::{Bronze, Gold, Lost, Silver};
        use Played::{Alone, Together};
        let dir = std::env::temp_dir().join(format!("rt3play-versions-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let old = |map: &str| v0_12_0::Record::beside(&dir).mark(map);
        let words = |map: &str| Record::beside(&dir).best(map).words();
        let words = |map: &str| words(map).unwrap_or_default();
        // The older one begins.
        let mut first = v0_12_0::Record::beside(&dir);
        first.note("Go West!", Silver).unwrap();
        first.note("Texas Tea", Lost).unwrap();
        let text = fs::read(dir.join(RECORD)).unwrap();
        let mut new = Record::beside(&dir);
        assert_eq!(new.mark("Go West!"), Some(Silver));
        new.settle();
        let kept = fs::read(dir.join(RECORD)).unwrap();
        assert_eq!(kept, text, "only to look changes nothing in its file");
        // Together, then: each medal is there for the older one.
        new.note("Go West!", Gold, Together).unwrap();
        new.note("Britain", Silver, Together).unwrap();
        new.note("Dutchlantis", Bronze, Together).unwrap();
        assert_eq!(old("Go West!"), Some(Gold));
        assert_eq!(old("Britain"), Some(Silver));
        assert_eq!(old("Dutchlantis"), Some(Bronze));
        assert_eq!(old("Texas Tea"), Some(Lost));
        // It writes: a map that is new, and one better than was won together.
        let mut again = v0_12_0::Record::beside(&dir);
        again.note("Germantown", Bronze).unwrap();
        again.note("Britain", Gold).unwrap();
        again.note("Go West!", Silver).unwrap();
        assert_eq!(words("Go West!"), "gold, together; silver alone");
        assert_eq!(words("Dutchlantis"), "bronze, together");
        assert_eq!(words("Germantown"), "bronze");
        assert_eq!(words("Britain"), "gold", "another medal: the mark is gone");
        // And this one after it, with what it is told by both.
        let mut new = Record::beside(&dir);
        new.note("Central Pacific", Gold, Together).unwrap();
        new.note("Dutchlantis", Bronze, Alone).unwrap();
        assert_eq!(words("Dutchlantis"), "bronze");
        for (map, mark) in [
            ("Go West!", Gold),
            ("Britain", Gold),
            ("Germantown", Bronze),
            ("Central Pacific", Gold),
            ("Dutchlantis", Bronze),
            ("Texas Tea", Lost),
        ] {
            assert_eq!(old(map), Some(mark), "{map}");
            assert_eq!(Record::beside(&dir).mark(map), Some(mark), "{map}");
        }
        // Without the marks' file, or with one that is spoilt, the medals stand.
        for spoilt in [
            None,
            Some("gold"),
            Some("- lost Britain\n- gold Nowhere\nx y Go West!"),
        ] {
            let marks = dir.join(MARKS);
            match spoilt {
                None => fs::remove_file(&marks).unwrap(),
                Some(text) => fs::write(&marks, text).unwrap(),
            }
            assert_eq!(words("Go West!"), "gold", "{spoilt:?}");
            assert_eq!(words("Britain"), "gold", "{spoilt:?}");
        }
        // A medal that is no longer in the first file is none.
        fs::write(dir.join(RECORD), "silver Go West!\n").unwrap();
        fs::write(dir.join(MARKS), "silver gold Go West!\n- gold Britain\n").unwrap();
        assert_eq!(words("Go West!"), "silver");
        assert_eq!(Record::beside(&dir).mark("Britain"), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_best_of_each_map_is_kept_and_nothing_is_lost_by_a_line_nobody_knows() {
        let dir = std::env::temp_dir().join(format!("rt3play-campaign-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut record = Record::beside(&dir);
        assert_eq!(record.next(), Some(0));
        record
            .note("Go West!", Mark::Silver, Played::Alone)
            .unwrap();
        record.note("Go West!", Mark::Lost, Played::Alone).unwrap();
        record.note("Britain", Mark::Lost, Played::Alone).unwrap();
        let read = Record::beside(&dir);
        assert_eq!(read, record);
        assert_eq!(read.mark("Go West!"), Some(Mark::Silver));
        assert_eq!(read.mark("Britain"), Some(Mark::Lost));
        assert_eq!((read.next(), read.medals()), (Some(1), 1));
        fs::write(
            dir.join(RECORD),
            "gold Britain\r\nwhat\ngold Nowhere\nlost Britain\n",
        )
        .unwrap();
        let read = Record::beside(&dir);
        assert_eq!(read.mark("Britain"), Some(Mark::Gold));
        assert_eq!(read.medals(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }
}
