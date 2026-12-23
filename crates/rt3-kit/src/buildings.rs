//! Placed building/industry collections (`0x3315` / `0x36b1`) and the tagged
//! marker stream that follows them, which carries each building's position
//! anchor and saved rotation.

use crate::sparse::{SparseBlobCollection, SparseBlobRecord, Spec};

pub type BuildingRecord = SparseBlobRecord;
pub type BuildingCollection = SparseBlobCollection;
pub const BUILDING_BLOB_BYTES: usize = 993;

pub fn read(bytes: &[u8]) -> Option<BuildingCollection> {
    crate::sparse::read(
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
    )
}

/// Byte offset of the `[x, y, z]` position anchor in a building record blob.
pub const POSITION_OFFSET: usize = 482;

/// Byte offset of the slot of the city record a building belongs to.
const TOWN_OFFSET: usize = 0x26e;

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
