//! How the parts of the original's buildings move: the entries `<model>_anim.3dp` of the
//! archive of models (`docs/evidence/gpu3d-v1.md`, *What moves on buildings*).
//!
//! A header of four words (a mark, the bytes of a record, how many records, and how many
//! parts), three words for each part, and the records. A record is one step of one part: how
//! far it turns and goes each time, how far in all, and how many milliseconds a time takes. A
//! part is named by a checksum of its entry's name ([`part`]), and turns about the origin in
//! that entry's header.

const MAGIC: u32 = 0xbabe;
const RECORD: usize = 360;
const HEADER: usize = 16;
const PER_PART: usize = 12;

/// One step of a part. The axes are the model's own: across, along and up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// The part, as [`part`] names it.
    pub part: u32,
    /// Degrees that it turns each time, and in all; nought where it turns without an end.
    pub turn: [f32; 3],
    pub turns: [f32; 3],
    /// How far it goes each time, and in all.
    pub shift: [f32; 3],
    pub shifts: [f32; 3],
    /// Milliseconds that a time takes, and that it rests at the end.
    pub each: u32,
    pub rest: u32,
    pub flags: u32,
}

/// It goes back the way it came.
const BACK: u32 = 1;
/// It waits for another part, goes once, or is one of several steps.
const TOLD: u32 = 0x36;

impl Motion {
    pub fn goes_back(&self) -> bool {
        self.flags & BACK != 0
    }

    /// Whether it goes on for ever by itself, and not in turn with others.
    pub fn is_alone(&self) -> bool {
        self.flags & TOLD == 0
    }
}

/// The number by which an entry of the archive is meant: a CRC-32 of its name in capitals,
/// begun at nought, and mixed with one number that is the same for all.
pub fn part(entry: &str) -> u32 {
    let mut sum = 0u32;
    for byte in entry.bytes() {
        sum ^= u32::from(byte.to_ascii_uppercase());
        for _ in 0..8 {
            sum = sum >> 1 ^ if sum & 1 == 1 { 0xedb8_8320 } else { 0 };
        }
    }
    sum ^ 0x59be_c6da
}

/// The steps of all parts; `None` for what is no such file.
pub fn read(bytes: &[u8]) -> Option<Vec<Motion>> {
    let word = |at: usize| Some(u32::from_le_bytes(*bytes.get(at..)?.first_chunk()?));
    let [magic, size, count, parts] = [word(0)?, word(4)?, word(8)?, word(12)?];
    let first = HEADER.checked_add((parts as usize).checked_mul(PER_PART)?)?;
    let records = bytes.get(first..)?;
    if magic != MAGIC
        || size as usize != RECORD
        || records.len() != (count as usize).checked_mul(RECORD)?
    {
        return None;
    }
    let record = |record: &[u8]| {
        let word = |at: usize| Some(u32::from_le_bytes(*record.get(at..)?.first_chunk()?));
        // Along comes first there, then up, then across.
        let three = |at: usize| {
            let of = |at| word(at).map(f32::from_bits).filter(|part| part.is_finite());
            Some([of(at + 8)?, of(at)?, of(at + 4)?])
        };
        Some(Motion {
            part: word(0)?,
            turn: three(4)?,
            turns: three(16)?,
            shift: three(64)?,
            shifts: three(76)?,
            each: word(124)?,
            rest: word(144)?,
            flags: word(140)?,
        })
    };
    records.chunks(RECORD).map(record).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(parts: u32, records: &[&[(usize, u32)]]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for word in [MAGIC, RECORD as u32, records.len() as u32, parts] {
            bytes.extend(word.to_le_bytes());
        }
        bytes.resize(bytes.len() + parts as usize * PER_PART, 7);
        for words in records {
            let mut record = vec![0; RECORD];
            for (at, word) in *words {
                record[*at..at + 4].copy_from_slice(&word.to_le_bytes());
            }
            bytes.extend(record);
        }
        bytes
    }

    #[test]
    fn a_part_is_named_by_its_entry_in_either_case() {
        assert_eq!(part("Windmill_Anim1.3dp"), 0xa11e_8851);
        assert_eq!(part("windmill_anim1.3DP"), 0xa11e_8851);
        assert_eq!(part("Port_anim1.3dp"), 0x2624_d9ad);
    }

    #[test]
    fn a_step_says_how_far_and_how_fast() {
        let turns: &[_] = &[(0, 9), (4, 3f32.to_bits()), (124, 48), (140, 0x300)];
        let goes: &[_] = &[
            (0, 8),
            (68, 0.5f32.to_bits()),
            (80, 6f32.to_bits()),
            (124, 60),
            (140, 0x281),
            (144, 20),
        ];
        let told: &[_] = &[(0, 8), (124, 60), (140, 0x296)];
        let all = read(&file(2, &[turns, goes, told])).unwrap();
        assert_eq!(
            (all[0].part, all[0].turn, all[0].each),
            (9, [0.0, 3.0, 0.0], 48)
        );
        assert!(all[0].is_alone() && !all[0].goes_back());
        assert_eq!(
            (all[1].shift, all[1].shifts),
            ([0.0, 0.0, 0.5], [0.0, 0.0, 6.0])
        );
        assert!(all[1].is_alone() && all[1].goes_back() && all[1].rest == 20);
        assert!(!all[2].is_alone());
    }

    #[test]
    fn what_is_no_such_file_is_refused() {
        let good = file(1, &[&[(0, 1)]]);
        assert!(read(&good).is_some());
        assert!(read(&good[..good.len() - 1]).is_none());
        assert!(read(b"3DPF").is_none() && read(&[]).is_none());
        let mut large = good.clone();
        large[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(read(&large).is_none());
    }
}
