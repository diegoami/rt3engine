//! The `.3dp` models of `Data/3D` (`docs/evidence/three-dp-v1.md`, #280).
//!
//! A model entry is a 28-byte header — `3DPF`, version 4, a word that is 1
//! in every shipped entry, `3DMD`, the chunk count and an origin — and then
//! that many chunks, the last ending at the entry's last byte. A chunk is a
//! mesh (`INST`) or a light (`LGHT`), and a light never shares an entry with
//! a mesh. A mesh keeps each vertex position once and gives every face three
//! indices, a normal and a texture coordinate for each of its corners, and
//! one more word. An entry may hold several meshes, most often from the one
//! with the most vertices and faces to ones with fewer: they are read as
//! levels of detail of one shape, which the files alone do not establish.
//! The entries named `*_anim.3dp` open otherwise and are refused as not
//! models: [`crate::motions`] reads them. No decoded geometry is stored in the repository.

use std::collections::BTreeMap;
use std::fmt;

/// The container header: the magic, the version, a word, `3DMD`, the chunk
/// count and the origin.
pub const HEADER_BYTES: usize = 28;
/// One face: three indices, three normals, three texture coordinates and a
/// word.
pub const FACE_BYTES: usize = 76;
/// The version of every shipped entry.
pub const VERSION: u16 = 4;

/// A decoded model: what its header says and its chunks in file order.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// The header's three floats: zero for `PlanetL_body`, a light's
    /// position for every light, and for a part that moves the place it
    /// turns about ([`crate::motions`]).
    pub origin: [f32; 3],
    pub chunks: Vec<Chunk>,
}

impl Model {
    /// The model's meshes, in file order.
    pub fn meshes(&self) -> impl Iterator<Item = &Mesh> {
        self.chunks.iter().filter_map(|chunk| match chunk {
            Chunk::Mesh(mesh) => Some(mesh),
            Chunk::Light(_) => None,
        })
    }
}

/// One chunk of a model.
#[derive(Debug, Clone, PartialEq)]
pub enum Chunk {
    Mesh(Mesh),
    Light(Light),
}

/// A mesh: the vertex positions once, and the faces that index them.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    /// Each vertex's position, `f32 × 3`, in the model's own units.
    pub positions: Vec<[f32; 3]>,
    pub faces: Vec<Face>,
}

/// One triangle of a mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    /// Which three vertices: indices into [`Mesh::positions`].
    pub corners: [u32; 3],
    /// A normal for each corner, in the order of `corners`. Every shipped
    /// one is of length 1 or 0.
    pub normals: [[f32; 3]; 3],
    /// A texture coordinate for each corner. They are not limited to 0 to 1.
    pub uv: [[f32; 2]; 3],
    /// The face's last word (assumed to name a material): a small whole
    /// number. Nothing in an entry says what it indexes — a locomotive body
    /// has six of them and one texture.
    pub material: u32,
}

/// A light. Its six floats before the position are read but not understood.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    /// 1 or 2; a light of kind 2 carries three floats after its position.
    pub kind: u32,
    /// Two floats, then four that look like a colour.
    pub values: [f32; 6],
    /// Where the light is: the same three floats as the model's origin, in
    /// every shipped light.
    pub position: [f32; 3],
    /// Three floats after the position, in a light of kind 2 only.
    pub trailing: Option<[f32; 3]>,
}

/// Why an entry is not a model this reader knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadError {
    /// Fewer than [`HEADER_BYTES`] bytes.
    TooShort,
    /// The entry does not open with `3DPF`. The shipped `_anim.3dp` entries
    /// open with `be ba 00 00`.
    NotAModel { first: [u8; 4] },
    /// A header word, or a light's second word, is not what the shipped
    /// entries hold.
    Header {
        offset: usize,
        found: u32,
        expected: u32,
    },
    /// A chunk whose tag is neither `INST` nor `LGHT`.
    UnknownChunk { offset: usize, tag: [u8; 4] },
    /// A light of a kind other than 1 and 2, whose length is not known.
    UnknownLight { chunk: usize, kind: u32 },
    /// The entry ends at `offset` inside what a chunk holds, which needs
    /// `needed` bytes.
    Truncated { offset: usize, needed: usize },
    /// Bytes follow the last chunk the header counts.
    Trailing { offset: usize },
    /// A face names a vertex its mesh does not have.
    Index {
        chunk: usize,
        face: usize,
        index: u32,
        vertices: usize,
    },
}

