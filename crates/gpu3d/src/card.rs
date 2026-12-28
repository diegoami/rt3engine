//! The card itself: its finding, what it keeps of a map, and the drawing.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use client_core::scene::{Model, TerrainLayer, Texture, CELL_UNITS, FIXED_PER_UNIT};
use raster2d::palette;
use raster3d::{Camera3, Frame, Rgb, Solid, NEAR};
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, BufferUsages, Device, Queue, RenderPipeline, Sampler,
    TextureFormat, TextureUsages, TextureView,
};

use crate::place;
use crate::{air, daylight, river, shore};
use crate::{Country, Daylight, Lamp, Smoke, Spent, Still, Thing, Which, Worn};

/// The samples of a pixel on a real card, for smooth edges; a program that
/// acts as one takes a single sample.
const SAMPLES: u32 = 4;
const COLOUR: TextureFormat = TextureFormat::Rgba8Unorm;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
/// The bytes of a row that is read back come in multiples of this.
const ROW: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
/// The bytes of the card's two times of a picture.
const TIMES: u64 = 48;
/// The sea's clock begins again after so many seconds: all that moves in it does so in
/// whole parts of them.
const CLOCK: f64 = 720.0;
/// The streaks of the hardest rain, and how far the eye is from the middle where they grow
/// fewer and where there are none, in world units: by eye beside the original.
const DROPS: u32 = 7000;
const RAIN_TO: [f64; 2] = [3500.0, 9000.0];
/// The haze begins so many units off, or so many times as far as the middle.
const HAZE_FROM: f64 = 9000.0;
const HAZE_TIMES: f64 = 2.0;

/// The sides of the sun's picture, and how far it reaches from the middle of the
/// view: so many times the eye's distance, within limits, in world units.
const SHADE_SIDE: u32 = 2048;
const SHADE_TIMES: f64 = 1.6;
const SHADE_REACH: [f64; 2] = [400.0, 5000.0];
/// How much deeper than wide it is: hills lie in it.
const SHADE_DEEP: f64 = 2000.0;

/// Waits for what needs no waiting here: the card answers as it is polled.
fn done<T>(future: impl std::future::Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::yield_now();
    }
}

fn floats(values: impl IntoIterator<Item = f64>) -> Vec<u8> {
    let bytes = values.into_iter().flat_map(|v| (v as f32).to_le_bytes());
    bytes.collect()
}

/// Corners on the card, all of one texture.
struct Batch {
    texture: usize,
    corners: Buffer,
    count: u32,
}

/// Where models stand: the feet of all in one buffer, those of a model after each other.
#[derive(Default)]
struct Feet {
    buffer: Option<Buffer>,
    /// The model, and which of the feet are its.
    models: Vec<(*const Model, std::ops::Range<u32>)>,
}

/// Models in their places, and faces of one colour beside them.
#[derive(Default)]
struct Stood {
    feet: Feet,
    faces: Option<Batch>,
}

/// The ground of a map on the card.
struct Land {
    corners: Buffer,
    threes: Buffer,
    count: u32,
    walls: (Buffer, u32),
    /// The number of the group that these are drawn from.
    earth: usize,
    waves: Option<(Buffer, u32, BindGroup)>,
    streams: Option<(Buffer, u32, BindGroup)>,
    ripple: TextureView,
    clouds: TextureView,
    group: BindGroup,
    /// The same with colours in place of the picture, while a map of them is
    /// shown.
    coloured: Option<BindGroup>,
    grain: TextureView,
    wet: TextureView,
    sky: BindGroup,
    smoke: Option<BindGroup>,
    track: Option<BindGroup>,
    /// How many cells there are to a row and to a column.
    cells: (u32, u32),
    /// The map's picture as it was given.
    picture: Option<(usize, Vec<u8>)>,
}

/// What a picture is drawn into, of one size.
struct Canvas {
    size: (u32, u32),
    colour: wgpu::Texture,
    into: TextureView,
    sampled: Option<TextureView>,
    depth: TextureView,
    back: Buffer,
    row: u32,
}

struct Pipelines {
    sky: RenderPipeline,
    ground: RenderPipeline,
    model: RenderPipeline,
    /// A part of a model that moves, and its shadow.
    part: RenderPipeline,
    part_shade: RenderPipeline,
    tree: RenderPipeline,
    line: RenderPipeline,
    surf: RenderPipeline,
    stream: RenderPipeline,
    smoke: RenderPipeline,
    track: RenderPipeline,
    lamp: RenderPipeline,
    rain: RenderPipeline,
    bolt: RenderPipeline,
    /// What throws a shadow, as the sun sees it.
    shade: RenderPipeline,
}

/// A graphics card with what it has been given of the world.
pub struct Card {
    name: String,
    samples: u32,
    device: Device,
    queue: Queue,
    /// What went wrong on the card, the first of it.
    fault: Arc<Mutex<Option<String>>>,
    pipelines: Pipelines,
    by_texture: BindGroupLayout,
    view: Buffer,
    view_group: BindGroup,
    /// The same without the sun's picture, while that is drawn.
    sun_group: BindGroup,
    shades: TextureView,
    /// A single foot at the origin.
    origin: Buffer,
    /// One white pixel.
    white: TextureView,
    /// Textures by where they are kept, held so that nothing else comes there.
    textures: HashMap<*const Texture, usize>,
    held: Vec<Rc<Texture>>,
    groups: Vec<BindGroup>,
    /// The models by where they are kept, each about its own origin.
    shapes: HashMap<*const Model, (Rc<Model>, Batch)>,
    land: Option<Land>,
    still: Stood,
    /// The track and its bridges.
    laid: Stood,
    moving: Stood,
    trees: Feet,
    parts: Feet,
    smoke: Option<(Buffer, u32)>,
    /// The strips of the track.
    strips: Option<(Buffer, u32)>,
    /// The lamps of what stands and of what moves.
    lamps: [Option<(Buffer, u32)>; 2],
    /// The smoke of what moves.
    trails: Option<(Buffer, u32)>,
    /// The seconds of the smoke's clock.
    blown: f64,
    light: Daylight,
    /// The land is grey and all things dark but for their tints.
    plain: bool,
    lines: Option<(Buffer, u32)>,
    canvas: Option<Canvas>,
    /// The card's own clock, where it has one: its two times, and how many nanoseconds a
    /// step of it is.
    clock: Option<(wgpu::QuerySet, Buffer, f64)>,
    spent: Spent,
}

