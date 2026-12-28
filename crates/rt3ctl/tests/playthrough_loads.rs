//! Scenarios whose rules ask for goods and for money, won by script with the
//! map's own freight (#381). The runs need the installation (`RT3_HOME`) and
//! skip without it.

use std::path::{Path, PathBuf};

use engine::freight::CELL_UNITS;
use engine::level::Level;
use engine::money::Deal;
use engine::rules::Verdict;
use engine::services::Serves;
use engine::session::{BuyRefusal, Refusal, Session, SessionOrder, Voice};
use engine::territory::Way;
use engine::track::{StationRefusal, STATION_CATCHMENT};
use rt3_kit::events::kind::{Haul, Measure, Medal, Period};
use rt3ctl::session_cmd::{route_order, run, Action, Opened, SessionCommand, SessionStore};

const MONTH: u64 = 30;
const YEAR: u64 = 12 * MONTH;

/// A game in a pair of files, kept after every order as the window keeps it.
struct Game {
    home: PathBuf,
    dir: PathBuf,
    opened: Option<Opened>,
    /// Its stations stand where most of a town is in reach, and not at the town's marker.
    well_placed: bool,
    /// Whether each station has the size of its town, as far as the money goes.
    by_town: bool,
    /// Whether idle money goes into a mine or a farm that pays, as the scripted player's does:
    /// a line between two towns alone does not carry a company through its lean years.
    invests: bool,
}