/// The four bytes of `bytes` as hex, separated by spaces.
pub fn hex(bytes: [u8; 4]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn text(bytes: [u8; 4]) -> String {
    String::from_utf8_lossy(&bytes).replace('\0', ".")
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            ReadError::TooShort => {
                write!(f, "a model entry is at least {HEADER_BYTES} bytes")
            }
            ReadError::NotAModel { first } => {
                write!(f, "not a model: it opens with {} 3DPF", hex(first))
            }
            ReadError::Header {
                offset,
                found,
                expected,
            } => {
                write!(f, "the word at byte {offset} is {found}, not {expected}")
            }
            ReadError::UnknownChunk { offset, tag } => {
                write!(f, "unknown chunk {} at byte {offset}", text(tag))
            }
            ReadError::UnknownLight { chunk, kind } => {
                write!(f, "a light of kind {kind} in chunk {chunk}, not 1 or 2")
            }
            ReadError::Truncated { offset, needed } => write!(
                f,
                "the entry ends at byte {offset} inside a chunk that needs {needed}"
            ),
            ReadError::Trailing { offset } => {
                write!(f, "bytes follow the last counted chunk, from byte {offset}")
            }
            ReadError::Index {
                chunk,
                face,
                index,
                vertices,
            } => write!(
                f,
                "face {face} of chunk {chunk} names vertex {index} of {vertices}"
            ),
        }
    }
}

/// The four bytes at `offset`: every field is a little-endian word.
fn word(bytes: &[u8], offset: usize) -> Result<[u8; 4], ReadError> {
    let end = offset + 4;
    bytes
        .get(offset..end)
        .and_then(|found| <[u8; 4]>::try_from(found).ok())
        .ok_or(ReadError::Truncated {
            offset: bytes.len(),
            needed: end,
        })
}

/// A count no entry could hold.
const IMPOSSIBLE: ReadError = ReadError::Truncated {
    offset: 0,
    needed: usize::MAX,
};

/// The box a mesh's positions span: its least and its greatest corner. A
/// mesh without positions spans the greatest and the least float.
fn box_of(mesh: &Mesh) -> [[f32; 3]; 2] {
    let mut span = [[f32::MAX; 3], [f32::MIN; 3]];
    for position in &mesh.positions {
        for axis in 0..3 {
            span[0][axis] = span[0][axis].min(position[axis]);
            span[1][axis] = span[1][axis].max(position[axis]);
        }
    }
    span
}

/// How far `mesh`'s box lies from `base`, in parts of `base`'s longest
/// side; zero when `base` has no side.
fn shift(base: &[[f32; 3]; 2], mesh: &Mesh) -> f32 {
    let longest = (0..3)
        .map(|axis| base[1][axis] - base[0][axis])
        .fold(0.0f32, f32::max);
    if longest <= 0.0 {
        return 0.0;
    }
    let found = box_of(mesh);
    (0..2)
        .flat_map(|side| (0..3).map(move |axis| (side, axis)))
        .map(|(side, axis)| (found[side][axis] - base[side][axis]).abs())
        .fold(0.0f32, f32::max)
        / longest
}

/// Reads the mesh chunk at `at`: the mesh, and where it ends.
fn read_mesh(bytes: &[u8], at: usize, chunk: usize) -> Result<(Mesh, usize), ReadError> {
    let vertices = u32::from_le_bytes(word(bytes, at + 4)?) as usize;
    let faces = u32::from_le_bytes(word(bytes, at + 8)?) as usize;
    let size = vertices
        .checked_mul(12)
        .and_then(|positions| {
            faces
                .checked_mul(FACE_BYTES)
                .and_then(|f| positions.checked_add(f))
        })
        .and_then(|body| body.checked_add(12))
        .and_then(|size| at.checked_add(size))
        .ok_or(IMPOSSIBLE)?;
    if size > bytes.len() {
        return Err(ReadError::Truncated {
            offset: bytes.len(),
            needed: size,
        });
    }
    let mut positions = Vec::with_capacity(vertices);
    for vertex in 0..vertices {
        let at = at + 12 + 12 * vertex;
        positions.push([
            f32::from_le_bytes(word(bytes, at)?),
            f32::from_le_bytes(word(bytes, at + 4)?),
            f32::from_le_bytes(word(bytes, at + 8)?),
        ]);
    }
    let first_face = at + 12 + 12 * vertices;
    let mut triangles = Vec::with_capacity(faces);
    for index in 0..faces {
        let at = first_face + index * FACE_BYTES;
        let mut corners = [0u32; 3];
        for (side, corner) in corners.iter_mut().enumerate() {
            let found = u32::from_le_bytes(word(bytes, at + 4 * side)?);
            if found as usize >= vertices {
                return Err(ReadError::Index {
                    chunk,
                    face: index,
                    index: found,
                    vertices,
                });
            }
            *corner = found;
        }
        let mut normals = [[0.0f32; 3]; 3];
        for (side, normal) in normals.iter_mut().enumerate() {
            for (axis, value) in normal.iter_mut().enumerate() {
                *value = f32::from_le_bytes(word(bytes, at + 12 + 12 * side + 4 * axis)?);
            }
        }
        let mut uv = [[0.0f32; 2]; 3];
        for (side, coordinate) in uv.iter_mut().enumerate() {
            for (axis, value) in coordinate.iter_mut().enumerate() {
                *value = f32::from_le_bytes(word(bytes, at + 48 + 8 * side + 4 * axis)?);
            }
        }
        triangles.push(Face {
            corners,
            normals,
            uv,
            material: u32::from_le_bytes(word(bytes, at + 72)?),
        });
    }
    let mesh = Mesh {
        positions,
        faces: triangles,
    };
    Ok((mesh, size))
}

