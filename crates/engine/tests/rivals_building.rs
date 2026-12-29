//! Chairmen who found companies and companies that lay lines (#431), over a made-up country
//! of four towns in a row: when one is founded and with what, where its first line and the next
//! run, what it keeps off, what a map forbids, and that a game with it is replayed.

mod ore;

use std::collections::BTreeMap;

use engine::bridge::BridgeKind;
use engine::carriage::Opening as Goods;
use engine::company::{CompanyRules, CompetitorPolicy};
use engine::freight::{BuildingKind, Freight, FreightMap, Ground, Land, Placed};
use engine::market::{Market, Model};
use engine::money::Opening;
use engine::prices::{LocomotivePrice, Prices};
use engine::pull::{Car, Engine, Stock};
use engine::rivals::Rivals;
use engine::rules::Rules;
use engine::session::{
    CompanyNews, Place, RivalView, ScenarioRules, Session, SessionOrder, SessionRules, Voice,
    RULES_VERSION,
};
use engine::standing::Carrier;
use engine::territory::{Territories, Territory};
use engine::track::{
    distance, path_length, station_track, BuildTrackPath, Join, OpenWater, Rivers, StationRefusal,
    TrackSite, WorldPoint, STATION_CATCHMENT,
};
use engine::world::World;
use ore::{map, opened, TPM};
use rt3_kit::companies::Line;
use rt3_kit::events::kind::{Action, Belongings, Measure};
use rt3_kit::events::scenario::{
    Comparison, Condition, Display, Effect, EffectList, Join as Fold, Mode, Operand, Operation,
    Scenario, ScenarioEvent, Target, Territory as Filter, Tested, Trigger,
};
use rt3_kit::money::Bars;
use rt3_kit::rivals::{self as kit, Building, Rival};
use rt3_kit::terrain::HeightGrid;
use rt3_kit::trees::Trees;
use rt3_kit::typed::Power;

const COLS: usize = 140;
const ROWS: usize = 60;
const YEAR: u64 = 12 * TPM;
/// The towns, by the cell they stand in. The last lies alone in a corner of the map.
const TOWNS: [(&str, [f64; 2]); 4] = [
    ("Ashton", [20.0, 30.0]),
    ("Brook", [45.0, 30.0]),
    ("Corley", [75.0, 32.0]),
    ("Dale", [105.0, 30.0]),
];
const JAY: u32 = 2;
/// Before the seventh version of the rules a founder took the one line there was. The tests
/// of what a line keeps off have countries with one.
const ONE_LINE_IS_ENOUGH: u32 = 6;

fn at(cell: [f64; 2]) -> WorldPoint {
    cell.map(|part| part * 92.0)
}

/// Every town has a mine and houses that want its ore, the first two the most.
fn goods(towns: &[(&str, [f64; 2])]) -> Goods {
    let mine = map(200.0);
    let land = Land {
        cols: COLS,
        rows: ROWS,
        heights: vec![10.0; COLS * ROWS],
        classes: vec![0; COLS * ROWS],
    };
    let mut buildings = Vec::new();
    for (index, (_, [x, z])) in towns.iter().enumerate() {
        let size = [4, 4, 2, 2, 4][index];
        let kind = index % 2;
        for (kind, aside) in [(kind, -2.0), (1, 2.0)] {
            buildings.push(Placed {
                kind,
                x: *x,
                z: z + aside,
                size,
                town: 0,
            });
        }
    }
    let kinds: Vec<BuildingKind> = mine.kinds.clone();
    let map = FreightMap {
        ground: Ground::new(&land).expect("ground"),
        kinds,
        buildings,
        ..mine
    };
    let mut freight = Freight::new(map, 3, 1).expect("freight");
    freight.warm_up();
    opened(freight)
}

fn market() -> Market {
    let model = Model {
        name: "Quick".to_string(),
        title: "Quick".to_string(),
        id: "Quick".to_string(),
        years: [1_800, 1_990],
        power: Power::Steam,
        top_speed: 40.0,
        price: 30_000.0,
        upkeep: 6_000.0,
        allowed: true,
        in_region: true,
    };
    Market {
        models: vec![model],
        any_time: false,
        trees: Trees {
            counts: vec![0; ROWS * COLS],
            cols: COLS,
        },
    }
}

fn stock() -> Stock {
    let quick = Engine {
        name: "Quick".to_string(),
        id: "Quick".to_string(),
        power: Power::Steam,
        top_speed: 40.0,
        weight: 40.0,
        free: 80.0,
        fiftieth: 4.0,
        gathers: 4,
        reliability: 5,
        fuel: 6.0,
    };
    Stock {
        extras: Default::default(),
        engines: vec![quick],
        cars: vec![Car {
            kind: "HOPPER".to_string(),
            years: [1800, 9999],
            weight: 10.0,
        }],
        cargo: BTreeMap::from([("Ore".to_string(), "HOPPER".to_string())]),
    }
}

