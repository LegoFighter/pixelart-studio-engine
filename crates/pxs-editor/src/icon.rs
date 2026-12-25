//! The program's icon: pixelart.studio's logo, nine squares on dark slate, gold on the diagonal and blue in the two
//! other corners. Drawn here in the geometry of the site's
//! favicon.svg (a 9 × 9 field, squares of 2 at 1, 3.5 and 6, corners rounded by 2), so there is no picture to keep in
//! step with it.

const SLATE: [u8; 3] = [0x0f, 0x11, 0x19];
const GREY: [u8; 3] = [0x27, 0x2c, 0x3f];
const GOLD: [u8; 3] = [0xff, 0xd7, 0x5e];
const BLUE: [u8; 3] = [0x6c, 0xb6, 0xff];

/// The logo as RGBA, size × size pixels.
pub fn rgba(size: u32) -> Vec<u8> {
    let s = size as f32 / 9.0;
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            // (in the field's units, at the pixel's middle)
            let (fx, fy) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
            let r = 2.0;
            let (cx, cy) = (fx.clamp(r, 9.0 - r), fy.clamp(r, 9.0 - r));
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            // (the rounded corner, softened over one pixel)
            let alpha = ((r - d) * s + 0.5).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let mut c = SLATE;
            for (i, at) in [1.0f32, 3.5, 6.0].iter().enumerate() {
                for (j, aty) in [1.0f32, 3.5, 6.0].iter().enumerate() {
                    if fx >= *at && fx < at + 2.0 && fy >= *aty && fy < aty + 2.0 {
                        c = match (i, j) {
                            (a, b) if a == b => GOLD,
                            (2, 0) | (0, 2) => BLUE,
                            _ => GREY,
                        };
                    }
                }
            }
            let p = ((y * size + x) * 4) as usize;
            out[p..p + 3].copy_from_slice(&c);
            out[p + 3] = (alpha * 255.0) as u8;
        }
    }
    out
}

/// The logo for the window.
pub fn window(size: u32) -> egui::IconData {
    egui::IconData { rgba: rgba(size), width: size, height: size }
}

#[cfg(test)]
mod tests {
    // The middle is gold, the top right blue, the top middle grey, the very corner see-through.
    #[test]
    fn the_logo_has_its_colours() {
        let n = 90;
        let img = super::rgba(n);
        let at = |x: u32, y: u32| &img[((y * n + x) * 4) as usize..((y * n + x) * 4 + 4) as usize];
        assert_eq!(&at(45, 45)[..3], &super::GOLD);
        assert_eq!(&at(70, 20)[..3], &super::BLUE);
        assert_eq!(&at(45, 20)[..3], &super::GREY);
        assert_eq!(at(0, 0)[3], 0);
        assert_eq!(at(45, 2)[3], 255);
    }
}
