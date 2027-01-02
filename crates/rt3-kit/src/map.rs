//! Reader for Railroad Tycoon 3 `.gmp` scenario maps (prelude, milestone 3).
//!
//! Proven so far (see `docs/evidence/gmp-format-v1.md`; claim level
//! **parse — prelude only**):
//!
//! ```text
//! u32 version = 9701
//! map record, 20,268 bytes:
//!   extent/config words at +8..0x27 (semantics open; 320/384-class values)
//!   scenario intro text at +0x78 (NUL-terminated prose — never committed)
//! u32 skipped, then two 3,001-byte auxiliary records
//!   (0xCC debug fill tolerated — largely unused in shipped files)
//! map-specific tail follows (terrain + objects; grammar open)
//! ```
//!
//! The save-side framing is proven (`RT3.exe` `0x00444dd0` writes this
//! record via `0x00531340` tag writes and a `0x00531030` raw write of
//! 20,268 bytes; the reader mirrors it). The tail — including the
//! terrain heights (`rt3-kit::terrain`, coarse grid proven) and objects —
//! is only partially decoded; the reader exposes its offset and length
//! only.

use std::fs;
use std::path::{Path, PathBuf};

use crate::formats::{new_in_1_06, V9609, V9610, V9701, V9901};
use crate::profile::Rules;

/// Total size of the fixed map record after the version word.
pub const MAP_RECORD_LEN: usize = 20_268;
/// Offset of the scenario text inside the map record.
pub const TEXT_OFFSET: usize = 0x78;

pub(crate) const SCENARIO_FRAME_AT: usize = 974;
pub(crate) const SCENARIO_PAYLOAD_AT: usize = SCENARIO_FRAME_AT + 4;
pub(crate) const SCENARIO_CLOSE_AT: usize = SCENARIO_PAYLOAD_AT + MAP_RECORD_LEN;

pub(crate) fn scenario_payload(bytes: &[u8]) -> Option<&[u8]> {
    if bytes.get(SCENARIO_FRAME_AT..SCENARIO_PAYLOAD_AT)? != 0x32c8u32.to_le_bytes()
        || bytes.get(SCENARIO_CLOSE_AT..SCENARIO_CLOSE_AT + 4)? != 0x32c9u32.to_le_bytes()
    {
        return None;
    }
    bytes.get(SCENARIO_PAYLOAD_AT..SCENARIO_CLOSE_AT)
}

/// An error raised while reading a `.gmp` map.
#[derive(Debug)]
pub struct MapError {
    path: PathBuf,
    detail: String,
}

impl MapError {
    /// The failure detail, without the machine-specific path.
    pub fn detail(&self) -> &str {
        &self.detail
    }
}

impl std::fmt::Display for MapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.detail)
    }
}

impl std::error::Error for MapError {}

/// A parsed `.gmp` map prelude.
#[derive(Debug, Clone, PartialEq)]
pub struct GmpMap {
    /// Format version (9701 in every shipped map).
    pub version: u32,
    /// The eight extent/config words from the map record (semantics open).
    pub extents: [u32; 8],
    /// Scenario intro text length in bytes (the prose itself is original
    /// content and is not retained by tools).
    pub text_len: usize,
    /// File offset where the map-specific tail begins (after the version,
    /// map record, one skipped word and the two auxiliary records).
    pub tail_offset: u64,
    /// Tail length in bytes.
    pub tail_len: u64,
    /// Total file size.
    pub file_len: u64,
}

impl GmpMap {
    /// Opens and parses the prelude of a `.gmp` map.
    pub fn open(path: &Path) -> Result<GmpMap, MapError> {
        let bytes = fs::read(path).map_err(|e| MapError {
            path: path.to_path_buf(),
            detail: format!("{e}"),
        })?;
        Self::from_bytes(path, &bytes)
    }

    /// Peeks at the version word without parsing the prelude.
    pub fn peek_version(bytes: &[u8]) -> Option<u32> {
        (bytes.len() >= 4).then(|| u32::from_le_bytes(bytes[0..4].try_into().unwrap()))
    }

    /// Parses a map image held in memory, of version 9701 or one of the two before.
    pub fn from_bytes(path: &Path, bytes: &[u8]) -> Result<GmpMap, MapError> {
        Self::from_bytes_by(Rules::V105, path, bytes)
    }