/// One chairman with $100,000, who is as the usual one.
fn jay() -> kit::Rivals {
    kit::Rivals {
        player_company: 1,
        players: vec![Rival {
            id: JAY,
            name: "Jay Doe".to_string(),
            cash: 100_000,
            held: Vec::new(),
            character: 0,
        }],
        ..kit::Rivals::default()
    }
}

/// What a test has otherwise than the usual country.
#[derive(Default, Clone)]
struct Country {
    /// Water in these columns of the terrain, which is 0 high there.
    river: Option<std::ops::Range<usize>>,
    /// The ground is 400 high from this column on, and rises to that within one cell.
    cliff: Option<usize>,
    /// A river above sea level in these columns, which only the map's own table shows.
    brook: Option<std::ops::Range<usize>>,
    /// A dry valley in these columns, 85 deep, with sides one cell wide.
    gorge: Option<std::ops::Range<usize>>,
    /// Closed land from this column on.
    closed: Option<usize>,
    events: Vec<ScenarioEvent>,
    limited: bool,
    version: Option<u32>,
    /// A fifth town.
    more: Option<(&'static str, [f64; 2])>,
    seed: Option<u64>,
}

fn begun(rivals: kit::Rivals, country: Country) -> Session {
    let wet = |col: usize| (country.river.as_ref()).is_some_and(|river| river.contains(&col));
    let world = World {
        map_name: "synthetic".to_string(),
        terrain: HeightGrid {
            offset: 0,
            rows: ROWS,
            cols: COLS,
            heights: (0..ROWS * COLS)
                .map(|cell| match cell % COLS {
                    col if wet(col) => 0.0,
                    col if country.cliff.is_some_and(|cliff| col >= cliff) => 400.0,
                    col => match &country.gorge {
                        Some(gorge) if !gorge.contains(&col) => 95.0,
                        _ => 10.0,
                    },
                })
                .collect(),
            nan_cells: 0,
            zero_cells: 0,
        },
        city_records: 0,
        building_records: 0,
        cargo: Vec::new(),
    };
    let rules = SessionRules {
        ticks_per_month: TPM as u32,
        months: 2_000,
        seed: country.seed.unwrap_or(5),
        company: CompanyRules::default(),
        policy: CompetitorPolicy::default(),
    };
    let prices = Prices {
        station: 50_000.0,
        track_per_unit: 10.0,
        fare_per_car_unit: 20.0,
        upkeep_per_year: 0.05,
        locomotives: vec![LocomotivePrice {
            name: "Quick".to_string(),
            price: 30_000.0,
            upkeep: 6_000.0,
        }],
    };
    let towns: Vec<_> = TOWNS.into_iter().chain(country.more).collect();
    let places = towns.iter().map(|(name, cell)| Place {
        name: name.to_string(),
        at: at(*cell),
    });
    let closed = country.closed.unwrap_or(COLS);
    let land = |id, name: &str, restricted| Territory {
        id,
        name: name.to_string(),
        restricted,
        price: 50_000,
        drawn_as: id,
    };
    let cells = (0..ROWS * COLS).map(|cell| if cell % COLS < closed { 1 } else { 2 });
    let lands = Territories::new(
        vec![land(1, "Home", false), land(2, "Abroad", true)],
        cells.collect(),
        COLS,
    );
    let scenario = ScenarioRules {
        version: RULES_VERSION,
        rules: Rules::new(Scenario {
            events: country.events,
            end_offset: 0,
        }),
        cities: BTreeMap::new(),
        territories: vec![1, 2],
    };
    let money = Opening {
        cash: 100_000,
        company: None,
        railway: false,
        // An idle player keeps their company here, or most of these would end early.
        bars: Bars {
            dismissal: true,
            ..Bars::default()
        },
    };
    let version = country.version.unwrap_or(engine::rivals::RIVALS_VERSION);
    let brook = country.brook.map(|brook| {
        let cells = (0..ROWS * COLS).map(|cell| [false, brook.contains(&(cell % COLS))]);
        let open = OpenWater::new(vec![false; ROWS * COLS], COLS).expect("a table");
        (open, Rivers::new(cells.collect(), COLS).expect("a table"))
    });
    let rivals = Rivals::of_version(rivals, version);
    Session::from_map(world, 1840, rules)
        .and_then(|session| session.with_prices(prices))
        .and_then(|session| match brook {
            None => Some(session),
            // As a game is begun: the table of rivers is for those who go by it.
            Some((open, _)) if version < 9 => session.with_bridges(open),
            Some((open, rivers)) => session.with_bridges(open)?.with_rivers(rivers),
        })
        .and_then(|session| session.with_freight(goods(&towns)))
        .and_then(Session::with_trains)
        .and_then(|session| session.with_pull(stock()))
        .and_then(|session| session.with_territories(lands.expect("two lands")))
        .and_then(|session| session.with_market(market()))
        .and_then(Session::with_events)
        .and_then(|session| match country.limited {
            true => session.with_track_limit(),
            false => Some(session),
        })
        .and_then(|session| session.with_money(money))
        .and_then(|session| session.with_track_site(TrackSite::default()))
        .and_then(|session| session.with_places(places.collect()))
        .and_then(|session| match rivals {
            Some(rivals) => session.with_rivals(rivals),
            None => Some(session),
        })
        .and_then(|session| session.with_rules(scenario))
        .expect("a game")
}

fn game() -> Session {
    begun(jay(), Country::default())
}

fn told(session: &Session) -> Vec<(CompanyNews, String)> {
    let news = session.news().iter();
    news.filter_map(|said| match said.voice {
        Voice::Company(news) => Some((news, said.date.to_string())),
        _ => None,
    })
    .collect()
}

fn only(session: &Session) -> RivalView<'_> {
    let mut all = session.rivals();
    assert_eq!(all.len(), 1);
    all.remove(0)
}

