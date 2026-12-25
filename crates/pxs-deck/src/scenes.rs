//! The Engine's own slides, painted at every moment `t` anew. A slide shows the game: its picture as it was given
//! (`Player::back`), laid there by whole pixels, each slide another way or another place of it. Nothing on them is made
//! up. Where there is no picture yet, a quiet sky in the game's colours stands behind the words.

use crate::keys::{self, ARROWS, CAP, Cap, WASD};
use crate::look::{Colours, Look, PLACES, Scale, lay, near, whole};
use crate::pixels::{H, Pal, Paper, Rgb, W, bayer, ease, luma, mixed, noise};
use crate::player::Spot;
use crate::talk::Talk;
use crate::{Along, Facts, Line, Show, Slide, Tr, facts};
use pxs_pxge::show::turned;
use pxs_runtime::Frame;
use pxs_runtime::sheet::Image;

/// What a slide is painted from.
pub struct Scene<'a> {
    pub slide: &'a Slide,
    pub pal: &'a Pal,
    pub t: f32,
    /// the game's picture, and what there is to see in it
    pub back: Option<(&'a Image, &'a Look)>,
    /// it is a clip that plays: then all of it is shown, for nobody knows where in it something will happen
    pub plays: bool,
}

/// How long all of the picture is seen before one goes along it, and how long that way is, there and back.
const ALL: f32 = 2.2;
const ALONG: f32 = 16.0;

/// How long each colour of the palette has its turn, each reference, each step of the loop, each person, each quest.
const COLOUR: f32 = 2.4;
const FRAME: f32 = 3.0;
const STEP: f32 = 4.2;
const PERSON: f32 = 3.6;
const QUEST: f32 = 4.0;

/// Whose turn it is among `n`, each `long` seconds, and since when.
pub fn turn(t: f32, n: usize, long: f32) -> (usize, f32) {
    let k = (t / long).rem_euclid(n.max(1) as f32);
    (k as usize, k.fract() * long)
}

impl Slide {
    /// Which part of its picture a slide shows just now: another number, and that part comes in over the one before.
    pub fn part(&self, t: f32) -> usize {
        match &self.show {
            Show::View(_) => (t.rem_euclid(ALL + ALONG) >= ALL) as usize,
            Show::Loop(steps) => turn(t, steps.len(), STEP).0,
            Show::Quests(stops) => turn(t, stops.len(), QUEST).0,
            _ => 0,
        }
    }

    /// Which cut of the game's clip belongs to this slide, `t` seconds after it opened, counted on past the last one
    /// (none: all of them, one after the other).
    pub fn cut(&self, t: f32) -> Option<usize> {
        match &self.show {
            Show::Goal => Some(0),
            Show::Loop(_) => Some(self.part(t)),
            Show::Against => Some(1),
            Show::Twist => Some(2),
            Show::End(..) => Some(3),
            _ => None,
        }
    }

    /// Where on the slide stands what matters: beside its words.
    fn beside(&self) -> (i32, i32) {
        match (&self.show, self.at) {
            (Show::Loop(_) | Show::End(..), _) | (_, "bottom") => (160, 66),
            (_, "left") => (236, 90),
            (_, "right") => (84, 90),
            (_, "middle") => (160, 90),
            _ => (200, 112),
        }
    }
}

/// The picture of a slide. `colours`: those of the slide of the palette.
pub fn paint(p: &mut Paper, s: &Scene, colours: &mut Colours) {
    match s.back {
        None => sky(p, s.pal, s.t),
        Some((img, look)) => {
            place(p, s, img, look);
            over(p, s, colours);
        }
    }
}

