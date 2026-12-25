//! A clip: a few cuts of a game as it is played, picture for picture and pixel for pixel, with the keys that are held
//! in each. The Engine shows it when a game is selected; a save file carries it as data, because a game out of a file
//! somebody else may have written runs none of its Lua before its owner pressed Play (FORMAT.md, "The clip").
//!
//! `Writer` takes the pictures one after the other, `Clip::read` takes bytes that may come from a stranger, `Cut`
//! hands the pictures out again. Nothing is ever unpacked as a whole: a picture is made out of the one before it, in
//! room whose size the head named and `limits` allows, and takes the same work whatever the bytes say. So a small clip
//! can neither fill the memory of who opens it nor keep them waiting.
//!
//! A pixel is told by the picture before: a game's pictures move by whole pixels, a few layers each their own way, so
//! nearly every pixel stands where the way of the pixel beside or above it says. What is left (an edge, a spark, what
//! a sprite uncovers) is guessed from what stood there earlier, then named by its place in the table of colours. Each
//! answer is one yes or no in an adaptive range coder. Reader and writer are one piece of code (`Pictures::go`), so
//! they cannot come apart.

use crate::{limits, Error};
use std::collections::HashMap;
use std::sync::Arc;

/// The layout of the clip's bytes this crate writes and reads.
const LAYOUT: u8 = 1;
/// How many ways a picture moves at most, beside standing still, and how far, in pixels each way.
const WAYS: usize = 7;
const FAR: i32 = 12;
/// The side of the blocks the writer looks for ways with.
const BLOCK: usize = 16;
/// How far apart a channel of two colours is that count as one (of 255): no eye tells them apart in a moving picture,
/// and a glow or a veil that changes by a level a picture would cost its whole area each time.
const SAME: u32 = 6;
/// Up to here a colour that is new to the clip gets its own place in the table; then near ones share one.
const OWN: usize = 1024;

const POINTER: u8 = 1;

/// What is held in a picture: a bit for each of the clip's keys, and where the mouse is, if it is used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub keys: u16,
    pub pointer: Option<(u16, u16)>,
}

const BAD: Error = Error::Damaged { what: "the clip" };

struct Inner {
    bytes: Arc<[u8]>,
    w: usize,
    h: usize,
    every: u32,
    colours: Vec<u32>,
    keys: Vec<String>,
    /// each cut's pictures, and where its packed bytes are
    cuts: Vec<(u32, std::ops::Range<usize>)>,
}

/// A clip whose head was read and holds. Cheap to copy: the bytes are shared.
#[derive(Clone)]
pub struct Clip(Arc<Inner>);

impl PartialEq for Clip {
    fn eq(&self, o: &Clip) -> bool {
        self.0.bytes == o.0.bytes
    }
}

impl std::fmt::Debug for Clip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Clip({} by {}, {:?} pictures, {} colours, keys {:?}, {} bytes)", self.0.w, self.0.h, self.lengths(), self.0.colours.len(), self.0.keys, self.0.bytes.len())
    }
}

/// Whether a key's name may stand in a clip.
fn key_ok(name: &str) -> bool {
    (1..=limits::CLIP_KEY).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_graphic() && !b.is_ascii_uppercase())
}

fn size_ok(w: usize, h: usize, every: u32) -> bool {
    let side = 1..=limits::CLIP_SIDE;
    side.contains(&w) && side.contains(&h) && w * h <= limits::CLIP_PIXELS && (1..=2).contains(&every)
}

