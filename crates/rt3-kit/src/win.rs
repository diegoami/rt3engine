//! The `.win` window layouts of `Data/2D/rt3_2WIN.PK4`
//! (`docs/evidence/ui-assets-v1.md`, #143).
//!
//! The container grammar is read from the executable's window loader
//! (`FUN_0053fa50`) and checked on all 46 shipped files, each of which it
//! consumes exactly. A file is the tag `2000`, a 49-byte window block, the tag
//! `2001`, then widgets, then the tag `2004`. A widget is the tag `2002`, a
//! kind word, a tooltip blob (tag `3000`, a length, that many bytes), an image
//! bag name blob (tag `3001`), a fixed-size block whose size depends on the
//! kind, the kind's trailing blobs, and the tag `2003`. Only the first fields
//! of the fixed block are named here (see [`Widget`]); the rest is kept raw.

use std::fmt;

const WINDOW_TAG: u32 = 2000;
const WINDOW_BLOCK_TAG: u32 = 2001;
const WIDGET_TAG: u32 = 2002;
const WIDGET_END_TAG: u32 = 2003;
const WINDOW_END_TAG: u32 = 2004;
const TOOLTIP_TAG: u32 = 3000;
const BAG_TAG: u32 = 3001;
const WINDOW_BLOCK_BYTES: usize = 49;
/// The part of a widget's fixed block every kind shares.
const COMMON_BLOCK_BYTES: usize = 95;

/// A widget's kind word, as the loader switches on it. Names are not given by
/// the executable; the number and the constructor are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WidgetKind {
    /// `0x1`, constructor `0x5402a0`, 165 bytes and a trailing blob (`3002`,
    /// a caption). Observed as a push button: it carries a tooltip and an image
    /// bag, and the toolbar's undo, electrify and toggle buttons are this kind.
    K1,
    /// `0x2`, `0x55b900`, 145 bytes and a trailing blob (`3003`, a text).
    /// Observed as a text field or label (52 of 358 carry text; the event
    /// editor's fields hold `$` and `%`).
    K2,
    /// `0x4`, `0x559f90`, 137 bytes. Observed as an image or clickable region
    /// with no caption: the commonest kind (820), and the track tool's
    /// single/double/bulldoze and bridge-type choices.
    K4,
    /// `0x8`, `0x55fcc0`, 303 bytes. Observed as a list box (`Expand this
    /// listbox` tooltips; the editor's lists).
    K8,
    /// `0x10`, `0x563120`, 139 bytes. Observed as a bare hit area with no
    /// image bag (the campaign map's regions, the ledger's).
    K16,
    /// `0x20`, `0x563c00`, 161 bytes and a trailing blob (`3009`, a text).
    /// Observed as a choice item (`>=`, `<=`, `+`, `-` in the event editor).
    K32,
    /// `0x40`, `0x55a990`, 227 bytes. Observed as a numeric setting (the
    /// cargo window's minimum and maximum loads, the terrain brush sizes).
    K64,
    /// `0x80`, `0x55ecb0`, 135 bytes. Observed as a full-window backdrop (the
    /// campaign and video windows, the win/lose dialog).
    K128,
    /// `0x1000`, `0x47b070`, 96 bytes. Observed as an embedded view (the
    /// radar, the routing overview).
    K4096,
}

impl WidgetKind {
    fn from_word(word: u32) -> Option<WidgetKind> {
        Some(match word {
            0x1 => WidgetKind::K1,
            0x2 => WidgetKind::K2,
            0x4 => WidgetKind::K4,
            0x8 => WidgetKind::K8,
            0x10 => WidgetKind::K16,
            0x20 => WidgetKind::K32,
            0x40 => WidgetKind::K64,
            0x80 => WidgetKind::K128,
            0x1000 => WidgetKind::K4096,
            _ => return None,
        })
    }

    /// The kind word as stored.
    pub fn word(self) -> u32 {
        match self {
            WidgetKind::K1 => 0x1,
            WidgetKind::K2 => 0x2,
            WidgetKind::K4 => 0x4,
            WidgetKind::K8 => 0x8,
            WidgetKind::K16 => 0x10,
            WidgetKind::K32 => 0x20,
            WidgetKind::K64 => 0x40,
            WidgetKind::K128 => 0x80,
            WidgetKind::K4096 => 0x1000,
        }
    }