/// Runs until somebody founded a company.
fn founded(session: &mut Session) {
    for _ in 0..2 * YEAR {
        session.step();
        if !session.rivals().is_empty() {
            return;
        }
    }
    panic!("nobody founds a company");
}

fn order(session: &mut Session, order: SessionOrder) {
    session.apply(order).expect("applied");
}

fn station(session: &mut Session, at: WorldPoint) -> usize {
    order(
        session,
        SessionOrder::BuildTracksideStation {
            at,
            heading: 0.0,
            size: Default::default(),
        },
    );
    session.built_stations().last().expect("built").id
}

#[test]
fn a_chairman_founds_a_company_and_opens_a_line() {
    let mut session = game();
    let own = session.player().cash;
    session.step_ticks(TPM);
    assert!(
        session.rivals().is_empty(),
        "no one does in the first 45 days"
    );
    founded(&mut session);
    // Within the first 270 days.
    assert!(session.tick() < 11 * TPM, "{}", session.tick());
    let one = only(&session);
    assert_eq!(
        (one.id, one.name, one.chairman),
        (2, "Ashton & Brook Railway", Some("Jay Doe"))
    );
    let company = one.id;
    let news = told(&session);
    let line = CompanyNews::Founded {
        company,
        towns: [0, 1],
    };
    assert_eq!(news[0].0, line);
    // $100,000 of his with the interest of some months, and nine times as much of others: he
    // has one share in ten.
    let price = f64::from(one.books.first_share_price);
    assert!((50.0..52.0).contains(&price));
    assert_eq!(one.books.shares, 20_000);
    let count = |line| one.books.line(line, 0).unwrap();
    let (track, stations) = (count(Line::Track), count(Line::Stations));
    let trains = one.trains.len();
    assert!(trains >= 1, "it runs at once");
    assert_eq!(
        one.books.cash(),
        20_000.0 * price.trunc() - track - stations - 30_000.0 * trains as f64
    );
    // Two small ones, a shed and a tower.
    assert_eq!(stations, 230_000.0);
    // Two stations in their towns, joined by a line of the player's price: 25 cells of level
    // ground are 70 pieces.
    assert_eq!(one.stations.len(), 2);
    for (station, (name, cell)) in one.stations.iter().zip(TOWNS) {
        assert!(distance(station.at, at(cell)) <= STATION_CATCHMENT);
        assert_eq!(station.serves[0], name);
    }
    assert!((30..45).contains(&one.miles), "{}", one.miles);
    let railway = &session.others()[0];
    assert_eq!((railway.company, railway.name.as_str()), (2, one.name));
    let points: Vec<WorldPoint> = (railway.lines.iter())
        .flat_map(|line| line.points().to_vec())
        .collect();
    assert!(points
        .iter()
        .all(|at| session.others_track(*at, 1.0).is_some()));
    // It paid for the way by its parts, so more than the player would.
    let longest = railway.lines.iter().map(|line| line.points());
    let longest = longest.max_by(|a, b| path_length(a).total_cmp(&path_length(b)));
    assert!(track > 2.0 * session.track_cost(longest.expect("a line")));
    // Nothing of it is the player's, and it stands in their way.
    assert!(session.built_stations().is_empty() && session.trains().is_empty());
    assert!(session.player().cash > own - 100_000.0);
    let there = session.check_station(one.stations[0].at, 0.0);
    assert!(
        matches!(there, Err(StationRefusal::OverlapsStation { .. })),
        "{there:?}"
    );
    let middle = points[points.len() / 2];
    assert!(session.check_trackside_station(middle, 0.0).is_err());
    session.step_ticks(YEAR);
    let one = only(&session);
    assert!(one.books.line(Line::FreightRevenue, 1).unwrap() > 0.0);
}

