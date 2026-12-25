//! Draws what egui painted into a picture, without a window and without a graphics card: how an agent sees a slide as
//! the maker does (the local MCP's `shot`), and how the tests make their pictures. egui gives triangles and textures;
//! this fills them.

use egui::epaint::{ClippedPrimitive, ImageData, Primitive, Vertex};
use egui::{Color32, FullOutput, TextureFilter, TextureId};
use pxs_runtime::sheet::Image;
use std::collections::HashMap;

/// The textures egui has handed out so far: it says only what changed since the last picture.
#[derive(Default)]
pub struct Raster {
    textures: HashMap<TextureId, (usize, usize, Vec<Color32>, bool)>,
}

impl Raster {
    /// Keeps the textures of a picture egui made. Every output has to come by here, also one that is not drawn.
    pub fn take(&mut self, out: &FullOutput) {
        self.keep(&out.textures_delta);
    }

    fn keep(&mut self, delta: &egui::TexturesDelta) {
        for (id, d) in delta.set.iter().flat_map(|(id, all)| all.iter().map(move |d| (id, d))) {
            let ImageData::Color(img) = &d.image;
            let [w, h] = img.resolution();
            match d.pos {
                None => {
                    self.textures.insert(*id, (w, h, img.pixels().to_vec(), d.options.magnification == TextureFilter::Nearest));
                }
                Some([x, y]) => {
                    if let Some((tw, th, px, _)) = self.textures.get_mut(id) {
                        for j in 0..h.min(th.saturating_sub(y)) {
                            let n = w.min(tw.saturating_sub(x));
                            px[(y + j) * *tw + x..][..n].copy_from_slice(&img.pixels()[j * w..][..n]);
                        }
                    }
                }
            }
        }
    }

    /// The picture, `w` × `h` pixels.
    pub fn draw(&self, ctx: &egui::Context, out: &FullOutput, w: u32, h: u32) -> Image {
        let mut px = vec![[0f32; 3]; (w * h) as usize];
        let scale = out.pixels_per_point;
        for ClippedPrimitive { clip_rect, primitive } in ctx.tessellate(out.shapes.clone(), scale) {
            let Primitive::Mesh(mesh) = primitive else { continue };
            let Some(tex) = self.textures.get(&mesh.texture_id) else { continue };
            let clip = [clip_rect.min.x, clip_rect.min.y, clip_rect.max.x, clip_rect.max.y].map(|v| (v * scale).round());
            for t in mesh.indices.chunks_exact(3) {
                let v = [0, 1, 2].map(|i| mesh.vertices[t[i] as usize]);
                triangle(&mut px, w, h, scale, clip, &v, tex);
            }
        }
        let rgba = px.iter().flat_map(|c| [c[0], c[1], c[2], 255.0].map(|v| v.round().clamp(0.0, 255.0) as u8)).collect();
        Image { w, h, rgba }
    }
}

fn triangle(px: &mut [[f32; 3]], w: u32, h: u32, scale: f32, clip: [f32; 4], v: &[Vertex; 3], tex: &(usize, usize, Vec<Color32>, bool)) {
    let p = v.map(|v| (v.pos.x * scale, v.pos.y * scale));
    let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
    if area == 0.0 || !area.is_finite() {
        return;
    }
    let range = |a: [f32; 3], lo: f32, hi: f32, most: u32| {
        let (min, max) = (a.iter().copied().fold(f32::MAX, f32::min), a.iter().copied().fold(f32::MIN, f32::max));
        (min.max(lo).max(0.0).floor() as u32, (max.min(hi).max(0.0).ceil() as u32).min(most))
    };
    let (x0, x1) = range(p.map(|q| q.0), clip[0], clip[2], w);
    let (y0, y1) = range(p.map(|q| q.1), clip[1], clip[3], h);
    let (tw, th, texels, nearest) = tex;
    for y in y0..y1 {
        for x in x0..x1 {
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            if cx < clip[0] || cy < clip[1] || cx > clip[2] || cy > clip[3] {
                continue;
            }
            let e = |a: usize, b: usize| ((p[b].0 - p[a].0) * (cy - p[a].1) - (cx - p[a].0) * (p[b].1 - p[a].1)) / area;
            let k = [e(1, 2), e(2, 0), e(0, 1)];
            // (a pixel on the edge two triangles share belongs to one of them only)
            let own = |i: usize| {
                let (a, b) = (p[(i + 1) % 3], p[(i + 2) % 3]);
                let (dx, dy) = if area > 0.0 { (b.0 - a.0, b.1 - a.1) } else { (a.0 - b.0, a.1 - b.1) };
                dy < 0.0 || dy == 0.0 && dx > 0.0
            };
            if (0..3).any(|i| k[i] < 0.0 || k[i] == 0.0 && !own(i)) {
                continue;
            }
            let lerp = |f: fn(&Vertex) -> f32| k[0] * f(&v[0]) + k[1] * f(&v[1]) + k[2] * f(&v[2]);
            let (tu, tv) = (lerp(|v| v.uv.x) * *tw as f32, lerp(|v| v.uv.y) * *th as f32);
            let at = |x: f32, y: f32| texels[(y.clamp(0.0, *th as f32 - 1.0) as usize) * tw + x.clamp(0.0, *tw as f32 - 1.0) as usize].to_array().map(|c| c as f32 / 255.0);
            let t = if *nearest {
                at(tu.floor(), tv.floor())
            } else {
                let (fx, fy) = ((tu - 0.5).floor(), (tv - 0.5).floor());
                let (dx, dy) = (tu - 0.5 - fx, tv - 0.5 - fy);
                let (a, b, c, d) = (at(fx, fy), at(fx + 1.0, fy), at(fx, fy + 1.0), at(fx + 1.0, fy + 1.0));
                std::array::from_fn(|i| (a[i] * (1.0 - dx) + b[i] * dx) * (1.0 - dy) + (c[i] * (1.0 - dx) + d[i] * dx) * dy)
            };
            let col = [lerp(|v| v.color.r() as f32), lerp(|v| v.color.g() as f32), lerp(|v| v.color.b() as f32), lerp(|v| v.color.a() as f32)];
            let out = &mut px[(y * w + x) as usize];
            let a = t[3] * col[3] / 255.0;
            for i in 0..3 {
                out[i] = t[i] * col[i] + out[i] * (1.0 - a);
            }
        }
    }
}

/// The textures of the app as a test runs it (egui_kittest hands them to whoever draws), for pictures of whole pages.
#[cfg(test)]
pub(crate) mod seen {
    use super::*;

    thread_local! {
        static SEEN: std::cell::RefCell<Raster> = Default::default();
    }

    pub struct Seen;

    impl egui_kittest::TestRenderer for Seen {
        fn handle_delta(&mut self, delta: &mut egui::TexturesDelta) {
            SEEN.with_borrow_mut(|r| r.keep(delta));
            delta.clear();
        }
    }

    pub fn picture(ctx: &egui::Context, out: &FullOutput, w: u32, h: u32) -> Image {
        SEEN.with_borrow(|r| r.draw(ctx, out, w, h))
    }
}
