//! The window's art and lettering (U1; `docs/evidence/ui-widget-art-v1.md`):
//! the original's own window layouts, image bags, textures, fonts and help
//! texts, read from the installation while the game runs, or nothing at
//! all. Every drawing call says whether it drew, so that a control whose
//! art is missing is drawn plainly by its caller and stays usable.
//!
//! **The binding of a control** follows the installation's own chain, with
//! nothing chosen by eye: the window layout (`Game.win`) places a control
//! by its id and names its image bag and the positions of its images in it
//! (`rt3_kit::win::Widget::images`); the bag (`GameWindow.imb`) gives each
//! image's rectangle in a texture; the texture's mip files (`_A.dds`,
//! `_B.dds`…) give the pixels at the size the window needs; and the
//! control's help is the language file's string of the layout's id.
//!
//! **Sizes.** The art is drawn for a screen 1600 pixels wide. A [`Board`]
//! is the 4:3 area of the window the interface occupies, and an image is
//! drawn at the board's width over 1600: at its own size at most, and in a
//! window that is much larger half as large again or twice as large.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;

use raster2d::{Frame, Rgb};
use rt3_kit::dds;
use rt3_kit::imb::{self, ImageBag, ImageKind};
use rt3_kit::pk4::Pk4Archive;
use rt3_kit::typed::{plain_name, scan_family, CarCargo, CarType, LanguageFile};
use rt3_kit::win::{self, Widget, WidgetImages};

use crate::edition;
use crate::text;

pub mod brass;

/// The layouts the window draws from, without their `.win`.
const WINDOWS: [&str; 11] = [
    "Game",
    "FileOpt",
    "FileRqst",
    "StationPlace",
    "tracklay",
    "StationList",
    "StationDetail",
    "TrainList",
    "TrainDetail",
    "TrainBuy",
    "DefaultDialog",
];

/// The width of the screen the interface art is drawn for.
const ART_WIDTH: f64 = 1600.0;
/// The screen widths the installation has fonts for.
const FONT_WIDTHS: [u32; 5] = [640, 800, 1024, 1280, 1600];

/// The pictures of the cargoes, and the one that stands for all of them.
const CARGO_PICTURES: &str = "CargoIcons.imb";
const ANY_CARGO: &str = "AnyCargo.imb";
const ANY_FREIGHT: &str = "AnyFreight.imb";
/// What a caller asks the picture of any freight by.
pub const FREIGHT: &str = "any freight";

/// Which picture each cargo has: its own file says so (`CargoTypes/*.cty`). A file that cannot
/// be read leaves the names without pictures.
fn cargo_pictures(root: &Path) -> HashMap<String, usize> {
    let all = rt3_kit::catalogue::cargoes(root).unwrap_or_default();
    let named = all.into_iter().filter_map(|(_, one)| {
        // The files count from one.
        let place = usize::try_from(one.index).ok()?.checked_sub(1)?;
        Some((plain_name(&one.name).to_ascii_lowercase(), place))
    });
    named.collect()
}

/// A picture by its bag and its place there.
type Named = (String, usize);

/// Locomotives and cars from the side, small: each body's own file names the bag and the place
/// (`EngineTypes/*.car`, at 192 and 252).
#[derive(Default)]
struct Sides {
    /// By the file of the locomotive, in lower case.
    engines: HashMap<String, Named>,
    /// The short name and the id of its body, by which its painting is called.
    painted: HashMap<String, (String, String)>,
    /// The kind of car, the years it is loaded in and its picture, in the order in which the
    /// rules look for the car a cargo is loaded into.
    cars: Vec<(String, [u32; 2], Named)>,
    /// The kind of car each cargo travels in, by its plain name in lower case.
    kinds: HashMap<String, String>,
}

impl Sides {
    /// What cannot be read is left without pictures.
    fn read(root: &Path) -> Sides {
        const ENGINE: u32 = 2;
        const CARGO_CAR: u32 = 1;
        let data = root.join("Data");
        let bodies = scan_family(&data.join("EngineTypes"), "car", CarType::parse).records;
        let holds = scan_family(&data.join("EngineTypes"), "cgo", CarCargo::parse).records;
        let cargoes = rt3_kit::catalogue::cargoes(root).unwrap_or_default();
        let stem = |file: &str| file[..file.len() - 4].to_ascii_lowercase();
        let place = |body: &CarType| (body.tail_name.clone(), body.tail_u32s[0] as usize);
        let engines = bodies.iter().filter(|(_, body)| body.flag == ENGINE);
        let engines = engines.map(|(_, body)| (body.lco_name.to_ascii_lowercase(), place(body)));
        let painted = bodies.iter().filter(|(_, body)| body.flag == ENGINE);
        let painted = painted.map(|(_, body)| {
            let names = (body.short_name.clone(), body.id_name.clone());
            (body.lco_name.to_ascii_lowercase(), names)
        });
        let cars = bodies.iter().filter(|(_, body)| body.flag == CARGO_CAR);
        let cars = cars.filter_map(|(file, body)| {
            let (_, holds) = holds.iter().find(|(name, _)| stem(name) == stem(file))?;
            Some((holds.kind.clone(), body.years(), place(body)))
        });
        let kinds = cargoes.iter().map(|(_, one)| {
            let name = plain_name(&one.name).to_ascii_lowercase();
            (name, one.car_type.clone())
        });
        Sides {
            engines: engines.collect(),
            painted: painted.collect(),
            cars: cars.collect(),
            kinds: kinds.collect(),
        }
    }
}

