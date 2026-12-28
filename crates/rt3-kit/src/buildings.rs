//! Placed building/industry collections (`0x3315` / `0x36b1`) and the tagged
//! marker stream that follows them, which carries each building's position
//! anchor and saved rotation.

use crate::sparse::{SparseBlobCollection, SparseBlobRecord, Spec};

pub type BuildingRecord = SparseBlobRecord;
pub type BuildingCollection = SparseBlobCollection;
pub const BUILDING_BLOB_BYTES: usize = 993;

/// The most slots there can be: a building's number is kept in 16 bits, in the records
/// themselves. A town has the number of its first building (`+0x383`) and a building
/// that of the next one of its town (`+0x270`), read as words at `0x0041f813` and
/// `0x0041f87e`. The original has no other limit (`0x00518680`, `0x00517f90`). The
/// largest seen is 2,830, in a new game of *Alternate USA* (#526).
const MOST_SLOTS: usize = 1 << 16;

pub fn read(bytes: &[u8]) -> Option<BuildingCollection> {
    crate::sparse::read_with_limit(
        bytes,
        Spec {
            outer: 0x3315,
            inner: 0x36b1,
            end: 0x36b2,
            preamble: None,
            blob_bytes: Some(BUILDING_BLOB_BYTES),
            trailer_end: None,
            header2: Some(10),
            header3: Some(20),
        },
        MOST_SLOTS,
    )
}

/// Byte offset of the `[x, y, z]` position anchor in a building record blob.
pub const POSITION_OFFSET: usize = 482;

/// Byte offset of the slot of the city record a building belongs to.
const TOWN_OFFSET: usize = 0x26e;
/// Ten years of what a building used and of what it made, the running one first.
const USED_OFFSET: usize = 0x2c0;
const MADE_OFFSET: usize = 0x2e8;

/// The loads a building has used and made this year (`0x0040ca70`, `0x0040ca80`).
pub fn loads_this_year(record: &[u8]) -> Option<f64> {
    let loads = |at: usize| {
        let bytes = record.get(at..at + 4)?.try_into().ok()?;
        Some(f64::from(f32::from_le_bytes(bytes)))
    };
    let both = loads(USED_OFFSET)? + loads(MADE_OFFSET)?;
    Some(both).filter(|loads| loads.is_finite())
}

/// Years an industry's books go back, the running one first.
pub const YEARS_KEPT: usize = 10;
/// Ten years each of revenue, of material and of overhead (`0x004101e0`).
const BOOKS_OFFSETS: [usize; 3] = [0x310, 0x338, 0x360];
/// The year it was put up, which its sheet shows.
const BUILT_OFFSET: usize = 0x3d5;

/// The books of a building that makes or takes something: the year it was put up, and by
/// year, the running one first, its revenue, its material and its overhead.
pub fn books(record: &[u8]) -> Option<(u16, [[f32; YEARS_KEPT]; 3])> {
    let built = record.get(BUILT_OFFSET..BUILT_OFFSET + 2)?;
    let built = u16::from_le_bytes(built.try_into().ok()?);
    let mut lines = [[0.0; YEARS_KEPT]; 3];
    for (line, at) in lines.iter_mut().zip(BOOKS_OFFSETS) {
        let bytes = record.get(at..at + 4 * YEARS_KEPT)?;
        for (year, bytes) in line.iter_mut().zip(bytes.as_chunks::<4>().0) {
            *year = f32::from_le_bytes(*bytes);
        }
    }
    let read = lines.iter().flatten().all(|money| money.is_finite());
    read.then_some((built, lines))
}

/// Whether an industry was upgraded, by itself or for money (`0x004101e0` reads it so), and
/// how well it has done towards that by its profit and by what it gets.
const UPGRADED_OFFSET: usize = 0x246;
const SCORES_OFFSET: usize = 0x296;

