//! `pixelcore.all(first, last, f, step)`: calls `f(i)` for every whole number from `first` to `last`, as a `for` loop
//! would, and works them out side by side. A game that works out a picture dot by dot (light on water, the grain of a floor)
//! runs the same few lines for sixty thousand dots a picture; Lua takes each of those steps anew for each dot, and here
//! each step is taken once for a whole row of them.
//!
//! What runs is the game's own function: Lua's own code of it (`lua_dump`), step by step, on registers that hold a
//! value for each of up to `N` turns ("lanes") instead of one. What is the same for all of them (a colour's red, the
//! time) is held and worked out once. Where the turns part, at an `if` or in a loop some leave earlier, those at the
//! earlier place go first and the others wait until they come by, so each step still counts for all who take it.
//!
//! The turns must not build on each other: none may read what another wrote, and each draws dots of its own. A
//! function that does something else (a list that grows, a text put together, a value of the outside changed) is not
//! refused: what it drew so far is taken back, and it runs as a plain loop, so the outcome is always Lua's.

use super::{clamped, lua_getbudget, lua_setbudget, maths, num, opt, round, single, Bytes, Colour, L, MAGIC};
use crate::gfx::{hash2d, js_i32};
use mlua::ffi;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{c_int, c_void};
use std::rc::Rc;

unsafe extern "C-unwind" {
    fn lua_protoof(l: L, at: c_int) -> *const c_void;
    fn lua_swapnumber(list: *const c_void, at: ffi::lua_Integer, v: f64, whole: c_int, old: *mut f64) -> c_int;
    fn lua_listnumbers(list: *const c_void, from: ffi::lua_Integer, n: usize, out: *mut f64, kinds: *mut c_int, whole: *mut u8) -> usize;
}

/// How many turns are worked out side by side at most.
const N: usize = 256;
/// Fewer turns than this are quicker as a loop.
const FEW: f64 = 6.0;
/// Said by a function of the Engine's own: its one value lies where the function lay.
const IN_PLACE: usize = usize::MAX;
/// The most steps one row of turns takes before it is left to Lua, which counts and stops what does not end.
const STEPS: u64 = 400_000;
/// The most dots and numbers it keeps to bring them back; a call that writes more is a loop's.
const KEEPS: usize = 4_000_000;
/// The most steps a function is long.
const LONG: usize = 20_000;
/// How often a function may fail before it is always left to Lua.
const TRIES: u32 = 3;
/// (and from then on nobody needs to be told)
const AGAIN: &str = "a function that did not work before";

/// How many tables of the game a call may meet, and how much room on Lua's stack each may take.
const TABLES: usize = 4000;
const ROOM: c_int = 40;

type Lanes = [f64; N];
/// What cannot be done side by side, in words.
type Done<T> = Result<T, &'static str>;

// ---- values: a number, or in the bits of a number that is none what else a place can hold

const BOX: u64 = 0xfff8_0000_0000_0000;
const NIL: u64 = 1;
const FALSE: u64 = 2;
const TRUE: u64 = 3;
/// a text: its place in the machine's list
const TEXT: u64 = 4;
/// a table of the game: its place among this call's
const TABLE: u64 = 5;
/// the bytes of a surface
const DATA: u64 = 6;
/// a function that is not written in Lua
const NATIVE: u64 = 7;
/// a function of the game from outside
const FUNCTION: u64 = 8;
/// a table made in here: its fields have a value for each turn
const MADE: u64 = 9;
/// a function made in here
const CLOSURE: u64 = 10;

fn boxed(tag: u64, id: usize) -> f64 {
    f64::from_bits(BOX | tag << 40 | id as u64)
}

/// 0: a number.
#[inline(always)]
fn tag(v: f64) -> u64 {
    let b = v.to_bits();
    if b & BOX == BOX { (b >> 40) & 0xff } else { 0 }
}

#[inline(always)]
fn id(v: f64) -> usize {
    (v.to_bits() & 0xffff_ffff) as usize
}

/// A number that comes from Lua. One that is none has bits to spare, and a script can put into them what it likes
/// (`string.unpack`): it must not pass for a table of here.
#[inline(always)]
fn from_lua(v: f64) -> f64 {
    if v.is_nan() { f64::NAN } else { v }
}

fn truth(b: bool) -> f64 {
    boxed(if b { TRUE } else { FALSE }, 0)
}

#[inline(always)]
fn holds(v: f64) -> bool {
    !matches!(tag(v), NIL | FALSE)
}

#[inline(always)]
fn same(a: f64, b: f64) -> bool {
    a == b || (a.to_bits() == b.to_bits() && tag(a) != 0)
}

/// Finds a table by its address: that is number enough.
#[derive(Default)]
struct Address(u64);

impl std::hash::Hasher for Address {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        b.iter().for_each(|&b| self.write_usize(b as usize));
    }
    fn write_usize(&mut self, n: usize) {
        self.0 = (self.0 ^ n as u64 >> 4).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(26);
    }
}

type ByAddress<T> = HashMap<usize, T, std::hash::BuildHasherDefault<Address>>;

/// Which numbers of Lua's stand in a place: whole ones, others, or some of each (`math.min(i, 8.5)`). They are worked
/// out alike, but Lua writes 1 and 1.0 differently, so a list has to get back what it would get from a loop.
type Kind = u8;
const WHOLE: Kind = 1;
const FLOAT: Kind = 2;
const EACH: Kind = WHOLE | FLOAT;

/// What comes out of a calculation with two numbers: whole ones give a whole one, and any other makes it a float.
fn kind_of(a: Kind, b: Kind) -> Kind {
    match a | b {
        k if k & FLOAT == 0 => WHOLE,
        _ if a & WHOLE == 0 || b & WHOLE == 0 => FLOAT,
        _ => EACH,
    }
}

/// One register: the same for all turns, or a value for each.
struct Reg {
    many: bool,
    /// nothing but numbers in it
    nums: bool,
    /// which numbers may stand in it (none in one that holds no number); whole ones know no zero below zero
    kind: Kind,
    one: f64,
    v: Box<Lanes>,
    /// where the kind is `EACH`: 1 for each turn that has a whole number
    w: Box<[u8; N]>,
}

impl Reg {
    fn new() -> Reg {
        Reg { many: false, nums: false, kind: 0, one: boxed(NIL, 0), v: Box::new([0.0; N]), w: Box::new([0; N]) }
    }
    #[inline(always)]
    fn get(&self, i: usize) -> f64 {
        if self.many { self.v[i] } else { self.one }
    }
    fn hold(&mut self, v: f64, kind: Kind) {
        let nums = tag(v) == 0;
        (self.many, self.nums, self.kind, self.one) = (false, nums, if nums { kind } else { 0 }, v);
    }
    /// A place for each, all with what was the same for all.
    fn spread(&mut self) {
        if !self.many {
            self.v.fill(self.one);
            self.many = true;
        }
    }
    fn copy(&mut self, o: &Reg, n: usize) {
        (self.many, self.nums, self.kind, self.one) = (o.many, o.nums, o.kind, o.one);
        if o.many {
            self.v[..n].copy_from_slice(&o.v[..n]);
        }
        if o.kind == EACH {
            self.w[..n].copy_from_slice(&o.w[..n]);
        }
    }
    /// The kind of number some of the turns get (`w` where that is one for each).
    fn kinds(&mut self, kind: Kind, w: &[u8; N], some: &Mask, n: usize) {
        let was = self.kind;
        self.kind |= kind;
        if self.kind != EACH {
            return;
        }
        if was != EACH {
            self.w.fill((was == WHOLE) as u8);
        }
        match kind {
            EACH => some.each(n, |i| self.w[i] = w[i]),
            _ => some.each(n, |i| self.w[i] = (kind == WHOLE) as u8),
        }
    }
    /// One value for some of the turns.
    fn lay(&mut self, v: f64, kind: Kind, some: &Mask, n: usize) {
        let kind = if tag(v) == 0 { kind } else { 0 };
        if !self.many && self.one.to_bits() == v.to_bits() && self.kind == kind {
            return;
        }
        self.spread();
        some.put(n, &mut self.v, |_| v);
        self.nums &= tag(v) == 0;
        self.kinds(kind, &[0; N], some, n);
    }
    /// The other's values for some of the turns.
    fn mix(&mut self, o: &Reg, some: &Mask, n: usize) {
        if !o.many {
            return self.lay(o.one, o.kind, some, n);
        }
        self.spread();
        some.put(n, &mut self.v, |i| o.v[i]);
        self.nums &= o.nums;
        self.kinds(o.kind, &o.w, some, n);
    }
}

/// Which turns.
#[derive(Clone)]
struct Mask {
    /// 1 for those who do, 0 for all others and behind the last turn
    on: [u8; N],
    n: usize,
}

/// Eight of them at a time, and all eight.
#[inline(always)]
fn eight(on: &[u8; N], at: usize) -> u64 {
    u64::from_le_bytes(on[at..at + 8].try_into().unwrap_or([0; 8]))
}
const EIGHT: u64 = 0x0101_0101_0101_0101;

impl Mask {
    /// `f` for each of them. Turns beside each other mostly go the same way: eight are asked at a time.
    #[inline(always)]
    fn each(&self, len: usize, mut f: impl FnMut(usize)) {
        for at in (0..len.min(N)).step_by(8) {
            match eight(&self.on, at) {
                0 => {}
                EIGHT => (at..at + 8).for_each(|i| f(i & (N - 1))),
                some => (0..8).filter(|k| some >> (8 * k) & 1 != 0).for_each(|k| f((at + k) & (N - 1))),
            }
        }
    }

    /// What `f` says, put down for each of them.
    #[inline(always)]
    fn put(&self, len: usize, to: &mut Lanes, f: impl Fn(usize) -> f64) {
        for at in (0..len.min(N)).step_by(8) {
            match eight(&self.on, at) {
                0 => {}
                EIGHT => (at..at + 8).for_each(|i| to[i] = f(i)),
                _ => (at..at + 8).for_each(|i| to[i] = if self.on[i] != 0 { f(i) } else { to[i] }),
            }
        }
    }

    /// Whether `f` holds for any of them.
    #[inline(always)]
    fn any(&self, len: usize, f: impl Fn(usize) -> bool) -> bool {
        (0..len.min(N)).step_by(8).any(|at| match eight(&self.on, at) {
            0 => false,
            some => (0..8).any(|k| some >> (8 * k) & 1 != 0 && f((at + k) & (N - 1))),
        })
    }

    fn join(&mut self, o: &Mask) {
        for at in (0..N).step_by(8) {
            let both = eight(&self.on, at) | eight(&o.on, at);
            self.on[at..at + 8].copy_from_slice(&both.to_le_bytes());
        }
        self.n += o.n;
    }

    /// Takes those out for whom `cond` holds.
    fn part(&mut self, cond: &[u8; N], len: usize) -> Mask {
        let mut m = Mask { on: [0; N], n: 0 };
        for at in (0..len.min(N)).step_by(8) {
            let (c, y) = (eight(&self.on, at), eight(cond, at));
            m.on[at..at + 8].copy_from_slice(&(c & y).to_le_bytes());
            self.on[at..at + 8].copy_from_slice(&(c & !y).to_le_bytes());
            m.n += (c & y).count_ones() as usize;
        }
        self.n -= m.n;
        m
    }
}

/// Where a step finds a number: the same for all, or in a register.
#[derive(Clone, Copy)]
enum Src {
    One(f64, Kind),
    Reg(usize),
}

// ---- a function of the game, read

#[derive(Clone, Copy)]
enum Konst {
    Number(f64, Kind),
    Other(f64),
}

type Set = [u64; 4];

struct Code {
    ins: Vec<u32>,
    /// the registers whose values are still asked for from each step on
    live: Vec<Set>,
    k: Vec<Konst>,
    made: Vec<Rc<Code>>,
    /// where a function made here finds the variables of outside: in a register of its maker, or among the maker's own
    ups: Vec<(bool, u8)>,
    params: usize,
    room: usize,
    /// the line of the script each step stands in
    lines: Vec<u32>,
    failed: Cell<u32>,
}

fn op(i: u32) -> u32 {
    i & 0x7f
}
fn ra(i: u32) -> usize {
    (i >> 7 & 0xff) as usize
}
fn rb(i: u32) -> usize {
    (i >> 16 & 0xff) as usize
}
fn rc(i: u32) -> usize {
    (i >> 24) as usize
}
fn kk(i: u32) -> bool {
    i >> 15 & 1 != 0
}
fn bx(i: u32) -> usize {
    (i >> 15) as usize
}
fn sbx(i: u32) -> i64 {
    (i >> 15) as i64 - 65535
}
fn sj(i: u32) -> isize {
    (i >> 7) as isize - 16777215
}
fn sb(i: u32) -> f64 {
    rb(i) as f64 - 127.0
}
fn sc(i: u32) -> f64 {
    rc(i) as f64 - 127.0
}

