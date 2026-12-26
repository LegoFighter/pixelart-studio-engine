//! The runtime's picture on the whole screen. The graphics card makes it large: every pixel of the screen is picked
//! from the game's (as in the web player's glide.js), so the processor only hands over the small picture.

use crate::sdl::{Gl, Screen};
use pxs_runtime::Glide;
use std::ffi::{CString, c_char, c_void};

const EVERYWHERE: &str = "attribute vec2 a; void main() { gl_Position = vec4(a, 0.0, 1.0); }";
const PICK: &str = "precision highp float;
uniform sampler2D pictures;
uniform vec2 game, large, held, next, part, at;
void main() {
  vec2 p = vec2(gl_FragCoord.x - at.x, large.y - (gl_FragCoord.y - at.y)) * game / large;
  vec2 pixel = floor(p);
  vec2 over = step(1.0, p - pixel + part);
  gl_FragColor = vec4(texture2D(pictures, (pixel + over * next + 0.5) / held).bgr, 1.0);
}";

const TEXTURE: u32 = 0x0DE1;
const RGBA: u32 = 0x1908;
const BYTES: u32 = 0x1401;

pub struct Picture {
    /// (three in turn: the card may still be reading the last ones)
    textures: [(u32, u32, u32); 3],
    turn: usize,
    uniforms: [i32; 6],
}

impl Picture {
    pub fn new(gl: &Gl) -> Result<Picture, String> {
        // SAFETY: OpenGL ES 2 as its specification says, with a context that is there
        unsafe {
            let program = (gl.create_program)();
            for (kind, text) in [(0x8B31, EVERYWHERE), (0x8B30, PICK)] {
                let (s, text) = ((gl.create_shader)(kind), CString::new(text).unwrap());
                (gl.shader_source)(s, 1, &text.as_ptr(), std::ptr::null());
                (gl.compile)(s);
                (gl.attach)(program, s);
                let mut log = [0u8; 400];
                (gl.shader_log)(s, 399, std::ptr::null_mut(), log.as_mut_ptr() as *mut c_char);
                if log[0] != 0 {
                    eprintln!("{}", String::from_utf8_lossy(&log).trim_end_matches('\0'));
                }
            }
            (gl.bind_attribute)(program, 0, c"a".as_ptr());
            (gl.link)(program);
            let mut fine = 0;
            (gl.program_value)(program, 0x8B82, &mut fine);
            if fine == 0 {
                return Err("the graphics card does not take the shader".into());
            }
            (gl.use_program)(program);
            let uniforms = [c"game", c"large", c"held", c"next", c"part", c"at"].map(|n| (gl.uniform_at)(program, n.as_ptr()));
            // one triangle over everything
            let (mut buffer, corners) = (0, [-1.0f32, -1.0, 3.0, -1.0, -1.0, 3.0]);
            (gl.gen_buffers)(1, &mut buffer);
            (gl.bind_buffer)(0x8892, buffer);
            (gl.buffer_data)(0x8892, 24, corners.as_ptr() as *const c_void, 0x88E4);
            (gl.enable_attribute)(0);
            (gl.attribute)(0, 2, 0x1406, 0, 0, std::ptr::null());
            let mut ids = [0u32; 3];
            (gl.gen_textures)(3, ids.as_mut_ptr());
            for t in ids {
                (gl.bind_texture)(TEXTURE, t);
                for (k, v) in [(0x2801, 0x2600), (0x2800, 0x2600), (0x2802, 0x812F), (0x2803, 0x812F)] {
                    (gl.texture_value)(TEXTURE, k, v); // the nearest pixel, and none beyond the edge
                }
            }
            (gl.clear_color)(0.0, 0.0, 0.0, 1.0);
            Ok(Picture { textures: ids.map(|t| (t, 0, 0)), turn: 0, uniforms })
        }
    }

    /// The picture at the largest whole scale that fits, in the middle; on a screen smaller than the game as large as it fits.
    pub fn draw(&mut self, screen: &Screen, g: &Glide) {
        let (gl, (sw, sh)) = (&screen.gl, screen.size());
        let (w, h) = (g.w as f32, g.h as f32);
        let raw = (sw as f32 / w).min(sh as f32 / h);
        let k = if raw >= 1.0 { raw.floor() } else { raw };
        let (lw, lh) = ((w * k) as i32, (h * k) as i32);
        let (x, y) = ((sw - lw) / 2, (sh - lh) / 2);
        self.turn = (self.turn + 1) % 3;
        let t = &mut self.textures[self.turn];
        let (fw, fh, px) = (g.frame.w, g.frame.h, g.frame.px.as_ptr() as *const c_void);
        // SAFETY: as above; the picture holds w × h pixels of four bytes
        unsafe {
            (gl.bind_texture)(TEXTURE, t.0);
            if (t.1, t.2) == (fw, fh) {
                (gl.texture_part)(TEXTURE, 0, 0, 0, fw as i32, fh as i32, RGBA, BYTES, px);
            } else {
                (gl.texture)(TEXTURE, 0, RGBA as i32, fw as i32, fh as i32, 0, RGBA, BYTES, px);
                (t.1, t.2) = (fw, fh);
            }
            (gl.viewport)(0, 0, sw, sh);
            (gl.clear)(0x4000);
            (gl.viewport)(x, y, lw, lh);
            // (moved by whole pixels of the screen)
            let whole = |p: f32| (p * k).round() / k;
            let values = [(w, h), (lw as f32, lh as f32), (fw as f32, fh as f32), (g.step.0 as f32, g.step.1 as f32), (whole(g.part.0), whole(g.part.1)), (x as f32, y as f32)];
            for (at, (a, b)) in self.uniforms.iter().zip(values) {
                (gl.uniform2)(*at, a, b);
            }
            (gl.draw)(4, 0, 3);
        }
    }
}
