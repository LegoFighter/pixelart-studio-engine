//! `require("pixelcore")`: the small engine our own pixel games were written on, as a tool of the Engine for that kind
//! of game. A picture of 384 × 216 pixels one draws into by plain calls (`surface:rect`, `surface:sprite`,
//! `surface:drawTiny`), and round it what those games used: colours, noise, juice, sounds, the best score, the player's
//! hands. The picture and the numbers are here, since a game asks for thousands of them a frame; the rest is Lua a maker
//! can read (`pixelcore/pixelcore.lua`), which this file hands its functions to.
//!
//! What it draws is what pixel-core drew, pixel for pixel: the same rounding of places, the same order of the pixels,
//! the same blending into bytes. So a game taken over from there shows the same pictures, and `tools/port` can hold it
//! to them. `gfx` stays what it is; the finished picture goes onto the screen as one image of it.
//!
//! The functions a game calls all the time talk to Lua directly (`mlua::ffi`): one dot costs a fraction of what it does
//! through a checked call, and a picture may be made of ten thousand. Each checks what it is given and raises Lua's own
//! errors; none keeps anything that would have to be dropped while it does.

use crate::font::{glyph_dots, Font};
use std::cell::Cell;
use crate::gfx::{bayer, hash2d, js_i32};
use crate::lua_api::state;
use crate::lua_gfx::ImageRef;
use crate::sheet::Image;
use mlua::{ffi, Lua, Table, Value};
use std::ffi::{c_int, CStr};

mod at_once;
pub use at_once::{left_to_lua, one_by_one};

type L = *mut ffi::lua_State;

// (the script's budget: see guard.rs)
unsafe extern "C-unwind" {
    fn lua_setbudget(l: L, n: ffi::lua_Integer);
    fn lua_getbudget(l: L) -> ffi::lua_Integer;
}

/// The Lua part.
const CODE: &str = include_str!("../pixelcore/pixelcore.lua");

/// The bytes of a picture, or of a copy of one: red, green, blue and alpha of every pixel, as the browser's
/// `Uint8ClampedArray` holds them. A surface's own also know its size and offset.
#[repr(C)]
struct Bytes {
    /// says that this block of Lua's is one of ours
    magic: u64,
    w: i32,
    h: i32,
    ox: i32,
    oy: i32,
    data: Vec<u8>,
    /// how many dots the call that draws has gone over: they count against the script's budget (`settle`)
    drawn: usize,
    /// its part of the memory a game's images may take
    _room: Option<crate::gfx::Room>,
}

const MAGIC: u64 = 0x7069_7865_6c63_6f72;

