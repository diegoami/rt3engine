//! What a map says about its trade: the state of its economy, the twelve
//! recipes its ports and warehouses choose from, the industries it allows and
//! the town or region each coarse cell belongs to
//! (`docs/evidence/freight-model-v1.md`).
//!
//! The first three are in the scenario record, whose object the tagged frame
//! `0x32c8` opens (`docs/evidence/gmp-format-v1.md`), and in the small
//! collection behind tag `0x332e`. The owners stand before the tile section.

use crate::map::{scenario_payload, SCENARIO_FRAME_AT};
use crate::recipes::{Rule, RULE};
use crate::tiles::TileSections;

/// Ports and warehouses share twelve recipes (`0x00412d70`).
pub const TRADE_SLOTS: usize = 12;
const TRADE_BYTES: usize = 0x4e1;
/// Offsets inside the scenario object, which starts at the frame's tag.
const ECONOMY_AT: usize = 0x2d;
const DENSITY_AT: usize = 0xbe2;
/// The density now: that times what each year since the map opened added.
const DENSITY_NOW_AT: usize = 0xbde;
/// Two of the scenario's special conditions (`RT3.lng` 2551 and 2552, tested at
/// `0x00509d80` and `0x004b6fe0`).
/// `RT3.lng` 2549, *Disable Building Hotel/Restaurant/Tavern/Post Office* (`0x0050a1f9`).
const BARS_HOUSES_AT: usize = 0x4ab7;
const BARS_BUILDING_AT: usize = 0x4abf;
/// Trains sow barren land (`0x004acb56`).
const SEEDS_AT: usize = 0x4af3;
const BARS_BUYING_AT: usize = 0x4ac3;
/// Another: companies lay only as many pieces of track as its events let them
/// (`RT3.lng` 2576, read at `0x004240a0`).
const LIMITS_TRACK_AT: usize = 0x4aaf;
/// Another: all track of a company after its first piece joins its own (`RT3.lng` 2575, read
/// at `0x00495660` and `0x0040ef10`).
const JOINS_TRACK_AT: usize = 0x4aab;
/// Another: no train gets another locomotive (`RT3.lng` 2570).
const BARS_REPLACING_AT: usize = 0x4a97;
/// Another: the player retires no train (`RT3.lng` 2571).
const BARS_RETIRING_AT: usize = 0x4a9b;
const BARS_TRAINS_AT: usize = 0x4aa3;
const BARS_TRACK_AT: usize = 0x4aa7;
const BARS_STATIONS_AT: usize = 0x4ab3;
const ECONOMY_DRIVE_AT: usize = 0x31;
const ECONOMY_FELT_AT: usize = 0x3d;
const TRADE_LABEL_AT: usize = 0xfe7;
const TRADE_COUNT_AT: usize = 0x1024;
const TRADE_CAPACITY_AT: usize = 0x13d4;
const MAX_TRADE_RULES: usize = 5;

const INDUSTRIES: u32 = 0x332e;
const EVENTS: u32 = 0x32dc;
const NAME_BYTES: usize = 30;
const ENTRY_BYTES: usize = 34;
/// Header words of a small collection: four kind words, the capacity, the
/// active count, a zero and four level triples.
const HEADER_BYTES: usize = 76;

/// One of the twelve recipes. A port or a warehouse named `Port03` or
/// `Warehouse03` follows slot 3.
#[derive(Debug, Clone, PartialEq)]
pub struct Trade {
    pub label: String,
    pub rules: Vec<Rule>,
    /// Output a year of its rules with inputs, as a `.bca` header's.
    pub capacity: f32,
}

/// The part of the scenario record that trade depends on.
#[derive(Debug, Clone, PartialEq)]
pub struct ScenarioTrade {
    /// 0 to 4, from depression to boom; 2 in a normal year.
    pub economy: usize,
    /// How densely towns and regions are built up, 1 by default.
    pub density: f32,
    pub trades: Vec<Trade>,
    /// Every industry by behaviour name and whether the scenario has it. In a
    /// file of version 9901 the buildings that are no industry are here too.
    pub industries: Vec<(String, bool)>,
    /// Companies may not build new industries.
    pub bars_building: bool,
    /// Companies may not buy the industries that stand.
    pub bars_buying: bool,
    /// Companies may not build hotels, taverns, restaurants and post offices.
    pub bars_houses: bool,
}

