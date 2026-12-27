//! The painted ground of a map: the picture that the original lays over its
//! terrain (`docs/evidence/ground-picture-v1.md`).
//!
//! It is the last thing in a map and in a saved game: a TGA of 1024 by 1024
//! pixels, 32 bits, blue first, not compressed, the north row at the top. It
//! covers the terrain from edge to edge.

const HEADER_BYTES: usize = 18;
const SIDE: usize = 1024;
/// No name, no colour map, true colour, origin at the top left.
const HEADER: [u8; HEADER_BYTES] = [0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 4, 0, 4, 32, 32];

/// The picture: its side, and its pixels as RGBA, the north row first. The
/// fourth value is no water mask: it is how little of the ground's grain is
/// mixed in close by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroundPicture {
    pub side: usize,
    pub rgba: Vec<u8>,
}

/// Reads the picture at the end of a map's or a save's bytes. `None` when what
/// stands there is anything else.
pub fn picture(bytes: &[u8]) -> Option<GroundPicture> {
    let start = bytes.len().checked_sub(HEADER_BYTES + SIDE * SIDE * 4)?;
    let (header, pixels) = bytes[start..].split_at(HEADER_BYTES);
    if header != HEADER {
        return None;
    }
    let rgba = (pixels.as_chunks::<4>().0.iter())
        .flat_map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]])
        .collect();
    Some(GroundPicture { side: SIDE, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_is_the_last_thing_and_blue_goes_last() {
        let mut bytes = b"what comes before".to_vec();
        bytes.extend(HEADER);
        bytes.extend((0..SIDE * SIDE).flat_map(|n| [1, 2, 3, (n / SIDE % 7) as u8]));
        let read = picture(&bytes).expect("a picture");
        assert_eq!(read.side, SIDE);
        assert_eq!(read.rgba.len(), SIDE * SIDE * 4);
        assert_eq!(read.rgba[..4], [3, 2, 1, 0]);
        assert_eq!(read.rgba[SIDE * 4..][..4], [3, 2, 1, 1]);

        bytes.push(0);
        assert_eq!(picture(&bytes), None, "something after it");
        assert_eq!(picture(&bytes[bytes.len() - 100..]), None, "too short");
    }

    /// With the installation, every map ends in one.
    #[test]
    fn every_shipped_map_has_one() {
        let Some(home) = std::env::var_os("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping the maps' ground pictures");
            return;
        };
        let maps = std::path::Path::new(&home).join("maps");
        let mut read = 0;
        for entry in std::fs::read_dir(maps).expect("the maps").flatten() {
            let path = entry.path();
            if path
                .extension()
                .is_some_and(|end| end.eq_ignore_ascii_case("gmp"))
            {
                let bytes = std::fs::read(&path).expect("a map");
                assert!(picture(&bytes).is_some(), "{:?}", path.file_name());
                read += 1;
            }
        }
        assert_eq!(read, 41);
    }
}
