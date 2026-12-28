//! The companies a map starts with beside the player's, who runs them, and what the
//! scenario keeps them from (`docs/evidence/rivals-v1.md`, #429).

use crate::companies::{self, Finance, Line};
use crate::formats::{V9609, V9610, V9701, V9901};
use crate::map::{scenario_payload, GmpMap, SCENARIO_FRAME_AT};
use crate::money;
use crate::players::{self, Chairman};

/// What the scenario can forbid a company that no person runs, by the word of its record:
/// a new locomotive for an old one (`0x00409300`), to give up a train (`0x00409950`), a new
/// train (`0x00409830`), to be wound up (`0x00428ad0`), and a new company (`0x004073a0`).
const REPLACING_AT: usize = 0x4a97;
const RETIRING_AT: usize = 0x4a9b;
const TRAINS_AT: usize = 0x4aa3;
const WINDING_UP_AT: usize = 0x4ac7;
const FOUNDING_AT: usize = 0x4ad3;
/// What keeps a rival from laying track: no more trains (above), no track, no stations
/// (`0x004019e0`). What says that a player founds one company and no second
/// (`0x004073a0`), and what keeps a rival from buying industry (`0x004019e0`, `0x004014b0`).
const TRACK_AT: usize = 0x4aa7;
const STATIONS_AT: usize = 0x4ab3;
const ONE_COMPANY_AT: usize = 0x4ad7;
const BUILDING_WORKS_AT: usize = 0x4abf;
const BUYING_WORKS_AT: usize = 0x4ac3;
/// AI Ignore Territories At Startup (`0x00404f8d`).
const IGNORE_TERRITORIES_AT: usize = 0x4b07;
/// How far rivals extend their railways: 0 furthest, 2 least (`0x00406050`).
const REACH_AT: usize = 0x4c78;

const CAMPAIGN_AT: usize = 0x28;
const SEATS: usize = 16;
const SEAT_BYTES: usize = 9;
/// So many bytes before the seats begins a byte for each character from nought: whether a seat
/// that names none can get this one (`RT3.lng` 1710; `docs/evidence/rivals-building-v1.md`).
const CHECKED_BEFORE: usize = 81;
/// How many characters the original has, nought among them.
pub const CHARACTERS: usize = 41;
/// What the strings of the characters begin with in `RT3.lng`: nought is *Unassigned*.
pub const CHARACTER_NAMES: i64 = 2730;
const OPTIONAL: usize = 1;
const COMPUTER: usize = 2;
const CASH: core::ops::Range<usize> = 4..8;

/// What a map bars rivals from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bars {
    pub replacing: bool,
    pub retiring: bool,
    pub trains: bool,
    /// No company is wound up by its creditors.
    pub winding_up: bool,
    /// Nobody but the player founds a company.
    pub founding: bool,
}

/// What a map says of the companies rivals found and of what they build.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Building {
    /// They lay no track.
    pub barred: bool,
    /// Whoever founded a company founds no second one.
    pub one_company: bool,
    /// They buy no industry.
    pub works_barred: bool,
    /// How far they extend their railways: 0 furthest, 2 least.
    pub reach: u8,
}

/// A company that is not the player's.
#[derive(Debug, Clone, PartialEq)]
pub struct Company {
    pub id: u32,
    pub name: String,
    pub books: Finance,
    /// Who runs it, by the number of their record; `None` for nobody.
    pub chairman: Option<u32>,
    /// How far it is from what the level of difficulty gives a person's company to what it
    /// gives a computer's, 0 to 1 (`+0xd31`). 0 on a map.
    pub leans: f32,
}

/// A player no person plays.
#[derive(Debug, Clone, PartialEq)]
pub struct Rival {
    pub id: u32,
    pub name: String,
    pub cash: i64,
    /// Shares by company, less than nothing where they were sold short.
    pub held: Vec<(u32, i64)>,
    /// Which of the original's 41 characters they are: it decides their traits.
    pub character: u8,
}

/// The others on a map as a new game begins.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rivals {
    /// The number of the player's company: the map's, or the next free one for a company
    /// they found.
    pub player_company: u32,
    /// Those that are not wound up.
    pub companies: Vec<Company>,
    /// Those that were wound up before the start and whose track or stations still stand,
    /// by their books.
    pub gone: Vec<Company>,
    pub players: Vec<Rival>,
    /// The person's shares of companies they do not run, in a save.
    pub yours: Vec<(u32, i64)>,
    pub bars: Bars,
    pub building: Building,
    /// A founder can lay its first line in restricted territories.
    pub ignore_territories_at_start: bool,
}