/// The better card first: one of its own, one in the processor, and then what
/// cannot be told.
fn rank(info: &wgpu::AdapterInfo) -> (u32, u32) {
    let kind = match info.device_type {
        wgpu::DeviceType::DiscreteGpu => 0,
        wgpu::DeviceType::IntegratedGpu => 1,
        wgpu::DeviceType::VirtualGpu => 2,
        wgpu::DeviceType::Other => 3,
        wgpu::DeviceType::Cpu => 4,
    };
    // Windows has its own way to every card, others have Vulkan.
    let way = match (info.backend, cfg!(windows)) {
        (wgpu::Backend::Dx12, true) | (wgpu::Backend::Vulkan, false) => 0,
        (wgpu::Backend::Vulkan, true) => 1,
        _ => 2,
    };
    (kind, way)
}

impl Card {
    /// The best card of the computer, or why there is none to draw with.
    pub fn find(which: Which) -> Result<Card, String> {
        Card::find_with(which, None)
    }

    /// The same with so many samples a pixel, 1 or 4, in place of what suits the
    /// card. For tests.
    #[doc(hidden)]
    pub fn find_with(which: Which, samples: Option<u32>) -> Result<Card, String> {
        let instance = wgpu::Instance::default();
        let mut cards = done(instance.enumerate_adapters(wgpu::Backends::all()));
        cards.sort_by_key(|card| rank(&card.get_info()));
        let mut reason = "no graphics card was found".to_string();
        for card in cards {
            let info = card.get_info();
            let name = format!("{} ({:?})", info.name.trim(), info.backend);
            if which == Which::Real && info.device_type == wgpu::DeviceType::Cpu {
                reason = format!("there is no graphics card, only a program for one: {name}");
                break;
            }
            match Card::open(&card, name.clone(), samples) {
                Ok(card) => return Ok(card),
                Err(error) => reason = format!("{name} cannot be used: {error}"),
            }
        }
        Err(reason)
    }

