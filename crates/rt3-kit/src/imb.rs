//! The `.imb` "Image Bag Definition" text format of `Data/2D/rt3_2IMB.PK4`
//! (`docs/evidence/ui-assets-v1.md`, #143).
//!
//! A file names one texture (`TGAName`, with `TGAWidth` × `TGAHeight`) and
//! lists the rectangles cut from it, in order; the window layouts refer to an
//! image by its position in that list. Lines are `;`-commented, the part
//! after a `;` on an image line being the image's label (a glyph's character
//! for the font bags). Original files are read from the installation; none
//! is stored in the repository.

use std::fmt;

/// How an image line's four numbers are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    /// `Image x0 y0 x1 y1`: corners.
    Image,
    /// `ImageScaled x0 y0 x1 y1`: corners, drawn scaled.
    ImageScaled,
    /// `ImageWH x y w h`.
    ImageWH,
    /// `ImageWHScaled x y w h`.
    ImageWHScaled,
    /// `ImageWHForceScale x y w h sx sy`: the two extra numbers are a scale.
    ImageWHForceScale,
    /// `ImageWHWithRef x y w h rx ry`: the two extra numbers are a reference
    /// point (the font bags give each glyph its own `x` and a shared `ry`).
    ImageWHWithRef,
}

impl ImageKind {
    fn from_keyword(word: &str) -> Option<ImageKind> {
        Some(match word {
            "Image" => ImageKind::Image,
            "ImageScaled" => ImageKind::ImageScaled,
            "ImageWH" => ImageKind::ImageWH,
            "ImageWHScaled" => ImageKind::ImageWHScaled,
            "ImageWHForceScale" => ImageKind::ImageWHForceScale,
            "ImageWHWithRef" => ImageKind::ImageWHWithRef,
            _ => return None,
        })
    }

    fn extra(self) -> bool {
        matches!(
            self,
            ImageKind::ImageWHForceScale | ImageKind::ImageWHWithRef
        )
    }

    fn corners(self) -> bool {
        matches!(self, ImageKind::Image | ImageKind::ImageScaled)
    }
}

/// One image line.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageRecord {
    pub kind: ImageKind,
    /// The four numbers as written.
    pub numbers: [f32; 4],
    /// The two extra numbers of `ImageWHForceScale` and `ImageWHWithRef`.
    pub extra: Option<[f32; 2]>,
    /// The comment after the `;`, trimmed.
    pub label: String,
}

impl ImageRecord {
    /// `(x, y, width, height)`, whichever way the line gives them.
    pub fn rect(&self) -> [f32; 4] {
        let [a, b, c, d] = self.numbers;
        if self.kind.corners() {
            [a, b, c - a, d - b]
        } else {
            [a, b, c, d]
        }
    }
}

/// A parsed image bag.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageBag {
    /// The texture's name, without the `_A`… suffix of its DDS files.
    pub texture: String,
    pub width: u32,
    pub height: u32,
    /// `TGATargetScreenWidth` × `TGATargetScreenHeight`: the screen size the
    /// coordinates were drawn for.
    pub target_screen: [u32; 2],
    pub horizontal_scale: Option<f32>,
    pub vertical_scale: Option<f32>,
    /// `Scaleable`'s values (one in most files, two in six).
    pub scaleable: Vec<u32>,
    pub max_vram_percent: f32,
    pub images: Vec<ImageRecord>,
}

impl ImageBag {
    /// Where an image lies in the texture, `(x, y, width, height)` in
    /// texture pixels. A `…Scaled` image's numbers are pixels of the target
    /// screen, so its place in the texture is they over the bag's scale
    /// modifiers; the other forms are texture pixels already. `None` for a
    /// position the bag does not have.
    pub fn texture_rect(&self, index: usize) -> Option<[f32; 4]> {
        let image = self.images.get(index)?;
        let [x, y, w, h] = image.rect();
        let scaled = matches!(
            image.kind,
            ImageKind::ImageScaled | ImageKind::ImageWHScaled
        );
        let [across, down] = if scaled {
            [
                self.horizontal_scale.unwrap_or(1.0),
                self.vertical_scale.unwrap_or(1.0),
            ]
        } else {
            [1.0, 1.0]
        };
        Some([x / across, y / down, w / across, h / down])
    }