/// The part of the window the interface is laid out in: 4:3, as large as
/// the window allows, at its bottom-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Board {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Board {
    pub fn of(width: u32, height: u32) -> Board {
        let (width, height) = (f64::from(width), f64::from(height));
        let w = width.min(height * 4.0 / 3.0);
        // Larger than it was drawn the art stays sharp in steps alone.
        let steps = [2.0, 1.5, 1.0].map(|step| step * ART_WIDTH);
        let w = steps.into_iter().find(|step| *step <= w).unwrap_or(w);
        let h = w * 3.0 / 4.0;
        Board {
            x: 0.0,
            y: height - h,
            w,
            h,
        }
    }

    /// The board of a window with everything on it at one of [`Board::SIZES`], in percent.
    pub fn sized(width: u32, height: u32, size: u32) -> Board {
        let usual = Board::of(width, height);
        let w = usual.w * f64::from(size) / 100.0;
        let h = w * 3.0 / 4.0;
        Board {
            y: f64::from(height) - h,
            w,
            h,
            ..usual
        }
    }

    /// The sizes that the player chooses among.
    pub const SIZES: [u32; 6] = [75, 90, 100, 110, 125, 150];

    /// Whether a window has room for a size: the tallest sheet needs nine tenths of the
    /// board's height, and under 640 pixels of width there is no lettering for it.
    pub fn has_room(width: u32, height: u32, size: u32) -> bool {
        let board = Board::sized(width, height, size);
        size == 100
            || (board.w >= 640.0
                && board.w <= f64::from(width)
                && board.h * 0.9 <= f64::from(height))
    }

    /// The size nearest to a chosen one that a window has room for.
    pub fn nearest(width: u32, height: u32, size: u32) -> u32 {
        let near = |one: &u32| one.abs_diff(size);
        let sizes = Board::SIZES.into_iter();
        let sizes = sizes.filter(|size| Board::has_room(width, height, *size));
        sizes.min_by_key(near).unwrap_or(100)
    }

    /// The window pixels of a rectangle given as fractions of the board:
    /// its left, top, width and height.
    pub fn place(&self, [x, y, w, h]: [f64; 4]) -> [i64; 4] {
        let left = (self.x + x * self.w).round();
        let top = (self.y + y * self.h).round();
        let right = (self.x + (x + w) * self.w).round();
        let bottom = (self.y + (y + h) * self.h).round();
        [
            left as i64,
            top as i64,
            (right - left) as i64,
            (bottom - top) as i64,
        ]
    }

    /// Board pixels per pixel of the art.
    pub fn scale(&self) -> f64 {
        self.w / ART_WIDTH
    }
}

/// A size of lettering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    /// Lists and small notes.
    Small,
    /// Help, labels and most of a pane.
    Body,
    /// Headlines and the names of towns.
    Large,
    /// The capitals on a brass button, smaller ones where there is less room, and larger ones
    /// on the start screen.
    Plate,
    PlateSmall,
    PlateLarge,
    /// The letters that stand out of the start screen's largest buttons.
    Raised,
    /// The newspaper's name.
    Masthead,
    /// Its headline.
    Headline,
    /// Its article.
    Article,
}

impl Face {
    /// The face's name and size in the installation's font names.
    fn font(self) -> &'static str {
        match self {
            Face::Small => "arial_22",
            Face::Body => "arial_26",
            Face::Large => "arial_53",
            Face::Plate => "copp_25",
            Face::PlateSmall => "copp_20",
            Face::PlateLarge => "copp_30",
            Face::Raised => "arial3d_44",
            Face::Masthead => "algerian_88",
            Face::Headline => "baskerville_80",
            Face::Article => "century_50",
        }
    }

    /// The dot size of the plain lettering for a board `w` pixels wide.
    fn dots(self, w: f64) -> i64 {
        let unit = ((w / 800.0).floor() as i64).max(1);
        match self {
            Face::Large | Face::Raised | Face::PlateLarge => 2 * unit,
            Face::Masthead | Face::Headline => 2 * unit,
            _ => unit,
        }
    }
}

/// The texels one pixel covers along an axis, and how much of each.
type Span = Vec<(usize, f64)>;

/// The spans of `count` pixels over `size` texels from `from`, of a picture
/// `limit` texels long.
fn spans(from: f64, size: f64, count: u32, limit: u32) -> Vec<Span> {
    let step = size / f64::from(count);
    (0..count)
        .map(|index| {
            let a = from + f64::from(index) * step;
            let b = a + step;
            let mut span = Vec::new();
            let mut at = a.floor();
            while at < b {
                let share = (at + 1.0).min(b) - at.max(a);
                if share > 1e-9 && at >= 0.0 && at < f64::from(limit) {
                    span.push((at as usize, share));
                }
                at += 1.0;
            }
            span
        })
        .collect()
}

/// A decoded picture.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Picture {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}

impl Picture {
    /// The picture's part `[x, y, w, h]` drawn `to_w` × `to_h` pixels large:
    /// each pixel is the mean of what it covers, colours weighed by alpha.
    fn part(&self, [x, y, w, h]: [f64; 4], to_w: u32, to_h: u32) -> Picture {
        let mut rgba = Vec::with_capacity((to_w * to_h * 4) as usize);
        let across = spans(x, w, to_w, self.w);
        let down = spans(y, h, to_h, self.h);
        let area = (w / f64::from(to_w)) * (h / f64::from(to_h));
        for rows in &down {
            for cols in &across {
                let mut sum = [0.0f64; 4];
                for (row, share_y) in rows {
                    for (col, share_x) in cols {
                        let at = (row * self.w as usize + col) * 4;
                        let texel = &self.rgba[at..at + 4];
                        let weight = share_x * share_y * f64::from(texel[3]);
                        for channel in 0..3 {
                            sum[channel] += f64::from(texel[channel]) * weight;
                        }
                        sum[3] += weight;
                    }
                }
                let alpha = sum[3];
                for channel in &sum[..3] {
                    rgba.push(if alpha > 0.0 {
                        (channel / alpha).round() as u8
                    } else {
                        0
                    });
                }
                rgba.push((alpha / area).round().min(255.0) as u8);
            }
        }
        Picture {
            w: to_w,
            h: to_h,
            rgba,
        }
    }

