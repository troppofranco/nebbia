// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Windows `.ico` and macOS `.icns` files made of PNG images, rendered from
//! the branding SVGs. Both formats are a small directory in front of the
//! images; PNG entries are read by Windows Vista and later and by macOS
//! 10.7 and later.

use anyhow::{Result, ensure};

use crate::branding::render_png;

/// An `.ico` with one square PNG per size (each at most 256).
pub fn ico(svg: &[u8], sizes: &[u32]) -> Result<Vec<u8>> {
    let images = sizes
        .iter()
        .map(|&s| {
            ensure!(
                (1..=256).contains(&s),
                "ICO sizes go from 1 to 256, not {s}"
            );
            Ok((s, render_png(svg, s, s)?))
        })
        .collect::<Result<Vec<_>>>()?;
    let count = u16::try_from(images.len())?;
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    let mut offset = 6 + 16 * u32::from(count);
    for (size, png) in &images {
        // 256 is written as 0.
        let side = u8::try_from(*size % 256)?;
        out.extend_from_slice(&[side, side, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&u32::try_from(png.len())?.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += u32::try_from(png.len())?;
    }
    for (_, png) in images {
        out.extend_from_slice(&png);
    }
    Ok(out)
}

/// ICNS element types for PNG data and their pixel sizes (the @2x types
/// are the double of their point size).
const ICNS_TYPES: &[(&[u8; 4], u32)] = &[
    (b"icp4", 16),
    (b"icp5", 32),
    (b"ic11", 32),
    (b"ic12", 64),
    (b"ic07", 128),
    (b"ic13", 256),
    (b"ic08", 256),
    (b"ic14", 512),
    (b"ic09", 512),
    (b"ic10", 1024),
];

/// An `.icns` with every size from 16 to 1024 pixels.
pub fn icns(svg: &[u8]) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    for (kind, size) in ICNS_TYPES {
        let png = render_png(svg, *size, *size)?;
        body.extend_from_slice(*kind);
        body.extend_from_slice(&u32::try_from(png.len() + 8)?.to_be_bytes());
        body.extend_from_slice(&png);
    }
    let mut out = Vec::with_capacity(body.len() + 8);
    out.extend_from_slice(b"icns");
    out.extend_from_slice(&u32::try_from(body.len() + 8)?.to_be_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><circle cx="5" cy="5" r="5" fill="#336"/></svg>"##;
    const PNG_MAGIC: &[u8] = b"\x89PNG";

    fn u16le(b: &[u8], at: usize) -> u16 {
        u16::from_le_bytes([b[at], b[at + 1]])
    }
    fn u32le(b: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
    }
    fn u32be(b: &[u8], at: usize) -> u32 {
        u32::from_be_bytes(b[at..at + 4].try_into().unwrap())
    }

    #[test]
    fn ico_directory_points_at_pngs() {
        let data = ico(SVG, &[16, 256]).unwrap();
        assert_eq!(
            (u16le(&data, 0), u16le(&data, 2), u16le(&data, 4)),
            (0, 1, 2)
        );
        let mut end = 6 + 32;
        for (i, side) in [16u8, 0].into_iter().enumerate() {
            let entry = 6 + 16 * i;
            assert_eq!(data[entry], side);
            let (len, off) = (u32le(&data, entry + 8), u32le(&data, entry + 12));
            assert_eq!(off as usize, end);
            assert_eq!(&data[end..end + 4], PNG_MAGIC);
            end += len as usize;
        }
        assert_eq!(end, data.len());
        assert!(ico(SVG, &[512]).is_err());
    }

    #[test]
    fn icns_elements_cover_the_file() {
        let data = icns(SVG).unwrap();
        assert_eq!(&data[..4], b"icns");
        assert_eq!(u32be(&data, 4) as usize, data.len());
        let mut at = 8;
        let mut kinds = Vec::new();
        while at < data.len() {
            kinds.push(data[at..at + 4].to_vec());
            assert_eq!(&data[at + 8..at + 12], PNG_MAGIC);
            at += u32be(&data, at + 4) as usize;
        }
        assert_eq!(at, data.len());
        assert_eq!(kinds.len(), ICNS_TYPES.len());
    }
}