impl Clip {
    /// Reads a clip's head. Everything it claims is checked against `limits` and against the bytes that are there;
    /// nothing is unpacked. What stands in the cuts shows as they are played (`Cut::next`).
    pub fn read(bytes: impl Into<Arc<[u8]>>) -> Result<Clip, Error> {
        let bytes: Arc<[u8]> = bytes.into();
        if bytes.len() > limits::CLIP {
            return Err(Error::TooLarge { what: "The clip".into(), most: crate::size(limits::CLIP as u64) });
        }
        let mut c = crate::Cur { b: &bytes, at: 0 };
        if c.u8()? != LAYOUT {
            return Err(BAD);
        }
        let (w, h, every) = (c.u16()? as usize, c.u16()? as usize, c.u8()? as u32);
        if !size_ok(w, h, every) {
            return Err(BAD);
        }
        let n = c.u16()? as usize;
        if !(1..=limits::CLIP_COLOURS).contains(&n) {
            return Err(BAD);
        }
        let colours = c.take(3 * n)?.chunks_exact(3).map(|p| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect();
        let n = c.u8()? as usize;
        if n > limits::CLIP_KEYS {
            return Err(BAD);
        }
        let mut keys: Vec<String> = vec![];
        for _ in 0..n {
            let len = c.u8()? as usize;
            let name = std::str::from_utf8(c.take(len)?).ok().filter(|k| key_ok(k) && !keys.iter().any(|o| o == k)).ok_or(BAD)?;
            keys.push(name.to_string());
        }
        let n = c.u8()? as usize;
        if !(1..=limits::CLIP_CUTS).contains(&n) {
            return Err(BAD);
        }
        let (mut told, mut all) = (vec![], 0);
        for _ in 0..n {
            let (pictures, stored) = (c.u16()? as u32, c.u32()? as usize);
            all += pictures * every;
            if pictures == 0 || pictures * every > limits::CLIP_CUT || all > limits::CLIP_STEPS {
                return Err(BAD);
            }
            told.push((pictures, stored));
        }
        let mut cuts = vec![];
        for (pictures, stored) in told {
            let at = c.at;
            c.take(stored)?;
            cuts.push((pictures, at..at + stored));
        }
        if c.left() != 0 {
            return Err(BAD);
        }
        Ok(Clip(Arc::new(Inner { w, h, every, colours, keys, cuts, bytes: bytes.clone() })))
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0.bytes
    }

    /// The width and height of its pictures, in the game's pixels.
    pub fn size(&self) -> (usize, usize) {
        (self.0.w, self.0.h)
    }

    /// The steps of the game (1/60 s) from one picture to the next: 1 for 60 pictures a second, 2 for 30.
    pub fn every(&self) -> u32 {
        self.0.every
    }

    /// The keys and buttons it uses, in the order of the bits of `Held::keys`.
    pub fn keys(&self) -> &[String] {
        &self.0.keys
    }

    /// The pictures of each cut.
    pub fn lengths(&self) -> Vec<u32> {
        self.0.cuts.iter().map(|c| c.0).collect()
    }

    /// A cut from before its first picture on.
    pub fn cut(&self, i: usize) -> Option<Cut> {
        let (pictures, at) = self.0.cuts.get(i)?.clone();
        Some(Cut { pictures: Pictures::new(self.0.w, self.0.h), left: pictures, code: Unpack { range: 0, code: 0, at, of: self.0.clone(), short: false }, held: Held::default() })
    }
}

/// One cut being played: a picture after the other, unpacked as it goes.
pub struct Cut {
    pictures: Pictures,
    code: Unpack,
    left: u32,
    held: Held,
}

impl Cut {
    /// Goes on to the next picture. False when there is none; an error when the bytes do not hold, and then no
    /// picture of this cut follows.
    pub fn next(&mut self) -> Result<bool, Error> {
        if self.left == 0 {
            return Ok(false);
        }
        self.left -= 1;
        if !self.pictures.any {
            self.code.begin();
        }
        let of = self.code.of.clone();
        let held = self.pictures.go(&mut self.code, &of.colours, &mut None);
        // (the last picture ends where the cut's bytes end: nothing hides behind it)
        let whole = self.left > 0 || self.code.at.is_empty();
        if self.code.short || !whole || held.is_none_or(|h| h.keys as u32 >> of.keys.len() != 0) {
            self.left = 0;
            return Err(BAD);
        }
        self.held = held.unwrap_or_default();
        Ok(true)
    }

    /// The pictures still to come.
    pub fn left(&self) -> u32 {
        self.left
    }

    /// What is held in the picture that stands.
    pub fn held(&self) -> Held {
        self.held
    }