    /// The picture `more` pixels wider: its columns between two are laid again, forth and back.
    fn widened(&self, more: i64, [a, b]: [i64; 2]) -> Picture {
        let w = i64::from(self.w);
        // So many times back from the second column and forth to it again, which joins at
        // either end.
        let times = (more + 2 * (b - a).max(1) - 1) / (2 * (b - a).max(1));
        let part = more as f64 / (2 * times.max(1)) as f64;
        let column = |x: i64| match x {
            x if x < b => x,
            x if x >= b + more => x - more,
            x => {
                let on = ((x - b) as f64 + 0.5) % (2.0 * part);
                let back = if on < part { on } else { 2.0 * part - on };
                (b - 1 - back as i64).max(a)
            }
        };
        let columns: Vec<usize> = (0..w + more).map(|x| column(x) as usize * 4).collect();
        let mut rgba = Vec::with_capacity(columns.len() * self.h as usize * 4);
        for row in self.rgba.chunks_exact(self.w as usize * 4) {
            for at in &columns {
                rgba.extend_from_slice(&row[*at..*at + 4]);
            }
        }
        Picture {
            w: columns.len() as u32,
            h: self.h,
            rgba,
        }
    }

    /// Draws the picture over the frame at `(x, y)`; `tint` replaces its
    /// colours by one colour times them.
    fn over(&self, frame: &mut Frame, x: i64, y: i64, tint: Option<Rgb>) {
        self.over_from(frame, x, y, 0, tint);
    }

    /// The same without its first rows.
    fn over_from(&self, frame: &mut Frame, x: i64, y: i64, skip: i64, tint: Option<Rgb>) {
        let (width, height) = (i64::from(frame.width), i64::from(frame.height));
        // The columns and the rows that are in the frame.
        let from = (-x).clamp(0, i64::from(self.w));
        let to = (width - x).clamp(from, i64::from(self.w));
        let rows = skip.max(-y).max(0)..i64::from(self.h).min(height - y);
        for row in rows {
            let own = (row * i64::from(self.w)) as usize * 4;
            let there = ((y + row) * width + x + from) as usize * 4;
            let long = (to - from) as usize * 4;
            let inks = &self.rgba[own + from as usize * 4..][..long];
            let unders = &mut frame.rgba[there..there + long];
            let pixels = unders.as_chunks_mut::<4>().0.iter_mut();
            for (under, ink) in pixels.zip(inks.as_chunks::<4>().0) {
                let alpha = u32::from(ink[3]);
                if alpha == 0 {
                    continue;
                }
                if alpha == 255 && tint.is_none() {
                    under[..3].copy_from_slice(&ink[..3]);
                    continue;
                }
                for channel in 0..3 {
                    let mut ink = u32::from(ink[channel]);
                    if let Some(tint) = tint {
                        ink = ink * u32::from(tint[channel]) / 255;
                    }
                    let mixed = ink * alpha + u32::from(under[channel]) * (255 - alpha);
                    under[channel] = ((mixed + 127) / 255) as u8;
                }
            }
        }
    }
}

/// A font of the installation: a glyph's place in the texture by its
/// character code.
struct Font {
    bag: ImageBag,
    texture: Rc<Picture>,
    glyphs: RefCell<HashMap<u8, Rc<Picture>>>,
    /// How much larger than it is the lettering is drawn.
    scale: f64,
}

/// A cell of the glyph sheet as the font's texture has it.
fn code(letter: char) -> u8 {
    u8::try_from(u32::from(letter)).unwrap_or(b'?')
}

impl Font {
    /// How far a letter moves the pen.
    fn advance(&self, letter: char) -> f64 {
        self.bag
            .images
            .get(usize::from(code(letter)))
            .map_or(0.0, |image| f64::from(image.numbers[2]) * self.scale)
    }

    fn glyph(&self, letter: char) -> Option<Rc<Picture>> {
        let code = code(letter);
        if let Some(glyph) = self.glyphs.borrow().get(&code) {
            return Some(Rc::clone(glyph));
        }
        let [x, y, w, h] = self
            .bag
            .images
            .get(usize::from(code))?
            .numbers
            .map(f64::from);
        let (w, h) = (w.ceil(), h.ceil());
        let [to_w, to_h] = [w, h].map(|size| (size * self.scale).round() as u32);
        let glyph = Rc::new(self.texture.part([x, y, w, h], to_w, to_h));
        self.glyphs.borrow_mut().insert(code, Rc::clone(&glyph));
        Some(glyph)
    }

    fn height(&self) -> i64 {
        self.bag.images.get(usize::from(b'A')).map_or(0, |image| {
            (image.numbers[3] as f64 * self.scale).ceil() as i64
        })
    }
}

/// An image drawn at a size, by its bag, its position, its size in pixels
/// and whether it is mirrored.
type Drawn = (String, usize, u32, u32);