    /// Bytes of the fixed block (the 95-byte common part and the kind's own).
    fn block_bytes(self) -> usize {
        match self {
            WidgetKind::K1 => 0xa5,
            WidgetKind::K2 => 0x91,
            WidgetKind::K4 => 0x89,
            WidgetKind::K8 => 0x12f,
            WidgetKind::K16 => 0x8b,
            WidgetKind::K32 => 0xa1,
            WidgetKind::K64 => 0xe3,
            WidgetKind::K128 => 0x87,
            WidgetKind::K4096 => 0x60,
        }
    }

    /// The tags of the blobs that follow the fixed block.
    fn trailing(self) -> &'static [u32] {
        match self {
            WidgetKind::K1 => &[0xbba],
            WidgetKind::K2 => &[0xbbb],
            WidgetKind::K32 => &[0xbc1],
            _ => &[],
        }
    }
}

/// One widget of a window.
#[derive(Debug, Clone, PartialEq)]
pub struct Widget {
    pub kind: WidgetKind,
    /// The tag-`3000` text with its NUL stripped: a tooltip in the files that
    /// have one (3 of 1,891 widgets).
    pub tooltip: Option<String>,
    /// The tag-`3001` name of the `.imb` image bag the widget draws from, NUL
    /// stripped.
    pub image_bag: Option<String>,
    /// The common block's first field: a control id (0 for most widgets; 1,443
    /// distinct values counting 0 in the files).
    pub control_id: u16,
    /// The `RT3.lng` string the widget shows as its tooltip: the common
    /// block's `u16` at byte 60, 0 for none. Every non-zero value in the
    /// shipped files is a string id of the language file, and the strings
    /// read as tooltips (`Lay single track.` on the track tool's control
    /// 39006).
    pub tooltip_id: Option<u16>,
    /// The first trailing blob as text, for the kinds whose blob is one
    /// (`0x1`, `0x2`, `0x20`); `None` when it is empty.
    pub caption: Option<String>,
    /// The widget's rectangle `(x, y, width, height)` as fractions of its
    /// parent window (`x + w` and `y + h` stay within 1 in 1,884 of 1,891).
    pub rect: [f32; 4],
    /// The whole fixed block, raw (its first byte after the id repeats the
    /// kind). [`Widget::images`] reads the kind's image positions from it;
    /// further fields are not decoded.
    pub block: Vec<u8>,
    /// The kind's trailing blobs, raw, in file order.
    pub trailing: Vec<Vec<u8>>,
}

/// Which images of its bag a widget draws, as positions in the bag's list
/// of images (`docs/evidence/ui-widget-art-v1.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidgetImages {
    /// The image at rest: a button's or a choice's *Up*, or the one picture
    /// of a kind-`0x4` widget.
    pub rest: usize,
    /// A button's or a choice's *Down*, for the kinds that have one.
    pub down: Option<usize>,
}

impl Widget {
    /// The images the widget draws, for the kinds whose block names them:
    /// `0x1`, `0x4` and `0x20`. `None` for the other kinds and for a widget
    /// with no bag. The positions follow the 95-byte common block: two
    /// `u16`, up then down, for a button; one `u16` for a picture; and for
    /// a choice two `u32`, down at byte 103 and up at byte 107.
    pub fn images(&self) -> Option<WidgetImages> {
        self.image_bag.as_ref()?;
        let word = |at: usize| {
            let bytes = self.block.get(at..at + 2)?;
            Some(usize::from(u16::from_le_bytes([bytes[0], bytes[1]])))
        };
        let double = |at: usize| {
            let bytes = self.block.get(at..at + 4)?;
            usize::try_from(u32::from_le_bytes(bytes.try_into().ok()?)).ok()
        };
        Some(match self.kind {
            WidgetKind::K1 => WidgetImages {
                rest: word(COMMON_BLOCK_BYTES)?,
                down: Some(word(COMMON_BLOCK_BYTES + 2)?),
            },
            WidgetKind::K4 => WidgetImages {
                rest: word(COMMON_BLOCK_BYTES)?,
                down: None,
            },
            WidgetKind::K32 => WidgetImages {
                rest: double(COMMON_BLOCK_BYTES + 12)?,
                down: Some(double(COMMON_BLOCK_BYTES + 8)?),
            },
            _ => return None,
        })
    }
}

/// A parsed window layout.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    /// The 49-byte window block, raw (two `f32` at byte 9 hold `1.0, 1.0` in
    /// most files).
    pub block: [u8; WINDOW_BLOCK_BYTES],
    pub widgets: Vec<Widget>,
}