/// By the rules before the eleventh it went on from its own end to the next town in the row.
#[test]
fn it_extends_its_railway_to_the_next_town() {
    let country = Country {
        version: Some(engine::rivals::SERVED_VERSION),
        ..Country::default()
    };
    let mut session = begun(jay(), country);
    founded(&mut session);
    let before = only(&session).miles;
    session.step_ticks(6 * YEAR);
    let news = told(&session);
    let opened: Vec<[usize; 2]> = (news.iter())
        .filter_map(|(news, _)| match news {
            CompanyNews::Opened { company: 2, towns } => Some(*towns),
            _ => None,
        })
        .collect();
    assert_eq!(opened.first(), Some(&[1, 2]), "{news:?}");
    let one = only(&session);
    assert_eq!(one.stations.len(), 2 + opened.len());
    assert!(one.miles > before + 30);
    // It is one railway: the new station's trains can go to the others.
    let network = session.others()[0].lines.len();
    assert!(network >= 2 * opened.len());
    // No more often than once in half a year, as the usual character does.
    assert!(opened.len() <= 12);
}

/// Since the eleventh rules a line leaves from the open country between its towns: to one
/// that lies beside the line, and to none that lies behind its end.
#[test]
fn it_extends_its_railway_from_the_country_beside_a_line() {
    let beside = ("Eddy", [33.0, 52.0]);
    let country = Country {
        more: Some(beside),
        ..Country::default()
    };
    let mut session = begun(jay(), country);
    session.step_ticks(8 * YEAR);
    let news = told(&session);
    let opened: Vec<[usize; 2]> = (news.iter())
        .filter_map(|(news, _)| match news {
            CompanyNews::Opened { towns, .. } => Some(*towns),
            _ => None,
        })
        .collect();
    assert!(!opened.is_empty(), "{news:?}");
    // Every later line has an end in the country, clear of all towns.
    let towns: Vec<WorldPoint> = session.places().iter().map(|town| town.at).collect();
    let clear = |end: WorldPoint| {
        let mut all = towns.iter();
        all.all(|town| (end[0] - town[0]).hypot(end[1] - town[1]) >= 6.4 * 92.0)
    };
    let from_the_country = (session.others().iter())
        .flat_map(|one| &one.lines)
        .filter(|line| {
            let points = line.points();
            clear(points[0]) || clear(points[points.len() - 1])
        })
        .count();
    assert!(
        from_the_country >= opened.len(),
        "{from_the_country} {news:?}"
    );
}

/// A map can keep chairmen from founding, from a second company, and everybody from laying
/// track; and one without the money founds none.
#[test]
fn a_map_can_keep_them_from_it() {
    let nobody = |rivals: kit::Rivals, country: Country| {
        let mut session = begun(rivals, country);
        session.step_ticks(3 * YEAR);
        assert!(session.rivals().is_empty());
        assert_eq!(session.has_rivals(), session.rivals_build());
    };
    let mut barred = jay();
    barred.bars.founding = true;
    nobody(barred, Country::default());
    let mut poor = jay();
    poor.players[0].cash = 80_000 - 10_000;
    nobody(poor, Country::default());
    // By the rules of the first version nobody is there at all.
    let first = Country {
        version: Some(1),
        ..Country::default()
    };
    nobody(jay(), first);
    let mut no_track = jay();
    no_track.building = Building {
        barred: true,
        ..Building::default()
    };
    let mut session = begun(no_track, Country::default());
    session.step_ticks(3 * YEAR);
    assert!(session.rivals().is_empty() && !session.rivals_build());
}

/// The company of an event's end: its chairman founds another, unless the map lets each have
/// but one.
#[test]
fn a_chairman_whose_company_ended_founds_another() {
    let end = ScenarioEvent {
        companies: Tested::Computer,
        ..event(1, Trigger::YearEnd, Action::DeactivateCompany)
    };
    let run = |one_company: bool| {
        let mut rivals = jay();
        rivals.players[0].cash = 250_000;
        rivals.building.one_company = one_company;
        let country = Country {
            events: vec![end.clone()],
            ..Country::default()
        };
        let mut session = begun(rivals, country);
        session.step_ticks(4 * YEAR);
        session
    };
    let once = run(true);
    assert_eq!(once.rivals().len(), 1);
    assert!(once.rivals()[0].ended.is_some());
    let again = run(false);
    // Those who have the money: what they put into the first is gone.
    let founded = told(&again).into_iter();
    let founded = founded.filter(|(news, _)| matches!(news, CompanyNews::Founded { .. }));
    assert_eq!(founded.count(), 1, "$0 is left of $250,000");
}

