//! The original's models for the 3D view (milestone 10 claim C3;
//! `docs/evidence/m10-assets-v1.md`): read from the installation as the
//! executable reads them, turned into the scene's fixed point, and placed
//! by the host. This is the one place the window host reads the
//! installation's models and textures; a session whose installation lacks
//! them keeps the declared geometry.
//!
//! **The rules** are [`rt3_kit::vehicle`]'s, read from the executable
//! (`docs/evidence/rt3-exe-assets-v1.md`): a vehicle type is a `.car`
//! record; its body, trucks and wheel sets are named from the record's
//! `id`, its texture's family chosen from `short` and `id`, and its coupler
//! and wheel-set points read from two models that hold points, not shape. A
//! building type is a `.bty` record: the model `<names[2]>_body.3dp` and
//! the texture family `names[4]` (a rule of the data: 190 of 190 types; the
//! executable's building loader was not located). A tender is the record of
//! kind 3 whose `id` is its engine's with the last `L` turned to `T` (a
//! rule of the data: every tender has one).
//!
//! Each entry's first mesh is drawn, its faces as wound, its vertices as
//! stored: the executable turns each vertex about the mesh's origin and
//! swaps two axes on load, which for a part drawn unturned is the same
//! place.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use client_core::scene::{
    to_fixed, Model, TerrainLayer, Texture, CELL_UNITS, FIXED_PER_UNIT, TEXTURE_FIXED_PER_UNIT,
};
use engine::world::World;
use raster3d::{Grove, Painted, Planted};
use rt3_kit::cellstate::CellState;
use rt3_kit::dds;
use rt3_kit::emitters::{self, Emitter};
use rt3_kit::motions::{self, Motion, Works};
use rt3_kit::pk4::Pk4Archive;
use rt3_kit::tga;
use rt3_kit::three_dp::{self, Chunk, Face, Light, Mesh};
use rt3_kit::typed::{scan_family, BuildingType, CarType};
use rt3_kit::vehicle::{self, LOCOMOTIVE_KIND, TENDER_KIND};
use rt3_kit::woods::{self, Woods};

use crate::edition;
use crate::level::Bodies;
use crate::sounds::nature::Land;
use crate::world::{BridgeModels, BuildingModels, Chimney, Fitting, Fittings, SavedPieces, Sown};

/// The archive of models, and the archives of textures, under an
/// installation's `Data/3D`.
const MODELS: &str = "Data/3D/rt3_3DPF.PK4";
const TEXTURES: [&str; 3] = ["rt3_DDSF.PK4", "rt3_DDSW.PK4", EXPANSION];
/// The models and textures of what was added later, eight locomotives among them
/// (`docs/evidence/locomotives-on-sale-v1.md`).
const EXPANSION: &str = "rt3_Expansion.PK4";

/// The archive of the models that are no building and no vehicle, and the
/// family of the texture its bridges are drawn from: the one whose parts their
/// coordinates fall on (`docs/evidence/bridges-v1.md`).
const WORLD_MODELS: &str = "Data/3D/rt3_3DPW.PK4";
/// The archive of the pictures of the sky and the ground's grain, and their
/// families.
const WORLD_PICTURES: &str = "Data/3D/rt3_TGAW.PK4";
const GRAIN: &str = "GroundDetail";
const CLOUDS: &str = "Clouds";
const SURF: &str = "ShoreLine";
const EARTH: &str = "CutEarth";
const STREAM: &str = "RiverFlow";
const RIPPLE: &str = "OCEAN101";
const SMOKE: &str = "ParticlesTexture";
const TRACK: &str = "TrackTexture";
const BRIDGE_TEXTURE: &str = "Infrastructure";

/// The station drawn for a station whose saved building type has no record
/// of its own.
pub const DEFAULT_STATION: &str = "ClpbrdStationSml";
/// The types of the player's stations by size.
pub const STATIONS: [&str; 3] = [DEFAULT_STATION, "ClpbrdStationMed", "ClpbrdStationLrg"];

/// The model of one vehicle type, as the host places it.
#[derive(Debug, Clone, PartialEq)]
pub struct VehicleModel {
    /// The body with its wheel sets, merged: every part's vertices are in
    /// the vehicle's own frame.
    pub model: Rc<Model>,
    /// The least height of the merged geometry: the wheels' bottom, which
    /// the host sets on the rail.
    pub lowest: f64,
    /// Where the front and the rear couplers stand from the model's origin,
    /// along the vehicle (`+` forward): the two points of the type's
    /// `LengthPoint`. `None` for a type without one.
    pub couplers: Option<(f64, f64)>,
    /// The tender, when the type has one: its model, and how far behind
    /// this model's origin its origin stands on a straight line (the
    /// engine's rear coupler and the tender's front one meet).
    pub tender: Option<(Rc<VehicleModel>, f64)>,
    /// Where it smokes.
    pub chimneys: Vec<Chimney>,
    /// Its lamps, in the vehicle's own frame.
    pub lamps: Vec<Light>,
}

impl VehicleModel {
    /// How far the vehicle reaches from its front coupler to its rear one,
    /// the tender included; `None` without the points.
    pub fn length(&self) -> Option<f64> {
        let (front, rear) = self.couplers?;
        Some(match &self.tender {
            Some((tender, behind)) => front + behind - tender.couplers?.1,
            None => front - rear,
        })
    }

    /// The model's own reach, front coupler to rear.
    pub fn span(&self) -> Option<f64> {
        self.couplers.map(|(front, rear)| front - rear)
    }
}

/// The archives under an installation, with their entries by lower-case
/// name.
struct Archives {
    /// The archives of models with their entries, in the order they are searched.
    models: Vec<(Pk4Archive, HashMap<String, usize>)>,
    textures: Vec<Pk4Archive>,
    /// Every entry's name, lower case, in every archive of `Data/3D`: what
    /// the executable's tests of a name ask.
    names: HashSet<String>,
}