// (the names of lopcodes.h)
const MOVE: u32 = 0;
const LOADI: u32 = 1;
const LOADF: u32 = 2;
const LOADK: u32 = 3;
const LOADKX: u32 = 4;
const LOADFALSE: u32 = 5;
const LFALSESKIP: u32 = 6;
const LOADTRUE: u32 = 7;
const LOADNIL: u32 = 8;
const GETUPVAL: u32 = 9;
const SETUPVAL: u32 = 10;
const GETTABUP: u32 = 11;
const GETTABLE: u32 = 12;
const GETI: u32 = 13;
const GETFIELD: u32 = 14;
const SETTABLE: u32 = 16;
const SETI: u32 = 17;
const SETFIELD: u32 = 18;
const NEWTABLE: u32 = 19;
const SELF: u32 = 20;
const ADDI: u32 = 21;
const ADDK: u32 = 22;
const IDIVK: u32 = 28;
const BANDK: u32 = 29;
const BXORK: u32 = 31;
const SHRI: u32 = 32;
const SHLI: u32 = 33;
const ADD: u32 = 34;
const IDIV: u32 = 40;
const BAND: u32 = 41;
const SHR: u32 = 45;
const UNM: u32 = 49;
const BNOT: u32 = 50;
const NOT: u32 = 51;
const LEN: u32 = 52;
const CLOSE: u32 = 54;
const JMP: u32 = 56;
const EQ: u32 = 57;
const LT: u32 = 58;
const LE: u32 = 59;
const EQK: u32 = 60;
const EQI: u32 = 61;
const LTI: u32 = 62;
const LEI: u32 = 63;
const GTI: u32 = 64;
const GEI: u32 = 65;
const TEST: u32 = 66;
const TESTSET: u32 = 67;
const CALL: u32 = 68;
const TAILCALL: u32 = 69;
const RETURN: u32 = 70;
const RETURN0: u32 = 71;
const RETURN1: u32 = 72;
const FORLOOP: u32 = 73;
const FORPREP: u32 = 74;
const TFORPREP: u32 = 75;
const TFORCALL: u32 = 76;
const TFORLOOP: u32 = 77;
const SETLIST: u32 = 78;
const CLOSURE_OP: u32 = 79;

fn put_in(s: &mut Set, r: usize) {
    s[r >> 6 & 3] |= 1 << (r & 63);
}

fn is_in(s: &Set, r: usize) -> bool {
    r < 256 && s[r >> 6] >> (r & 63) & 1 != 0
}

/// Which registers a step asks for, which it fills for certain, and which steps may come after it.
fn flows(ins: &[u32], at: usize) -> (Set, Set, Vec<usize>) {
    let i = ins[at];
    // (where a step takes any number of values, the one before it is the call that left them)
    let room = if at > 0 { ra(ins[at - 1]) + 1 } else { 0 };
    let (a, b, c, k) = (ra(i), rb(i), rc(i), kk(i));
    let (mut asks, mut fills) = ([0; 4], [0; 4]);
    let mut next = vec![at + 1];
    let to = |by: isize| (at as isize + 1 + by).max(0) as usize;
    let run = |s: &mut Set, from: usize, to: usize| (from..to.min(256)).for_each(|r| put_in(s, r));
    match op(i) {
        MOVE | GETI | GETFIELD | ADDI..=SHLI | UNM..=LEN => {
            put_in(&mut asks, b);
            put_in(&mut fills, a);
        }
        LOADI..=LOADTRUE | GETUPVAL | GETTABUP | NEWTABLE | CLOSURE_OP => {
            put_in(&mut fills, a);
            if op(i) == LFALSESKIP {
                next = vec![at + 2];
            }
        }
        LOADNIL => run(&mut fills, a, a + b + 1),
        SETUPVAL => put_in(&mut asks, a),
        GETTABLE | ADD..=SHR => {
            put_in(&mut asks, b);
            put_in(&mut asks, c);
            put_in(&mut fills, a);
        }
        SETTABLE | SETI | SETFIELD => {
            put_in(&mut asks, a);
            if op(i) == SETTABLE {
                put_in(&mut asks, b);
            }
            if !k {
                put_in(&mut asks, c);
            }
        }
        SELF => {
            put_in(&mut asks, b);
            if !k {
                put_in(&mut asks, c);
            }
            run(&mut fills, a, a + 2);
        }
        JMP => next = vec![to(sj(i))],
        EQ..=LE => {
            put_in(&mut asks, a);
            put_in(&mut asks, b);
            next.push(at + 2);
        }
        EQK..=TEST => {
            put_in(&mut asks, a);
            next.push(at + 2);
        }
        TESTSET => {
            put_in(&mut asks, b);
            next.push(at + 2);
        }
        CALL => {
            run(&mut asks, a, if b > 0 { a + b } else { room });
            if c > 0 {
                run(&mut fills, a, a + c - 1);
            }
        }
        TAILCALL => {
            run(&mut asks, a, if b > 0 { a + b } else { room });
            next.clear();
        }
        RETURN => {
            run(&mut asks, a, if b > 0 { a + b - 1 } else { room });
            next.clear();
        }
        RETURN0 => next.clear(),
        RETURN1 => {
            put_in(&mut asks, a);
            next.clear();
        }
        FORLOOP => {
            // (the counter the loop's lines see lies behind these three; behind the loop nobody asks for it)
            run(&mut asks, a, a + 3);
            put_in(&mut fills, a + 3);
            next.push(to(-(bx(i) as isize)));
        }
        FORPREP => {
            run(&mut asks, a, a + 3);
            put_in(&mut fills, a + 3);
            next.push(to(bx(i) as isize + 1));
        }
        TFORPREP => next = vec![to(bx(i) as isize)],
        TFORCALL => {
            run(&mut asks, a, a + 3);
            run(&mut fills, a + 4, a + 4 + c);
        }
        TFORLOOP => {
            run(&mut asks, a, a + 5);
            next.push(to(-(bx(i) as isize)));
        }
        SETLIST => run(&mut asks, a, if b > 0 { a + b + 1 } else { room }),
        _ => {}
    }
    (asks, fills, next)
}

/// Lua's own code of a function as `lua_dump` writes it.
struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Done<&[u8]> {
        let s = self.b.get(self.at..self.at.saturating_add(n)).ok_or("its code cannot be read")?;
        self.at += n;
        Ok(s)
    }
    fn byte(&mut self) -> Done<u8> {
        Ok(self.take(1)?[0])
    }
    fn size(&mut self) -> Done<usize> {
        let mut x = 0usize;
        loop {
            let b = self.byte()?;
            x = x << 7 | (b & 0x7f) as usize;
            if b & 0x80 != 0 {
                return Ok(x);
            }
        }
    }
    fn eight(&mut self) -> Done<[u8; 8]> {
        self.take(8)?.try_into().map_err(|_| "its code cannot be read")
    }
    fn text(&mut self) -> Done<Vec<u8>> {
        let n = self.size()?;
        Ok(if n == 0 { vec![] } else { self.take(n - 1)?.to_vec() })
    }

    fn function(&mut self, text: &mut impl FnMut(&[u8]) -> Done<f64>) -> Done<Code> {
        self.text()?;
        let (mut line, _) = (self.size()? as i64, self.size()?);
        let (params, open, room) = (self.byte()? as usize, self.byte()? != 0, self.byte()? as usize);
        let n = self.size()?;
        if n > LONG {
            return Err("a very long function");
        }
        let ins: Vec<u32> = self.take(n * 4)?.chunks_exact(4).map(|c| u32::from_ne_bytes([c[0], c[1], c[2], c[3]])).collect();
        let mut k = vec![];
        for _ in 0..self.size()? {
            k.push(match self.byte()? {
                0 => Konst::Other(boxed(NIL, 0)),
                1 => Konst::Other(boxed(FALSE, 0)),
                17 => Konst::Other(boxed(TRUE, 0)),
                19 => Konst::Number(f64::from_ne_bytes(self.eight()?), FLOAT),
                3 => {
                    let v = i64::from_ne_bytes(self.eight()?);
                    if v.unsigned_abs() > 1 << 53 {
                        return Err("a whole number too large");
                    }
                    Konst::Number(v as f64, WHOLE)
                }
                4 | 20 => Konst::Other(text(&self.text()?)?),
                _ => return Err("its code cannot be read"),
            });
        }
        let mut ups = vec![];
        for _ in 0..self.size()? {
            ups.push((self.byte()? != 0, self.byte()?));
            self.byte()?;
        }
        let mut made = vec![];
        for _ in 0..self.size()? {
            made.push(Rc::new(self.function(text)?));
        }
        // the lines: how many further each step stands than the one before, or, for a jump, the line itself
        let n = self.size()?;
        let by: Vec<i8> = self.take(n)?.iter().map(|&b| b as i8).collect();
        let mut jumps = HashMap::new();
        for _ in 0..self.size()? {
            jumps.insert(self.size()?, self.size()?);
        }
        let mut lines = vec![];
        for (i, by) in by.into_iter().enumerate() {
            line = if by == i8::MIN { jumps.get(&i).map_or(line, |&l| l as i64) } else { line + by as i64 };
            lines.push(line as u32);
        }
        // (the names of its variables)
        for _ in 0..self.size()? {
            self.text()?;
            (self.size()?, self.size()?);
        }
        for _ in 0..self.size()? {
            self.text()?;
        }
        if open {
            return Err("a function of any number of arguments");
        }
        // which registers are still asked for: from the end to the beginning until nothing changes. One a function
        // made here holds on to always is.
        let steps: Vec<_> = (0..ins.len()).map(|i| flows(&ins, i)).collect();
        let mut held = [0; 4];
        made.iter().flat_map(|m| &m.ups).filter(|u| u.0).for_each(|u| put_in(&mut held, u.1 as usize));
        let mut live = vec![held; ins.len()];
        loop {
            let mut more = false;
            for (i, (asks, fills, next)) in steps.iter().enumerate().rev() {
                let mut s = held;
                for &n in next.iter().filter(|&&n| n < live.len()) {
                    (0..4).for_each(|w| s[w] |= live[n][w]);
                }
                (0..4).for_each(|w| s[w] = s[w] & !fills[w] | asks[w] | held[w]);
                more |= s != live[i];
                live[i] = s;
            }
            if !more {
                break;
            }
        }
        Ok(Code { ins, live, k, made, ups, params, room, lines, failed: Cell::new(0) })
    }
}

// ---- what runs it

/// A table of the game this call has met: it lies on Lua's stack as long as the call runs.
struct Tab {
    at: c_int,
    ptr: *const c_void,
    /// as a colour
    colour: Option<Colour>,
    /// as a surface
    bytes: Option<*mut Bytes>,
    /// a short list, read as a whole once a turn asks for a place of its own in it
    list: Option<List>,
}

struct List {
    v: Vec<f64>,
    nums: bool,
    kind: Kind,
    /// where the kind is `EACH`: 1 for the whole ones
    w: Vec<u8>,
}

/// A function of the game from outside, and those of its variables that were asked for.
struct Fun {
    at: c_int,
    ptr: *const c_void,
    code: Rc<Code>,
    ups: Vec<Option<(f64, Kind)>>,
}

/// A table made in here.
struct Made {
    /// how many turns made it: nobody else can have it
    owners: usize,
    fields: Vec<(f64, Reg)>,
}

#[derive(Clone, Copy)]
enum Up {
    /// a register, wherever its maker runs
    Here(usize),
    /// the variable of a function from outside
    Outside(usize, usize),
}

struct Clo {
    code: Rc<Code>,
    ups: Vec<Up>,
    /// its maker is done with variables it holds on to
    over: bool,
}

#[derive(Clone, Copy)]
enum Ups {
    Outside(usize),
    Made(usize),
}

/// The functions that are not Lua's which it knows.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Nat {
    Unknown,
    Floor,
    Ceil,
    Abs,
    Sqrt,
    Fmod,
    Min,
    Max,
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Exp,
    Log,
    Atan2,
    Pow,
    Hypot,
    Round,
    Int,
    Shl,
    Shr,
    Imul,
    Fround,
    Hash2d,
    Px,
    BlendPx,
    AddPx,
    Rect,
    RectBlend,
    Unpack,
    Ipairs,
    Next,
}

struct Machine {
    /// by the address of Lua's own code (which the game's function, kept in Lua, holds in place)
    codes: ByAddress<Option<Rc<Code>>>,
    /// the texts met so far by their address; Lua keeps each of them
    texts: ByAddress<usize>,
    kept: usize,
    natives: Vec<(usize, Nat)>,
    regs: Vec<Reg>,
    /// what functions give back, four places for each depth
    rets: Vec<Reg>,
    spare: Vec<Reg>,
    tmp: Box<Lanes>,
    tmp_w: Box<[u8; N]>,
    cond: Box<[u8; N]>,
    /// how many turns run
    len: usize,
    steps: u64,
    /// how many steps all turns of the call have taken together, and how many they may (what is left of the budget)
    work: u64,
    most: u64,
    /// which step is taken, and the line where it was that something could not be done
    step: usize,
    line: u32,
    tabs: Vec<Tab>,
    tab_at: ByAddress<usize>,
    funs: Vec<Fun>,
    made: Vec<Made>,
    clos: Vec<Clo>,
    /// the pixels as they were before they were drawn on: what brings them back if Lua has to do it after all
    before: Vec<(*mut Bytes, u32, [u8; 4])>,
    /// and the numbers of lists of the game
    lists: Vec<(c_int, ffi::lua_Integer, f64, bool)>,
    /// the surfaces this call has met: Lua holds them until it is over, whatever becomes of the tables they came from
    held: Vec<*const c_void>,
}

/// Lua's places: the machine, and the table of all it holds on to.
const KEPT: c_int = ffi::lua_upvalueindex(2);
/// "__index" stands first in it.
const INDEX: usize = 1;

/// Where the turns of one run of a function are.
struct Flow<'c> {
    code: &'c Code,
    base: usize,
    cur: Mask,
    /// how many have not come back yet
    alive: usize,
    /// those who wait, and at which step
    wait: Vec<(usize, Mask)>,
    soonest: usize,
}

/// Some more wait at a step, with those who do already.
fn wait_at(wait: &mut Vec<(usize, Mask)>, soonest: &mut usize, pc: usize, m: &Mask) {
    if m.n == 0 {
        return;
    }
    match wait.iter_mut().find(|w| w.0 == pc) {
        Some((_, w)) => w.join(m),
        None => wait.push((pc, m.clone())),
    }
    *soonest = (*soonest).min(pc);
}