    /// Parses a map that a run of these rules can play: beside version 9701 and before one that the
    /// community patch wrote, for a run of 1.06, if it has nothing that is new there
    /// ([`crate::formats::new_in_1_06`]).
    pub fn from_bytes_by(rules: Rules, path: &Path, bytes: &[u8]) -> Result<GmpMap, MapError> {
        let whole = Self::parse(path, bytes)?;
        let new = match whole.version {
            V9609 | V9610 | V9701 => return Ok(whole),
            V9901 if rules == Rules::Community106 => new_in_1_06(bytes),
            version => {
                return Err(MapError {
                    path: path.to_path_buf(),
                    detail: format!("unsupported .gmp version {version}"),
                })
            }
        };
        match new {
            None => Ok(whole),
            Some(what) => Err(MapError {
                path: path.to_path_buf(),
                detail: format!("version 9901 with {what}, which is not played yet"),
            }),
        }
    }

    /// The map's own record in a save, which begins as a map does. Who asks has seen that
    /// the save is one a session can begin from ([`crate::save::state_from_bytes`]).
    pub fn of_save(path: &Path, bytes: &[u8]) -> Result<GmpMap, MapError> {
        Self::parse(path, bytes)
    }

    fn parse(path: &Path, bytes: &[u8]) -> Result<GmpMap, MapError> {
        let err = |detail: String| MapError {
            path: path.to_path_buf(),
            detail,
        };
        if bytes.len() < 4 + MAP_RECORD_LEN {
            return Err(err(format!(
                "truncated: {} bytes, need at least {}",
                bytes.len(),
                4 + MAP_RECORD_LEN
            )));
        }
        let version = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
        let record = &bytes[4..4 + MAP_RECORD_LEN];
        let mut extents = [0u32; 8];
        for (i, slot) in extents.iter_mut().enumerate() {
            let off = 8 + 4 * i;
            *slot = u32::from_le_bytes(record[off..off + 4].try_into().unwrap());
        }
        let text_field = &record[TEXT_OFFSET..];
        let Some(nul) = text_field.iter().position(|b| *b == 0) else {
            return Err(err("scenario text is not NUL-terminated".to_string()));
        };
        // The text is 8-bit (Windows codepage) prose; only its length is
        // retained, never the content.
        let text_len = nul;
        // version (4) + record (20,268) + skip (4) + 2 × (3,001)
        let tail_offset: u64 = 4 + MAP_RECORD_LEN as u64 + 4 + 2 * 3001;
        if (bytes.len() as u64) < tail_offset {
            return Err(err(format!(
                "truncated before the tail: {} bytes, need {tail_offset}",
                bytes.len()
            )));
        }
        Ok(GmpMap {
            version,
            extents,
            text_len,
            tail_offset,
            tail_len: bytes.len() as u64 - tail_offset,
            file_len: bytes.len() as u64,
        })
    }

    /// The map record's three year words, read from the extent words 2 to 4
    /// (`docs/evidence/m10-scenario-start-v1.md`). Over the 40 shipped
    /// version-9701 maps the first is never above the third and the third
    /// never above the second, and the three are equal in 28 of the 40.
    pub fn year_words(&self) -> [u32; 3] {
        [self.extents[2], self.extents[3], self.extents[4]]
    }

    /// The scenario's start year (declared): the third year word, the one
    /// that lies between the other two. It is 1829 for *British Isles*, the
    /// January 1829 a fresh native game showed, and 1840 for *Go West!*; the
    /// tagged calendar's own year (1830, 1870, ...) is a template value the
    /// game does not start from.
    pub fn start_year(&self) -> u32 {
        self.year_words()[2]
    }
}

