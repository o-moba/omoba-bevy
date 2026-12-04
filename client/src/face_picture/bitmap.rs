use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageFormat, ImageSampler, ImageType},
    prelude::Image,
};

use super::{EDGE, MAX_FILE, PickError};

/// Read the EXIF orientation from the first TIFF directory of a JPEG/PNG.
fn orientation(tiff: &[u8]) -> Option<u16> {
    let little = match tiff.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let word = |pos: usize| -> Option<u16> {
        let b = tiff.get(pos..pos.checked_add(2)?)?.try_into().ok()?;
        Some(if little {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let long = |pos: usize| -> Option<u32> {
        let b = tiff.get(pos..pos.checked_add(4)?)?.try_into().ok()?;
        Some(if little {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    };
    if word(2)? != 42 {
        return None;
    }
    let at = usize::try_from(long(4)?).ok()?;
    for entry in tiff
        .get(at.checked_add(2)?..)?
        .chunks_exact(12)
        .take(usize::from(word(at)?))
    {
        let u16_at = |i| {
            if little {
                u16::from_le_bytes([entry[i], entry[i + 1]])
            } else {
                u16::from_be_bytes([entry[i], entry[i + 1]])
            }
        };
        if u16_at(0) == 0x112
            && u16_at(2) == 3
            && entry[4..8] == if little { [1, 0, 0, 0] } else { [0, 0, 0, 1] }
        {
            return Some(u16_at(8));
        }
    }
    None
}

fn header(b: &[u8]) -> Option<(ImageFormat, u32, u32, u16)> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") && b.get(12..16) == Some(b"IHDR") {
        let width = u32::from_be_bytes(b.get(16..20)?.try_into().ok()?);
        let height = u32::from_be_bytes(b.get(20..24)?.try_into().ok()?);
        let mut chunks = b.get(8..)?;
        let mut rotation = 1;
        while chunks.len() >= 12 {
            let n = usize::try_from(u32::from_be_bytes(chunks[..4].try_into().ok()?)).ok()?;
            let typ = &chunks[4..8];
            let end = 8usize.checked_add(n)?;
            if typ == b"eXIf" {
                rotation = orientation(chunks.get(8..end)?).unwrap_or(1);
                break;
            }
            if typ == b"IDAT" {
                break;
            }
            chunks = chunks.get(end.checked_add(4)?..)?;
        }
        return Some((ImageFormat::Png, width, height, rotation));
    }
    let mut seg = b.strip_prefix(&[0xff, 0xd8])?;
    let mut size = None;
    let mut rotation = 1;
    while seg.first() == Some(&0xff) {
        while seg.first() == Some(&0xff) {
            seg = &seg[1..];
        }
        let (&tag, rest) = seg.split_first()?;
        if tag == 0xda || tag == 0xd9 {
            break;
        }
        if tag == 0x01 || (0xd0..=0xd7).contains(&tag) {
            seg = rest;
            continue;
        }
        let n = usize::from(u16::from_be_bytes(rest.get(..2)?.try_into().ok()?));
        let data = rest.get(2..n)?;
        if matches!(tag,0xc0..=0xc3|0xc5..=0xc7|0xc9..=0xcb|0xcd..=0xcf) {
            let h = u16::from_be_bytes(data.get(1..3)?.try_into().ok()?);
            let w = u16::from_be_bytes(data.get(3..5)?.try_into().ok()?);
            if size.replace((u32::from(w), u32::from(h))).is_some() {
                return None;
            }
        } else if tag == 0xe1
            && let Some(tiff) = data.strip_prefix(b"Exif\0\0")
        {
            rotation = orientation(tiff).unwrap_or(1);
        }
        seg = rest.get(n..)?;
    }
    let (width, height) = size?;
    Some((ImageFormat::Jpeg, width, height, rotation))
}

pub(super) fn portrait(bytes: &[u8]) -> Result<Vec<u8>, PickError> {
    if bytes.len() > MAX_FILE {
        return Err(PickError::File);
    }
    let (fmt, w, h, orientation) = header(bytes).ok_or(PickError::File)?;
    // Bevy's asset decoder normally operates on trusted local game assets.
    // Bound allocations before giving it a player-selected compressed image.
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 32_000_000 {
        return Err(PickError::File);
    }
    let image = Image::from_buffer(
        bytes,
        ImageType::Format(fmt),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::default(),
        RenderAssetUsages::default(),
    )
    .map_err(|_| PickError::File)?;
    let image = image.try_into_dynamic().map_err(|_| PickError::File)?;
    if image.width() != w || image.height() != h {
        return Err(PickError::File);
    }
    let edge = w.min(h);
    let square = image
        .crop_imm((w - edge) / 2, (h - edge) / 2, edge, edge)
        .thumbnail_exact(EDGE, EDGE);
    let mut rgba = match orientation {
        2 => square.fliph(),
        3 => square.rotate180(),
        4 => square.flipv(),
        5 => square.rotate90().fliph(),
        6 => square.rotate90(),
        7 => square.rotate90().flipv(),
        8 => square.rotate270(),
        _ => square,
    }
    .into_rgba8();
    for pixel in rgba.pixels_mut() {
        let a = u16::from(pixel[3]);
        for c in &mut pixel.0[..3] {
            *c = ((u16::from(*c) * a + 127) / 255) as u8;
        }
        pixel[3] = 255;
    }
    Ok(rgba.into_raw())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portrait_rejects_unbounded_and_truncated_headers() {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        bytes.extend(u32::MAX.to_be_bytes());
        bytes.extend(u32::MAX.to_be_bytes());
        assert!(portrait(&bytes).is_err());
        assert!(header(&[0xff, 0xd8, 0xff, 0xe1, 0, 1]).is_none());
        assert_eq!(
            orientation(b"II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0"),
            Some(6)
        );
    }
    #[test]
    fn profile_thumbnail_can_be_imported_as_opaque_square() {
        let result = portrait(include_bytes!("../../assets/avatars/agnes.jpg")).unwrap();
        assert_eq!(result.len(), super::super::PIXELS);
        assert!(result.chunks_exact(4).all(|px| px[3] == 255));
        assert!(result.chunks_exact(4).any(|px| px[0] != px[1]));
    }
}