impl Flow<'_> {
    /// Whether nobody but those who run now needs what a register holds.
    fn free(&self, r: usize) -> bool {
        self.cur.n == self.alive || !self.wait.iter().any(|(pc, _)| self.code.live.get(*pc).is_none_or(|s| is_in(s, r.wrapping_sub(self.base))))
    }

    fn soon(&mut self) {
        self.soonest = self.wait.iter().map(|w| w.0).min().unwrap_or(usize::MAX);
    }

    fn park(&mut self, pc: usize, m: &Mask) {
        wait_at(&mut self.wait, &mut self.soonest, pc, m);
    }

    /// Those who run now go on at `pc`: whoever is at the earliest place runs next. None: nobody is left.
    fn go(&mut self, pc: usize) -> Option<usize> {
        if self.cur.n > 0 && pc < self.soonest {
            return Some(pc);
        }
        wait_at(&mut self.wait, &mut self.soonest, pc, &self.cur);
        let i = self.wait.iter().position(|w| w.0 == self.soonest)?;
        let (pc, m) = self.wait.swap_remove(i);
        self.cur = m;
        self.soon();
        Some(pc)
    }

    /// Some go one way and the others the other.
    fn split(&mut self, cond: &[u8; N], len: usize, yes: usize, no: usize) -> Option<usize> {
        let m = self.cur.part(cond, len);
        let rest = std::mem::replace(&mut self.cur, m);
        self.park(no, &rest);
        self.go(yes)
    }
}

enum Cond {
    All(bool),
    Lanes,
}

/// A place in a list, if it is a whole number Lua finds there.
fn index(v: f64) -> Option<ffi::lua_Integer> {
    (v.fract() == 0.0 && v.abs() < 9e15).then_some(v as ffi::lua_Integer)
}

const NOT_A_NUMBER: &str = "it calculates with something that is no number";
const TOO_LARGE: &str = "a whole number too large";

impl Machine {
    // ---- between Lua and here

    /// The text on top of Lua's stack, which stays there: its place in the list.
    unsafe fn text(&mut self, l: L) -> Done<f64> {
        unsafe {
            let mut n = 0;
            let p = ffi::lua_tolstring(l, -1, &mut n) as usize;
            if n > 40 {
                // (Lua holds only the shorter ones once)
                return Err("a long text");
            }
            if let Some(&id) = self.texts.get(&p) {
                return Ok(boxed(TEXT, id));
            }
            if self.kept > 50_000 {
                return Err("too many texts");
            }
            self.kept += 1;
            ffi::lua_pushvalue(l, -1);
            ffi::lua_rawseti(l, KEPT, self.kept as ffi::lua_Integer);
            self.texts.insert(p, self.kept);
            Ok(boxed(TEXT, self.kept))
        }
    }

    /// The code of the function on top of Lua's stack, which stays there.
    unsafe fn code(&mut self, l: L) -> Done<Rc<Code>> {
        unsafe {
            let p = lua_protoof(l, -1) as usize;
            if let Some(known) = self.codes.get(&p) {
                return known.clone().ok_or(AGAIN);
            }
            // (kept, so that no other code can come to lie at this address)
            self.kept += 1;
            ffi::lua_pushvalue(l, -1);
            ffi::lua_rawseti(l, KEPT, self.kept as ffi::lua_Integer);
            let mut out: Vec<u8> = vec![];
            unsafe extern "C-unwind" fn more(_: L, p: *const c_void, n: usize, out: *mut c_void) -> c_int {
                unsafe { (*(out as *mut Vec<u8>)).extend_from_slice(std::slice::from_raw_parts(p as *const u8, n)) };
                0
            }
            ffi::lua_dump(l, more, (&raw mut out).cast(), 0);
            // (the header: the signature, the version, a line of odd characters, three sizes and two numbers; the
            // number of its variables of outside)
            let head = 4 + 2 + 6 + 3 + 16 + 1;
            let mut r = Reader { b: &out, at: head };
            let got = r.function(&mut |t| {
                ffi::lua_pushlstring(l, t.as_ptr().cast(), t.len());
                let id = self.text(l);
                ffi::lua_pop(l, 1);
                id
            });
            let got = got.map(Rc::new);
            self.codes.insert(p, got.as_ref().ok().cloned());
            got
        }
    }

    /// What lies on top of Lua's stack: a value of here, and which kind of number it is. It goes from the stack,
    /// unless it is a table or a function: that stays as long as the call runs.
    unsafe fn take(&mut self, l: L) -> Done<(f64, Kind)> {
        unsafe {
            let v = match ffi::lua_type(l, -1) {
                ffi::LUA_TNUMBER => {
                    let whole = ffi::lua_isinteger(l, -1) != 0;
                    let v = from_lua(ffi::lua_tonumberx(l, -1, std::ptr::null_mut()));
                    ffi::lua_pop(l, 1);
                    if whole && v.abs() > 9e15 {
                        return Err(TOO_LARGE);
                    }
                    return Ok((v, if whole { WHOLE } else { FLOAT }));
                }
                ffi::LUA_TNIL | ffi::LUA_TNONE => boxed(NIL, 0),
                ffi::LUA_TBOOLEAN => truth(ffi::lua_toboolean(l, -1) != 0),
                ffi::LUA_TSTRING => self.text(l)?,
                ffi::LUA_TTABLE => {
                    let ptr = ffi::lua_topointer(l, -1);
                    match self.tab_at.get(&(ptr as usize)) {
                        Some(&i) => boxed(TABLE, i),
                        None => {
                            if self.tabs.len() >= TABLES || ffi::lua_checkstack(l, ROOM) == 0 {
                                return Err("too many tables");
                            }
                            self.tab_at.insert(ptr as usize, self.tabs.len());
                            self.tabs.push(Tab { at: ffi::lua_gettop(l), ptr, colour: None, bytes: None, list: None });
                            return Ok((boxed(TABLE, self.tabs.len() - 1), 0));
                        }
                    }
                }
                ffi::LUA_TUSERDATA => {
                    let p = ffi::lua_touserdata(l, -1) as *mut Bytes;
                    if ffi::lua_rawlen(l, -1) != size_of::<Bytes>() || (*p).magic != MAGIC {
                        return Err("something that is no surface");
                    }
                    // (the bytes stay where they are. The table they were read from may be one that holds nothing for long)
                    let i = match self.tab_at.get(&(p as usize)) {
                        Some(&i) => i,
                        None => {
                            self.held.push(p.cast());
                            ffi::lua_pushvalue(l, -1);
                            ffi::lua_rawsetp(l, KEPT, p.cast());
                            self.tab_at.insert(p as usize, self.tabs.len());
                            self.tabs.push(Tab { at: 0, ptr: p.cast(), colour: None, bytes: Some(p), list: None });
                            self.tabs.len() - 1
                        }
                    };
                    boxed(DATA, i)
                }
                ffi::LUA_TFUNCTION => match ffi::lua_tocfunction(l, -1) {
                    Some(f) => boxed(NATIVE, self.natives.iter().position(|n| n.0 == f as usize).unwrap_or(0)),
                    None => {
                        let ptr = ffi::lua_topointer(l, -1);
                        match self.funs.iter().position(|f| f.ptr == ptr) {
                            Some(i) => boxed(FUNCTION, i),
                            None => {
                                if ffi::lua_checkstack(l, ROOM) == 0 {
                                    return Err("too many functions");
                                }
                                let code = self.code(l)?;
                                let ups = vec![None; code.ups.len()];
                                self.funs.push(Fun { at: ffi::lua_gettop(l), ptr, code, ups });
                                return Ok((boxed(FUNCTION, self.funs.len() - 1), 0));
                            }
                        }
                    }
                },
                _ => return Err("a value of a kind it does not know"),
            };
            ffi::lua_pop(l, 1);
            Ok((v, 0))
        }
    }

    /// The field of a table of the game, its class asked if it has none itself.
    unsafe fn field(&mut self, l: L, tab: usize, key: f64) -> Done<(f64, Kind)> {
        unsafe {
            let mut at = self.tabs[tab].at;
            if at == 0 {
                return Err("a field of the bytes of a surface");
            }
            let top = ffi::lua_gettop(l);
            for _ in 0..8 {
                match tag(key) {
                    0 => match index(key) {
                        Some(i) => {
                            ffi::lua_rawgeti(l, at, i);
                        }
                        None => {
                            ffi::lua_pushnumber(l, key);
                            ffi::lua_rawget(l, at);
                        }
                    },
                    TEXT => {
                        ffi::lua_rawgeti(l, KEPT, id(key) as ffi::lua_Integer);
                        ffi::lua_rawget(l, at);
                    }
                    _ => return Err("a field that is named by neither a text nor a number"),
                }
                if ffi::lua_type(l, -1) != ffi::LUA_TNIL || ffi::lua_getmetatable(l, at) == 0 {
                    // (what it found goes down to where the search began)
                    if ffi::lua_gettop(l) > top + 1 {
                        ffi::lua_copy(l, -1, top + 1);
                        ffi::lua_settop(l, top + 1);
                    }
                    return self.take(l);
                }
                ffi::lua_rawgeti(l, KEPT, INDEX as ffi::lua_Integer);
                ffi::lua_rawget(l, -2);
                match ffi::lua_type(l, -1) {
                    ffi::LUA_TNIL => {
                        ffi::lua_settop(l, top);
                        return Ok((boxed(NIL, 0), 0));
                    }
                    ffi::LUA_TTABLE => at = ffi::lua_gettop(l),
                    _ => return Err("a table whose fields a function answers for"),
                }
            }
            Err("a class of too many classes")
        }
    }

    /// The bytes a surface or its `data` stands for.
    unsafe fn picture(&mut self, l: L, v: f64) -> Done<*mut Bytes> {
        if !matches!(tag(v), TABLE | DATA) {
            return Err("it draws into something that is no surface");
        }
        if let Some(b) = self.tabs[id(v)].bytes {
            return Ok(b);
        }
        let (d, _) = unsafe { self.field(l, id(v), 1.0)? };
        if tag(d) != DATA {
            return Err("it draws into something that is no surface");
        }
        let b = self.tabs[id(d)].bytes;
        self.tabs[id(v)].bytes = b;
        b.ok_or("it draws into something that is no surface")
    }

    /// What one turn has as a colour.
    #[inline]
    unsafe fn colour(&mut self, l: L, v: f64, lane: usize) -> Done<Colour> {
        const NONE: &str = "it draws with something that is no colour";
        match tag(v) {
            TABLE => {
                if let Some(c) = self.tabs[id(v)].colour {
                    return Ok(c);
                }
                let mut c = [0.0, 0.0, 0.0, 255.0];
                for (k, c) in c.iter_mut().enumerate() {
                    let at = self.tabs[id(v)].at;
                    unsafe {
                        ffi::lua_rawgeti(l, at, k as ffi::lua_Integer + 1);
                        let mut is = 0;
                        let n = ffi::lua_tonumberx(l, -1, &mut is);
                        ffi::lua_pop(l, 1);
                        if is != 0 {
                            *c = from_lua(n);
                        }
                    }
                }
                self.tabs[id(v)].colour = Some(c);
                Ok(c)
            }
            MADE => {
                let mut c = [0.0, 0.0, 0.0, 255.0];
                for (k, r) in &self.made[id(v)].fields {
                    if tag(*k) == 0 && (1.0..=4.0).contains(k) {
                        let n = r.get(lane);
                        if tag(n) == 0 {
                            c[*k as usize - 1] = n;
                        }
                    }
                }
                Ok(c)
            }
            _ => Err(NONE),
        }
    }

    // ---- registers

    fn src(&self, r: usize) -> Src {
        let g = &self.regs[r];
        if g.many { Src::Reg(r) } else { Src::One(g.one, g.kind) }
    }

    fn kind(&self, s: Src) -> Kind {
        match s {
            Src::One(_, k) => k,
            Src::Reg(r) => self.regs[r].kind,
        }
    }

    /// Nothing but whole numbers there.
    fn whole(&self, s: Src) -> bool {
        self.kind(s) & FLOAT == 0
    }

    #[inline(always)]
    fn at(&self, s: Src, i: usize) -> f64 {
        match s {
            Src::One(v, _) => v,
            Src::Reg(r) => self.regs[r].v[i],
        }
    }

    /// Whether all that run now have a number there.
    fn numbers(&self, fl: &Flow, s: Src) -> Done<()> {
        let fine = match s {
            Src::One(v, _) => tag(v) == 0,
            Src::Reg(r) => {
                let g = &self.regs[r];
                g.nums || !fl.cur.any(self.len, |i| tag(g.v[i]) != 0)
            }
        };
        if fine { Ok(()) } else { Err(NOT_A_NUMBER) }
    }

    /// Whether one turn has a whole number there.
    #[inline(always)]
    fn whole_at(&self, s: Src, i: usize) -> bool {
        match self.kind(s) {
            EACH => matches!(s, Src::Reg(r) if self.regs[r].w[i] != 0),
            k => k == WHOLE,
        }
    }

    fn set_one(&mut self, fl: &Flow, r: usize, v: f64, kind: Kind) {
        let (n, free) = (self.len, fl.free(r));
        let g = &mut self.regs[r];
        if free { g.hold(v, kind) } else { g.lay(v, kind, &fl.cur, n) }
    }

    /// What was worked out for each turn (`tmp`, and `tmp_w` where the kind is `EACH`) into a register.
    fn put(&mut self, fl: &Flow, r: usize, nums: bool, kind: Kind) {
        let n = self.len;
        let g = &mut self.regs[r];
        if fl.free(r) {
            std::mem::swap(&mut self.tmp, &mut g.v);
            if kind == EACH {
                std::mem::swap(&mut self.tmp_w, &mut g.w);
            }
            (g.many, g.nums, g.kind) = (true, nums, kind);
            return;
        }
        g.spread();
        let tmp = &self.tmp;
        fl.cur.put(n, &mut g.v, |i| tmp[i]);
        g.nums &= nums;
        g.kinds(kind, &self.tmp_w, &fl.cur, n);
    }