/// What was made of a thing asked for once, which may be nothing.
type Made<K, V> = RefCell<HashMap<K, Option<Rc<V>>>>;

/// What is read from the installation.
struct Art {
    windows: HashMap<String, win::Window>,
    bags: HashMap<String, ImageBag>,
    /// The archives with textures, and in which of them and where each lies, by its lower-case
    /// name.
    textures: Vec<Pk4Archive>,
    texture_index: HashMap<String, (usize, usize)>,
    strings: BTreeMap<i64, String>,
    /// The place of each cargo's picture among those of the cargoes, by its plain name in
    /// lower case.
    cargoes: HashMap<String, usize>,
    sides: Sides,
    levels: Made<String, Picture>,
    drawn: Made<Drawn, Picture>,
    fonts: Made<(Face, u32), Font>,
    /// The last picture that was made wider, and what it was made of.
    widened: RefCell<Option<(Widened, Rc<Picture>)>>,
}

/// A picture drawn at a size, how much wider it was made, and the columns between which.
type Widened = (Drawn, i64, [i64; 2]);

/// The window's art, or none.
#[derive(Default)]
pub struct Skin {
    art: Option<Art>,
    /// The words that had no room on their buttons.
    cramped: RefCell<BTreeSet<String>>,
    /// The words that were cut off at the end of their room.
    cut: RefCell<BTreeSet<String>>,
}

impl std::fmt::Debug for Skin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Skin")
            .field("installed", &self.installed())
            .finish()
    }
}

impl Skin {
    /// No art: every control is drawn plainly.
    pub fn plain() -> Skin {
        Skin::default()
    }

    /// The installation's art. The error names the file that could not be
    /// read; the caller then plays with [`Skin::plain`].
    pub fn load(root: &Path) -> Result<Skin, String> {
        let data = root.join("Data").join("2D");
        let open = |name: &str| {
            Pk4Archive::open(&data.join(name)).map_err(|error| format!("{name}: {error}"))
        };
        let index = |archive: &Pk4Archive| -> HashMap<String, usize> {
            archive
                .entries()
                .iter()
                .enumerate()
                .map(|(at, entry)| (entry.name.to_ascii_lowercase(), at))
                .collect()
        };
        let layouts = open("rt3_2WIN.PK4")?;
        let layout_index = index(&layouts);
        let mut windows = HashMap::new();
        for name in WINDOWS {
            let file = format!("{name}.win").to_ascii_lowercase();
            let at = *layout_index
                .get(&file)
                .ok_or_else(|| format!("{file}: not in rt3_2WIN.PK4"))?;
            let bytes = match edition::added_file(root, &file) {
                Some(bytes) => bytes,
                None => layouts
                    .read(&layouts.entries()[at])
                    .map_err(|error| format!("{file}: {error}"))?,
            };
            let window = win::parse(&bytes).map_err(|error| format!("{file}: {error}"))?;
            windows.insert(name.to_ascii_lowercase(), window);
        }
        let sheets = open("rt3_2IMB.PK4")?;
        let mut archives = vec![open("rt3_2DDS.PK4")?];
        // What came with *Coast to Coast* and what the community patch adds, bags and textures
        // together: a third sheet of locomotives from the side among them.
        archives.extend(open("RT3_CoastToCoast.PK4").ok());
        archives.extend(edition::added_archives(root));
        let mut bags = HashMap::new();
        // What is found first stays.
        for archive in std::iter::once(&sheets).chain(&archives) {
            for entry in archive.entries() {
                let name = entry.name.to_ascii_lowercase();
                if !name.ends_with(".imb") || bags.contains_key(&name) {
                    continue;
                }
                // A bag that cannot be read is a control without art.
                let bytes = archive.read(entry).ok();
                if let Some(bag) = bytes.and_then(|bytes| imb::parse(&bytes).ok()) {
                    bags.insert(name, bag);
                }
            }
        }
        let mut texture_index = HashMap::new();
        for (nth, archive) in archives.iter().enumerate() {
            for (at, entry) in archive.entries().iter().enumerate() {
                let name = entry.name.to_ascii_lowercase();
                texture_index.entry(name).or_insert((nth, at));
            }
        }
        let language = root.join("Data").join("Language").join("RT3.lng");
        let words = std::fs::read(&language).map_err(|error| format!("RT3.lng: {error}"))?;
        // The file's bytes are Latin-1, one a character.
        let words: String = words.iter().map(|byte| char::from(*byte)).collect();
        let strings = LanguageFile::parse(&language, &words)
            .map_err(|error| format!("RT3.lng: {error}"))?
            .strings;
        Ok(Skin {
            art: Some(Art {
                windows,
                bags,
                texture_index,
                textures: archives,
                strings,
                cargoes: cargo_pictures(root),
                sides: Sides::read(root),
                levels: RefCell::default(),
                drawn: RefCell::default(),
                fonts: RefCell::default(),
                widened: RefCell::default(),
            }),
            cramped: RefCell::default(),
            cut: RefCell::default(),
        })
    }

    /// The installation's art, or none where there is no installation, where
    /// `boxes` are asked for, or where it cannot be read, which is said once.
    pub fn of(root: Option<&Path>, boxes: bool) -> Skin {
        match root.filter(|_| !boxes).map(Skin::load) {
            Some(Ok(skin)) => skin,
            Some(Err(error)) => {
                eprintln!("rt3play: the window is drawn plainly: {error}");
                Skin::plain()
            }
            None => Skin::plain(),
        }
    }

    /// Whether the installation's art was read.
    pub fn installed(&self) -> bool {
        self.art.is_some()
    }