    /// The size an image has on the target screen, in its pixels: the
    /// line's width and height, times its own scale for
    /// `ImageWHForceScale`.
    pub fn screen_size(&self, index: usize) -> Option<[f32; 2]> {
        let image = self.images.get(index)?;
        let [_, _, w, h] = image.rect();
        let [sx, sy] = match (image.kind, image.extra) {
            (ImageKind::ImageWHForceScale, Some(scale)) => scale,
            _ => [1.0, 1.0],
        };
        Some([w * sx, h * sy])
    }
}

/// Why a file is not an image bag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImbError {
    /// A line's keyword is not one the format uses.
    UnknownKeyword { line: usize, keyword: String },
    /// A line has the wrong number of values or one that is not a number.
    BadValues { line: usize, keyword: String },
    /// A required header line is missing.
    Missing(&'static str),
}

impl fmt::Display for ImbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImbError::UnknownKeyword { line, keyword } => {
                write!(f, "line {line}: unknown keyword {keyword:?}")
            }
            ImbError::BadValues { line, keyword } => {
                write!(f, "line {line}: bad values for {keyword}")
            }
            ImbError::Missing(name) => write!(f, "no {name} line"),
        }
    }
}

impl std::error::Error for ImbError {}

/// Parses an image bag. The files are ASCII with CR LF line ends; some end
/// in NUL padding, which is ignored.
pub fn parse(bytes: &[u8]) -> Result<ImageBag, ImbError> {
    let text: String = bytes
        .iter()
        .filter(|&&b| b != 0 && b != b'\r')
        .map(|&b| b as char)
        .collect();
    let mut texture = None;
    let (mut width, mut height) = (None, None);
    let (mut screen_w, mut screen_h) = (None, None);
    let (mut horizontal_scale, mut vertical_scale) = (None, None);
    let mut scaleable = Vec::new();
    let mut max_vram_percent = None;
    let mut images = Vec::new();

    for (index, raw) in text.split('\n').enumerate() {
        let line = index + 1;
        let (code, comment) = raw.split_once(';').unwrap_or((raw, ""));
        let mut words = code.split_whitespace();
        let Some(keyword) = words.next() else {
            continue;
        };
        let values: Vec<&str> = words.collect();
        let bad = || ImbError::BadValues {
            line,
            keyword: keyword.to_string(),
        };
        let one = |values: &[&str]| -> Result<f32, ImbError> {
            match values {
                [value] => value.parse().map_err(|_| bad()),
                _ => Err(bad()),
            }
        };
        let whole = |values: &[&str]| -> Result<u32, ImbError> {
            match values {
                [value] => value.parse().map_err(|_| bad()),
                _ => Err(bad()),
            }
        };
        match keyword {
            "TGAName" => match values.as_slice() {
                [name] => texture = Some((*name).to_string()),
                _ => return Err(bad()),
            },
            "TGAWidth" => width = Some(whole(&values)?),
            "TGAHeight" => height = Some(whole(&values)?),
            "TGATargetScreenWidth" => screen_w = Some(whole(&values)?),
            "TGATargetScreenHeight" => screen_h = Some(whole(&values)?),
            "HorizontalScaleModifier" => horizontal_scale = Some(one(&values)?),
            "VerticalScaleModifier" => vertical_scale = Some(one(&values)?),
            "MaxPercentOfInterfaceVRAM" => max_vram_percent = Some(one(&values)?),
            "Scaleable" => {
                if values.is_empty() || values.len() > 2 {
                    return Err(bad());
                }
                scaleable = values
                    .iter()
                    .map(|v| v.parse().map_err(|_| bad()))
                    .collect::<Result<_, _>>()?;
            }
            other => {
                let kind =
                    ImageKind::from_keyword(other).ok_or_else(|| ImbError::UnknownKeyword {
                        line,
                        keyword: other.to_string(),
                    })?;
                let want = if kind.extra() { 6 } else { 4 };
                if values.len() != want {
                    return Err(bad());
                }
                let numbers: Vec<f32> = values
                    .iter()
                    .map(|v| v.parse().map_err(|_| bad()))
                    .collect::<Result<_, _>>()?;
                images.push(ImageRecord {
                    kind,
                    numbers: [numbers[0], numbers[1], numbers[2], numbers[3]],
                    extra: kind.extra().then(|| [numbers[4], numbers[5]]),
                    label: comment.trim().to_string(),
                });
            }
        }
    }
    Ok(ImageBag {
        texture: texture.ok_or(ImbError::Missing("TGAName"))?,
        width: width.ok_or(ImbError::Missing("TGAWidth"))?,
        height: height.ok_or(ImbError::Missing("TGAHeight"))?,
        target_screen: [
            screen_w.ok_or(ImbError::Missing("TGATargetScreenWidth"))?,
            screen_h.ok_or(ImbError::Missing("TGATargetScreenHeight"))?,
        ],
        horizontal_scale,
        vertical_scale,
        scaleable,
        max_vram_percent: max_vram_percent.ok_or(ImbError::Missing("MaxPercentOfInterfaceVRAM"))?,
        images,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = ";Image Bag Definition\r\nTGAName   Sample\r\nTGAWidth 512\r\n\
        TGAHeight 128\r\nTGATargetScreenWidth 1600\r\nTGATargetScreenHeight 1200\r\n\
        HorizontalScaleModifier\t0.75  ;384/512\r\nScaleable 0 1\r\n\
        MaxPercentOfInterfaceVRAM 0.09 ;what\r\n\r\n\
        Image 0 0 183 131 ;body\r\nImageWHScaled 0 0 384 128\r\n\
        ImageWHWithRef 4 0 3.2 12 4 9.6 ; char 33 '!'\r\n\0\0\0";

    #[test]
    fn parses_the_header_and_every_image_form() {
        let bag = parse(SAMPLE.as_bytes()).expect("bag");
        assert_eq!(bag.texture, "Sample");
        assert_eq!((bag.width, bag.height), (512, 128));
        assert_eq!(bag.target_screen, [1600, 1200]);
        assert_eq!(bag.horizontal_scale, Some(0.75));
        assert_eq!(bag.vertical_scale, None);
        assert_eq!(bag.scaleable, vec![0, 1]);
        assert_eq!(bag.max_vram_percent, 0.09);
        assert_eq!(bag.images.len(), 3);
        assert_eq!(bag.images[0].kind, ImageKind::Image);
        assert_eq!(bag.images[0].rect(), [0.0, 0.0, 183.0, 131.0]);
        assert_eq!(bag.images[0].label, "body");
        assert_eq!(bag.images[1].rect(), [0.0, 0.0, 384.0, 128.0]);
        assert_eq!(bag.images[2].extra, Some([4.0, 9.6]));
        assert_eq!(bag.images[2].label, "char 33 '!'");
    }

    #[test]
    fn corner_lines_give_a_width_and_height() {
        let record = ImageRecord {
            kind: ImageKind::ImageScaled,
            numbers: [16.0, 204.0, 793.0, 360.0],
            extra: None,
            label: String::new(),
        };
        assert_eq!(record.rect(), [16.0, 204.0, 777.0, 156.0]);
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        assert_eq!(
            parse(b"Mystery 1\r\n"),
            Err(ImbError::UnknownKeyword {
                line: 1,
                keyword: "Mystery".into()
            })
        );
        assert!(matches!(
            parse(b"TGAName\r\n"),
            Err(ImbError::BadValues { line: 1, .. })
        ));
        assert!(matches!(
            parse(b"TGAName A\r\nImage 1 2 3\r\n"),
            Err(ImbError::BadValues { line: 2, .. })
        ));
        assert_eq!(parse(b"TGAName A\r\n"), Err(ImbError::Missing("TGAWidth")));
    }
    #[test]
    fn the_shipped_bags_parse_and_name_their_mip_chains() {
        use crate::pk4::Pk4Archive;
        use std::collections::HashMap;

        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed image bag check");
            return;
        };
        let data = std::path::Path::new(&home).join("Data/2D");
        let open = |name: &str| Pk4Archive::open(&data.join(name)).expect("archive");
        let (images, coast) = (open("rt3_2IMB.PK4"), open("RT3_CoastToCoast.PK4"));
        // Every texture file's size, by lower-cased name.
        let mut sizes: HashMap<String, (u32, u32)> = HashMap::new();
        for archive in [open("rt3_2DDS.PK4"), open("RT3_CoastToCoast.PK4")] {
            for entry in archive.entries() {
                if entry.name.to_ascii_lowercase().ends_with(".dds") {
                    let header = crate::dds::read_header(&archive.read(entry).unwrap())
                        .expect("a shipped DXT3 file");
                    sizes.insert(
                        entry.name.to_ascii_lowercase(),
                        (header.width, header.height),
                    );
                }
            }
        }

        let (mut bags, mut chains, mut no_texture, mut other) = (0, 0, 0, Vec::new());
        let mut buildings = 0;
        for archive in [&images, &coast] {
            for entry in archive
                .entries()
                .iter()
                .filter(|e| e.name.to_ascii_lowercase().ends_with(".imb"))
            {
                let bag = parse(&archive.read(entry).unwrap())
                    .unwrap_or_else(|error| panic!("{}: {error}", entry.name));
                bags += 1;
                if bag.texture.starts_with("2D") {
                    // A building's 2D picture: one image.
                    assert_eq!(bag.images.len(), 1, "{}", entry.name);
                    buildings += 1;
                }
                let key = |letter: usize| {
                    format!("{}_{}.dds", bag.texture, (b'a' + letter as u8) as char)
                        .to_ascii_lowercase()
                };
                let chain: Vec<(u32, u32)> =
                    (0..8).map_while(|i| sizes.get(&key(i)).copied()).collect();
                let halving: Vec<(u32, u32)> = (0..chain.len() as u32)
                    .map(|i| ((bag.width >> i).max(1), (bag.height >> i).max(1)))
                    .collect();
                if chain.is_empty() {
                    no_texture += 1;
                } else if chain == halving {
                    chains += 1;
                } else {
                    other.push(bag.texture.clone());
                }
            }
        }
        assert_eq!(bags, 608);
        assert_eq!(
            chains, 581,
            "bags whose _A.._ files halve from TGAWidth x TGAHeight"
        );
        assert_eq!(no_texture, 21, "bags with no texture file (fonts, a lamp)");
        other.sort();
        assert_eq!(
            other,
            [
                "CargoIcons",
                "EditorDetailBackground",
                "EditorDetailExtra",
                "MallardL_NE",
                "aluminum",
                "litArrows"
            ]
        );
        assert_eq!(buildings, 111);
    }

    /// A scaled image is given in the target screen's pixels, so with its
    /// bag's modifiers undone it lies inside the texture: the full-pane
    /// bodies of three shipped bags do, and as written they do not.
    #[test]
    fn a_scaled_image_lies_in_the_texture_once_the_modifiers_are_undone() {
        let text = "TGAName Pane\nTGAWidth 1024\nTGAHeight 512\n\
            TGATargetScreenWidth 1600\nTGATargetScreenHeight 1200\n\
            MaxPercentOfInterfaceVRAM 0.1\nHorizontalScaleModifier 1.25\n\
            VerticalScaleModifier 0.5\n\
            ImageWHScaled 100 50 1000 200 ; Body\nImageWH 10 20 30 40 ; Plain\n\
            ImageWHForceScale 8 4 18 11 4.0 2.0 ; Shadow\n";
        let bag = parse(text.as_bytes()).expect("a bag");
        assert_eq!(bag.texture_rect(0), Some([80.0, 100.0, 800.0, 400.0]));
        assert_eq!(bag.screen_size(0), Some([1000.0, 200.0]));
        assert_eq!(bag.texture_rect(1), Some([10.0, 20.0, 30.0, 40.0]));
        assert_eq!(bag.screen_size(2), Some([72.0, 22.0]));
        assert_eq!(bag.texture_rect(3), None);
    }
}