    /// The picture that stands, pixels as 0x00RRGGBB, row by row.
    pub fn paint(&self, out: &mut Vec<u32>) {
        out.clear();
        out.extend(self.pictures.now.iter().map(|p| self.code.of.colours[*p as usize]));
    }
}

// --- the coder: one yes or no after the other, each with the odds learnt so far (a binary range coder as LZMA has it)

/// How sure a yes is: two guesses of 32768, one that learns fast and one that forgets slowly. What counts is their mean.
#[derive(Clone, Copy)]
struct Odds(u16, u16);
const EVEN: Odds = Odds(16384, 16384);
/// (what a first guess at a pixel begins with: it is nearly always right)
const SURE: Odds = Odds(31000, 31000);

impl Odds {
    #[inline(always)]
    fn learn(&mut self, yes: bool) {
        if yes {
            self.0 += (32768 - self.0) >> 3;
            self.1 += (32768 - self.1) >> 6;
        } else {
            self.0 -= self.0 >> 3;
            self.1 -= self.1 >> 6;
        }
    }

    /// The part of the range that means yes: never none of it and never all (each guess stays 7 away from both ends).
    #[inline(always)]
    fn part(self, range: u32) -> u32 {
        ((range as u64 * (self.0 as u64 + self.1 as u64)) >> 16) as u32
    }
}

trait Code {
    /// Writes `yes` and returns it, or reads what was written.
    fn bit(&mut self, p: &mut Odds, yes: bool) -> bool;

    /// A number of `bits` bits with odds of their own for every step to it.
    fn number(&mut self, p: &mut [Odds], bits: u32, n: usize) -> usize {
        let mut at = 1;
        for b in (0..bits).rev() {
            at = at << 1 | self.bit(&mut p[at], n >> b & 1 == 1) as usize;
        }
        at - (1 << bits)
    }
}

struct Unpack {
    range: u32,
    code: u32,
    at: std::ops::Range<usize>,
    of: Arc<Inner>,
    /// asked for more bytes than the cut has
    short: bool,
}

impl Unpack {
    fn byte(&mut self) -> u32 {
        match self.at.next() {
            Some(i) => self.of.bytes[i] as u32,
            None => {
                self.short = true;
                0
            }
        }
    }

    fn begin(&mut self) {
        self.range = !0;
        for _ in 0..5 {
            self.code = self.code << 8 | self.byte();
        }
    }
}

impl Code for Unpack {
    #[inline(always)]
    fn bit(&mut self, p: &mut Odds, _: bool) -> bool {
        let bound = p.part(self.range);
        let yes = self.code < bound;
        if yes {
            self.range = bound;
        } else {
            self.code -= bound;
            self.range -= bound;
        }
        if self.range < 1 << 24 {
            self.range <<= 8;
            self.code = self.code << 8 | self.byte();
        }
        p.learn(yes);
        yes
    }
}

#[derive(Default)]
struct Pack {
    low: u64,
    range: u32,
    kept: u8,
    /// bytes held back until a carry can no longer change them
    waiting: u32,
    out: Vec<u8>,
}

impl Pack {
    fn new() -> Pack {
        Pack { range: !0, waiting: 1, ..Default::default() }
    }

    fn shift(&mut self) {
        if self.low < 0xff00_0000 || self.low > 0xffff_ffff {
            let carry = (self.low >> 32) as u8;
            let mut b = self.kept;
            while self.waiting > 0 {
                self.out.push(b.wrapping_add(carry));
                b = 0xff;
                self.waiting -= 1;
            }
            self.kept = (self.low >> 24) as u8;
        }
        self.waiting += 1;
        self.low = (self.low & 0x00ff_ffff) << 8;
    }

    fn done(mut self) -> Vec<u8> {
        for _ in 0..5 {
            self.shift();
        }
        self.out
    }
}

impl Code for Pack {
    #[inline(always)]
    fn bit(&mut self, p: &mut Odds, yes: bool) -> bool {
        let bound = p.part(self.range);
        if yes {
            self.range = bound;
        } else {
            self.low += bound as u64;
            self.range -= bound;
        }
        if self.range < 1 << 24 {
            self.range <<= 8;
            self.shift();
        }
        p.learn(yes);
        yes
    }
}

// --- the pictures

/// The odds of everything that is asked, as they stand after what was asked so far.
struct Learnt {
    right: Box<[Odds; 1024]>,
    under: [Odds; 8],
    way: [[Odds; 4]; WAYS + 1],
    beside: [[Odds; 2]; 3],
    colour: Vec<Odds>,
    head: [[Odds; 256]; 6],
}

/// What the writer hands in: the picture, its table of colours, what is held and which ways it found.
struct Said<'a> {
    px: &'a [u32],
    table: &'a mut Table,
    held: Held,
    ways: Vec<(i32, i32)>,
}