impl Archives {
    fn open(root: &Path) -> Option<Archives> {
        let models = Pk4Archive::open(&root.join(MODELS)).ok()?;
        let model_index = by_name(&models);
        let mut textures = Vec::new();
        let mut names: HashSet<String> = model_index.keys().cloned().collect();
        let mut models = vec![(models, model_index)];
        // An installation without it draws all others.
        let later = Pk4Archive::open(&root.join("Data").join("3D").join(EXPANSION));
        let added = edition::added_archives(root);
        models.extend(later.ok().into_iter().chain(added).map(|later| {
            let index = by_name(&later);
            (later, index)
        }));
        for archive in std::fs::read_dir(root.join("Data").join("3D")).ok()? {
            let path = archive.ok()?.path();
            let is_texture = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| TEXTURES.iter().any(|t| name.eq_ignore_ascii_case(t)));
            let Ok(opened) = Pk4Archive::open(&path) else {
                continue;
            };
            names.extend(
                opened
                    .entries()
                    .iter()
                    .map(|entry| entry.name.to_ascii_lowercase()),
            );
            if is_texture {
                textures.push(opened);
            }
        }
        if textures.is_empty() {
            return None;
        }
        // What the patch adds has models and textures in one archive.
        for added in edition::added_archives(root) {
            names.extend(by_name(&added).into_keys());
            textures.push(added);
        }
        Some(Archives {
            models,
            textures,
            names,
        })
    }

    /// Whether any archive holds an entry of this name, either case.
    fn opens(&self, name: &str) -> bool {
        self.names.contains(&name.to_ascii_lowercase())
    }

    /// The entry of the first model archive that has it.
    fn model(&self, name: &str) -> Option<three_dp::Model> {
        let name = name.to_ascii_lowercase();
        let mut archives = self.models.iter();
        let (archive, index) =
            archives.find_map(|(archive, index)| Some((archive, *index.get(&name)?)))?;
        let bytes = archive.read(&archive.entries()[index]).ok()?;
        three_dp::read(&bytes).ok()
    }

    /// The lamps that are named so, numbered from 1.
    fn lamps(&self, before: &str) -> Vec<Light> {
        let of = |nth: usize| self.model(&format!("{before}Light{nth}.3dp"));
        let all = (1..).map_while(of);
        let light = |chunk: Chunk| match chunk {
            Chunk::Light(light) => Some(light),
            Chunk::Mesh(_) => None,
        };
        all.flat_map(|model| model.chunks)
            .filter_map(light)
            .collect()
    }

    /// Where what is named so smokes, steams, sparks, spouts or lets something fall, for those
    /// of `kinds` that do.
    fn chimneys(&self, before: &str, kinds: &[Emitter]) -> Vec<Chimney> {
        let mut found: Vec<(&str, Chimney)> = Vec::new();
        for (archive, _) in &self.models {
            for entry in archive.entries() {
                let Some(kind) = emitters::kind_of(kinds, before, &entry.name) else {
                    continue;
                };
                let known = [
                    "smoke",
                    "steam",
                    "sparkle",
                    "waterdrop",
                    "coal",
                    "iron",
                    "bauxite",
                ];
                let drawn = known
                    .iter()
                    .any(|one| one.eq_ignore_ascii_case(&kind.particle));
                let known = found
                    .iter()
                    .any(|(name, _)| name.eq_ignore_ascii_case(&entry.name));
                let bytes = archive.read(entry).ok().filter(|_| drawn && !known);
                if let Some(place) = bytes.and_then(|bytes| emitters::place(&bytes)) {
                    let kind = kind.clone();
                    found.push((&entry.name, Chimney { place, kind }));
                }
            }
        }
        found.into_iter().map(|(_, chimney)| chimney).collect()
    }

    /// Where a service tower lets water out: parts of it are models of that alone, which turn
    /// with its arm, about a hub and by so many degrees.
    fn pours(
        &self,
        before: &str,
        kinds: &[Emitter],
        (hub, turn): ([f32; 3], [f32; 3]),
    ) -> Vec<Chimney> {
        let water = kinds.iter().find(|one| one.name == "ServiceTower_Water");
        let Some(water) = water else {
            return Vec::new();
        };
        let (sin, cos) = turn[2].to_radians().sin_cos();
        let part = |nth: usize| {
            let mesh = self.first_mesh(&format!("{before}Anim{nth}#water.3dp"))?;
            let count = mesh.positions.len().max(1) as f32;
            let mut place = [0.0; 3];
            for vertex in &mesh.positions {
                for (sum, part) in place.iter_mut().zip(vertex) {
                    *sum += part / count;
                }
            }
            // About its upright axis, as the card turns the arm.
            let [across, along] = [0, 1].map(|axis| place[axis] - hub[axis]);
            place[0] = hub[0] + along * sin + across * cos;
            place[1] = hub[1] + along * cos - across * sin;
            let kind = water.clone();
            Some(Chimney { place, kind })
        };
        (1..8).filter_map(part).collect()
    }

    /// How the parts of a building move.
    fn motions(&self, model: &str) -> Vec<Motion> {
        let name = format!("{model}_anim.3dp").to_ascii_lowercase();
        let mut archives = self.models.iter();
        let entry = archives.find_map(|(archive, index)| Some((archive, *index.get(&name)?)));
        let read = |(archive, index): (&Pk4Archive, usize)| {
            motions::read(&archive.read(&archive.entries()[index]).ok()?)
        };
        entry.and_then(read).unwrap_or_default()
    }

    /// What the original has about a building: its own for `built` of nothing, or about
    /// what is built on to it, `Upgrade1`.
    fn fittings(
        &self,
        model: &str,
        built: &str,
        texture: &Rc<Texture>,
        kinds: &[Emitter],
    ) -> Fittings {
        let before = format!("{model}_{built}");
        let motions = self.motions(model);
        let works = Rc::new(Works::new(&motions));
        let tower = model.eq_ignore_ascii_case("ServiceTower");
        let part = |nth: usize| {
            let name = format!("{before}Anim{nth}.3dp");
            let read = self.model(&name)?;
            let mesh = read.meshes().next()?.clone();
            Some(Fitting {
                model: merged(&[mesh], Rc::clone(texture)).map(Rc::new)?,
                part: motions::part(&name),
                hub: read.origin,
                works: Rc::clone(&works),
                swings: motions::swings(&motions, motions::part(&name)).filter(|_| tower),
            })
        };
        let later = || {
            let name = format!("{model}_Upgrade1");
            let mesh = self.first_mesh(&format!("{name}.3dp"))?;
            let walls = merged(&[mesh], Rc::clone(texture)).map(Rc::new)?;
            let about = self.fittings(model, "Upgrade1", texture, kinds);
            Some((walls, Box::new(about)))
        };
        let parts: Vec<Fitting> = (1..).map_while(part).collect();
        let arm = parts.iter().find_map(|part| Some((part.hub, part.swings?)));
        let pours = arm.map(|arm| self.pours(&before, kinds, arm));
        Fittings {
            chimneys: self.chimneys(&before, kinds),
            pours: pours.unwrap_or_default(),
            lamps: self.lamps(&before),
            parts,
            later: built.is_empty().then(later).flatten(),
        }
    }

    /// The first mesh of a model of the model archive, the one that is
    /// drawn.
    fn first_mesh(&self, name: &str) -> Option<Mesh> {
        self.model(name)?.meshes().next().cloned()
    }

    /// The images of a texture family: `<family>_A.dds`, `_B`, and so on
    /// while the archives hold them, the largest first, decoded. A letter that
    /// is no `.dds` may be a `.tga`, as many of the community patch's are.
    fn texture(&self, family: &str) -> Option<Texture> {
        texture_in(&self.textures, family)
    }

    /// The texture of a model, whose windows are lit at night.
    fn dress(&self, family: &str) -> Option<Texture> {
        let levels = levels_in(&self.textures, family);
        Texture::new(levels.into_iter().map(panes_only).collect())
    }
}