    fn open(adapter: &wgpu::Adapter, name: String, samples: Option<u32>) -> Result<Card, String> {
        let limits = wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits());
        let mut clock = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        if !clock.is_empty() {
            clock |= adapter.features() & wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES;
        }
        let wanted = wgpu::DeviceDescriptor {
            required_features: clock,
            required_limits: limits,
            ..Default::default()
        };
        let (device, queue) =
            done(adapter.request_device(&wanted)).map_err(|error| error.to_string())?;
        let fault = Arc::new(Mutex::new(None));
        let note = |fault: &Arc<Mutex<Option<String>>>, text: String| {
            if let Ok(mut fault) = fault.lock() {
                fault.get_or_insert(text);
            }
        };
        let kept = Arc::clone(&fault);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            note(&kept, error.to_string());
        }));
        let kept = Arc::clone(&fault);
        device.set_device_lost_callback(move |_, text| {
            note(&kept, format!("the card is lost: {text}"));
        });
        let samples = samples.unwrap_or(match adapter.get_info().device_type {
            wgpu::DeviceType::Cpu => 1,
            _ => SAMPLES,
        });
        let ([per_view, per_sun], by_texture) = layouts(&device);
        let pipelines = pipelines(&device, [&per_view, &per_sun, &by_texture], samples);
        let view = buffer(&device, 288, BufferUsages::UNIFORM);
        let shades = shades(&device);
        let shaded = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::GreaterEqual),
            ..Default::default()
        });
        let samplers = [wgpu::AddressMode::Repeat, wgpu::AddressMode::ClampToEdge]
            .map(|mode| sampler(&device, mode));
        let both = [
            view.as_entire_binding(),
            wgpu::BindingResource::Sampler(&samplers[0]),
            wgpu::BindingResource::Sampler(&samplers[1]),
            wgpu::BindingResource::TextureView(&shades),
            wgpu::BindingResource::Sampler(&shaded),
        ];
        let group = |layout, resources: &[wgpu::BindingResource]| {
            let entries: Vec<wgpu::BindGroupEntry> = (0..)
                .zip(resources)
                .map(|(binding, resource)| wgpu::BindGroupEntry {
                    binding,
                    resource: resource.clone(),
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout,
                entries: &entries,
            })
        };
        let (view_group, sun_group) = (group(&per_view, &both), group(&per_sun, &both[..3]));
        let origin = filled(
            &device,
            &queue,
            &place::foot([0.0; 3], [0.0, 1.0], false, None),
            BufferUsages::VERTEX,
        );
        let white = picture(&device, &queue, COLOUR, (1, 1), &[&[255; 4]]);
        let count = match clock.contains(wgpu::Features::TIMESTAMP_QUERY_INSIDE_PASSES) {
            true => 6,
            false => 4,
        };
        let clock = (!clock.is_empty()).then(|| {
            let times = device.create_query_set(&wgpu::QuerySetDescriptor {
                label: None,
                ty: wgpu::QueryType::Timestamp,
                count,
            });
            let kept = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: TIMES,
                usage: BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });
            (times, kept, f64::from(queue.get_timestamp_period()))
        });
        let mut card = Card {
            name,
            samples,
            device,
            queue,
            fault,
            pipelines,
            by_texture,
            view,
            view_group,
            sun_group,
            shades,
            origin,
            white,
            textures: HashMap::new(),
            held: Vec::new(),
            groups: Vec::new(),
            shapes: HashMap::new(),
            land: None,
            still: Stood::default(),
            laid: Stood::default(),
            moving: Stood::default(),
            trees: Feet::default(),
            parts: Feet::default(),
            lines: None,
            smoke: None,
            trails: None,
            strips: None,
            lamps: [None, None],
            blown: 0.0,
            light: daylight::PLAIN,
            plain: false,
            canvas: None,
            clock,
            spent: Spent::default(),
        };
        let plain = card.group([&card.white; 5]);
        card.groups.push(plain);
        card.sound()?;
        Ok(card)
    }

    /// The card's name and the way to it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where the time of the last picture went.
    pub fn spent(&self) -> Spent {
        self.spent
    }

    /// Loses the card, as a driver that is changed under the game does. For
    /// tests.
    #[doc(hidden)]
    pub fn lose(&self) {
        self.device.destroy();
    }

    /// Whether nothing has gone wrong on the card so far.
    fn sound(&self) -> Result<(), String> {
        match self.fault.lock() {
            Ok(fault) => fault.clone().map_or(Ok(()), Err),
            Err(_) => Err("the card's answers are lost".to_string()),
        }
    }

    fn group(&self, views: [&TextureView; 5]) -> BindGroup {
        let entries: Vec<wgpu::BindGroupEntry> = (0..)
            .zip(views)
            .map(|(binding, view)| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            })
            .collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.by_texture,
            entries: &entries,
        })
    }

    /// A texture with all its smaller images, made where they are missing.
    fn texture(&self, texture: &Texture) -> TextureView {
        let side = texture.levels[0].side;
        let images = texture.levels.iter().map(|level| level.rgba.clone());
        self.whole(side, images.collect())
    }

    fn whole(&self, side: u32, mut images: Vec<Vec<u8>>) -> TextureView {
        while side >> (images.len() - 1) > 1 {
            let last = images.len() - 1;
            let smaller = half(&images[last], (side >> last) as usize);
            images.push(smaller);
        }
        let images: Vec<&[u8]> = images.iter().map(Vec::as_slice).collect();
        picture(&self.device, &self.queue, COLOUR, (side, side), &images)
    }

    /// The ground of another map: all that was given before is gone.
    pub fn country(&mut self, terrain: &TerrainLayer, of: &Country) -> Result<(), String> {
        self.land = None;
        (self.still, self.laid) = (Stood::default(), Stood::default());
        self.moving = Stood::default();
        (self.trees, self.parts) = (Feet::default(), Feet::default());
        (self.lines, self.smoke, self.trails) = (None, None, None);
        self.strips = None;
        self.lamps = [None, None];
        let (rows, cols) = (terrain.rows, terrain.cols);
        if rows < 2
            || cols < 2
            || terrain.heights.len() != rows * cols
            || terrain.water.len() != rows * cols
        {
            return Ok(());
        }
        let (corners, threes, walls) = place::ground(terrain, of.earth.is_some());
        let painted = (of.picture.as_ref())
            .filter(|(side, rgba)| side.is_power_of_two() && rgba.len() == side * side * 4);
        let land = match painted {
            Some((side, rgba)) => self.whole(*side as u32, vec![rgba.clone()]),
            None => {
                let [red, green, blue] = palette::LAND;
                self.whole(1, vec![vec![red, green, blue, 255]])
            }
        };
        let grain = match &of.grain {
            Some(grain) => self.texture(grain),
            None => self.whole(1, vec![vec![128, 128, 128, 255]]),
        };
        let clouds = match &of.clouds {
            Some(clouds) => self.texture(clouds),
            None => self.whole(1, vec![vec![0; 4]]),
        };
        let ripple = match &of.ripple {
            Some(ripple) => self.texture(ripple),
            None => self.whole(1, vec![vec![128, 128, 128, 255]]),
        };
        let rivers = river::on_land(terrain, &of.rivers);
        let laid = |art: &Option<Rc<Texture>>, corners: &dyn Fn() -> Vec<f64>| {
            let art = art.as_ref()?;
            let bytes = floats(corners());
            let count = (bytes.len() / 28) as u32;
            let seen = self.texture(art);
            let group = self.group([&seen, &self.white, &self.white, &self.white, &self.white]);
            (count > 0).then(|| (self.filled(&bytes, BufferUsages::VERTEX), count, group))
        };
        let sheet = |sheet: &Rc<Texture>| {
            let seen = self.texture(sheet);
            self.group([&seen, &self.white, &self.white, &self.white, &self.white])
        };
        let (smoke, track) = (of.smoke.as_ref().map(sheet), of.track.as_ref().map(sheet));
        let waves = laid(&of.surf, &|| shore::waves(terrain, &rivers, &of.calm));
        let streams = laid(&of.stream, &|| river::ribbons(terrain, &rivers));
        let cells = (cols as u32 - 1, rows as u32 - 1);
        let wet = place::water(terrain, &rivers);
        let format = TextureFormat::Rg8Unorm;
        let wet = picture(&self.device, &self.queue, format, cells, &[&wet]);
        let threes_bytes: Vec<u8> = threes.iter().flat_map(|at| at.to_le_bytes()).collect();
        let earth = of.earth.clone().map_or(0, |earth| self.group_of(earth));
        self.land = Some(Land {
            earth,
            corners: self.filled(&corners.bytes, BufferUsages::VERTEX),
            threes: self.filled(&threes_bytes, BufferUsages::INDEX),
            count: threes.len() as u32,
            walls: (
                self.filled(&walls.bytes, BufferUsages::VERTEX),
                walls.count(),
            ),
            group: self.group([&land, &grain, &wet, &ripple, &clouds]),
            sky: self.group([&clouds, &self.white, &self.white, &self.white, &self.white]),
            waves,
            streams,
            smoke,
            track,
            ripple,
            clouds,
            coloured: None,
            grain,
            wet,
            cells,
            picture: painted.cloned(),
        });
        self.sound()
    }

    /// Wears the earth of the map's picture at these places alone.
    pub fn wear(&mut self, worn: &[Worn]) -> Result<(), String> {
        let Some(land) = &self.land else {
            return Ok(());
        };
        let Some((side, rgba)) = &land.picture else {
            return Ok(());
        };
        let sides = [land.cells.0, land.cells.1].map(|count| f64::from(count) * CELL_UNITS as f64);
        let seen = self.whole(*side as u32, vec![air::wear(*side, rgba, sides, worn)]);
        let group = self.group([&seen, &land.grain, &land.wet, &land.ripple, &land.clouds]);
        if let Some(land) = &mut self.land {
            land.group = group;
        }
        self.sound()
    }

    /// The ground after some of its corners have another height; the terrain is that which
    /// the card has, but for them.
    pub fn raise(&mut self, terrain: &TerrainLayer, corners: &[usize]) -> Result<(), String> {
        let Some(land) = &self.land else {
            return Ok(());
        };
        let (rows, cols) = (terrain.rows, terrain.cols);
        if land.cells != (cols as u32 - 1, rows as u32 - 1) {
            return Ok(());
        }
        // Those beside it are lit by it.
        let beside = |at: usize, all: usize| at.saturating_sub(1)..(at + 2).min(all);
        let near = corners.iter().flat_map(|at| {
            let (row, col) = (at / cols, at % cols);
            beside(row, rows).flat_map(move |row| beside(col, cols).map(move |col| (row, col)))
        });
        let near: std::collections::BTreeSet<_> = near.collect();
        for (row, col) in near {
            let mut one = place::Corners::default();
            place::corner(&mut one, terrain, row, col);
            let at = (row * cols + col) as u64 * place::CORNER_BYTES;
            self.queue.write_buffer(&land.corners, at, &one.bytes);
        }
        self.sound()
    }

    /// Colours the ground in place of its picture, or gives it back: a colour for
    /// each cell at the vertex it begins at, as the scene's `tints` are. None
    /// are the picture again, and so are too few.
    pub fn colour(&mut self, tints: &[Rgb]) -> Result<(), String> {
        let Some(land) = &self.land else {
            return Ok(());
        };
        let (wide, high) = land.cells;
        let whole = tints.len() == (wide as usize + 1) * (high as usize + 1);
        let coloured = whole.then(|| {
            // The north row first, as the picture.
            let rows = tints.chunks(wide as usize + 1).take(high as usize).rev();
            let cells = rows.flat_map(|row| &row[..wide as usize]);
            let rgba: Vec<u8> = cells.flat_map(|[r, g, b]| [*r, *g, *b, 255]).collect();
            let seen = picture(&self.device, &self.queue, COLOUR, land.cells, &[&rgba]);
            self.group([&seen, &land.grain, &land.wet, &land.ripple, &land.clouds])
        });
        if let Some(land) = &mut self.land {
            land.coloured = coloured;
        }
        self.sound()
    }

    fn filled(&self, bytes: &[u8], usage: BufferUsages) -> Buffer {
        filled(&self.device, &self.queue, bytes, usage)
    }

    /// Puts feet on the card, each of so many bytes, into `old` where there is room.
    fn feet(&self, by_model: Vec<(*const Model, Vec<u8>)>, each: u64, old: Option<Buffer>) -> Feet {
        let mut bytes = Vec::new();
        let mut models = Vec::new();
        let number = |bytes: &Vec<u8>| (bytes.len() as u64 / each) as u32;
        for (model, feet) in by_model {
            let from = number(&bytes);
            bytes.extend(feet);
            models.push((model, from..number(&bytes)));
        }
        let fits = |buffer: &Buffer| buffer.size() >= bytes.len() as u64;
        let buffer = match old.filter(fits) {
            Some(buffer) => {
                self.queue.write_buffer(&buffer, 0, &bytes);
                buffer
            }
            // With room for some more: trains come and go.
            None => {
                let room = (bytes.len() as u64 * 3 / 2).max(each);
                let made = buffer(&self.device, room.next_multiple_of(4), BufferUsages::VERTEX);
                self.queue.write_buffer(&made, 0, &bytes);
                made
            }
        };
        Feet {
            buffer: Some(buffer),
            models,
        }
    }

    /// Has a model on the card, about its own origin.
    fn shape(&mut self, model: &Rc<Model>) -> *const Model {
        let key = Rc::as_ptr(model);
        if !self.shapes.contains_key(&key) {
            let corners = place::shape(model);
            let batch = Batch {
                texture: self.group_of(Rc::clone(&model.texture)),
                corners: self.filled(&corners.bytes, BufferUsages::VERTEX),
                count: corners.count(),
            };
            self.shapes.insert(key, (Rc::clone(model), batch));
        }
        key
    }

    fn stood(&mut self, things: &[Thing], solids: &[Solid], old: Stood) -> Stood {
        let mut by_model: Vec<(*const Model, Vec<u8>)> = Vec::new();
        let mut known: HashMap<*const Model, usize> = HashMap::new();
        for thing in things {
            let key = self.shape(&thing.model);
            let at = *known.entry(key).or_insert_with(|| {
                by_model.push((key, Vec::new()));
                by_model.len() - 1
            });
            let foot = place::foot(thing.at, thing.along, thing.sieve, thing.tint);
            by_model[at].1.extend_from_slice(&foot);
        }
        let faces = place::faces(solids);
        Stood {
            feet: self.feet(by_model, place::FOOT_BYTES, old.feet.buffer),
            faces: (faces.count() > 0).then(|| Batch {
                texture: 0,
                corners: self.filled(&faces.bytes, BufferUsages::VERTEX),
                count: faces.count(),
            }),
        }
    }

    /// The number of a texture's group, which it is given on first use.
    fn group_of(&mut self, texture: Rc<Texture>) -> usize {
        let key = Rc::as_ptr(&texture);
        if let Some(found) = self.textures.get(&key) {
            return *found;
        }
        let seen = self.texture(&texture);
        let group = self.group([&seen, &self.white, &self.white, &self.white, &self.white]);
        self.groups.push(group);
        self.held.push(texture);
        self.textures.insert(key, self.groups.len() - 1);
        self.groups.len() - 1
    }

    /// The track from now on: the models that stand for its bridges, and the faces beside
    /// them. It is apart from what stands, for it changes with each picture while a line is
    /// drawn or grows.
    pub fn lay(&mut self, things: &[Thing], solids: &[Solid]) -> Result<(), String> {
        self.laid = self.stood(things, solids, Stood::default());
        self.sound()
    }

    /// The strips of the track from now on, drawn with the map's own sheet for them.
    pub fn rail(&mut self, strips: &[raster3d::Strip]) -> Result<(), String> {
        self.strips = self.kept(place::strips(strips).bytes, place::CORNER_BYTES);
        self.sound()
    }

    /// What moves from now on.
    pub fn set_moving(&mut self, things: &[Thing], solids: &[Solid]) -> Result<(), String> {
        let old = std::mem::take(&mut self.moving);
        self.moving = self.stood(things, solids, old);
        self.sound()
    }

    /// The parts of what stands still that move, as they are from now on.
    pub fn work(&mut self, parts: &[crate::Part]) -> Result<(), String> {
        let mut by_model: Vec<(*const Model, Vec<u8>)> = Vec::new();
        for part in parts {
            let key = self.shape(&part.thing.model);
            let bytes = place::part(part);
            match by_model.iter_mut().find(|(model, _)| *model == key) {
                Some((_, feet)) => feet.extend(bytes),
                None => by_model.push((key, bytes)),
            }
        }
        let old = self.parts.buffer.take();
        self.parts = self.feet(by_model, place::PART_BYTES, old);
        self.sound()
    }

    /// What else stands still from now on.
    pub fn stand(&mut self, still: &Still) -> Result<(), String> {
        self.still = self.stood(still.things, still.solids, Stood::default());
        let mut feet: Vec<Vec<u8>> = vec![Vec::new(); still.kinds.len()];
        for tree in still.trees {
            if let Some(feet) = feet.get_mut(usize::from(tree.model)) {
                let at = tree.foot.map(|at| at as f64 / FIXED_PER_UNIT as f64);
                feet.extend_from_slice(&place::foot(at, [0.0, 1.0], false, None));
            }
        }
        let kinds = still.kinds.iter().zip(feet);
        let by_model = kinds
            .filter(|(_, feet)| !feet.is_empty())
            .filter_map(|(kind, feet)| Some((self.shape(kind.as_ref()?), feet)))
            .collect();
        self.trees = self.feet(by_model, place::FOOT_BYTES, None);
        let lines = still.lines.iter().flat_map(|line| {
            let [red, green, blue] = line.colour.map(|part| f64::from(part) / 255.0);
            let share = f64::from(line.share) / 256.0;
            line.ends
                .into_iter()
                .flat_map(move |([x, z], height)| [x, height, z, red, green, blue, share])
        });
        let lines = self.kept(floats(lines), 28);
        let smoke = self.kept(floats(air::smokes(still.smoke)), air::SMOKE_BYTES);
        self.lamps[0] = self.kept(floats(air::lamps(still.lamps)), air::LAMP_BYTES);
        (self.lines, self.smoke) = (lines, smoke);
        self.sound()
    }

    fn kept(&self, bytes: Vec<u8>, each: u64) -> Option<(Buffer, u32)> {
        let count = (bytes.len() as u64 / each) as u32;
        (count > 0).then(|| (self.filled(&bytes, BufferUsages::VERTEX), count))
    }

    /// The smoke and the lamps of what moves from now on.
    pub fn trail(&mut self, smoke: &[Smoke], lamps: &[Lamp]) -> Result<(), String> {
        self.lamps[1] = self.kept(floats(air::lamps(lamps)), air::LAMP_BYTES);
        self.trails = self.kept(floats(air::smokes(smoke)), air::SMOKE_BYTES);
        self.sound()
    }

    /// Lets the smoke be as it is at these seconds of any clock. It has one of its own, for
    /// it stands still where the sea does not.
    pub fn blow(&mut self, seconds: f64) {
        self.blown = seconds;
    }

    /// Draws the world plainly from now on, or as it is: grey land under a black sky, and all
    /// things dark but for their tints, as the original's overviews have it.
    pub fn plainly(&mut self, plain: bool) {
        self.plain = plain;
    }

    /// The light from now on.
    pub fn lit(&mut self, light: Daylight) {
        self.light = light;
    }

    /// The world as `camera` sees it, with what moves in it. The camera has a
    /// lens ([`Camera3::with_lens`]). The sea is as it is at `seconds` of any clock.
    pub fn draw(&mut self, camera: &Camera3, seconds: f64) -> Result<Frame, String> {
        let began = Instant::now();
        let seen = camera.sighted().ok_or("the camera has no lens")?;
        let size = (camera.width(), camera.height());
        let most = self.device.limits().max_texture_dimension_2d;
        if size.0.max(size.1) > most {
            return Err(format!("the card draws no more than {most} pixels a side"));
        }
        if self
            .canvas
            .as_ref()
            .is_none_or(|canvas| canvas.size != size)
        {
            self.canvas = Some(self.canvas(size));
        }
        let land = self.land.as_ref();
        let (wide, high) = land.map_or((1, 1), |land| land.cells);
        let sides = [wide, high].map(|count| f64::from(count) * CELL_UNITS as f64);
        let streams = land.is_some_and(|land| land.streams.is_some() && land.coloured.is_none());
        let painted = land.is_some_and(|land| land.picture.is_some() && land.coloured.is_none());
        // A map of colours is seen in a plain light at any hour.
        let light = match self.coloured() || self.plain {
            true => daylight::PLAIN,
            false => self.light,
        };
        let long = light.sun.iter().map(|part| part * part).sum::<f64>().sqrt();
        let axes = (0..3).flat_map(|axis| {
            let [right, up, forward] = [seen.right, seen.up, seen.forward];
            [right[axis], up[axis], forward[axis], 0.0]
        });
        let half = |side: u32| f64::from(side) / 2.0;
        let away = seen.focal / camera.scale();
        let view = axes
            .chain([0.0, 0.0, 0.0, 1.0])
            .chain([
                seen.eye[0],
                seen.eye[1],
                seen.eye[2],
                self.blown.rem_euclid(CLOCK),
            ])
            .chain([
                seen.focal / half(size.0),
                seen.focal / half(size.1),
                NEAR,
                HAZE_FROM.max(away * HAZE_TIMES),
            ])
            .chain(light.sun.map(|part| part / long))
            .chain([seconds.rem_euclid(CLOCK)])
            .chain([
                sides[0],
                sides[1],
                f64::from(u8::from(painted)),
                f64::from(u8::from(streams)),
            ])
            .chain(shade(&seen, away, light.sun))
            .chain(light.numbers())
            .chain([
                light.sunshine,
                light.rain,
                match (self.coloured(), self.plain) {
                    (true, _) => 2.0,
                    (false, plain) => f64::from(u8::from(plain)),
                },
                0.0,
            ]);
        // Far out the eye is over the clouds.
        let near = 1.0 - ((away - RAIN_TO[0]) / (RAIN_TO[1] - RAIN_TO[0])).clamp(0.0, 1.0);
        let drops = (light.rain * near * f64::from(DROPS)) as u32;
        let flash = flash(seconds).filter(|_| light.rain * near > 0.9);
        self.queue.write_buffer(&self.view, 0, &floats(view));
        let canvas = self.canvas.as_ref().ok_or("no canvas")?;
        let mut work = self.device.create_command_encoder(&Default::default());
        self.shade_pass(&mut work);
        self.pass(&mut work, canvas, drops, flash);
        let extent = wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        };
        work.copy_texture_to_buffer(
            canvas.colour.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &canvas.back,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(canvas.row),
                    rows_per_image: None,
                },
            },
            extent,
        );
        if let Some((times, kept, _)) = &self.clock {
            work.resolve_query_set(times, 0..times.count(), kept, 0);
            let after = u64::from(canvas.row) * u64::from(size.1);
            let long = u64::from(times.count()) * 8;
            work.copy_buffer_to_buffer(kept, 0, &canvas.back, after, long);
        }
        self.queue.submit([work.finish()]);
        let told = began.elapsed();
        let frame = self.read(canvas).map(|(frame, spent)| {
            self.spent = Spent { told, ..spent };
            frame
        });
        // What went wrong says more than that nothing came back.
        self.sound()?;
        frame
    }

    /// Has the card write down when a pass begins and ends: the shadows' in the first two
    /// places, the picture's in the next two.
    fn at_time(&self, begin: u32) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        let (times, ..) = self.clock.as_ref()?;
        Some(wgpu::RenderPassTimestampWrites {
            query_set: times,
            beginning_of_pass_write_index: Some(begin),
            end_of_pass_write_index: Some(begin + 1),
        })
    }

    /// Draws what throws a shadow as the sun sees it: the models and the trees.
    /// Track lies on the ground, and has none.
    fn shade_pass(&self, work: &mut wgpu::CommandEncoder) {
        let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.shades,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self.at_time(0),
            ..Default::default()
        });
        // Where nothing asks for shadows there is nothing to draw.
        let dark = self.light.shadows * self.light.sunshine == 0.0 && !self.coloured();
        if dark || self.plain {
            return;
        }
        pass.set_bind_group(0, &self.sun_group, &[]);
        pass.set_pipeline(&self.pipelines.shade);
        // Track lies on the ground: of what is laid the bridges alone throw a shadow.
        for stood in [&self.still, &self.moving] {
            self.faces(&mut pass, stood);
        }
        for stood in [&self.still, &self.laid, &self.moving] {
            self.models(&mut pass, &stood.feet);
        }
        self.models(&mut pass, &self.trees);
        pass.set_pipeline(&self.pipelines.part_shade);
        self.models(&mut pass, &self.parts);
    }

    /// Whether the ground has a map's colours, which are seen in a plain light at any hour.
    fn coloured(&self) -> bool {
        self.land
            .as_ref()
            .is_some_and(|land| land.coloured.is_some())
    }

    /// Draws faces that are in their place already, with what is set.
    fn faces(&self, pass: &mut wgpu::RenderPass, stood: &Stood) {
        if let Some(faces) = &stood.faces {
            pass.set_bind_group(1, &self.groups[faces.texture], &[]);
            pass.set_vertex_buffer(0, faces.corners.slice(..));
            pass.set_vertex_buffer(1, self.origin.slice(..));
            pass.draw(0..faces.count, 0..1);
        }
    }

    /// Draws models on their feet, with what is set.
    fn models(&self, pass: &mut wgpu::RenderPass, feet: &Feet) {
        let Some(buffer) = feet.buffer.as_ref().filter(|_| !feet.models.is_empty()) else {
            return;
        };
        pass.set_vertex_buffer(1, buffer.slice(..));
        for (model, which) in &feet.models {
            let (_, shape) = &self.shapes[model];
            pass.set_bind_group(1, &self.groups[shape.texture], &[]);
            pass.set_vertex_buffer(0, shape.corners.slice(..));
            pass.draw(0..shape.count, which.clone());
        }
    }

    fn pass(
        &self,
        work: &mut wgpu::CommandEncoder,
        canvas: &Canvas,
        drops: u32,
        flash: Option<u32>,
    ) {
        let many = canvas.sampled.as_ref();
        let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: many.unwrap_or(&canvas.into),
                depth_slice: None,
                resolve_target: many.map(|_| &canvas.into),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &canvas.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self.at_time(2),
            ..Default::default()
        });
        let all = &self.pipelines;
        pass.set_bind_group(0, &self.view_group, &[]);
        let sky = self.land.as_ref().map_or(&self.groups[0], |land| &land.sky);
        pass.set_bind_group(1, sky, &[]);
        pass.set_pipeline(&all.sky);
        pass.draw(0..3, 0..1);
        pass.set_vertex_buffer(1, self.origin.slice(..));
        if let Some(land) = &self.land {
            pass.set_pipeline(&all.ground);
            pass.set_bind_group(1, land.coloured.as_ref().unwrap_or(&land.group), &[]);
            pass.set_vertex_buffer(0, land.corners.slice(..));
            pass.set_index_buffer(land.threes.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..land.count, 0, 0..1);
            pass.set_pipeline(&all.model);
            pass.set_bind_group(1, &self.groups[land.earth], &[]);
            pass.set_vertex_buffer(0, land.walls.0.slice(..));
            pass.draw(0..land.walls.1, 0..1);
        }
        // A map of colours has neither waves nor streams.
        let natural = self.land.as_ref().filter(|land| land.coloured.is_none());
        if let Some(land) = natural {
            for (what, pipeline) in [(&land.streams, &all.stream), (&land.waves, &all.surf)] {
                let still = self.plain && std::ptr::eq(what, &land.waves);
                if let Some((corners, count, group)) = what.as_ref().filter(|_| !still) {
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(1, group, &[]);
                    pass.set_vertex_buffer(0, corners.slice(..));
                    pass.draw(0..*count, 0..1);
                }
            }
        }
        let sheet = self.land.as_ref().and_then(|land| land.track.as_ref());
        if let Some(((strips, count), sheet)) = self.strips.as_ref().zip(sheet) {
            pass.set_pipeline(&all.track);
            pass.set_bind_group(1, sheet, &[]);
            pass.set_vertex_buffer(0, strips.slice(..));
            pass.draw(0..*count, 0..1);
        }
        pass.set_pipeline(&all.model);
        for stood in [&self.still, &self.laid, &self.moving] {
            self.faces(&mut pass, stood);
            self.models(&mut pass, &stood.feet);
        }
        pass.set_pipeline(&all.part);
        self.models(&mut pass, &self.parts);
        // When the trees begin and end, on a card that can say so within a pass.
        let within = self.clock.as_ref().filter(|(times, ..)| times.count() == 6);
        if let Some((times, ..)) = within {
            pass.write_timestamp(times, 4);
        }
        pass.set_pipeline(&all.tree);
        self.models(&mut pass, &self.trees);
        if let Some((times, ..)) = within {
            pass.write_timestamp(times, 5);
        }
        if let Some((lines, count)) = &self.lines {
            pass.set_pipeline(&all.line);
            pass.set_vertex_buffer(0, lines.slice(..));
            pass.draw(0..*count, 0..1);
        }
        // Nor has a plain world weather, smoke and lamps.
        let natural = natural.filter(|_| !self.plain);
        let sheet = natural.and_then(|land| land.smoke.as_ref());
        for ((smoke, count), sheet) in [&self.smoke, &self.trails]
            .into_iter()
            .filter_map(|smoke| smoke.as_ref().zip(sheet))
        {
            pass.set_pipeline(&all.smoke);
            pass.set_bind_group(1, sheet, &[]);
            pass.set_vertex_buffer(0, smoke.slice(..));
            pass.draw(0..6 * air::PUFFS, 0..*count);
        }
        if natural.is_some() && self.light.lamps > 0.0 {
            pass.set_pipeline(&all.lamp);
            pass.set_bind_group(1, &self.groups[0], &[]);
            for (lamps, count) in self.lamps.iter().flatten() {
                pass.set_vertex_buffer(0, lamps.slice(..));
                pass.draw(0..6, 0..*count);
            }
        }
        if let Some(nth) = flash.filter(|_| natural.is_some()) {
            pass.set_pipeline(&all.bolt);
            pass.set_bind_group(1, &self.groups[0], &[]);
            pass.draw(0..180, nth..nth + 1);
        }
        if natural.is_some() && drops > 0 {
            pass.set_pipeline(&all.rain);
            pass.set_bind_group(1, &self.groups[0], &[]);
            pass.draw(0..6, 0..drops);
        }
    }

    fn read(&self, canvas: &Canvas) -> Result<(Frame, Spent), String> {
        let began = Instant::now();
        let (width, height) = canvas.size;
        let answer = Arc::new(Mutex::new(None));
        let kept = Arc::clone(&answer);
        let whole = canvas.back.slice(..);
        whole.map_async(wgpu::MapMode::Read, move |result| {
            if let Ok(mut answer) = kept.lock() {
                *answer = Some(result);
            }
        });
        let waited = self.device.poll(wgpu::PollType::wait_indefinitely());
        waited.map_err(|error| error.to_string())?;
        let result = answer.lock().map_err(|_| "no answer")?.take();
        (result.ok_or("no answer from the card")?).map_err(|error| error.to_string())?;
        let waited = began.elapsed();
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        let (mut card, mut shadows, mut trees) = (None, None, None);
        {
            let seen = whole
                .get_mapped_range()
                .map_err(|error| error.to_string())?;
            for row in seen.chunks(canvas.row as usize).take(height as usize) {
                rgba.extend_from_slice(&row[..width as usize * 4]);
            }
            if let Some((times, _, step)) = &self.clock {
                let count = times.count() as usize;
                let after = canvas.row as usize * height as usize;
                let times = &seen[after..].as_chunks::<8>().0[..count];
                let between = |from: usize, to: usize| {
                    let [from, to] = [times.get(from)?, times.get(to)?];
                    let steps = u64::from_le_bytes(*to).saturating_sub(u64::from_le_bytes(*from));
                    Some(Duration::from_nanos((steps as f64 * step) as u64))
                };
                (card, shadows, trees) = (between(0, 3), between(0, 1), between(4, 5));
            }
        }
        canvas.back.unmap();
        let frame = Frame {
            width,
            height,
            rgba,
        };
        let spent = Spent {
            told: Duration::ZERO,
            waited,
            card,
            shadows,
            trees,
            copied: began.elapsed() - waited,
        };
        Ok((frame, spent))
    }

    fn canvas(&self, size: (u32, u32)) -> Canvas {
        let sheet = |format, samples, usage| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let drawn = TextureUsages::RENDER_ATTACHMENT;
        let colour = sheet(COLOUR, 1, drawn | TextureUsages::COPY_SRC);
        let sampled = (self.samples > 1).then(|| sheet(COLOUR, self.samples, drawn));
        let row = (size.0 * 4).div_ceil(ROW) * ROW;
        Canvas {
            size,
            into: colour.create_view(&Default::default()),
            colour,
            sampled: sampled.map(|sheet| sheet.create_view(&Default::default())),
            depth: sheet(DEPTH, self.samples, drawn).create_view(&Default::default()),
            back: self.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: u64::from(row) * u64::from(size.1) + TIMES,
                usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
            row,
        }
    }
}