/// Reads the map's records as kept games did, including every in-use computer chairman.
pub fn read(bytes: &[u8]) -> Option<Rivals> {
    read_with_seats(bytes, None, false)
}

/// Reads the companies and actual chairmen in a save, including liquidated companies.
pub fn read_saved(bytes: &[u8]) -> Option<Rivals> {
    read_with_seats(bytes, None, true)
}

/// How many optional computer players a map lets the player add. A campaign map fills
/// its own seats, so there is no selection to make.
pub fn computer_player_limit(bytes: &[u8]) -> Option<u8> {
    crate::formats::meaning(bytes)?;
    let seats = computer_seats(bytes)?;
    if bytes[CAMPAIGN_AT] != 0 {
        return Some(0);
    }
    Some(seats.filter(|(_, seat)| seat[OPTIONAL] != 0).count() as u8)
}

/// Reads who starts a new game. Optional seats are filled in table order, up to the
/// number from setup, or all on campaign maps. Each seated chairman starts with
/// the cash of the seat. `None` for an unreadable map or an out-of-range count.
pub fn read_start(bytes: &[u8], computer_players: u8) -> Option<Rivals> {
    let mut remaining = computer_players;
    let campaign = *bytes.get(CAMPAIGN_AT)? != 0;
    let mut selected = Vec::new();
    for (id, seat) in computer_seats(bytes)? {
        if !campaign && seat[OPTIONAL] != 0 {
            let Some(after) = remaining.checked_sub(1) else {
                continue;
            };
            remaining = after;
        }
        let cash = u32::from_le_bytes(seat[CASH].try_into().ok()?);
        selected.push((id, i64::from(cash)));
    }
    if remaining != 0 {
        return None;
    }
    read_with_seats(bytes, Some(&selected), false)
}

/// The characters that the seats of a map without one are filled from: those that its maker
/// checked and that sit in no seat already.
pub fn pool(bytes: &[u8]) -> Vec<u8> {
    let seats = money::player_place(0)..money::player_place(SEATS);
    let from = seats.start - CHECKED_BEFORE;
    let checked = bytes.get(from..from + CHARACTERS);
    let Some((checked, seats)) = checked.zip(bytes.get(seats)) else {
        return Vec::new();
    };
    let seated = |character: u8| seats.chunks(SEAT_BYTES).any(|seat| seat[0] == character);
    let all = (1..CHARACTERS as u8).filter(|one| checked[usize::from(*one)] != 0);
    all.filter(|one| !seated(*one)).collect()
}

/// The first seat is the player's. The others have the same one-based IDs as
/// the player records, and the table marks which can be seated as computers.
fn computer_seats(bytes: &[u8]) -> Option<impl Iterator<Item = (u32, &[u8; SEAT_BYTES])>> {
    if !matches!(
        GmpMap::peek_version(bytes),
        Some(V9609 | V9610 | V9701 | V9901)
    ) {
        return None;
    }
    scenario_payload(bytes)?;
    let table = bytes.get(money::player_place(0)..money::player_place(SEATS))?;
    Some(
        table
            .as_chunks::<SEAT_BYTES>()
            .0
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, seat)| seat[COMPUTER] != 0)
            .map(|(index, seat)| (index as u32 + 1, seat)),
    )
}