    /// The widget of a window with a control id.
    fn widget(&self, window: &str, id: u16) -> Option<&Widget> {
        self.art
            .as_ref()?
            .windows
            .get(&window.to_ascii_lowercase())?
            .widgets
            .iter()
            .find(|widget| widget.control_id == id)
    }

    /// Where a window's layout places a control, as fractions of the
    /// board: a widget of a full-screen window is a fraction of it.
    pub fn rect(&self, window: &str, id: u16) -> Option<[f64; 4]> {
        self.widget(window, id)
            .map(|widget| widget.rect.map(f64::from))
    }

    /// The bag and the images a control draws.
    pub fn images(&self, window: &str, id: u16) -> Option<(&str, WidgetImages)> {
        let widget = self.widget(window, id)?;
        Some((widget.image_bag.as_deref()?, widget.images()?))
    }

    /// A control's help text: the language file's string of the id its
    /// layout names, a line for its name and lines for what it does.
    pub fn help(&self, window: &str, id: u16) -> Option<String> {
        let tooltip = self.widget(window, id)?.tooltip_id?;
        self.string(i64::from(tooltip))
    }

    /// A string of the language file without its quotes.
    pub fn string(&self, id: i64) -> Option<String> {
        let text = self.art.as_ref()?.strings.get(&id)?;
        Some(text.trim_matches('"').to_string())
    }

    /// The portrait of a character: its bag and its place in it.
    pub fn portrait(&self, character: u8) -> Option<(&'static str, usize)> {
        const PORTRAITS: &str = "Portrait.imb";
        let bag = self
            .art
            .as_ref()?
            .bags
            .get(&PORTRAITS.to_ascii_lowercase())?;
        let there = usize::from(character) < bag.images.len();
        Some((PORTRAITS, if there { usize::from(character) } else { 0 }))
    }

    /// The size of an image on the board, in window pixels.
    pub fn size(&self, board: &Board, bag: &str, index: usize) -> Option<(i64, i64)> {
        let bag = self.art.as_ref()?.bags.get(&bag.to_ascii_lowercase())?;
        let [w, h] = bag.screen_size(index)?.map(f64::from);
        let scale = board.w / f64::from(bag.target_screen[0].max(1));
        Some((
            ((w * scale).round() as i64).max(1),
            ((h * scale).round() as i64).max(1),
        ))
    }

    /// Draws an image of a bag with its top-left at `(x, y)`, at its own
    /// size on the board or at the size given. `false`, and nothing is
    /// drawn, when there is no such image or its texture cannot be read.
    pub fn image(
        &self,
        frame: &mut Frame,
        board: &Board,
        (bag, index): (&str, usize),
        (x, y): (i64, i64),
        size: Option<(i64, i64)>,
    ) -> bool {
        let Some((w, h)) = size.or_else(|| self.size(board, bag, index)) else {
            return false;
        };
        let (Ok(w), Ok(h)) = (u32::try_from(w), u32::try_from(h)) else {
            return false;
        };
        if w == 0 || h == 0 {
            return false;
        }
        let Some(picture) = self.picture(bag, index, w, h) else {
            return false;
        };
        picture.over(frame, x, y, None);
        true
    }

    /// The picture of a cargo, by any of its names, or the one for all cargoes: its bag and its
    /// place there. `None` for a name that is no cargo's, and without the installation.
    fn cargo_picture(&self, cargo: Option<&str>) -> Option<(&'static str, usize)> {
        let art = self.art.as_ref()?;
        let Some(name) = cargo else {
            return Some((ANY_CARGO, 0));
        };
        if name == FREIGHT {
            return Some((ANY_FREIGHT, 0));
        }
        let place = art.cargoes.get(&plain_name(name).to_ascii_lowercase())?;
        Some((CARGO_PICTURES, *place))
    }

