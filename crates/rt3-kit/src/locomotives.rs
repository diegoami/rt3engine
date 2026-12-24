//! Which locomotives a map lets its companies buy
//! (`docs/evidence/locomotives-on-sale-v1.md`, #394).
//!
//! A map names the types it allows in a collection between the tags `0x3715`
//! and `0x32dd`: records of 65 bytes, a display name of 61 and a u32 that is not
//! zero for a type it allows. It is written by `0x00444dd0` as the scenario
//! object's `+0x66b6` and searched by `0x00435030`, by name without regard to
//! case, the first record that fits. Four bytes of the scenario record add to it:
//! one lifts every limit, and one each allows all types of North America, of
//! Europe and of the rest of the world.

/// The tag before the scenario record; offsets in the executable's object are
/// offsets from it (`docs/evidence/gmp-format-v1.md`).
const SCENARIO_TAG_AT: usize = 974;
const SCENARIO_TAG: u32 = 0x32c8;
const ANY_TIME: usize = 0x4c8c;
const EVERY: usize = 0x4c97;

const LIST_TAG: u32 = 0x3715;
const LIST_END: u32 = 0x32dd;
const RECORD_BYTES: usize = 65;
const NAME_BYTES: usize = 61;
/// The collection's words before its level triples, and those triples.
const HEADER_BYTES: usize = 7 * 4 + 4 * 12;
const MOST: usize = 1_024;

/// What a map says of the locomotives in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Allowed {
    /// Every type is sold at any time.
    pub any_time: bool,
    /// Every type of North America, of Europe, of the rest of the world.
    pub every: [bool; 3],
    /// The list, in the file's order: the display name and whether it is allowed.
    pub types: Vec<(String, bool)>,
}

impl Allowed {
    /// Whether the map allows a type of the display name `name` that is used in
    /// `regions` ([`crate::typed::Locomotive::regions`]) (`0x00461e00`).
    pub fn allows(&self, name: &str, regions: [bool; 3]) -> bool {
        let listed = self
            .types
            .iter()
            .find(|(one, _)| one.eq_ignore_ascii_case(name));
        self.of_a_region(regions) || listed.is_some_and(|(_, allowed)| *allowed)
    }

    /// Whether the map allows every type of one of `regions`.
    pub fn of_a_region(&self, regions: [bool; 3]) -> bool {
        self.every
            .iter()
            .zip(regions)
            .any(|(every, of)| *every && of)
    }
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let end = at.checked_add(4)?;
    Some(u32::from_le_bytes(bytes.get(at..end)?.try_into().ok()?))
}

/// Reads what a version-9701 map says of its locomotives; `None` when the record
/// or the list is not where it should be.
pub fn read(bytes: &[u8]) -> Option<Allowed> {
    crate::formats::meaning(bytes)?;
    if u32_at(bytes, SCENARIO_TAG_AT)? != SCENARIO_TAG {
        return None;
    }
    let flag = |offset: usize| Some(*bytes.get(SCENARIO_TAG_AT + offset)? != 0);
    let every = [flag(EVERY)?, flag(EVERY + 1)?, flag(EVERY + 2)?];
    let any_time = flag(ANY_TIME)?;
    let tag = LIST_TAG.to_le_bytes();
    let from = SCENARIO_TAG_AT + EVERY;
    let types = bytes
        .get(from..)?
        .windows(4)
        .enumerate()
        .filter(|(_, window)| *window == tag)
        .find_map(|(at, _)| list(bytes, from + at + 4))?;
    Some(Allowed {
        any_time,
        every,
        types,
    })
}