/// Reads the light chunk at `at`: the light, and where it ends.
fn read_light(bytes: &[u8], at: usize, chunk: usize) -> Result<(Light, usize), ReadError> {
    let kind = u32::from_le_bytes(word(bytes, at + 4)?);
    let second = u32::from_le_bytes(word(bytes, at + 8)?);
    if second != 0 {
        return Err(ReadError::Header {
            offset: at + 8,
            found: second,
            expected: 0,
        });
    }
    let floats = match kind {
        1 => 9,
        2 => 12,
        kind => return Err(ReadError::UnknownLight { chunk, kind }),
    };
    let end = at + 12 + 4 * floats;
    if end > bytes.len() {
        return Err(ReadError::Truncated {
            offset: bytes.len(),
            needed: end,
        });
    }
    let value = |index: usize| Ok(f32::from_le_bytes(word(bytes, at + 12 + 4 * index)?));
    let mut values = [0.0f32; 6];
    for (index, slot) in values.iter_mut().enumerate() {
        *slot = value(index)?;
    }
    let position = [value(6)?, value(7)?, value(8)?];
    let trailing = if kind == 2 {
        Some([value(9)?, value(10)?, value(11)?])
    } else {
        None
    };
    let light = Light {
        kind,
        values,
        position,
        trailing,
    };
    Ok((light, end))
}

/// Reads a `.3dp` model entry. Every byte is accounted for — a chunk the
/// reader does not know, a count the entry cannot hold, a face naming a
/// missing vertex or bytes past the last chunk is an error naming its
/// place — so what it returns is safe to index.
pub fn read(bytes: &[u8]) -> Result<Model, ReadError> {
    let Some(header) = bytes.get(..HEADER_BYTES) else {
        return Err(ReadError::TooShort);
    };
    if header[0..4] != *b"3DPF" {
        return Err(ReadError::NotAModel {
            first: [header[0], header[1], header[2], header[3]],
        });
    }
    let version = word(bytes, 4)?;
    for (offset, found, expected) in [
        (
            4,
            u32::from(u16::from_le_bytes([version[0], version[1]])),
            u32::from(VERSION),
        ),
        (
            6,
            u32::from(u16::from_le_bytes([version[2], version[3]])),
            1,
        ),
    ] {
        if found != expected {
            return Err(ReadError::Header {
                offset,
                found,
                expected,
            });
        }
    }
    let marker = word(bytes, 8)?;
    if marker != *b"3DMD" {
        return Err(ReadError::Header {
            offset: 8,
            found: u32::from_le_bytes(marker),
            expected: u32::from_le_bytes(*b"3DMD"),
        });
    }
    let count = u32::from_le_bytes(word(bytes, 12)?);
    let origin = [
        f32::from_le_bytes(word(bytes, 16)?),
        f32::from_le_bytes(word(bytes, 20)?),
        f32::from_le_bytes(word(bytes, 24)?),
    ];
    let mut offset = HEADER_BYTES;
    let mut chunks = Vec::new();
    for _ in 0..count {
        let tag = word(bytes, offset)?;
        let (chunk, end) = match &tag {
            b"INST" => {
                let (mesh, end) = read_mesh(bytes, offset, chunks.len())?;
                (Chunk::Mesh(mesh), end)
            }
            b"LGHT" => {
                let (light, end) = read_light(bytes, offset, chunks.len())?;
                (Chunk::Light(light), end)
            }
            tag => return Err(ReadError::UnknownChunk { offset, tag: *tag }),
        };
        chunks.push(chunk);
        offset = end;
    }
    if offset == bytes.len() {
        Ok(Model { origin, chunks })
    } else {
        Err(ReadError::Trailing { offset })
    }
}