    fn move_to(&mut self, fl: &Flow, r: usize, from: usize) {
        if r == from {
            return;
        }
        if !self.regs[from].many {
            let (v, w) = (self.regs[from].one, self.regs[from].kind);
            return self.set_one(fl, r, v, w);
        }
        let (n, free) = (self.len, fl.free(r));
        let [d, s] = self.regs.get_disjoint_mut([r, from]).expect("two registers");
        if free { d.copy(s, n) } else { d.mix(s, &fl.cur, n) }
    }

    /// One number of two, for each turn. `kind`: what comes out; where that may be whole, so are they.
    fn two(&mut self, fl: &Flow, r: usize, a: Src, b: Src, kind: Kind, f: impl Fn(f64, f64) -> f64) -> Done<()> {
        self.two_of(fl, r, a, b, kind, kind & WHOLE != 0, f)
    }

    /// The same; `may_grow`: a whole number that comes out may be too large.
    #[allow(clippy::too_many_arguments)]
    fn two_of(&mut self, fl: &Flow, r: usize, a: Src, b: Src, kind: Kind, may_grow: bool, f: impl Fn(f64, f64) -> f64) -> Done<()> {
        self.numbers(fl, a)?;
        self.numbers(fl, b)?;
        let n = self.len;
        let tmp = &mut self.tmp[..n];
        match (a, b) {
            (Src::One(x, _), Src::One(y, _)) => {
                let v = f(x, y);
                if kind & WHOLE != 0 && !(v.abs() < 9e15) {
                    return Err(TOO_LARGE);
                }
                self.set_one(fl, r, v, kind);
                return Ok(());
            }
            (Src::One(x, _), Src::Reg(b)) => tmp.iter_mut().zip(&self.regs[b].v[..n]).for_each(|(o, &y)| *o = f(x, y)),
            (Src::Reg(a), Src::One(y, _)) => tmp.iter_mut().zip(&self.regs[a].v[..n]).for_each(|(o, &x)| *o = f(x, y)),
            (Src::Reg(a), Src::Reg(b)) => tmp.iter_mut().zip(&self.regs[a].v[..n]).zip(&self.regs[b].v[..n]).for_each(|((o, &x), &y)| *o = f(x, y)),
        }
        if kind == EACH {
            self.each_of(fl, a, b, true)?;
        } else {
            self.sized(fl, may_grow)?;
        }
        self.put(fl, r, true, kind);
        Ok(())
    }

    /// Which turns have a whole number in what was worked out of two (`both`: where both were, else where the one it was
    /// taken from was). Those know no zero below zero and go no further than these can.
    fn each_of(&mut self, fl: &Flow, a: Src, b: Src, both: bool) -> Done<()> {
        for i in 0..self.len {
            let w = match both {
                true => self.whole_at(a, i) && self.whole_at(b, i),
                false if self.tmp[i].to_bits() == self.at(a, i).to_bits() => self.whole_at(a, i),
                false => self.whole_at(b, i),
            };
            self.tmp_w[i] = w as u8;
            if w {
                self.tmp[i] += 0.0;
                if !(self.tmp[i].abs() < 9e15) && fl.cur.on[i] != 0 {
                    return Err(TOO_LARGE);
                }
            }
        }
        Ok(())
    }

    /// Lua's whole numbers go further than these can.
    fn sized(&self, fl: &Flow, whole: bool) -> Done<()> {
        let n = self.len;
        let large = |v: f64| !(v.abs() < 9e15);
        if whole && self.tmp[..n].iter().fold(false, |b, &v| b | large(v)) && fl.cur.any(n, |i| large(self.tmp[i])) {
            return Err(TOO_LARGE);
        }
        Ok(())
    }

    /// One number of one, for each turn; `dear`: worked out only where it is asked for.
    fn one(&mut self, fl: &Flow, r: usize, a: Src, kind: Kind, dear: bool, f: impl Fn(f64) -> f64) -> Done<()> {
        self.numbers(fl, a)?;
        let n = self.len;
        match a {
            Src::One(x, _) => {
                let v = f(x);
                if kind & WHOLE != 0 && !(v.abs() < 9e15) {
                    return Err(TOO_LARGE);
                }
                self.set_one(fl, r, v, kind)
            }
            Src::Reg(a) => {
                let (tmp, v) = (&mut self.tmp, &self.regs[a].v);
                if dear && fl.cur.n < n {
                    fl.cur.each(n, |i| tmp[i] = f(v[i]));
                } else {
                    tmp[..n].iter_mut().zip(&v[..n]).for_each(|(o, &x)| *o = f(x));
                }
                if kind == EACH {
                    self.each_of(fl, Src::Reg(a), Src::Reg(a), true)?;
                } else {
                    self.sized(fl, kind & WHOLE != 0)?;
                }
                self.put(fl, r, true, kind);
            }
        }
        Ok(())
    }

    fn arithmetic(&mut self, fl: &Flow, what: u32, r: usize, a: Src, b: Src) -> Done<()> {
        let kind = kind_of(self.kind(a), self.kind(b));
        let whole = kind == WHOLE;
        // (Lua's whole numbers have no zero below zero: adding 0 makes it the ordinary one)
        // (a small number more or less: all steps a row may take do not get past what a float can count)
        let grows = kind & WHOLE != 0 && ![a, b].iter().any(|s| matches!(s, Src::One(v, _) if v.abs() <= 1024.0));
        match what {
            0 => self.two_of(fl, r, a, b, kind, grows, |x, y| x + y),
            1 => self.two_of(fl, r, a, b, kind, grows, |x, y| x - y),
            2 if whole => self.two(fl, r, a, b, WHOLE, |x, y| x * y + 0.0),
            2 => self.two(fl, r, a, b, kind, |x, y| x * y),
            // the rest of a division, on the side of the divisor
            3 | 6 if self.zero(fl, a, b) => Err("a division by zero"),
            3 if whole => self.two(fl, r, a, b, WHOLE, |x, y| {
                let (x, y) = (x as i64, y as i64);
                x.checked_rem_euclid(y).map_or(0, |m| if y < 0 && m > 0 { m + y } else { m }) as f64
            }),
            3 => self.two(fl, r, a, b, kind, |x, y| {
                let m = x % y;
                if m * y < 0.0 { m + y } else { m }
            }),
            4 => match b {
                Src::One(2.0, _) => self.two(fl, r, a, b, FLOAT, |x, _| x * x),
                _ => Err("a power (x ^ y; pixelcore.pow can)"),
            },
            5 => self.two(fl, r, a, b, FLOAT, |x, y| x / y),
            6 if whole => self.two(fl, r, a, b, WHOLE, |x, y| (x / y).floor() + 0.0),
            6 => self.two(fl, r, a, b, kind, |x, y| (x / y).floor()),
            _ => Err("a calculation it does not know"),
        }
    }

    /// Whether some turn divides one whole number by another that is none.
    fn zero(&self, fl: &Flow, a: Src, b: Src) -> bool {
        kind_of(self.kind(a), self.kind(b)) & WHOLE != 0 && fl.cur.any(self.len, |i| self.at(b, i) == 0.0 && self.whole_at(a, i) && self.whole_at(b, i))
    }

    fn bits(&mut self, fl: &Flow, what: u32, r: usize, a: Src, b: Src) -> Done<()> {
        let shifted = |x: i64, by: i64| if by <= -64 || by >= 64 { 0 } else if by >= 0 { ((x as u64) << by) as i64 } else { ((x as u64) >> -by) as i64 };
        match what {
            0 => self.bitwise(fl, r, a, b, |i, k| i & k),
            1 => self.bitwise(fl, r, a, b, |i, k| i | k),
            2 => self.bitwise(fl, r, a, b, |i, k| i ^ k),
            3 => self.bitwise(fl, r, a, b, shifted),
            _ => self.bitwise(fl, r, a, b, |i, k| shifted(i, -k)),
        }
    }

    fn bitwise(&mut self, fl: &Flow, r: usize, a: Src, b: Src, f: impl Fn(i64, i64) -> i64) -> Done<()> {
        self.numbers(fl, a)?;
        self.numbers(fl, b)?;
        let n = self.len;
        // (what comes out, and whether everything in it is a whole number that a register can hold)
        let of = |x: f64, y: f64| {
            let (i, k) = (x as i64, y as i64);
            let v = f(i, k);
            (v as f64, i as f64 == x && k as f64 == y && x.abs() < 9e15 && y.abs() < 9e15 && v.unsigned_abs() < 1 << 53)
        };
        let mut bad = 0;
        let (tmp, on) = (&mut self.tmp[..n], &fl.cur.on[..n]);
        let mut each = |o: &mut f64, on: u8, x: f64, y: f64| {
            let (v, fine) = of(x, y);
            *o = v;
            bad |= on & !fine as u8;
        };
        match (a, b) {
            (Src::One(x, _), Src::One(y, _)) => {
                let (v, fine) = of(x, y);
                if fine {
                    self.set_one(fl, r, v, WHOLE);
                    return Ok(());
                }
                bad = 1;
            }
            (Src::Reg(a), Src::One(y, _)) => tmp.iter_mut().zip(on).zip(&self.regs[a].v[..n]).for_each(|((o, &on), &x)| each(o, on, x, y)),
            (Src::One(x, _), Src::Reg(b)) => tmp.iter_mut().zip(on).zip(&self.regs[b].v[..n]).for_each(|((o, &on), &y)| each(o, on, x, y)),
            (Src::Reg(a), Src::Reg(b)) => {
                let both = self.regs[a].v[..n].iter().zip(&self.regs[b].v[..n]);
                tmp.iter_mut().zip(on).zip(both).for_each(|((o, &on), (&x, &y))| each(o, on, x, y));
            }
        }
        if bad != 0 {
            return Err("bits of a number that is not whole");
        }
        self.put(fl, r, true, WHOLE);
        Ok(())
    }

    fn compare(&mut self, fl: &Flow, a: Src, b: Src, f: impl Fn(f64, f64) -> bool) -> Done<Cond> {
        self.numbers(fl, a)?;
        self.numbers(fl, b)?;
        Ok(self.test(a, b, f))
    }

    fn test(&mut self, a: Src, b: Src, f: impl Fn(f64, f64) -> bool) -> Cond {
        let n = self.len;
        let c = &mut self.cond[..n];
        match (a, b) {
            (Src::One(x, _), Src::One(y, _)) => return Cond::All(f(x, y)),
            (Src::One(x, _), Src::Reg(b)) => c.iter_mut().zip(&self.regs[b].v[..n]).for_each(|(o, &y)| *o = f(x, y) as u8),
            (Src::Reg(a), Src::One(y, _)) => c.iter_mut().zip(&self.regs[a].v[..n]).for_each(|(o, &x)| *o = f(x, y) as u8),
            (Src::Reg(a), Src::Reg(b)) => c.iter_mut().zip(&self.regs[a].v[..n]).zip(&self.regs[b].v[..n]).for_each(|((o, &x), &y)| *o = f(x, y) as u8),
        }
        Cond::Lanes
    }

    // ---- tables

    fn made_field(&self, m: usize, key: f64) -> Option<&Reg> {
        self.made[m].fields.iter().find(|f| same(f.0, key)).map(|f| &f.1)
    }

