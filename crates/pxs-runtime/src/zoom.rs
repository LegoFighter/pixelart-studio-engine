//! A camera that zooms: `camera.zoom = 2` shows the world twice as large, 0.5 half as large, and leaves the HUD alone.
//!
//! How: the part of the world the screen shows is drawn as ever, pixel for pixel, into a picture of its own (the lens),
//! which is then laid on the screen larger or smaller. What the world lies over at that moment (the ground, a sky in
//! screen pixels, a panel of a lower layer) lies in the lens first, so light and half-transparent colours fall on it; and
//! only what the world changed there goes back to the screen, so what lies under it stays as sharp as it was.

use crate::gfx::Frame;

/// The smallest and the largest `camera.zoom`. (At a quarter the lens has sixteen times the screen's pixels.)
pub const LEAST: f32 = 0.25;
pub const MOST: f32 = 16.0;

/// Which pixel of the world each pixel of the screen shows.
pub(crate) struct Lens {
    /// the world's pixel at the lens's top left
    pub at: (i32, i32),
    pub size: (u32, u32),
    /// for each column and row of the screen the lens's, and the other way round
    cols: Vec<u32>,
    rows: Vec<u32>,
    back: (Vec<u32>, Vec<u32>),
}

impl Lens {
    /// For a frame of w × h whose top left corner is the place `left`, `top` in the world.
    pub fn new((w, h): (u32, u32), (left, top): (f64, f64), zoom: f64) -> Lens {
        let line = |n: u32, from: f64| {
            let first = from.floor();
            // (the world's pixel under the middle of the screen's)
            let to: Vec<u32> = (0..n).map(|i| (from + (i as f64 + 0.5) / zoom - first).floor() as u32).collect();
            let size = to.last().map_or(1, |l| l + 1);
            let back = (0..size).map(|i| (((first + i as f64 + 0.5 - from) * zoom).floor().max(0.0) as u32).min(n.max(1) - 1)).collect();
            (first as i32, size, to, back)
        };
        let ((x, lw, cols, over), (y, lh, rows, down)) = (line(w, left), line(h, top));
        Lens { at: (x, y), size: (lw, lh), cols, rows, back: (over, down) }
    }

    /// What the screen shows there now, as the lens sees it.
    pub fn look(&self, screen: &Frame, to: &mut Frame) {
        to.size_to(self.size.0, self.size.1);
        for (row, y) in to.px.chunks_exact_mut(self.size.0 as usize).zip(&self.back.1) {
            let from = &screen.px[(y * screen.w) as usize..][..screen.w as usize];
            for (p, x) in row.iter_mut().zip(&self.back.0) {
                *p = from[*x as usize];
            }
        }
    }

    /// Lays the lens on the screen: all of it, or only what is no longer as it `was`.
    pub fn lay(&self, lens: &Frame, was: Option<&Frame>, screen: &mut Frame) {
        let (wide, w) = (self.size.0 as usize, screen.w as usize);
        for (row, y) in screen.px.chunks_exact_mut(w).zip(&self.rows) {
            let at = *y as usize * wide..(*y as usize + 1) * wide;
            let new = &lens.px[at.clone()];
            match was.map(|f| &f.px[at]) {
                None => row.iter_mut().zip(&self.cols).for_each(|(p, x)| *p = new[*x as usize]),
                Some(old) if old == new => {}
                Some(old) => {
                    for (p, x) in row.iter_mut().zip(&self.cols) {
                        let x = *x as usize;
                        if new[x] != old[x] {
                            *p = new[x];
                        }
                    }
                }
            }
        }
    }
}