/// What lies on that picture besides words.
pub fn things(p: &mut Paper, s: &Scene, colours: &Colours) {
    let (t, pal, show) = (s.t, s.pal, &s.slide.show);
    let deep = mixed(pal.dark, pal.sky[1], 0.4);
    match show {
        Show::Palette => {
            let (now, _, since) = colour_now(t, colours);
            let (from, row) = shelf(t, colours);
            for (i, (x, side)) in row.into_iter().enumerate() {
                let on = from + i == now;
                // (it jumps when its turn comes)
                let up = if on { ((since / 0.4).min(1.0) * std::f32::consts::PI).sin() * 7.0 + 2.0 } else { 0.0 } as i32;
                chip(p, pal, (x - side / 2, 143 - side - up, side), colours.rgb[from + i], on);
            }
        }
        Show::References(r) => {
            for (i, (x, y, w, h)) in frames(r.len()).into_iter().enumerate() {
                p.rect(x - 3, y - 3, w + 6, h + 6, pal.dark);
                p.rect(x - 2, y - 2, w + 4, h + 4, if turn(t, r.len(), FRAME).0 == i { pal.glow } else { pal.sky[3] });
                p.rect(x - 1, y - 1, w + 2, h + 2, pal.dark);
                p.rect(x, y, w, h, deep);
            }
        }
        Show::Loop(steps) => (0..steps.len()).for_each(|i| mark(p, pal, W / 2 + (2 * i as i32 + 1 - steps.len() as i32) * 6, 128, i == s.slide.part(t))),
        Show::Quests(q) => (0..q.len()).for_each(|i| mark(p, pal, 22, stop(i) + 5, i == s.slide.part(t))),
        Show::Talk(_) => {
            let (x, y, w, h) = BOX;
            p.rect(x, y, w, h, pal.dark);
            p.rect(x + 1, y + 1, w - 2, h - 2, pal.sky[2]);
            p.rect(x + 2, y + 2, w - 4, h - 4, deep);
        }
        _ => {}
    }
}

/// So close that one sees every pixel: four times as large, or more where the picture is small.
fn close(size: (i32, i32), room: (i32, i32)) -> Scale {
    Scale { k: (near(size, room).k * 2).max(4), less: 1 }
}

/// The game's picture as this slide shows it.
fn place(p: &mut Paper, s: &Scene, img: &Image, look: &Look) {
    let (t, size, room, part) = (s.t, look.size, (p.w, p.h), s.slide.part(s.t));
    let (fw, fh) = (size.0 as f32, size.1 as f32);
    let middle = (fw / 2.0, fh / 2.0);
    let way = |a: (f32, f32), b: (f32, f32), k: f32| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
    let all = (whole(size, room).0, middle);
    let near = near(size, room);
    // (it stands still nowhere: a few pixels to and fro)
    let mut to = s.slide.beside();
    let drift = ((t * 0.4).sin() * 9.0).round() as i32;
    let (scale, at) = match &s.slide.show {
        Show::Outline => (close(size, room), if s.plays { middle } else { look.lines }),
        _ if s.plays => all,
        Show::View(along) if part == 1 => {
            let k = 0.5 - 0.5 * ((t.rem_euclid(ALL + ALONG) - ALL) / ALONG * std::f32::consts::TAU).cos();
            let row = look.places[3];
            (near, match along {
                Along::Across => (fw * k, row.1),
                Along::Down => (row.0, fh * k),
                Along::Slant => (fw * k, fh * k),
            })
        }
        Show::Light => (near, way(middle, look.light, ease(t, 0.3, 3.2))),
        // (it comes from the other side of the picture)
        Show::Goal => (near, way((fw - look.places[0].0, fh - look.places[0].1), look.places[0], ease(t, 0.3, 4.4))),
        Show::Against => (near, look.places[1]),
        Show::Twist => (near, look.places[2]),
        Show::End(..) => (near, look.places[0]),
        Show::Loop(_) | Show::Quests(_) => (near, look.places[3 + part % (PLACES - 3)]),
        _ => all,
    };
    if scale == all.0 || matches!(s.slide.show, Show::View(_)) {
        to = (W / 2, H / 2);
    } else if !matches!(s.slide.show, Show::Light | Show::Goal) {
        to.0 += if part % 2 == 0 { drift } else { -drift };
    }
    lay(p, img, scale, at, (to.0 + p.ox, to.1 + p.oy), s.pal.dark);
}

/// A colour without its colour, and a good deal darker.
fn grey(c: Rgb, dark: Rgb) -> Rgb {
    mixed(dark, [luma(c) as u8; 3], 0.55)
}