fn event(id: usize, trigger: Trigger, action: Action) -> ScenarioEvent {
    let list = |effects| EffectList {
        target: Target::Tested,
        territory: 0,
        once_per_object: false,
        effects,
    };
    let does = Effect {
        kind: 0,
        action,
        value: 1,
        operation: Operation::Add,
        lasts: None,
        site: None,
        name: None,
    };
    ScenarioEvent {
        id,
        name: Vec::new(),
        text: Vec::new(),
        headline: Vec::new(),
        answers: Default::default(),
        display: Display::Dialog,
        trigger,
        mode: Mode::SinglePlayer,
        once: true,
        companies: Tested::All,
        players: Tested::All,
        territory: Filter::None,
        conditions: vec![Condition {
            kind: 0,
            measure: Measure::CompanyId,
            comparison: Comparison::Equal,
            operand: Operand::Value(2),
            join: Fold::And,
            places: [1, 2],
            cargo: None,
        }],
        effects: [list(vec![does]), list(vec![]), list(vec![]), list(vec![])],
    }
}

/// The map's rules look at what a rival lays as at what the player does, since the eighth
/// version: the player places nothing here.
#[test]
fn a_rivals_line_counts_as_track_that_was_placed() {
    let placed = ScenarioEvent {
        companies: Tested::Computer,
        ..event(1, Trigger::TrackOrStationPlaced, Action::DeactivateCompany)
    };
    let ended = |version| {
        let country = Country {
            version: Some(version),
            events: vec![placed.clone()],
            ..Country::default()
        };
        let mut session = begun(jay(), country);
        session.step_ticks(YEAR);
        let company = session.rivals().into_iter().next().expect("a company");
        company.ended.is_some()
    };
    assert!(!ended(7));
    assert!(ended(8));
}

/// It has no rights in closed land, and lays no line there.
#[test]
fn it_keeps_out_of_land_it_has_no_rights_in() {
    let country = Country {
        closed: Some(60),
        version: Some(ONE_LINE_IS_ENOUGH),
        ..Country::default()
    };
    let mut session = begun(jay(), country);
    session.step_ticks(6 * YEAR);
    let one = only(&session);
    assert_eq!(one.stations.len(), 2, "the other two towns lie abroad");
    let lines = session.others()[0].lines.iter();
    let mut points = lines.flat_map(|line| line.points().to_vec());
    assert!(points.all(|[x, _]| x < 60.0 * 92.0));
}

#[test]
fn the_map_can_lift_territory_checks_for_the_first_line() {
    let restricted = Country {
        closed: Some(0),
        ..Country::default()
    };
    let mut rivals = jay();
    rivals.ignore_territories_at_start = true;
    let mut old = begun(
        rivals.clone(),
        Country {
            version: Some(3),
            ..restricted.clone()
        },
    );
    old.step_ticks(YEAR);
    assert!(old.rivals().is_empty());

    let mut new = begun(rivals, restricted);
    founded(&mut new);
    assert_eq!(only(&new).stations.len(), 2);
    assert_eq!(new.has_access(2), Some(false));
    new.step_ticks(2 * YEAR);
    assert_eq!(
        only(&new).stations.len(),
        2,
        "the right did not carry over to extensions"
    );
}