/// Why a file is not a window layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WinError {
    /// The bytes ended inside a field.
    Truncated,
    /// A tag word was not the one the grammar expects at that point.
    UnexpectedTag {
        at: usize,
        expected: u32,
        found: u32,
    },
    /// A widget's kind word is not one the loader constructs.
    UnknownKind { at: usize, word: u32 },
    /// Bytes remain after the window's end tag.
    TrailingBytes { at: usize },
}

impl fmt::Display for WinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WinError::Truncated => write!(f, "the file ends inside a field"),
            WinError::UnexpectedTag {
                at,
                expected,
                found,
            } => {
                write!(f, "at byte {at}: tag {found} where {expected} was expected")
            }
            WinError::UnknownKind { at, word } => {
                write!(f, "at byte {at}: unknown widget kind {word:#x}")
            }
            WinError::TrailingBytes { at } => write!(f, "bytes remain after byte {at}"),
        }
    }
}

impl std::error::Error for WinError {}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], WinError> {
        let end = self.at.checked_add(n).ok_or(WinError::Truncated)?;
        let slice = self.bytes.get(self.at..end).ok_or(WinError::Truncated)?;
        self.at = end;
        Ok(slice)
    }

    fn u32(&mut self) -> Result<u32, WinError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn expect(&mut self, tag: u32) -> Result<(), WinError> {
        let at = self.at;
        let found = self.u32()?;
        if found == tag {
            Ok(())
        } else {
            Err(WinError::UnexpectedTag {
                at,
                expected: tag,
                found,
            })
        }
    }

    /// A tagged blob: the tag, a length, that many bytes.
    fn blob(&mut self, tag: u32) -> Result<&'a [u8], WinError> {
        self.expect(tag)?;
        let length = self.u32()? as usize;
        self.take(length)
    }
}

fn text(blob: &[u8]) -> Option<String> {
    let trimmed = blob.strip_suffix(&[0]).unwrap_or(blob);
    (!trimmed.is_empty()).then(|| trimmed.iter().map(|&b| b as char).collect())
}