/// What the light does on the picture, each slide's own.
fn over(p: &mut Paper, s: &Scene, colours: &mut Colours) {
    let (t, dark, (cx, cy)) = (s.t, s.pal.dark, s.slide.beside());
    let off = |x: i32, y: i32| ((x - cx) as f32).hypot((y - cy) as f32 * 1.3);
    match &s.slide.show {
        Show::Mood | Show::View(_) | Show::Loop(_) | Show::Goal => {}
        // only the colour that has its turn keeps its colour (at first all of them)
        Show::Palette => {
            let (now, before, since) = colour_now(t, colours);
            let (k, w, ox, oy) = (ease(since, 0.0, 0.7), p.w as usize, p.ox, p.oy);
            p.all(|x, y, c| {
                let on = if turned((x + ox) as usize, (y + oy) as usize, w, k) { Some(now) } else { before };
                if on.is_none_or(|on| colours.nearest(c) == on) { c } else { grey(c, dark) }
            });
        }
        // what lies in the dark dims, and what is far from the brightest place (in a clip that place wanders)
        Show::Light => {
            let (fall, r) = (ease(t, 1.0, 3.6), 84.0 + (t * 1.1).sin() * 4.0);
            p.toward(dark, |x, y, c| {
                let far = if s.plays { 0.0 } else { ((off(x, y) / r - 0.75) * 1.5).clamp(0.0, 1.0) };
                let deep = (0.7 - luma(c) as f32 / 255.0).max(0.0);
                fall * if s.plays { deep * 1.3 } else { far * 0.6 + deep * 0.5 }
            });
        }
        // every few seconds all that is no edge steps back, and one sees how the lines are drawn
        Show::Outline => {
            let k = t.rem_euclid(9.0);
            let k = ease(k, 1.4, 2.6) * (1.0 - ease(k, 6.4, 7.6));
            let one = s.back.map_or(4, |(_, look)| close(look.size, (p.w, p.h)).k);
            let was = p.clone();
            let light = |x: i32, y: i32| {
                let i = (((y + was.oy).clamp(0, was.h - 1) * was.w + (x + was.ox).clamp(0, was.w - 1)) * 4) as usize;
                luma([was.px[i], was.px[i + 1], was.px[i + 2]])
            };
            p.all(|x, y, c| {
                let edge = || [(one, 0), (-one, 0), (0, one), (0, -one)].iter().any(|(dx, dy)| light(x + dx, y + dy) - luma(c) > 24);
                if turned((x + was.ox) as usize, (y + was.oy) as usize, was.w as usize, k) && !edge() { mixed(c, dark, 0.6) } else { c }
            });
        }
        // it closes in from the edges, and gives a little way again
        Show::Against => p.toward(dark, |x, y, _| ease(t, 0.2, 2.4) * (off(x, y) / 150.0 - 0.3 + (t * 0.9).sin() * 0.06)),
        // the colours are only here, and spread from here
        Show::Twist => {
            let r = 40.0 + ease(t, 0.6, 5.0) * 60.0 + (t * 0.8).sin() * 5.0;
            p.all(|x, y, c| if off(x, y) + bayer(x, y) * 34.0 > r { grey(c, dark) } else { c });
        }
        // one picture: to the left as it is, to the right as it would be without its light
        Show::End(win, lose) => p.all(|x, y, c| {
            let seam = (90 - y) as f32 * 0.16 + (y as f32 * 0.09 + t * 0.7).sin() * 3.0;
            let lost = if win.is_empty() { true } else { !lose.is_empty() && (x - W / 2) as f32 - seam > bayer(x, y) * 26.0 - 13.0 };
            if lost { mixed(grey(c, dark), dark, 0.25) } else { c }
        }),
        // (the keys and what they do have the left of it)
        Show::Controls(_) => p.toward(dark, |x, _, _| 0.85 - x as f32 / W as f32 * 0.6),
        // the words have the slide: the picture lies far back in the dark, as deep as a cloud over it is thick
        _ => {
            p.all(|_, _, c| mixed(grey(c, dark), c, 0.4));
            p.toward(dark, |x, y, _| 0.3 + 0.45 * noise(x as f32 / 70.0 + t * 0.16, y as f32 / 34.0 - t * 0.05));
        }
    }
}

/// Bands of the game's cool colours from the top down, each dithered into the next, that move slowly, as thin cloud does.
fn sky(p: &mut Paper, pal: &Pal, t: f32) {
    let (top, h) = (-p.oy, p.h as f32);
    p.all(|x, y, _| {
        let k = (y - top) as f32 / h * 3.4 - 0.2 + (noise(x as f32 / 90.0 + t * 0.07, y as f32 / 26.0 + t * 0.02) - 0.5) * 1.1;
        let k = k.clamp(0.0, 3.0);
        // (flat bands with a dithered seam between them, not one long gravel of dots)
        let next = (k.fract() - 0.5) * 1.7 + 0.5 > bayer(x, y);
        pal.sky[(k as usize + next as usize).min(3)]
    });
}