/// What stands is in its way: it ends on nobody's track and runs along none, and builds on
/// nothing.
#[test]
fn it_builds_beside_the_player_and_not_over_them() {
    let country = Country {
        version: Some(ONE_LINE_IS_ENOUGH),
        ..Country::default()
    };
    let mut session = begun(jay(), country);
    let ends = [
        station(&mut session, at(TOWNS[0].1)),
        station(&mut session, at(TOWNS[1].1)),
    ];
    let path = session
        .way_between(ends[0], ends[1], Default::default())
        .expect("a way");
    order(&mut session, SessionOrder::BuildTrackPath(path));
    session.step_ticks(6 * YEAR);
    // Both towns have a joined station now: the first line goes to where nobody is.
    let one = only(&session);
    assert_eq!(one.name, "Corley & Dale Railway");
    let own = session.network().paths().to_vec();
    let on = |at: WorldPoint| {
        let mut legs = own.iter().flat_map(|path| path.windows(2));
        legs.any(|leg| distance(engine::track::nearest_on_segment(at, leg[0], leg[1]), at) < 1.0)
    };
    for line in &session.others()[0].lines {
        let legs = line.points().windows(2);
        let along = legs.filter(|leg| on(leg[0]) && on(leg[1]));
        let along: f64 = along.map(|leg| distance(leg[0], leg[1])).sum();
        assert!(along <= 100.0, "{along} units of it lie on the player's");
    }
    let prints = &session.track_site().footprints;
    for (index, print) in prints.iter().enumerate() {
        for other in &prints[index + 1..] {
            assert!(!engine::track::polygons_overlap(
                &print.polygon,
                &other.polygon
            ));
        }
    }
    // The player's own numbers are what they were: another line joins theirs as before.
    let third = station(&mut session, [30.0 * 92.0, 45.0 * 92.0]);
    assert_eq!(third, ends[1] + 1);
    let path = session.way_between(ends[0], third, Default::default());
    order(
        &mut session,
        SessionOrder::BuildTrackPath(path.expect("a way")),
    );
    order(&mut session, SessionOrder::RemoveLastBuild);
    order(&mut session, SessionOrder::RemoveLastBuild);
    assert_eq!(session.network().paths().len(), own.len());
}

/// A river that no bridge crosses before 1895 is gone round, or not at all: here it runs from
/// edge to edge.
#[test]
fn it_lays_no_track_into_water() {
    let country = Country {
        river: Some(58..62),
        version: Some(ONE_LINE_IS_ENOUGH),
        ..Country::default()
    };
    let mut session = begun(jay(), country);
    session.step_ticks(6 * YEAR);
    let one = only(&session);
    assert_eq!(one.stations.len(), 2);
    let lines = session.others()[0].lines.iter();
    let mut points = lines.flat_map(|line| line.points().to_vec());
    assert!(points.all(|[x, _]| x < 58.0 * 92.0));
}

/// Where a map limits track each company starts with 50 pieces, which is too little for a
/// line here.
#[test]
fn a_maps_limit_to_track_holds_for_them_too() {
    let country = Country {
        limited: true,
        ..Country::default()
    };
    let mut session = begun(jay(), country);
    session.step_ticks(3 * YEAR);
    assert!(session.rivals().is_empty());
}

/// What an event destroys of a railway a rival built is gone for everybody, and its stations
/// with it.
#[test]
fn an_event_destroys_what_it_built() {
    let quake = ScenarioEvent {
        companies: Tested::Computer,
        ..event(1, Trigger::YearEnd, Action::Destroy(Belongings::Stations))
    };
    let country = Country {
        events: vec![quake],
        ..Country::default()
    };
    let mut session = begun(jay(), country).with_services().expect("with towers");
    founded(&mut session);
    // Two stations, a shed and a tower.
    let count = |session: &Session| session.others()[0].buildings.len();
    assert_eq!(
        (count(&session), session.track_site().footprints.len()),
        (4, 4)
    );
    let place = only(&session).stations[0].at;
    assert!(session.check_station(place, 0.0).is_err());
    let changes = session.changes_by_others();
    while session.date().is_some_and(|date| date.year == 1840) {
        session.step();
    }
    assert!(only(&session).stations.is_empty());
    assert!(session.changes_by_others() > changes);
    assert!(session.others()[0].buildings.is_empty());
    assert!(session.track_site().footprints.is_empty());
    assert!(session.others()[0].count().pieces > 0, "its track stays");
}

#[test]
fn a_game_where_rivals_build_replays_and_starts_again() {
    let mut session = game();
    let first = session.state_digest();
    founded(&mut session);
    let end = only(&session).stations[1].at;
    station(&mut session, [end[0] + 700.0, end[1] + 900.0]);
    session.step_ticks(4 * YEAR + 3);
    station(&mut session, at([20.0, 45.0]));
    session.step_ticks(TPM);
    let (last, tick) = (session.state_digest(), session.tick());
    let orders = session.orders().to_vec();
    let again = Session::replay(game(), &orders, tick).expect("it replays");
    assert_eq!(again.state_digest(), last);
    assert_eq!(told(&again), told(&session));
    let line = |session: &Session| session.others()[0].lines.clone();
    assert_eq!(line(&again), line(&session));
    session.reset();
    assert_eq!(session.state_digest(), first);
    assert!(session.others().is_empty() && session.track_site().footprints.is_empty());
}