impl Drop for Game {
    fn drop(&mut self) {
        self.opened = None;
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Game {
    /// A new game of a map with costs, on *Normal*.
    fn new(home: &Path, map: &str, tag: &str) -> Game {
        Game::on(Level::Normal, home, map, tag, 7)
    }

    /// The seed says what stands in the towns, and so what a line between two carries.
    fn on(level: Level, home: &Path, map: &str, tag: &str, seed: u64) -> Game {
        let dir = std::env::temp_dir().join(format!("rt3ctl-loads-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let mut game = Game {
            home: home.to_path_buf(),
            dir,
            opened: None,
            well_placed: false,
            by_town: false,
            invests: false,
        };
        let [checkpoint, log] = game.files();
        // It says on the console why it fails, and then there is nothing to open.
        let _ = run(SessionCommand {
            checkpoint,
            log,
            path: Some(game.home.clone()),
            json: false,
            action: Action::InitMapOn {
                level,
                map: map.to_string(),
                months: 600,
                seed,
                computer_players: 0,
            },
        });
        game.open();
        game
    }

    fn files(&self) -> [PathBuf; 2] {
        ["session.json", "orders.jsonl"].map(|name| self.dir.join(name))
    }

    fn open(&mut self) {
        self.opened = None;
        let [checkpoint, log] = self.files();
        let opened = SessionStore::open(checkpoint, log, Some(self.home.clone()));
        self.opened = Some(
            opened
                .map_err(|refusal| refusal.to_string())
                .expect("opens"),
        );
    }

    fn session(&self) -> &Session {
        &self.opened.as_ref().expect("open").session
    }

    fn order(&mut self, order: SessionOrder) {
        let Opened { session, store, .. } = self.opened.as_mut().expect("open");
        store
            .save(session)
            .map_err(|r| r.to_string())
            .expect("kept");
        session.apply(order.clone()).expect("applied");
        let kept = store.commit(session, &order);
        kept.map_err(|r| r.to_string()).expect("kept");
    }

    /// Steps so many ticks, with the first answer to what the map asks on the way, and
    /// builds what the trains lack each quarter.
    fn step(&mut self, ticks: u64) {
        let end = self.session().tick() + ticks;
        while self.session().tick() < end {
            let left = end - self.session().tick();
            self.step_once(left.min(3 * MONTH));
            self.serve();
            if self.invests {
                self.invest();
            }
        }
    }

    fn step_once(&mut self, ticks: u64) {
        let end = self.session().tick() + ticks;
        loop {
            let session = &mut self.opened.as_mut().expect("open").session;
            session.step_ticks(end - session.tick());
            let Some(asked) = session.asked() else {
                assert_eq!(session.tick(), end);
                return;
            };
            let event = asked.event.id;
            self.order(SessionOrder::AnswerChoice { event, answer: 1 });
        }
    }

    /// Saves the game and opens it again: the same game.
    fn save_and_open(&mut self) {
        let Opened { session, store, .. } = self.opened.as_mut().expect("open");
        store
            .save(session)
            .map_err(|r| r.to_string())
            .expect("kept");
        let digest = session.state_digest();
        self.open();
        assert_eq!(self.session().state_digest(), digest);
    }

    /// A station as near to a town as one can stand, or where it has most of it in reach.
    ///
    /// The nearest place can be shut in by houses. So of the few that come first the one is
    /// taken from which track costs least to the station `from`, or for a first one to a
    /// station at the town `to`, as a player looks for it with the mouse.
    fn station(&mut self, town: &str, from: Option<usize>, to: Option<&str>) {
        let session = self.session();
        let places = session.places();
        let centre = places.iter().find(|p| p.name == town).expect("a town").at;
        let mut points: Vec<[f64; 2]> = (-20_i32..=20)
            .flat_map(|dx| (-20_i32..=20).map(move |dz| (dx, dz)))
            .map(|(dx, dz)| [dx, dz].map(|cells| f64::from(cells) * 23.0))
            .map(|[dx, dz]| [centre[0] + dx, centre[1] + dz])
            .collect();
        let away = |point: &[f64; 2]| engine::track::distance(*point, centre);
        points.sort_by(|a, b| away(a).total_cmp(&away(b)));
        if self.well_placed {
            points.retain(|point| away(point) <= STATION_CATCHMENT);
            let freight = session.freight().expect("freight");
            let buildings: Vec<([f64; 2], u32)> = (freight.standing())
                .map(|(_, one)| ([one.x, one.z].map(|at| at * CELL_UNITS), one.size))
                .collect();
            // A small station sells from the cells within five of its own.
            let in_reach = |point: &[f64; 2]| -> u32 {
                let near = |at: [f64; 2]| engine::track::distance(at, *point) <= 5.0 * CELL_UNITS;
                let there = buildings.iter().filter(|(at, _)| near(*at));
                there.map(|(_, size)| size).sum()
            };
            // Of equals the one nearest to the marker comes first.
            points.sort_by_key(|point| std::cmp::Reverse(in_reach(point)));
        }
        let size = session.size_for_town(centre).filter(|_| self.by_town);
        let build = |at: [f64; 2]| SessionOrder::BuildTracksideStation {
            at,
            heading: 0.0,
            size: size.unwrap_or_default(),
        };
        let mut sites: Vec<[f64; 2]> = Vec::new();
        for at in points {
            let apart = |one: &[f64; 2]| engine::track::distance(*one, at) >= CELL_UNITS;
            if sites.len() < 8
                && sites.iter().all(apart)
                && session.check_trackside_station(at, 0.0).is_ok()
            {
                sites.push(at);
            }
        }
        // What is left when it stands and its line is laid.
        let left = |at: [f64; 2]| -> Option<f64> {
            let mut tried = session.clone();
            tried.apply(build(at)).ok()?;
            let own = tried.built_stations().len();
            let other = match (from, to) {
                (Some(from), _) => from,
                (None, Some(to)) => {
                    let to = places.iter().find(|p| p.name == to)?.at;
                    let there = tried.station_near(to, 0.0, 8.0 * CELL_UNITS)?;
                    let other = SessionOrder::BuildTracksideStation {
                        at: there,
                        heading: 0.0,
                        size: size.unwrap_or_default(),
                    };
                    tried.apply(other).ok()?;
                    tried.built_stations().len()
                }
                (None, None) => return Some(0.0),
            };
            let way = route_order(&tried, own, other).ok()?;
            tried.apply(way).ok()?;
            Some(tried.player().cash)
        };
        let mut best: Option<(f64, [f64; 2])> = None;
        for at in &sites {
            if let Some(left) = left(*at) {
                if best.is_none_or(|(most, _)| left > most) {
                    best = Some((left, *at));
                }
            }
        }
        let first = sites.first().copied();
        let at = best.map(|(_, at)| at).or(first);
        let at = at.unwrap_or_else(|| panic!("a site near {town}"));
        self.order(build(at));
    }

    /// Track between two stations, numbered from 1.
    fn track(&mut self, from: usize, to: usize) {
        let order = route_order(self.session(), from, to).expect("a way");
        self.order(order);
    }

    /// A line through some towns and a train of 8 cars up and down it.
    fn line(&mut self, towns: &[&str], locomotive: &str) {
        for (index, town) in towns.iter().enumerate() {
            let before = index.checked_sub(1).map(|_| index);
            self.station(town, before, towns.get(index + 1).copied());
        }
        for station in 1..towns.len() {
            self.track(station, station + 1);
        }
        self.train(1, locomotive);
    }

    /// Another train of 8 cars up and down the line, by its number. What is short for it the
    /// bank or the exchange gives: a line round the houses (`obstacles` 1) can take it all.
    fn train(&mut self, train: usize, locomotive: &str) {
        let cars = vec!["Boxcar".to_string(); 8];
        let dear = |game: &Game| {
            let refused = game.session().check_buy(locomotive, &cars);
            matches!(refused, Err(BuyRefusal::TooExpensive(_)))
        };
        while dear(self) && (self.try_deal(Deal::IssueBond) || self.try_deal(Deal::IssueShares)) {}
        self.order(SessionOrder::BuyTrain {
            locomotive: locomotive.to_string(),
            cars: cars.clone(),
        });
        self.send(train);
    }

    /// Sends a train up and down the whole line that the first station is on.
    fn send(&mut self, train: usize) {
        let places = self.session().station_places();
        let chain = |id: usize| places.iter().find(|p| p.station == id).map(|p| p.chain);
        let ids: Vec<usize> = (self.session().built_stations().iter())
            .map(|station| station.id)
            .collect();
        let line = chain(ids[0]);
        let ids: Vec<usize> = ids.into_iter().filter(|id| chain(*id) == line).collect();
        let back = ids.iter().rev().skip(1);
        self.order(SessionOrder::AssignSchedule {
            train,
            stops: ids.iter().chain(back).copied().collect(),
            dwell_ticks: 5,
        });
    }

    /// What the trains need of towers and sheds, where the window's guide asks for them.
    fn serve(&mut self) {
        for serves in Serves::ALL {
            for train in self.trains() {
                while let Some((spot, flipped)) = self.session().next_service(train, serves) {
                    let price = self.session().service_price(serves).unwrap_or(0.0);
                    // A quarter later there may be money for it. A shed is dear and can wait
                    // for what stays in hand.
                    let least = match serves {
                        Serves::Tower => price,
                        Serves::Shed => 4.0 * price,
                    };
                    if least > self.session().player().cash {
                        return;
                    }
                    self.order(SessionOrder::BuildService {
                        serves,
                        path: spot.path,
                        at: spot.at,
                        flipped,
                    });
                }
            }
        }
    }

    /// Buys the mine or the farm that brings most for its price, a tenth of it a year and more,
    /// and keeps $100,000 for the trains.
    fn invest(&mut self) {
        let cash = self.session().player().cash - 100_000.0;
        let industries = self.session().industries();
        let yields = |one: &engine::session::IndustryView| {
            one.last_year() / one.price.map_or(f64::INFINITY, |price| price as f64)
        };
        let can = |one: &&engine::session::IndustryView| {
            one.trade.unaided && one.owned.is_none() && one.price.is_some_and(|p| p as f64 <= cash)
        };
        let best = industries.iter().filter(can);
        let best = best.max_by(|a, b| yields(a).total_cmp(&yields(b)));
        let best = best.filter(|one| yields(one) >= 0.1).map(|one| one.works);
        if let Some(works) = best {
            if self.session().check_buy_industry(works).is_ok() {
                self.order(SessionOrder::BuyIndustry { works });
            }
        }
    }

    /// Makes a deal if the bank or the exchange takes it. Whether it did.
    fn try_deal(&mut self, deal: Deal) -> bool {
        let order = SessionOrder::Deal(deal);
        let takes = self.session().clone().apply(order.clone()).is_ok();
        if takes {
            self.order(order);
        }
        takes
    }

    /// Borrows until so much is in hand, as far as the bank goes along.
    fn borrow_up_to(&mut self, cash: f64) {
        while self.session().player().cash < cash && self.try_deal(Deal::IssueBond) {}
    }

    fn trains(&self) -> Vec<usize> {
        self.session().trains().iter().map(|one| one.id).collect()
    }

    fn hauled(&self, cargo: &str) -> f64 {
        let hauled = self
            .session()
            .hauled(Some(cargo.as_bytes()), Period::LifeToDate);
        hauled.expect("a freight cargo")
    }
}

fn home() -> Option<PathBuf> {
    let home = std::env::var_os("RT3_HOME").map(PathBuf::from);
    if home.is_none() {
        eprintln!("RT3_HOME unset; skipping the games won with freight");
    }
    home
}

/// Bronze at the end of 1890 for 50 loads of clothing, 25 years after the start.
#[test]
fn ireland_is_won_by_hauling_clothing() {
    let Some(home) = home() else { return };
    let mut game = Game::new(&home, "Ireland", "won");
    // With small stations the player lost the company before the medal, once a train
    // stood no longer than its work takes and burnt as the original's does (`trains` 6).
    game.by_town = true;
    // Without a farm that pays the company was lost in its lean years once new houses drew no
    // more than their share of travellers (`freight` 5).
    game.invests = true;
    let bronze = Verdict::Won(Medal::Bronze);
    assert!(game.session().can_judge(bronze));
    // A mill's clothing to a town that pays more for it. Londonderry had one until the towns
    // were drawn as the original's (#616).
    game.line(&["Dundalk", "Navan"], "Firefly Loco");
    assert!(game
        .session()
        .aboard()
        .iter()
        .any(|l| l.cargo == "Clothing"));
    // Replace the Firefly before the lean years. With the new rival routes
    // the board can dismiss a player who waits until year twelve.
    game.step(2 * YEAR);
    // Dublin pays the most for it. The way there leads round houses since track no longer runs
    // through them (`obstacles` 1), and asks for more than the line has put by. Twelve years on
    // they shut in both ends of the line, since storms slow its trains (`weather` 1).
    game.borrow_up_to(800_000.0);
    game.station("Dublin", Some(2), None);
    game.track(2, 3);
    game.step(3 * YEAR);
    game.order(SessionOrder::RetireTrain { train: 1 });
    game.train(2, "Fairlie Loco");
    // Trains do not stand where they have nothing to do (`trains` 8), so one carries less at a
    // time: here a second one, and the way on to Dublin, bring the 50 loads.
    game.train(3, "Fairlie Loco");
    // Saved with goods aboard and opened again, twelve years on.
    game.step(7 * YEAR + 40);
    game.save_and_open();
    assert!(game.hauled("Clothing") > 10.0);
    let revenue = game.session().player().revenue;
    let trips = game.session().trip_receipts();
    let paid: f64 = trips.iter().map(|trip| trip.fare).sum();
    // What the trip under way has brought to its first stop is not yet in a
    // receipt.
    assert!(paid <= revenue && trips.len() > 10, "{paid} of {revenue}");

    // Two trains keep the line working through the medal deadline (#433). One brought 45 of
    // the 50 loads on *Normal* with the others' new lines (#577, #538).
    for pair in [[4, 5], [6, 7]] {
        for old in game.trains() {
            game.order(SessionOrder::RetireTrain { train: old });
        }
        for train in pair {
            game.train(train, "Duke Class 4-4-0 Loco");
        }
        game.step(6 * YEAR);
    }
    game.step(26 * YEAR - game.session().tick() - 1);
    assert_eq!(game.session().outcome().describe(), "pending");
    assert!(
        game.hauled("Clothing") >= 50.0,
        "{}",
        game.hauled("Clothing")
    );
    game.step(1);
    let outcome = game.session().outcome().describe();
    assert_eq!(outcome, "bronze in December 1890");
    game.save_and_open();
    assert_eq!(game.session().outcome().describe(), outcome);
}

/// Without the 50 loads there is no medal, whatever else was hauled.
#[test]
fn ireland_is_lost_without_clothing() {
    let Some(home) = home() else { return };
    let mut game = Game::new(&home, "Ireland", "lost");
    game.step(26 * YEAR);
    assert_eq!(game.session().outcome().describe(), "lost in January 1891");
}

/// *Louisiana* asks its bronze for $5M in cash and New Orleans joined to
/// St. Louis as 1900 ends. A line in Texas earns the money in thirty years,
/// and the long line is laid at the last.
#[test]
fn louisiana_is_won_with_what_a_train_earns() {
    let Some(home) = home() else { return };
    let mut game = Game::new(&home, "Louisiana", "money");
    // Towns are as wide as the original's (#616): a small station at the marker has half of
    // one in reach, and with towers and a shed to pay for (#613) its line comes to nothing.
    game.well_placed = true;
    for medal in [Medal::Gold, Medal::Silver, Medal::Bronze] {
        assert!(game.session().can_judge(Verdict::Won(medal)), "{medal:?}");
    }
    // Track goes round houses (`obstacles` 1), nobody lends here, and the line that stood here,
    // from Beaumont by Houston to Austin, left nothing for its train. Of the lines looked at
    // this one earns most: it begins small and goes on to Mobile once that is paid for.
    let engine = "American 4-4-0 Loco";
    game.line(&["Baton Rouge", "New Orleans"], engine);
    game.train(2, engine);
    // The goal's other end, while there is room: in thirty years houses come to stand on every
    // place of the town, but not on track or beside it.
    game.station("St. Louis", None, None);
    let mut bought = 2;
    let mut wanted = 2;
    for year in 1..=30 {
        game.step(YEAR);
        if wanted == 2 && game.session().player().cash > 1_000_000.0 {
            game.station("Mobile", Some(2), None);
            game.track(2, 4);
            for train in game.trains() {
                game.send(train);
            }
            wanted = 3;
        }
        // Halfway new locomotives take the place of the old ones, whose keep has more than
        // doubled by then (#413). One that crashes before is replaced within the year.
        if year == 15 {
            for train in game.trains() {
                game.order(SessionOrder::RetireTrain { train });
            }
        }
        // Once it is off the market the fastest that costs no more than twice as much.
        let offers = game.session().on_sale().expect("a market");
        let same = offers.iter().find(|one| one.name == engine);
        let cheap = offers.iter().filter(|one| one.price <= 80_000.0);
        let fastest = cheap.max_by(|a, b| a.top_speed.total_cmp(&b.top_speed));
        let next = same.or(fastest).expect("a locomotive").name.clone();
        while game.trains().len() < wanted {
            bought += 1;
            game.train(bought, &next);
        }
    }
    assert_eq!(wanted, 3, "it came to Mobile");
    game.step(10 * MONTH);
    let cash = game.session().player().cash;
    assert!(cash > 8_000_000.0, "{cash}");
    let loads = game.session().hauled(None, Period::LifeToDate).unwrap();
    // Some $20,000 a load, near the difference of $20 to $60K between places.
    let each = game.session().player().revenue / loads;
    assert!(
        (10_000.0..60_000.0).contains(&each),
        "{each} for {loads} loads"
    );
    game.track(2, 3);
    assert_eq!(game.session().outcome().describe(), "pending");
    game.step(2 * MONTH);
    assert_eq!(
        game.session().outcome().describe(),
        "bronze in December 1900"
    );
}

/// *Texas Tea* asks for coffee from Mexico, which is closed until its rights are
/// bought for $1,000,000. What comes from Monterrey counts, and what goes on from
/// Laredo, in the United States, does not.
#[test]
fn texas_tea_counts_the_coffee_that_comes_from_mexico() {
    let Some(home) = home() else { return };
    const MEXICO: i32 = 2;
    // Its lines take all the money there is, and track costs least on *Easy*.
    // The play lives by luck: with coffee in reach at the start, a raid that comes, and money
    // left for the line after it 3 of the starts 7 to 24 bring it to the end, 10, 19 and 22.
    // Before the raid was waited for it was one of the starts 7 to 29, 8, and by `freight` 5
    // none. With every building where the original puts it (`opening` 2) 2 of the starts 7 to
    // 30 do, 19 and 29: in 10, which stood here, the raid takes the trains and all the money.
    let mut game = Game::on(Level::Easy, &home, "Texas Tea", "coffee", 19);
    let silver = Verdict::Won(Medal::Silver);
    assert!(game.session().can_judge(silver));
    // Its gold asks for the player's own worth, which such a game has since #403.
    assert!(game.session().can_judge(Verdict::Won(Medal::Gold)));

    // Monterrey lies in Mexico: refused, and nothing changes.
    let session = game.session();
    let town = |name: &str| {
        let places = session.places();
        places.iter().find(|p| p.name == name).expect("a town").at
    };
    let map = session.territories().expect("territories");
    let country = |name: &str| map.at(town(name)).expect("on the map").name.clone();
    assert_eq!(country("Monterrey"), "Mexico");
    assert_eq!(country("Laredo"), "United States");
    let at = town("Monterrey");
    let mut tried = session.clone();
    let refused = tried.apply(SessionOrder::BuildTracksideStation {
        at,
        heading: 0.0,
        size: Default::default(),
    });
    let Err(Refusal::Station(StationRefusal::NoRights(none))) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(
        (none.name.as_str(), none.price),
        ("Mexico", Some(1_000_000))
    );

    // The company of a founder with $100,000 has $1,100,000: the line takes a bond and
    // new shares beside it.
    for deal in [Deal::IssueBond, Deal::IssueShares, Deal::IssueShares] {
        game.order(SessionOrder::Deal(deal));
    }
    let session = game.session();
    let (cash, worth) = (session.player().cash, session.assets().book_value());
    game.order(SessionOrder::BuyAccess { territory: MEXICO });
    let session = game.session();
    assert_eq!(session.player().cash, cash - 1_000_000.0);
    assert_eq!(session.assets().book_value(), worth - 1_000_000.0);
    game.save_and_open();

    // The coffee grows beside Monterrey's marker; at Laredo most of the town is wanted.
    game.station("Monterrey", None, Some("Laredo"));
    game.well_placed = true;
    game.station("Laredo", Some(1), None);
    game.track(1, 2);
    game.train(1, "American 4-4-0 Loco");
    let coffee = |game: &Game, way| {
        let hauled = |id| {
            let session = game.session();
            session.hauled_by(id, way, Some(b"Coffee"), Period::LifeToDate)
        };
        [hauled(1), hauled(MEXICO)].map(|loads| loads.expect("counted"))
    };
    assert!(game.session().aboard().iter().any(|l| l.cargo == "Coffee"));
    game.train(2, "American 4-4-0 Loco");
    game.step(40);
    game.save_and_open();
    // More shares in the next years: towers and a shed are to be paid for too, and the raid
    // to come.
    for _ in 0..2 {
        game.step(YEAR);
        for _ in 0..2 {
            game.try_deal(Deal::IssueShares);
        }
    }
    game.step(2 * YEAR);
    let [_, brought] = coffee(&game, Way::From);
    assert!(brought > 3.0, "{brought}");
    // It may carry what Laredo has too, but no coffee goes to Mexico.
    let all = game.hauled("Coffee");
    assert!((coffee(&game, Way::To)[0] - all).abs() < 1e-3);

    // *Mexicans Destroy Rail Lines!*: the map's event 26 takes all track in Mexico, once, in
    // one week of 700 or so with a line over the border. The station at its end goes with it
    // (#585). It is waited for: within the first four years it comes with a third of the
    // starts.
    let raid = |session: &Session| {
        let mut news = session.news().iter();
        news.any(|said| said.voice == Voice::Event(26))
    };
    while !raid(game.session()) {
        game.step(MONTH);
        assert!(game.session().month() < 20 * 12, "no raid");
    }
    let stations = game.session().built_stations().iter();
    let labels: Vec<&str> = stations.map(|one| one.label.as_str()).collect();
    assert_eq!(labels, ["Laredo Station"]);
    // A train that stood on that track goes with it; on the towns of #616 neither did. What is
    // there pays for the line again, once a new year has brought some of it, and for a train
    // in the place of a lost one.
    game.well_placed = false;
    while game.session().player().cash < 450_000.0 {
        // If the raid took the trains too, nothing earns until the line is there again: so it
        // is paid with a loan or with shares, as long as anybody gives for them.
        if game.try_deal(Deal::IssueBond) || game.try_deal(Deal::IssueShares) {
            continue;
        }
        game.step(MONTH);
        assert!(game.session().month() < 30 * 12, "no money for the line");
    }
    game.station("Monterrey", Some(1), None);
    game.track(1, 2);
    let mut new = 3;
    while game.trains().len() < 2 {
        // It gets its way below, with the others. What was bought at first may be sold no more.
        let sold = game.session().on_sale().expect("a market");
        let same = sold.iter().find(|one| one.name == "American 4-4-0 Loco");
        let locomotive = same.unwrap_or(&sold[0]).name.clone();
        game.order(SessionOrder::BuyTrain {
            locomotive,
            cars: vec!["Boxcar".to_string(); 8],
        });
        new += 1;
    }
    let ids: Vec<usize> = game
        .session()
        .built_stations()
        .iter()
        .map(|s| s.id)
        .collect();
    let [laredo, monterrey] = ids[..] else {
        panic!("{ids:?}");
    };
    for train in game.trains() {
        game.order(SessionOrder::AssignSchedule {
            train,
            stops: vec![monterrey, laredo],
            dwell_ticks: 5,
        });
    }

    // A line on from Laredo takes some of it to San Antonio, once there is money for it and
    // for a train: some $510,000 and up to $180,000.
    while game.session().player().cash < 750_000.0 {
        game.step(MONTH);
        assert!(game.session().month() < 30 * 12, "the line earns nothing");
    }
    game.station("San Antonio", Some(1), None);
    game.track(1, 3);
    let sold = game.session().on_sale().expect("a market");
    game.order(SessionOrder::BuyTrain {
        locomotive: sold[0].name.clone(),
        cars: vec!["Boxcar".to_string(); 8],
    });
    let on = game.session().built_stations()[2].id;
    game.order(SessionOrder::AssignSchedule {
        train: new,
        stops: vec![laredo, on],
        dwell_ticks: 5,
    });
    let thirty = |game: &Game| {
        let standing = game.session().standing(silver);
        let one = standing.iter().find(|one| {
            matches!(
                one.condition.measure,
                Measure::CargoLoads(Haul::FromTerritory, ..)
            )
        });
        let one = one.expect("coffee is asked for");
        (one.value.expect("known"), one.holds)
    };
    let mut next = new;
    while thirty(&game).1 != Some(true) || coffee(&game, Way::From)[0] <= 1.0 {
        game.step(MONTH);
        // Trains crash sooner or later: another goes to Monterrey for the last of them.
        if game.session().trains().iter().all(|train| train.id == 3) {
            let offers = game.session().on_sale().expect("a market");
            game.order(SessionOrder::BuyTrain {
                locomotive: offers[0].name.clone(),
                cars: vec!["Boxcar".to_string(); 8],
            });
            game.order(SessionOrder::AssignSchedule {
                train: next,
                stops: vec![monterrey, laredo],
                dwell_ticks: 5,
            });
            next += 1;
        }
        assert!(
            game.session().month() < 30 * 12,
            "{:?}",
            coffee(&game, Way::From)
        );
    }
    let [on, from] = coffee(&game, Way::From);
    println!(
        "30 loads by month {}: {from} from Mexico, {on} on from Laredo",
        game.session().month()
    );
    assert!(on > 1.0, "coffee went on from Laredo: {on}");
    assert_eq!(thirty(&game).0, from as i64, "and is not counted");
    assert!((game.hauled("Coffee") - from - on).abs() < 1e-2);
    game.save_and_open();
    assert_eq!(game.session().outcome().describe(), "pending");
}
