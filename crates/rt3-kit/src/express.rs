//! The groups of passengers, mail and troops in a saved game
//! (`docs/evidence/express-v1.md`, #399): a collection of records of 25 bytes
//! between the tags `0x32cc` and `0x332a`, written for the list at `0x006ada90`. A
//! map has none.

const TAG: u32 = 0x32cc;
const END: u32 = 0x332a;
const RECORD_BYTES: usize = 25;
/// The collection's words before its level triples, and those triples.
const HEADER_BYTES: usize = 7 * 4 + 4 * 12;
const MOST: usize = 1 << 20;

/// A fifth of a load on its way or waiting for it (`0x00467f50`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Group {
    /// The train it rides on, 0 for one that waits.
    pub train: u16,
    /// The building it waits at, 0 aboard a train.
    pub at: u16,
    /// The building it set out from and the one it goes to.
    pub from: u16,
    pub to: u16,
    /// 0 passengers, 1 mail, 2 troops.
    pub kind: u8,
    /// Weeks it still waits.
    pub patience: i8,
    /// A line joins its place with the one it goes to.
    pub served: bool,
    /// Dollars for the whole way.
    pub value: f32,
    /// The parts of the way its last train carries it and all so far, of 255.
    pub leg: u8,
    pub used: u8,
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let end = at.checked_add(4)?;
    Some(u32::from_le_bytes(bytes.get(at..end)?.try_into().ok()?))
}

/// The groups of a version-9701 save, in the file's order; `None` where there is no
/// such collection.
pub fn read(bytes: &[u8]) -> Option<Vec<Group>> {
    crate::formats::meaning(bytes)?;
    let tag = TAG.to_le_bytes();
    let tags = bytes.windows(4).enumerate().filter(|(_, at)| *at == tag);
    tags.map(|(at, _)| at + 4).find_map(|at| list(bytes, at))
}

/// The collection whose first word is at `at`.
fn list(bytes: &[u8], at: usize) -> Option<Vec<Group>> {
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
    if u32_at(bytes, end)? != END {
        return None;
    }
    let (records, _) = bytes.get(start..end)?.as_chunks::<RECORD_BYTES>();
    let word =
        |record: &[u8; RECORD_BYTES], at: usize| u16::from_le_bytes([record[at], record[at + 1]]);
    let groups = records.iter().map(|record| Group {
        train: word(record, 8),
        at: word(record, 10),
        from: word(record, 12),
        to: word(record, 14),
        kind: record[16],
        patience: record[17] as i8,
        served: record[18] & 2 != 0,
        value: f32::from_le_bytes([record[19], record[20], record[21], record[22]]),
        leg: record[23],
        used: record[24],
    });
    Some(groups.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(records: &[[u8; RECORD_BYTES]]) -> Vec<u8> {
        let words = [TAG, 1, 25, 100, 100, 100, records.len() as u32, 0];
        let mut bytes = vec![7; 3];
        bytes.extend(words.iter().flat_map(|word| word.to_le_bytes()));
        bytes.extend([0; 48 + 13]);
        bytes.extend(records.iter().flatten());
        bytes.extend(END.to_le_bytes());
        bytes
    }

    #[test]
    fn a_group_is_read_where_the_original_writes_it() {
        let mut record = [0; RECORD_BYTES];
        record[10] = 36;
        record[12] = 36;
        record[14..16].copy_from_slice(&300u16.to_le_bytes());
        record[16..19].copy_from_slice(&[1, 62, 2]);
        record[19..23].copy_from_slice(&7_049.0f32.to_le_bytes());
        record[24] = 255;
        let groups = read(&saved(&[record, [0; RECORD_BYTES]])).expect("a collection");
        assert_eq!(groups.len(), 2);
        let expected = Group {
            train: 0,
            at: 36,
            from: 36,
            to: 300,
            kind: 1,
            patience: 62,
            served: true,
            value: 7_049.0,
            leg: 0,
            used: 255,
        };
        assert_eq!(groups[0], expected);
    }

    #[test]
    fn a_cut_or_foreign_collection_is_refused() {
        let whole = saved(&[[0; RECORD_BYTES]]);
        assert!(read(&whole).is_some());
        assert!(read(&whole[..whole.len() - 1]).is_none());
        let mut wide = whole.clone();
        wide[11] = 26;
        assert!(read(&wide).is_none());
        assert!(read(&[]).is_none());
    }
}