/// The sun's picture for a view that looks from so far off, as the shader wants
/// it: 24 numbers.
/// The lightning at these seconds, by its number: a flash in every nine seconds or so, each
/// for a third of one. It lights nothing, and nothing flickers.
fn flash(seconds: f64) -> Option<u32> {
    const EACH: f64 = 9.0;
    let nth = (seconds.max(0.0) / EACH).floor();
    // Not one like the other: later in some, and in one of three none.
    let odd = (nth * 0.618_034).fract();
    let within = seconds.max(0.0) - nth * EACH - odd * 8.0;
    ((0.0..0.33).contains(&within) && odd < 0.67).then_some(nth as u32 % 4096)
}

/// The lightning at these seconds, by its number, and how far off it stands. It is drawn in
/// the hardest rain alone.
pub fn bolt(seconds: f64) -> Option<(u32, f64)> {
    let nth = flash(seconds)?;
    // As the shader throws its dice, `thrown(nth + 7919)`.
    let mut h = (nth + 7919)
        .wrapping_mul(747_796_405)
        .wrapping_add(2_891_336_453);
    h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277_803_737);
    let share = f64::from((h >> 22) ^ h) / 4_294_967_295.0;
    Some((nth, 9_000.0 + 9_000.0 * share))
}

fn shade(seen: &raster3d::Sighted, away: f64, sun: [f64; 3]) -> [f64; 24] {
    let long = |v: [f64; 3]| v.iter().map(|part| part * part).sum::<f64>().sqrt();
    let unit = |v: [f64; 3]| v.map(|part| part / long(v));
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    // Away from the sun, and two axes across.
    let from = unit(sun.map(|part| -part));
    let right = unit(cross([0.0, 1.0, 0.0], from));
    let up = cross(from, right);
    // In steps, so that the size does not change with each picture of a flight.
    let reach = (away * SHADE_TIMES).clamp(SHADE_REACH[0], SHADE_REACH[1]);
    let reach = ((reach.log2() * 2.0).ceil() / 2.0).exp2();
    let texel = 2.0 * reach / f64::from(SHADE_SIDE);
    // The middle of the view, kept to whole texels: else the edges swim as it moves.
    let middle: [f64; 3] = std::array::from_fn(|axis| seen.eye[axis] + seen.forward[axis] * away);
    let whole = |axis| (dot(middle, axis) / texel).round() * texel;
    let (x, y, z) = (whole(right), whole(up), dot(middle, from));
    let at: [f64; 3] = std::array::from_fn(|axis| right[axis] * x + up[axis] * y + from[axis] * z);
    let mut all = [0.0; 24];
    for axis in 0..3 {
        all[axis * 4] = right[axis];
        all[axis * 4 + 1] = up[axis];
        all[axis * 4 + 2] = from[axis];
        all[16 + axis] = at[axis];
    }
    all[20] = reach;
    all[21] = reach * 1.5 + SHADE_DEEP;
    all[22] = texel;
    all[23] = 1.0 / f64::from(SHADE_SIDE);
    all
}

