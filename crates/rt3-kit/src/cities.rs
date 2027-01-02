//! City collections (`0x332d` / `0x5209`) from `.gmp` maps.
//!
//! Original reader: `RT3.exe 0x00421510` (`gpdCityDB`). This module
//! proves structural framing and retains raw labels; gameplay meanings
//! of the remaining blob fields are open.

pub const CITY_BLOB_BYTES: usize = 905;
pub const LABEL_OFFSET: usize = 854;
pub const LABEL_BYTES: usize = 48;
const MAX_CITY_SLOTS: usize = 1024;

const BONUS_OFFSET: usize = 0x276;
const BONUS_PAID_OFFSET: usize = 0x302;

#[derive(Debug, Clone, PartialEq)]
pub struct CityRecord {
    pub slot: usize,
    pub prefix: [u8; 6],
    pub data: Vec<u8>,
}

impl CityRecord {
    /// What the city offers to the first railroad that connects it, nothing for none, and
    /// whether it has paid such a bonus (`docs/evidence/city-bonus-v1.md`).
    pub fn connection_bonus(&self) -> Option<(i32, bool)> {
        let word = |at: usize| {
            let word = self.data.get(at..at + 4)?.try_into().ok()?;
            Some(i32::from_le_bytes(word))
        };
        Some((word(BONUS_OFFSET)?, word(BONUS_PAID_OFFSET)? != 0))
    }

    /// Raw fixed-size label field. Some shipped records have leading
    /// non-text bytes; no silent normalization is performed.
    pub fn label_bytes(&self) -> Option<&[u8]> {
        self.data.get(LABEL_OFFSET..LABEL_OFFSET + LABEL_BYTES)
    }

    /// The name as the map has it, one byte to a letter.
    pub fn label(&self) -> Option<String> {
        let used = self.label_bytes()?.split(|byte| *byte == 0).next()?;
        Some(used.iter().map(|byte| char::from(*byte)).collect())
    }

    /// The same as it was read till #780: a letter beyond ASCII was lost.
    pub fn label_without_letters(&self) -> Option<String> {
        let used = self.label_bytes()?.split(|byte| *byte == 0).next()?;
        Some(String::from_utf8_lossy(used).into_owned())
    }

    /// What the record says about the town or region as a place to build in
    /// (`docs/evidence/freight-model-v1.md`). The record is the game's object
    /// as it stands, so the offsets are the executable's.
    pub fn place(&self) -> Option<Place> {
        let word = |at: usize| u32_at(&self.data, at);
        let float = |at: usize| Some(f32::from_bits(word(at)?)).filter(|v| v.is_finite());
        Some(Place {
            id: u16::try_from(word(0x23a)?).ok()?,
            region: word(0x23e)? != 0,
            cells: word(0x242)?,
            reach: word(0x256)?,
            size: float(0x25e)?,
            style: word(0x272)?,
            trade: usize::try_from(word(0x2f2)?).ok()?,
            port: word(0x2fa)? != 0,
            warehouse: word(0x2fe)? != 0,
        })
    }
}

impl CityRecord {
    /// What the town's buildings made and used last year, and 0.12 for each size of its
    /// houses (`0x00420d40`): by it a rival values the town.
    pub fn loads_last_year(&self) -> Option<f64> {
        let float = |at: usize| Some(f64::from(f32::from_bits(u32_at(&self.data, at)?)));
        let loads = float(0x306)? + float(0x30a)? + 0.12 * float(0x30e)?;
        Some(loads).filter(|loads| loads.is_finite())
    }
}

/// A city record read as a place: a town, or one of the regions that fill the
/// land between them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub id: u16,
    pub region: bool,
    /// Coarse cells of land it owns.
    pub cells: u32,
    /// How far a town spreads, in terrain cells (10 in the maps looked at).
    pub reach: u32,
    /// A town's size, about 10 to 200; a region's density in percent.
    pub size: f32,
    /// Which of the six styles its buildings have.
    pub style: u32,
    /// The slot of [`crate::trade::ScenarioTrade::trades`] its port or
    /// warehouse follows, and which of the two it has.
    pub trade: usize,
    pub port: bool,
    pub warehouse: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CityCollection {
    pub section_offset: usize,
    pub capacity: usize,
    pub records: Vec<CityRecord>,
    /// Offset of the `0x520a` tag ending the fixed collection area.
    pub end_offset: usize,
}