impl ScenarioTrade {
    /// Whether the scenario has the industry. One it does not list it has not
    /// (`0x00434ea0`).
    pub fn has_industry(&self, name: &str) -> bool {
        self.industries
            .iter()
            .any(|(known, on)| *on && known.eq_ignore_ascii_case(name))
    }
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn text(field: &[u8]) -> Option<String> {
    let end = field.iter().position(|&b| b == 0)?;
    Some(field[..end].iter().map(|&b| char::from(b)).collect())
}

/// How densely a save's towns and regions are built up now, which grows by the year.
pub fn density_now(bytes: &[u8]) -> Option<f32> {
    crate::formats::meaning(bytes)?;
    scenario_payload(bytes)?;
    let density = f32::from_bits(u32_at(&bytes[SCENARIO_FRAME_AT..], DENSITY_NOW_AT)?);
    (density.is_finite() && density >= 0.0).then_some(density)
}

/// How hard the economy of a save is driven up or down, -5 to 5, and what is still felt of
/// how it stood (`0x00434aa0`). Its half-yearly draw goes on from both.
pub fn economy_driven(bytes: &[u8]) -> Option<[i32; 2]> {
    crate::formats::meaning(bytes)?;
    scenario_payload(bytes)?;
    let object = &bytes[SCENARIO_FRAME_AT..];
    let [drive, felt] = [ECONOMY_DRIVE_AT, ECONOMY_FELT_AT].map(|at| u32_at(object, at));
    let (drive, felt) = (drive? as i32, felt? as i32);
    (-5..=5).contains(&drive).then_some([drive, felt])
}

/// Whether the scenario limits how much track a company lays. `None` for a map or a save
/// of another version.
pub fn limits_track(bytes: &[u8]) -> Option<bool> {
    crate::formats::meaning(bytes)?;
    scenario_payload(bytes)?;
    let object = &bytes[SCENARIO_FRAME_AT..];
    Some(u32_at(object, LIMITS_TRACK_AT)? != 0)
}

/// Whether trains sow the barren land of a map as they pass.
pub fn seeds_land(bytes: &[u8]) -> bool {
    let read = || {
        crate::formats::meaning(bytes)?;
        scenario_payload(bytes)?;
        u32_at(&bytes[SCENARIO_FRAME_AT..], SEEDS_AT)
    };
    read().is_some_and(|flag| flag != 0)
}

/// What a scenario keeps the player's company from building.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BuildBars {
    /// All track joins what the company owns, but for its first.
    pub apart: bool,
    /// It lays no track (`0x00433aa0`).
    pub track: bool,
    /// It puts up no station, tower or shed (`0x00434e20`).
    pub stations: bool,
    /// It buys no trains (`0x00433b00`).
    pub trains: bool,
    /// It puts no other locomotive before a train.
    pub replacing: bool,
    /// It retires no train.
    pub retiring: bool,
}

/// What the scenario keeps the player's company from building. `None` for a map or a save of
/// another version.
pub fn build_bars(bytes: &[u8]) -> Option<BuildBars> {
    crate::formats::meaning(bytes)?;
    scenario_payload(bytes)?;
    let object = &bytes[SCENARIO_FRAME_AT..];
    let barred = |at: usize| Some(u32_at(object, at)? != 0);
    Some(BuildBars {
        apart: barred(JOINS_TRACK_AT)?,
        track: barred(BARS_TRACK_AT)?,
        stations: barred(BARS_STATIONS_AT)?,
        trains: barred(BARS_TRAINS_AT)?,
        replacing: barred(BARS_REPLACING_AT)?,
        retiring: barred(BARS_RETIRING_AT)?,
    })
}

/// Reads the scenario's trade from a map or a save of version 9701, or `None`
/// when any part of it does not have the shape described above.
pub fn read(bytes: &[u8]) -> Option<ScenarioTrade> {
    crate::formats::meaning(bytes)?;
    read_any(bytes)
}

/// The same of any version, for whoever asks what a file has.
pub(crate) fn read_any(bytes: &[u8]) -> Option<ScenarioTrade> {
    scenario_payload(bytes)?;
    let object = &bytes[SCENARIO_FRAME_AT..];
    let economy = usize::try_from(u32_at(object, ECONOMY_AT)?).ok()?;
    let density = f32::from_bits(u32_at(object, DENSITY_AT)?);
    if economy > 4 || !density.is_finite() || density < 0.0 {
        return None;
    }
    let mut trades = Vec::with_capacity(TRADE_SLOTS);
    for slot in 0..TRADE_SLOTS {
        let at = slot * TRADE_BYTES;
        let count = u32_at(object, TRADE_COUNT_AT + at)? as usize;
        let capacity = f32::from_bits(u32_at(object, TRADE_CAPACITY_AT + at)?);
        if count > MAX_TRADE_RULES || !capacity.is_finite() || capacity < 0.0 {
            return None;
        }
        let first = TRADE_COUNT_AT + 4 + at;
        let rules = object
            .get(first..first + count * RULE)?
            .as_chunks::<RULE>()
            .0
            .iter()
            .map(|rule| Rule::parse(rule))
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        trades.push(Trade {
            label: text(object.get(TRADE_LABEL_AT + at..TRADE_COUNT_AT + at)?)?,
            rules,
            capacity,
        });
    }
    Some(ScenarioTrade {
        economy,
        density,
        trades,
        industries: industries(bytes)?,
        bars_building: u32_at(object, BARS_BUILDING_AT)? != 0,
        bars_buying: u32_at(object, BARS_BUYING_AT)? != 0,
        bars_houses: u32_at(object, BARS_HOUSES_AT)? != 0,
    })
}

