//! The window's own lettering: a 5 × 7 dot-matrix alphabet drawn into a
//! `raster2d` frame, uppercase Latin with digits and punctuation, at a
//! whole-number scale. The town labels of the view and the window's
//! controls share it.

use raster2d::{Frame, Rgb};

/// A letter without its accent: the dots have no room for one.
fn plain(letter: char) -> char {
    match letter {
        '\u{c0}'..='\u{c5}' | '\u{e0}'..='\u{e5}' => 'A',
        '\u{c7}' | '\u{e7}' => 'C',
        '\u{c8}'..='\u{cb}' | '\u{e8}'..='\u{eb}' => 'E',
        '\u{cc}'..='\u{cf}' | '\u{ec}'..='\u{ef}' => 'I',
        '\u{d1}' | '\u{f1}' => 'N',
        '\u{d2}'..='\u{d6}' | '\u{d8}' | '\u{f2}'..='\u{f6}' | '\u{f8}' => 'O',
        '\u{d9}'..='\u{dc}' | '\u{f9}'..='\u{fc}' => 'U',
        other => other,
    }
}

/// A glyph: seven rows of five bits, the most significant bit on the left.
/// Lowercase letters are drawn as capitals; a letter with no glyph of its
/// own is drawn as a question mark.
pub(crate) fn glyph(letter: char) -> [u8; 7] {
    match plain(letter).to_ascii_uppercase() {
        'A' => [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'B' => [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e],
        'C' => [0x0e, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0e],
        'D' => [0x1e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1e],
        'E' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x1f],
        'F' => [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10],
        'G' => [0x0e, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0e],
        'H' => [0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
        'I' => [0x0e, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0e],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0c],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1f],
        'M' => [0x11, 0x1b, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x11, 0x19, 0x15, 0x13, 0x11, 0x11],
        'O' => [0x0e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'P' => [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10],
        'Q' => [0x0e, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0d],
        'R' => [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11],
        'S' => [0x0f, 0x10, 0x10, 0x0e, 0x01, 0x01, 0x1e],
        'T' => [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x0a, 0x0a, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x15, 0x0a],
        'X' => [0x11, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1f],
        '0' => [0x0e, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0e],
        '1' => [0x04, 0x0c, 0x04, 0x04, 0x04, 0x04, 0x0e],
        '2' => [0x0e, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1f],
        '3' => [0x0e, 0x11, 0x01, 0x06, 0x01, 0x11, 0x0e],
        '4' => [0x02, 0x06, 0x0a, 0x12, 0x1f, 0x02, 0x02],
        '5' => [0x1f, 0x10, 0x1e, 0x01, 0x01, 0x11, 0x0e],
        '6' => [0x06, 0x08, 0x10, 0x1e, 0x11, 0x11, 0x0e],
        '7' => [0x1f, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0e, 0x11, 0x11, 0x0e, 0x11, 0x11, 0x0e],
        '9' => [0x0e, 0x11, 0x11, 0x0f, 0x01, 0x02, 0x0c],
        ' ' => [0; 7],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        '"' => [0x0a, 0x0a, 0x0a, 0x00, 0x00, 0x00, 0x00],
        '#' => [0x0a, 0x0a, 0x1f, 0x0a, 0x1f, 0x0a, 0x0a],
        '$' => [0x04, 0x0f, 0x14, 0x0e, 0x05, 0x1e, 0x04],
        '%' => [0x19, 0x19, 0x02, 0x04, 0x08, 0x13, 0x13],
        '&' => [0x0c, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0d],
        '\'' => [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '*' => [0x00, 0x15, 0x0e, 0x1f, 0x0e, 0x15, 0x00],
        '+' => [0x00, 0x04, 0x04, 0x1f, 0x04, 0x04, 0x00],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x06, 0x04, 0x08],
        '-' => [0x00, 0x00, 0x00, 0x0e, 0x00, 0x00, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x06],
        '/' => [0x01, 0x01, 0x02, 0x04, 0x08, 0x10, 0x10],
        ':' => [0x00, 0x06, 0x06, 0x00, 0x06, 0x06, 0x00],
        ';' => [0x00, 0x06, 0x06, 0x00, 0x06, 0x04, 0x08],
        '<' => [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02],
        '=' => [0x00, 0x00, 0x1f, 0x00, 0x1f, 0x00, 0x00],
        '>' => [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08],
        '?' => [0x0e, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04],
        '@' => [0x0e, 0x11, 0x17, 0x15, 0x17, 0x10, 0x0e],
        '[' => [0x0e, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0e],
        '\\' => [0x10, 0x10, 0x08, 0x04, 0x02, 0x01, 0x01],
        ']' => [0x0e, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0e],
        '^' => [0x04, 0x0a, 0x11, 0x00, 0x00, 0x00, 0x00],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1f],
        '`' => [0x08, 0x04, 0x02, 0x00, 0x00, 0x00, 0x00],
        '{' => [0x06, 0x08, 0x08, 0x10, 0x08, 0x08, 0x06],
        '|' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        '}' => [0x0c, 0x02, 0x02, 0x01, 0x02, 0x02, 0x0c],
        '~' => [0x00, 0x00, 0x08, 0x15, 0x02, 0x00, 0x00],
        _ => [0x0e, 0x11, 0x01, 0x06, 0x04, 0x00, 0x04],
    }
}

/// The towns whose names end in a space on their map, which is *Dutchlantis* (#780).
const ENDING_IN_A_SPACE: [&str; 3] = ["Ijsvogel ", "L'eau Profond\u{e9}ment ", "Ontwoekeren "];

