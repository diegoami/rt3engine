//! The DDS textures of `Data/2D` (`docs/evidence/ui-assets-v1.md`, #143).
//!
//! Every one of the 2,010 shipped files is a 128-byte DDS header followed by
//! one DXT3 image (`width × height` bytes, 16 per 4 × 4 block) and no mip
//! levels: the "mip levels" of a texture are separate files, `<name>_A.dds` at
//! full size, `_B` at half, and so on. This reads that header and decodes the
//! blocks to RGBA. Decoded pixels are never stored in the repository. The
//! texture archives of `Data/3D` hold 1,823 files of the same form
//! ([`three_dp`](crate::three_dp)).

/// The size of the DDS magic plus header.
pub const HEADER_BYTES: usize = 128;

/// A parsed DXT3 texture header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dxt3Header {
    pub width: u32,
    pub height: u32,
    /// The header's mip-map count (0 in every shipped file).
    pub mip_maps: u32,
}

impl Dxt3Header {
    /// Bytes of block data a `width × height` DXT3 image takes.
    pub fn data_bytes(&self) -> usize {
        (self.width as usize).div_ceil(4) * (self.height as usize).div_ceil(4) * 16
    }
}

fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

/// Reads the header of a DXT3 DDS file, or `None` when the magic, the
/// header size, the pixel-format `DXT3` code or the length is not as the
/// shipped files have them.
pub fn read_header(bytes: &[u8]) -> Option<Dxt3Header> {
    if bytes.get(..4)? != b"DDS " || u32_at(bytes, 4)? != 124 {
        return None;
    }
    let header = Dxt3Header {
        height: u32_at(bytes, 12)?,
        width: u32_at(bytes, 16)?,
        mip_maps: u32_at(bytes, 28)?,
    };
    // The pixel format: size 32, flags with FOURCC (4), then `DXT3`.
    if u32_at(bytes, 76)? != 32 || u32_at(bytes, 80)? & 4 == 0 || bytes.get(84..88)? != b"DXT3" {
        return None;
    }
    if header.width == 0 || header.height == 0 {
        return None;
    }
    (bytes.len() == HEADER_BYTES + header.data_bytes()).then_some(header)
}

fn rgb565(value: u16) -> [u8; 3] {
    let r = u32::from(value >> 11) & 31;
    let g = u32::from(value >> 5) & 63;
    let b = u32::from(value) & 31;
    [
        ((r * 255 + 15) / 31) as u8,
        ((g * 255 + 31) / 63) as u8,
        ((b * 255 + 15) / 31) as u8,
    ]
}