/// The building types a map or a save lists, of any version that has the list,
/// as [`ScenarioTrade::industries`] has them.
pub fn listed(bytes: &[u8]) -> Option<Vec<(String, bool)>> {
    industries(bytes)
}

/// The collection of industry names, each with a word that is 1 when the
/// scenario has it.
fn industries(bytes: &[u8]) -> Option<Vec<(String, bool)>> {
    let (start, end) = industry_list(bytes)?;
    bytes[start..end]
        .as_chunks::<ENTRY_BYTES>()
        .0
        .iter()
        .map(|entry| Some((text(&entry[..NAME_BYTES])?, u32_at(entry, NAME_BYTES)? != 0)))
        .collect()
}

/// Where the entries of that collection begin and end. A tag follows them.
pub(crate) fn industry_list(bytes: &[u8]) -> Option<(usize, usize)> {
    let mut head = [0; 20];
    for (word, value) in
        head.as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip([INDUSTRIES, 1, ENTRY_BYTES as u32, 2, 2])
    {
        *word = value.to_le_bytes();
    }
    let tag = bytes.windows(head.len()).position(|w| w == head)?;
    let header = tag + 4;
    let capacity = u32_at(bytes, header + 16)? as usize;
    let active = u32_at(bytes, header + 20)? as usize;
    if capacity > 1024 || active > capacity {
        return None;
    }
    let first = header + HEADER_BYTES + (capacity + 8) / 8;
    let end = first + active * ENTRY_BYTES;
    (u32_at(bytes, end)? == EVENTS).then_some((first, end))
}

