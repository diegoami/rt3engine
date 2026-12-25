//! The TGA textures of the community patch's added models (#458): 32-bit
//! true-colour images without compression, stored from the bottom row up,
//! blue first. All 147 such files of the full patch have this form
//! (`docs/evidence/play-profiles-v1.md`). Anything else is refused.

/// The header before the pixels.
const HEADER_BYTES: usize = 18;

/// Decodes an image to RGBA, the top row first: its width, its height and its
/// pixels. What follows the pixels (the format's footer) is passed over.
pub fn decode(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let head = bytes.get(..HEADER_BYTES)?;
    // No name, no colour map, true colour, 32 bits with 8 of alpha.
    if head[..3] != [0, 0, 2] || head[16..18] != [32, 8] {
        return None;
    }
    let side = |at: usize| usize::from(u16::from_le_bytes([head[at], head[at + 1]]));
    let (width, height) = (side(12), side(14));
    let row = width * 4;
    if row == 0 || height == 0 {
        return None;
    }
    let pixels = bytes.get(HEADER_BYTES..HEADER_BYTES + row * height)?;
    let rgba = (pixels.chunks_exact(row).rev())
        .flat_map(|row| row.as_chunks::<4>().0)
        .flat_map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]])
        .collect();
    Some((width as u32, height as u32, rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image() -> Vec<u8> {
        let mut bytes = vec![0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 2, 0, 32, 8];
        bytes.extend([1, 2, 3, 4, 5, 6, 7, 8]);
        bytes
    }

    #[test]
    fn the_rows_are_turned_over_and_blue_goes_last() {
        let mut bytes = image();
        let expected = Some((1, 2, vec![7, 6, 5, 8, 3, 2, 1, 4]));
        assert_eq!(decode(&bytes), expected);
        bytes.extend(b"a footer");
        assert_eq!(decode(&bytes), expected);
    }

    #[test]
    fn another_form_or_a_short_file_is_refused() {
        for (at, value) in [
            (0, 1),
            (1, 1),
            (2, 10),
            (12, 0),
            (14, 3),
            (16, 24),
            (17, 40),
        ] {
            let mut bytes = image();
            bytes[at] = value;
            assert_eq!(decode(&bytes), None, "byte {at}");
        }
        for length in 0..image().len() {
            assert_eq!(decode(&image()[..length]), None);
        }
    }
}