fn read_with_seats(bytes: &[u8], selected: Option<&[(u32, i64)]>, saved: bool) -> Option<Rivals> {
    crate::formats::meaning(bytes)?;
    scenario_payload(bytes)?;
    let object = &bytes[SCENARIO_FRAME_AT..];
    let barred = |at: usize| {
        let word = object.get(at..at + 4)?.try_into().ok()?;
        Some(i32::from_le_bytes(word) != 0)
    };
    let records = companies::read(bytes)?.records;
    let people = players::read(bytes)?;
    let own = if saved {
        let player = Chairman::read(people.records.first()?)?;
        u32::try_from(player.company)
            .ok()
            .filter(|company| *company != 0)
    } else {
        money::read(bytes)?.company.map(|(one, _)| one.id)
    };
    let mut all = Vec::with_capacity(records.len());
    for record in &records {
        let name = companies::name(record).unwrap_or("A company").to_string();
        all.push((name, Finance::read(record)?, companies::leans(record)?));
    }
    let next = all.iter().map(|(_, one, _)| one.id).max().unwrap_or(0) + 1;
    let player_company = own.unwrap_or(next);
    let first = people.records.first().and_then(Chairman::read);
    let yours = first.filter(|_| saved).map_or_else(Vec::new, |one| {
        let held = one.holdings.iter().zip(0u32..);
        let held = held.filter(|(shares, id)| **shares != 0 && *id != player_company);
        held.map(|(shares, id)| (id, i64::from(*shares))).collect()
    });
    let mut players = Vec::new();
    for record in &people.records {
        let one = Chairman::read(record)?;
        let cash = match selected {
            Some(seats) => {
                let Some(&(_, cash)) = seats.iter().find(|&(id, _)| *id == one.id) else {
                    continue;
                };
                cash
            }
            None if one.in_use && !one.human => one.cash as i64,
            None => continue,
        };
        let held = one.holdings.iter().enumerate();
        players.push(Rival {
            id: one.id,
            name: players::name(record).unwrap_or("A chairman").to_string(),
            cash,
            held: held
                .filter(|(_, shares)| **shares > 0 || saved && **shares < 0)
                .map(|(company, shares)| (company as u32, i64::from(*shares)))
                .collect(),
            character: players::character(record).unwrap_or(0),
        });
    }
    if selected.is_some_and(|seats| players.len() != seats.len()) {
        return None;
    }
    let runs = |company: &Finance| {
        let id = u32::try_from(company.chairman).ok().filter(|id| *id > 0)?;
        players.iter().any(|one| one.id == id).then_some(id)
    };
    let left = |books: &Finance| {
        let value = |line| books.line(line, 0).unwrap_or(0.0);
        value(Line::Track) + value(Line::Stations) > 0.0
    };
    let (active, gone): (Vec<_>, Vec<_>) = (all.into_iter())
        .filter(|(_, one, _)| one.id != player_company)
        .partition(|(_, one, _)| one.active);
    let company = |(name, books, leans): (String, Finance, f32)| Company {
        id: books.id,
        name,
        chairman: runs(&books).filter(|_| books.active),
        leans,
        books,
    };
    Some(Rivals {
        player_company,
        companies: active.into_iter().map(company).collect(),
        gone: (gone.into_iter())
            .filter(|(_, books, _)| saved || left(books))
            .map(company)
            .collect(),
        players,
        yours,
        bars: Bars {
            replacing: barred(REPLACING_AT)?,
            retiring: barred(RETIRING_AT)?,
            trains: barred(TRAINS_AT)?,
            winding_up: barred(WINDING_UP_AT)?,
            founding: barred(FOUNDING_AT)?,
        },
        building: Building {
            barred: barred(TRAINS_AT)? || barred(TRACK_AT)? || barred(STATIONS_AT)?,
            one_company: barred(ONE_COMPANY_AT)?,
            works_barred: barred(BUILDING_WORKS_AT)? || barred(BUYING_WORKS_AT)?,
            reach: *object.get(REACH_AT)?,
        },
        ignore_territories_at_start: selected.is_some() && barred(IGNORE_TERRITORIES_AT)?,
    })
}