fn shades(device: &Device) -> TextureView {
    let made = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: SHADE_SIDE,
            height: SHADE_SIDE,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    made.create_view(&Default::default())
}

/// An image of half the side.
fn half(image: &[u8], side: usize) -> Vec<u8> {
    let at = |x: usize, y: usize, channel| u32::from(image[(y * side + x) * 4 + channel]);
    let (small, mut out) = (side / 2, Vec::with_capacity(image.len() / 4));
    for y in (0..small).map(|y| 2 * y) {
        for x in (0..small).map(|x| 2 * x) {
            out.extend((0..4).map(|c| {
                let sum = at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c);
                (sum / 4) as u8
            }));
        }
    }
    out
}

fn buffer(device: &Device, size: u64, usage: BufferUsages) -> Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: usage | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn filled(device: &Device, queue: &Queue, bytes: &[u8], usage: BufferUsages) -> Buffer {
    // None may be empty.
    let made = buffer(device, bytes.len().max(4) as u64, usage);
    queue.write_buffer(&made, 0, bytes);
    made
}

/// A picture of the card's, the largest image first, each of half the sides.
fn picture(
    device: &Device,
    queue: &Queue,
    format: TextureFormat,
    (width, height): (u32, u32),
    images: &[&[u8]],
) -> TextureView {
    let size = |by: u32| wgpu::Extent3d {
        width: (width >> by).max(1),
        height: (height >> by).max(1),
        depth_or_array_layers: 1,
    };
    let made = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: size(0),
        mip_level_count: images.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let bytes = if format == COLOUR { 4 } else { 2 };
    for (level, image) in (0..).zip(images) {
        let size = size(level);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &made,
                mip_level: level,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            image,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.width * bytes),
                rows_per_image: None,
            },
            size,
        );
    }
    made.create_view(&Default::default())
}