/// Where a tree of a cell stands, in world units: its table has a block of 16 cells a side.
fn planted_at(tree: &woods::Tree, row: usize, col: usize) -> [f64; 2] {
    let block = 16.0 * f64::from(CELL_UNITS as i32);
    let at = |axis: usize, cell: usize| (cell / 16) as f64 * block + f64::from(tree.place[axis]);
    [at(0, col), at(1, row)]
}

/// The images of a texture family in these archives ([`Archives::texture`]).
/// Lets only panes be half clear in a texture. The original has windows that are lit at
/// night in its fourth value, between a half and all; where a railing or a truss ends in
/// nothing its edge is half clear too, and is none.
fn panes_only((side, mut rgba): (u32, Vec<u8>)) -> (u32, Vec<u8>) {
    let wide = side as i64;
    let holes: Vec<bool> = rgba.chunks(4).map(|texel| texel[3] < 100).collect();
    if !holes.contains(&true) {
        return (side, rgba);
    }
    let hole = |x: i64, y: i64| {
        (0..wide).contains(&x) && (0..wide).contains(&y) && holes[(y * wide + x) as usize]
    };
    let near = |x: i64, y: i64| (-2..=2).any(|by| (-2..=2).any(|on| hole(x + on, y + by)));
    for (at, texel) in (0..).zip(rgba.chunks_mut(4)) {
        if (100..255).contains(&texel[3]) && near(at % wide, at / wide) {
            texel[3] = 255;
        }
    }
    (side, rgba)
}

fn texture_in(archives: &[Pk4Archive], family: &str) -> Option<Texture> {
    Texture::new(levels_in(archives, family))
}

fn levels_in(archives: &[Pk4Archive], family: &str) -> Vec<(u32, Vec<u8>)> {
    let mut levels = Vec::new();
    for letter in 'A'..='H' {
        let read = |ending: &str| {
            let wanted = format!("{family}_{letter}.{ending}");
            archives.iter().find_map(|archive| {
                let mut entries = archive.entries().iter();
                let entry = entries.find(|entry| entry.name.eq_ignore_ascii_case(&wanted))?;
                archive.read(entry).ok()
            })
        };
        let decoded = read("dds")
            .and_then(|bytes| {
                let (header, rgba) = dds::decode(&bytes)?;
                Some((header.width, header.height, rgba))
            })
            .or_else(|| tga::decode(&read("tga")?))
            .and_then(|(width, height, rgba)| (width == height).then_some((width, rgba)));
        match decoded {
            Some(level) => levels.push(level),
            None => break,
        }
    }
    levels
}

/// An archive's entries by their names in lower case.
fn by_name(archive: &Pk4Archive) -> HashMap<String, usize> {
    archive
        .entries()
        .iter()
        .enumerate()
        .map(|(index, entry)| (entry.name.to_ascii_lowercase(), index))
        .collect()
}

/// A texture coordinate as the scene keeps it.
fn texel(value: f32) -> i64 {
    let value = (f64::from(value) * TEXTURE_FIXED_PER_UNIT as f64).round();
    if value.is_finite() {
        value as i64
    } else {
        0
    }
}