/// A small stone for each step of a way: the one that has its turn shines.
fn mark(p: &mut Paper, pal: &Pal, x: i32, y: i32, on: bool) {
    for (r, c) in [(4, pal.dark), (3, if on { pal.glow } else { mixed(pal.dark, pal.bright, 0.5) }), (2, if on { pal.bright } else { pal.dark })] {
        p.each(x - r, y - r, r * 2 + 1, r * 2 + 1, |px, py, was| if (px - x).abs() + (py - y).abs() <= r { c } else { was });
    }
}

// ---- the palette

/// How many colours stand beside each other: a larger palette comes one row after the other.
const ROW: usize = 12;

/// The colour that has its turn, the one before it, and since when.
fn colour_now(t: f32, c: &Colours) -> (usize, Option<usize>, f32) {
    let (i, since) = turn(t, c.turns.len(), COLOUR);
    (c.turns[i], (t >= COLOUR).then(|| c.turns[(i + c.turns.len() - 1) % c.turns.len()]), since)
}

/// The large words of a slide: as they are, but the slide of the palette counts the colours that stand on it, which are
/// more than the game names where its picture brings some.
pub fn title(s: &Slide, f: &Facts, c: &Colours, tr: Tr) -> String {
    let own = || f.deck.slides.iter().any(|o| o.id == s.id && !o.title.trim().is_empty());
    if s.show == Show::Palette && c.rgb.len() > f.palette.len() && !own() { crate::how_many(c.rgb.len(), tr) } else { s.title.clone() }
}

/// The colours that stand there now: the first one, and the middle of each and its side.
fn shelf(t: f32, c: &Colours) -> (usize, Vec<(i32, i32)>) {
    let from = colour_now(t, c).0 / ROW * ROW;
    let n = (c.rgb.len() - from).min(ROW) as i32;
    let gap = (304 / n).min(48);
    (from, (0..n).map(|i| (W / 2 - gap * (n - 1) / 2 + i * gap, (gap - 8).clamp(14, 24))).collect())
}

/// A piece of one colour: its corners cut, lit from the upper left, its shadow side dithered.
fn chip(p: &mut Paper, pal: &Pal, (x, y, side): (i32, i32, i32), c: Rgb, on: bool) {
    let (light, deep) = (mixed(c, [255; 3], 0.35), mixed(c, pal.dark, 0.45));
    let rim = if on { pal.bright } else { pal.dark };
    p.each(x - 1, y - 1, side + 2, side + 2, |px, py, was| {
        let (i, j) = (px - x, py - y);
        let (out, n) = (i.min(j).min(side - 1 - i).min(side - 1 - j), side - 1);
        // (how many steps from the nearest corner)
        let corner = i.min(n - i) + j.min(n - j);
        match out {
            _ if corner < 1 => was,
            _ if out < 0 || corner < 3 => rim,
            0 if i == 0 || j == 0 => light,
            0 => deep,
            _ if (i + j) as f32 / (2 * n) as f32 - 0.35 > bayer(px, py) => deep,
            _ => c,
        }
    });
}

/// Where the pictures of the references hang, for `n` of them.
fn frames(n: usize) -> Vec<(i32, i32, i32, i32)> {
    let n = n.clamp(1, 5) as i32;
    let (w, gap) = [(112, 0), (96, 20), (82, 16), (64, 13), (52, 10)][n as usize - 1];
    let h = w * 3 / 4;
    let x0 = 160 - (n * w + (n - 1) * gap) / 2;
    (0..n).map(|i| (x0 + i * (w + gap), 88 - h / 2, w, h)).collect()
}

// ---- the keys

/// A line of the controls on the slide: its caps, and the box of the words beside them.
pub struct KeyLine {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    /// where each cap stands (none: one cap with the key's name laid over it, as wide as the line)
    pub caps: Vec<(i32, i32)>,
    pub note: (i32, i32, i32, i32),
}

