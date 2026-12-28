//! The original's kinds of smoke, steam and dust: `Data/Other/emitters.dat`
//! (`docs/evidence/gpu3d-v1.md`). A header of three words, the last of them the count, and as
//! many records of 320 bytes: a word that differs from kind to kind, a name and the name of a
//! particle in 64 bytes each, then numbers. Those read here changed from kind to kind as their names say; what the others are
//! is not known.
//!
//! Where a model smokes is a model of its own in the archive of models, named for the model
//! and the kind: `TextileMill_BsmokeLiteGreyE1.3dp` ([`kind_of`]).

const RECORD: usize = 320;
const HEADER: usize = 12;
const MAGIC: u32 = 0xbabe;

/// One kind.
#[derive(Debug, Clone, PartialEq)]
pub struct Emitter {
    pub name: String,
    /// `smoke`, `steam` and others.
    pub particle: String,
    /// The colour at first and at last, RGB.
    pub colours: [[u8; 3]; 2],
    /// The size at first and at last.
    pub sizes: [f32; 2],
    /// The greater the larger a building's smoke is; it goes for how many puffs there are.
    pub rate: f32,
    /// The less the longer smoke is there: it goes for the share that is gone in a second.
    pub fading: f32,
    /// How much of it shows, 0 to 1: 0.8 for most smoke, and less for steam.
    pub dense: f32,
    /// How it rises: below nought for water, ore and coal, which fall, and the greater the
    /// larger a building's smoke is. In what unit is not known.
    pub rise: f32,
    /// Milliseconds between two times, for what is there now and then: 9,958 for a spark.
    pub rest: f32,
}

fn word(bytes: &[u8], at: usize) -> Option<[u8; 4]> {
    bytes.get(at..at + 4)?.try_into().ok()
}

/// The kinds of a file; `None` where it does not hold what its header says.
pub fn read(bytes: &[u8]) -> Option<Vec<Emitter>> {
    let number = |at| word(bytes, at).map(u32::from_le_bytes);
    let (magic, size, count) = (number(0)?, number(4)?, number(8)? as usize);
    let whole = magic == MAGIC
        && size as usize == RECORD
        && Some(bytes.len().checked_sub(HEADER)?) == count.checked_mul(RECORD);
    if !whole {
        return None;
    }
    let (records, _) = bytes[HEADER..].as_chunks::<RECORD>();
    records
        .iter()
        .map(|record| {
            let text = |at: usize| {
                let field = &record[at..at + 64];
                let end = field.iter().position(|byte| *byte == 0).unwrap_or(64);
                String::from_utf8_lossy(&field[..end]).into_owned()
            };
            let real = |at| {
                word(record, at)
                    .map(f32::from_le_bytes)
                    .filter(|value| value.is_finite())
            };
            // Blue comes first: so water is a pale blue there and bauxite reddish.
            let colour = |at| word(record, at).map(|[b, g, r, _]| [r, g, b]);
            Some(Emitter {
                name: text(4),
                particle: text(68),
                colours: [colour(132)?, colour(196)?],
                sizes: [real(148)?, real(152)?],
                rate: real(136)?,
                fading: real(168)?,
                dense: real(180)?,
                rise: real(164)?,
                rest: real(192)?,
            })
        })
        .collect()
}

/// The kind that an entry of the archive of models is a place of, where the entry is named
/// so and then for the kind: `TextileMill_` for a mill, and `TextileMill_Upgrade1` for what
/// is built on to it later. `None` for any other entry.
pub fn kind_of<'a>(kinds: &'a [Emitter], before: &str, entry: &str) -> Option<&'a Emitter> {
    let entry = entry.to_ascii_lowercase();
    let rest = entry.strip_prefix(&before.to_ascii_lowercase())?;
    let place = rest.strip_suffix(".3dp")?;
    let kind = place.trim_end_matches(|letter: char| letter.is_ascii_digit());
    kinds.iter().find(|one| one.name.eq_ignore_ascii_case(kind))
}