/// Meshes in the decoded layout as one model in the scene's: the positions
/// in fixed point, the corners as they are, and the coordinates in fixed
/// point; the first mesh stands for the rest, which are its coarser
/// levels.
pub fn merged(meshes: &[Mesh], texture: impl Into<Rc<Texture>>) -> Option<Model> {
    let mut positions = Vec::new();
    let mut corners = Vec::new();
    let mut uv = Vec::new();
    for mesh in meshes {
        let base = positions.len() as u32;
        positions.extend(
            mesh.positions
                .iter()
                .map(|position| position.map(|value| to_fixed(f64::from(value)))),
        );
        corners.extend(
            mesh.faces
                .iter()
                .map(|face| face.corners.map(|corner| corner + base)),
        );
        uv.extend(
            mesh.faces
                .iter()
                // The coordinates are used as stored: `v` runs down the
                // image, as it does for the original's renderer. The wheel
                // quad of `PlanetL_bogie1` samples (0.79, 0.38), the place
                // of the small orange wheel in its atlas counted from the
                // top; turned over it lands on a riveted plate (the
                // evidence).
                .map(|face| face.uv.map(|[u, v]| [texel(u), texel(v)])),
        );
    }
    Model::new(positions, corners, uv, texture)
}

/// The bytes of the installation's map of a session's name.
pub fn map_file(root: &Path, world: &World) -> Option<Vec<u8>> {
    std::fs::read(root.join("maps").join(format!("{}.gmp", world.map_name))).ok()
}

/// Which cells of a map are a river's, each at the vertex it begins at; empty
/// where the map does not say.
fn rivers(bytes: &[u8], terrain: &TerrainLayer) -> Vec<bool> {
    cells_that(bytes, terrain, CellState::is_flagged)
}

/// The cells of a map of which its table says so.
fn cells_that(
    bytes: &[u8],
    terrain: &TerrainLayer,
    is: fn(&CellState, usize) -> Option<bool>,
) -> Vec<bool> {
    // Where things lie in the map's file: a session begun from a save has its
    // terrain from there, and so other places.
    let grid = rt3_kit::terrain::read_framed(bytes);
    let state = grid.and_then(|grid| rt3_kit::cellstate::read(bytes, &grid));
    let (rows, cols) = (terrain.rows, terrain.cols);
    // The table has a row and a column more than the terrain.
    let cells = state.map(|state| {
        (0..rows * cols)
            .map(|at| is(&state, at / cols * (cols + 1) + at % cols) == Some(true))
            .collect()
    });
    cells.unwrap_or_default()
}

/// The painted ground of a map, for the terrain as it is drawn. `None` where
/// the file holds no picture.
pub fn ground(bytes: &[u8], terrain: &TerrainLayer) -> Option<Painted> {
    let picture = rt3_kit::ground::picture(bytes)?;
    let rivers = rivers(bytes, terrain);
    Painted::new(picture.side, &picture.rgba, terrain, &rivers)
}

/// The original's models a session's 3D view draws.
pub struct Assets {
    pub track: Option<TrackArt>,
    /// The trees of the map ([`Assets::plant`]).
    pub grove: Option<Grove>,
    woods: Option<Woods>,
    archives: Archives,
    /// Every `.car` record.
    cars: Vec<CarType>,
    /// The vehicle types built so far, by the record's `id` in lower case:
    /// a type is built the first time a train names it, since each takes a
    /// texture of its own.
    vehicles: RefCell<HashMap<String, Rc<VehicleModel>>>,
    /// The same by the names they were asked for by, those that no record answers to too.
    asked: RefCell<HashMap<String, Option<Rc<VehicleModel>>>>,
    /// The original's kinds of smoke.
    pub kinds: Vec<Emitter>,
    /// The models of the building types the session names, and the default
    /// station's.
    pub buildings: BuildingModels,
    /// The models of bridges for a single track.
    pub bridges: BridgeModels,
    /// The map's painted ground ([`ground`]), where one was read.
    pub ground: Option<Painted>,
    /// The map's file, and the installation, which the graphics card's ground is
    /// read from when there is one.
    pub map: Vec<u8>,
    /// Its electric track.
    pub saved_pieces: SavedPieces,
    /// The ground that buildings take.
    pub(crate) bodies: Bodies,
    /// Whether the ground is flat under the buildings that stood at first: that of a save.
    pub(crate) flat: bool,
    /// Its names of rivers, seas and mountains.
    pub labels: Vec<rt3_kit::labels::Label>,
    root: PathBuf,
}