/// The caps of one line beside each other: the arrows as they lie on a keyboard, or `flat` in one row, as many as have
/// room.
fn caps_of(caps: &[Cap], flat: bool, most: i32, blank: i32) -> (Vec<(i32, i32)>, i32, i32) {
    if caps.is_empty() {
        return (vec![], blank, CAP.1);
    }
    let kind = |c: &Cap| if ARROWS.contains(&c.key.as_str()) { 1 } else if WASD.contains(&c.key.as_str()) { 2 } else { 0 };
    let (mut at, mut x, mut high): (Vec<(i32, i32)>, i32, i32) = (vec![], 0, CAP.1);
    let mut parts = vec![];
    for part in caps.chunk_by(|a, b| kind(a) == kind(b) && kind(a) > 0) {
        let (mut places, w, h) = keys::places(part);
        let (mut w, mut h) = (w, h);
        if flat && h > CAP.1 {
            // (left and right outside, up and down between them)
            let order = [part[0].key.as_str(), "left", "a", "up", "w", "down", "s", "right", "d"];
            let mut row: Vec<usize> = (0..part.len()).collect();
            row.sort_by_key(|i| order[1..].iter().position(|k| *k == part[*i].key));
            for (n, i) in row.into_iter().enumerate() {
                places[i] = (n as i32 * (CAP.0 + 1), 0);
            }
            (w, h) = (part.len() as i32 * (CAP.0 + 1) - 1, CAP.1);
        }
        if x > 0 && x + w > most {
            break;
        }
        parts.push((places, x, h));
        x += w + 4;
        high = high.max(h);
    }
    for (places, x, h) in parts {
        at.extend(places.into_iter().map(|(px, py)| (px + x, py + high - h)));
    }
    (at, x - 4, high)
}

/// Where the keys stand, and the words beside each.
pub fn keys(lines: &[Line]) -> Vec<KeyLine> {
    const ROOM: i32 = 112;
    let cols = if lines.len() > 4 { 2 } else { 1 };
    let rows = lines.len().div_ceil(cols).max(1);
    let (blank, most) = if cols == 1 { (62, 126) } else { (50, 71) };
    let laid = |flat: bool| lines.iter().map(|l| caps_of(&l.caps, flat, most, blank)).collect::<Vec<_>>();
    let tall = |all: &[(Vec<(i32, i32)>, i32, i32)]| all.chunks(rows).map(|c| c.iter().map(|l| l.2).sum::<i32>()).max().unwrap_or(0);
    let between = rows as i32 - 1;
    let mut all = laid(false);
    if tall(&all) + between * 5 > ROOM {
        all = laid(true);
    }
    let gap = if between > 0 { ((ROOM - tall(&all)) / between).clamp(1, 9) } else { 0 };
    let mut out = vec![];
    for (c, col) in all.chunks(rows).enumerate() {
        let (x, end) = if cols == 1 { (34, 280) } else { (14 + c as i32 * 148, 156 + c as i32 * 150) };
        let wide = col.iter().map(|l| l.1).max().unwrap_or(0);
        let mut y = 101 - (col.iter().map(|l| l.2).sum::<i32>() + gap * (col.len() as i32 - 1)) / 2;
        for (at, w, h) in col {
            let from = x + wide + 8;
            out.push(KeyLine { x, y, w: *w, caps: at.iter().map(|(dx, dy)| (x + dx, y + dy)).collect(), note: (from, y, end - from, *h) });
            y += h + gap;
        }
    }
    out
}

/// The caps, drawn over the slide's picture in their own colours: the one that has its turn is down.
pub fn caps(lines: &[Line], t: f32) -> Frame {
    let mut f = Frame::new(W as u32, H as u32);
    f.clear(keys::CLEAR);
    let (now, k) = key_now(t, lines.len());
    for (i, (l, at)) in lines.iter().zip(keys(lines)).enumerate() {
        // (several on one line go down one after the other)
        let down = |n: usize, of: usize| i == now && (k * 2.0 * of as f32) as usize == n;
        if l.caps.is_empty() {
            keys::blank(&mut f, at.x, at.y, at.w, down(0, 1));
        }
        for (n, (c, (x, y))) in l.caps.iter().zip(&at.caps).enumerate() {
            c.draw(&mut f, *x, *y, down(n, at.caps.len()));
        }
    }
    f
}