/// How far an industry's upgrade has come: whether it has it, and its two scores. Of an
/// industry's record only: other buildings keep other things there.
pub fn upgrade(record: &[u8]) -> Option<(bool, [f32; 2])> {
    let word = |at: usize| record.get(at..at + 4)?.try_into().ok();
    let score = |at: usize| word(at).map(f32::from_le_bytes);
    let scores = [score(SCORES_OFFSET)?, score(SCORES_OFFSET + 4)?];
    let read = scores.iter().all(|score| score.is_finite());
    read.then_some((u32::from_le_bytes(word(UPGRADED_OFFSET)?) != 0, scores))
}

/// Whether a map has industries that stand upgraded: of the shipped ones *War Effort* alone.
pub fn any_upgraded(bytes: &[u8]) -> bool {
    let upgraded = |one: &BuildingRecord| upgrade(&one.data).is_some_and(|(upgraded, _)| upgraded);
    read(bytes).is_some_and(|all| all.records.iter().any(upgraded))
}

/// Where a map says that its cargo is made once, before the game starts, and that every cargo
/// boards a train (`RT3.lng` 3723): a word of the scenario, by its place in the file.
const ONCE_AT: usize = 974 + 0x4af7;
/// How often a building of such a map does its work then (`0x00410bb3`).
const FIRST_LOADS_OFFSET: usize = 0x391;

/// How often a building does its work before a game whose cargo is made once. On other maps
/// the byte says nothing.
pub fn first_loads(record: &[u8]) -> u8 {
    record.get(FIRST_LOADS_OFFSET).copied().unwrap_or(0)
}

/// Whether the cargo of a map, or of a save of it, is made once, before the game starts.
pub fn is_made_once(bytes: &[u8]) -> bool {
    let word = bytes.get(ONCE_AT..ONCE_AT + 4);
    word.is_some_and(|word| word != [0; 4])
}

/// Whether a map's cargo is made once before the game, and any of it is: of the shipped ones
/// *War Effort* alone. *Greenland Growing* has the word, and no building that makes anything.
pub fn any_first_loads(bytes: &[u8]) -> bool {
    is_made_once(bytes)
        && read(bytes).is_some_and(|all| {
            let mut records = all.records.iter();
            records.any(|one| first_loads(&one.data) != 0)
        })
}

/// The slot of the town or region a placed building belongs to, 0 for none.
pub fn town_slot(record: &BuildingRecord) -> Option<usize> {
    let bytes = record.data.get(TOWN_OFFSET..TOWN_OFFSET + 2)?;
    Some(usize::from(u16::from_le_bytes(bytes.try_into().ok()?)))
}

/// One placed building's tagged marker, in record order.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildingMarker<'a> {
    pub slot: usize,
    /// Three length-prefixed fields in disk order: the type name, an empty
    /// field, and a group name that equals the type name for 698 of 2,044
    /// shipped markers and otherwise names a family (for example
    /// `VictorianStations` for `VictorianStationLrg`).
    pub fields: [&'a [u8]; 3],
    /// The `[x, y, z]` anchor shared with the base record. `x / 92` is the
    /// terrain column, `z / 92` the row, and `y` the elevation.
    pub position: [f32; 3],
    /// Saved X, Y, Z rotation in radians, in disk order. Values are stored
    /// unwrapped (multiples of a turn occur), so only the value modulo
    /// 2π carries a heading.
    pub rotation: [f32; 3],
    /// The two bytes after the rotation block; meaning not decoded.
    pub flags: u16,
    /// The nested block's two length-prefixed strings: the type name, then the
    /// group name.
    pub nested: [&'a [u8]; 2],
    /// The byte after the nested strings: 0 or 1 in shipped data. Meaning
    /// not decoded.
    pub nested_flag: u8,
    /// The two words after the flag byte; meaning not decoded.
    pub words: [u32; 2],
}

fn take<'a>(bytes: &'a [u8], off: &mut usize, len: usize) -> Option<&'a [u8]> {
    let end = off.checked_add(len)?;
    let out = bytes.get(*off..end)?;
    *off = end;
    Some(out)
}

fn tag(bytes: &[u8], off: &mut usize, expected: u32) -> Option<()> {
    (take(bytes, off, 4)? == expected.to_le_bytes()).then_some(())
}