fn u32_at(bytes: &[u8], off: usize) -> Option<u32> {
    let end = off.checked_add(4)?;
    Some(u32::from_le_bytes(bytes.get(off..end)?.try_into().ok()?))
}

fn take<'a>(bytes: &'a [u8], off: &mut usize, len: usize) -> Option<&'a [u8]> {
    let end = off.checked_add(len)?;
    let out = bytes.get(*off..end)?;
    *off = end;
    Some(out)
}

fn parse_candidate(bytes: &[u8], section: usize) -> Option<CityCollection> {
    let collection = section.checked_add(4)?;
    let header = section.checked_add(8)?;
    if u32_at(bytes, section)? != 0x332d
        || u32_at(bytes, collection)? != 0x5209
        || u32_at(bytes, header)? != 0
        || u32_at(bytes, header + 4)? != 6
        || u32_at(bytes, header + 8)? != 10
        || u32_at(bytes, header + 12)? != 20
        || u32_at(bytes, header + 24)? != 0
    {
        return None;
    }
    let capacity = u32_at(bytes, header + 16)? as usize;
    let active = u32_at(bytes, header + 20)? as usize;
    if capacity > MAX_CITY_SLOTS || active > capacity {
        return None;
    }
    for i in 0..4 {
        let level = header.checked_add(28 + i * 12)?;
        let expected = if i == 0 { 1 } else { 0 };
        if u32_at(bytes, level)? != expected
            || u32_at(bytes, level + 4)? != 0
            || u32_at(bytes, level + 8)? != 0
        {
            return None;
        }
    }
    let mut off = header.checked_add(76)?;
    let mask_bytes = capacity.checked_add(7)? / 8;
    let mask = take(bytes, &mut off, mask_bytes)?;
    let mut records = Vec::new();
    records.try_reserve_exact(active).ok()?;
    for slot in 0..capacity {
        if mask[slot / 8] & (1 << (slot % 8)) != 0 {
            continue;
        }
        if records.len() >= active {
            return None;
        }
        let prefix = take(bytes, &mut off, 6)?.try_into().ok()?;
        let len = u16::from_le_bytes(take(bytes, &mut off, 2)?.try_into().ok()?) as usize;
        if len != CITY_BLOB_BYTES {
            return None;
        }
        let raw = take(bytes, &mut off, CITY_BLOB_BYTES)?;
        let mut data = Vec::new();
        data.try_reserve_exact(CITY_BLOB_BYTES).ok()?;
        data.extend_from_slice(raw);
        records.push(CityRecord { slot, prefix, data });
    }
    if records.len() != active || u32_at(bytes, off)? != 0x520a {
        return None;
    }
    Some(CityCollection {
        section_offset: section,
        capacity,
        records,
        end_offset: off,
    })
}

pub fn read(bytes: &[u8]) -> Option<CityCollection> {
    let mut off = 0x3000usize.min(bytes.len());
    while off <= bytes.len().saturating_sub(4) {
        if u32_at(bytes, off) == Some(0x332d) {
            if let Some(collection) = parse_candidate(bytes, off) {
                return Some(collection);
            }
        }
        off += 1;
    }
    None
}

/// A single nested city behavior record.
#[derive(Debug, Clone, PartialEq)]
pub struct CityBehavior<'a> {
    pub slot: usize,
    /// Saved behavior key, up to its NUL terminator.
    pub name_bytes: &'a [u8],
    /// Stored value used as a threshold by one executable branch.
    pub value: f32,
}

/// The tagged marker and nested records belonging to one active city.
#[derive(Debug, Clone, PartialEq)]
pub struct CityMarker<'a> {
    pub city_slot: usize,
    /// Three length-prefixed fields in disk order.
    pub fields: [&'a [u8]; 3],
    /// The `[x, y, z]` position anchor shared with the base city record.
    /// `x / 92` is the terrain column, `z / 92` is the row, and `y` is elevation.
    pub position: [f32; 3],
    /// Saved X, Y, Z rotation angles in radians, in disk order.
    /// The scalar rotation block applies Z, X, then Y when used as a row-vector transform.
    pub secondary: [f32; 3],
    pub behaviors: Vec<CityBehavior<'a>>,
}