/// Which key goes down now, and how far through its turn it is.
pub fn key_now(t: f32, n: usize) -> (usize, f32) {
    let k = (t / 1.7).rem_euclid(n.max(1) as f32);
    (k as usize, k.fract())
}

// ---- the story

/// Where the people of the cast stand, and how far apart.
fn marks(n: usize) -> (Vec<(i32, i32)>, i32) {
    let n = n.clamp(1, 5) as i32;
    let gap = 230 / n.max(3);
    ((0..n).map(|i| (160 + (2 * i - n + 1) * gap / 2, 116 + (i % 2) * 5)).collect(), gap)
}

/// How high the title of a quest stands on the slide.
fn stop(i: usize) -> i32 {
    22 + i as i32 * 19
}

/// The box people speak in.
pub const BOX: (i32, i32, i32, i32) = (22, 110, 276, 66);

/// Who stands left and right in a talk: whose dialogue it is, and whoever speaks beside them.
fn two(f: &Facts, talk: &Talk) -> [String; 2] {
    let d = f.story.dialogues.iter().find(|d| d.id == talk.now);
    let who = d.map(|d| d.who.clone()).unwrap_or_default();
    let other = d.and_then(|d| d.lines.iter().map(|l| l.by.clone()).find(|b| !b.is_empty() && *b != who)).unwrap_or_default();
    [who, other]
}

/// Where the game's own pictures of its people stand: which of `Player::people`, their feet, and whether the word is
/// theirs. Of whom there is no picture, only the name stands there.
pub fn people(s: &Slide, f: &Facts, talk: &Talk, t: f32) -> Vec<(usize, i32, i32, bool)> {
    match &s.show {
        Show::Cast(p) => {
            let (now, since) = turn(t, p.len(), PERSON);
            let hop = (((since - 0.45) / 0.4).clamp(0.0, 1.0) * std::f32::consts::PI).sin() * 6.0;
            marks(p.len()).0.into_iter().enumerate().map(|(i, (x, y))| (i, x, if i == now { y - hop as i32 } else { y }, i == now)).collect()
        }
        Show::Talk(_) => {
            let says = talk.line(&f.story, t as f64).map(|l| l.0).unwrap_or_default();
            two(f, talk).iter().zip([104, 214]).filter_map(|(id, x)| Some((f.story.characters.iter().position(|c| c.id == *id)?, x, BOX.1, says == id))).collect()
        }
        _ => vec![],
    }
}

// ---- the words in the pictures