    /// `t[key]` into a register.
    unsafe fn get(&mut self, l: L, fl: &Flow, r: usize, t: Src, key: Src) -> Done<()> {
        let n = self.len;
        match (t, key) {
            (Src::One(t, _), Src::One(k, _)) => match tag(t) {
                TABLE => {
                    let (v, w) = unsafe { self.field(l, id(t), k)? };
                    self.set_one(fl, r, v, w);
                }
                MADE => {
                    match self.made[id(t)].fields.iter().position(|f| same(f.0, k)) {
                        None => self.set_one(fl, r, boxed(NIL, 0), 0),
                        Some(i) => {
                            // (the register and the field are two different things: no copy between is needed)
                            let free = fl.free(r);
                            let (g, f) = (&mut self.regs[r], &self.made[id(t)].fields[i].1);
                            if free { g.copy(f, n) } else { g.mix(f, &fl.cur, n) }
                        }
                    }
                }
                DATA => {
                    let b = unsafe { &*self.tabs[id(t)].bytes.ok_or("no bytes")? };
                    let v = match (k >= 1.0 && k <= b.data.len() as f64 && k.fract() == 0.0, tag(k)) {
                        (true, 0) => b.data[k as usize - 1] as f64,
                        (false, 0) => boxed(NIL, 0),
                        _ => return Err("a function of the bytes of a surface"),
                    };
                    self.set_one(fl, r, v, WHOLE);
                }
                _ => return Err("a field of something that has none"),
            },
            (Src::One(t, _), Src::Reg(k)) if tag(t) == DATA => {
                self.numbers(fl, key)?;
                let b = unsafe { &*self.tabs[id(t)].bytes.ok_or("no bytes")? };
                let mut nums = true;
                let (tmp, ks) = (&mut self.tmp, &self.regs[k].v);
                fl.cur.each(n, |i| {
                    let at = ks[i] as usize;
                    tmp[i] = match b.data.get(at.wrapping_sub(1)) {
                        Some(&v) if at as f64 == ks[i] => v as f64,
                        _ => {
                            nums = false;
                            boxed(NIL, 0)
                        }
                    };
                });
                self.put(fl, r, nums, WHOLE);
            }
            (Src::One(t, _), Src::Reg(k)) if tag(t) == TABLE && self.numbers(fl, key).is_ok() => unsafe { self.gather(l, fl, r, id(t), k)? },
            // each turn a table of its own, all the same field: most of them are few tables
            (Src::Reg(t), Src::One(k, _)) => {
                let (mut nums, mut kind) = (true, 0);
                // (no table has the first address in here)
                let mut known: [(u64, f64, u8); 16] = [(u64::MAX, 0.0, 0); 16];
                // (of a table made in here: where its field lies among the others)
                let mut lies: [(u64, usize); 16] = [(u64::MAX, 0); 16];
                for i in 0..n {
                    if fl.cur.on[i] == 0 {
                        continue;
                    }
                    let tv = self.regs[t].v[i];
                    let slot = id(tv) & 15;
                    if known[slot].0 == tv.to_bits() {
                        (self.tmp[i], self.tmp_w[i]) = (known[slot].1, known[slot].2);
                        continue;
                    }
                    let v = match tag(tv) {
                        TABLE => {
                            let (v, w) = unsafe { self.field(l, id(tv), k)? };
                            self.tmp_w[i] = (w == WHOLE) as u8;
                            known[slot] = (tv.to_bits(), v, self.tmp_w[i]);
                            kind |= w;
                            v
                        }
                        MADE => {
                            let fields = &self.made[id(tv)].fields;
                            if lies[slot].0 != tv.to_bits() {
                                let at = fields.iter().position(|f| same(f.0, k)).unwrap_or(usize::MAX);
                                lies[slot] = (tv.to_bits(), at);
                                kind |= fields.get(at).map_or(0, |f| f.1.kind);
                            }
                            match fields.get(lies[slot].1) {
                                Some((_, f)) => {
                                    self.tmp_w[i] = if f.kind == EACH { f.w[i] } else { (f.kind == WHOLE) as u8 };
                                    f.get(i)
                                }
                                None => boxed(NIL, 0),
                            }
                        }
                        _ => return Err("a field of something that has none"),
                    };
                    self.tmp[i] = v;
                    nums &= tag(v) == 0;
                }
                self.put(fl, r, nums, kind);
            }
            _ => {
                // each turn a table of its own: what the one before asked for is often what this one does
                let (mut nums, mut kind) = (true, 0);
                let mut known: [(u64, u64, f64, Kind); 64] = [(0, 0, 0.0, 0); 64];
                for i in 0..n {
                    if fl.cur.on[i] == 0 {
                        continue;
                    }
                    let (tv, kv) = (self.at(t, i), self.at(key, i));
                    let slot = (id(tv) ^ (kv.to_bits() >> 47) as usize ^ kv.to_bits() as usize) & 63;
                    let (v, w) = match tag(tv) {
                        TABLE if known[slot].0 == tv.to_bits() && known[slot].1 == kv.to_bits() => (known[slot].2, known[slot].3),
                        TABLE => {
                            let (v, w) = unsafe { self.field(l, id(tv), kv)? };
                            known[slot] = (tv.to_bits(), kv.to_bits(), v, w);
                            (v, w)
                        }
                        MADE => self.made_field(id(tv), kv).map_or((boxed(NIL, 0), 0), |g| (g.get(i), if g.kind == EACH { if g.w[i] != 0 { WHOLE } else { FLOAT } } else { g.kind })),
                        _ => return Err("a field of something that has none"),
                    };
                    self.tmp[i] = v;
                    self.tmp_w[i] = (w == WHOLE) as u8;
                    nums &= tag(v) == 0;
                    kind |= w;
                }
                self.put(fl, r, nums, kind);
            }
        }
        Ok(())
    }

    /// Places of a list, a different one for each turn.
    unsafe fn gather(&mut self, l: L, fl: &Flow, r: usize, tab: usize, k: usize) -> Done<()> {
        let n = self.len;
        let at = self.tabs[tab].at;
        if self.tabs[tab].list.is_none() {
            let size = unsafe { ffi::lua_rawlen(l, at) };
            if size <= 2 * N {
                let (mut v, mut w, mut kinds) = (vec![0.0; size], vec![0; size], 0);
                let got = unsafe { lua_listnumbers(self.tabs[tab].ptr, 1, size, v.as_mut_ptr(), &mut kinds, w.as_mut_ptr()) };
                if kinds & 1 != 0 && v[..got].iter().any(|v| v.abs() > 9e15) {
                    return Err(TOO_LARGE);
                }
                v.iter_mut().for_each(|v| *v = from_lua(*v));
                for (i, v) in v.iter_mut().enumerate().skip(got) {
                    unsafe { ffi::lua_rawgeti(l, at, i as ffi::lua_Integer + 1) };
                    let (at, kind) = unsafe { self.take(l)? };
                    *v = at;
                    w[i] = (kind == WHOLE) as u8;
                    kinds |= kind as c_int;
                }
                // (a class behind the list would have to be asked for what it does not have)
                self.tabs[tab].list = Some(List { nums: got == size, kind: kinds as Kind, v, w });
            }
        }
        let ks = &self.regs[k].v;
        let (mut nums, mut kind) = (true, 0);
        if let Some(list) = &self.tabs[tab].list {
            (nums, kind) = (list.nums, list.kind);
            let tmp = &mut self.tmp;
            fl.cur.each(n, |i| {
                let at = ks[i] as usize;
                tmp[i] = match list.v.get(at.wrapping_sub(1)) {
                    Some(&v) if at as f64 == ks[i] => v,
                    _ => {
                        nums = false;
                        boxed(NIL, 0)
                    }
                };
            });
            if kind == EACH {
                let w = &mut self.tmp_w;
                fl.cur.each(n, |i| w[i] = list.w.get((ks[i] as usize).wrapping_sub(1)).copied().unwrap_or(0));
            }
            if !nums && unsafe { ffi::lua_getmetatable(l, at) } != 0 {
                unsafe { ffi::lua_pop(l, 1) };
                return Err("a list with a class behind it");
            }
            self.put(fl, r, nums, kind);
            return Ok(());
        }
        // a long one: the part of it they ask for, if it is not much longer than they are many
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        fl.cur.each(n, |i| {
            lo = if ks[i] < lo { ks[i] } else { lo };
            hi = if ks[i] > hi { ks[i] } else { hi };
        });
        let (mut part, mut whole, mut kinds) = ([0.0; 2 * N], [0; 2 * N], 0);
        if lo >= 1.0 && hi - lo < part.len() as f64 && hi < 1e15 && lo.fract() == 0.0 {
            let many = (hi - lo) as usize + 1;
            if unsafe { lua_listnumbers(self.tabs[tab].ptr, lo as ffi::lua_Integer, many, part.as_mut_ptr(), &mut kinds, whole.as_mut_ptr()) } == many {
                if kinds & 1 != 0 && part[..many].iter().any(|v| v.abs() > 9e15) {
                    return Err(TOO_LARGE);
                }
                part[..many].iter_mut().for_each(|v| *v = from_lua(*v));
                let mut fine = true;
                let (tmp, w) = (&mut self.tmp, &mut self.tmp_w);
                fl.cur.each(n, |i| {
                    let at = (ks[i] - lo) as usize;
                    fine &= at as f64 == ks[i] - lo;
                    tmp[i] = part[at & (2 * N - 1)];
                    w[i] = whole[at & (2 * N - 1)];
                });
                if fine {
                    self.put(fl, r, true, kinds as Kind);
                    return Ok(());
                }
            }
        }
        for i in 0..n {
            if fl.cur.on[i] != 0 {
                let (v, w) = unsafe { self.field(l, tab, self.regs[k].v[i])? };
                self.tmp[i] = v;
                self.tmp_w[i] = (w == WHOLE) as u8;
                nums &= tag(v) == 0;
                kind |= w;
            }
        }
        self.put(fl, r, nums, kind);
        Ok(())
    }

    /// `t[key] = v`.
    unsafe fn set(&mut self, fl: &Flow, t: Src, key: Src, v: Src) -> Done<()> {
        let n = self.len;
        let Src::One(t, _) = t else { return Err("each turn writes into a table of its own") };
        if let Src::One(f, _) = v && tag(f) == CLOSURE {
            return Err("a function that is kept");
        }
        match tag(t) {
            DATA => {
                self.numbers(fl, key)?;
                self.numbers(fl, v)?;
                let p = self.tabs[id(t)].bytes.ok_or("no bytes")?;
                let b = unsafe { &mut *p };
                let mut before = std::mem::take(&mut self.before);
                before.reserve(n);
                let mut write = |k: f64, v: u8| {
                    let at = k as usize;
                    if at as f64 == k && at >= 1 && at <= b.data.len() {
                        let dot = (at - 1) & !3;
                        if let Some(old) = b.data.get(dot..dot + 4) {
                            before.push((p, dot as u32, [old[0], old[1], old[2], old[3]]));
                        }
                        b.data[at - 1] = v;
                    }
                };
                match (key, v) {
                    (Src::Reg(k), Src::One(v, _)) => {
                        let (k, v) = (&self.regs[k].v, clamped(v));
                        fl.cur.each(n, |i| write(k[i], v));
                    }
                    (Src::Reg(k), Src::Reg(v)) => {
                        let (k, v) = (&self.regs[k].v, &self.regs[v].v);
                        fl.cur.each(n, |i| write(k[i], clamped(v[i])));
                    }
                    (Src::One(..), _) => fl.cur.each(n, |i| write(self.at(key, i), clamped(self.at(v, i)))),
                }
                self.before = before;
            }
            MADE => {
                let Src::One(k, _) = key else { return Err("each turn writes a field of its own") };
                let m = id(t);
                let i = match self.made[m].fields.iter().position(|f| same(f.0, k)) {
                    Some(i) => i,
                    None => {
                        let mut g = self.spare.pop().unwrap_or_else(Reg::new);
                        g.hold(boxed(NIL, 0), 0);
                        self.made[m].fields.push((k, g));
                        self.made[m].fields.len() - 1
                    }
                };
                let all = fl.cur.n == self.made[m].owners;
                let g = &mut self.made[m].fields[i].1;
                match v {
                    Src::One(v, w) if all => g.hold(v, w),
                    Src::Reg(r) if all => g.copy(&self.regs[r], n),
                    Src::Reg(r) => g.mix(&self.regs[r], &fl.cur, n),
                    Src::One(v, kind) => g.lay(v, kind, &fl.cur, n),
                }
            }
            TABLE => {
                // a list of numbers of the game, each turn a place of its own: what stands there is a number already
                self.numbers(fl, key)?;
                self.numbers(fl, v)?;
                let (at, list) = (self.tabs[id(t)].at, self.tabs[id(t)].ptr);
                self.tabs[id(t)].list = None;
                self.tabs[id(t)].colour = None;
                if at == 0 {
                    return Err("a list it cannot write");
                }
                for i in 0..n {
                    if fl.cur.on[i] == 0 {
                        continue;
                    }
                    let k = index(self.at(key, i)).ok_or("a place in a list that is no whole number")?;
                    let (v, whole) = (self.at(v, i), self.whole_at(v, i));
                    let mut old = 0.0;
                    match unsafe { lua_swapnumber(list, k, v, whole as c_int, &mut old) } {
                        0 => return Err("a list that grows, or holds something else than numbers"),
                        was => self.lists.push((at, k, old, was == 2)),
                    }
                }
            }
            _ => return Err("it writes into something that is no table"),
        }
        Ok(())
    }

    // ---- functions

    /// The variable of outside with this number into a register.
    unsafe fn outside(&mut self, l: L, fl: &Flow, r: usize, ups: Ups, k: usize) -> Done<()> {
        let up = match ups {
            Ups::Outside(f) => Up::Outside(f, k),
            Ups::Made(c) => self.clos[c].ups[k],
        };
        match up {
            Up::Here(from) => {
                self.move_to(fl, r, from);
                Ok(())
            }
            Up::Outside(f, k) => {
                let (v, w) = unsafe { self.up(l, f, k)? };
                self.set_one(fl, r, v, w);
                Ok(())
            }
        }
    }

    unsafe fn up(&mut self, l: L, f: usize, k: usize) -> Done<(f64, Kind)> {
        if let Some(v) = self.funs[f].ups[k] {
            return Ok(v);
        }
        unsafe {
            if ffi::lua_getupvalue(l, self.funs[f].at, k as c_int + 1).is_null() {
                return Err("a variable it cannot find");
            }
            let v = self.take(l)?;
            self.funs[f].ups[k] = Some(v);
            Ok(v)
        }
    }

    /// Calls what lies at register `f` with `n` arguments after it. What it gives back lies in `rets` of this depth;
    /// how many there are.
    unsafe fn call(&mut self, l: L, fl: &Flow, f: usize, n: usize, want: usize, depth: usize) -> Done<usize> {
        let first = (0..self.len).find(|&i| fl.cur.on[i] != 0).unwrap_or(0);
        let v = self.regs[f].get(first);
        if self.regs[f].many && fl.cur.any(self.len, |i| self.regs[f].v[i].to_bits() != v.to_bits()) {
            return Err("each turn calls a function of its own");
        }
        let (code, ups) = match tag(v) {
            NATIVE => return unsafe { self.native(l, fl, self.natives[id(v)].1, f, n, want, depth) },
            FUNCTION => (self.funs[id(v)].code.clone(), Ups::Outside(id(v))),
            CLOSURE if self.clos[id(v)].over => return Err("a function that outlives its variables"),
            CLOSURE => (self.clos[id(v)].code.clone(), Ups::Made(id(v))),
            _ => return Err("it calls something that is no function"),
        };
        self.room(f + 1 + code.room);
        for k in n..code.params {
            self.regs[f + 1 + k].hold(boxed(NIL, 0), 0);
        }
        unsafe { self.run(l, &code, f + 1, ups, fl.cur.clone(), depth + 1) }
    }

    fn room(&mut self, n: usize) {
        while self.regs.len() < n + 4 {
            self.regs.push(Reg::new());
        }
    }