/// The thresholds of [`Survey::moved`]: a part of a hundred, two, five, ten
/// and twenty-five of the first mesh's longest side.
pub const MOVED_THRESHOLDS: [f32; 5] = [0.01, 0.02, 0.05, 0.10, 0.25];

/// The least and the greatest value seen, in fixed units of the caller's
/// choosing; empty until one was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    least: i64,
    greatest: i64,
}

impl Span {
    const EMPTY: Span = Span {
        least: i64::MAX,
        greatest: i64::MIN,
    };

    fn see(&mut self, value: i64) {
        self.least = self.least.min(value);
        self.greatest = self.greatest.max(value);
    }

    fn get(&self) -> Option<(i64, i64)> {
        (self.least <= self.greatest).then_some((self.least, self.greatest))
    }
}

impl Default for Span {
    fn default() -> Span {
        Span::EMPTY
    }
}

/// What a set of `.3dp` entries holds, counted (metadata only).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Survey {
    /// Every entry offered, a model or not.
    pub entries: usize,
    pub models: usize,
    /// The entries refused as not models, by the four bytes they open with.
    pub not_models: BTreeMap<[u8; 4], usize>,
    pub meshes: usize,
    pub vertices: usize,
    pub faces: usize,
    /// Lights of kind 1 and of kind 2.
    pub lights: [usize; 2],
    /// Lights whose position is not their model's origin.
    pub lights_off_origin: usize,
    /// Lights in an entry that holds more than one chunk.
    pub lights_sharing_an_entry: usize,
    /// Models by the number of chunks they hold.
    pub models_by_chunks: BTreeMap<usize, usize>,
    /// Models whose every mesh is one point and no face.
    pub point_models: usize,
    /// The models in which a mesh holds more vertices than the mesh before
    /// it, each named once, in the order offered.
    pub rising: Vec<String>,
    /// The meshes after the first of the models that are not points.
    pub later_meshes: usize,
    /// How many of those meshes lie in a box that moves from their model's
    /// first mesh's box by more than [`MOVED_THRESHOLDS`], each.
    pub moved: [usize; 5],
    /// The length of a corner's normal, in hundred-thousandths of a unit.
    normal: Span,
    /// A corner's texture coordinate, in hundredths.
    u: Span,
    v: Span,
    /// A face's last word, as read.
    last_word: Span,
}

impl Survey {
    /// The least and the greatest length of a corner's normal over every
    /// face read, in hundred-thousandths of a unit.
    pub fn normal_lengths(&self) -> Option<(i64, i64)> {
        self.normal.get()
    }

    /// The least and the greatest of a face's last word over every face
    /// read.
    pub fn last_words(&self) -> Option<(i64, i64)> {
        self.last_word.get()
    }

    /// The least and the greatest texture coordinate over every face read,
    /// `u` then `v`, each in hundredths.
    pub fn texture_coordinates(&self) -> Option<((i64, i64), (i64, i64))> {
        Some((self.u.get()?, self.v.get()?))
    }