/// The id of the town or region each coarse cell of 4 × 4 terrain cells
/// belongs to, in the order of [`TileSections::records`] (`0x0044a7a0`): the
/// town in reach, otherwise the region painted there. The id is a city
/// record's [`crate::cities::Place::id`].
pub fn owners(bytes: &[u8], tiles: &TileSections) -> Option<Vec<u16>> {
    const OWNERS: u32 = 0x2ee5;
    let count = tiles.records.len();
    let start = tiles.section_offset.checked_sub(count * 4)?;
    if u32_at(bytes, start.checked_sub(4)?)? != OWNERS {
        return None;
    }
    Some(
        bytes[start..tiles.section_offset]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|cell| match u16::from_le_bytes([cell[1], cell[2]]) {
                0 => u16::from(cell[0]),
                town => town,
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MAP_RECORD_LEN;

    fn put(bytes: &mut [u8], at: usize, value: &[u8]) {
        bytes[at..at + value.len()].copy_from_slice(value);
    }

    fn file() -> Vec<u8> {
        let mut bytes = vec![0; SCENARIO_FRAME_AT + 4 + MAP_RECORD_LEN + 4];
        let end = bytes.len();
        put(&mut bytes, end - 4, &0x32c9u32.to_le_bytes());
        let object = &mut bytes[SCENARIO_FRAME_AT..];
        put(object, 0, &0x32c8u32.to_le_bytes());
        put(object, ECONOMY_AT, &3u32.to_le_bytes());
        put(object, DENSITY_AT, &0.9f32.to_le_bytes());
        put(object, BARS_BUYING_AT, &1u32.to_le_bytes());
        let slot = 2 * TRADE_BYTES;
        put(object, TRADE_LABEL_AT + slot, b"Great Lakes");
        put(object, TRADE_COUNT_AT + slot, &1u32.to_le_bytes());
        put(object, TRADE_CAPACITY_AT + slot, &4.0f32.to_le_bytes());
        let rule = TRADE_COUNT_AT + 4 + slot;
        put(object, rule + 4, &2.0f32.to_le_bytes());
        put(object, rule + 8, b"Sugar");
        put(object, rule + 0x20, &1800i16.to_le_bytes());
        put(object, rule + 0x22, &9999i16.to_le_bytes());
        let words = [INDUSTRIES, 1, 34, 2, 2, 3, 2, 0, 1];
        bytes.extend(words.iter().flat_map(|w| w.to_le_bytes()));
        bytes.extend([0; HEADER_BYTES - 32]);
        bytes.push(0b1111_1001);
        for (name, on) in [("Steel Mill", 1u32), ("Brewery", 0)] {
            let mut entry = [0; ENTRY_BYTES];
            entry[..name.len()].copy_from_slice(name.as_bytes());
            entry[NAME_BYTES..].copy_from_slice(&on.to_le_bytes());
            bytes.extend(entry);
        }
        bytes.extend(EVENTS.to_le_bytes());
        bytes
    }

    #[test]
    fn reads_the_state_the_trades_and_the_industries() {
        let bytes = file();
        let trade = read(&bytes).expect("trade");
        assert_eq!((trade.economy, trade.density), (3, 0.9));
        assert_eq!((trade.bars_building, trade.bars_buying), (false, true));
        assert_eq!(trade.trades.len(), TRADE_SLOTS);
        let port = &trade.trades[2];
        assert_eq!((port.label.as_str(), port.capacity), ("Great Lakes", 4.0));
        let made = port.rules[0].output.as_ref().unwrap();
        assert_eq!((made.cargo.as_str(), made.loads), ("Sugar", 2.0));
        assert!(trade.has_industry("steel mill"));
        assert!(!trade.has_industry("Brewery") && !trade.has_industry("Oil Well"));

        assert_eq!(economy_driven(&bytes), Some([0, 0]));
        let mut driven = bytes.clone();
        for (at, value) in [(ECONOMY_DRIVE_AT, -5i32), (ECONOMY_FELT_AT, -10)] {
            put(&mut driven, SCENARIO_FRAME_AT + at, &value.to_le_bytes());
        }
        assert_eq!(economy_driven(&driven), Some([-5, -10]));
        put(
            &mut driven,
            SCENARIO_FRAME_AT + ECONOMY_DRIVE_AT,
            &6i32.to_le_bytes(),
        );
        assert_eq!(economy_driven(&driven), None);

        assert_eq!(read(&bytes[..bytes.len() - 1]), None, "no closing tag");
        // One of 9801 is laid out alike; of a 9901 one without readable events only the
        // list is read.
        let of = |version: u32| {
            let mut other = bytes.clone();
            put(&mut other, 0, &version.to_le_bytes());
            assert_eq!(listed(&other).map(|list| list.len()), Some(2));
            (read(&other), limits_track(&other))
        };
        assert_eq!(of(9801), (read(&bytes), limits_track(&bytes)));
        assert_eq!(of(9901), (None, None));
        let mut wrong = bytes;
        put(
            &mut wrong,
            SCENARIO_FRAME_AT + TRADE_COUNT_AT,
            &6u32.to_le_bytes(),
        );
        assert_eq!(read(&wrong), None, "six rules do not fit a slot");
    }

    /// Every shipped map of version 9701 has the three parts, and its owners
    /// name places it holds.
    #[test]
    fn reads_every_shipped_map() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed trade check");
            return;
        };
        let (mut read_maps, mut barred) = (0, Vec::new());
        for entry in std::fs::read_dir(std::path::Path::new(&home).join("maps")).unwrap() {
            let path = entry.unwrap().path();
            if path
                .extension()
                .is_none_or(|e| !e.eq_ignore_ascii_case("gmp"))
            {
                continue;
            }
            let bytes = std::fs::read(&path).unwrap();
            if bytes[..4] != 9701u32.to_le_bytes() {
                continue;
            }
            let name = path.display();
            let trade = read(&bytes).unwrap_or_else(|| panic!("{name}: no trade"));
            assert!(trade.industries.len() >= 42, "{name}");
            if trade.bars_building || trade.bars_buying {
                assert!(trade.bars_building && trade.bars_buying, "{name}");
                let stem = path.file_stem().unwrap_or_default();
                barred.push(stem.to_string_lossy().into_owned());
            }
            let grid = crate::terrain::read_framed(&bytes).unwrap();
            let tiles = crate::tiles::read(&bytes, &grid).unwrap();
            let owners = owners(&bytes, &tiles).unwrap_or_else(|| panic!("{name}: no owners"));
            let cities = crate::cities::read(&bytes).unwrap();
            let ids: Vec<u16> = cities
                .records
                .iter()
                .map(|city| city.place().unwrap().id)
                .collect();
            assert!(owners.iter().all(|id| ids.contains(id)), "{name}");
            read_maps += 1;
        }
        assert_eq!(read_maps, 40);
        barred.sort();
        assert_eq!(barred, ["Eastern China", "Greenland Growing", "War Effort"]);
    }
}