    /// Runs a function whose arguments lie from register `base` on, for some of the turns. How many values it gives
    /// back; they lie in `rets` of the depth above.
    unsafe fn run(&mut self, l: L, code: &Code, base: usize, ups: Ups, who: Mask, depth: usize) -> Done<usize> {
        let got = unsafe { self.steps(l, code, base, ups, who, depth) };
        if got.is_err() && self.line == 0 {
            self.line = code.lines.get(self.step).copied().unwrap_or(0);
        }
        got
    }

    unsafe fn steps(&mut self, l: L, code: &Code, base: usize, ups: Ups, who: Mask, depth: usize) -> Done<usize> {
        if depth > 24 {
            return Err("functions that call each other too deep");
        }
        let n = self.len;
        let give = (depth - 1) * 4;
        while self.rets.len() < give + 8 {
            self.rets.push(Reg::new());
        }
        let alive = who.n;
        let mut fl = Flow { code, base, cur: who, alive, wait: vec![], soonest: usize::MAX };
        let made = self.clos.len();
        let (mut gave, mut back) = (0, false);
        // (where the values of a call that gives any number of them end)
        let mut top = base;
        let mut pc = 0;
        macro_rules! k {
            ($i:expr) => {
                match code.k[$i] {
                    Konst::Number(v, w) => Src::One(v, w),
                    Konst::Other(v) => Src::One(v, 0),
                }
            };
        }
        macro_rules! go {
            ($to:expr) => {
                match fl.go($to) {
                    Some(at) => pc = at,
                    None => break,
                }
            };
        }
        // a jump stands behind each condition: those for whom it is as asked take it
        macro_rules! branch {
            ($cond:expr, $k:expr) => {{
                let jump = (pc as isize + 1 + sj(code.ins[pc])) as usize;
                let on = pc + 1;
                match $cond {
                    Cond::All(c) => go!(if c == $k { jump } else { on }),
                    Cond::Lanes => {
                        let (yes, no) = if $k { (jump, on) } else { (on, jump) };
                        match fl.split(&self.cond, n, yes, no) {
                            Some(at) => pc = at,
                            None => break,
                        }
                    }
                }
            }};
        }
        loop {
            if pc >= fl.soonest {
                go!(pc);
            }
            let Some(&i) = code.ins.get(pc) else { return Err("its code cannot be read") };
            self.step = pc;
            pc += 1;
            self.steps += 1;
            self.work += fl.cur.n as u64;
            if self.steps > STEPS || self.work > self.most {
                return Err("it does not come to an end");
            }
            if self.before.len().max(self.lists.len()) > KEEPS {
                return Err("more dots than it can bring back");
            }
            let a = base + ra(i);
            let what = op(i);
            match what {
                MOVE => self.move_to(&fl, a, base + rb(i)),
                LOADI => self.set_one(&fl, a, sbx(i) as f64, WHOLE),
                LOADF => self.set_one(&fl, a, sbx(i) as f64, FLOAT),
                LOADK | LOADKX => {
                    let at = if what == LOADK { bx(i) } else { pc += 1; (code.ins[pc - 1] >> 7) as usize };
                    if let Src::One(v, w) = k!(at) {
                        self.set_one(&fl, a, v, w);
                    }
                }
                LOADFALSE => self.set_one(&fl, a, truth(false), 0),
                LFALSESKIP => {
                    self.set_one(&fl, a, truth(false), 0);
                    go!(pc + 1);
                }
                LOADTRUE => self.set_one(&fl, a, truth(true), 0),
                LOADNIL => (0..=rb(i)).for_each(|k| self.set_one(&fl, a + k, boxed(NIL, 0), 0)),
                GETUPVAL => unsafe { self.outside(l, &fl, a, ups, rb(i))? },
                SETUPVAL => match ups {
                    Ups::Made(c) => match self.clos[c].ups[rb(i)] {
                        Up::Here(to) if to != a => {
                            let [d, s] = self.regs.get_disjoint_mut([to, a]).map_err(|_| "a variable it cannot find")?;
                            d.mix(s, &fl.cur, n);
                        }
                        _ => return Err("it changes a variable of outside"),
                    },
                    Ups::Outside(_) => return Err("it changes a variable of outside"),
                },
                GETTABUP => {
                    let up = match ups {
                        Ups::Outside(f) => Up::Outside(f, rb(i)),
                        Ups::Made(c) => self.clos[c].ups[rb(i)],
                    };
                    let t = match up {
                        Up::Here(r) => self.src(r),
                        Up::Outside(f, k) => {
                            let (v, w) = unsafe { self.up(l, f, k)? };
                            Src::One(v, w)
                        }
                    };
                    unsafe { self.get(l, &fl, a, t, k!(rc(i)))? }
                }
                GETTABLE => unsafe { self.get(l, &fl, a, self.src(base + rb(i)), self.src(base + rc(i)))? },
                GETI => unsafe { self.get(l, &fl, a, self.src(base + rb(i)), Src::One(rc(i) as f64, WHOLE))? },
                GETFIELD => unsafe { self.get(l, &fl, a, self.src(base + rb(i)), k!(rc(i)))? },
                SETTABLE | SETI | SETFIELD => {
                    let v = if kk(i) { k!(rc(i)) } else { self.src(base + rc(i)) };
                    let key = match what {
                        SETTABLE => self.src(base + rb(i)),
                        SETI => Src::One(rb(i) as f64, WHOLE),
                        _ => k!(rb(i)),
                    };
                    unsafe { self.set(&fl, self.src(a), key, v)? }
                }
                NEWTABLE => {
                    if self.made.len() > 4000 {
                        return Err("too many tables");
                    }
                    self.made.push(Made { owners: fl.cur.n, fields: vec![] });
                    self.set_one(&fl, a, boxed(MADE, self.made.len() - 1), 0);
                    pc += 1;
                }
                SELF => {
                    let key = if kk(i) { k!(rc(i)) } else { self.src(base + rc(i)) };
                    // (the object first: the function may come to lie where it was)
                    self.move_to(&fl, a + 1, base + rb(i));
                    unsafe { self.get(l, &fl, a, self.src(a + 1), key)? }
                }
                ADDI => {
                    self.arithmetic(&fl, 0, a, self.src(base + rb(i)), Src::One(sc(i), WHOLE))?;
                    pc += 1;
                }
                ADDK..=IDIVK => {
                    self.arithmetic(&fl, what - ADDK, a, self.src(base + rb(i)), k!(rc(i)))?;
                    pc += 1;
                }
                ADD..=IDIV => {
                    self.arithmetic(&fl, what - ADD, a, self.src(base + rb(i)), self.src(base + rc(i)))?;
                    pc += 1;
                }
                BANDK..=BXORK => {
                    self.bits(&fl, what - BANDK, a, self.src(base + rb(i)), k!(rc(i)))?;
                    pc += 1;
                }
                SHRI => {
                    self.bits(&fl, 4, a, self.src(base + rb(i)), Src::One(sc(i), WHOLE))?;
                    pc += 1;
                }
                SHLI => {
                    self.bits(&fl, 3, a, Src::One(sc(i), WHOLE), self.src(base + rb(i)))?;
                    pc += 1;
                }
                BAND..=SHR => {
                    self.bits(&fl, what - BAND, a, self.src(base + rb(i)), self.src(base + rc(i)))?;
                    pc += 1;
                }
                UNM => {
                    let s = self.src(base + rb(i));
                    match self.kind(s) {
                        WHOLE => self.one(&fl, a, s, WHOLE, false, |x| 0.0 - x)?,
                        kind => self.one(&fl, a, s, kind, false, |x| -x)?,
                    }
                }
                BNOT => self.bits(&fl, 2, a, self.src(base + rb(i)), Src::One(-1.0, WHOLE))?,
                NOT => match self.src(base + rb(i)) {
                    Src::One(v, _) => self.set_one(&fl, a, truth(!holds(v)), 0),
                    Src::Reg(r) => {
                        self.tmp[..n].iter_mut().zip(&self.regs[r].v[..n]).for_each(|(o, &v)| *o = truth(!holds(v)));
                        self.put(&fl, a, false, 0);
                    }
                },
                LEN => {
                    let Src::One(v, _) = self.src(base + rb(i)) else { return Err("the length of a different list for each") };
                    let size = match tag(v) {
                        DATA => unsafe { (&(*self.tabs[id(v)].bytes.ok_or("no bytes")?).data).len() },
                        TABLE => unsafe {
                            let at = self.tabs[id(v)].at;
                            if ffi::lua_getmetatable(l, at) != 0 {
                                ffi::lua_pop(l, 1);
                                return Err("the length of a list with a class");
                            }
                            ffi::lua_rawlen(l, at)
                        },
                        _ => return Err("the length of something that is no list"),
                    };
                    self.set_one(&fl, a, size as f64, WHOLE);
                }
                CLOSE => self.leave(made, a),
                JMP => go!((pc as isize + sj(i)) as usize),
                EQ | EQK | EQI => {
                    let b = match what {
                        EQ => self.src(base + rb(i)),
                        EQK => k!(rb(i)),
                        _ => Src::One(sb(i), WHOLE),
                    };
                    let c = self.test(self.src(a), b, same);
                    branch!(c, kk(i))
                }
                LT => {
                    let c = self.compare(&fl, self.src(a), self.src(base + rb(i)), |x, y| x < y)?;
                    branch!(c, kk(i))
                }
                LE => {
                    let c = self.compare(&fl, self.src(a), self.src(base + rb(i)), |x, y| x <= y)?;
                    branch!(c, kk(i))
                }
                LTI..=GEI => {
                    let (s, b) = (self.src(a), Src::One(sb(i), WHOLE));
                    let c = match what {
                        LTI => self.compare(&fl, s, b, |x, y| x < y)?,
                        LEI => self.compare(&fl, s, b, |x, y| x <= y)?,
                        GTI => self.compare(&fl, s, b, |x, y| x > y)?,
                        _ => self.compare(&fl, s, b, |x, y| x >= y)?,
                    };
                    branch!(c, kk(i))
                }
                TEST => {
                    let c = self.test(self.src(a), Src::One(0.0, WHOLE), |x, _| holds(x));
                    branch!(c, kk(i))
                }
                TESTSET => {
                    let from = base + rb(i);
                    let jump = (pc as isize + 1 + sj(code.ins[pc])) as usize;
                    match self.test(self.src(from), Src::One(0.0, WHOLE), |x, _| holds(x)) {
                        Cond::All(c) if c == kk(i) => {
                            self.move_to(&fl, a, from);
                            go!(jump)
                        }
                        Cond::All(_) => go!(pc + 1),
                        Cond::Lanes => {
                            if !kk(i) {
                                self.cond[..n].iter_mut().for_each(|c| *c ^= 1);
                            }
                            // those who jump take the value along, the others wait meanwhile
                            let m = fl.cur.part(&self.cond, n);
                            let rest = std::mem::replace(&mut fl.cur, m);
                            fl.park(pc + 1, &rest);
                            if fl.cur.n > 0 {
                                self.move_to(&fl, a, from);
                            }
                            go!(jump)
                        }
                    }
                }
                CALL | TAILCALL => {
                    // (a call counts for as much as sixteen steps, as it does in Lua: see `lvm.c`)
                    self.work += 16 * fl.cur.n as u64;
                    let args = if rb(i) > 0 { rb(i) - 1 } else { top - a - 1 };
                    let want = if what == CALL && rc(i) > 0 { rc(i) - 1 } else { usize::MAX };
                    let got = unsafe { self.call(l, &fl, a, args, want, depth)? };
                    let (got, there) = if got == IN_PLACE { (1, true) } else { (got, false) };
                    let many = if want == usize::MAX { got } else { want };
                    for k in there as usize..many {
                        if k < got {
                            let from = depth * 4 + k;
                            let (r, free) = (&mut self.regs[a + k], fl.free(a + k));
                            if free { std::mem::swap(r, &mut self.rets[from]) } else { r.mix(&self.rets[from], &fl.cur, n) }
                        } else {
                            self.set_one(&fl, a + k, boxed(NIL, 0), 0);
                        }
                    }
                    top = a + many;
                    if what == TAILCALL {
                        self.back(&mut fl, a, many, give, &mut gave, &mut back)?;
                        go!(pc);
                    }
                }
                RETURN | RETURN0 | RETURN1 => {
                    let many = match what {
                        RETURN0 => 0,
                        RETURN1 => 1,
                        _ if rb(i) > 0 => rb(i) - 1,
                        _ => top - a,
                    };
                    self.back(&mut fl, a, many, give, &mut gave, &mut back)?;
                    go!(pc);
                }
                FORPREP => {
                    let (from, to, by) = (self.src(a), self.src(a + 1), self.src(a + 2));
                    let Src::One(by, w) = by else { return Err("a loop whose steps differ") };
                    if by == 0.0 {
                        return Err("a loop that stands still");
                    }
                    let c = if by > 0.0 { self.compare(&fl, from, to, |x, y| x <= y)? } else { self.compare(&fl, from, to, |x, y| x >= y)? };
                    if w == FLOAT {
                        let g = &mut self.regs[a];
                        if fl.cur.n == n { g.kind = FLOAT } else { g.kinds(FLOAT, &[0; N], &fl.cur, n) }
                    }
                    self.move_to(&fl, a + 3, a);
                    match c {
                        Cond::All(true) => {}
                        Cond::All(false) => go!(pc + bx(i) + 1),
                        Cond::Lanes => match fl.split(&self.cond, n, pc, pc + bx(i) + 1) {
                            Some(at) => pc = at,
                            None => break,
                        },
                    }
                }
                FORLOOP => {
                    let Src::One(by, w) = self.src(a + 2) else { return Err("a loop whose steps differ") };
                    self.arithmetic(&fl, 0, a, self.src(a), Src::One(by, w))?;
                    let (at, to) = (self.src(a), self.src(a + 1));
                    let c = if by > 0.0 { self.compare(&fl, at, to, |x, y| x <= y)? } else { self.compare(&fl, at, to, |x, y| x >= y)? };
                    let again = pc - bx(i);
                    match c {
                        Cond::All(true) => {
                            self.move_to(&fl, a + 3, a);
                            go!(again)
                        }
                        Cond::All(false) => {}
                        Cond::Lanes => match fl.split(&self.cond, n, again, pc) {
                            // (those who go round again run now: they are at the earlier place)
                            Some(at) => {
                                pc = at;
                                if at == again {
                                    self.move_to(&fl, a + 3, a);
                                }
                            }
                            None => break,
                        },
                    }
                }
                TFORPREP => go!(pc + bx(i)),
                TFORCALL => {
                    for k in 0..3 {
                        self.move_to(&fl, a + 4 + k, a + k);
                    }
                    let got = unsafe { self.call(l, &fl, a + 4, 2, rc(i), depth)? };
                    if got == IN_PLACE {
                        return Err("a loop over something it does not know");
                    }
                    for k in 0..rc(i) {
                        if k < got {
                            let (r, free) = (&mut self.regs[a + 4 + k], fl.free(a + 4 + k));
                            let from = &mut self.rets[depth * 4 + k];
                            if free { std::mem::swap(r, from) } else { r.mix(from, &fl.cur, n) }
                        } else {
                            self.set_one(&fl, a + 4 + k, boxed(NIL, 0), 0);
                        }
                    }
                }
                TFORLOOP => {
                    let again = pc - bx(i);
                    match self.test(self.src(a + 4), Src::One(0.0, WHOLE), |x, _| tag(x) != NIL) {
                        Cond::All(true) => {
                            self.move_to(&fl, a + 2, a + 4);
                            go!(again)
                        }
                        Cond::All(false) => {}
                        Cond::Lanes => match fl.split(&self.cond, n, again, pc) {
                            Some(at) => {
                                pc = at;
                                if at == again {
                                    self.move_to(&fl, a + 2, a + 4);
                                }
                            }
                            None => break,
                        },
                    }
                }
                SETLIST => {
                    let many = if rb(i) > 0 { rb(i) } else { top - a - 1 };
                    let mut from = rc(i);
                    if kk(i) {
                        from += (code.ins[pc] >> 7) as usize * 256;
                        pc += 1;
                    }
                    for k in 1..=many {
                        unsafe { self.set(&fl, self.src(a), Src::One((from + k) as f64, WHOLE), self.src(a + k))? };
                    }
                }
                CLOSURE_OP => {
                    if self.clos.len() > 4000 {
                        return Err("too many functions");
                    }
                    let c = code.made[bx(i)].clone();
                    let from = |k: u8| match ups {
                        Ups::Outside(f) => Up::Outside(f, k as usize),
                        Ups::Made(m) => self.clos[m].ups[k as usize],
                    };
                    let own = c.ups.iter().map(|&(here, k)| if here { Up::Here(base + k as usize) } else { from(k) }).collect();
                    self.clos.push(Clo { code: c, ups: own, over: false });
                    self.set_one(&fl, a, boxed(CLOSURE, self.clos.len() - 1), 0);
                }
                _ => return Err("a step it does not know (a text put together, or `...`)"),
            }
        }
        self.leave(made, base);
        Ok(gave)
    }