/// The three year words of a map ([`GmpMap::year_words`]) from its bytes, of whatever version.
pub fn year_words_of(bytes: &[u8]) -> Option<[u32; 3]> {
    let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    // The file's version, and two words of the record.
    Some([word(20)?, word(24)?, word(28)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(text: &str) -> Vec<u8> {
        let mut d = vec![0u8; 4 + MAP_RECORD_LEN + 4 + 2 * 3001 + 128];
        d[0..4].copy_from_slice(&9701u32.to_le_bytes());
        // extents at record+8
        d[12..16].copy_from_slice(&320u32.to_le_bytes());
        d[16..20].copy_from_slice(&448u32.to_le_bytes());
        // text at record+0x78 (file offset 4+0x78)
        let t = text.as_bytes();
        d[4 + TEXT_OFFSET..4 + TEXT_OFFSET + t.len()].copy_from_slice(t);
        d
    }

    #[test]
    fn parses_fixture() {
        let d = fixture("A test brief.");
        let map = GmpMap::from_bytes(Path::new("test.gmp"), &d).unwrap();
        assert_eq!(map.version, 9701);
        assert_eq!(map.extents[0], 320);
        assert_eq!(map.extents[1], 448);
        assert_eq!(map.text_len, "A test brief.".len());
        assert_eq!(map.tail_offset, 4 + 20_268 + 4 + 6_002);
        assert_eq!(map.tail_len, 128);
    }

    #[test]
    fn reads_the_year_words() {
        let mut d = fixture("x");
        for (index, year) in [1900u32, 1910, 1905].into_iter().enumerate() {
            d[20 + 4 * index..24 + 4 * index].copy_from_slice(&year.to_le_bytes());
        }
        let map = GmpMap::from_bytes(Path::new("y.gmp"), &d).unwrap();
        assert_eq!(map.year_words(), [1900, 1910, 1905]);
        assert_eq!(map.start_year(), 1905);
        assert_eq!(year_words_of(&d), Some(map.year_words()));
    }

    #[test]
    fn rejects_bad_version_and_truncation() {
        let mut d = fixture("x");
        d[0..4].copy_from_slice(&9700u32.to_le_bytes());
        assert!(GmpMap::from_bytes(Path::new("v.gmp"), &d).is_err());
        assert!(GmpMap::from_bytes(Path::new("t.gmp"), &d[..100]).is_err());
    }

    const SCENARIO_SLOT_BYTES: usize = 0x4e1;

    fn scenario_slots<'a>(map: &str, bytes: &'a [u8]) -> &'a [[u8; SCENARIO_SLOT_BYTES]] {
        const SLOT_TABLE_AT: usize = 0x0fe3;
        const SLOT_COUNT: usize = 12;

        // The payload starts at object +4. The slot table starts at object +0xfe7.
        let payload =
            scenario_payload(bytes).unwrap_or_else(|| panic!("{map}: invalid tagged frame"));
        let table = &payload[SLOT_TABLE_AT..SLOT_TABLE_AT + SLOT_COUNT * SCENARIO_SLOT_BYTES];
        table.as_chunks::<SCENARIO_SLOT_BYTES>().0
    }

    fn count_scenario_slots(map: &str, bytes: &[u8], bins: &mut [usize; 6]) {
        for (index, slot) in scenario_slots(map, bytes).iter().enumerate() {
            let label_field = &slot[..61];
            let end = label_field
                .iter()
                .position(|&byte| byte == 0)
                .unwrap_or_else(|| panic!("{map}: slot {index} label lacks a NUL terminator"));
            assert!(
                end > 0 && label_field[..end].is_ascii(),
                "{map}: slot {index} label must be nonempty ASCII"
            );
            let count = u32::from_le_bytes(slot[61..65].try_into().unwrap()) as usize;
            assert!(count < bins.len(), "{map}: slot {index} rule count {count}");
            let word = f32::from_le_bytes(slot[1005..1009].try_into().unwrap());
            assert!(
                (3.0..=50.0).contains(&word),
                "{map}: slot {index} word outside the observed range"
            );
            bins[count] += 1;
        }
    }

    fn check_calendar(name: &str, bytes: &[u8]) -> ([u16; 5], [u16; 5]) {
        let calendar = crate::calendar::read(bytes)
            .unwrap_or_else(|| panic!("{name}: invalid scenario calendar"));
        let parts = |date: crate::calendar::Date| {
            [
                date.year,
                date.month.into(),
                date.day.into(),
                date.hour.into(),
                date.minute.into(),
            ]
        };
        (parts(calendar.start), parts(calendar.current))
    }

    #[test]
    fn checks_calendar_in_private_saves() {
        use std::io::Read;

        let january = [1829, 1, 1, 0, 0];
        for (name, expected) in [
            ("RT3_SAVE", None),
            ("RT3_CONTROL_SAVE", Some(january)),
            ("RT3_CONTROL_SAVE_2", Some(january)),
            ("RT3_TRACK_SAVE", Some([1829, 2, 13, 3, 0])),
        ] {
            let Some(path) = std::env::var_os(name) else {
                eprintln!("{name} unset; skipping private calendar check");
                continue;
            };
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(path);
            let mut prefix = vec![0; SCENARIO_CLOSE_AT + 4];
            fs::File::open(path)
                .and_then(|mut save| save.read_exact(&mut prefix))
                .unwrap_or_else(|_| panic!("read tagged frame from {name}"));
            assert_eq!(GmpMap::peek_version(&prefix), Some(9701), "{name}");
            let (start, current) = check_calendar(name, &prefix);
            if let Some(expected) = expected {
                assert_eq!(start, january, "{name}: start date");
                assert_eq!(current, expected, "{name}: current date");
            }
        }
    }

    /// Checks the inventory view and tagged scenario frame across the shipped maps.
    #[test]
    fn parses_every_shipped_map() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed map check");
            return;
        };
        let mut maps = Vec::new();
        for dir in ["maps", "Data/Tutorial"] {
            let dir = Path::new(&home).join(dir);
            if let Ok(rd) = fs::read_dir(&dir) {
                let mut paths: Vec<_> = rd
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| {
                        p.extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e.eq_ignore_ascii_case("gmp"))
                            .unwrap_or(false)
                    })
                    .collect();
                paths.sort();
                maps.extend(paths);
            }
        }
        assert_eq!(maps.len(), 43, "maps/ + tutorial maps");
        let mut parsed = 0;
        let mut legacy = 0;
        let mut distinct_dates = 0;
        let mut bins = [0usize; 6];
        for path in &maps {
            let bytes = fs::read(path).unwrap();
            let map_name = path.file_name().unwrap().to_string_lossy();
            count_scenario_slots(&map_name, &bytes, &mut bins);
            let (start, current) = check_calendar(&map_name, &bytes);
            distinct_dates += usize::from(start != current);
            match GmpMap::peek_version(&bytes) {
                Some(version @ (9609 | 9610 | 9701)) => {
                    let map = GmpMap::from_bytes(path, &bytes).unwrap_or_else(|e| panic!("{e}"));
                    assert!(map.tail_len > 0, "{}", path.display());
                    match version {
                        9701 => parsed += 1,
                        _ => legacy += 1,
                    }
                }
                other => panic!("{}: unexpected version {other:?}", path.display()),
            }
        }
        assert_eq!((parsed, legacy), (40, 3), "current + legacy maps");
        assert_eq!(
            distinct_dates, 17,
            "maps with distinct start and current dates"
        );
        // 43 maps x 12 slots; exact histogram over rule counts 0..=5.
        assert_eq!(
            bins,
            [340, 30, 17, 20, 52, 57],
            "tagged-frame rule counts 0..=5 across all shipped maps"
        );
    }

    #[derive(Clone, Copy)]
    enum RuleSource {
        Scenario,
        Catalogue,
    }

    fn check_cargo_reference(field: &[u8], cargo: &[Vec<u8>], source: RuleSource) {
        let end = field[..20]
            .iter()
            .position(|&byte| byte == 0)
            .expect("cargo name terminator");
        let name = field[..end].to_ascii_lowercase();
        let position = cargo.binary_search(&name).expect("installed cargo name");
        let stored = u32::from_le_bytes(field[20..24].try_into().unwrap());
        let expected = match source {
            RuleSource::Scenario => position as u32 + 1,
            RuleSource::Catalogue => 0,
        };
        assert_eq!(stored, expected, "stored cargo index");
    }

    fn check_rule(
        rule: &[u8; 188],
        cargo: &[Vec<u8>],
        source: RuleSource,
        bins: &mut [[usize; 6]; 2],
    ) -> (i16, i16) {
        let u32_at = |offset| u32::from_le_bytes(rule[offset..offset + 4].try_into().unwrap());
        let f32_at = |offset| f32::from_bits(u32_at(offset));
        let kind = u32_at(0) as usize;
        let count = u32_at(44) as usize;
        assert!(
            kind < bins.len() && count < bins[kind].len(),
            "rule kind and input count"
        );
        bins[kind][count] += 1;

        let (output_range, input_range) = match source {
            RuleSource::Scenario => (1.0..=26.0, 1.0..=36.0),
            RuleSource::Catalogue => (0.06..=3.0, 0.01..=6.0),
        };
        if kind == 0 {
            check_cargo_reference(&rule[8..32], cargo, source);
            assert!(output_range.contains(&f32_at(4)), "output amount");
        } else {
            assert_eq!(f32_at(4), 0.0, "kind-1 output word");
            let field = &rule[8..28];
            let end = field
                .iter()
                .position(|&byte| byte == 0)
                .expect("kind-1 field terminator");
            let text = &field[..end];
            match source {
                RuleSource::Scenario => assert!(text.is_empty(), "scenario kind-1 field"),
                RuleSource::Catalogue => assert!(
                    text.starts_with(b"{") && text.ends_with(b"}") && text.is_ascii(),
                    "catalogue kind-1 field"
                ),
            }
        }
        for input in rule[48..48 + 28 * count].as_chunks::<28>().0 {
            check_cargo_reference(input, cargo, source);
            let quantity = f32::from_le_bytes(input[24..28].try_into().unwrap());
            assert!(input_range.contains(&quantity), "input amount");
        }
        (
            i16::from_le_bytes(rule[32..34].try_into().unwrap()),
            i16::from_le_bytes(rule[34..36].try_into().unwrap()),
        )
    }

    #[test]
    fn checks_behavior_rules_in_maps_and_catalogue() {
        use crate::typed::{scan_family, BuildingBehavior, CargoType};
        use std::io::Read;

        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping behavior rule check");
            return;
        };
        let home = std::path::PathBuf::from(home);
        let scan = scan_family(&home.join("Data/CargoTypes"), "cty", CargoType::parse);
        assert!(scan.failures.is_empty(), "cargo types must parse");
        let mut cargo: Vec<_> = scan
            .records
            .iter()
            .map(|(_, cargo)| cargo.name.as_bytes().to_ascii_lowercase())
            .collect();
        cargo.sort_unstable();
        assert_eq!(cargo.len(), 41);

        let mut map_bins = [[0; 6]; 2];
        let mut maps = 0;
        for folder in ["maps", "Data/Tutorial"] {
            for entry in fs::read_dir(home.join(folder)).expect("maps directory") {
                let path = entry.expect("map directory entry").path();
                if !path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("gmp"))
                {
                    continue;
                }
                maps += 1;
                let map = path.file_name().unwrap().to_string_lossy();
                let mut bytes = vec![0; SCENARIO_CLOSE_AT + 4];
                fs::File::open(&path)
                    .expect("map")
                    .read_exact(&mut bytes)
                    .expect("tagged frame");
                for slot in scenario_slots(&map, &bytes) {
                    let count = u32::from_le_bytes(slot[61..65].try_into().unwrap()) as usize;
                    assert!(count <= 5, "{map}: scenario rule count");
                    for rule in slot[65..65 + 188 * count].as_chunks::<188>().0 {
                        let bounds = check_rule(rule, &cargo, RuleSource::Scenario, &mut map_bins);
                        assert_eq!(bounds, (1800, 9999), "{map}: scenario rule bounds");
                    }
                }
            }
        }
        assert_eq!(maps, 43);
        assert_eq!(map_bins, [[202, 88, 0, 0, 0, 0], [0, 327, 0, 0, 0, 0]]);

        let mut bca_bins = [[0; 6]; 2];
        let mut bca_bounds = std::collections::BTreeMap::new();
        let mut catalogue = 0;
        for entry in fs::read_dir(home.join("Data/BuildingTypes")).expect("building directory") {
            let path = entry.expect("building directory entry").path();
            if !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("bca"))
            {
                continue;
            }
            catalogue += 1;
            let data = fs::read(&path).expect("behavior file");
            let behavior = BuildingBehavior::parse(&path, &data)
                .unwrap_or_else(|_| panic!("behavior file framing"));
            for rule in data[55..55 + 188 * behavior.count as usize]
                .as_chunks::<188>()
                .0
            {
                let bounds = check_rule(rule, &cargo, RuleSource::Catalogue, &mut bca_bins);
                *bca_bounds.entry(bounds).or_insert(0) += 1;
            }
        }
        assert_eq!(catalogue, 67);
        assert_eq!(bca_bins, [[20, 38, 6, 0, 0, 0], [0, 35, 0, 0, 0, 0]]);
        assert_eq!(
            bca_bounds,
            std::collections::BTreeMap::from([
                ((1800, 1876), 3),
                ((1800, 1910), 2),
                ((1800, 1950), 1),
                ((1800, 1955), 1),
                ((1800, 9999), 85),
                ((1856, 1928), 1),
                ((1856, 1935), 1),
                ((1905, 9999), 1),
                ((1910, 9999), 1),
                ((1935, 9999), 1),
                ((1945, 9999), 1),
                ((1950, 9999), 1),
            ]),
            "standalone rule bounds"
        );
    }
}