/// Whether a new game of a map has other companies, what is left of some, or players who
/// could found one.
pub fn are_there(bytes: &[u8]) -> bool {
    read(bytes).is_some_and(|rivals| {
        let none = rivals.companies.is_empty() && rivals.gone.is_empty();
        !none || !rivals.players.is_empty()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seats_without_a_character_are_filled_from_those_that_are_checked() {
        let at = money::player_place(0);
        let mut map = vec![0; money::player_place(SEATS)];
        for character in [2, 3, 30, 35] {
            map[at - CHECKED_BEFORE + character] = 1;
        }
        map[at] = 2;
        assert_eq!(pool(&map), [3, 30, 35]);
        assert_eq!(pool(&map[..at]), []);
    }

    #[test]
    fn new_games_seat_chairmen_and_give_them_the_cash_of_their_seats() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the maps' seats");
            return;
        };
        let bytes = |name| {
            let path = std::path::Path::new(&home).join("maps").join(name);
            std::fs::read(path).unwrap()
        };
        let cash = |map: &[u8], count| {
            read_start(map, count)
                .expect("a start")
                .players
                .into_iter()
                .map(|one| (one.id, one.cash))
                .collect::<Vec<_>>()
        };
        // The seating and amounts recorded for vanilla 1.05. Orient Express
        // exercises the campaign rule on a map with optional seats.
        for (map, limit, expected) in [
            ("Louisiana.gmp", 2, &[(2, 100_000)][..]),
            ("Mississippi Valley.gmp", 5, &[(2, 100_000), (3, 100_000)]),
            (
                "Third Republic.gmp",
                0,
                &[(2, 200_000), (3, 200_000), (4, 200_000)],
            ),
            ("East Coast, USA.gmp", 0, &[(2, 300_000), (3, 300_000)]),
            ("Coast to Coast.gmp", 3, &[]),
            ("France.gmp", 4, &[]),
            ("Orient Express.gmp", 0, &[(2, 100_000), (3, 100_000)]),
        ] {
            let bytes = bytes(map);
            assert_eq!(computer_player_limit(&bytes), Some(limit), "{map}");
            assert_eq!(cash(&bytes, 0), expected, "{map}");
            assert!(read_start(&bytes, limit + 1).is_none(), "{map}");
        }
        let louisiana = bytes("Louisiana.gmp");
        assert_eq!(cash(&louisiana, 1), [(2, 100_000), (3, 100_000)]);
        assert_eq!(
            cash(&louisiana, 2),
            [(2, 100_000), (3, 100_000), (4, 100_000)]
        );

        let east_coast = read(&bytes("East Coast, USA.gmp")).unwrap();
        assert_eq!(east_coast.players[0].cash, 31_700);
        assert_eq!(east_coast.players[1].cash, 8_240);
        let mexico = bytes("Mexico.gmp");
        assert!(read_start(&mexico, 0).unwrap().ignore_territories_at_start);
        assert!(!read(&mexico).unwrap().ignore_territories_at_start);
    }

    /// Which maps have another company as a game begins, who runs it, and the number of
    /// the player's.
    #[test]
    fn the_installations_maps_say_who_else_is_there() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the maps' companies");
            return;
        };
        let read = |name: &str| {
            let path = std::path::Path::new(&home).join("maps").join(name);
            read(&std::fs::read(path).unwrap()).expect("it reads")
        };
        let whole = |name: &str| {
            let rivals = read(name);
            let of = rivals.companies.iter().map(|one| (one.id, one.chairman));
            (rivals.player_company, of.collect::<Vec<_>>())
        };
        for (map, own, others) in [
            ("East Coast, USA.gmp", 3, vec![(1, None), (2, None)]),
            // The player's is the map's second.
            ("Japan Trembles.gmp", 2, vec![(1, None)]),
            ("State of Germany.gmp", 1, vec![(2, Some(2)), (3, Some(3))]),
            ("Chicago to New York.gmp", 2, vec![(1, Some(2))]),
            // Three were wound up before.
            ("Germany.gmp", 4, vec![]),
            ("Go West!.gmp", 1, vec![]),
        ] {
            assert_eq!(whole(map), (own, others), "{map}");
        }
        let pacific = read("Southern Pacific.gmp");
        assert_eq!(pacific.companies.len(), 5);
        assert!(pacific.bars.founding && !pacific.bars.trains);
        assert!(pacific.companies.iter().all(|one| one.chairman.is_some()));
        assert_eq!(pacific.players[0].held, [(2, 2_000)]);
        let coast = read("East Coast, USA.gmp");
        assert_eq!(coast.players.len(), 2);
        assert!(!coast.bars.winding_up && !coast.bars.founding);
        // Only one map keeps rivals from buying trains and can be begun at all.
        assert!(read("War Effort.gmp").bars.trains);
        // What it says of building: *Britain* lets each chairman found one company, and none
        // of the first three keeps anybody from laying track.
        let building = |name: &str| read(name).building;
        let britain = building("Britain.gmp");
        assert!(britain.one_company && !britain.barred && !britain.works_barred);
        assert_eq!(britain.reach, 1);
        assert!(!building("Third Republic.gmp").barred);
        assert_eq!(building("Germany.gmp").reach, 2);
        assert!(building("War Effort.gmp").barred);
        assert_eq!(read("Britain.gmp").players.len(), 2);
        // What stands of companies that were wound up before the start can be bought (#433);
        // most of them left nothing.
        let gone = |name: &str| {
            let gone = read(name).gone.into_iter();
            gone.map(|one| one.id).collect::<Vec<_>>()
        };
        assert_eq!(gone("Dutchlantis.gmp"), [2, 3]);
        assert!(gone("Germany.gmp").is_empty() && gone("War Effort.gmp").is_empty());
    }
}