/// The picture that stands and what the next one is told by.
struct Pictures {
    w: usize,
    h: usize,
    /// whether there was a picture yet
    any: bool,
    now: Vec<u16>,
    before: Vec<u16>,
    /// what stood at a pixel before what stands there now: a sprite that moves on uncovers it
    under: Vec<u16>,
    under_before: Vec<u16>,
    /// which way each pixel came, and whether the first guess for it was wrong
    way: Vec<u8>,
    wrong: Vec<u8>,
    wrong_before: Vec<u8>,
    learnt: Learnt,
}

impl Pictures {
    fn new(w: usize, h: usize) -> Pictures {
        let n = w * h;
        let learnt = Learnt { right: Box::new([SURE; 1024]), under: [EVEN; 8], way: [[EVEN; 4]; WAYS + 1], beside: [[EVEN; 2]; 3], colour: vec![EVEN; limits::CLIP_COLOURS], head: [[EVEN; 256]; 6] };
        Pictures { w, h, any: false, now: vec![0; n], before: vec![0; n], under: vec![0; n], under_before: vec![0; n], way: vec![0; n], wrong: vec![0; n], wrong_before: vec![0; n], learnt }
    }

    /// The next picture, read from or written to `code`. None: the bytes name what there is not.
    fn go<C: Code>(&mut self, code: &mut C, colours: &[u32], said: &mut Option<Said>) -> Option<Held> {
        let (w, h) = (self.w, self.h);
        let first = !std::mem::replace(&mut self.any, true);
        std::mem::swap(&mut self.now, &mut self.before);
        std::mem::swap(&mut self.under, &mut self.under_before);
        std::mem::swap(&mut self.wrong, &mut self.wrong_before);
        let l = &mut self.learnt;

        // the head: what is held, where the mouse is, the ways this picture moved
        let mut held = said.as_ref().map(|s| s.held).unwrap_or_default();
        let flags = code.number(&mut l.head[0], 8, if held.pointer.is_some() { POINTER as usize } else { 0 });
        let low = code.number(&mut l.head[1], 8, held.keys as usize & 255);
        held.keys = (code.number(&mut l.head[2], 8, held.keys as usize >> 8) << 8 | low) as u16;
        if flags & !(POINTER as usize) != 0 {
            return None;
        }
        if flags != 0 {
            let (x, y) = held.pointer.unwrap_or_default();
            let mut two = [0usize; 2];
            for (out, v) in two.iter_mut().zip([x, y]) {
                let high = code.number(&mut l.head[3], 8, v as usize >> 8);
                *out = high << 8 | code.number(&mut l.head[4], 8, v as usize & 255);
            }
            held.pointer = Some((two[0] as u16, two[1] as u16));
        }
        let mut ways = [(0i32, 0i32); WAYS + 1];
        let told: Vec<(i32, i32)> = said.as_ref().map(|s| s.ways.clone()).unwrap_or_default();
        let n = code.number(&mut l.head[5], 8, told.len());
        if n > WAYS {
            return None;
        }
        for i in 0..n {
            let (x, y) = told.get(i).copied().unwrap_or_default();
            let x = code.number(&mut l.head[5], 8, (x + 128) as usize) as i32 - 128;
            ways[i + 1] = (x, code.number(&mut l.head[5], 8, (y + 128) as usize) as i32 - 128);
        }
        let ways = &ways[..n + 1];
        // (ways as steps in the row of all pixels, for the pixels that are not near an edge)
        let steps: Vec<isize> = ways.iter().map(|(x, y)| *y as isize * w as isize + *x as isize).collect();
        let reach = |at: usize, k: fn(&(i32, i32)) -> i32| ways.iter().map(|w| k(w).unsigned_abs() as usize).max().unwrap_or(0).min(at);
        let (rx, ry) = (reach(w, |w| w.0), reach(h, |w| w.1));

        let bits = usize::BITS - (limits::CLIP_COLOURS - 1).leading_zeros();
        for y in 0..h {
            let inner = y >= ry && y + ry < h;
            for x in 0..w {
                let i = y * w + x;
                let free = inner && x >= rx && x + rx < w;
                let from = |k: usize| {
                    if free {
                        (i as isize + steps[k]) as usize
                    } else {
                        (y as i32 + ways[k].1).clamp(0, h as i32 - 1) as usize * w + (x as i32 + ways[k].0).clamp(0, w as i32 - 1) as usize
                    }
                };
                // the way of the pixel to the left or above: where those two part, the one the corner did not have
                // (the ways are this picture's own: above stands this picture, never the one before)
                let left = if x > 0 { self.way[i - 1] } else { 0 };
                let (above, corner) = if y > 0 { (self.way[i - w], if x > 0 { self.way[i - w - 1] } else { self.way[i - w] }) } else { (left, left) };
                let way = if x == 0 || corner == left { above } else { left } as usize;
                let s = from(way);
                let guess = self.before[s];
                // whether the guess holds is asked with what is around: the guesses beside and above, the last one for
                // this place, whether the place is flat, and whether the picture's ways part here
                let wrong = |there: bool, back: usize| if there { self.wrong[i - back] as usize } else { 0 };
                let (l1, l2, up) = (wrong(x > 0, 1), wrong(x > 1, 2), wrong(y > 0, w));
                let (upl, upr) = (wrong(x > 0 && y > 0, w + 1), wrong(x + 1 < w && y > 0, w - 1));
                let flat = (x > 0 && self.before[s.saturating_sub(1)] == guess) as usize;
                let parts = |k: usize| (k < ways.len() && self.before[from(k)] != guess) as usize;
                let around = (l1 + up + upl + upr).min(3);
                let place = l1 | up << 1 | upl << 2 | upr << 3 | (self.wrong_before[s] as usize) << 4 | flat << 5 | ((left != above) as usize) << 6 | parts(0) << 7 | parts(1) << 8 | l2 << 9;
                let mut is = |c: u16| said.as_ref().is_some_and(|t| t.table.stands(t.px[i], c));
                if code.bit(&mut l.right[place], is(guess)) {
                    self.now[i] = guess;
                    self.under[i] = self.under_before[s];
                    self.way[i] = way as u8;
                    self.wrong[i] = 0;
                    continue;
                }
                self.wrong[i] = 1;
                self.under[i] = guess;
                self.way[i] = way as u8;
                // what was not it is not asked for again (the guess, what stood under it, seven ways, three beside)
                let mut no = [guess; WAYS + 5];
                let mut refused = 1;
                let mut ask = |c: u16, p: &mut Odds, code: &mut C, is: &mut dyn FnMut(u16) -> bool| {
                    if no[..refused].contains(&c) {
                        return false;
                    }
                    no[refused] = c;
                    refused += 1;
                    code.bit(p, is(c))
                };
                self.now[i] = 'told: {
                    if !first {
                        let u = self.under_before[s];
                        if ask(u, &mut l.under[around | flat << 2], code, &mut is) {
                            break 'told u;
                        }
                        for k in 0..ways.len() {
                            let c = self.before[from(k)];
                            if ask(c, &mut l.way[k][around], code, &mut is) {
                                self.way[i] = k as u8;
                                break 'told c;
                            }
                        }
                    }
                    for (k, (there, back)) in [(x > 0, 1), (y > 0, w), (y > 0 && x + 1 < w, w - 1)].into_iter().enumerate() {
                        if there {
                            let c = self.now[i - back];
                            if ask(c, &mut l.beside[k][first as usize], code, &mut is) {
                                break 'told c;
                            }
                        }
                    }
                    let c = said.as_mut().map_or(0, |t| t.table.place(t.px[i]));
                    let c = code.number(&mut l.colour, bits, c as usize);
                    if c >= colours.len() && said.is_none() {
                        return None;
                    }
                    c as u16
                };
            }
        }
        Some(held)
    }
}