/// Words as they are drawn. A game's state has the names of its towns as the map does, or did
/// when it was begun, and three things of them are no part of a name (#780):
///
/// - Games of *Dutchlantis* from before have one town without its letter. No other town of a
///   shipped map lost one.
/// - Three towns there end in a space, which would stand before a stop or beside another one.
/// - Control characters stand before *Louisville* and *South Bend* on two maps.
pub(crate) fn spelled(words: &str) -> std::borrow::Cow<'_, str> {
    let hidden = |letter: char| letter.is_ascii_control() && letter != '\n';
    let mut said = std::borrow::Cow::Borrowed(words);
    if said.contains(hidden) {
        said = said.replace(hidden, "").into();
    }
    if said.contains('\u{fffd}') {
        said = said
            .replace("Profond\u{fffd}ment", "Profond\u{e9}ment")
            .into();
    }
    for name in ENDING_IN_A_SPACE {
        if said.contains(name) {
            let mut parts = said.split(name);
            let mut cut = parts.next().unwrap_or_default().to_string();
            for part in parts {
                // Before a word it is the space between the two.
                let word = part.starts_with(|next: char| next.is_alphanumeric() || next == '(');
                cut.push_str(if word { name } else { name.trim_end() });
                cut.push_str(part);
            }
            said = cut.into();
        }
    }
    said
}

/// The width of `text` at `scale`, in pixels: five columns and a gap of
/// one for each letter, less the last gap.
pub(crate) fn width(text: &str, scale: i64) -> i64 {
    match spelled(text).chars().count() {
        0 => 0,
        letters => (6 * letters as i64 - 1) * scale,
    }
}

/// A filled rectangle, clipped to the frame.
pub(crate) fn rect(frame: &mut Frame, x: i64, y: i64, w: i64, h: i64, colour: Rgb) {
    let right = (x + w).min(i64::from(frame.width));
    let bottom = (y + h).min(i64::from(frame.height));
    for row in y.max(0)..bottom {
        for col in x.max(0)..right {
            let offset = (row as usize * frame.width as usize + col as usize) * 4;
            frame.rgba[offset..offset + 3].copy_from_slice(&colour);
        }
    }
}

/// Draws `text` with its top-left at `(x, y)`, each dot `scale` pixels
/// square. A letter that would reach past `limit` (an x coordinate) is
/// left out.
pub(crate) fn draw(
    frame: &mut Frame,
    text: &str,
    x: i64,
    y: i64,
    scale: i64,
    colour: Rgb,
    limit: i64,
) {
    for (index, letter) in spelled(text).chars().enumerate() {
        let start = x + index as i64 * 6 * scale;
        if start + 5 * scale > limit {
            break;
        }
        for (row, bits) in glyph(letter).into_iter().enumerate() {
            for col in 0..5 {
                if bits & (1 << (4 - col)) != 0 {
                    rect(
                        frame,
                        start + col * scale,
                        y + row as i64 * scale,
                        scale,
                        scale,
                        colour,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_five_columns_and_a_gap_wide() {
        assert_eq!(width("", 2), 0);
        assert_eq!(width("A", 2), 10);
        assert_eq!(width("AB", 2), 22);
        assert_eq!(width("AB", 1), 11);
    }

    #[test]
    fn every_printable_ascii_letter_has_a_glyph_of_its_own() {
        let question = glyph('?');
        for letter in (' '..='~').filter(|letter| *letter != '?') {
            assert_ne!(glyph(letter), question, "{letter:?} has no glyph");
        }
        assert_eq!(glyph('a'), glyph('A'), "lowercase is drawn as capitals");
    }

    #[test]
    fn towns_are_drawn_without_what_is_no_part_of_their_names() {
        for (kept, drawn) in [
            (
                "Next: L'eau Profond\u{fffd}ment .",
                "Next: L'eau Profond\u{e9}ment.",
            ),
            ("Ijsvogel ", "Ijsvogel"),
            (
                "from Ijsvogel  to Ontwoekeren ",
                "from Ijsvogel to Ontwoekeren",
            ),
            ("Ijsvogel and Rostock", "Ijsvogel and Rostock"),
            ("Ijsvogel (2)", "Ijsvogel (2)"),
            ("\u{c}Louisville\nnext", "Louisville\nnext"),
            ("\u{13}\u{f}\u{15}\u{12}South Bend", "South Bend"),
            ("Another \u{fffd}  3", "Another \u{fffd}  3"),
        ] {
            assert_eq!(spelled(kept), drawn);
            assert_eq!(spelled(drawn), drawn);
        }
        assert_eq!(glyph('\u{e9}'), glyph('E'));
    }

    #[test]
    fn lettering_stops_at_the_limit() {
        let ink = [255, 255, 255];
        let mut frame = Frame::new(40, 10, [0, 0, 0]);
        draw(&mut frame, "ABC", 0, 0, 1, ink, i64::MAX);
        assert_eq!(frame.pixel(14, 0), ink, "the C is drawn");
        // The C starts at 12 and ends at 17: a limit of 16 leaves it out,
        // and the B before it is whole.
        let mut clipped = Frame::new(40, 10, [0, 0, 0]);
        draw(&mut clipped, "ABC", 0, 0, 1, ink, 16);
        assert_eq!(clipped.pixel(9, 0), ink, "the B is drawn");
        assert_eq!(clipped.pixel(14, 0), [0, 0, 0], "the C is left out");
    }
}