/// Parses a window layout, consuming the whole file.
pub fn parse(bytes: &[u8]) -> Result<Window, WinError> {
    let mut reader = Reader { bytes, at: 0 };
    reader.expect(WINDOW_TAG)?;
    let block: [u8; WINDOW_BLOCK_BYTES] = reader.take(WINDOW_BLOCK_BYTES)?.try_into().unwrap();
    reader.expect(WINDOW_BLOCK_TAG)?;
    let mut widgets = Vec::new();
    loop {
        let at = reader.at;
        let tag = reader.u32()?;
        if tag == WINDOW_END_TAG {
            break;
        }
        if tag != WIDGET_TAG {
            return Err(WinError::UnexpectedTag {
                at,
                expected: WIDGET_TAG,
                found: tag,
            });
        }
        let at = reader.at;
        let word = reader.u32()?;
        let kind = WidgetKind::from_word(word).ok_or(WinError::UnknownKind { at, word })?;
        let tooltip = text(reader.blob(TOOLTIP_TAG)?);
        let image_bag = text(reader.blob(BAG_TAG)?);
        let fixed = reader.take(kind.block_bytes())?.to_vec();
        let mut trailing = Vec::new();
        for &tag in kind.trailing() {
            trailing.push(reader.blob(tag)?.to_vec());
        }
        reader.expect(WIDGET_END_TAG)?;
        // The common block starts with a `u16` id, a kind byte and four bytes
        // before the four-float rectangle at byte 7.
        let float =
            |offset: usize| f32::from_le_bytes(fixed[offset..offset + 4].try_into().unwrap());
        let tooltip_id = u16::from_le_bytes([fixed[60], fixed[61]]);
        let caption = trailing.first().and_then(|blob| text(blob));
        widgets.push(Widget {
            kind,
            tooltip,
            image_bag,
            control_id: u16::from_le_bytes([fixed[0], fixed[1]]),
            tooltip_id: (tooltip_id != 0).then_some(tooltip_id),
            caption,
            rect: [float(7), float(11), float(15), float(19)],
            block: fixed,
            trailing,
        });
    }
    if reader.at != bytes.len() {
        return Err(WinError::TrailingBytes { at: reader.at });
    }
    Ok(Window { block, widgets })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push(out: &mut Vec<u8>, word: u32) {
        out.extend(word.to_le_bytes());
    }

    fn widget(out: &mut Vec<u8>, kind: u32, tooltip: &str, bag: &str, id: u16, rect: [f32; 4]) {
        push(out, WIDGET_TAG);
        push(out, kind);
        for (tag, text) in [(TOOLTIP_TAG, tooltip), (BAG_TAG, bag)] {
            push(out, tag);
            if text.is_empty() {
                push(out, 0);
            } else {
                push(out, text.len() as u32 + 1);
                out.extend(text.as_bytes());
                out.push(0);
            }
        }
        let size = WidgetKind::from_word(kind).unwrap().block_bytes();
        let mut block = vec![0u8; size];
        block[..2].copy_from_slice(&id.to_le_bytes());
        block[2] = kind as u8;
        for (i, value) in rect.iter().enumerate() {
            block[7 + 4 * i..11 + 4 * i].copy_from_slice(&value.to_le_bytes());
        }
        out.extend(block);
        for &tag in WidgetKind::from_word(kind).unwrap().trailing() {
            push(out, tag);
            push(out, 2);
            out.extend([7, 8]);
        }
        push(out, WIDGET_END_TAG);
    }

    fn sample() -> Vec<u8> {
        let mut out = Vec::new();
        push(&mut out, WINDOW_TAG);
        out.extend([0u8; WINDOW_BLOCK_BYTES]);
        push(&mut out, WINDOW_BLOCK_TAG);
        widget(
            &mut out,
            4,
            "",
            "Solid.imb",
            0,
            [0.0125, 0.0167, 0.375, 0.9667],
        );
        widget(
            &mut out,
            1,
            "Tip",
            "GameWindow.imb",
            1001,
            [0.5, 0.5, 0.25, 0.25],
        );
        push(&mut out, WINDOW_END_TAG);
        out
    }

    #[test]
    fn parses_widgets_in_order() {
        let window = parse(&sample()).expect("window");
        assert_eq!(window.widgets.len(), 2);
        let first = &window.widgets[0];
        assert_eq!(first.kind, WidgetKind::K4);
        assert_eq!(first.tooltip, None);
        assert_eq!(first.image_bag.as_deref(), Some("Solid.imb"));
        assert_eq!(first.control_id, 0);
        assert_eq!(first.tooltip_id, None);
        assert_eq!(first.rect, [0.0125, 0.0167, 0.375, 0.9667]);
        assert!(first.trailing.is_empty());
        let second = &window.widgets[1];
        assert_eq!(second.kind, WidgetKind::K1);
        assert_eq!(second.tooltip.as_deref(), Some("Tip"));
        assert_eq!(second.control_id, 1001);
        assert_eq!(second.trailing, vec![vec![7, 8]]);
        assert_eq!(second.caption.as_deref(), Some("\u{7}\u{8}"));
        assert_eq!(second.block.len(), 0xa5);
        // A button's two image positions follow the common block.
        let mut button = second.clone();
        button.block[95..99].copy_from_slice(&[12, 0, 13, 0]);
        assert_eq!(
            button.images(),
            Some(WidgetImages {
                rest: 12,
                down: Some(13)
            })
        );
        button.image_bag = None;
        assert_eq!(button.images(), None, "no bag, no image");
    }

    #[test]
    fn refuses_a_broken_file() {
        let good = sample();
        assert!(parse(&good[..good.len() - 1]).is_err());
        let mut extra = good.clone();
        extra.push(0);
        assert!(matches!(parse(&extra), Err(WinError::TrailingBytes { .. })));
        let mut wrong_start = good.clone();
        wrong_start[0] ^= 1;
        assert!(matches!(
            parse(&wrong_start),
            Err(WinError::UnexpectedTag { at: 0, .. })
        ));
        let mut unknown = good.clone();
        let at = 4 + WINDOW_BLOCK_BYTES + 4 + 4;
        unknown[at..at + 4].copy_from_slice(&3u32.to_le_bytes());
        assert!(matches!(
            parse(&unknown),
            Err(WinError::UnknownKind { word: 3, .. })
        ));
    }

    #[test]
    fn the_shipped_windows_parse_exactly() {
        use crate::pk4::Pk4Archive;
        use std::collections::{HashMap, HashSet};

        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed window check");
            return;
        };
        let data = std::path::Path::new(&home).join("Data/2D");
        let windows = Pk4Archive::open(&data.join("rt3_2WIN.PK4")).expect("windows");
        let mut bags: HashSet<String> = HashSet::new();
        for name in ["rt3_2IMB.PK4", "RT3_CoastToCoast.PK4"] {
            let archive = Pk4Archive::open(&data.join(name)).expect("archive");
            bags.extend(
                archive
                    .entries()
                    .iter()
                    .filter(|e| e.name.to_ascii_lowercase().ends_with(".imb"))
                    .map(|e| e.name.to_ascii_lowercase()),
            );
        }
        let mut files = 0;
        let mut kinds: HashMap<u32, usize> = HashMap::new();
        let mut unresolved = HashSet::new();
        let mut tooltips = 0;
        let language = {
            let bytes = std::fs::read(std::path::Path::new(&home).join("Data/Language/RT3.lng"))
                .expect("language file");
            crate::typed::LanguageFile::parse(
                std::path::Path::new("RT3.lng"),
                &String::from_utf8_lossy(&bytes),
            )
            .expect("parsed language file")
        };
        let (mut with_tooltip_id, mut missing_ids) = (0, Vec::new());
        let mut lay_single = String::new();
        for entry in windows.entries() {
            let window = parse(&windows.read(entry).unwrap())
                .unwrap_or_else(|error| panic!("{}: {error}", entry.name));
            files += 1;
            for widget in &window.widgets {
                *kinds.entry(widget.kind.word()).or_default() += 1;
                if let Some(id) = widget.tooltip_id {
                    with_tooltip_id += 1;
                    match language.strings.get(&i64::from(id)) {
                        Some(text) => {
                            if entry.name.eq_ignore_ascii_case("tracklay.win")
                                && widget.control_id == 39006
                            {
                                lay_single = text.clone();
                            }
                        }
                        None => missing_ids.push(id),
                    }
                }
                tooltips += usize::from(widget.tooltip.is_some());
                if let Some(bag) = &widget.image_bag {
                    if !bags.contains(&bag.to_ascii_lowercase()) {
                        unresolved.insert(bag.clone());
                    }
                }
            }
        }
        assert_eq!(files, 46);
        let mut counts: Vec<_> = kinds.into_iter().collect();
        counts.sort();
        assert_eq!(
            counts,
            [
                (0x1, 316),
                (0x2, 358),
                (0x4, 820),
                (0x8, 93),
                (0x10, 75),
                (0x20, 175),
                (0x40, 47),
                (0x80, 3),
                (0x1000, 4)
            ]
        );
        assert_eq!(tooltips, 3);
        assert_eq!(with_tooltip_id, 814);
        assert!(
            missing_ids.is_empty(),
            "tooltip ids the language file lacks: {missing_ids:?}"
        );
        assert!(lay_single.contains("Lay single track"), "{lay_single:?}");
        assert!(
            unresolved.is_empty(),
            "image bags no archive holds: {unresolved:?}"
        );
    }

    /// The positions a widget names are its bag's own: every one is in the
    /// bag, and wherever the bag's comments call an image *up* or *down*
    /// (or `dn`), the button's two positions agree with them.
    #[test]
    fn the_shipped_widgets_name_images_their_bags_label_up_and_down() {
        use crate::pk4::Pk4Archive;
        use std::collections::HashMap;

        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed widget image check");
            return;
        };
        let data = std::path::Path::new(&home).join("Data/2D");
        let mut bags = HashMap::new();
        for name in ["rt3_2IMB.PK4", "RT3_CoastToCoast.PK4"] {
            let archive = Pk4Archive::open(&data.join(name)).expect("archive");
            for entry in archive.entries() {
                let name = entry.name.to_ascii_lowercase();
                if name.ends_with(".imb") {
                    let bag = crate::imb::parse(&archive.read(entry).unwrap()).expect("a bag");
                    bags.entry(name).or_insert(bag);
                }
            }
        }
        let says = |label: &str, words: &[&str]| {
            label
                .to_ascii_lowercase()
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|word| words.contains(&word))
        };
        let windows = Pk4Archive::open(&data.join("rt3_2WIN.PK4")).expect("windows");
        let (mut named, mut labelled) = (0, 0);
        for entry in windows.entries() {
            for widget in parse(&windows.read(entry).unwrap()).unwrap().widgets {
                let Some(images) = widget.images() else {
                    continue;
                };
                let bag = &bags[&widget.image_bag.as_ref().unwrap().to_ascii_lowercase()];
                named += 1;
                let label = |index: usize| {
                    &bag.images
                        .get(index)
                        .unwrap_or_else(|| panic!("{} {}: {index}", entry.name, widget.control_id))
                        .label
                };
                let rest = label(images.rest);
                let Some(down) = images.down.map(label) else {
                    continue;
                };
                if says(rest, &["up"]) || says(down, &["down", "dn"]) {
                    labelled += 1;
                    assert!(
                        says(rest, &["up"]) && says(down, &["down", "dn"]),
                        "{} {}: {rest:?} / {down:?}",
                        entry.name,
                        widget.control_id
                    );
                }
            }
        }
        assert_eq!((named, labelled), (976, 321));
    }
}