impl Assets {
    /// The installation they are from.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Opens the installation's archives and catalogues, and reads a model
    /// for each building type in `buildings` and for the default station.
    /// `None` when an archive or a catalogue is missing: the view then
    /// keeps the declared geometry. A building type without a record, a
    /// model or a texture is left out.
    pub fn load(root: &Path, buildings: &[String]) -> Option<Assets> {
        let archives = Archives::open(root)?;
        let cars = scan_family(
            &root.join("Data").join("EngineTypes"),
            "car",
            CarType::parse,
        );
        let types = scan_family(
            &root.join("Data").join("BuildingTypes"),
            "bty",
            BuildingType::parse,
        );
        if !cars.failures.is_empty() || !types.failures.is_empty() {
            return None;
        }
        // A family's texture is read once and shared by its types.
        let mut textures: HashMap<String, Option<Rc<Texture>>> = HashMap::new();
        // An installation without them has no smoke.
        let kinds = std::fs::read(root.join("Data").join("Other").join("emitters.dat")).ok();
        let kinds = kinds.and_then(|bytes| emitters::read(&bytes));
        let kinds = kinds.unwrap_or_default();
        let mut fittings = Vec::new();
        let mut model_of = |building_type: &str| {
            // A marker carries the third name of its type's record; the
            // display name stands in for a type named by that alone.
            let record = [2, 0].iter().find_map(|at| {
                types
                    .records
                    .iter()
                    .map(|(_, record)| record)
                    .find(|record| record.names[*at].eq_ignore_ascii_case(building_type))
            })?;
            let mesh = archives.first_mesh(&format!("{}_body.3dp", record.names[2]))?;
            let texture = textures
                .entry(record.names[4].to_ascii_lowercase())
                .or_insert_with(|| archives.dress(&record.names[4]).map(Rc::new))
                .clone()?;
            let model = merged(&[mesh], Rc::clone(&texture)).map(Rc::new)?;
            let about = archives.fittings(&record.names[2], "", &texture, &kinds);
            fittings.push((Rc::clone(&model), about));
            Some(model)
        };
        let named: BTreeSet<String> = buildings
            .iter()
            .map(|building_type| building_type.to_ascii_lowercase())
            .collect();
        let models: Vec<(String, Rc<Model>)> = named
            .into_iter()
            .filter_map(|building_type| {
                let model = model_of(&building_type)?;
                Some((building_type, model))
            })
            .collect();
        let station = model_of(DEFAULT_STATION);
        let bridges = bridge_models(root, &archives);
        let track = track_art(root, &archives);
        Some(Assets {
            archives,
            track,
            bridges,
            ground: None,
            grove: None,
            woods: None,
            cars: cars.records.into_iter().map(|(_, record)| record).collect(),
            asked: RefCell::default(),
            kinds,
            vehicles: RefCell::new(HashMap::new()),
            buildings: BuildingModels::new(models, station).with_fittings(fittings),
            map: Vec::new(),
            saved_pieces: SavedPieces::default(),
            flat: false,
            bodies: Bodies::new(types.records.iter().map(|(_, record)| record)),
            labels: Vec::new(),
            root: root.to_path_buf(),
        })
    }

    /// The ground of the map for the graphics card.
    pub fn country(&self, terrain: &TerrainLayer) -> gpu3d::Country {
        let archives: Vec<Pk4Archive> =
            (Pk4Archive::open(&self.root.join(WORLD_PICTURES)).into_iter()).collect();
        let texture = |family| texture_in(&archives, family).map(Rc::new);
        let picture = rt3_kit::ground::picture(&self.map);
        gpu3d::Country {
            picture: picture.map(|picture| (picture.side, picture.rgba)),
            rivers: rivers(&self.map, terrain),
            calm: cells_that(&self.map, terrain, CellState::is_calm),
            grain: texture(GRAIN),
            clouds: texture(CLOUDS),
            earth: self.archives.texture(EARTH).map(Rc::new),
            surf: texture(SURF),
            stream: texture(STREAM),
            ripple: texture(RIPPLE),
            smoke: texture(SMOKE),
            track: self.track.as_ref().map(|track| Rc::clone(&track.sheet)),
        }
    }

    /// What the map says of its cells, for the ear.
    pub fn land(&self) -> Land {
        let read = || {
            let grid = rt3_kit::terrain::read_framed(&self.map)?;
            let state = rt3_kit::cellstate::read(&self.map, &grid)?;
            let trees = rt3_kit::trees::read(&self.map, &grid)?;
            let (rows, cols) = (grid.rows, grid.cols);
            // The table has a row and a column more than the terrain.
            let cell = |at: usize| at / cols * (cols + 1) + at % cols;
            let sea = |at| matches!(state.shore_class(cell(at)), Some(1 | 3 | 4 | 5));
            let river = |at| state.is_flagged(cell(at)) == Some(true);
            let airs = rt3_kit::territories::read_airs(&self.map);
            Some(Land {
                rows,
                cols,
                sea: (0..rows * cols).map(sea).collect(),
                river: (0..rows * cols).map(river).collect(),
                trees: trees.counts,
                block_cols: airs.as_ref().map_or(1, |airs| airs.cols),
                blocks: airs.map_or_else(Vec::new, |airs| airs.blocks),
            })
        };
        read().unwrap_or_default()
    }

    /// Reads the trees of a map, each where the original has it
    /// ([`rt3_kit::woods`]), for [`Assets::grove`].
    pub fn plant(&mut self, root: &Path, bytes: &[u8]) -> Option<()> {
        let names = woods::names(root)?;
        let woods = Woods::new(&names)?;
        let grid = rt3_kit::terrain::read_framed(bytes)?;
        let stands = rt3_kit::trees::stands(bytes, &grid)?;
        let mut trees = Vec::new();
        for stand in stands {
            for (nth, foot) in stand.feet.iter().enumerate() {
                let Some(tree) = woods.tree(stand.kind, nth, stand.row, stand.col) else {
                    continue;
                };
                if stand.bare >> tree.quarter & 1 == 1 {
                    continue;
                }
                let [x, z] = planted_at(&tree, stand.row, stand.col);
                trees.push(Planted {
                    foot: [x, f64::from(*foot), z].map(to_fixed),
                    model: tree.name,
                });
            }
        }
        let texture = Rc::new(self.archives.texture("Trees")?);
        let archive = Pk4Archive::open(&root.join(WORLD_MODELS)).ok()?;
        let index = by_name(&archive);
        let models = (names.iter())
            .map(|name| {
                let entry = *index.get(&format!("{name}_body.3dp").to_ascii_lowercase())?;
                let bytes = archive.read(&archive.entries()[entry]).ok()?;
                let model = three_dp::read(&bytes).ok()?;
                let mesh = model.meshes().next()?.clone();
                merged(&[mesh], Rc::clone(&texture)).map(Rc::new)
            })
            .collect();
        self.grove = Some(Grove::new(models, trees));
        self.woods = Some(woods);
        Some(())
    }