/// The colours of a clip as they come up.
#[derive(Default)]
struct Table {
    colours: Vec<u32>,
    known: HashMap<u32, u16>,
}

/// Whether two colours count as one.
fn same(a: u32, b: u32) -> bool {
    a == b || [16, 8, 0].iter().all(|s| (a >> s & 255).abs_diff(b >> s & 255) <= SAME)
}

impl Table {
    /// Whether this place of the table may stand for the colour.
    fn stands(&self, rgb: u32, at: u16) -> bool {
        self.colours.get(at as usize).is_some_and(|c| same(rgb, *c))
    }

    /// The place of a colour in the table: its own while there is room for that, then that of one near it.
    fn place(&mut self, rgb: u32) -> u16 {
        if let Some(i) = self.known.get(&rgb) {
            return *i;
        }
        let full = self.colours.len() >= limits::CLIP_COLOURS;
        let near = if self.colours.len() >= OWN { self.colours.iter().position(|c| same(rgb, *c)) } else { None };
        let far = |c: u32| [16, 8, 0].iter().map(|s| (c >> s & 255).abs_diff(rgb >> s & 255).pow(2)).sum::<u32>();
        let i = match near {
            Some(i) => i,
            None if full => (0..self.colours.len()).min_by_key(|i| far(self.colours[*i])).unwrap_or(0),
            None => {
                self.colours.push(rgb);
                self.colours.len() - 1
            }
        } as u16;
        self.known.insert(rgb, i);
        i
    }
}