pub fn words(out: &mut Vec<Spot>, blank: &Spot, (warm, quiet): (&str, &str), s: &Slide, f: &Facts, talk: &Talk, colours: &Colours, t: f32, tr: Tr) {
    let mut add = |mut s: Spot, colour: Option<&str>| {
        if let Some(c) = colour {
            s.colour = c.into();
        }
        if !s.text.is_empty() || s.role == "picture" {
            out.push(s);
        }
    };
    let name = |text: &str, x: i32, y: i32, w: i32, h: i32| Spot { text: text.into(), x, y, w, h, align: "center", ..blank.clone() };
    match &s.show {
        Show::Palette => {
            let (now, ..) = colour_now(t, colours);
            let (from, row) = shelf(t, colours);
            let gap = (304 / row.len() as i32).min(48);
            for (k, (x, _)) in row.iter().enumerate() {
                let on = from + k == now;
                // (where they are many, every second name stands a row lower)
                let (low, w) = if row.len() > 7 { ((k as i32 % 2) * 9, gap * 2 - 4) } else { (0, gap - 2) };
                let w = w.min(x.min(&(W - x)) * 2 - 6);
                let called = f.called.get(from + k).map_or("", String::as_str);
                add(Spot { on, n: from + k, strong: on, size: 6.6, ..name(called, x - w / 2, 148 + low, w, 9) }, (!on).then_some(quiet));
            }
        }
        Show::References(r) => {
            let now = turn(t, r.len(), FRAME).0;
            for (i, (x, y, w, h)) in frames(r.len()).into_iter().enumerate() {
                let (called, on) = (facts::spoken(&r[i].name), i == now);
                add(Spot { role: "picture", n: i, on, ..name(called, x, y, w, h) }, None);
                add(Spot { n: i, on, size: 6.2, strong: on, ..name(called, x - 4, y + h + 8, w + 8, 15) }, (!on).then_some(quiet));
            }
        }
        Show::Loop(steps) => {
            let i = s.part(t);
            add(Spot { role: "line", n: i, on: true, strong: true, size: 11.0, ..name(&steps[i], 26, 134, 268, 40) }, None);
        }
        Show::Controls(list) => {
            let (now, k) = key_now(t, list.len());
            for (i, l) in keys(list).into_iter().enumerate() {
                let on = i == now && k < 0.5;
                if list[i].caps.is_empty() {
                    // (on the face of its cap, which goes down with it)
                    let key = Spot { role: "key", n: i, on, strong: true, size: 7.4, ..name(&list[i].key, l.x + 3, l.y + 1 + if on { keys::DOWN } else { 0 }, l.w - 6, 12) };
                    add(key, Some(if on { "#1a1400" } else { "#eceef5" }));
                }
                let (x, y, w, h) = l.note;
                let note = Spot { role: "note", n: i, on, align: "left", size: if list.len() > 4 { 6.4 } else { 8.4 }, ..name(&list[i].does, x, y, w, h) };
                add(note, (i != now).then_some(quiet));
            }
        }
        Show::End(win, lose) => {
            let both = !win.is_empty() && !lose.is_empty();
            for (n, (label, text)) in [("Won", win), ("Lost", lose)].into_iter().enumerate().filter(|(_, (_, t))| !t.is_empty()) {
                let (x, w) = if both { (18 + n as i32 * 156, 130) } else { (18, 250) };
                add(Spot { role: "label", n, size: 6.6, strong: true, align: "left", ..name(&tr(label), x, 120, w, 9) }, Some(warm));
                add(Spot { role: "line", n, size: 10.0, strong: true, align: "left", ..name(text, x, 130, w, 42) }, None);
            }
        }
        Show::Cast(p) => {
            let (now, since) = turn(t, p.len(), PERSON);
            let (marks, gap) = marks(p.len());
            for (i, (x, _)) in marks.into_iter().enumerate() {
                add(Spot { n: i, on: i == now, strong: true, size: if i == now { 7.6 } else { 6.6 }, ..name(&p[i].name, x - gap / 2 + 1, 127, gap - 2, 10) }, (i != now).then_some(quiet));
            }
            if since > 0.3 {
                add(Spot { role: "line", n: now, on: true, size: 8.0, ..name(&p[now].wants, 34, 144, 252, 30) }, None);
            }
        }
        Show::Quests(q) => {
            let now = s.part(t);
            for (i, q) in q.iter().enumerate() {
                add(Spot { n: i, on: i == now, strong: true, size: 8.0, align: "left", ..name(&q.title, 32, stop(i), 250, 11) }, (i != now).then_some(quiet));
            }
            add(Spot { role: "line", n: now, on: true, size: 9.0, ..name(&q[now].task, 26, 138, 268, 36) }, None);
        }
        Show::Talk(_) => {
            let (x, y, w, h) = BOX;
            let t = t as f64;
            if let Some((who, text, out_)) = talk.line(&f.story, t) {
                let called = f.story.characters.iter().find(|c| c.id == who).map_or("", |c| facts::spoken(&c.name));
                let answers = talk.answers(&f.story, t);
                add(Spot { size: 6.8, strong: true, align: "left", ..name(called, x + 10, y + 5, w - 20, 9) }, Some(warm));
                let long = text.chars().count();
                add(Spot { role: "line", out: Some(out_), size: if long > 110 { 6.8 } else { 8.4 }, align: "left", ..name(text, x + 10, y + 15, w - 20, if answers.is_empty() { h - 20 } else { 17 }) }, None);
                let each = ((h - 35) / answers.len().max(1) as i32).min(12);
                for (n, a) in answers.iter().enumerate() {
                    let two = answers.len() > 3;
                    let (row, col, wide) = if two { (n as i32 / 2, n as i32 % 2, (w - 24) / 2) } else { (n as i32, 0, w - 20) };
                    let each = if two { 10 } else { each };
                    add(Spot { role: "answer", n, size: if two { 6.0 } else { 7.2 }, align: "left", ..name(&a.text, x + 10 + col * wide, y + 32 + row * each, wide - 2, each) }, None);
                }
            }
        }
        _ => {}
    }
}