fn fields<'a>(bytes: &'a [u8], off: &mut usize) -> Option<[&'a [u8]; 3]> {
    let mut out = [&[][..]; 3];
    for field in &mut out {
        let length = take(bytes, off, 1)?[0];
        if length >= 0x80 {
            return None;
        }
        *field = take(bytes, off, usize::from(length))?;
    }
    Some(out)
}

/// Reads the tagged marker stream after a building collection from the same
/// image. Each marker corresponds to one placed building in record order; its
/// position must equal the base record's anchor byte for byte, which is what
/// ties a rotation to its building. Any deviation rejects the stream.
pub fn read_markers<'a>(
    bytes: &'a [u8],
    collection: &BuildingCollection,
) -> Option<Vec<BuildingMarker<'a>>> {
    let mut off = collection.end_offset;
    tag(bytes, &mut off, 0x36b2)?;
    let mut markers = Vec::new();
    markers.try_reserve_exact(collection.records.len()).ok()?;
    for record in &collection.records {
        tag(bytes, &mut off, 0x55f1)?;
        let outer = fields(bytes, &mut off)?;
        tag(bytes, &mut off, 0x55f2)?;
        let payload = take(bytes, &mut off, 26)?;
        if payload[..12] != *record.data.get(POSITION_OFFSET..POSITION_OFFSET + 12)? {
            return None;
        }
        let mut values = [0.0f32; 6];
        for (value, word) in values.iter_mut().zip(payload[..24].as_chunks::<4>().0) {
            *value = f32::from_le_bytes(*word);
            if !value.is_finite() {
                return None;
            }
        }
        let flags = u16::from_le_bytes([payload[24], payload[25]]);
        tag(bytes, &mut off, 0x55f3)?;
        tag(bytes, &mut off, 0x5dc1)?;
        let mut nested = [&[][..]; 2];
        for field in &mut nested {
            let length = take(bytes, &mut off, 1)?[0];
            if length >= 0x80 {
                return None;
            }
            *field = take(bytes, &mut off, usize::from(length))?;
        }
        let nested_flag = take(bytes, &mut off, 1)?[0];
        let words_raw = take(bytes, &mut off, 8)?;
        let words = [
            u32::from_le_bytes(words_raw[..4].try_into().ok()?),
            u32::from_le_bytes(words_raw[4..].try_into().ok()?),
        ];
        tag(bytes, &mut off, 0x5dc2)?;
        markers.push(BuildingMarker {
            slot: record.slot,
            fields: outer,
            position: [values[0], values[1], values[2]],
            rotation: [values[3], values[4], values[5]],
            flags,
            nested,
            nested_flag,
            words,
        });
    }
    Some(markers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reads_all_shipped_building_collections() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed building check");
            return;
        };
        let mut paths = Vec::new();
        for dir in ["maps", "Data/Tutorial"] {
            paths.extend(
                fs::read_dir(std::path::Path::new(&home).join(dir))
                    .unwrap()
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("gmp")),
            );
        }
        paths.sort();
        assert_eq!(paths.len(), 43);
        let mut total = 0;
        let mut nonempty = 0;
        for path in paths {
            let bytes = fs::read(&path).unwrap();
            let collection = read(&bytes).expect("building collection");
            nonempty += (!collection.records.is_empty()) as usize;
            total += collection.records.len();
            for record in collection.records {
                assert_eq!(record.data.len(), BUILDING_BLOB_BYTES);
                let label = record.label_bytes().unwrap();
                assert!(!label.is_empty());
                assert!(label[0] >= 32);
            }
        }
        assert_eq!(total, 2_044);
        assert_eq!(nonempty, 18);
    }

    fn push_tag(out: &mut Vec<u8>, tag: u32) {
        out.extend_from_slice(&tag.to_le_bytes());
    }

    fn push_field(out: &mut Vec<u8>, text: &[u8]) {
        out.push(text.len() as u8);
        out.extend_from_slice(text);
    }

    /// A collection of `capacity` slots with a building in the first `active` of them.
    fn collection(capacity: usize, active: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; 0x3000];
        for word in [
            0x3315,
            0x36b1,
            0,
            6,
            10,
            20,
            capacity as u32,
            active as u32,
            0,
        ] {
            push_tag(&mut bytes, word);
        }
        for level in 0..12 {
            push_tag(&mut bytes, u32::from(level == 0));
        }
        let mut mask = vec![0xffu8; (capacity + 8) >> 3];
        (0..active.min(capacity)).for_each(|slot| mask[slot / 8] &= !(1 << (slot % 8)));
        bytes.extend(mask);
        for _ in 0..active.min(capacity) {
            bytes.extend([0; 6]);
            bytes.extend((BUILDING_BLOB_BYTES as u16).to_le_bytes());
            bytes.extend([0; BUILDING_BLOB_BYTES]);
        }
        push_tag(&mut bytes, 0x36b2);
        bytes
    }

    #[test]
    fn as_many_buildings_read_as_their_numbers_can_tell_apart() {
        let size = |bytes: &[u8]| read(bytes).map(|all| (all.capacity, all.records.len()));
        // The new game of *Coast to Coast* that was refused.
        assert_eq!(size(&collection(2_770, 2_763)), Some((2_770, 2_763)));
        assert_eq!(size(&collection(MOST_SLOTS, 3)), Some((MOST_SLOTS, 3)));
        assert_eq!(size(&collection(MOST_SLOTS + 1, 3)), None);
        // Damaged counts, of the slots and of the buildings in them.
        let good = collection(2_770, 12);
        for (at, count) in [(24, u32::MAX), (24, 2_700), (28, 2_770), (28, 11), (28, 13)] {
            let mut bad = good.clone();
            bad[0x3000 + at..][..4].copy_from_slice(&count.to_le_bytes());
            assert_eq!(size(&bad), None, "{count} at {at}");
        }
        for end in (0..good.len()).step_by(97).chain([good.len() - 1]) {
            assert_eq!(size(&good[..end]), None, "cut at {end}");
        }
    }

    /// A one-record collection and a marker stream built to the layout.
    fn synthetic(rotation_y: f32) -> (BuildingCollection, Vec<u8>) {
        let mut data = vec![0u8; BUILDING_BLOB_BYTES];
        let position: Vec<u8> = [100.5f32, 12.25, 200.75]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        data[POSITION_OFFSET..POSITION_OFFSET + 12].copy_from_slice(&position);
        let mut bytes = vec![0xaa; 16];
        let end_offset = bytes.len();
        push_tag(&mut bytes, 0x36b2);
        push_tag(&mut bytes, 0x55f1);
        push_field(&mut bytes, b"Church\0");
        push_field(&mut bytes, b"");
        push_field(&mut bytes, b"Church\0");
        push_tag(&mut bytes, 0x55f2);
        bytes.extend_from_slice(&position);
        for angle in [0.0, rotation_y, 0.0f32] {
            bytes.extend_from_slice(&angle.to_le_bytes());
        }
        bytes.extend_from_slice(&257u16.to_le_bytes());
        push_tag(&mut bytes, 0x55f3);
        push_tag(&mut bytes, 0x5dc1);
        push_field(&mut bytes, b"Church\0");
        push_field(&mut bytes, b"Church\0");
        bytes.push(1);
        bytes.extend_from_slice(&7u32.to_le_bytes());
        bytes.extend_from_slice(&u32::MAX.to_le_bytes());
        push_tag(&mut bytes, 0x5dc2);
        let collection = BuildingCollection {
            section_offset: 0,
            capacity: 1,
            records: vec![BuildingRecord {
                slot: 0,
                prefix: [0; 6],
                data,
            }],
            end_offset,
            trailer: Vec::new(),
        };
        (collection, bytes)
    }

    #[test]
    fn reads_a_synthetic_marker_and_rejects_every_deviation() {
        let (collection, bytes) = synthetic(9.5);
        let markers = read_markers(&bytes, &collection).expect("markers");
        assert_eq!(markers.len(), 1);
        let marker = &markers[0];
        assert_eq!(marker.position, [100.5, 12.25, 200.75]);
        assert_eq!(marker.rotation, [0.0, 9.5, 0.0]);
        assert_eq!(marker.fields[0], b"Church\0");
        assert_eq!(marker.nested_flag, 1);
        assert_eq!(marker.words, [7, u32::MAX]);
        assert_eq!(marker.flags, 257);
        for end in 0..bytes.len() {
            assert!(
                read_markers(&bytes[..end], &collection).is_none(),
                "accepted prefix {end}"
            );
        }
        // A position that differs from the base record ties the marker to
        // the wrong building and is rejected.
        let mut moved = collection.clone();
        moved.records[0].data[POSITION_OFFSET] ^= 1;
        assert!(read_markers(&bytes, &moved).is_none());
        // A non-finite rotation is rejected.
        let (collection, bad) = synthetic(f32::NAN);
        assert!(read_markers(&bad, &collection).is_none());
        // A corrupted tag is rejected.
        let mut wrong_tag = bytes.clone();
        let tag_at = wrong_tag.len() - 4;
        wrong_tag[tag_at] ^= 1;
        assert!(read_markers(&wrong_tag, &collection).is_none());
    }

    fn installed_maps(home: &str) -> Vec<std::path::PathBuf> {
        let mut paths = Vec::new();
        for dir in ["maps", "Data/Tutorial"] {
            paths.extend(
                fs::read_dir(std::path::Path::new(home).join(dir))
                    .unwrap()
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("gmp")),
            );
        }
        paths.sort();
        paths
    }

    #[test]
    fn reads_all_shipped_building_markers() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed building marker check");
            return;
        };
        let (mut total, mut maps, mut flag_ok, mut same_names) = (0, 0, 0, 0);
        let (mut flag_one, mut unwrapped) = (0, 0);
        for path in installed_maps(&home) {
            let bytes = fs::read(&path).unwrap();
            let collection = read(&bytes).expect("building collection");
            if collection.records.is_empty() {
                continue;
            }
            let markers = read_markers(&bytes, &collection)
                .unwrap_or_else(|| panic!("markers of {}", path.display()));
            assert_eq!(markers.len(), collection.records.len());
            maps += 1;
            for marker in &markers {
                total += 1;
                flag_ok += (marker.flags == 257) as usize;
                flag_one += (marker.nested_flag == 1) as usize;
                assert!(marker.fields[1].is_empty());
                assert_eq!(marker.fields[0], marker.nested[0]);
                assert_eq!(marker.fields[2], marker.nested[1]);
                same_names += (marker.fields[0] == marker.fields[2]) as usize;
                // Only a heading about Y is ever stored.
                assert_eq!(marker.rotation[0], 0.0);
                assert_eq!(marker.rotation[2], 0.0);
                unwrapped += (marker.rotation[1].abs() > std::f32::consts::TAU) as usize;
            }
        }
        assert_eq!((maps, total), (18, 2_044));
        assert_eq!(flag_ok, 2_044);
        assert_eq!(flag_one, 10);
        assert_eq!(same_names, 698);
        assert_eq!(unwrapped, 1_409);
    }

    #[test]
    fn reads_the_building_markers_of_the_populated_save() {
        let Ok(path) = std::env::var("RT3_TRACK_SAVE") else {
            eprintln!("RT3_TRACK_SAVE unset; skipping save-backed building marker check");
            return;
        };
        let bytes = fs::read(path).unwrap();
        let collection = read(&bytes).expect("building collection");
        let markers = read_markers(&bytes, &collection).expect("markers");
        assert_eq!(markers.len(), 515);
        assert_eq!(markers[0].fields[0], b"FarmDairy\0");
        let heading = markers[0].rotation[1].rem_euclid(std::f32::consts::TAU);
        assert!((heading - std::f32::consts::PI).abs() < 1e-3, "{heading}");
    }
}
