//! A picture that stands between two pixels, so that the camera glides and does not jump from pixel to pixel. A game says `camera.glide = true`; the world then lies where the camera is, to a part of a pixel, while the
//! HUD keeps still. The game's own pixels stay whole: only the screen, which has several of its pixels for each of the
//! game's, can show the part.
//!
//! How: with the world moved left by a part of a pixel, each of the game's pixels on the screen shows two of the
//! world's, one in its left columns and the next one in the rest (and the same up and down). So a picture that glides
//! is up to four: the game with its camera on this pixel, on the next one to the right, on the next one down, and on
//! both. All four have the same HUD, and every light and shade over the world is worked out in each, so nothing has to
//! be laid over anything afterwards. The host picks: the pixel in column x of `k` to a game pixel comes from the
//! picture of the next pixel once x + part × k has reached k. A game that draws only its world needs one picture, one
//! pixel wider and higher.

use crate::gfx::Frame;

/// What `Runtime::render_glide` draws, and how a host shows it.
pub struct Glide {
    /// the size of the game's screen
    pub w: u32,
    pub h: u32,
    /// the pixels of all the pictures: the first at the top left, the others `step` to the right and down
    pub frame: Frame,
    /// where in `frame` the picture for the next pixel begins; (0, 0): there is only one, for whole pixels
    pub step: (u32, u32),
    /// how much of a pixel the world is moved to the left and up: 0 to 1
    pub part: (f32, f32),
    /// the world as far as nothing else lies under it
    pub(crate) world: Frame,
}

impl Glide {
    pub fn new(w: u32, h: u32) -> Glide {
        Glide { w, h, frame: Frame::new(w, h), step: (0, 0), part: (0.0, 0.0), world: Frame::new(0, 0) }
    }

    /// Which column of `frame` each column of the screen shows, with `k` of them to a pixel of the game.
    pub fn columns(&self, k: u32) -> Vec<usize> {
        picks(self.w, k, self.part.0, self.step.0)
    }

    /// The same for the rows.
    pub fn rows(&self, k: u32) -> Vec<usize> {
        picks(self.h, k, self.part.1, self.step.1)
    }

    /// The picture as the screen shows it, `k` × `k` of its pixels to one of the game's, into `out` row by row.
    pub fn large(&self, k: u32, mut out: impl FnMut(u32)) {
        let (cols, rows) = (self.columns(k), self.rows(k));
        for y in rows {
            let row = &self.frame.px[y * self.frame.w as usize..][..self.frame.w as usize];
            for x in &cols {
                out(row[*x]);
            }
        }
    }

    /// The picture on whole pixels, for whoever keeps one.
    pub fn still(&self, to: &mut Frame) {
        to.size_to(self.w, self.h);
        copy(&self.frame, (0, 0), to, (0, 0), (self.w, self.h));
    }
}

fn picks(n: u32, k: u32, part: f32, step: u32) -> Vec<usize> {
    let moved = (part * k as f32).round() as u32;
    (0..n * k).map(|x| (x / k + if x % k + moved >= k { step } else { 0 }) as usize).collect()
}

/// `size` pixels of `from` at `a` to `to` at `b`; both hold them.
pub(crate) fn copy(from: &Frame, a: (u32, u32), to: &mut Frame, b: (u32, u32), size: (u32, u32)) {
    let n = size.0 as usize;
    for y in 0..size.1 {
        let (i, j) = (((a.1 + y) * from.w + a.0) as usize, ((b.1 + y) * to.w + b.0) as usize);
        to.px[j..j + n].copy_from_slice(&from.px[i..i + n]);
    }
}