    /// The plants of a field, six in a cell, each where the original would have it.
    pub fn sown(&self, field: &Sown, terrain: &TerrainLayer) -> Vec<Planted> {
        let kind = woods::crop(&field.crop);
        let Some((kind, woods)) = kind.zip(self.woods.as_ref()) else {
            return Vec::new();
        };
        let plant = |[col, row]: [usize; 2], nth| {
            let tree = woods.tree(kind, nth, row, col)?;
            let [x, z] = planted_at(&tree, row, col);
            let height = raster3d::ground_at(terrain, x, z)?;
            Some(Planted {
                foot: [x, height, z].map(to_fixed),
                model: tree.name,
            })
        };
        let cells = field
            .cells()
            .flat_map(|cell| (0..6).map(move |nth| (cell, nth)));
        cells.filter_map(|(cell, nth)| plant(cell, nth)).collect()
    }

    /// The trees that grow where trains have sown barren land, by its cells: conifers up on the
    /// hills (`0x0044c7b1`), and all full grown.
    pub fn seeded(&self, (cells, cols): (&[bool], usize), terrain: &TerrainLayer) -> Vec<Planted> {
        const HILLS: f64 = 80.0;
        let Some(woods) = self.woods.as_ref().filter(|_| cols > 0) else {
            return Vec::new();
        };
        let sown = cells.iter().enumerate().filter(|(_, sown)| **sown);
        let plants = sown.flat_map(|(cell, _)| (0..6).map(move |nth| (cell, nth)));
        let plant = |(cell, nth): (usize, usize)| {
            let (row, col) = (cell / cols, cell % cols);
            let height = |x, z| raster3d::ground_at(terrain, x, z);
            let corner = [col, row].map(|at| at as f64 * f64::from(CELL_UNITS as i32));
            let hills = height(corner[0], corner[1])? > HILLS;
            let tree = woods.tree(woods::seeded(hills), nth, row, col)?;
            let [x, z] = planted_at(&tree, row, col);
            Some(Planted {
                foot: [x, height(x, z)?, z].map(to_fixed),
                model: tree.name,
            })
        };
        plants.filter_map(plant).collect()
    }

    /// The model of the vehicle type a train's locomotive or car names — by
    /// the record's `id` (a session booted from a save uses it), its
    /// display name or its `.lco` reference, either case, the first record
    /// that answers — built on first use. `None` for a name no record of
    /// the installation answers to, or a type without a body.
    pub fn vehicle(&self, name: &str) -> Option<Rc<VehicleModel>> {
        // Every vehicle of every train is asked for with each picture.
        if let Some(known) = self.asked.borrow().get(name) {
            return known.clone();
        }
        let found = self.found(name);
        let mut asked = self.asked.borrow_mut();
        asked.insert(name.to_string(), found.clone());
        found
    }

    /// The vehicle whose model this is, of those built so far.
    pub fn vehicle_of(&self, model: &Rc<Model>) -> Option<Rc<VehicleModel>> {
        let known = self.vehicles.borrow();
        let found = known.values().find(|one| Rc::ptr_eq(&one.model, model));
        found.cloned()
    }

    fn found(&self, name: &str) -> Option<Rc<VehicleModel>> {
        let record = self.car_record(name)?;
        let key = record.id_name.to_ascii_lowercase();
        if let Some(found) = self.vehicles.borrow().get(&key) {
            return Some(Rc::clone(found));
        }
        let built = Rc::new(self.built(record)?);
        self.vehicles.borrow_mut().insert(key, Rc::clone(&built));
        Some(built)
    }

    /// The record a train's vehicle names: the first whose `id`, display
    /// name or `.lco` reference is the name, either case.
    fn car_record(&self, name: &str) -> Option<&CarType> {
        self.cars.iter().find(|record| {
            record.id_name.eq_ignore_ascii_case(name)
                || record.display_name.eq_ignore_ascii_case(name)
                || record.lco_name.eq_ignore_ascii_case(name)
        })
    }

    /// How many vehicle types are built so far.
    pub fn vehicles_built(&self) -> usize {
        self.vehicles.borrow().len()
    }

    /// Builds a record's type, its tender behind it when it has one and
    /// both have their points.
    fn built(&self, record: &CarType) -> Option<VehicleModel> {
        let id = &record.id_name;
        let opens = |name: &str| self.archives.opens(name);
        let parts = vehicle::Parts::of(id, opens);
        if !parts.body {
            return None;
        }
        let family = vehicle::texture_family(id, Some(&record.short_name), opens);
        let mut meshes = vec![self.archives.first_mesh(&vehicle::body(id))?];
        for n in 1..=parts.trucks {
            meshes.push(self.archives.first_mesh(&format!("{id}_Truck{n}.3dp"))?);
        }
        for n in 1..=parts.wheel_sets {
            let found = self
                .archives
                .first_mesh(&format!("{id}_Bogie{n}.3dp"))
                .or_else(|| self.archives.first_mesh(&format!("{id}_Boggie{n}.3dp")))?;
            meshes.push(found);
        }
        // A vehicle's front is the lesser end of its own axis: there are the
        // chimneys and noses of the locomotives, and the greater end is where the
        // tender goes. The view has the front ahead, so each is turned about.
        for mesh in &mut meshes {
            for position in &mut mesh.positions {
                *position = [-position[0], -position[1], position[2]];
            }
        }
        let model = Rc::new(merged(&meshes, self.archives.dress(&family)?)?);
        let lowest = model
            .bounds()
            .map(|[[_, _, low], _]| f64::from(low as i32) / FIXED_PER_UNIT as f64)
            .unwrap_or(0.0);
        let couplers = self
            .archives
            .model(&vehicle::point_model(id, "LengthPoint"))
            .and_then(|model| vehicle::points(&model))
            .map(|(greater, lesser)| (f64::from(-lesser), f64::from(-greater)));
        let mut own = VehicleModel {
            model,
            lowest,
            couplers,
            tender: None,
            chimneys: self.archives.chimneys(&format!("{id}_"), &self.kinds),
            // Those on the first truck are the headlights.
            lamps: ["", "Truck1"]
                .map(|on| self.archives.lamps(&format!("{id}_{on}")))
                .concat(),
        };
        // Turned about, as its vertices are.
        for light in &mut own.lamps {
            for place in [Some(&mut light.position), light.trailing.as_mut()] {
                let Some([across, along, _]) = place else {
                    continue;
                };
                (*across, *along) = (-*across, -*along);
            }
        }
        for chimney in &mut own.chimneys {
            let [across, along, up] = chimney.place;
            chimney.place = [-across, -along, up];
        }
        if record.flag == LOCOMOTIVE_KIND {
            let found = vehicle::tender_id(id).and_then(|wanted| {
                self.cars.iter().find(|other| {
                    other.flag == TENDER_KIND && other.id_name.eq_ignore_ascii_case(&wanted)
                })
            });
            if let Some(tender) = found {
                let tender = Rc::new(self.built(tender)?);
                let ((_, rear), (tender_front, _)) = (own.couplers?, tender.couplers?);
                own.tender = Some((tender, -rear + tender_front));
            }
        }
        Some(own)
    }
}