/// The list whose first word is at `at`.
fn list(bytes: &[u8], at: usize) -> Option<Vec<(String, bool)>> {
    // A collection of records of one width, as [`crate::fixed`] has them.
    if u32_at(bytes, at)? != 1 || u32_at(bytes, at + 4)? as usize != RECORD_BYTES {
        return None;
    }
    let capacity = u32_at(bytes, at + 16)? as usize;
    let count = u32_at(bytes, at + 20)? as usize;
    if capacity > MOST || count > capacity {
        return None;
    }
    let start = at + HEADER_BYTES + ((capacity + 8) >> 3);
    let end = start + count * RECORD_BYTES;
    if u32_at(bytes, end)? != LIST_END {
        return None;
    }
    let (records, _) = bytes.get(start..end)?.as_chunks::<RECORD_BYTES>();
    records
        .iter()
        .map(|record| {
            let name = &record[..NAME_BYTES];
            let used = name.iter().position(|byte| *byte == 0)?;
            let name: String = name[..used].iter().map(|byte| char::from(*byte)).collect();
            // The one name the original mends as it loads a map (`0x00443a50`).
            // Others of an earlier catalogue stay and fit nothing.
            let name = match name.as_str() {
                "H10 2-8-2 " => name.trim_end().to_owned(),
                _ => name,
            };
            Some((name, u32_at(record, NAME_BYTES)? != 0))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(types: &[(&str, u32)], every: [u8; 3]) -> Vec<u8> {
        let mut bytes = vec![0u8; 21_250];
        bytes[SCENARIO_TAG_AT..SCENARIO_TAG_AT + 4].copy_from_slice(&SCENARIO_TAG.to_le_bytes());
        bytes[SCENARIO_TAG_AT + EVERY..SCENARIO_TAG_AT + EVERY + 3].copy_from_slice(&every);
        let count = types.len() as u32;
        let mut words = vec![LIST_TAG, 1, 65, 2, 2, count + 1, count, 0];
        words.extend([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        for word in words {
            bytes.extend(word.to_le_bytes());
        }
        bytes.extend(vec![0u8; (types.len() + 9) >> 3]);
        for (name, allowed) in types {
            let mut record = [0u8; RECORD_BYTES];
            record[..name.len()].copy_from_slice(name.as_bytes());
            record[NAME_BYTES..].copy_from_slice(&allowed.to_le_bytes());
            bytes.extend(record);
        }
        bytes.extend(LIST_END.to_le_bytes());
        bytes
    }

    #[test]
    fn a_type_is_allowed_by_its_name_or_its_region() {
        let types = [("Early 2-2-0", 1), ("Late", 0), ("late", 1)];
        let found = read(&map(&types, [0, 1, 0])).expect("a list");
        assert_eq!(found.types.len(), 3);
        assert!(!found.any_time);
        assert!(found.allows("EARLY 2-2-0", [true, false, false]));
        // The first record of a name counts, and one that is not listed is not.
        assert!(!found.allows("Late", [true, false, true]));
        assert!(!found.allows("Unheard of", [true, false, true]));
        // Unless the map allows all of its region.
        assert!(found.allows("Unheard of", [false, true, false]));
    }

    #[test]
    fn a_broken_list_does_not_read() {
        let good = map(&[("One", 1)], [0; 3]);
        assert!(read(&good).is_some());
        assert!(read(&good[..good.len() - 1]).is_none());
        let mut other = good.clone();
        other[SCENARIO_TAG_AT] ^= 1;
        assert!(read(&other).is_none());
    }

    #[test]
    fn every_shipped_map_has_a_list() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the maps' locomotives");
            return;
        };
        let maps = std::fs::read_dir(std::path::Path::new(&home).join("maps")).expect("maps");
        let mut lists = std::collections::BTreeMap::new();
        for path in maps.flatten().map(|entry| entry.path()) {
            if path.extension().is_none_or(|end| end != "gmp") {
                continue;
            }
            let bytes = std::fs::read(&path).expect("a map");
            if crate::map::GmpMap::peek_version(&bytes) != Some(9701) {
                continue;
            }
            let name = path.file_stem().expect("a name").to_string_lossy();
            let found = read(&bytes).unwrap_or_else(|| panic!("{name} has no list"));
            assert!(!found.any_time, "{name}");
            lists.insert(name.into_owned(), found);
        }
        assert_eq!(lists.len(), 40);
        assert_eq!(lists["Germantown"].every, [true, false, false]);
        assert_eq!(lists["Ireland"].every, [false, true, false]);
        // By the names of the catalogue, not by the older ones some lists have.
        use crate::typed::{scan_family, CarType, Locomotive};
        let dir = std::path::Path::new(&home).join("Data/EngineTypes");
        let engines = scan_family(&dir, "lco", Locomotive::parse).records;
        let cars = scan_family(&dir, "car", CarType::parse).records;
        let allowed = |map: &str| {
            let sold = cars.iter().filter(|(_, car)| car.flag == 2);
            sold.filter(|(_, car)| {
                let file = format!("{}.lco", car.lco_name);
                let engine = engines
                    .iter()
                    .find(|(at, _)| at.eq_ignore_ascii_case(&file));
                let (_, engine) = engine.expect("its descriptor");
                lists[map].allows(&car.display_name, engine.regions())
            })
            .count()
        };
        assert_eq!(allowed("Germantown"), 32);
        assert_eq!(allowed("British Isles"), 5);
        // The answer to a choice gives the first ones here.
        assert_eq!(allowed("South East Australia"), 0);
    }
}