/// Reads the tagged city trailer after a base collection from the same image.
///
/// Each group corresponds to one active city in record order. The reader
/// validates the marker tags, shared position bytes, nested mask and final
/// terminator. It accepts the short length prefixes observed in shipped maps.
pub fn read_markers<'a>(
    bytes: &'a [u8],
    collection: &CityCollection,
) -> Option<Vec<CityMarker<'a>>> {
    let mut off = collection.end_offset;
    marker_tag(bytes, &mut off, 0x520a)?;
    let mut markers = Vec::new();
    markers.try_reserve_exact(collection.records.len()).ok()?;
    for city in &collection.records {
        marker_tag(bytes, &mut off, 0x55f1)?;
        let mut fields = [&[][..]; 3];
        for field in &mut fields {
            let length = take(bytes, &mut off, 1)?[0];
            if length >= 0x80 {
                return None;
            }
            *field = take(bytes, &mut off, usize::from(length))?;
        }

        marker_tag(bytes, &mut off, 0x55f2)?;
        let payload = take(bytes, &mut off, 26)?;
        if payload[..12] != *city.data.get(482..494)? || payload[24..26] != 1u16.to_le_bytes() {
            return None;
        }
        let mut values = [0.0; 6];
        for (value, word) in values.iter_mut().zip(payload[..24].as_chunks::<4>().0) {
            *value = f32::from_le_bytes(*word);
            if !value.is_finite() {
                return None;
            }
        }
        let [x, y, z, a, b, c] = values;
        marker_tag(bytes, &mut off, 0x55f3)?;
        let behaviors = read_marker_behaviors(bytes, &mut off)?;
        markers.push(CityMarker {
            city_slot: city.slot,
            fields,
            position: [x, y, z],
            secondary: [a, b, c],
            behaviors,
        });
    }
    marker_tag(bytes, &mut off, 0x520b)?;
    Some(markers)
}

fn marker_tag(bytes: &[u8], off: &mut usize, tag: u32) -> Option<()> {
    (take(bytes, off, 4)? == tag.to_le_bytes()).then_some(())
}