/// The place such an entry holds, in the model's own space: across, along and up. It is a
/// file of 52 bytes, a header and one `INST` with three numbers.
pub fn place(bytes: &[u8]) -> Option<[f32; 3]> {
    let known = bytes.len() == 52 && bytes.starts_with(b"3DPF") && &bytes[28..32] == b"INST";
    let real = |at| word(bytes, at).map(f32::from_le_bytes);
    let place = [real(40)?, real(44)?, real(48)?];
    (known && place.iter().all(|part| part.is_finite())).then_some(place)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(names: &[&str]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for word in [MAGIC, RECORD as u32, names.len() as u32] {
            bytes.extend(word.to_le_bytes());
        }
        for name in names {
            let mut record = vec![0; RECORD];
            record[4..4 + name.len()].copy_from_slice(name.as_bytes());
            record[68..73].copy_from_slice(b"smoke");
            record[132..136].copy_from_slice(&[1, 2, 3, 255]);
            record[196..200].copy_from_slice(&[4, 5, 6, 255]);
            for (at, value) in [
                (136, 16.5f32),
                (148, 4.0),
                (152, 8.0),
                (164, 2.9),
                (168, 0.15),
                (180, 0.8),
            ] {
                record[at..at + 4].copy_from_slice(&value.to_le_bytes());
            }
            bytes.extend(record);
        }
        bytes
    }

    #[test]
    fn a_file_of_kinds_is_read_and_a_cut_one_is_not() {
        let bytes = file(&["BsmokeLiteGreyE", "BsteamA"]);
        let kinds = read(&bytes).expect("two kinds");
        assert_eq!(kinds.len(), 2);
        let first = &kinds[0];
        assert_eq!(
            (first.name.as_str(), first.particle.as_str()),
            ("BsmokeLiteGreyE", "smoke")
        );
        assert_eq!(first.colours, [[3, 2, 1], [6, 5, 4]]);
        assert_eq!((first.sizes, first.rise), ([4.0, 8.0], 2.9));
        assert_eq!((first.rate, first.fading, first.dense), (16.5, 0.15, 0.8));
        assert_eq!(read(&bytes[..bytes.len() - 1]), None);
        assert_eq!(read(&[]), None);
        let mut other = bytes.clone();
        other[0] ^= 1;
        assert_eq!(read(&other), None);
    }

    #[test]
    fn a_place_is_of_its_model_and_its_kind_alone() {
        let kinds = read(&file(&["BsmokeLiteGreyE", "BsteamA"])).expect("two kinds");
        let of = |entry| kind_of(&kinds, "TextileMill_", entry).map(|one| one.name.as_str());
        assert_eq!(
            of("TextileMill_BsmokeLiteGreyE1.3dp"),
            Some("BsmokeLiteGreyE")
        );
        assert_eq!(of("textilemill_bsteama12.3DP"), Some("BsteamA"));
        for other in [
            "TextileMill_Body.3dp",
            "TextileMill_Upgrade1BsteamA1.3dp",
            "TextileMillB_BsteamA1.3dp",
            "Bakery_BsteamA1.3dp",
        ] {
            assert_eq!(of(other), None, "{other}");
        }
        let later = kind_of(
            &kinds,
            "TextileMill_Upgrade1",
            "TextileMill_Upgrade1BsteamA1.3dp",
        );
        assert_eq!(later, Some(&kinds[1]));
    }

    #[test]
    fn a_place_is_three_numbers_after_its_header() {
        let mut bytes = vec![0; 52];
        bytes[..4].copy_from_slice(b"3DPF");
        bytes[28..32].copy_from_slice(b"INST");
        for (at, value) in [(40, 36.2f32), (44, -14.1), (48, 64.9)] {
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        assert_eq!(place(&bytes), Some([36.2, -14.1, 64.9]));
        assert_eq!(place(&bytes[..51]), None);
        bytes[28] = b'M';
        assert_eq!(place(&bytes), None);
        assert_eq!(place(&[]), None);
    }

    /// The original's own file, where there is an installation.
    #[test]
    fn the_originals_kinds_are_as_their_names_say() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the original's emitters");
            return;
        };
        let file = std::path::Path::new(&home).join("Data/Other/emitters.dat");
        let kinds = read(&std::fs::read(file).expect("the file")).expect("its kinds");
        let of = |name: &str| kinds.iter().find(|one| one.name == name).expect("the kind");
        let [white, black] = ["BsmokeWhiteA", "BsmokeBlackA"].map(|name| of(name).colours[0]);
        assert!(white[0] > 200 && black[0] < 60);
        // From A to H the smoke of a building grows less.
        let sizes: Vec<f32> = ('A'..='H')
            .map(|one| of(&format!("BsmokeWhite{one}")).sizes[1])
            .collect();
        assert!(sizes.windows(2).all(|two| two[0] >= two[1]), "{sizes:?}");
        // Red comes first here: ore is reddish and water is not.
        let [ore, water] = ["BBauxiteA", "WaterfountainA"].map(|name| of(name).colours[0]);
        assert!(ore[0] > ore[2] && water[0] < water[2], "{ore:?} {water:?}");
        assert!(of("TsparksA").rest > 9000.0);
        // Smoke and steam rise; ore and coal fall.
        for one in &kinds {
            match one.particle.as_str() {
                "smoke" | "steam" => {
                    assert!(one.rise >= 0.0 && one.sizes[0] >= 0.0, "{one:?}");
                    assert!(one.dense > 0.0 && one.dense <= 1.0, "{one:?}");
                }
                "Bauxite" | "Coal" | "Iron" => assert!(one.rise < 0.0, "{one:?}"),
                _ => {}
            }
        }
    }
}