fn sampler(device: &Device, mode: wgpu::AddressMode) -> Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: mode,
        address_mode_v: mode,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: 8,
        ..Default::default()
    })
}

/// The layouts of what every picture has, with the sun's picture and without, and
/// of what each texture has.
fn layouts(device: &Device) -> ([BindGroupLayout; 2], BindGroupLayout) {
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    };
    let part = wgpu::ShaderStages::FRAGMENT;
    let view = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    let texture = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries,
        })
    };
    let per_view = [
        entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, view),
        entry(1, part, sampler),
        entry(2, part, sampler),
        entry(
            3,
            part,
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        ),
        entry(
            4,
            part,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
        ),
    ];
    let by_texture = [0, 1, 2, 3, 4].map(|binding| entry(binding, part, texture));
    let views = [layout(&per_view), layout(&per_view[..3])];
    (views, layout(&by_texture))
}

fn pipelines(
    device: &Device,
    [per_view, per_sun, by_texture]: [&BindGroupLayout; 3],
    samples: u32,
) -> Pipelines {
    use wgpu::VertexStepMode as Step;
    let layout = |groups: [&BindGroupLayout; 2]| {
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &groups.map(Some),
            ..Default::default()
        })
    };
    let sun_layout = layout([per_sun, by_texture]);
    let layout = layout([per_view, by_texture]);
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
    });
    let corner = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint32
    ];
    let foot = wgpu::vertex_attr_array![4 => Float32x3, 5 => Float32x3];
    let end = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];
    let rows = |stride: u64, step, attributes| {
        Some(wgpu::VertexBufferLayout {
            array_stride: stride,
            step_mode: step,
            attributes,
        })
    };
    let things = [
        rows(place::CORNER_BYTES, Step::Vertex, &corner[..]),
        rows(place::FOOT_BYTES, Step::Instance, &foot[..]),
    ];
    let motion = wgpu::vertex_attr_array![
        4 => Float32x3, 5 => Float32x3, 6 => Float32x3, 7 => Float32x3, 8 => Float32x3
    ];
    let parts = [
        rows(place::CORNER_BYTES, Step::Vertex, &corner[..]),
        rows(place::PART_BYTES, Step::Instance, &motion[..]),
    ];
    let lines = [rows(28, Step::Vertex, &end[..])];
    let puff = wgpu::vertex_attr_array![
        0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4,
        5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4
    ];
    let lamp = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
    let lamps = [rows(air::LAMP_BYTES, Step::Instance, &lamp[..])];
    let puffs = [rows(air::SMOKE_BYTES, Step::Instance, &puff[..])];
    struct How<'a> {
        names: [&'a str; 2],
        rows: &'a [Option<wgpu::VertexBufferLayout<'a>>],
        depth: wgpu::CompareFunction,
        writes: bool,
        cut: bool,
        line: bool,
        /// Mixed into what is there.
        mixed: bool,
        /// Added to what is there, as light is.
        adds: bool,
        /// Whether a face is seen from one side only.
        one_sided: bool,
    }
    let added = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    let light = wgpu::BlendState {
        color: added,
        alpha: added,
    };
    let make = |how: How| {
        let topology = match how.line {
            true => wgpu::PrimitiveTopology::LineList,
            false => wgpu::PrimitiveTopology::TriangleList,
        };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(how.names[0]),
                compilation_options: Default::default(),
                buffers: how.rows,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(how.names[1]),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOUR,
                    blend: match how.adds {
                        true => Some(light),
                        false => how.mixed.then_some(wgpu::BlendState::ALPHA_BLENDING),
                    },
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology,
                cull_mode: how.one_sided.then_some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(how.writes),
                depth_compare: Some(how.depth),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                alpha_to_coverage_enabled: how.cut && samples > 1,
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        })
    };
    let solid = |fragment, cut| How {
        names: ["thing", fragment],
        rows: &things,
        depth: wgpu::CompareFunction::Greater,
        writes: true,
        cut,
        line: false,
        mixed: false,
        adds: false,
        one_sided: true,
    };
    let on_water = |fragment| How {
        names: ["wave_at", fragment],
        rows: &lines,
        depth: wgpu::CompareFunction::GreaterEqual,
        writes: false,
        cut: false,
        line: false,
        mixed: true,
        adds: false,
        one_sided: false,
    };
    let shade = |entry, rows: &[Option<wgpu::VertexBufferLayout>]| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&sun_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                buffers: rows,
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("shade_cut"),
                compilation_options: Default::default(),
                targets: &[],
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    };
    Pipelines {
        lamp: make(How {
            names: ["lamp_at", "lamp"],
            rows: &lamps,
            adds: true,
            ..on_water("lamp")
        }),
        rain: make(How {
            names: ["rain_at", "rain"],
            rows: &[],
            ..on_water("rain")
        }),
        bolt: make(How {
            names: ["bolt_at", "bolt"],
            rows: &[],
            adds: true,
            ..on_water("bolt")
        }),
        track: make(How {
            names: ["thing", "track"],
            rows: &things,
            writes: true,
            ..on_water("track")
        }),
        smoke: make(How {
            names: ["puff_at", "puff"],
            rows: &puffs,
            ..on_water("puff")
        }),
        shade: shade("shade_of", &things),
        part_shade: shade("part_shade", &parts),
        sky: make(How {
            names: ["all_over", "sky"],
            rows: &[],
            depth: wgpu::CompareFunction::Always,
            writes: false,
            cut: false,
            line: false,
            mixed: false,
            adds: false,
            one_sided: false,
        }),
        ground: make(solid("ground", false)),
        model: make(solid("model", true)),
        part: make(How {
            names: ["part", "model"],
            rows: &parts,
            ..solid("model", true)
        }),
        // A leaf has one side in its model, and is seen from both: all of the corn's face north.
        tree: make(How {
            one_sided: false,
            ..solid("tree", true)
        }),
        surf: make(on_water("wave")),
        stream: make(on_water("stream")),
        line: make(How {
            names: ["line_at", "line"],
            rows: &lines,
            depth: wgpu::CompareFunction::GreaterEqual,
            writes: false,
            cut: false,
            line: true,
            mixed: true,
            adds: false,
            one_sided: false,
        }),
    }
}