#[test]
fn a_rich_crowd_founds_no_more_companies_than_there_is_room_for() {
    let mut many = jay();
    many.players = (2..9)
        .map(|id| Rival {
            id,
            name: format!("Chairman {id}"),
            cash: 150_000,
            held: Vec::new(),
            character: 0,
        })
        .collect();
    let mut session = begun(many, Country::default());
    session.step_ticks(3 * YEAR);
    // A small map has room for two or three companies with the player's.
    let all = session.rivals();
    assert!((1..=2).contains(&all.len()), "{}", all.len());
    // No town is the end of two first lines.
    let named: Vec<&str> = all.iter().map(|one| one.name).collect();
    assert!(named
        .iter()
        .enumerate()
        .all(|(i, one)| !named[..i].contains(one)));
}

/// Where the pairs of towns run out before three lines were found, the original forgets those
/// it has (`0x00405208`): *British Isles* founds nobody.
#[test]
fn a_founder_needs_three_lines_to_choose_from() {
    let founds = |version, closed| {
        let country = Country {
            version: Some(version),
            closed,
            ..Country::default()
        };
        let mut session = begun(jay(), country);
        session.step_ticks(2 * YEAR);
        !session.rivals().is_empty()
    };
    // Two of the four towns are open: one pair.
    assert!(founds(6, Some(60)));
    assert!(!founds(7, Some(60)));
    // With all four there are three pairs to try before the towns run out.
    assert!(founds(7, None));
}

/// The chairman asks for a line, and the company searches again with other draws. Three of the
/// towns here lie on one side of a river and two on the other, so that a search finds three
/// lines or not by chance.
#[test]
fn a_company_can_be_founded_and_find_no_line() {
    let (mut without, mut with) = (0, 0);
    for seed in 0..40 {
        let country = Country {
            river: Some(58..62),
            more: Some(("Elm", [32.0, 50.0])),
            seed: Some(seed),
            ..Country::default()
        };
        let mut session = begun(jay(), country);
        session.step_ticks(YEAR);
        let Some(one) = session.rivals().into_iter().next() else {
            continue;
        };
        if !one.stations.is_empty() {
            with += 1;
            continue;
        }
        without += 1;
        assert!(one.trains.is_empty() && one.books.cash() >= 1_000_000.0);
        assert!(matches!(told(&session)[0].0, CompanyNews::Founded { .. }));
        // It stands, and looks again at its next turn.
        session.step_ticks(YEAR);
        assert!(session.rivals()[0].ended.is_none());
    }
    assert!(without > 0 && with > 0, "{without} {with}");
}

/// A line of the original's kind leaves each town by the axis through its marker, with the
/// station 1.4375 cells to one side of that, and nothing lies on ground steeper than 0.8 rad.
#[test]
fn a_line_runs_straight_out_of_its_towns_and_up_no_cliff() {
    let mut session = begun(jay(), Country::default());
    founded(&mut session);
    let one = only(&session);
    for (station, (_, cell)) in one.stations.iter().zip(TOWNS) {
        let [stop, along] = [station_track(station.at, station.heading)[1], at(cell)];
        assert!((stop[1] - along[1]).abs() < 1e-6, "{stop:?} {along:?}");
        assert!(((stop[0] - along[0]).abs() - 1.4375 * 92.0).abs() < 1e-6);
    }
    // A cliff between the second town and the third leaves a pair on either side, and three
    // have to be laid. The seventh version goes up it.
    let founds = |version| {
        let country = Country {
            version: Some(version),
            cliff: Some(60),
            ..Country::default()
        };
        let mut session = begun(jay(), country);
        session.step_ticks(2 * YEAR);
        !session.rivals().is_empty()
    };
    assert!(founds(7));
    assert!(!founds(8));
}

/// A river above sea level is water to a rival's line since the ninth version: a bridge
/// carries the line over it, and no stub ends in it. It is no water to one before that, nor
/// to the player.
#[test]
fn a_rivals_line_goes_by_the_rivers_of_the_map() {
    let with = |version, brook| {
        let country = Country {
            version: Some(version),
            brook: Some(brook),
            ..Country::default()
        };
        let mut session = begun(jay(), country);
        session.step_ticks(2 * YEAR);
        session
    };
    // Between the stubs of the first two towns, which end 6.4 cells from either.
    let (before, now) = (with(8, 32..34), with(9, 32..34));
    let bridged = |session: &Session| {
        let line = &session.others()[0].lines;
        let wood = Carrier::Built(BridgeKind::Wood);
        line.iter()
            .any(|line| line.pieces().iter().any(|piece| piece.carrier == wood))
    };
    assert!(!bridged(&before));
    assert!(bridged(&now));
    let track = |session: &Session| only(session).books.line(Line::Track, 0).unwrap();
    assert!(track(&now) > track(&before));
    // The player's own track there costs what it did.
    let over = [[31.0, 20.0], [36.0, 20.0]].map(at);
    assert_eq!(now.track_cost(&over), before.track_cost(&over));
    // Where the first town's stub ends: three lines are not to be had without that town.
    assert!(!with(8, 26..27).rivals().is_empty());
    assert!(with(9, 26..27).rivals().is_empty());
}