/// Puts a clip together, picture after picture.
pub struct Writer {
    w: usize,
    h: usize,
    every: u32,
    table: Table,
    keys: Vec<String>,
    /// pictures and packed bytes of the cuts that are done
    cuts: Vec<(u32, Vec<u8>)>,
    open: Option<(u32, Pack, Pictures)>,
    ways: Vec<(i32, i32)>,
    /// the pictures handed in for the open cut: with `every` 2 each second one is left out
    given: u32,
}

/// The clip of a run that hands every step's picture to the writer: 60 pictures a second, or 30 where that would be
/// over the limit, and then as many of its first cuts as fit. `run` is called again for the second try. None: nothing
/// was handed in, or the pictures are larger than a clip takes.
pub fn film(w: usize, h: usize, mut run: impl FnMut(&mut Writer)) -> Option<Clip> {
    for every in [1, 2] {
        let mut writer = Writer::new(w, h, every)?;
        run(&mut writer);
        writer.close();
        while every == 2 && writer.len() > limits::CLIP - 1024 && writer.cuts.len() > 1 {
            writer.cuts.pop();
        }
        if writer.is_empty() {
            return None;
        }
        if let Ok(clip) = writer.done() {
            return Some(clip);
        }
    }
    None
}

impl Writer {
    /// For pictures of this size, one kept for every `every` steps of the game (1 or 2). None: larger than a clip takes.
    pub fn new(w: usize, h: usize, every: u32) -> Option<Writer> {
        size_ok(w, h, every).then(|| Writer { w, h, every, table: Table::default(), keys: vec![], cuts: vec![], open: None, ways: vec![], given: 0 })
    }

    /// Begins a cut.
    pub fn cut(&mut self) {
        self.close();
        self.open = Some((0, Pack::new(), Pictures::new(self.w, self.h)));
        self.ways.clear();
        self.given = 0;
    }

    /// Whether it is over the limit already: more pictures only make it worse.
    pub fn full(&self) -> bool {
        self.len() > limits::CLIP
    }

    fn close(&mut self) {
        if let Some((n, pack, _)) = self.open.take().filter(|o| o.0 > 0) {
            self.cuts.push((n, pack.done()));
        }
    }