/// Decodes a DXT3 file to RGBA8, row-major from the top row. A DXT3 colour
/// block always uses four colours (the two ends and the thirds between them),
/// whatever the order of its two end colours; alpha is four bits a pixel.
pub fn decode(bytes: &[u8]) -> Option<(Dxt3Header, Vec<u8>)> {
    let header = read_header(bytes)?;
    let (width, height) = (header.width as usize, header.height as usize);
    let blocks_wide = width.div_ceil(4);
    let mut pixels = vec![0u8; width * height * 4];
    for (index, block) in bytes[HEADER_BYTES..].as_chunks::<16>().0.iter().enumerate() {
        let (bx, by) = (index % blocks_wide * 4, index / blocks_wide * 4);
        let c0 = u16::from_le_bytes([block[8], block[9]]);
        let c1 = u16::from_le_bytes([block[10], block[11]]);
        let (e0, e1) = (rgb565(c0), rgb565(c1));
        let mut colours = [e0, e1, [0; 3], [0; 3]];
        for channel in 0..3 {
            let (a, b) = (u32::from(e0[channel]), u32::from(e1[channel]));
            colours[2][channel] = ((2 * a + b) / 3) as u8;
            colours[3][channel] = ((a + 2 * b) / 3) as u8;
        }
        let selectors = u32::from_le_bytes([block[12], block[13], block[14], block[15]]);
        for row in 0..4 {
            let alpha_row = u16::from_le_bytes([block[row * 2], block[row * 2 + 1]]);
            for col in 0..4 {
                let (x, y) = (bx + col, by + row);
                if x >= width || y >= height {
                    continue;
                }
                let colour = colours[((selectors >> (2 * (row * 4 + col))) & 3) as usize];
                let alpha = ((alpha_row >> (4 * col)) & 15) as u8 * 17;
                let at = (y * width + x) * 4;
                pixels[at..at + 3].copy_from_slice(&colour);
                pixels[at + 3] = alpha;
            }
        }
    }
    Some((header, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(width: u32, height: u32, blocks: &[[u8; 16]]) -> Vec<u8> {
        let mut bytes = vec![0u8; HEADER_BYTES];
        bytes[..4].copy_from_slice(b"DDS ");
        bytes[4..8].copy_from_slice(&124u32.to_le_bytes());
        bytes[12..16].copy_from_slice(&height.to_le_bytes());
        bytes[16..20].copy_from_slice(&width.to_le_bytes());
        bytes[76..80].copy_from_slice(&32u32.to_le_bytes());
        bytes[80..84].copy_from_slice(&4u32.to_le_bytes());
        bytes[84..88].copy_from_slice(b"DXT3");
        for block in blocks {
            bytes.extend_from_slice(block);
        }
        bytes
    }

    #[test]
    fn reads_the_header_and_checks_the_length() {
        let bytes = file(8, 4, &[[0; 16], [0; 16]]);
        let header = read_header(&bytes).expect("header");
        assert_eq!((header.width, header.height, header.mip_maps), (8, 4, 0));
        assert_eq!(header.data_bytes(), 32);
        assert!(read_header(&bytes[..bytes.len() - 1]).is_none());
        let mut wrong_code = bytes.clone();
        wrong_code[84..88].copy_from_slice(b"DXT5");
        assert!(read_header(&wrong_code).is_none());
        let mut wrong_magic = bytes.clone();
        wrong_magic[0] = b'X';
        assert!(read_header(&wrong_magic).is_none());
    }

    #[test]
    fn decodes_alpha_and_the_four_colour_block() {
        // Alpha: pixel 0 of each row 0, then 15; colours: red and blue ends,
        // selectors 0, 1, 2, 3 across the first row and zeros after.
        let mut block = [0u8; 16];
        block[..8].copy_from_slice(&[0xf0, 0xff, 0xf0, 0xff, 0xf0, 0xff, 0xf0, 0xff]);
        block[8..10].copy_from_slice(&0xf800u16.to_le_bytes());
        block[10..12].copy_from_slice(&0x001fu16.to_le_bytes());
        block[12] = 0b11_10_01_00;
        let (header, pixels) = decode(&file(4, 4, &[block])).expect("decoded");
        assert_eq!((header.width, header.height), (4, 4));
        let pixel = |x: usize, y: usize| &pixels[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4];
        assert_eq!(pixel(0, 0), [255, 0, 0, 0]);
        assert_eq!(pixel(1, 0), [0, 0, 255, 255]);
        assert_eq!(pixel(2, 0), [170, 0, 85, 255]);
        assert_eq!(pixel(3, 0), [85, 0, 170, 255]);
        assert_eq!(pixel(0, 3), [255, 0, 0, 0]);
    }

    #[test]
    fn the_shipped_textures_are_dxt3_without_mip_levels() {
        let Ok(home) = std::env::var("RT3_HOME") else {
            eprintln!("RT3_HOME unset; skipping install-backed DDS check");
            return;
        };
        for (directory, archives, shipped) in [
            (
                "Data/2D",
                &["rt3_2DDS.PK4", "RT3_CoastToCoast.PK4"][..],
                2_010,
            ),
            (
                "Data/3D",
                &["rt3_DDSF.PK4", "rt3_DDSW.PK4", "rt3_Expansion.PK4"][..],
                1_823,
            ),
        ] {
            let data = std::path::Path::new(&home).join(directory);
            let mut count = 0;
            for archive in archives {
                let archive = crate::pk4::Pk4Archive::open(&data.join(archive)).expect("archive");
                for entry in archive
                    .entries()
                    .iter()
                    .filter(|e| e.name.to_ascii_lowercase().ends_with(".dds"))
                {
                    let bytes = archive.read(entry).expect("entry");
                    let header = read_header(&bytes)
                        .unwrap_or_else(|| panic!("{} is not the shipped DXT3 form", entry.name));
                    assert_eq!(header.mip_maps, 0, "{}", entry.name);
                    count += 1;
                }
            }
            assert_eq!(count, shipped, "{directory}");
        }
    }
}
