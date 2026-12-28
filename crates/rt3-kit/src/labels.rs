//! The names a map has for its rivers, seas, lakes and mountains
//! (`docs/evidence/map-names-v1.md`): a collection of its own in the map's file, after three
//! tags. Its head counts the places it has and the names in them, and has a bit for each
//! place; a record is 723 bytes long.

/// Three tags in a row, which are in every map once.
const TAGS: [u32; 3] = [0x520b, 0x32d1, 0x5209];
const RECORD: usize = 723;
/// In the head, after the tags: how many places there are, and how many names.
const PLACES: usize = 16;
const COUNT: usize = 20;
/// From the last tag to the first name, but for the bits of the places.
const FIRST: usize = 762;
/// Before a name: where it stands, by east, height and north in world units.
const AT: usize = 420;
const NAME: usize = 61;

/// A name, and where on the map it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub name: String,
    pub at: [f32; 2],
}

/// The names of a map; none for what is no map, or has another shape.
pub fn read(map: &[u8]) -> Vec<Label> {
    all(map).unwrap_or_default()
}

fn all(map: &[u8]) -> Option<Vec<Label>> {
    let tags: Vec<u8> = TAGS.iter().flat_map(|tag| tag.to_le_bytes()).collect();
    let first = tags[0];
    let mut starts = map.iter().enumerate().filter(|(_, byte)| **byte == first);
    let (start, _) = starts.find(|(at, _)| map[*at..].starts_with(&tags))?;
    let last = start + 8;
    let word = |at: usize| Some(u32::from_le_bytes(*map.get(at..)?.first_chunk()?));
    let head = |at: usize| Some(word(last + 4 + at)? as usize);
    let (places, count) = (head(PLACES)?, head(COUNT)?);
    if count > places {
        return None;
    }
    let first = last + FIRST + 2 * places.div_ceil(16);
    // Names that lie beyond the file's end are no names.
    (map.len() > first.checked_add(count.checked_mul(RECORD)?)?).then_some(())?;
    let one = |nth: usize| {
        let name = first + nth * RECORD;
        let field = map.get(name..name + NAME)?;
        let end = field.iter().position(|byte| *byte == 0)?;
        let is_text = |byte: &u8| (b' '..=b'~').contains(byte) || *byte >= 0xa0;
        let text = Some(&field[..end]).filter(|text| !text.is_empty());
        let text = text.filter(|text| text.iter().all(is_text))?;
        let real = |at: usize| Some(f32::from_bits(word(at)?)).filter(|value| value.is_finite());
        Some(Label {
            // One byte a letter, as in the game's other names.
            name: text.iter().map(|byte| char::from(*byte)).collect(),
            at: [real(name - AT)?, real(name - AT + 8)?],
        })
    };
    (0..count).map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(places: u32, names: &[(&str, [f32; 2])]) -> Vec<u8> {
        let mut bytes = vec![0x0b, 1, 2];
        let last = bytes.len() + 8;
        bytes.extend(TAGS.iter().flat_map(|tag| tag.to_le_bytes()));
        for word in [0, 6, 10, 20, places, names.len() as u32, 0, 1] {
            bytes.extend(u32::to_le_bytes(word));
        }
        let first = last + FIRST + 2 * (places as usize).div_ceil(16);
        bytes.resize(first + names.len() * RECORD + 1, 0);
        for (nth, (name, [x, z])) in names.iter().enumerate() {
            let at = first + nth * RECORD;
            bytes[at..at + name.len()].copy_from_slice(name.as_bytes());
            bytes[at - AT..at - AT + 4].copy_from_slice(&x.to_le_bytes());
            bytes[at - AT + 8..at - AT + 12].copy_from_slice(&z.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn names_are_read_with_their_places_from_a_small_and_a_larger_head() {
        let names = [
            ("Thames River", [21251.0, 8635.0]),
            ("North Sea", [23012.0, 34220.0]),
        ];
        for places in [10, 30] {
            let all = read(&map(places, &names));
            assert_eq!(all.len(), 2, "{places}");
            for (label, (name, at)) in all.iter().zip(names) {
                assert_eq!((label.name.as_str(), label.at), (name, at));
            }
        }
        assert!(read(&map(10, &[])).is_empty());
    }

    #[test]
    fn what_is_cut_off_or_no_map_has_none() {
        let whole = map(10, &[("Alps", [1.0, 2.0])]);
        assert_eq!(read(&whole).len(), 1);
        assert!(read(&whole[..whole.len() - RECORD]).is_empty());
        assert!(read(&whole[..20]).is_empty() && read(&[]).is_empty());
        let mut many = whole.clone();
        many[15 + COUNT..19 + COUNT].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(read(&many).is_empty());
    }

    #[test]
    fn the_maps_of_the_installation_name_their_rivers() {
        let Some(home) = std::env::var_os("RT3_HOME").map(std::path::PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping the maps' names");
            return;
        };
        let folder = home.join("maps");
        let of = |map: &str| read(&std::fs::read(folder.join(map)).expect("the map"));
        let britain = of("Britain.gmp");
        let names: Vec<&str> = britain.iter().map(|one| one.name.as_str()).collect();
        assert_eq!(names.len(), 7, "{names:?}");
        assert!(names.contains(&"Thames River") && names.contains(&"English Channel"));
        // By London, which is at 23341, 8587.
        assert!(
            (britain[0].at[0] - 21251.0).abs() < 1.0 && (britain[0].at[1] - 8635.0).abs() < 1.0
        );
        assert_eq!(of("Chicago to New York.gmp").len(), 23);
        assert!(of("Louisiana.gmp").is_empty());
    }
}