/// The mesh with every face a second time, turned over.
fn from_both_sides(mut mesh: Mesh) -> Mesh {
    let turned = |face: &Face| {
        let mut face = *face;
        face.corners.swap(1, 2);
        face.uv.swap(1, 2);
        face.normals.swap(1, 2);
        face.normals = face.normals.map(|normal| normal.map(|value| -value));
        face
    };
    let back: Vec<Face> = mesh.faces.iter().map(turned).collect();
    mesh.faces.extend(back);
    mesh
}

/// The bridges' models; one that is missing is left out, and the view draws its
/// own shape there.
/// The original's art for its track.
#[derive(Debug, Clone)]
pub struct TrackArt {
    pub sheet: Rc<Texture>,
    /// What ends one track, and two.
    pub stops: [Option<Rc<Model>>; 2],
}

fn track_art(root: &Path, archives: &Archives) -> Option<TrackArt> {
    let sheet = Rc::new(archives.texture(TRACK)?);
    let archive = Pk4Archive::open(&root.join(WORLD_MODELS)).ok();
    // The ends have their picture from the sheet of the bridges.
    let picture = archives.texture(BRIDGE_TEXTURE).map(Rc::new);
    let stop = |tracks: &str| {
        let archive = archive.as_ref()?;
        let entry = archive.find(&format!("TrackCap{tracks}_Cap.3dp"))?;
        let model = three_dp::read(&archive.read(entry).ok()?).ok()?;
        let mesh = model.meshes().next()?.clone();
        merged(&[mesh], Rc::clone(picture.as_ref()?)).map(Rc::new)
    };
    let stops = [stop("ST"), stop("DT")];
    Some(TrackArt { sheet, stops })
}