    /// The cargoes that a goal's words ask loads of ("3 of 10 loads of coal"), in their order.
    pub fn cargoes_in<'a>(&self, words: &'a str) -> Vec<&'a str> {
        if !words.contains("loads of ") {
            return Vec::new();
        }
        let named = words.split(" of ").skip(1);
        let first = named.map(|part| {
            let end = part.find(|letter: char| !letter.is_alphabetic());
            &part[..end.unwrap_or(part.len())]
        });
        first
            .filter(|name| self.cargo_picture(Some(name)).is_some())
            .collect()
    }

    /// A locomotive from the side, by its name in the catalogue: its bag and its place there.
    pub fn engine_side(&self, locomotive: &str) -> Option<(&str, usize)> {
        let engines = &self.art.as_ref()?.sides.engines;
        let (bag, place) = engines.get(&locomotive.to_ascii_lowercase())?;
        self.has_image(bag, *place).then_some((bag, *place))
    }

    fn has_image(&self, bag: &str, place: usize) -> bool {
        let bags = self.art.as_ref().map(|art| &art.bags);
        let bag = bags.and_then(|bags| bags.get(&bag.to_ascii_lowercase()));
        bag.is_some_and(|bag| bag.screen_size(place).is_some())
    }

    /// The original's painting of a locomotive, by its name in the catalogue.
    pub fn engine_painting(&self, locomotive: &str) -> Option<String> {
        let art = self.art.as_ref()?;
        let (short, id) = art.sides.painted.get(&locomotive.to_ascii_lowercase())?;
        let known = |bag: &String| art.bags.contains_key(&bag.to_ascii_lowercase());
        let own = [
            format!("{short}L_NE.imb"),
            format!("{short}_NE.imb"),
            format!("{id}_NE.imb"),
            // As the one that has none of its own.
            "GenericSteamL_NE.imb".to_string(),
        ];
        own.into_iter().find(known)
    }

    /// The car that a cargo is loaded into in a year, from the side.
    pub fn car_side(&self, cargo: &str, year: i32) -> Option<(&str, usize)> {
        let sides = &self.art.as_ref()?.sides;
        let kind = sides.kinds.get(&plain_name(cargo).to_ascii_lowercase())?;
        let year = u32::try_from(year).ok()?;
        let of_it = |one: &&(String, [u32; 2], Named)| {
            one.0 == *kind && (one.1[0]..=one.1[1]).contains(&year)
        };
        let (_, _, (bag, place)) = sides.cars.iter().find(of_it)?;
        self.has_image(bag, *place).then_some((bag, *place))
    }

    /// The original's painting of a building, by the name of its model; `None` without one.
    pub fn building(&self, model: &str) -> Option<String> {
        let bags = &self.art.as_ref()?.bags;
        let known = |bag: &String| bags.contains_key(&bag.to_ascii_lowercase());
        let own = Some(format!("2D{model}.imb")).filter(known);
        own.or_else(|| Some("2DDefaultBuilding.imb".to_string()).filter(known))
    }

    /// The same where the building has a painting of its own, and not the one for all others.
    pub fn own_building(&self, model: &str) -> Option<String> {
        let own = self.building(model)?;
        own.eq_ignore_ascii_case(&format!("2D{model}.imb"))
            .then_some(own)
    }

    /// Draws an image as high as a place, so wide as it then is, and of that the middle that
    /// the place has room for. `false` as [`Skin::image`].
    pub fn middle_of(
        &self,
        frame: &mut Frame,
        (bag, index): (&str, usize),
        [x, y, w, h]: [i64; 4],
        ratio: f64,
    ) -> bool {
        let whole = ((h as f64 * ratio).round() as i64).max(w);
        let (Ok(wide), Ok(high)) = (u32::try_from(whole), u32::try_from(h)) else {
            return false;
        };
        if w <= 0 || h <= 0 {
            return false;
        }
        let Some(picture) = self.picture(bag, index, wide, high) else {
            return false;
        };
        let part = Picture {
            w: w as u32,
            h: high,
            rgba: (picture.rgba.chunks_exact(whole as usize * 4))
                .flat_map(|row| &row[(whole - w) as usize / 2 * 4..][..w as usize * 4])
                .copied()
                .collect(),
        };
        part.over(frame, x, y, None);
        true
    }

    /// How wide the picture of a cargo stands on a board; 0 where there is none.
    pub fn cargo_width(&self, board: &Board, cargo: Option<&str>) -> i64 {
        let picture = self.cargo_picture(cargo);
        let size = picture.and_then(|(bag, place)| self.size(board, bag, place));
        size.map_or(0, |(w, _)| w)
    }

    /// Draws the picture of a cargo, or that of all cargoes, with its left edge at `x`, in the
    /// middle of a line that begins at `y` and is so high. How wide it is; 0, and nothing is
    /// drawn, where there is none.
    pub fn cargo(
        &self,
        frame: &mut Frame,
        board: &Board,
        cargo: Option<&str>,
        (x, y): (i64, i64),
        line: i64,
    ) -> i64 {
        let Some(picture) = self.cargo_picture(cargo) else {
            return 0;
        };
        let Some((w, h)) = self.size(board, picture.0, picture.1) else {
            return 0;
        };
        match self.image(frame, board, picture, (x, y + (line - h) / 2), None) {
            true => w,
            false => 0,
        }
    }

    /// Draws an image at `(x, y)` that is `more` pixels wider than it is: what lies between two
    /// shares of its width is laid again and again, every other time mirrored so that it joins.
    /// Nothing over the window's row `from` is drawn, where one is given: a body's lower edge
    /// over what stands on it.
    #[allow(clippy::too_many_arguments)]
    pub fn wide(
        &self,
        frame: &mut Frame,
        board: &Board,
        (bag, index): (&str, usize),
        (x, y): (i64, i64),
        more: i64,
        between: [f64; 2],
        from: Option<i64>,
    ) -> bool {
        let (Some((w, h)), Some(art)) = (self.size(board, bag, index), &self.art) else {
            return false;
        };
        let columns = between.map(|share| (share * w as f64).round() as i64);
        let key = ((bag.to_string(), index, w as u32, h as u32), more, columns);
        let found = art.widened.borrow().as_ref().and_then(|(made, picture)| {
            let same = *made == key;
            same.then(|| Rc::clone(picture))
        });
        let wide = match found {
            Some(picture) => picture,
            None => {
                let Some(picture) = self.picture(bag, index, w as u32, h as u32) else {
                    return false;
                };
                let made = Rc::new(picture.widened(more, columns));
                *art.widened.borrow_mut() = Some((key, Rc::clone(&made)));
                made
            }
        };
        let skip = from.map_or(0, |from| (from - y).clamp(0, h));
        wide.over_from(frame, x, y, skip, None);
        true
    }

    /// Forgets what was drawn at the sizes of a window that has another one now.
    pub fn forget_sizes(&self) {
        if let Some(art) = &self.art {
            art.drawn.borrow_mut().clear();
            *art.widened.borrow_mut() = None;
        }
    }

    /// Draws a control at its place: its *Down* image while `down`, else
    /// its image at rest. `false` when it has no art.
    pub fn control(
        &self,
        frame: &mut Frame,
        board: &Board,
        (window, id): (&str, u16),
        rect: [i64; 4],
        down: bool,
    ) -> bool {
        let Some((bag, images)) = self.images(window, id) else {
            return false;
        };
        let index = images.down.filter(|_| down).unwrap_or(images.rest);
        self.image(
            frame,
            board,
            (bag, index),
            (rect[0], rect[1]),
            Some((rect[2], rect[3])),
        )
    }

    /// An image at a size, from the coarsest mip file that still has as
    /// many pixels as asked for.
    fn picture(&self, bag: &str, index: usize, w: u32, h: u32) -> Option<Rc<Picture>> {
        let art = self.art.as_ref()?;
        let key = (bag.to_ascii_lowercase(), index, w, h);
        if let Some(found) = art.drawn.borrow().get(&key) {
            return found.clone();
        }
        let drawn = art.bags.get(&key.0).and_then(|bag| {
            let rect = bag.texture_rect(index)?.map(f64::from);
            if rect[2] <= 0.0 || rect[3] <= 0.0 {
                return None;
            }
            let mut best = None;
            for (step, letter) in ('a'..='h').enumerate() {
                let share = f64::from(1u32 << step);
                if step > 0 && rect[2] / share < f64::from(w) - 0.51 {
                    break;
                }
                let Some(level) = art.level(&format!("{}_{letter}.dds", bag.texture)) else {
                    break;
                };
                // The file's own size says how far it is from the bag's.
                let across = f64::from(level.w) / f64::from(bag.width.max(1));
                let down = f64::from(level.h) / f64::from(bag.height.max(1));
                best = Some((level, [across, down]));
            }
            let (level, [across, down]) = best?;
            let part = [
                rect[0] * across,
                rect[1] * down,
                rect[2] * across,
                rect[3] * down,
            ];
            Some(Rc::new(level.part(part, w, h)))
        });
        art.drawn.borrow_mut().insert(key, drawn.clone());
        drawn
    }

    /// The installation's font of a face for a board, where it has one.
    fn font(&self, board: &Board, face: Face) -> Option<Rc<Font>> {
        let art = self.art.as_ref()?;
        let wide = FONT_WIDTHS
            .into_iter()
            .rev()
            .find(|width| f64::from(*width) <= board.w + 0.5)
            .unwrap_or(FONT_WIDTHS[0]);
        // The largest is made larger with the art.
        let scale = (board.w / ART_WIDTH).max(1.0);
        let key = (face, (f64::from(wide) * scale) as u32);
        if let Some(font) = art.fonts.borrow().get(&key) {
            return font.clone();
        }
        let font = art
            .bags
            .get(&format!("{}_{wide}.imb", face.font()))
            .filter(|bag| {
                bag.images.len() == 256
                    && bag
                        .images
                        .iter()
                        .all(|image| image.kind == ImageKind::ImageWHWithRef)
            })
            .and_then(|bag| {
                Some(Rc::new(Font {
                    texture: art.level(&format!("{}_a.dds", bag.texture))?,
                    bag: bag.clone(),
                    glyphs: RefCell::default(),
                    scale,
                }))
            });
        art.fonts.borrow_mut().insert(key, font.clone());
        font
    }

    /// How wide `words` are, in pixels.
    pub fn width(&self, board: &Board, face: Face, words: &str) -> i64 {
        let words = &*text::spelled(words);
        match self.font(board, face) {
            Some(font) => words
                .chars()
                .map(|letter| font.advance(letter))
                .sum::<f64>()
                .ceil() as i64,
            None => text::width(words, face.dots(board.w)),
        }
    }

    /// The height of a line of a face, in pixels, its leading included.
    pub fn line(&self, board: &Board, face: Face) -> i64 {
        match self.font(board, face) {
            Some(font) => font.height(),
            None => 10 * face.dots(board.w),
        }
    }

    /// Writes `words` with the top of their line at `y`, starting at `x`.
    /// A letter that would pass `limit` is left out.
    #[allow(clippy::too_many_arguments)]
    pub fn write(
        &self,
        frame: &mut Frame,
        board: &Board,
        face: Face,
        words: &str,
        (x, y): (i64, i64),
        ink: Rgb,
        limit: i64,
    ) {
        let words = &*text::spelled(words);
        let Some(font) = self.font(board, face) else {
            let dots = face.dots(board.w);
            text::draw(frame, words, x, y + dots, dots, ink, limit);
            return;
        };
        let mut pen = x as f64;
        for letter in words.chars() {
            let advance = font.advance(letter);
            if (pen + advance).round() as i64 > limit {
                self.cut.borrow_mut().insert(words.to_string());
                break;
            }
            if letter != ' ' {
                if let Some(glyph) = font.glyph(letter) {
                    glyph.over(frame, pen.round() as i64, y, Some(ink));
                }
            }
            pen += advance;
        }
    }

    /// `words` broken at their spaces and line ends into lines no wider
    /// than `room` pixels. A word wider than a line stands alone on its
    /// own.
    pub fn wrap(&self, board: &Board, face: Face, words: &str, room: i64) -> Vec<String> {
        let words = &*text::spelled(words);
        let mut lines = Vec::new();
        for paragraph in words.lines() {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = if line.is_empty() {
                    word.to_string()
                } else {
                    format!("{line} {word}")
                };
                if line.is_empty() || self.width(board, face, &candidate) <= room {
                    line = candidate;
                } else {
                    lines.push(std::mem::replace(&mut line, word.to_string()));
                }
            }
            if !line.is_empty() {
                lines.push(line);
            }
        }
        lines
    }
}

