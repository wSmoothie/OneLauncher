//! Lunar's drawn crosshairs: `LCCH-<size>-<base64>`, the bytes (zlib
//! packed for the bigger ones) holding a `size`×`size` grid row by row,
//! one bit per pixel, lowest bit first

use std::io::Read;

use base64::Engine;

use super::model::CrosshairGrid;

/// Lunar's editor tops out at 15; anything bigger is not a crosshair
const MAX_SIZE: usize = 31;

pub(super) fn decode_lunar(text: &str) -> Option<CrosshairGrid> {
    let rest = text.trim().strip_prefix("LCCH-")?;
    let (size, data) = rest.split_once('-')?;
    let size: usize = size.parse().ok().filter(|n| (1..=MAX_SIZE).contains(n))?;
    let data = data.trim_end_matches('#').trim_end_matches('=');
    let raw = base64::engine::general_purpose::STANDARD_NO_PAD
        .decode(data)
        .ok()?;
    let needed = (size * size).div_ceil(8);
    let bytes = if raw.len() >= 2 && raw[0] == 0x78 && raw.len() < needed {
        let mut out = Vec::with_capacity(needed);
        flate2::read::ZlibDecoder::new(raw.as_slice())
            .take(4096)
            .read_to_end(&mut out)
            .ok()?;
        out
    } else {
        raw
    };
    // Lunar leaves off trailing empty bytes
    let mut bytes = bytes;
    if bytes.is_empty() || bytes.len() > needed + 8 {
        return None;
    }
    bytes.resize(needed.max(bytes.len()), 0);
    let pixels = (0..size * size)
        .map(|i| bytes[i / 8] >> (i % 8) & 1 == 1)
        .collect();
    Some(CrosshairGrid { size, pixels })
}

/// Lunar's simple cross drawn as pixels: arms `width` (left/right) and
/// `height` (up/down) long, `gap` away from a `thickness`-wide middle,
/// which stays lit when `dot` is on
pub(super) fn simple_cross(
    width: usize,
    height: usize,
    gap: usize,
    thickness: usize,
    dot: bool,
) -> Option<CrosshairGrid> {
    let thickness = thickness.clamp(1, 5);
    let reach = gap + width.max(height);
    let size = 2 * reach + thickness;
    if size > MAX_SIZE {
        return None;
    }
    let mut pixels = vec![false; size * size];
    let lo = reach;
    let hi = reach + thickness;
    let mut light = |x: usize, y: usize| pixels[y * size + x] = true;
    for t in lo..hi {
        for i in 0..width {
            light(reach - gap - 1 - i, t);
            light(hi + gap + i, t);
        }
        for i in 0..height {
            light(t, reach - gap - 1 - i);
            light(t, hi + gap + i);
        }
    }
    if dot || gap == 0 {
        for y in lo..hi {
            for x in lo..hi {
                light(x, y);
            }
        }
    }
    Some(CrosshairGrid { size, pixels })
}

/// PolyCrosshair's canvas sizes, by the index its `<kind>_grid_size` saves
const POLY_GRIDS: [usize; 4] = [7, 15, 31, 63];

/// The drawing as PolyCrosshair keeps it: the smallest of its canvases
/// that fits, the pixels centred on it (as its own Lunar import does), as
/// a base64 PNG, with the canvas index
pub(super) fn polycrosshair_image(grid: &CrosshairGrid, color: u32) -> Option<(usize, String)> {
    let (index, cells) = POLY_GRIDS
        .iter()
        .copied()
        .enumerate()
        .find(|(_, cells)| *cells >= grid.size)?;
    let offset = (cells - grid.size) / 2;
    let rgba = [
        (color >> 16) as u8,
        (color >> 8) as u8,
        color as u8,
        (color >> 24) as u8,
    ];
    let cells_u32 = u32::try_from(cells).ok()?;
    let mut image = image::RgbaImage::new(cells_u32, cells_u32);
    for (i, on) in grid.pixels.iter().enumerate() {
        if *on {
            let x = u32::try_from(offset + i % grid.size).ok()?;
            let y = u32::try_from(offset + i / grid.size).ok()?;
            image.put_pixel(x, y, image::Rgba(rgba));
        }
    }
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some((
        index,
        base64::engine::general_purpose::STANDARD.encode(png.into_inner()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lunars_simple_cross_is_drawn_from_its_shape() {
        let plus = simple_cross(4, 4, 0, 1, true).unwrap();
        assert_eq!(
            rows(&plus),
            vec![
                "....#....",
                "....#....",
                "....#....",
                "....#....",
                "#########",
                "....#....",
                "....#....",
                "....#....",
                "....#....",
            ]
        );
        let gapped = simple_cross(2, 2, 1, 1, false).unwrap();
        assert_eq!(
            rows(&gapped),
            vec![
                "...#...", "...#...", ".......", "##...##", ".......", "...#...", "...#..."
            ]
        );
    }

    #[test]
    fn a_drawing_lands_centred_on_the_smallest_canvas_that_fits() {
        let grid = decode_lunar("LCCH-9-EKxJgvAfgiRrEAA=").unwrap();
        let (index, png) = polycrosshair_image(&grid, 0xFFFF_FFFF).unwrap();
        assert_eq!(index, 1, "9 pixels fit the 15-pixel canvas");
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(png)
            .unwrap();
        let image = image::load_from_memory(&bytes).unwrap().to_rgba8();
        assert_eq!(image.dimensions(), (15, 15));
        // The drawing's middle pixel (row 4, column 4) sits on the canvas's
        assert_eq!(image.get_pixel(7, 7).0, [255, 255, 255, 255]);
        assert_eq!(image.get_pixel(0, 0).0[3], 0);

        let seven = decode_lunar("LCCH-7-HFEwGRRxAA==").unwrap();
        assert_eq!(polycrosshair_image(&seven, 0xFF00_FF00).unwrap().0, 0);
    }

    fn rows(grid: &CrosshairGrid) -> Vec<String> {
        grid.pixels
            .chunks(grid.size)
            .map(|row| row.iter().map(|on| if *on { '#' } else { '.' }).collect())
            .collect()
    }

    #[test]
    fn a_plain_grid_reads_row_by_row_lowest_bit_first() {
        let grid = decode_lunar("LCCH-7-HFEwGRRxAA==").unwrap();
        assert_eq!(
            rows(&grid),
            vec![
                "..###..", ".#...#.", "#.....#", "#..#..#", "#.....#", ".#...#.", "..###.."
            ]
        );
    }

    #[test]
    fn a_packed_grid_is_inflated_first() {
        let packed = decode_lunar("LCCH-15-eNr7/x83YAQAsHsb5g==#").unwrap();
        let plain = decode_lunar("LCCH-15-/////////////////////////////////////wE").unwrap();
        assert_eq!(packed, plain);
        assert_eq!(packed.size, 15);
        assert!(packed.pixels.iter().all(|on| *on));
    }

    #[test]
    fn the_empty_crosshair_and_garbage_read_safely() {
        let empty = decode_lunar("LCCH-1-AA==").unwrap();
        assert_eq!(empty.pixels, vec![false]);
        assert_eq!(decode_lunar("LCCH-99-AA=="), None);
        assert_eq!(decode_lunar("nonsense"), None);
        // Trailing empty rows can be left off
        let short = decode_lunar("LCCH-9-AA==").unwrap();
        assert!(short.pixels.iter().all(|on| !*on));
    }
}