fn bridge_models(root: &Path, archives: &Archives) -> BridgeModels {
    let opened = Pk4Archive::open(&root.join(WORLD_MODELS)).ok();
    let texture = archives.dress(BRIDGE_TEXTURE).map(Rc::new);
    let (Some(archive), Some(texture)) = (opened, texture) else {
        return BridgeModels::default();
    };
    let index = by_name(&archive);
    let mesh_of = |name: &str| {
        let entry = &archive.entries()[*index.get(&format!("{name}.3dp").to_ascii_lowercase())?];
        let model = three_dp::read(&archive.read(entry).ok()?).ok()?;
        let mesh = model.meshes().next()?.clone();
        Some(mesh)
    };
    let one_sided = |mesh: Mesh| merged(&[mesh], Rc::clone(&texture)).map(Rc::new);
    let read = |name: &str| mesh_of(name).and_then(one_sided);
    let of = |tracks: &str| {
        let steel = mesh_of(&format!("Bridge{tracks}Steel_Section"));
        let named = |name: &str| read(&format!("Bridge{tracks}{name}"));
        BridgeModels {
            // Its trusses have faces to the outside alone, and the far one is seen from
            // inside. Declared: every face is drawn from both sides.
            steel: steel.map(from_both_sides).and_then(one_sided),
            stone: named("Stone_Section"),
            abutment: read(&format!("BallastCap{tracks}_Cap")),
            masts: read(&format!("LCatenary{tracks}_body"))
                .zip(read(&format!("RCatenary{tracks}_body")))
                .map(|(left, right)| [left, right]),
            tunnels: ["Brick", "Concrete"].map(|of| {
                let part = |part: &str| read(&format!("Tunnel{tracks}{of}_{part}"));
                Some([part("Cap")?, part("Section")?])
            }),
            suspension: named("Suspension_Section"),
            first_end: named("Suspension_CapR10"),
            last_ends: (10..=18)
                .step_by(2)
                .filter_map(|pieces| {
                    let model = match pieces {
                        10 => named("Suspension_CapL10"),
                        _ => named(&format!("Suspension_Cap{pieces}")),
                    };
                    Some((pieces, model?))
                })
                .collect(),
            ..BridgeModels::default()
        }
    };
    BridgeModels {
        two: Some(Rc::new(of("DT"))),
        wood: read("BridgeSTWood_Section"),
        ..of("ST")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rt3_kit::three_dp::Face;

    fn face(corners: [u32; 3], uv: [[f32; 2]; 3]) -> Face {
        Face {
            corners,
            normals: [[0.0, 1.0, 0.0]; 3],
            uv,
            material: 0,
        }
    }

    fn mesh(positions: Vec<[f32; 3]>, faces: Vec<Face>) -> Mesh {
        Mesh { positions, faces }
    }

    fn texture() -> Texture {
        Texture::new(vec![(1, vec![255; 4])]).expect("a texture")
    }

    /// A pane stays half clear, and the edge of a railing does not.
    #[test]
    fn only_panes_are_half_clear() {
        const SIDE: usize = 16;
        let texel = |at: usize| match (at % SIDE, at / SIDE) {
            (2..5, 2..5) => 170,
            (10, _) => 0,
            (11, _) => 170,
            _ => 255,
        };
        let rgba = (0..SIDE * SIDE)
            .flat_map(|at| [9, 9, 9, texel(at)])
            .collect();
        let (side, seen) = panes_only((SIDE as u32, rgba));
        assert_eq!(side, SIDE as u32);
        for at in 0..SIDE * SIDE {
            let wanted = match at % SIDE {
                11 => 255,
                _ => texel(at),
            };
            assert_eq!(seen[at * 4 + 3], wanted, "{at}");
        }
    }

    #[test]
    fn parts_are_merged_in_their_own_frame_and_in_fixed_point() {
        let body = mesh(
            vec![[0.0, 0.0, 1.5], [1.25, -2.0, 0.0]],
            vec![face([0, 1, 1], [[0.0, 0.0], [1.0, 0.0], [0.5, 42.25]])],
        );
        let bogie = mesh(
            vec![[-3.0, -4.0, 0.0]],
            vec![face([0, 0, 0], [[0.25, 0.75], [0.25, 0.75], [0.25, 0.75]])],
        );
        let whole = TEXTURE_FIXED_PER_UNIT;
        let model = merged(&[body, bogie], texture()).expect("a model");
        assert_eq!(
            model.positions,
            vec![[0, 0, 24], [20, -32, 0], [-48, -64, 0]]
        );
        assert_eq!(model.faces, vec![[0, 1, 1], [2, 2, 2]]);
        // The coordinates are as stored, in fixed point.
        assert_eq!(
            model.uv,
            vec![
                [[0, 0], [whole, 0], [whole / 2, 42 * whole + whole / 4]],
                [[whole / 4, whole * 3 / 4]; 3]
            ]
        );
        assert_eq!(model.bounds(), Some([[-48, -64, 0], [20, 0, 24]]));
        // A part without a mesh is not a model.
        assert!(merged(&[], texture()).is_none());
    }

    #[test]
    fn a_vehicle_reaches_from_its_front_coupler_to_its_tenders_rear() {
        let model = Rc::new(
            merged(&[mesh(vec![[0.0, 0.0, 0.0]], Vec::new())], texture()).expect("a model"),
        );
        let tender = VehicleModel {
            model: Rc::clone(&model),
            lowest: 0.0,
            couplers: Some((7.0, -3.0)),
            tender: None,
            chimneys: Vec::new(),
            lamps: Vec::new(),
        };
        let engine = VehicleModel {
            model: Rc::clone(&model),
            lowest: 0.0,
            couplers: Some((6.0, -10.0)),
            tender: Some((Rc::new(tender), 17.0)),
            chimneys: Vec::new(),
            lamps: Vec::new(),
        };
        // Front coupler to the engine's origin 6, on to the tender's origin
        // 17 more, on to its rear coupler 3.
        assert_eq!(engine.span(), Some(16.0));
        assert_eq!(engine.length(), Some(26.0));
        assert_eq!(
            VehicleModel {
                model,
                lowest: 0.0,
                couplers: None,
                tender: None,
                chimneys: Vec::new(),
                lamps: Vec::new(),
            }
            .length(),
            None
        );
    }

    #[test]
    fn without_an_installation_there_are_no_assets() {
        assert!(Assets::load(Path::new("no-such-installation"), &[]).is_none());
    }

    #[test]
    fn the_originals_buildings_have_parts_that_move_and_what_is_built_on() {
        let Some(home) = std::env::var_os("RT3_HOME").map(PathBuf::from) else {
            eprintln!("RT3_HOME unset; skipping the parts of buildings");
            return;
        };
        let named = ["Oil Well", "Port", "Steel Mill", "Textile Mill"].map(String::from);
        let assets = Assets::load(&home, &named).expect("the installation");
        let of = |name: &str| {
            let model = assets
                .buildings
                .of(client_core::scene::BuildingKind::Building, name);
            let known = model.and_then(|model| assets.buildings.fittings(model));
            known.unwrap_or_else(|| panic!("nothing about {name}"))
        };
        // A pump that goes up and down, birds that go round, and cranes that go in turn.
        let pose = |of: &Fittings, nth: usize, now: f64| {
            let part = &of.parts[nth];
            assert!(part.works.moves(part.part));
            part.works.pose(part.part, now)
        };
        assert_eq!(pose(of("Oil Well"), 0, 720.0), [[0.0; 3], [0.0, 0.0, 6.0]]);
        let birds = pose(of("Port"), 0, 2250.0);
        assert!((birds[0][2] - 90.0).abs() < 0.01 && of("Port").parts[0].hub[2] > 200.0);
        let mill = of("Steel Mill");
        let far = |now: i32| pose(mill, 0, f64::from(now) * 100.0)[1][1].abs();
        assert!(
            (0..1000).map(far).fold(0.0, f32::max) > 100.0,
            "its crane goes"
        );
        for name in ["Port", "Steel Mill", "Textile Mill"] {
            let (walls, later) = of(name).later.as_ref().expect("more walls");
            assert!(!walls.faces.is_empty() && later.later.is_none());
            assert!(!later.chimneys.is_empty(), "{name} smokes more");
        }
        assert!(of("Oil Well").later.is_none());
    }
}
