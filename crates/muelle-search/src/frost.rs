//! Softened wallpaper previews for the launcher. Runs on the wallpaper worker.
use muelle_shell::icons::IconImage;

const LIMIT: u32 = 384;

/// Crop before filtering so no off-screen pixels leak into the visible edges.
/// Input comes from the bounded wallpaper preview, never a full screen capture.
#[must_use]
pub fn soften(image: IconImage, width: u32, height: u32) -> Option<IconImage> {
    let (w, h) = (image.width, image.height);
    if width == 0
        || height == 0
        || !(1..=LIMIT).contains(&w)
        || !(1..=LIMIT).contains(&h)
        || image.bgra.len() != (4 * w * h) as usize
    {
        return None;
    }
    let fit = |side: u32, limit: u32, a: u32, b: u32| {
        let n = u64::from(side) * u64::from(a) + u64::from(b / 2);
        (n / u64::from(b)).clamp(1, u64::from(limit)) as u32
    };
    let cw = fit(h, w, width, height);
    let ch = fit(w, h, height, width);
    let first = ((h - ch) / 2 * w + (w - cw) / 2) as usize * 4;
    let mut bgra = Vec::with_capacity((4 * cw * ch) as usize);
    for row in image.bgra[first..].chunks(4 * w as usize).take(ch as usize) {
        bgra.extend_from_slice(&row[..4 * cw as usize]);
    }

    // Three box passes approximate a Gaussian with sigma ~3% of the
    // short side. All four premultiplied channels use identical weights.
    let radius = ((cw.min(ch) as usize + 16) / 32).max(1);
    let mut scratch = vec![0; bgra.len()];
    for _ in 0..3 {
        sweep(&bgra, &mut scratch, cw as usize, ch as usize, radius);
        sweep(&scratch, &mut bgra, ch as usize, cw as usize, radius);
    }
    Some(IconImage {
        width: cw,
        height: ch,
        bgra,
    })
}

/// Slide a fixed-width window along each row, repeating the end pixels.
/// Transpose the result so the next pass reads columns sequentially.
fn sweep(src: &[u8], dst: &mut [u8], width: usize, height: usize, radius: usize) {
    let count = (2 * radius + 1) as u32;
    for (y, row) in src.chunks_exact(4 * width).enumerate() {
        let mut sum = [0u32; 4];
        for i in 0..=2 * radius {
            let at = i.saturating_sub(radius).min(width - 1) * 4;
            for (c, value) in sum.iter_mut().enumerate() {
                *value += u32::from(row[at + c]);
            }
        }
        for x in 0..width {
            let outgoing = x.saturating_sub(radius) * 4;
            let incoming = (x + radius + 1).min(width - 1) * 4;
            let offset = 4 * (x * height + y);
            for (c, value) in sum.iter_mut().enumerate() {
                dst[offset + c] = ((*value + count / 2) / count) as u8;
                *value = *value - u32::from(row[outgoing + c]) + u32::from(row[incoming + c]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(width: u32, height: u32, color: [u8; 4]) -> IconImage {
        IconImage {
            width,
            height,
            bgra: color.repeat((width * height) as usize),
        }
    }

    #[test]
    fn rejects_invalid_buffers_before_allocating() {
        let seed = solid(2, 1, [0; 4]);
        assert!(soften(seed.clone(), 0, 100).is_none());
        assert!(soften(seed.clone(), 100, 0).is_none());
        for width in [0, 1, 3, 385, u32::MAX] {
            assert!(
                soften(
                    IconImage {
                        width,
                        ..seed.clone()
                    },
                    2,
                    1
                )
                .is_none()
            );
        }
        assert!(soften(solid(1, 385, [0; 4]), 1, 1).is_none());
        assert!(soften(solid(385, 1, [0; 4]), 1, 1).is_none());
    }

    #[test]
    fn cover_crop_centers_portrait_and_landscape() {
        let color = [55, 24, 66, 94];
        let mut wide = solid(384, 216, [0; 4]);
        for row in wide.bgra.chunks_exact_mut(384 * 4) {
            row[131 * 4..253 * 4].copy_from_slice(&color.repeat(122));
        }
        assert_eq!(soften(wide, 2160, 3840), Some(solid(122, 216, color)));
        let mut tall = solid(216, 384, [0; 4]);
        tall.bgra[131 * 216 * 4..253 * 216 * 4].copy_from_slice(&color.repeat(122 * 216));
        assert_eq!(soften(tall, 3840, 2160), Some(solid(216, 122, color)));
    }

    #[test]
    fn edges_stay_bright_even_on_a_single_pixel_or_extreme_aspect_ratio() {
        let white = [255; 4];
        for (w, h) in [(1, 1), (1, 384), (384, 1)] {
            let input = solid(w, h, white);
            assert_eq!(soften(input.clone(), w, h), Some(input));
        }
        assert_eq!(
            soften(solid(16, 16, white), u32::MAX, 1),
            Some(solid(16, 1, white))
        );
    }

    #[test]
    fn fades_edges_on_both_axes_without_unpremultiplying_color() {
        let mut input = solid(200, 200, [0; 4]);
        for (i, pixel) in input.bgra.chunks_exact_mut(4).enumerate() {
            if i % 200 >= 100 && i / 200 >= 100 {
                pixel.copy_from_slice(&[0, 128, 255, 255]);
            }
        }
        let output = soften(input, 1000, 1000).expect("well-formed image");
        let alpha = |x: usize, y: usize| output.bgra[4 * (y * 200 + x) + 3];
        assert!((40..90).contains(&alpha(100, 100)));
        assert!((18..80).contains(&alpha(94, 150)));
        assert_eq!(alpha(94, 150), alpha(150, 94));
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(199, 199), 255);
        assert!(
            output
                .bgra
                .chunks_exact(4)
                .all(|p| p[0] == 0 && p[1] <= p[3] && p[2] == p[3])
        );
    }
}