    /// The registers from `r` on are used anew: what the functions made since `made` hold on to in them is gone.
    fn leave(&mut self, made: usize, r: usize) {
        for c in &mut self.clos[made..] {
            c.over |= c.ups.iter().any(|u| matches!(u, Up::Here(h) if *h >= r));
        }
    }

    /// Those who run now come back with `many` values from register `a` on.
    fn back(&mut self, fl: &mut Flow, a: usize, many: usize, give: usize, gave: &mut usize, some: &mut bool) -> Done<()> {
        if many > 4 {
            return Err("a function that gives back more than four values");
        }
        let n = self.len;
        for k in 0..many.max(*gave) {
            let to = &mut self.rets[give + k];
            if !*some {
                to.copy(&self.regs[a + k], n);
            } else {
                if k >= *gave {
                    to.hold(boxed(NIL, 0), 0);
                }
                if k < many {
                    to.mix(&self.regs[a + k], &fl.cur, n);
                } else {
                    let mut none = self.spare.pop().unwrap_or_else(Reg::new);
                    none.hold(boxed(NIL, 0), 0);
                    to.mix(&none, &fl.cur, n);
                    self.spare.push(none);
                }
            }
        }
        *gave = many.max(*gave);
        *some = true;
        fl.alive -= fl.cur.n;
        fl.cur.n = 0;
        Ok(())
    }

    /// A function that is not written in Lua, with its arguments after register `f`.
    unsafe fn native(&mut self, l: L, fl: &Flow, what: Nat, f: usize, args: usize, want: usize, depth: usize) -> Done<usize> {
        let n = self.len;
        let give = depth * 4;
        while self.rets.len() < give + 8 {
            self.rets.push(Reg::new());
        }
        let arg = |m: &Machine, k: usize| if k < args { m.src(f + 1 + k) } else { Src::One(boxed(NIL, 0), 0) };
        // (the outcome goes where the function lay, and from there to where those of all functions go)
        macro_rules! gives {
            ($e:expr) => {{
                $e?;
                Ok(IN_PLACE)
            }};
        }
        let a = arg(self, 0);
        let whole = self.whole(a);
        match what {
            Nat::Floor if whole => gives!(self.one(fl, f, a, WHOLE, false, |x| x)),
            Nat::Floor => gives!(self.rounded(fl, f, a, |x| x.floor() + 0.0)),
            Nat::Ceil => gives!(self.rounded(fl, f, a, |x| x.ceil() + 0.0)),
            Nat::Round => gives!(self.rounded(fl, f, a, |x| round(x) + 0.0)),
            Nat::Abs => gives!(self.one(fl, f, a, self.kind(a), false, |x| x.abs())),
            Nat::Sqrt => gives!(self.one(fl, f, a, FLOAT, false, |x| x.sqrt())),
            Nat::Sin => gives!(self.one(fl, f, a, FLOAT, true, maths::sin)),
            Nat::Cos => gives!(self.one(fl, f, a, FLOAT, true, maths::cos)),
            Nat::Tan => gives!(self.one(fl, f, a, FLOAT, true, maths::tan)),
            Nat::Asin => gives!(self.one(fl, f, a, FLOAT, true, maths::asin)),
            Nat::Acos => gives!(self.one(fl, f, a, FLOAT, true, maths::acos)),
            Nat::Exp => gives!(self.one(fl, f, a, FLOAT, true, maths::exp)),
            Nat::Log => gives!(self.one(fl, f, a, FLOAT, true, maths::log)),
            Nat::Fround => gives!(self.one(fl, f, a, FLOAT, false, single)),
            Nat::Int => gives!(self.one(fl, f, a, WHOLE, true, |x| js_i32(x) as f64)),
            Nat::Atan2 => gives!(self.pair(fl, f, a, arg(self, 1), FLOAT, maths::atan2)),
            Nat::Pow => gives!(self.pair(fl, f, a, arg(self, 1), FLOAT, maths::pow)),
            Nat::Hypot if args == 2 => gives!(self.pair(fl, f, a, arg(self, 1), FLOAT, |x, y| maths::hypot([x, y].into_iter()))),
            Nat::Shl => gives!(self.pair(fl, f, a, arg(self, 1), WHOLE, |x, y| js_i32(x).wrapping_shl(js_i32(y) as u32) as f64)),
            Nat::Shr => gives!(self.pair(fl, f, a, arg(self, 1), WHOLE, |x, y| (js_i32(x) as u32).wrapping_shr(js_i32(y) as u32) as f64)),
            Nat::Imul => gives!(self.pair(fl, f, a, arg(self, 1), WHOLE, |x, y| js_i32(x).wrapping_mul(js_i32(y)) as f64)),
            Nat::Fmod => {
                let b = arg(self, 1);
                let kind = kind_of(self.kind(a), self.kind(b));
                if self.zero(fl, a, b) {
                    return Err("a division by zero");
                }
                if kind == WHOLE {
                    self.two(fl, f, a, b, WHOLE, |x, y| x % y + 0.0)?;
                } else {
                    self.two(fl, f, a, b, kind, |x, y| x % y)?;
                }
                gives!(Ok::<(), &str>(()))
            }
            Nat::Min | Nat::Max if args > 0 => {
                self.numbers(fl, a)?;
                self.move_to(fl, f, f + 1);
                for k in 1..args {
                    let (a, b) = (self.src(f), arg(self, k));
                    let kind = self.kind(a) | self.kind(b);
                    self.numbers(fl, b)?;
                    match (kind, what) {
                        // (whole or not is what the one that was taken is)
                        (EACH, _) => {
                            for i in 0..self.len {
                                let (x, y) = (self.at(a, i), self.at(b, i));
                                self.tmp[i] = if if what == Nat::Min { y < x } else { x < y } { y } else { x };
                            }
                            self.each_of(fl, a, b, false)?;
                            self.put(fl, f, true, EACH);
                        }
                        (_, Nat::Min) => self.two_of(fl, f, a, b, kind, false, |x, y| if y < x { y } else { x })?,
                        _ => self.two_of(fl, f, a, b, kind, false, |x, y| if x < y { y } else { x })?,
                    }
                }
                gives!(Ok::<(), &str>(()))
            }
            Nat::Hash2d => {
                let (b, c) = (arg(self, 1), if args > 2 { arg(self, 2) } else { Src::One(0.0, WHOLE) });
                for s in [a, b, c] {
                    self.numbers(fl, s)?;
                }
                if let (Src::One(x, _), Src::One(y, _), Src::One(z, _)) = (a, b, c) {
                    self.set_one(fl, f, hash2d(js_i32(x), js_i32(y), js_i32(z)), FLOAT);
                } else {
                    for i in 0..n {
                        if fl.cur.on[i] != 0 {
                            self.tmp[i] = hash2d(js_i32(self.at(a, i)), js_i32(self.at(b, i)), js_i32(self.at(c, i)));
                        }
                    }
                    self.put(fl, f, true, FLOAT);
                }
                gives!(Ok::<(), &str>(()))
            }
            Nat::Px | Nat::BlendPx | Nat::AddPx => {
                let Src::One(s, _) = a else { return Err("each turn draws into a surface of its own") };
                let p = unsafe { self.picture(l, s)? };
                let (x, y, c, k) = (arg(self, 1), arg(self, 2), arg(self, 3), if args > 4 { arg(self, 4) } else { Src::One(0.5, FLOAT) });
                for s in [x, y, k] {
                    self.numbers(fl, s)?;
                }
                if what == Nat::BlendPx && args < 5 {
                    return Err(NOT_A_NUMBER);
                }
                let mut all = match c {
                    Src::One(v, _) if tag(v) == TABLE => Some(unsafe { self.colour(l, v, 0)? }),
                    _ => None,
                };
                // the most common: dots of one row, each in a colour that covers
                if let (Nat::Px, Src::One(y, _), Src::Reg(xs)) = (what, y, x) {
                    let mut last: (u64, Colour, Option<[u8; 4]>) = (u64::MAX, [0.0; 4], None);
                    let solid = |c: &Colour| (c[3] >= 255.0).then(|| [clamped(c[0]), clamped(c[1]), clamped(c[2]), 255]);
                    if let Some(c) = all {
                        last = (0, c, solid(&c));
                    }
                    for i in 0..n {
                        if fl.cur.on[i] == 0 {
                            continue;
                        }
                        if all.is_none() {
                            let v = self.at(c, i);
                            if tag(v) != TABLE || last.0 != v.to_bits() {
                                let c = unsafe { self.colour(l, v, i)? };
                                last = (v.to_bits(), c, solid(&c));
                            }
                        }
                        let b = unsafe { &mut *p };
                        let Some(at) = b.at(self.regs[xs].v[i], y) else { continue };
                        let Some(old) = b.data.get_mut(at..at + 4) else { continue };
                        self.before.push((p, at as u32, [old[0], old[1], old[2], old[3]]));
                        match last.2 {
                            Some(c) => old.copy_from_slice(&c),
                            None => b.lay(at, &last.1),
                        }
                    }
                    return Ok(0);
                }
                let mut last = (0, [0.0; 4]);
                for i in 0..n {
                    if fl.cur.on[i] == 0 {
                        continue;
                    }
                    let c = match &mut all {
                        Some(c) => *c,
                        None => {
                            let v = self.at(c, i);
                            if tag(v) != TABLE || last.0 != v.to_bits() {
                                last = (v.to_bits(), unsafe { self.colour(l, v, i)? });
                            }
                            last.1
                        }
                    };
                    let (x, y, k) = (self.at(x, i), self.at(y, i), self.at(k, i));
                    let b = unsafe { &mut *p };
                    let Some(at) = b.at(x, y) else { continue };
                    self.before.push((p, at as u32, [b.data[at], b.data[at + 1], b.data[at + 2], b.data[at + 3]]));
                    match what {
                        Nat::Px => b.lay(at, &c),
                        Nat::BlendPx => b.blend_px(x, y, &c, k),
                        _ => b.add_px(x, y, &c, k),
                    }
                }
                Ok(0)
            }
            Nat::Rect | Nat::RectBlend => {
                let Src::One(s, _) = a else { return Err("each turn draws into a surface of its own") };
                let p = unsafe { self.picture(l, s)? };
                let of: [Src; 4] = std::array::from_fn(|k| arg(self, k + 1));
                let (c, k) = (arg(self, 5), if what == Nat::RectBlend { arg(self, 6) } else { Src::One(1.0, WHOLE) });
                for s in of.into_iter().chain([k]) {
                    self.numbers(fl, s)?;
                }
                for i in 0..n {
                    if fl.cur.on[i] == 0 {
                        continue;
                    }
                    let c = unsafe { self.colour(l, self.at(c, i), i)? };
                    let [x, y, w, h] = of.map(|s| self.at(s, i));
                    let b = unsafe { &mut *p };
                    let edge = |v: f64, by: i32, most: i32| (round(v) + by as f64).clamp(0.0, most as f64) as usize;
                    let (ys, xs) = (edge(y, b.oy, b.h)..edge(y + h, b.oy, b.h), edge(x, b.ox, b.w)..edge(x + w, b.ox, b.w));
                    if self.before.len() + ys.len() * xs.len() > KEEPS {
                        return Err("more dots than it can bring back");
                    }
                    self.work += (ys.len() * xs.len()) as u64;
                    for y in ys {
                        for x in xs.clone() {
                            let at = (y * b.w as usize + x) * 4;
                            self.before.push((p, at as u32, [b.data[at], b.data[at + 1], b.data[at + 2], b.data[at + 3]]));
                        }
                    }
                    if what == Nat::Rect { b.rect(x, y, w, h, &c) } else { b.rect_blend(x, y, w, h, &c, self.at(k, i)) }
                    b.drawn = 0;
                }
                Ok(0)
            }
            Nat::Unpack if args == 1 && want <= 4 => {
                for k in 0..want {
                    unsafe { self.get(l, fl, f, a, Src::One(k as f64 + 1.0, WHOLE))? };
                    self.rets[give + k].copy(&self.regs[f], n);
                }
                Ok(want)
            }
            Nat::Ipairs => {
                let next = self.natives.iter().position(|n| n.1 == Nat::Next).unwrap_or(0);
                self.rets[give].hold(boxed(NATIVE, next), 0);
                self.rets[give + 1].copy(&self.regs[f + 1], n);
                self.rets[give + 2].hold(0.0, WHOLE);
                Ok(3)
            }
            Nat::Next => {
                self.two(fl, f + 2, arg(self, 1), Src::One(1.0, WHOLE), WHOLE, |x, y| x + y)?;
                unsafe { self.get(l, fl, f, a, self.src(f + 2))? };
                // (behind the last one there is no number either)
                match self.test(self.src(f), Src::One(0.0, WHOLE), |v, _| tag(v) == NIL) {
                    Cond::All(false) => self.rets[give].copy(&self.regs[f + 2], n),
                    Cond::All(true) => self.rets[give].hold(boxed(NIL, 0), 0),
                    Cond::Lanes => {
                        let to = &mut self.rets[give];
                        to.copy(&self.regs[f + 2], n);
                        to.spread();
                        to.nums = false;
                        to.v[..n].iter_mut().zip(&self.cond[..n]).for_each(|(v, &none)| *v = if none != 0 { boxed(NIL, 0) } else { *v });
                    }
                }
                self.rets[give + 1].copy(&self.regs[f], n);
                Ok(2)
            }
            _ => Err("a function it does not know"),
        }
    }