/// JavaScript's `Math.round`: a half goes up.
fn round(x: f64) -> f64 {
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// What a `Uint8ClampedArray` makes of a number: held to 0..255, a half goes to the even one, no number is 0.
fn clamped(x: f64) -> u8 {
    x.clamp(0.0, 255.0).round_ties_even() as u8
}

/// A whole number for a place in the picture; None where there is none (no number, or far outside).
fn place(x: f64) -> Option<i32> {
    let r = round(x);
    (r.abs() < 1e9).then_some(r as i32)
}

type Colour = [f64; 4];

impl Bytes {
    fn blend(&mut self, i: usize, c: &Colour, a: f64) {
        let inv = 1.0 - a;
        for k in 0..3 {
            self.data[i + k] = clamped(round(self.data[i + k] as f64 * inv + c[k] * a));
        }
        self.data[i + 3] = 255;
    }

    fn lay(&mut self, i: usize, c: &Colour) {
        if c[3] >= 255.0 {
            for k in 0..3 {
                self.data[i + k] = clamped(c[k]);
            }
            self.data[i + 3] = 255;
        } else if c[3] > 0.0 {
            self.blend(i, c, c[3] / 255.0);
        }
    }

    /// Where a pixel of the game lies in the bytes, moved by the offset; None outside.
    fn at(&self, x: f64, y: f64) -> Option<usize> {
        let (x, y) = (place(x)? + self.ox, place(y)? + self.oy);
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y as usize * self.w as usize + x as usize) * 4)
    }

    fn px(&mut self, x: f64, y: f64, c: &Colour) {
        if let Some(i) = self.at(x, y) {
            self.lay(i, c);
        }
    }

    fn blend_px(&mut self, x: f64, y: f64, c: &Colour, alpha: f64) {
        if alpha <= 0.0 {
            return;
        }
        if alpha >= 1.0 && c[3] >= 255.0 {
            return self.px(x, y, c);
        }
        if let Some(i) = self.at(x, y) {
            self.blend(i, c, (alpha * (c[3] / 255.0)).min(1.0));
        }
    }

    fn add_px(&mut self, x: f64, y: f64, c: &Colour, strength: f64) {
        if let Some(i) = self.at(x, y) {
            for k in 0..3 {
                self.data[i + k] = clamped(round(self.data[i + k] as f64 + c[k] * strength).min(255.0));
            }
            self.data[i + 3] = 255;
        }
    }

    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, c: &Colour) {
        let x0 = (round(x) + self.ox as f64).max(0.0);
        let y0 = (round(y) + self.oy as f64).max(0.0);
        let x1 = (round(x + w) + self.ox as f64).min(self.w as f64);
        let y1 = (round(y + h) + self.oy as f64).min(self.h as f64);
        if !(x1 > x0 && y1 > y0) || x.is_nan() || y.is_nan() || !(c[3] > 0.0) {
            return;
        }
        let (x0, y0, x1, y1) = (x0 as usize, y0 as usize, x1 as usize, y1 as usize);
        self.drawn += (x1 - x0) * (y1 - y0);
        let wide = self.w as usize * 4;
        let solid = [clamped(c[0]), clamped(c[1]), clamped(c[2]), 255];
        for y in y0..y1 {
            let row = y * wide;
            if c[3] >= 255.0 {
                for p in self.data[row + x0 * 4..row + x1 * 4].as_chunks_mut::<4>().0 {
                    *p = solid;
                }
            } else {
                for x in x0..x1 {
                    self.blend(row + x * 4, c, c[3] / 255.0);
                }
            }
        }
    }

    fn rect_blend(&mut self, x: f64, y: f64, w: f64, h: f64, c: &Colour, alpha: f64) {
        self.rect(x, y, w, h, &[c[0], c[1], c[2], round(alpha.clamp(0.0, 1.0) * 255.0)]);
    }

    fn frame(&mut self, x: f64, y: f64, w: f64, h: f64, c: &Colour) {
        self.rect(x, y, w, 1.0, c);
        self.rect(x, y + h - 1.0, w, 1.0, c);
        self.rect(x, y, 1.0, h, c);
        self.rect(x + w - 1.0, y, 1.0, h, c);
    }

    /// The whole numbers from `a` to `b` whose row (or column) can be on the picture.
    fn seen(a: f64, b: f64, offset: i32, size: i32) -> std::ops::RangeInclusive<i32> {
        let (lo, hi) = (-offset as f64, (size - 1 - offset) as f64);
        #[allow(clippy::reversed_empty_ranges)]
        if a.is_nan() || b.is_nan() || a.max(lo) > b.min(hi) { 1..=0 } else { a.max(lo) as i32..=b.min(hi) as i32 }
    }

    fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, c: &Colour) {
        let (Some(mut x), Some(mut y), Some(ex), Some(ey)) = (place(x0), place(y0), place(x1), place(y1)) else { return };
        let (dx, dy) = ((ex as i64 - x as i64).abs(), -(ey as i64 - y as i64).abs());
        let (sx, sy) = (if x < ex { 1 } else { -1 }, if y < ey { 1 } else { -1 });
        let mut err = dx + dy;
        for _ in 0..2000 {
            self.drawn += 1;
            self.px(x as f64, y as f64, c);
            if x == ex && y == ey {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    fn circle(&mut self, cx: f64, cy: f64, r: f64, c: &Colour) {
        let r = r.max(0.0);
        let r2 = r * r + r * 0.4;
        for y in Self::seen((cy - r).floor(), (cy + r).ceil(), self.oy, self.h) {
            let dy = y as f64 - cy;
            self.drawn += self.w as usize;
            for x in Self::seen((cx - r).floor(), (cx + r).ceil(), self.ox, self.w) {
                let dx = x as f64 - cx;
                if dx * dx + dy * dy <= r2 {
                    self.px(x as f64, y as f64, c);
                }
            }
        }
    }

    fn glow(&mut self, cx: f64, cy: f64, r: f64, c: &Colour, intensity: f64) {
        let ir = r.ceil().max(1.0);
        for y in Self::seen((cy - ir).floor(), (cy + ir).ceil(), self.oy, self.h) {
            let dy = y as f64 - cy;
            self.drawn += self.w as usize;
            for x in Self::seen((cx - ir).floor(), (cx + ir).ceil(), self.ox, self.w) {
                let dx = x as f64 - cx;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist >= r {
                    continue;
                }
                let falloff = 1.0 - dist / r;
                if falloff * 1.4 > bayer(x, y) * 0.6 {
                    self.add_px(x as f64, y as f64, c, falloff * falloff * intensity);
                }
            }
        }
    }

    fn ring(&mut self, cx: f64, cy: f64, r: f64, c: &Colour, dash: f64, phase: f64) {
        let steps = round(r * 6.5).clamp(16.0, 1e6);
        let mut i = 0.0;
        self.drawn += steps as usize * 4;
        while i < steps {
            // (JavaScript's remainder keeps the sign, so only a gap counted from 0 up is one)
            if !(dash > 0.0 && ((i + phase) / dash).floor() % 2.0 == 1.0) {
                let a = (i / steps) * std::f64::consts::PI * 2.0;
                self.px(cx + maths::cos(a) * r, cy + maths::sin(a) * r, c);
            }
            i += 1.0;
        }
    }

    /// Every pixel of a box in turn, with its Bayer threshold: `pick` says which colour it takes.
    fn dithered<'a>(&mut self, x: f64, y: f64, w: f64, h: f64, pick: impl Fn(i32, f64) -> &'a Colour) {
        let (Some(rx), Some(ry)) = (place(x), place(y)) else { return };
        for dy in Self::seen(0.0, round(h) - 1.0, self.oy + ry, self.h) {
            self.drawn += self.w as usize;
            for dx in Self::seen(0.0, round(w) - 1.0, self.ox + rx, self.w) {
                let (px, py) = (rx + dx, ry + dy);
                self.px(px as f64, py as f64, pick(dy, bayer(px, py)));
            }
        }
    }

    fn text(&mut self, font: Font, text: &str, x: i32, y: i32, scale: i32, c: &Colour) {
        let mut cur = x;
        let old = OLD_LETTERS.get();
        for ch in crate::font::chars_of(text) {
            self.drawn += 32;
            if old && !crate::font::of_pixel_core(font, ch) {
                // (a sign that neither font has is empty on both sides)
                let mut ours = false;
                glyph_dots(font, ch, |_, _| ours = true);
                LEFT_EMPTY.set(LEFT_EMPTY.get() + ours as u32);
                cur += font.advance(ch) * scale;
                continue;
            }
            glyph_dots(font, ch, |gx, gy| {
                if scale == 1 {
                    self.px((cur + gx) as f64, (y + gy) as f64, c);
                } else {
                    self.rect((cur + gx * scale) as f64, (y + gy * scale) as f64, scale as f64, scale as f64, c);
                }
            });
            cur += font.advance(ch) * scale;
        }
    }
}

thread_local! {
    static OLD_LETTERS: Cell<bool> = const { Cell::new(false) };
    static LEFT_EMPTY: Cell<u32> = const { Cell::new(0) };
}

/// Leaves the characters empty that pixel-core's own font lacks (brackets and commas in the small letters, …) and this
/// one draws. For the comparison with an original alone (crates/pxs-port): every other pixel has to be the same then.
pub fn old_letters(on: bool) {
    OLD_LETTERS.set(on);
}

/// How many characters were left empty since the last call.
pub fn left_empty() -> u32 {
    LEFT_EMPTY.replace(0)
}

/// How many characters a text has as pixel-core counts them (a browser's string: a character beyond the first 65536
/// is two).
fn units(text: &str) -> i32 {
    crate::font::chars_of(text).map(|c| c.len_utf16() as i32).sum()
}

/// How wide a text is in the 5 × 7 font: pixel-core's sum, but for the letters of Asia (which it has none of).
fn wide(text: &str) -> i32 {
    let way = |c: char| if Font::Big.advance(c) == 6 { 6 * c.len_utf16() as i32 } else { Font::Big.advance(c) };
    (crate::font::chars_of(text).map(way).sum::<i32>() - 1).max(0)
}

// ---- what a function is given

/// The bytes at a place of the stack: a surface (a table that has them first) or the bytes themselves.
unsafe fn bytes<'a>(l: L, at: c_int) -> &'a mut Bytes {
    unsafe {
        let mut p = ffi::lua_touserdata(l, at);
        let mut size = ffi::lua_rawlen(l, at);
        if ffi::lua_type(l, at) == ffi::LUA_TTABLE {
            ffi::lua_rawgeti(l, at, 1);
            p = ffi::lua_touserdata(l, -1);
            size = ffi::lua_rawlen(l, -1);
            ffi::lua_pop(l, 1);
        }
        let p = p as *mut Bytes;
        if p.is_null() || size != size_of::<Bytes>() || (*p).magic != MAGIC {
            fail(l, c"a surface is called with a colon: surface:rect(x, y, w, h, colour)");
        }
        &mut *p
    }
}

/// Takes what was drawn from the script's budget: sixteen dots are one of it. A px alone is nothing beside its call.
unsafe fn settle(l: L, s: &mut Bytes) {
    // (0 stops the script at its next turn or call)
    unsafe { lua_setbudget(l, (lua_getbudget(l) - (std::mem::take(&mut s.drawn) >> 4) as ffi::lua_Integer).max(0)) }
}

unsafe fn fail(l: L, what: &CStr) -> ! {
    unsafe { ffi::luaL_error(l, what.as_ptr()) };
    unreachable!()
}

unsafe fn num(l: L, at: c_int) -> f64 {
    unsafe { ffi::luaL_checknumber(l, at) }
}

unsafe fn opt(l: L, at: c_int, or: f64) -> f64 {
    unsafe { ffi::luaL_optnumber(l, at, or) }
}

/// The n-th number of the table at a place of the stack (a place from the bottom), `or` where it has none.
unsafe fn nth(l: L, at: c_int, n: ffi::lua_Integer, or: f64) -> f64 {
    unsafe {
        ffi::lua_rawgeti(l, at, n);
        let mut is = 0;
        let v = ffi::lua_tonumberx(l, -1, &mut is);
        ffi::lua_pop(l, 1);
        if is == 0 { or } else { v }
    }
}

/// A colour: a list of red, green, blue and alpha, 0 to 255 each, as `pixelcore.hex` makes it.
unsafe fn colour(l: L, at: c_int) -> Colour {
    unsafe {
        if ffi::lua_type(l, at) != ffi::LUA_TTABLE {
            // (called with a point instead of a colon, everything stands one place too far left: say that)
            bytes(l, 1);
            fail(l, c"a colour is a list {red, green, blue, alpha}, as pixelcore.hex(\"#rrggbb\") and pixelcore.makePalette make it");
        }
        [nth(l, at, 1, 0.0), nth(l, at, 2, 0.0), nth(l, at, 3, 0.0), nth(l, at, 4, 255.0)]
    }
}

/// The text at a place of the stack, as long as it stays there.
unsafe fn text<'a>(l: L, at: c_int) -> &'a str {
    unsafe {
        let mut n = 0;
        let p = ffi::luaL_checklstring(l, at, &mut n);
        std::str::from_utf8(std::slice::from_raw_parts(p as *const u8, n)).unwrap_or("?")
    }
}

/// A field of the table at a place of the stack, on top of the stack; its type.
unsafe fn field(l: L, at: c_int, name: &CStr) -> c_int {
    unsafe {
        ffi::lua_pushstring(l, name.as_ptr());
        ffi::lua_rawget(l, at)
    }
}

unsafe fn whole(l: L, v: f64) -> c_int {
    unsafe {
        if v.abs() < 9e15 { ffi::lua_pushinteger(l, v as ffi::lua_Integer) } else { ffi::lua_pushnumber(l, v) }
    }
    1
}

// ---- the surface's functions

unsafe extern "C-unwind" fn set_offset(l: L) -> c_int {
    unsafe {
        let (x, y) = (place(num(l, 2)).unwrap_or(0), place(num(l, 3)).unwrap_or(0));
        let s = bytes(l, 1);
        (s.ox, s.oy) = (x, y);
        if ffi::lua_type(l, 1) == ffi::LUA_TTABLE {
            ffi::lua_pushstring(l, c"ox".as_ptr());
            ffi::lua_pushinteger(l, x as ffi::lua_Integer);
            ffi::lua_rawset(l, 1);
            ffi::lua_pushstring(l, c"oy".as_ptr());
            ffi::lua_pushinteger(l, y as ffi::lua_Integer);
            ffi::lua_rawset(l, 1);
        }
    }
    0
}

unsafe extern "C-unwind" fn clear(l: L) -> c_int {
    unsafe {
        let c = colour(l, 2);
        let c = c.map(clamped);
        let s = bytes(l, 1);
        for p in s.data.as_chunks_mut::<4>().0 {
            *p = c;
        }
        s.drawn = s.data.len() / 4;
        settle(l, s);
    }
    0
}

unsafe extern "C-unwind" fn px(l: L) -> c_int {
    unsafe {
        let c = colour(l, 4);
        bytes(l, 1).px(num(l, 2), num(l, 3), &c);
    }
    0
}

unsafe extern "C-unwind" fn blend_px(l: L) -> c_int {
    unsafe {
        let c = colour(l, 4);
        bytes(l, 1).blend_px(num(l, 2), num(l, 3), &c, num(l, 5));
    }
    0
}

unsafe extern "C-unwind" fn add_px(l: L) -> c_int {
    unsafe {
        let c = colour(l, 4);
        bytes(l, 1).add_px(num(l, 2), num(l, 3), &c, opt(l, 5, 0.5));
    }
    0
}

unsafe extern "C-unwind" fn rect(l: L) -> c_int {
    unsafe {
        let c = colour(l, 6);
        let s = bytes(l, 1);
        s.rect(num(l, 2), num(l, 3), num(l, 4), num(l, 5), &c);
        settle(l, s);
    }
    0
}

unsafe extern "C-unwind" fn rect_blend(l: L) -> c_int {
    unsafe {
        let c = colour(l, 6);
        let s = bytes(l, 1);
        s.rect_blend(num(l, 2), num(l, 3), num(l, 4), num(l, 5), &c, num(l, 7));
        settle(l, s);
    }
    0
}

unsafe extern "C-unwind" fn frame(l: L) -> c_int {
    unsafe {
        let c = colour(l, 6);
        let s = bytes(l, 1);
        s.frame(num(l, 2), num(l, 3), num(l, 4), num(l, 5), &c);
        settle(l, s);
    }
    0
}

unsafe extern "C-unwind" fn panel(l: L) -> c_int {
    unsafe {
        let (x, y, w, h) = (num(l, 2), num(l, 3), num(l, 4), num(l, 5));
        let (fill, border) = (colour(l, 6), colour(l, 7));
        let light = if ffi::lua_toboolean(l, 8) != 0 { Some(colour(l, 8)) } else { None };
        let s = bytes(l, 1);
        s.rect(x + 1.0, y + 1.0, w - 2.0, h - 2.0, &fill);
        s.frame(x, y, w, h, &border);
        if let Some(c) = light.filter(|_| w > 4.0 && h > 3.0) {
            s.rect(x + 2.0, y + 1.0, w - 4.0, 1.0, &c);
        }
        settle(l, s);
    }
    0
}

/// The most colours a gradient has: more than a picture has rows to show them in would be a mistake.
const STOPS: usize = 64;

unsafe extern "C-unwind" fn dither_grad_v(l: L) -> c_int {
    unsafe {
        let (x, y, w, h) = (num(l, 2), num(l, 3), num(l, 4), num(l, 5));
        ffi::luaL_checktype(l, 6, ffi::LUA_TTABLE);
        let n = ffi::lua_rawlen(l, 6);
        if n > STOPS {
            fail(l, c"ditherGradV: at most 64 colours");
        }
        let mut stops = [[0.0; 4]; STOPS];
        for (i, stop) in stops.iter_mut().enumerate().take(n) {
            ffi::lua_rawgeti(l, 6, i as ffi::lua_Integer + 1);
            *stop = colour(l, ffi::lua_gettop(l));
            ffi::lua_pop(l, 1);
        }
        let s = bytes(l, 1);
        if n == 0 || w <= 0.0 || h <= 0.0 {
            return 0;
        }
        if n == 1 {
            s.rect(x, y, w, h, &stops[0]);
            settle(l, s);
            return 0;
        }
        let segs = (n - 1) as f64;
        let last = (round(h) - 1.0).max(1.0);
        s.dithered(x, y, w, h, |dy, thresh| {
            let t = (dy as f64 / last) * segs;
            let i = t.floor().min(segs - 1.0);
            &stops[i as usize + (t - i > thresh) as usize]
        });
        settle(l, s);
    }
    0
}

unsafe extern "C-unwind" fn dither_rect(l: L) -> c_int {
    unsafe {
        let (a, b, ratio) = (colour(l, 6), colour(l, 7), num(l, 8));
        let s = bytes(l, 1);
        s.dithered(num(l, 2), num(l, 3), num(l, 4), num(l, 5), |_, thresh| if ratio > thresh { &b } else { &a });
        settle(l, s);
    }
    0
}

unsafe extern "C-unwind" fn line(l: L) -> c_int {
    unsafe {
        let c = colour(l, 6);
        let s = bytes(l, 1);
        s.line(num(l, 2), num(l, 3), num(l, 4), num(l, 5), &c);
        settle(l, s);
    }
    0
}

unsafe extern "C-unwind" fn circle(l: L) -> c_int {
    unsafe {
        let c = colour(l, 5);
        let s = bytes(l, 1);
        s.circle(num(l, 2), num(l, 3), num(l, 4), &c);
        settle(l, s);
    }
    0
}

unsafe extern "C-unwind" fn glow(l: L) -> c_int {
    unsafe {
        let c = colour(l, 5);
        let s = bytes(l, 1);
        s.glow(num(l, 2), num(l, 3), num(l, 4), &c, opt(l, 6, 0.45));
        settle(l, s);
    }
    0
}

unsafe extern "C-unwind" fn ring(l: L) -> c_int {
    unsafe {
        let c = colour(l, 5);
        let s = bytes(l, 1);
        s.ring(num(l, 2), num(l, 3), num(l, 4), &c, opt(l, 6, 0.0), opt(l, 7, 0.0));
        settle(l, s);
    }
    0
}

/// The colours of a sprite's characters: looked up once a call for each it uses.
struct Inks {
    known: [bool; 128],
    inks: [Option<Colour>; 128],
}

impl Inks {
    unsafe fn get(&mut self, l: L, palette: c_int, ch: u8) -> Option<Colour> {
        if ch == b'.' || ch == b' ' || ch >= 128 {
            return None;
        }
        let i = ch as usize;
        if !self.known[i] {
            self.known[i] = true;
            unsafe {
                ffi::lua_pushlstring(l, (&raw const ch).cast(), 1);
                if ffi::lua_rawget(l, palette) == ffi::LUA_TTABLE {
                    self.inks[i] = Some(colour(l, ffi::lua_gettop(l)));
                }
                ffi::lua_pop(l, 1);
            }
        }
        self.inks[i]
    }
}

/// The most rows a sprite has: a picture as high as the largest screen.
const ROWS: usize = 4096;

/// A row of a sprite: Lua keeps the text as long as the list of rows has it, and nothing runs meanwhile that could
/// change the list.
unsafe fn row<'a>(l: L, at: c_int, y: i64) -> &'a [u8] {
    unsafe {
        ffi::lua_rawgeti(l, at, y + 1);
        let mut n = 0;
        let p = if ffi::lua_type(l, -1) == ffi::LUA_TSTRING { ffi::lua_tolstring(l, -1, &mut n) } else { std::ptr::null() };
        ffi::lua_pop(l, 1);
        if p.is_null() { &[] } else { std::slice::from_raw_parts(p as *const u8, n) }
    }
}

unsafe extern "C-unwind" fn sprite(l: L) -> c_int {
    unsafe {
        ffi::lua_settop(l, 6);
        ffi::luaL_checktype(l, 2, ffi::LUA_TTABLE);
        ffi::luaL_checktype(l, 3, ffi::LUA_TTABLE);
        let (x, y) = (round(num(l, 4)), round(num(l, 5)));
        let h = ffi::lua_rawlen(l, 2).min(ROWS) as i64;
        let s = bytes(l, 1);
        if h == 0 || !(x.abs() < 1e9 && y.abs() < 1e9) {
            return 0;
        }
        let (mut scale, mut alpha, mut flip_x, mut flip_y, mut flash, mut outline) = (1.0, 1.0, false, false, None, None);
        if ffi::lua_type(l, 6) == ffi::LUA_TTABLE {
            if field(l, 6, c"scale") == ffi::LUA_TNUMBER {
                scale = round(ffi::lua_tonumberx(l, -1, std::ptr::null_mut())).clamp(1.0, 256.0);
            }
            if field(l, 6, c"alpha") == ffi::LUA_TNUMBER {
                alpha = ffi::lua_tonumberx(l, -1, std::ptr::null_mut());
            }
            field(l, 6, c"flipX");
            flip_x = ffi::lua_toboolean(l, -1) != 0;
            field(l, 6, c"flipY");
            flip_y = ffi::lua_toboolean(l, -1) != 0;
            if field(l, 6, c"flash") == ffi::LUA_TTABLE {
                flash = Some(colour(l, ffi::lua_gettop(l)));
            }
            if field(l, 6, c"outline") == ffi::LUA_TTABLE {
                outline = Some(colour(l, ffi::lua_gettop(l)));
            }
        }
        let w = row(l, 2, 0).len() as i64;
        let mut inks = Inks { known: [false; 128], inks: [None; 128] };
        let place = |sx: i64, sy: i64| {
            let dx = if flip_x { w - 1 - sx } else { sx };
            let dy = if flip_y { h - 1 - sy } else { sy };
            (x + dx as f64 * scale, y + dy as f64 * scale)
        };
        if let Some(c) = outline {
            // the row above, this one and the one below: which of their pixels show, one more at each end
            let mut shows = |y: i64, x: i64| -> bool {
                x >= 0 && x < w && y >= 0 && y < h && row(l, 2, y).get(x as usize).is_some_and(|&ch| inks.get(l, 3, ch).is_some())
            };
            for sy in -1..=h {
                s.drawn += 4 * w as usize;
                for sx in -1..=w {
                    if !shows(sy, sx) && (shows(sy, sx - 1) || shows(sy, sx + 1) || shows(sy - 1, sx) || shows(sy + 1, sx)) {
                        let (dx, dy) = place(sx, sy);
                        if scale == 1.0 { s.px(dx, dy, &c) } else { s.rect(dx, dy, scale, scale, &c) }
                    }
                }
            }
        }
        for sy in 0..h {
            let of = row(l, 2, sy);
            s.drawn += of.len();
            for (sx, &ch) in of.iter().enumerate() {
                if ch == b'.' || ch == b' ' {
                    continue;
                }
                let Some(c) = flash.or_else(|| inks.get(l, 3, ch)) else { continue };
                let (dx, dy) = place(sx as i64, sy);
                match (scale == 1.0, alpha < 1.0) {
                    (true, true) => s.blend_px(dx, dy, &c, alpha),
                    (true, false) => s.px(dx, dy, &c),
                    (false, true) => s.rect_blend(dx, dy, scale, scale, &c, alpha),
                    (false, false) => s.rect(dx, dy, scale, scale, &c),
                }
            }
        }
        settle(l, s);
    }
    0
}

unsafe extern "C-unwind" fn measure_text(l: L) -> c_int {
    unsafe {
        whole(l, wide(text(l, 2)) as f64 * opt(l, 3, 1.0))
    }
}

/// Where a text of this width begins: "left" (or nothing), "center" or "right" of x.
unsafe fn aligned(l: L, at: c_int, x: i32, width: i32) -> i32 {
    unsafe {
        if ffi::lua_type(l, at) != ffi::LUA_TSTRING {
            return x;
        }
        match text(l, at) {
            "center" => x - width.div_euclid(2),
            "right" => x - width,
            _ => x,
        }
    }
}

unsafe extern "C-unwind" fn draw_text(l: L) -> c_int {
    unsafe {
        ffi::lua_settop(l, 6);
        let t = text(l, 2);
        let (x, y) = (place(num(l, 3)).unwrap_or(-9999), place(num(l, 4)).unwrap_or(-9999));
        let c = colour(l, 5);
        let (mut scale, mut shadow) = (1, None);
        let options = ffi::lua_type(l, 6) == ffi::LUA_TTABLE;
        if options {
            if field(l, 6, c"scale") == ffi::LUA_TNUMBER {
                scale = round(ffi::lua_tonumberx(l, -1, std::ptr::null_mut())).clamp(1.0, 64.0) as i32;
            }
            if field(l, 6, c"shadow") == ffi::LUA_TTABLE {
                shadow = Some(colour(l, ffi::lua_gettop(l)));
            }
            field(l, 6, c"align");
        }
        let width = wide(t) * scale;
        let x = if options { aligned(l, ffi::lua_gettop(l), x, width) } else { x };
        let s = bytes(l, 1);
        if let Some(c) = shadow {
            s.text(Font::Big, t, x + scale, y + scale, scale, &c);
        }
        s.text(Font::Big, t, x, y, scale, &c);
        settle(l, s);
        whole(l, width as f64)
    }
}

unsafe extern "C-unwind" fn draw_tiny(l: L) -> c_int {
    unsafe {
        let t = text(l, 2);
        let (x, y) = (place(num(l, 3)).unwrap_or(-9999), place(num(l, 4)).unwrap_or(-9999));
        let c = colour(l, 5);
        let n = units(t);
        let width = if n == 0 { 0 } else { n * 4 - 1 };
        let x = aligned(l, 6, x, width);
        let s = bytes(l, 1);
        s.text(Font::Tiny, t, x, y, 1, &c);
        settle(l, s);
        whole(l, width as f64)
    }
}

// ---- the bytes themselves

/// `bytes[i]`, counted from 1; `#bytes` is how many. A name is one of their functions.
unsafe extern "C-unwind" fn bytes_get(l: L) -> c_int {
    unsafe {
        let b = bytes(l, 1);
        if ffi::lua_type(l, 2) == ffi::LUA_TNUMBER {
            let i = ffi::lua_tonumberx(l, 2, std::ptr::null_mut());
            if i >= 1.0 && i <= b.data.len() as f64 && i.fract() == 0.0 {
                ffi::lua_pushinteger(l, b.data[i as usize - 1] as ffi::lua_Integer);
            } else {
                ffi::lua_pushnil(l);
            }
            return 1;
        }
        ffi::lua_pushvalue(l, 2);
        ffi::lua_rawget(l, ffi::lua_upvalueindex(1));
    }
    1
}

unsafe extern "C-unwind" fn bytes_put(l: L) -> c_int {
    unsafe {
        let (i, v) = (num(l, 2), num(l, 3));
        let b = bytes(l, 1);
        if i >= 1.0 && i <= b.data.len() as f64 && i.fract() == 0.0 {
            b.data[i as usize - 1] = clamped(v);
        }
    }
    0
}

unsafe extern "C-unwind" fn bytes_len(l: L) -> c_int {
    unsafe { whole(l, bytes(l, 1).data.len() as f64) }
}

/// `bytes:set(other, from)`: the other's bytes into these, from the place `from` (0: the beginning).
unsafe extern "C-unwind" fn bytes_set(l: L) -> c_int {
    unsafe {
        // bytes:set(other, at, from, to): the bytes of `other` from place `from` up to but not with `to` (all of them,
        // if not said), put down from place `at` on; places are counted from 0
        let at = opt(l, 3, 0.0).clamp(0.0, 1e9) as usize;
        let from = opt(l, 4, 0.0).clamp(0.0, 1e9) as usize;
        let to = opt(l, 5, 1e9).clamp(0.0, 1e9) as usize;
        let b = bytes(l, 1);
        let o = bytes(l, 2);
        let to = to.min(o.data.len());
        let from = from.min(to);
        if at + (to - from) > b.data.len() {
            fail(l, c"set: more bytes than there is room for");
        }
        if std::ptr::eq(b, o) {
            b.data.copy_within(from..to, at);
        } else {
            b.data[at..at + (to - from)].copy_from_slice(&o.data[from..to]);
        }
        b.drawn = (to - from) / 4;
        settle(l, b);
    }
    0
}

unsafe extern "C-unwind" fn bytes_fill(l: L) -> c_int {
    unsafe {
        let v = clamped(num(l, 2));
        let b = bytes(l, 1);
        b.data.fill(v);
        b.drawn = b.data.len() / 4;
        settle(l, b);
    }
    0
}

unsafe extern "C-unwind" fn bytes_drop(l: L) -> c_int {
    unsafe {
        let p = ffi::lua_touserdata(l, 1) as *mut Bytes;
        if !p.is_null() && (*p).magic == MAGIC {
            // (nothing may use it after this, whatever still holds it)
            (*p).magic = 0;
            std::ptr::drop_in_place(p);
        }
    }
    0
}

// ---- numbers

/// Sine and its kin in plain arithmetic: the same bits on every machine and in every browser, which their own libraries
/// do not promise. `tools/port/maths.mjs` is the twin the originals are run with.
pub mod maths {
    const PIO2_1: f64 = 1.570_796_326_734_125_614_17e+00;
    const PIO2_1T: f64 = 6.077_100_506_506_192_249_32e-11;
    const INVPIO2: f64 = 6.366_197_723_675_813_824_33e-01;
    const S: [f64; 6] = [-1.666_666_666_666_663_243_48e-01, 8.333_333_333_322_489_461_24e-03, -1.984_126_982_985_794_931_34e-04, 2.755_731_370_707_006_767_89e-06, -2.505_076_025_340_686_341_95e-08, 1.589_690_995_211_550_102_21e-10];
    const C: [f64; 6] = [4.166_666_666_666_660_190_37e-02, -1.388_888_888_887_410_957_49e-03, 2.480_158_728_947_672_941_78e-05, -2.755_731_435_139_066_330_35e-07, 2.087_572_321_298_174_827_90e-09, -1.135_964_755_778_819_482_65e-11];

    fn ksin(x: f64, y: f64) -> f64 {
        let z = x * x;
        let w = z * z;
        let r = S[1] + z * (S[2] + z * S[3]) + z * w * (S[4] + z * S[5]);
        let v = z * x;
        x - ((z * (0.5 * y - v * r) - y) - v * S[0])
    }

    fn kcos(x: f64, y: f64) -> f64 {
        let z = x * x;
        let w = z * z;
        let r = z * (C[0] + z * (C[1] + z * C[2])) + w * w * (C[3] + z * (C[4] + z * C[5]));
        let hz = 0.5 * z;
        let w = 1.0 - hz;
        w + (((1.0 - w) - hz) + (z * r - x * y))
    }

    /// The quarter of the circle x lies in, and how far from its middle, in two parts.
    fn quarter(x: f64) -> (i32, f64, f64) {
        let n = (x * INVPIO2 + 0.5).floor();
        let r = x - n * PIO2_1;
        let w = n * PIO2_1T;
        let y0 = r - w;
        ((((n % 4.0) + 4.0) % 4.0) as i32, y0, (r - y0) - w)
    }

    pub fn sin(x: f64) -> f64 {
        let (q, a, b) = quarter(x);
        match q {
            0 => ksin(a, b),
            1 => kcos(a, b),
            2 => -ksin(a, b),
            _ => -kcos(a, b),
        }
    }

    pub fn cos(x: f64) -> f64 {
        let (q, a, b) = quarter(x);
        match q {
            0 => kcos(a, b),
            1 => -ksin(a, b),
            2 => -kcos(a, b),
            _ => ksin(a, b),
        }
    }

    pub fn tan(x: f64) -> f64 {
        sin(x) / cos(x)
    }

    const AT: [f64; 11] = [
        3.333_333_333_333_293_180_27e-01, -1.999_999_999_987_648_324_76e-01, 1.428_571_427_250_346_637_11e-01, -1.111_111_040_546_235_578_80e-01,
        9.090_887_133_436_506_561_96e-02, -7.691_876_205_044_829_994_95e-02, 6.661_073_137_387_531_206_69e-02, -5.833_570_133_790_573_486_45e-02,
        4.976_877_994_615_932_360_17e-02, -3.653_157_274_421_691_552_70e-02, 1.628_582_011_536_578_236_23e-02,
    ];
    const ATAN_HI: [f64; 5] = [0.0, 4.636_476_090_008_060_935_15e-01, 7.853_981_633_974_482_789_99e-01, 9.827_937_232_473_290_540_82e-01, 1.570_796_326_794_896_558_00e+00];
    const ATAN_LO: [f64; 5] = [0.0, 2.269_877_745_296_168_709_24e-17, 3.061_616_997_868_383_017_93e-17, 1.390_331_103_123_099_845_16e-17, 6.123_233_995_736_766_035_87e-17];

    fn atan_pos(x: f64) -> f64 {
        let (id, x) = if x < 0.4375 {
            if x < 1.862645149230957e-09 {
                return x;
            }
            (0, x)
        } else if x < 0.6875 {
            (1, (2.0 * x - 1.0) / (2.0 + x))
        } else if x < 1.1875 {
            (2, (x - 1.0) / (x + 1.0))
        } else if x < 2.4375 {
            (3, (x - 1.5) / (1.0 + 1.5 * x))
        } else {
            (4, -1.0 / x)
        };
        let z = x * x;
        let w = z * z;
        let s1 = z * (AT[0] + w * (AT[2] + w * (AT[4] + w * (AT[6] + w * (AT[8] + w * AT[10])))));
        let s2 = w * (AT[1] + w * (AT[3] + w * (AT[5] + w * (AT[7] + w * AT[9]))));
        if id == 0 { x - x * (s1 + s2) } else { ATAN_HI[id] - ((x * (s1 + s2) - ATAN_LO[id]) - x) }
    }

    const PI: f64 = std::f64::consts::PI;
    const PI_LO: f64 = 1.224_646_799_147_353_177_2e-16;

    pub fn atan2(y: f64, x: f64) -> f64 {
        if y == 0.0 {
            return if x >= 0.0 { 0.0 } else { PI };
        }
        if x == 0.0 {
            return if y < 0.0 { -PI / 2.0 } else { PI / 2.0 };
        }
        let z = atan_pos((y / x).abs());
        match (x > 0.0, y > 0.0) {
            (true, true) => z,
            (true, false) => -z,
            (false, true) => PI - (z - PI_LO),
            (false, false) => (z - PI_LO) - PI,
        }
    }

    pub fn asin(x: f64) -> f64 {
        if x.abs() <= 1.0 { atan2(x, ((1.0 - x) * (1.0 + x)).sqrt()) } else { f64::NAN }
    }

    pub fn acos(x: f64) -> f64 {
        if x.abs() <= 1.0 { atan2(((1.0 - x) * (1.0 + x)).sqrt(), x) } else { f64::NAN }
    }

    const LN2_HI: f64 = 6.931_471_803_691_238_164_90e-01;
    const LN2_LO: f64 = 1.908_214_929_270_587_700_02e-10;
    const INVLN2: f64 = 1.442_695_040_888_963_387_00e+00;
    const P: [f64; 5] = [1.666_666_666_666_660_190_37e-01, -2.777_777_777_701_559_338_42e-03, 6.613_756_321_437_934_361_17e-05, -1.653_390_220_546_525_153_90e-06, 4.138_136_797_057_238_460_39e-08];

    pub fn exp(x: f64) -> f64 {
        if !(x.abs() < 1000.0) {
            return if x > 0.0 { f64::INFINITY } else if x < 0.0 { 0.0 } else { f64::NAN };
        }
        let (mut k, mut hi, mut lo, mut x) = (0, x, 0.0, x);
        if x.abs() > 0.34657359027997264 {
            k = if x < 0.0 { -((-x * INVLN2 + 0.5).floor() as i32) } else { (x * INVLN2 + 0.5).floor() as i32 };
            hi = x - k as f64 * LN2_HI;
            lo = k as f64 * LN2_LO;
            x = hi - lo;
        }
        let t = x * x;
        let c = x - t * (P[0] + t * (P[1] + t * (P[2] + t * (P[3] + t * P[4]))));
        if k == 0 {
            return 1.0 - ((x * c) / (c - 2.0) - x);
        }
        let mut y = 1.0 - ((lo - (x * c) / (2.0 - c)) - hi);
        while k > 0 {
            y *= 2.0;
            k -= 1;
        }
        while k < 0 {
            y *= 0.5;
            k += 1;
        }
        y
    }

    const LG: [f64; 7] = [6.666_666_666_666_735_130e-01, 3.999_999_999_940_941_908e-01, 2.857_142_874_366_239_149e-01, 2.222_219_843_214_978_396e-01, 1.818_357_216_161_805_012e-01, 1.531_383_769_920_937_332e-01, 1.479_819_860_511_658_591e-01];

    pub fn log(x: f64) -> f64 {
        if !(x > 0.0) {
            return if x == 0.0 { f64::NEG_INFINITY } else { f64::NAN };
        }
        if x.is_infinite() {
            return x;
        }
        // x = m · 2^k with m between √½ and √2
        let (mut m, mut k) = (x, 0.0);
        while m > std::f64::consts::SQRT_2 {
            m *= 0.5;
            k += 1.0;
        }
        while m < std::f64::consts::FRAC_1_SQRT_2 {
            m *= 2.0;
            k -= 1.0;
        }
        let f = m - 1.0;
        let hfsq = 0.5 * f * f;
        let s = f / (2.0 + f);
        let z = s * s;
        let w = z * z;
        let t1 = w * (LG[1] + w * (LG[3] + w * LG[5]));
        let t2 = z * (LG[0] + w * (LG[2] + w * (LG[4] + w * LG[6])));
        s * (hfsq + (t2 + t1)) + k * LN2_LO - hfsq + f + k * LN2_HI
    }

    /// x to the power of y. A whole y up to 64 is multiplied out, a half is the root; anything else goes through the
    /// logarithm, which is right to about 14 digits.
    pub fn pow(x: f64, y: f64) -> f64 {
        if y.floor() == y && y.abs() <= 64.0 {
            let (mut out, mut base, mut n) = (1.0, x, y.abs() as u32);
            while n > 0 {
                if n & 1 == 1 {
                    out *= base;
                }
                base *= base;
                n >>= 1;
            }
            return if y < 0.0 { 1.0 / out } else { out };
        }
        if y == 0.5 {
            return x.sqrt();
        }
        if x == 0.0 {
            return if y > 0.0 { 0.0 } else { f64::INFINITY };
        }
        exp(y * log(x))
    }

    /// The length of (a, b, …), as browsers work it out: against the largest, summed with what rounding lost.
    pub fn hypot(v: impl Iterator<Item = f64> + Clone) -> f64 {
        let max = v.clone().fold(0.0, |m: f64, x| if x.is_nan() || m.is_nan() { f64::NAN } else { m.max(x.abs()) });
        if max == 0.0 || !max.is_finite() {
            return max;
        }
        let (mut sum, mut lost) = (0.0, 0.0);
        for x in v {
            let n = x.abs() / max;
            let part = n * n - lost;
            let next = sum + part;
            lost = (next - sum) - part;
            sum = next;
        }
        sum.sqrt() * max
    }
}

macro_rules! of_one {
    ($name:ident, $f:path) => {
        unsafe extern "C-unwind" fn $name(l: L) -> c_int {
            unsafe { ffi::lua_pushnumber(l, $f(num(l, 1))) };
            1
        }
    };
}

of_one!(lua_sin, maths::sin);
of_one!(lua_cos, maths::cos);
of_one!(lua_tan, maths::tan);
of_one!(lua_asin, maths::asin);
of_one!(lua_acos, maths::acos);
of_one!(lua_exp, maths::exp);
of_one!(lua_log, maths::log);

fn single(x: f64) -> f64 {
    x as f32 as f64
}
of_one!(lua_fround, single);

unsafe extern "C-unwind" fn lua_atan2(l: L) -> c_int {
    unsafe { ffi::lua_pushnumber(l, maths::atan2(num(l, 1), num(l, 2))) };
    1
}

unsafe extern "C-unwind" fn lua_pow(l: L) -> c_int {
    unsafe { ffi::lua_pushnumber(l, maths::pow(num(l, 1), num(l, 2))) };
    1
}

unsafe extern "C-unwind" fn lua_hypot(l: L) -> c_int {
    unsafe {
        let n = ffi::lua_gettop(l).min(8);
        let mut v = [0.0; 8];
        for i in 0..n {
            v[i as usize] = num(l, i + 1);
        }
        ffi::lua_pushnumber(l, maths::hypot(v[..n as usize].iter().copied()));
    }
    1
}

/// A half goes up, for numbers below zero too: round(2.5) is 3, round(-2.5) is -2.
unsafe extern "C-unwind" fn lua_round(l: L) -> c_int {
    unsafe {
        if ffi::lua_isinteger(l, 1) != 0 {
            ffi::lua_settop(l, 1);
            return 1;
        }
        whole(l, round(num(l, 1)))
    }
}

/// The whole number towards zero, wrapped to 32 bits as JavaScript's `x | 0` does.
unsafe extern "C-unwind" fn lua_int(l: L) -> c_int {
    unsafe { ffi::lua_pushinteger(l, js_i32(num(l, 1)) as ffi::lua_Integer) };
    1
}

/// `x << n`, `x >>> n` and the product, each of 32-bit numbers as JavaScript has them.
unsafe extern "C-unwind" fn lua_shl(l: L) -> c_int {
    unsafe { ffi::lua_pushinteger(l, js_i32(num(l, 1)).wrapping_shl(js_i32(num(l, 2)) as u32) as ffi::lua_Integer) };
    1
}

unsafe extern "C-unwind" fn lua_shr(l: L) -> c_int {
    unsafe { ffi::lua_pushinteger(l, (js_i32(num(l, 1)) as u32).wrapping_shr(js_i32(num(l, 2)) as u32) as ffi::lua_Integer) };
    1
}

unsafe extern "C-unwind" fn lua_imul(l: L) -> c_int {
    unsafe { ffi::lua_pushinteger(l, js_i32(num(l, 1)).wrapping_mul(js_i32(num(l, 2))) as ffi::lua_Integer) };
    1
}

unsafe extern "C-unwind" fn lua_hash2d(l: L) -> c_int {
    unsafe { ffi::lua_pushnumber(l, hash2d(js_i32(num(l, 1)), js_i32(num(l, 2)), js_i32(opt(l, 3, 0.0)))) };
    1
}

/// One number of a generator: its state is the function's own.
unsafe extern "C-unwind" fn lua_roll(l: L) -> c_int {
    unsafe {
        let s = (ffi::lua_tointegerx(l, ffi::lua_upvalueindex(1), std::ptr::null_mut()) as u32).wrapping_add(0x6d2b79f5);
        ffi::lua_pushinteger(l, s as ffi::lua_Integer);
        ffi::lua_replace(l, ffi::lua_upvalueindex(1));
        let t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        let t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ffi::lua_pushnumber(l, (t ^ (t >> 14)) as f64 / 4294967296.0);
    }
    1
}

/// `sums(from, by, n)`: a list of what a number is that begins at `from` and grows by `by`, n times over: { from,
/// from + by, from + by + by … }, added up one after the other as a loop would.
unsafe extern "C-unwind" fn lua_sums(l: L) -> c_int {
    unsafe {
        let (mut v, by, n) = (num(l, 1), num(l, 2), num(l, 3).clamp(0.0, 1e6) as c_int);
        ffi::lua_createtable(l, n, 0);
        for i in 1..=n {
            ffi::lua_pushnumber(l, v);
            ffi::lua_rawseti(l, -2, i as ffi::lua_Integer);
            v += by;
        }
    }
    1
}

unsafe extern "C-unwind" fn lua_make_rng(l: L) -> c_int {
    unsafe {
        ffi::lua_pushinteger(l, js_i32(num(l, 1)) as u32 as ffi::lua_Integer);
        ffi::lua_pushcclosure(l, lua_roll, 1);
    }
    1
}

/// A number with so many digits after the point, a half away from zero (Lua's own `%.1f` takes the even one).
fn fixed(x: f64, digits: usize) -> String {
    let short = format!("{x:.digits$}");
    // (the shortest text that is exactly x shows whether the next digit is a 5 with nothing behind it)
    let exact = format!("{:.60}", x.abs());
    let Some(dot) = exact.find('.') else { return short };
    let rest = &exact[dot + 1 + digits..];
    if rest.starts_with('5') && rest[1..].bytes().all(|b| b == b'0') {
        let up = format!("{:.digits$}", x.abs() + 0.5 * 10f64.powi(-(digits as i32)) * (1.0 + 1e-12));
        return if x < 0.0 { format!("-{up}") } else { up };
    }
    short
}

// ---- together

/// The functions of a surface, by the names a game calls them.
const SURFACE: &[(&CStr, ffi::lua_CFunction)] = &[
    (c"setOffset", set_offset),
    (c"clear", clear),
    (c"px", px),
    (c"blendPx", blend_px),
    (c"addPx", add_px),
    (c"rect", rect),
    (c"rectBlend", rect_blend),
    (c"frame", frame),
    (c"panel", panel),
    (c"ditherGradV", dither_grad_v),
    (c"ditherRect", dither_rect),
    (c"line", line),
    (c"circle", circle),
    (c"glow", glow),
    (c"ring", ring),
    (c"sprite", sprite),
    (c"measureText", measure_text),
    (c"drawText", draw_text),
    (c"drawTiny", draw_tiny),
];

const NUMBERS: &[(&CStr, ffi::lua_CFunction)] = &[
    (c"sin", lua_sin),
    (c"cos", lua_cos),
    (c"tan", lua_tan),
    (c"asin", lua_asin),
    (c"acos", lua_acos),
    (c"atan2", lua_atan2),
    (c"exp", lua_exp),
    (c"log", lua_log),
    (c"pow", lua_pow),
    (c"hypot", lua_hypot),
    (c"round", lua_round),
    (c"int", lua_int),
    (c"shl", lua_shl),
    (c"shr", lua_shr),
    (c"imul", lua_imul),
    (c"fround", lua_fround),
    (c"hash2d", lua_hash2d),
    (c"sums", lua_sums),
    (c"makeRng", lua_make_rng),
];

const BYTES: &[(&CStr, ffi::lua_CFunction)] = &[(c"set", bytes_set), (c"fill", bytes_fill)];

/// The key of the bytes' metatable in Lua's registry.
const META: &CStr = c"pixelcore.bytes";

unsafe fn table_of(l: L, list: &[(&CStr, ffi::lua_CFunction)]) {
    unsafe {
        ffi::lua_createtable(l, 0, list.len() as c_int);
        for (name, f) in list {
            ffi::lua_pushcfunction(l, *f);
            ffi::lua_setfield(l, -2, name.as_ptr());
        }
    }
}

/// New bytes for Lua, all 0 or a copy, counted among the game's images.
fn new_bytes(lua: &Lua, (w, h): (i32, i32), data: Vec<u8>) -> mlua::Result<Value> {
    let pixels = data.len().div_ceil(4);
    let fits = |lua: &Lua| state(lua).borrow().images.fits(pixels);
    if !fits(lua) {
        // (surfaces the game let go of, which Lua's collector has not come by yet)
        lua.gc_collect()?;
        state(lua).borrow_mut().images.forget_unused_art();
    }
    if !fits(lua) {
        return Err(mlua::Error::runtime("pixelcore: the game's surfaces and images hold more pixels than they may; keep one and draw into it again"));
    }
    let room = state(lua).borrow_mut().images.room(pixels);
    let mut new = Some(Bytes { magic: MAGIC, w, h, ox: 0, oy: 0, data, drawn: 0, _room: Some(room) });
    unsafe {
        lua.exec_raw((), |l| {
            // (Lua may fail here for want of memory; then `new` is still ours)
            let p = ffi::lua_newuserdatauv(l, size_of::<Bytes>(), 0) as *mut Bytes;
            if let Some(b) = new.take() {
                std::ptr::write(p, b);
            }
            ffi::luaL_getmetatable(l, META.as_ptr());
            ffi::lua_setmetatable(l, -2);
        })
    }
}

/// What a game holds as a surface or bytes, read by `f`.
fn with_bytes<T>(lua: &Lua, v: Value, f: impl FnOnce(&Bytes) -> T) -> mlua::Result<T> {
    let mut out = None;
    let mut f = Some(f);
    unsafe {
        lua.exec_raw::<()>(v, |l| {
            let b = bytes(l, 1);
            out = f.take().map(|f| f(b));
        })?;
    }
    out.ok_or_else(|| mlua::Error::runtime("pixelcore: no surface"))
}

/// The library, made for a game that asks for it (`require("pixelcore")`).
pub(crate) fn open(lua: &Lua) -> mlua::Result<Value> {
    let native: Table = unsafe {
        lua.exec_raw((), |l| {
            table_of(l, NUMBERS);
            table_of(l, SURFACE);
            at_once::push(l, ffi::lua_gettop(l) - 1, ffi::lua_gettop(l));
            ffi::lua_setfield(l, -3, c"all".as_ptr());
            ffi::lua_setfield(l, -2, c"surface".as_ptr());
            // the bytes' metatable: Lua hands it to nobody (`__metatable`)
            ffi::luaL_newmetatable(l, META.as_ptr());
            table_of(l, BYTES);
            ffi::lua_pushcclosure(l, bytes_get, 1);
            ffi::lua_setfield(l, -2, c"__index".as_ptr());
            for (name, f) in [(c"__newindex", bytes_put as ffi::lua_CFunction), (c"__len", bytes_len), (c"__gc", bytes_drop)] {
                ffi::lua_pushcfunction(l, f);
                ffi::lua_setfield(l, -2, name.as_ptr());
            }
            ffi::lua_pushboolean(l, 0);
            ffi::lua_setfield(l, -2, c"__metatable".as_ptr());
            ffi::lua_pop(l, 1);
        })?
    };
    native.set(
        "bytes",
        lua.create_function(|lua, (w, h): (f64, Option<f64>)| {
            let n = if let Some(h) = h { w * h * 4.0 } else { w };
            if !(0.0..=(crate::gfx::IMAGE_PIXELS * 4) as f64).contains(&n) || h.is_some_and(|h| !(w >= 1.0 && h >= 1.0)) {
                return Err(mlua::Error::runtime("pixelcore: no such size of a surface"));
            }
            let size = h.map_or((0, 0), |h| (w as i32, h as i32));
            new_bytes(lua, size, vec![0; if h.is_some() { size.0 as usize * size.1 as usize * 4 } else { n as usize }])
        })?,
    )?;
    native.set("copy", lua.create_function(|lua, v: Value| {
        let data = with_bytes(lua, v, |b| b.data.clone())?;
        new_bytes(lua, (0, 0), data)
    })?)?;
    // the surface as an image of `gfx`: nothing on it is see-through, as nothing was on the page's canvas
    native.set(
        "image",
        lua.create_function(|lua, (v, image): (Value, Option<mlua::UserDataRef<ImageRef>>)| {
            let mut img = with_bytes(lua, v, |b| Image { w: b.w as u32, h: b.h as u32, rgba: b.data.clone() })?;
            for p in img.rgba.as_chunks_mut::<4>().0 {
                p[3] = 255;
            }
            if let Some(old) = image {
                old.0.edit(|i| *i = img);
                return Ok(old.clone());
            }
            let st = state(lua);
            let picture = st.borrow_mut().images.picture(img, false);
            Ok(ImageRef(picture))
        })?,
    )?;
    native.set("fixed", lua.create_function(|_, (x, digits): (f64, Option<u8>)| Ok(fixed(x, digits.unwrap_or(0).min(20) as usize)))?)?;
    native.set("sounds", lua.create_function(crate::lua_sound::in_place_of_built_in)?)?;
    crate::lua_api::script(lua, CODE.as_bytes(), "pixelcore.lua").call(native)
}