/// Since the thirteenth version a line goes over a dry valley on wood, as the original's at
/// *Average*, and pays for it. Before that it goes down into it.
#[test]
fn a_rivals_line_goes_over_a_dry_valley() {
    let with = |version| {
        let country = Country {
            version: Some(version),
            // No water anywhere, in a game that has bridges.
            brook: Some(0..0),
            gorge: Some(31..36),
            ..Country::default()
        };
        let mut session = begun(jay(), country);
        session.step_ticks(2 * YEAR);
        session
    };
    let decks = |session: &Session| -> Vec<BridgeKind> {
        let lines = &session.others()[0].lines;
        let raised = lines.iter().flat_map(|line| line.raised());
        raised.filter_map(|one| one.bridge).collect()
    };
    let (before, now) = (with(12), with(engine::rivals::VALLEYS_VERSION));
    assert_eq!(decks(&before), []);
    assert_eq!(decks(&now), [BridgeKind::Wood]);
    assert_eq!(engine::rivals::RIVALS_VERSION, 12, "no new game has it yet");
}

/// The same line by the version that is charged by its parts and by the one before.
#[test]
fn a_line_costs_a_rival_by_its_parts_and_the_player_once() {
    let of = |version| {
        let country = Country {
            version: Some(version),
            ..Country::default()
        };
        let mut session = begun(jay(), country);
        founded(&mut session);
        session
    };
    let (older, newer) = (of(6), of(7));
    let (before, now) = (only(&older), only(&newer));
    assert_eq!((before.name, before.miles), (now.name, now.miles));
    assert_eq!(older.others()[0].lines, newer.others()[0].lines);
    let stands = |one: &RivalView, line| one.books.line(line, 0).unwrap();
    // Level ground: each part costs as much a piece, so the way out of either station counts
    // four times and three, half of the rest twice and the rest once. All of it once is 1.
    let times = stands(&now, Line::Track) / stands(&before, Line::Track);
    assert!((2.0..4.0).contains(&times), "{times}");
    // Two small stations, a shed and a tower.
    assert_eq!(stands(&before, Line::Stations), 100_000.0);
    assert_eq!(stands(&now, Line::Stations), 230_000.0);
    // What stands in the books was paid, and is all that was.
    let spent = |one: &RivalView| {
        let lines = [Line::Track, Line::Stations, Line::Trains];
        lines.map(|line| stands(one, line)).iter().sum::<f64>()
    };
    let less = before.books.cash() - now.books.cash();
    assert!((spent(&now) - spent(&before) - less).abs() < 1.0, "{less}");

    // The player's own line between the same places costs its pieces and no more.
    let mut session = begun(kit::Rivals::default(), Country::default());
    let ends = older.others()[0].buildings.clone();
    let cash = session.player().cash;
    for end in &ends {
        order(
            &mut session,
            SessionOrder::BuildTracksideStation {
                at: end.at,
                heading: end.heading,
                size: Default::default(),
            },
        );
    }
    assert_eq!(cash - session.player().cash, 100_000.0);
    let [behind, _, ahead] = station_track(ends[0].at, ends[0].heading);
    let on = |part: usize| ahead[part] + 10.0 * (ahead[part] - behind[part]);
    let points = vec![ahead, [on(0), on(1)]];
    let joins = [Some(Join::CommittedEnd { path: 0, end: 1 }), None];
    let (cash, price) = (session.player().cash, session.track_cost(&points));
    let path = BuildTrackPath { points, joins };
    order(&mut session, SessionOrder::BuildTrackPath(path));
    assert!(price > 0.0);
    assert_eq!(cash - session.player().cash, price);
}

/// A founder builds the line that is best for its price, whatever it costs, and borrows.
#[test]
fn a_founder_builds_what_the_cash_does_not_pay_for_and_borrows() {
    let of = |version| {
        // A tenth of what the line costs.
        let mut rivals = jay();
        rivals.players[0].cash = 81_000;
        let country = Country {
            version: Some(version),
            ..Country::default()
        };
        let mut session = begun(rivals, country);
        founded(&mut session);
        session
    };
    let mut session = of(7);
    let one = only(&session);
    assert!(one.books.bonds.is_empty());
    let left = one.books.cash();
    session.step_ticks(TPM);
    let one = only(&session);
    let borrowed = one.books.bonds.len();
    assert_eq!(borrowed > 0, left < -30_000.0, "{left}");
    assert!(one.books.cash() > -40_000.0);
}