    /// Two numbers whose outcome is dear: worked out only where it is asked for.
    fn pair(&mut self, fl: &Flow, r: usize, a: Src, b: Src, kind: Kind, f: impl Fn(f64, f64) -> f64) -> Done<()> {
        if matches!((a, b), (Src::One(..), Src::One(..))) || fl.cur.n == self.len {
            return self.two(fl, r, a, b, kind, f);
        }
        self.numbers(fl, a)?;
        self.numbers(fl, b)?;
        for i in 0..self.len {
            if fl.cur.on[i] != 0 {
                self.tmp[i] = f(self.at(a, i), self.at(b, i));
            }
        }
        self.put(fl, r, true, kind);
        Ok(())
    }

    /// A whole number of one that may be none; Lua leaves what is too large, or no number at all, as it is.
    fn rounded(&mut self, fl: &Flow, r: usize, a: Src, f: impl Fn(f64) -> f64) -> Done<()> {
        self.one(fl, r, a, WHOLE, false, f)
    }

    // ---- one call

    unsafe fn all(&mut self, l: L, first: f64, many: usize, step: f64) -> Done<()> {
        unsafe {
            if index(first).is_none() || index(step).is_none() {
                return Err("a loop between the whole numbers");
            }
            ffi::lua_pushvalue(l, 3);
            let code = self.code(l)?;
            if code.failed.get() >= TRIES {
                return Err(AGAIN);
            }
            let got = self.turns(l, &code, first, many, step);
            if got.is_err() {
                code.failed.set(code.failed.get() + 1);
            }
            got
        }
    }

    unsafe fn turns(&mut self, l: L, code: &Rc<Code>, first: f64, many: usize, step: f64) -> Done<()> {
        self.room(code.room);
        let top = unsafe { ffi::lua_gettop(l) };
        self.funs.push(Fun { at: top, ptr: unsafe { ffi::lua_topointer(l, -1) }, code: code.clone(), ups: vec![None; code.ups.len()] });
        let mut done = 0;
        while done < many {
            (self.len, self.steps) = ((many - done).min(N), 0);
            let g = &mut self.regs[0];
            (g.many, g.nums, g.kind) = (true, true, WHOLE);
            g.v[..self.len].iter_mut().enumerate().for_each(|(i, v)| *v = first + (done + i) as f64 * step);
            for k in 1..code.params {
                self.regs[k].hold(boxed(NIL, 0), 0);
            }
            let mut who = Mask { on: [0; N], n: self.len };
            who.on[..self.len].fill(1);
            unsafe { self.run(l, code, 0, Ups::Outside(0), who, 1)? };
            self.tidy();
            done += N;
            if self.tabs.len() > TABLES / 4 && self.lists.is_empty() {
                // (a list of tables, one for each turn: those that are done with need no more room)
                self.funs.truncate(1);
                self.funs[0].ups.fill(None);
                self.tabs.clear();
                self.tab_at.clear();
                unsafe { ffi::lua_settop(l, top) };
            }
        }
        Ok(())
    }

    /// Lets go of all a call has met. (One that Lua broke off, its memory full, leaves it to the next.)
    unsafe fn leave_all(&mut self, l: L) {
        self.before.clear();
        self.before.shrink_to(1 << 18);
        self.lists.clear();
        self.tabs.clear();
        self.tab_at.clear();
        self.funs.clear();
        self.tidy();
        for p in self.held.drain(..) {
            unsafe {
                ffi::lua_pushnil(l);
                ffi::lua_rawsetp(l, KEPT, p);
            }
        }
    }

    fn tidy(&mut self) {
        for m in self.made.drain(..) {
            self.spare.extend(m.fields.into_iter().map(|f| f.1));
        }
        self.spare.truncate(256);
        self.clos.clear();
    }
}

thread_local! {
    /// Why functions were left to Lua, for whoever measures (`left_to_lua`).
    static WHY: RefCell<Vec<String>> = const { RefCell::new(vec![]) };
    static OFF: Cell<bool> = const { Cell::new(false) };
}

/// What `pixelcore.all` left to a plain loop since this was last asked, and why.
pub fn left_to_lua() -> Vec<String> {
    WHY.with(|w| std::mem::take(&mut *w.borrow_mut()))
}

/// Lets `pixelcore.all` always be a plain loop: what it does side by side has to come out the same.
pub fn one_by_one(on: bool) {
    OFF.with(|o| o.set(on));
}

/// `all(first, last, f, step)`: whether it is done. If not, nothing has changed, and a loop has to do it.
unsafe extern "C-unwind" fn all(l: L) -> c_int {
    unsafe {
        ffi::lua_settop(l, 4);
        ffi::luaL_checkstack(l, ROOM, std::ptr::null());
        let (first, last, step) = (num(l, 1), num(l, 2), opt(l, 4, 1.0));
        ffi::luaL_checktype(l, 3, ffi::LUA_TFUNCTION);
        let m = ffi::lua_touserdata(l, ffi::lua_upvalueindex(1)) as *mut Option<Box<Machine>>;
        // (how many turns; a step of 0 is the loop's own mistake to report)
        let many = if step == 0.0 { 0.0 } else { ((last - first) / step).floor() + 1.0 };
        let mut done = step != 0.0 && many < 1.0;
        if let Some(m) = (*m).as_mut().filter(|_| (FEW..1e7).contains(&many) && !OFF.with(|o| o.get())) {
            m.leave_all(l);
            m.line = 0;
            // (sixteen steps of one turn are one of the budget)
            (m.work, m.most) = (0, (lua_getbudget(l).max(0) as u64).saturating_mul(16));
            let got = m.all(l, first, many as usize, step);
            debug_assert!(m.before.iter().all(|b| (*b.0).magic == MAGIC), "a surface is gone while it is drawn on");
            if let Err(why) = &got {
                for (b, at, old) in m.before.drain(..).rev() {
                    (&mut (*b).data)[at as usize..at as usize + 4].copy_from_slice(&old);
                }
                for (at, k, v, whole) in m.lists.drain(..).rev() {
                    if whole { ffi::lua_pushinteger(l, v as ffi::lua_Integer) } else { ffi::lua_pushnumber(l, v) }
                    ffi::lua_rawseti(l, at, k);
                }
                WHY.with(|w| {
                    let mut w = w.borrow_mut();
                    if w.len() < 400 && *why != AGAIN {
                        let mut at: ffi::lua_Debug = std::mem::zeroed();
                        ffi::lua_pushvalue(l, 3);
                        ffi::lua_getinfo(l, c">S".as_ptr(), &mut at);
                        let file = std::ffi::CStr::from_ptr(at.short_src.as_ptr()).to_string_lossy();
                        w.push(format!("{file}:{}: {why}", if m.line > 0 { m.line as c_int } else { at.linedefined }));
                    }
                });
            } else {
                // (what a loop of so many turns would have taken of the budget)
                lua_setbudget(l, (lua_getbudget(l) - many as ffi::lua_Integer - (m.work >> 4) as ffi::lua_Integer).max(0));
            }
            m.leave_all(l);
            done = got.is_ok();
        }
        ffi::lua_settop(l, 0);
        ffi::lua_pushboolean(l, done as c_int);
    }
    1
}

unsafe extern "C-unwind" fn drop_machine(l: L) -> c_int {
    unsafe {
        let m = ffi::lua_touserdata(l, 1) as *mut Option<Box<Machine>>;
        drop((*m).take());
    }
    0
}

/// Puts the function on Lua's stack.
///
/// # Safety
/// Called with Lua's stack in order and the table of the library's own functions at `own`, that of a surface's at
/// `surface`.
pub(super) unsafe fn push(l: L, own: c_int, surface: c_int) {
    let mut natives = vec![(0, Nat::Unknown)];
    let mut of = |table: c_int, names: &[(&std::ffi::CStr, Nat)]| unsafe {
        for (name, nat) in names {
            ffi::lua_pushstring(l, name.as_ptr());
            ffi::lua_rawget(l, table);
            if let Some(f) = ffi::lua_tocfunction(l, -1) {
                natives.push((f as usize, *nat));
            }
            ffi::lua_pop(l, 1);
        }
    };
    unsafe {
        of(own, &[
            (c"sin", Nat::Sin),
            (c"cos", Nat::Cos),
            (c"tan", Nat::Tan),
            (c"asin", Nat::Asin),
            (c"acos", Nat::Acos),
            (c"atan2", Nat::Atan2),
            (c"exp", Nat::Exp),
            (c"log", Nat::Log),
            (c"pow", Nat::Pow),
            (c"hypot", Nat::Hypot),
            (c"round", Nat::Round),
            (c"int", Nat::Int),
            (c"shl", Nat::Shl),
            (c"shr", Nat::Shr),
            (c"imul", Nat::Imul),
            (c"fround", Nat::Fround),
            (c"hash2d", Nat::Hash2d),
        ]);
        of(surface, &[(c"px", Nat::Px), (c"blendPx", Nat::BlendPx), (c"addPx", Nat::AddPx), (c"rect", Nat::Rect), (c"rectBlend", Nat::RectBlend)]);
        for (lib, names) in [
            (c"math", &[(c"floor", Nat::Floor), (c"ceil", Nat::Ceil), (c"abs", Nat::Abs), (c"sqrt", Nat::Sqrt), (c"fmod", Nat::Fmod), (c"min", Nat::Min), (c"max", Nat::Max)][..]),
            (c"table", &[(c"unpack", Nat::Unpack)][..]),
            (c"_G", &[(c"ipairs", Nat::Ipairs)][..]),
        ] {
            if ffi::lua_getglobal(l, lib.as_ptr()) == ffi::LUA_TTABLE {
                of(ffi::lua_gettop(l), names);
            }
            ffi::lua_pop(l, 1);
        }
        natives.push((usize::MAX, Nat::Next));
        let machine = Machine {
            codes: Default::default(),
            texts: Default::default(),
            kept: INDEX,
            natives,
            regs: vec![],
            rets: vec![],
            spare: vec![],
            tmp: Box::new([0.0; N]),
            tmp_w: Box::new([0; N]),
            cond: Box::new([0; N]),
            len: 0,
            steps: 0,
            work: 0,
            most: 0,
            step: 0,
            line: 0,
            tabs: vec![],
            tab_at: Default::default(),
            funs: vec![],
            made: vec![],
            clos: vec![],
            before: vec![],
            lists: vec![],
            held: vec![],
        };
        let p = ffi::lua_newuserdatauv(l, size_of::<Option<Box<Machine>>>(), 0) as *mut Option<Box<Machine>>;
        std::ptr::write(p, Some(Box::new(machine)));
        ffi::lua_createtable(l, 0, 1);
        ffi::lua_pushcfunction(l, drop_machine);
        ffi::lua_setfield(l, -2, c"__gc".as_ptr());
        ffi::lua_setmetatable(l, -2);
        ffi::lua_createtable(l, 64, 0);
        ffi::lua_pushstring(l, c"__index".as_ptr());
        ffi::lua_rawseti(l, -2, INDEX as ffi::lua_Integer);
        ffi::lua_pushcclosure(l, all, 2);
    }
}