    /// Counts the entry `name`, whose bytes are `bytes`. A model is counted
    /// in full, and an entry the reader refuses as not a model is counted by
    /// what it opens with; any other refusal is returned and nothing is
    /// counted.
    pub fn add(&mut self, name: &str, bytes: &[u8]) -> Result<(), ReadError> {
        let model = match read(bytes) {
            Ok(model) => model,
            Err(ReadError::NotAModel { first }) => {
                self.entries += 1;
                *self.not_models.entry(first).or_default() += 1;
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        self.entries += 1;
        self.models += 1;
        *self.models_by_chunks.entry(model.chunks.len()).or_default() += 1;
        for chunk in &model.chunks {
            let Chunk::Light(light) = chunk else {
                continue;
            };
            self.lights[light.kind as usize - 1] += 1;
            if light.position != model.origin {
                self.lights_off_origin += 1;
            }
            if model.chunks.len() > 1 {
                self.lights_sharing_an_entry += 1;
            }
        }
        let meshes: Vec<&Mesh> = model.meshes().collect();
        for mesh in &meshes {
            self.meshes += 1;
            self.vertices += mesh.positions.len();
            self.faces += mesh.faces.len();
            for face in &mesh.faces {
                self.last_word.see(i64::from(face.material));
                for normal in &face.normals {
                    let squared =
                        normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2];
                    self.normal.see((squared.sqrt() * 100_000.0).round() as i64);
                }
                for coordinate in &face.uv {
                    self.u.see((coordinate[0] * 100.0).round() as i64);
                    self.v.see((coordinate[1] * 100.0).round() as i64);
                }
            }
        }
        // A model of points has no box to compare. A light has no mesh at
        // all, and is not a model of points.
        let Some(first) = meshes.first().copied() else {
            return Ok(());
        };
        if meshes
            .iter()
            .all(|mesh| mesh.positions.len() == 1 && mesh.faces.is_empty())
        {
            self.point_models += 1;
            return Ok(());
        }
        let base = box_of(first);
        for (index, mesh) in meshes.iter().enumerate().skip(1) {
            self.later_meshes += 1;
            if mesh.positions.len() > meshes[index - 1].positions.len()
                && self.rising.last().map(String::as_str) != Some(name)
            {
                self.rising.push(name.to_string());
            }
            let found = shift(&base, mesh);
            for (count, limit) in self.moved.iter_mut().zip(MOVED_THRESHOLDS) {
                if found > limit {
                    *count += 1;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes32(value: u32) -> [u8; 4] {
        value.to_le_bytes()
    }

    /// An `INST` chunk of `positions` and `faces` — each its three corners
    /// and its last word — with corner `c` of every face carrying the
    /// normal `(0, 1, c)` and the coordinate `(c, corner 0)`.
    fn mesh(positions: &[[f32; 3]], faces: &[([u32; 3], u32)]) -> Vec<u8> {
        let mut out = b"INST".to_vec();
        out.extend_from_slice(&bytes32(positions.len() as u32));
        out.extend_from_slice(&bytes32(faces.len() as u32));
        for position in positions {
            for value in position {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        for (corners, last) in faces {
            for corner in corners {
                out.extend_from_slice(&bytes32(*corner));
            }
            for side in 0..3u32 {
                out.extend_from_slice(&0.0f32.to_le_bytes());
                out.extend_from_slice(&1.0f32.to_le_bytes());
                out.extend_from_slice(&(side as f32).to_le_bytes());
            }
            for corner in corners {
                out.extend_from_slice(&(*corner as f32).to_le_bytes());
                out.extend_from_slice(&0.0f32.to_le_bytes());
            }
            out.extend_from_slice(&bytes32(*last));
        }
        out
    }

    /// An `LGHT` chunk of `kind`: `values`, then the position `1, 2, 3`, then
    /// `4, 5, 6` for a light of kind 2.
    fn light(kind: u32, values: [f32; 6]) -> Vec<u8> {
        let mut out = b"LGHT".to_vec();
        out.extend_from_slice(&bytes32(kind));
        out.extend_from_slice(&bytes32(0));
        for value in values {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for value in [1.0f32, 2.0, 3.0] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        if kind == 2 {
            for value in [4.0f32, 5.0, 6.0] {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        out
    }

    /// A model of `chunks` whose origin is `7, 8, 9`.
    fn model(chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut out = b"3DPF".to_vec();
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(b"3DMD");
        out.extend_from_slice(&bytes32(chunks.len() as u32));
        for value in [7.0f32, 8.0, 9.0] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for chunk in chunks {
            out.extend_from_slice(chunk);
        }
        out
    }

    fn sample() -> Vec<u8> {
        model(&[
            mesh(
                &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
                &[([0, 1, 2], 2)],
            ),
            light(1, [0.0; 6]),
            light(2, [35.0, 50.0, 0.2, 1.0, 0.9, 0.7]),
        ])
    }

    #[test]
    fn reads_the_header_a_mesh_and_both_kinds_of_light() {
        let model = read(&sample()).expect("a model");
        assert_eq!(model.origin, [7.0, 8.0, 9.0]);
        assert_eq!(model.chunks.len(), 3);
        let Chunk::Mesh(mesh) = &model.chunks[0] else {
            panic!("the first chunk is the mesh");
        };
        assert_eq!(
            mesh.positions,
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]
        );
        assert_eq!(mesh.faces.len(), 1);
        let face = mesh.faces[0];
        assert_eq!(face.corners, [0, 1, 2]);
        assert_eq!(face.material, 2);
        assert_eq!(face.normals[2], [0.0, 1.0, 2.0]);
        assert_eq!(face.uv, [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0]]);
        let Chunk::Light(light) = &model.chunks[1] else {
            panic!("the second chunk is a light");
        };
        assert_eq!(light.kind, 1);
        assert_eq!(light.position, [1.0, 2.0, 3.0]);
        assert_eq!(light.trailing, None);
        let Chunk::Light(light) = &model.chunks[2] else {
            panic!("the third chunk is a light");
        };
        assert_eq!(
            (light.kind, light.values, light.trailing),
            (2, [35.0, 50.0, 0.2, 1.0, 0.9, 0.7], Some([4.0, 5.0, 6.0]))
        );
        assert_eq!(model.meshes().count(), 1);
        // 28 + (12 + 3 × 12 + 76) + 48 + 60.
        assert_eq!(sample().len(), 260);
    }

    #[test]
    fn every_byte_is_accounted_for() {
        let bytes = sample();
        for shorter in 0..bytes.len() {
            assert!(
                read(&bytes[..shorter]).is_err(),
                "{shorter} bytes read as a whole model"
            );
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(read(&longer), Err(ReadError::Trailing { offset: 260 }));
        assert_eq!(read(&bytes[..27]), Err(ReadError::TooShort));
        // A header that counts two chunks of three: the third is left over.
        let mut counted = bytes.clone();
        counted[12..16].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(read(&counted), Err(ReadError::Trailing { offset: 200 }));
    }

    #[test]
    fn a_truncated_chunk_is_named_by_what_it_needs() {
        let bytes = model(&[mesh(&[[0.0; 3]; 4], &[([0, 1, 2], 0), ([0, 2, 3], 0)])]);
        let whole = read(&bytes).expect("a model");
        assert_eq!(whole.meshes().next().expect("a mesh").faces.len(), 2);
        // The whole second face cut off; half of it; and inside the counts
        // themselves, where the face count's word needs two more bytes.
        for (shorter, needed) in [
            (bytes.len() - 1, bytes.len()),
            (bytes.len() - 76, bytes.len()),
            (HEADER_BYTES + 10, HEADER_BYTES + 12),
        ] {
            match read(&bytes[..shorter]) {
                Err(ReadError::Truncated {
                    offset,
                    needed: found,
                }) => assert_eq!((offset, found), (shorter, needed)),
                other => panic!("{shorter} bytes: {other:?}"),
            }
        }
        // A count no entry could hold is refused before anything is read
        // from it.
        let mut absurd = model(&[mesh(&[[0.0; 3]; 1], &[])]);
        absurd[HEADER_BYTES + 8..HEADER_BYTES + 12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(read(&absurd), Err(ReadError::Truncated { .. })));
    }

    #[test]
    fn another_container_and_other_header_words_are_refused_by_name() {
        let mut other = sample();
        other[..4].copy_from_slice(&[0xbe, 0xba, 0x00, 0x00]);
        assert_eq!(
            read(&other),
            Err(ReadError::NotAModel {
                first: [0xbe, 0xba, 0x00, 0x00]
            })
        );
        let mut version = sample();
        version[4..6].copy_from_slice(&5u16.to_le_bytes());
        assert_eq!(
            read(&version),
            Err(ReadError::Header {
                offset: 4,
                found: 5,
                expected: 4
            })
        );
        let mut word = sample();
        word[6..8].copy_from_slice(&2u16.to_le_bytes());
        assert_eq!(
            read(&word),
            Err(ReadError::Header {
                offset: 6,
                found: 2,
                expected: 1
            })
        );
        let mut marker = sample();
        marker[11] = b'X';
        assert_eq!(
            read(&marker),
            Err(ReadError::Header {
                offset: 8,
                found: u32::from_le_bytes(*b"3DMX"),
                expected: u32::from_le_bytes(*b"3DMD"),
            })
        );
        // A light's second word is 0 in every shipped light.
        let mut second = model(&[light(1, [0.0; 6])]);
        let at = HEADER_BYTES + 8;
        second[at..at + 4].copy_from_slice(&1u32.to_le_bytes());
        assert_eq!(
            read(&second),
            Err(ReadError::Header {
                offset: at,
                found: 1,
                expected: 0
            })
        );
    }

    #[test]
    fn a_chunk_or_light_this_reader_does_not_know_is_reported_with_its_place() {
        let mut unknown = model(&[mesh(&[[0.0; 3]; 3], &[([0, 1, 2], 0)]), light(1, [0.0; 6])]);
        let at = HEADER_BYTES + 12 + 36 + 76;
        unknown[at..at + 4].copy_from_slice(b"BOGU");
        let error = read(&unknown).expect_err("unknown chunk");
        assert_eq!(
            error,
            ReadError::UnknownChunk {
                offset: at,
                tag: *b"BOGU"
            }
        );
        assert_eq!(error.to_string(), "unknown chunk BOGU at byte 152");
        // A light of a kind whose length is not known is not guessed at.
        assert_eq!(
            read(&model(&[light(3, [0.0; 6])])),
            Err(ReadError::UnknownLight { chunk: 0, kind: 3 })
        );
    }

    #[test]
    fn a_face_may_not_name_a_vertex_its_mesh_lacks() {
        let bytes = model(&[mesh(
            &[[0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]],
            &[([0, 1, 2], 0), ([0, 3, 1], 0)],
        )]);
        assert_eq!(
            read(&bytes),
            Err(ReadError::Index {
                chunk: 0,
                face: 1,
                index: 3,
                vertices: 3
            })
        );
    }

    #[test]
    fn the_chunks_keep_their_file_order_and_a_mesh_may_be_empty() {
        let bytes = model(&[
            mesh(&[[0.0; 3]; 4], &[([0, 1, 2], 0)]),
            mesh(&[], &[]),
            mesh(&[[0.0; 3]; 3], &[([0, 1, 2], 1)]),
        ]);
        let decoded = read(&bytes).expect("a model");
        let sizes: Vec<(usize, usize)> = decoded
            .meshes()
            .map(|mesh| (mesh.positions.len(), mesh.faces.len()))
            .collect();
        assert_eq!(sizes, [(4, 1), (0, 0), (3, 1)]);
        assert_eq!(model(&[]).len(), HEADER_BYTES);
        let empty = read(&model(&[])).expect("a model");
        assert!(
            empty.chunks.is_empty(),
            "a header alone is a model of no chunks"
        );
    }

    #[test]
    fn a_survey_counts_what_it_is_given_and_returns_what_it_cannot_read() {
        let mut survey = Survey::default();
        let wide = mesh(
            &[[0.0; 3], [100.0, 0.0, 0.0], [0.0, 100.0, 0.0]],
            &[([0, 1, 2], 0)],
        );
        let near = mesh(
            &[[0.0; 3], [99.0, 0.0, 0.0], [0.0, 99.0, 0.0]],
            &[([0, 1, 2], 0)],
        );
        let far = mesh(
            &[[0.0; 3], [50.0, 0.0, 0.0], [0.0, 50.0, 0.0]],
            &[([0, 1, 2], 0)],
        );
        // Three meshes of three vertices: the second's box is 1 % from the
        // first's, which is beyond none of the thresholds; the third's is
        // half, beyond all of them.
        let boxes = model(&[wide.clone(), near, far]);
        // Three meshes of three, two and four vertices: the third rises, and
        // the two later boxes lie a whole side from the first.
        let rising = model(&[
            wide,
            mesh(&[[0.0; 3]; 2], &[([0, 1, 0], 0)]),
            mesh(&[[0.0; 3]; 4], &[([0, 1, 2], 0)]),
        ]);
        for (name, bytes) in [
            ("a.3dp", boxes.as_slice()),
            ("b.3dp", rising.as_slice()),
            (
                "p.3dp",
                model(&[mesh(&[[1.0; 3]], &[]), mesh(&[[2.0; 3]], &[])]).as_slice(),
            ),
            ("l.3dp", model(&[light(2, [0.0; 6])]).as_slice()),
        ] {
            survey.add(name, bytes).expect("counted");
        }
        assert_eq!(survey.entries, 4);
        let mut anim = sample();
        anim[..4].copy_from_slice(&[0xbe, 0xba, 0x00, 0x00]);
        assert_eq!(survey.add("x_anim.3dp", &anim), Ok(()));
        let mut broken = model(&[mesh(&[[0.0; 3]; 3], &[([0, 1, 2], 0)])]);
        broken.push(0);
        assert_eq!(
            survey.add("y.3dp", &broken),
            Err(ReadError::Trailing { offset: 152 })
        );
        assert_eq!(
            survey.entries, 5,
            "the entry that could not be read is not counted"
        );
        // The light sits at `1, 2, 3` and its model's origin is `7, 8, 9`.
        assert_eq!(
            survey,
            Survey {
                entries: 5,
                models: 4,
                not_models: [([0xbe, 0xba, 0x00, 0x00], 1)].into_iter().collect(),
                meshes: 8,
                vertices: 20,
                faces: 6,
                lights: [0, 1],
                lights_off_origin: 1,
                lights_sharing_an_entry: 0,
                models_by_chunks: [(1, 1), (2, 1), (3, 2)].into_iter().collect(),
                point_models: 1,
                rising: ["b.3dp"].map(String::from).to_vec(),
                later_meshes: 4,
                moved: [3, 3, 3, 3, 3],
                // Normals `(0, 1, c)`: of length 1, √2 and √5; coordinates
                // `c` from 0 to 2, and 0.
                normal: Span {
                    least: 100_000,
                    greatest: 223_607,
                },
                u: Span {
                    least: 0,
                    greatest: 200,
                },
                v: Span {
                    least: 0,
                    greatest: 0,
                },
                last_word: Span {
                    least: 0,
                    greatest: 0
                },
            }
        );
    }

    #[test]
    fn every_shipped_model_entry_reads_to_its_last_byte() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed .3dp corpus check");
            return;
        };
        use crate::pk4::Pk4Archive;
        use std::path::Path;
        let data = Path::new(&home).join("Data/3D");
        let mut survey = Survey::default();
        let mut named = BTreeMap::new();
        for archive in ["rt3_3DPF.PK4", "rt3_3DPW.PK4", "rt3_Expansion.PK4"] {
            let archive = Pk4Archive::open(&data.join(archive)).expect("archive");
            for entry in archive
                .entries()
                .iter()
                .filter(|e| e.name.to_ascii_lowercase().ends_with(".3dp"))
            {
                let bytes = archive.read(entry).expect("entry");
                survey
                    .add(&entry.name, &bytes)
                    .unwrap_or_else(|error| panic!("{}: {error}", entry.name));
                match entry.name.as_str() {
                    "PlanetL_body.3dp"
                    | "PlanetL_bogie1.3dp"
                    | "PlanetL_bogie2.3dp"
                    | "PlanetL_bogie3.3dp"
                    | "PlanetL_bogie4.3dp"
                    | "boxA_body.3dp"
                    | "ClpbrdStationSml_body.3dp" => {
                        let model = read(&bytes).expect("a model");
                        let counts: Vec<(usize, usize)> = model
                            .meshes()
                            .map(|mesh| (mesh.positions.len(), mesh.faces.len()))
                            .collect();
                        named.insert(entry.name.clone(), counts);
                    }
                    _ => {}
                }
            }
        }
        assert_eq!(
            survey,
            Survey {
                entries: 3_459,
                models: 3_433,
                not_models: [([0xbe, 0xba, 0x00, 0x00], 26)].into_iter().collect(),
                meshes: 5_300,
                vertices: 312_611,
                faces: 268_581,
                lights: [375, 282],
                lights_off_origin: 0,
                lights_sharing_an_entry: 0,
                models_by_chunks: [
                    (1, 2_214),
                    (2, 718),
                    (3, 73),
                    (4, 59),
                    (5, 366),
                    (6, 1),
                    (7, 1),
                    (9, 1),
                ]
                .into_iter()
                .collect(),
                point_models: 563,
                rising: [
                    "C132L_truck1.3dp",
                    "C132L_truck2.3dp",
                    "Chemicalplant_Body.3dp",
                    "FairlieL_truck1.3dp",
                    "FairlieL_truck2.3dp",
                    "flatB_CargoModel04.3dp",
                    "flatD_CargoModel02.3dp",
                    "PersianHouse104_body.3dp",
                    "RetailLrg_body.3dp",
                    "V200L_Body.3dp",
                    "dead2_1A_body.3dp",
                    "dead2_2A_body.3dp",
                    "dead2_3A_body.3dp",
                    "dead2_4A_body.3dp",
                    "PropellerSmall_Body.3dp",
                ]
                .map(String::from)
                .to_vec(),
                later_meshes: 2_218,
                moved: [1_509, 1_336, 993, 610, 294],
                // Every corner's normal is of length 0 or 1 to within one
                // part in ten thousand; coordinates run far outside 0 to 1.
                normal: Span {
                    least: 0,
                    greatest: 100_009,
                },
                u: Span {
                    least: -510,
                    greatest: 2_393,
                },
                v: Span {
                    least: -792,
                    greatest: 4_242,
                },
                // A face's last word is a small whole number.
                last_word: Span {
                    least: 0,
                    greatest: 81,
                },
            }
        );
        let mut counts = |name: &str| named.remove(name).expect("a named model");
        assert_eq!(
            counts("PlanetL_body.3dp"),
            [(375, 406), (184, 205), (112, 102), (67, 50), (35, 27)]
        );
        assert_eq!(
            counts("boxA_body.3dp"),
            [(50, 46), (26, 28), (10, 14), (8, 8), (8, 6)]
        );
        assert_eq!(
            counts("ClpbrdStationSml_body.3dp"),
            [(128, 108), (90, 62), (62, 34), (18, 14), (16, 12)]
        );
        for bogie in [
            "PlanetL_bogie1.3dp",
            "PlanetL_bogie2.3dp",
            "PlanetL_bogie3.3dp",
            "PlanetL_bogie4.3dp",
        ] {
            assert_eq!(counts(bogie), [(16, 8)], "{bogie}");
        }
    }
}