fn read_marker_behaviors<'a>(bytes: &'a [u8], off: &mut usize) -> Option<Vec<CityBehavior<'a>>> {
    let header = take(bytes, off, 76)?;
    let mut words = header
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word));
    for expected in [1, 34, 2, 2] {
        if words.next()? != expected {
            return None;
        }
    }
    let capacity = usize::try_from(words.next()?).ok()?;
    let active = usize::try_from(words.next()?).ok()?;
    // Reserved word followed by four level triples, with only level 0 active.
    if active > capacity || !words.eq([0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]) {
        return None;
    }
    let mask = take(bytes, off, capacity.checked_add(8)? >> 3)?;
    let block = take(bytes, off, active.checked_mul(34)?)?;
    let mut slots = (0..capacity).filter(|&slot| mask[slot / 8] & (1 << (slot % 8)) == 0);
    let mut behaviors = Vec::new();
    behaviors.try_reserve_exact(active).ok()?;
    for entry in block.as_chunks::<34>().0 {
        let slot = slots.next()?;
        let end = entry[..30].iter().position(|&byte| byte == 0)?;
        let value = f32::from_le_bytes(entry[30..].try_into().ok()?);
        if end == 0 || !value.is_finite() {
            return None;
        }
        behaviors.push(CityBehavior {
            slot,
            name_bytes: &entry[..end],
            value,
        });
    }
    slots.next().is_none().then_some(behaviors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{self, HeightGrid};
    use crate::typed::{scan_family, BuildingBehavior};
    use std::collections::HashSet;
    use std::fs;

    fn push_u32(out: &mut Vec<u8>, value: u32) {
        out.extend_from_slice(&value.to_le_bytes());
    }

    fn blob(label: &[u8]) -> Vec<u8> {
        let mut data = vec![0u8; CITY_BLOB_BYTES];
        data[LABEL_OFFSET..LABEL_OFFSET + label.len()].copy_from_slice(label);
        data
    }

    /// The 43 shipped `.gmp` maps behind `RT3_HOME`.
    fn installed_map_paths(home: &str) -> Vec<std::path::PathBuf> {
        let mut paths = Vec::new();
        for dir in ["maps", "Data/Tutorial"] {
            paths.extend(
                fs::read_dir(std::path::Path::new(home).join(dir))
                    .unwrap()
                    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                    .filter(|path| path.extension().and_then(|e| e.to_str()) == Some("gmp")),
            );
        }
        paths.sort();
        paths
    }

    #[test]
    fn reads_sparse_city_slots_and_raw_labels() {
        let mut bytes = vec![0u8; 0x3000];
        push_u32(&mut bytes, 0x332d);
        push_u32(&mut bytes, 0x5209);
        for word in [0, 6, 10, 20, 3, 2, 0] {
            push_u32(&mut bytes, word);
        }
        for level in 0..4 {
            push_u32(&mut bytes, if level == 0 { 1 } else { 0 });
            push_u32(&mut bytes, 0);
            push_u32(&mut bytes, 0);
        }
        bytes.push(0b010); // slot 1 absent; slots 0 and 2 active
        for (prefix, label) in [(11u8, b"Dublin".as_slice()), (22, b"Cork".as_slice())] {
            bytes.extend_from_slice(&[prefix; 6]);
            bytes.extend_from_slice(&(CITY_BLOB_BYTES as u16).to_le_bytes());
            bytes.extend_from_slice(&blob(label));
        }
        push_u32(&mut bytes, 0x520a);
        let collection = read(&bytes).expect("city collection");
        assert_eq!(collection.capacity, 3);
        assert_eq!(collection.records.len(), 2);
        assert_eq!(collection.records[0].slot, 0);
        assert_eq!(collection.records[1].slot, 2);
        assert!(collection.records[0]
            .label_bytes()
            .unwrap()
            .starts_with(b"Dublin"));
        assert!(collection.records[1]
            .label_bytes()
            .unwrap()
            .starts_with(b"Cork"));
        for end in 0..bytes.len() {
            assert!(read(&bytes[..end]).is_none(), "accepted city prefix {end}");
        }
        let mut bad_active = bytes.clone();
        bad_active[0x301c..0x3020].copy_from_slice(&3u32.to_le_bytes());
        assert!(read(&bad_active).is_none());
        let mut bad_length = bytes.clone();
        let first_length = 0x3000 + 8 + 76 + 1 + 6;
        bad_length[first_length..first_length + 2]
            .copy_from_slice(&((CITY_BLOB_BYTES as u16 + 1).to_le_bytes()));
        assert!(read(&bad_length).is_none());
        bytes[collection.end_offset..collection.end_offset + 4]
            .copy_from_slice(&0u32.to_le_bytes());
        assert!(read(&bytes).is_none());
    }

    #[test]
    fn reads_all_shipped_city_collections() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed city check");
            return;
        };
        let paths = installed_map_paths(&home);
        assert_eq!(paths.len(), 43);
        let mut total = 0;
        let mut control_prefixed = 0;
        let mut dublin = false;
        let mut manchester = false;
        for path in paths {
            let bytes = fs::read(&path).unwrap();
            let collection =
                read(&bytes).unwrap_or_else(|| panic!("no city collection in {}", path.display()));
            assert!(collection
                .records
                .iter()
                .all(|r| r.data.len() == CITY_BLOB_BYTES));
            total += collection.records.len();
            control_prefixed += collection
                .records
                .iter()
                .filter(|r| r.label_bytes().unwrap()[0] != 0 && r.label_bytes().unwrap()[0] < 32)
                .count();
            let name = path.file_stem().unwrap().to_string_lossy();
            if name == "Ireland" {
                dublin = collection
                    .records
                    .iter()
                    .any(|r| r.label_bytes().unwrap().starts_with(b"Dublin"));
            }
            if name == "British Isles" {
                manchester = collection
                    .records
                    .iter()
                    .any(|r| r.label_bytes().unwrap().starts_with(b"Manchester"));
            }
        }
        assert_eq!(total, 3_726);
        assert_eq!(control_prefixed, 3);
        assert!(dublin && manchester);
    }

    #[test]
    fn reads_grouped_city_markers_and_rejects_bad_frames() {
        let mut bytes = Vec::new();
        push_u32(&mut bytes, 0x520a);
        let mut collection = CityCollection {
            section_offset: 0,
            capacity: 7,
            records: Vec::new(),
            end_offset: 0,
        };
        let mut masks = Vec::new();
        let mut payloads = Vec::new();
        let rotation = [0.25, 0.5, 0.75];
        for (slot, x) in [(2, 1.0f32), (6, 8.0)] {
            let position = [x, 2.0, 3.0];
            let mut data = blob(b"Example");
            for (field, value) in data[482..494]
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(position)
            {
                field.copy_from_slice(&value.to_le_bytes());
            }
            collection.records.push(CityRecord {
                slot,
                prefix: [0; 6],
                data,
            });
            push_u32(&mut bytes, 0x55f1);
            bytes.extend_from_slice(b"\x04Demo\0\x01x");
            push_u32(&mut bytes, 0x55f2);
            payloads.push(bytes.len());
            for value in position.into_iter().chain(rotation) {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
            bytes.extend_from_slice(&1u16.to_le_bytes());
            push_u32(&mut bytes, 0x55f3);
            for word in [1, 34, 2, 2, 8, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] {
                push_u32(&mut bytes, word);
            }
            masks.push(bytes.len());
            bytes.extend_from_slice(&[0xfb, 0xff]);
            let mut behavior = [0; 34];
            behavior[..3].copy_from_slice(b"Key");
            behavior[30..].copy_from_slice(&0.5f32.to_le_bytes());
            bytes.extend_from_slice(&behavior);
        }
        push_u32(&mut bytes, 0x520b);
        let markers = read_markers(&bytes, &collection).expect("city marker groups");
        assert_eq!(markers.len(), 2);
        for (marker, (slot, x)) in markers.iter().zip([(2, 1.0), (6, 8.0)]) {
            assert_eq!(marker.city_slot, slot);
            assert_eq!(marker.fields, [b"Demo".as_slice(), b"", b"x"]);
            assert_eq!(marker.position, [x, 2.0, 3.0]);
            assert_eq!(marker.secondary, rotation);
            assert_eq!(
                marker.behaviors,
                [CityBehavior {
                    slot: 2,
                    name_bytes: b"Key",
                    value: 0.5
                }]
            );
        }
        for end in 0..bytes.len() {
            assert!(
                read_markers(&bytes[..end], &collection).is_none(),
                "accepted prefix {end}"
            );
        }
        let mut bad = bytes.clone();
        // Keep the rest of the frame aligned if 0x80 is treated as length 128.
        let mut extended = vec![b'x'; 129];
        extended[0] = 0x80;
        bad.splice(8..13, extended);
        assert!(
            read_markers(&bad, &collection).is_none(),
            "extended marker string"
        );

        let mut bad = bytes.clone();
        let secondary = payloads[0] + 12;
        bad[secondary..secondary + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(
            read_markers(&bad, &collection).is_none(),
            "non-finite marker float"
        );

        let mut bad = bytes.clone();
        let tail = payloads[0] + 24;
        bad[tail..tail + 2].copy_from_slice(&2u16.to_le_bytes());
        assert!(
            read_markers(&bad, &collection).is_none(),
            "unexpected marker trailer word"
        );
        let mut bad = bytes.clone();
        bad[masks[0]] &= !1;
        assert!(
            read_markers(&bad, &collection).is_none(),
            "extra active slot"
        );
        let mut bad = bytes.clone();
        bad[masks[1]] = 0xff;
        assert!(
            read_markers(&bad, &collection).is_none(),
            "missing active slot"
        );
        collection.records[1].data[482] ^= 1;
        assert!(
            read_markers(&bytes, &collection).is_none(),
            "mismatched city anchor"
        );
    }

    // The executable splits each cell along the (0, 0) to (1, 1) diagonal.
    fn grid_height(grid: &HeightGrid, row: f64, col: f64) -> f64 {
        let (r, c) = (row as usize, col as usize);
        let (v, u) = (row.fract(), col.fract());
        let start = f64::from(grid.get(r, c));
        let end = f64::from(grid.get(r + 1, c + 1));
        let side = f64::from(if u >= v {
            grid.get(r, c + 1)
        } else {
            grid.get(r + 1, c)
        });
        start + u.max(v) * (side - start) + u.min(v) * (end - side)
    }

    #[test]
    fn reads_all_shipped_city_marker_streams() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed city-marker check");
            return;
        };
        let behaviors = scan_family(
            &std::path::Path::new(&home).join("Data/BuildingTypes"),
            "bca",
            BuildingBehavior::parse,
        );
        assert!(
            behaviors.failures.is_empty(),
            "{} .bca files failed to parse",
            behaviors.failures.len()
        );
        let behavior_names: HashSet<_> = behaviors
            .records
            .iter()
            .map(|(_, behavior)| behavior.name.as_bytes().to_ascii_lowercase())
            .collect();

        let paths = installed_map_paths(&home);
        assert_eq!(paths.len(), 43);
        let mut groups = 0;
        let mut nested = 0;
        let mut matched = 0;
        let mut unmatched_names = HashSet::new();
        let mut sampled_height_matches = 0;
        let mut maps_with_all_heights_matching = 0;
        for path in paths {
            let map = path.file_name().unwrap().to_string_lossy();
            let bytes = fs::read(&path).unwrap_or_else(|_| panic!("read {map}"));
            let collection = read(&bytes).unwrap_or_else(|| panic!("{map}: no city collection"));
            let markers = read_markers(&bytes, &collection)
                .unwrap_or_else(|| panic!("{map}: city-marker framing or coordinate mismatch"));
            assert_eq!(markers.len(), collection.records.len(), "{map}");
            groups += markers.len();
            let grid = terrain::read_framed(&bytes).unwrap_or_else(|| panic!("{map}: no grid"));
            let mut height_matches = 0;
            for (marker, city) in markers.iter().zip(&collection.records) {
                assert_eq!(marker.city_slot, city.slot, "{map}");
                assert!(
                    marker.fields[0].starts_with(b"Marker"),
                    "{map}: marker name"
                );
                assert_eq!(marker.fields[0].len(), 9, "{map}: marker field length");
                assert!(
                    marker.fields[1..].iter().all(|field| field.is_empty()),
                    "{map}"
                );
                assert_eq!(marker.secondary, [0.0; 3], "{map}");

                let [x, y, z] = marker.position.map(f64::from);
                let (row, col) = (z / 92.0, x / 92.0);
                assert!(
                    (0.0..(grid.rows - 1) as f64).contains(&row)
                        && (0.0..(grid.cols - 1) as f64).contains(&col),
                    "{map}: city slot {} outside terrain grid",
                    marker.city_slot
                );
                let height = grid_height(&grid, row, col);
                assert!(height.is_finite(), "{map}: non-finite terrain sample");
                height_matches += usize::from((y - height).abs() <= 0.01);
                nested += marker.behaviors.len();
            }
            sampled_height_matches += height_matches;
            maps_with_all_heights_matching += usize::from(height_matches == markers.len());
            for record in markers.iter().flat_map(|marker| &marker.behaviors) {
                let name = record.name_bytes;
                assert!(name.is_ascii(), "{map}: invalid nested name");
                assert!(
                    (0.01..=1.0).contains(&record.value),
                    "{map}: nested threshold outside 0.01..=1.0"
                );
                let key = name.to_ascii_lowercase();
                if behavior_names.contains(&key) {
                    matched += 1;
                } else {
                    unmatched_names.insert(key);
                }
            }
        }
        assert_eq!(groups, 3_726);
        assert_eq!(sampled_height_matches, 3_440);
        assert_eq!(maps_with_all_heights_matching, 27);
        assert_eq!(nested, 26_865);
        assert_eq!(matched, 26_260, "nested names matching .bca headers");
        assert_eq!(
            nested - matched,
            605,
            "nested records without a .bca header match"
        );
        assert_eq!(unmatched_names.len(), 20, "distinct unmatched names");
        let numbered_names: HashSet<_> = (0..=8)
            .chain([11])
            .map(|index| format!("port{index:02}").into_bytes())
            .chain((0..=9).map(|index| format!("warehouse{index:02}").into_bytes()))
            .collect();
        assert!(
            unmatched_names == numbered_names,
            "distinct unmatched names must match the measured numbered-name set"
        );
    }
}