    /// The picture of the next step of the game, pixels as 0x00RRGGBB, with the keys held in it.
    pub fn picture<'a>(&mut self, px: &[u32], held: impl Iterator<Item = &'a str>, pointer: Option<(u16, u16)>) {
        assert_eq!(px.len(), self.w * self.h, "a picture of the clip's size");
        let mut keys = 0u16;
        // (by name: whoever holds them in no order still gets the same bytes each time)
        let mut held: Vec<&str> = held.collect();
        held.sort_unstable();
        for k in held {
            let i = self.keys.iter().position(|o| o == k).or_else(|| {
                (self.keys.len() < limits::CLIP_KEYS && key_ok(k)).then(|| {
                    self.keys.push(k.to_string());
                    self.keys.len() - 1
                })
            });
            keys |= i.map_or(0, |i| 1 << i);
        }
        if self.open.is_none() {
            self.cut();
        }
        self.given += 1;
        if (self.given - 1) % self.every != 0 {
            return;
        }
        let Some((n, pack, pictures)) = &mut self.open else { return };
        if *n > 0 {
            let before: Vec<u32> = pictures.now.iter().map(|c| self.table.colours[*c as usize]).collect();
            self.ways = find_ways(px, &before, self.w, self.h, &self.ways);
        }
        let mut said = Some(Said { px, table: &mut self.table, held: Held { keys, pointer }, ways: self.ways.clone() });
        pictures.go(pack, &[], &mut said);
        *n += 1;
    }

    /// The bytes so far, about.
    pub fn len(&self) -> usize {
        self.cuts.iter().map(|c| c.1.len()).sum::<usize>() + self.open.as_ref().map_or(0, |o| o.1.out.len()) + 3 * self.table.colours.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cuts.is_empty() && self.open.as_ref().is_none_or(|o| o.0 == 0)
    }

    /// The clip. Refused when it is over a limit, as a file that holds it would be.
    pub fn done(mut self) -> Result<Clip, Error> {
        self.close();
        let mut out = vec![LAYOUT];
        out.extend_from_slice(&(self.w as u16).to_le_bytes());
        out.extend_from_slice(&(self.h as u16).to_le_bytes());
        out.push(self.every as u8);
        out.extend_from_slice(&(self.table.colours.len() as u16).to_le_bytes());
        for c in &self.table.colours {
            out.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, *c as u8]);
        }
        out.push(self.keys.len() as u8);
        for k in &self.keys {
            out.push(k.len() as u8);
            out.extend_from_slice(k.as_bytes());
        }
        out.push(self.cuts.len() as u8);
        for (pictures, packed) in &self.cuts {
            out.extend_from_slice(&(*pictures as u16).to_le_bytes());
            out.extend_from_slice(&(packed.len() as u32).to_le_bytes());
        }
        for (_, packed) in &self.cuts {
            out.extend_from_slice(packed);
        }
        Clip::read(out)
    }
}

/// How a picture moved since the one before it: the ways that explain most of what does not stand still. `last`: the
/// ways of the picture before, which are looked at first.
fn find_ways(now: &[u32], before: &[u32], w: usize, h: usize, last: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let (across, down) = (w.div_ceil(BLOCK), h.div_ceil(BLOCK));
    // (the pixels of a block that a way does not explain, counted until there are more than `most`)
    let wrong = |b: usize, way: (i32, i32), most: usize| {
        let (x0, y0) = (b % across * BLOCK, b / across * BLOCK);
        let (x1, y1) = ((x0 + BLOCK).min(w), (y0 + BLOCK).min(h));
        let mut n = 0;
        for y in y0..y1 {
            let sy = (y as i32 + way.1).clamp(0, h as i32 - 1) as usize * w;
            for x in x0..x1 {
                n += !same(now[y * w + x], before[sy + (x as i32 + way.0).clamp(0, w as i32 - 1) as usize]) as usize;
            }
            if n > most {
                return n;
            }
        }
        n
    };
    let moving: Vec<(usize, usize)> = (0..across * down).map(|b| (b, wrong(b, (0, 0), usize::MAX))).filter(|b| b.1 > 12).collect();
    let mut votes: HashMap<(i32, i32), usize> = HashMap::new();
    for (b, still) in moving.iter().step_by(moving.len().div_ceil(32).max(1)) {
        let (mut best, mut way) = (*still, (0, 0));
        for near in last {
            let n = wrong(*b, *near, best);
            if n < best {
                (best, way) = (n, *near);
            }
        }
        if best > 8 {
            for dy in -FAR..=FAR {
                for dx in -FAR..=FAR {
                    let n = wrong(*b, (dx, dy), best);
                    if n < best {
                        (best, way) = (n, (dx, dy));
                    }
                }
            }
        }
        if way != (0, 0) {
            *votes.entry(way).or_default() += still - best;
        }
    }
    let mut ways: Vec<((i32, i32), usize)> = votes.into_iter().filter(|w| w.1 >= 24).collect();
    // (by what they explain, then by the way itself: the same pictures give the same bytes)
    ways.sort_by_key(|(way, n)| (std::cmp::Reverse(*n), *way));
    ways.into_iter().take(WAYS).map(|w| w.0).collect()
}