impl Art {
    /// A texture file by its name, decoded once.
    fn level(&self, name: &str) -> Option<Rc<Picture>> {
        let name = name.to_ascii_lowercase();
        if let Some(level) = self.levels.borrow().get(&name) {
            return level.clone();
        }
        let level = self.texture_index.get(&name).and_then(|at| {
            let bytes = {
                let (archive, at) = *at;
                let archive = &self.textures[archive];
                archive.read(&archive.entries()[at]).ok()?
            };
            let (header, rgba) = dds::decode(&bytes)?;
            Some(Rc::new(Picture {
                w: header.width,
                h: header.height,
                rgba,
            }))
        });
        self.levels.borrow_mut().insert(name, level.clone());
        level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_board_is_four_by_three_at_the_bottom_left() {
        let baseline = Board::of(800, 600);
        assert_eq!(baseline.place([0.0, 0.0, 1.0, 1.0]), [0, 0, 800, 600]);
        assert_eq!(baseline.scale(), 0.5);
        let wide = Board::of(1600, 900);
        assert_eq!(wide.place([0.0, 0.0, 1.0, 1.0]), [0, 0, 1200, 900]);
        // The art is not drawn a little larger than it is.
        assert_eq!(Board::of(2560, 1440).w, 1600.0);
        assert_eq!(Board::of(3840, 2160).w, 2400.0);
        let tall = Board::of(800, 1000);
        assert_eq!(tall.place([0.0, 0.0, 1.0, 1.0]), [0, 400, 800, 600]);
    }

    #[test]
    fn a_part_is_the_mean_of_what_it_covers() {
        // Two columns, white and a transparent red: the mean keeps the
        // opaque colour and half the alpha.
        let picture = Picture {
            w: 2,
            h: 1,
            rgba: vec![255, 255, 255, 255, 255, 0, 0, 0],
        };
        let half = picture.part([0.0, 0.0, 2.0, 1.0], 1, 1);
        assert_eq!(half.rgba, [255, 255, 255, 128]);
        assert_eq!(picture.part([0.0, 0.0, 1.0, 1.0], 1, 1).rgba, [255; 4]);
        // What lies outside the picture is clear.
        let beyond = picture.part([1.0, 0.0, 2.0, 1.0], 2, 1);
        assert_eq!(beyond.rgba[3], 0);
        assert_eq!(beyond.rgba[7], 0);
    }

    #[test]
    fn a_picture_over_the_edges_of_a_frame_is_cut_there() {
        let picture = Picture {
            w: 3,
            h: 2,
            rgba: [[9, 9, 9, 255], [200, 100, 0, 128], [7, 7, 7, 0]]
                .repeat(2)
                .concat(),
        };
        for (x, y) in [(0, 0), (-1, -1), (3, 1), (-3, 0), (4, 0), (0, 2), (-9, 9)] {
            let mut frame = Frame::new(4, 2, [10, 20, 30]);
            picture.over(&mut frame, x, y, None);
            for at in 0..8 {
                let (col, row) = (i64::from(at % 4) - x, i64::from(at / 4) - y);
                let there = (0..3).contains(&col) && (0..2).contains(&row);
                let wanted = match (there, col) {
                    (true, 0) => [9, 9, 9],
                    (true, 1) => [105, 60, 15],
                    _ => [10, 20, 30],
                };
                assert_eq!(frame.pixel(at % 4, at / 4), wanted, "{x} {y} {at}");
            }
        }
        let mut frame = Frame::new(4, 2, [10, 20, 30]);
        picture.over_from(&mut frame, 0, 0, 1, Some([255, 0, 0]));
        assert_eq!(frame.pixel(0, 0), [10, 20, 30], "its first row is left out");
        assert_eq!(frame.pixel(0, 1), [9, 0, 0]);
    }

    #[test]
    fn a_wider_picture_keeps_its_ends_and_its_middle_goes_forth_and_back() {
        let shade = |value: u8| [value, value, value, 255];
        let picture = Picture {
            w: 5,
            h: 1,
            rgba: [1, 2, 3, 4, 5].map(shade).concat(),
        };
        let shades = |more| -> Vec<u8> {
            let wide = picture.widened(more, [1, 4]);
            wide.rgba.chunks(4).map(|texel| texel[0]).collect()
        };
        assert_eq!(shades(4), [1, 2, 3, 4, 4, 3, 3, 4, 5]);
        assert_eq!(
            shades(12),
            [1, 2, 3, 4, 4, 3, 2, 2, 3, 4, 4, 3, 2, 2, 3, 4, 5]
        );
        assert_eq!(picture.widened(0, [1, 4]), picture);
    }

    #[test]
    fn without_an_installation_nothing_is_drawn_and_words_still_are() {
        let skin = Skin::plain();
        let board = Board::of(800, 600);
        let mut frame = Frame::new(100, 20, [1, 2, 3]);
        let before = frame.rgba.clone();
        assert!(!skin.control(&mut frame, &board, ("Game", 2011), [0, 0, 39, 39], false));
        assert!(!skin.image(&mut frame, &board, ("GameWindow.imb", 0), (0, 0), None));
        assert_eq!(frame.rgba, before);
        assert_eq!(skin.help("Game", 2011), None);
        skin.write(
            &mut frame,
            &board,
            Face::Body,
            "Track",
            (0, 0),
            [255; 3],
            100,
        );
        assert_ne!(frame.rgba, before, "the plain lettering is drawn");
        assert_eq!(
            skin.wrap(&board, Face::Body, "one two\nthree", 45),
            ["one two", "three"]
        );
        assert!(Skin::load(Path::new("no-such-installation")).is_err());
    }
}
