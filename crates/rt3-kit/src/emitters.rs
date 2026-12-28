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
    /// How many seconds one of it is there, and how many pass until the next comes.
    pub life: f32,
    pub each: f32,
    /// How much of it shows, 0 to 1: 0.8 for most smoke, and less for steam.
    pub dense: f32,
    /// How it goes, in units a second: across, along and up; and how much more or less of
    /// each by chance.
    pub speed: [f32; 3],
    pub spread: [f32; 3],
    /// How it goes at last, and from what share of its life on it turns to that.
    pub later: Option<([f32; 3], f32)>,
    /// So far about its place it begins, over the ground.
    pub about: f32,
    /// It falls the faster the longer.
    pub falls: bool,
    /// It has its speed at the end of its life, and none at first.
    pub gathers: bool,
    pub fades: Fades,
    /// It has a colour between its two, by chance or by its age; else the first.
    pub changes: bool,
    /// Its ways are the model's and turn with it; else they are the map's.
    pub turns: bool,
}

/// When in its life it shows (`0x005662a0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fades {
    /// Wholly, but for its last tenth.
    AtTheEnd,
    /// Wholly, but for its last three tenths.
    Late,
    /// More and more.
    Never,
    /// More and more to the middle, and less from there.
    BothWays,
}

/// What pulls down that which falls, in units a second a second (`0x00556b30`).
pub const PULL: f32 = 3.3;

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
            let three = |at: [usize; 3]| Some([real(at[0])?, real(at[1])?, real(at[2])?]);
            let flags = word(record, 188).map(u32::from_le_bytes)?;
            let is = |flag: u32| flags & flag != 0;
            // Read at `0x004749d0`, `0x00555780` and `0x00565f40`.
            Some(Emitter {
                name: text(4),
                particle: text(68),
                colours: [colour(132)?, colour(196)?],
                sizes: [real(148)?, real(152)?],
                life: real(136)?,
                each: real(144)?,
                dense: real(180)?,
                speed: three([156, 160, 164])?,
                spread: three([168, 172, 176])?,
                later: match is(0x4000_0000) {
                    true => Some((three([204, 208, 212])?, real(228)?)),
                    false => None,
                },
                about: if is(0x1000) { real(236)? } else { 0.0 },
                falls: is(0x800),
                gathers: is(0x1000_0000),
                fades: match (is(0x20), is(0x40), is(0x80)) {
                    (true, ..) => Fades::Late,
                    (_, true, _) => Fades::Never,
                    (.., true) => Fades::BothWays,
                    _ => Fades::AtTheEnd,
                },
                changes: is(0x0800_0002),
                turns: is(0x1),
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
                (144, 0.51),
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
        assert_eq!((first.sizes, first.speed), ([4.0, 8.0], [0.0, 0.0, 2.9]));
        assert_eq!((first.life, first.each, first.dense), (16.5, 0.51, 0.8));
        assert_eq!((first.spread, first.later), ([0.15, 0.0, 0.0], None));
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
        // A mill's smoke goes 48 units up, and coal falls at the end of its chute.
        let mill = of("BsmokeLiteGreyE");
        assert!((mill.life * mill.speed[2] - 47.85).abs() < 0.01);
        assert_eq!(mill.fades, Fades::Late);
        let coal = of("BCoalA");
        assert_eq!(coal.later, Some(([0.0, 0.0, -12.0], 0.75)));
        assert_eq!(coal.fades, Fades::AtTheEnd);
        assert!(coal.gathers && coal.turns && !coal.falls);
        assert!(of("WaterfountainA").falls);
        // Smoke and steam rise; ore and coal fall.
        for one in &kinds {
            match one.particle.as_str() {
                "smoke" | "steam" => {
                    assert!(one.speed[2] >= 0.0 && one.sizes[0] >= 0.0, "{one:?}");
                    assert!(one.dense > 0.0 && one.dense <= 1.0, "{one:?}");
                }
                "Bauxite" | "Coal" | "Iron" => assert!(one.speed[2] < 0.0, "{one:?}"),
                _ => {}
            }
        }
    }
}
