// The book of examples, first half: cuts a pixel game's art.ts into examples and takes each one's picture from the
// original. No model, nothing random: the same checkout gives the same files.
//
//   ORIGINALS=<checkout of the games> node --experimental-transform-types --no-warnings \
//     --import ./tools/book/register.mjs tools/book/book.mjs <slug> [--out <dir>] [--cuts <dir>] [--seconds 40] [--scaffold]
//
// (tools/book/book.sh does this for one game or several.) For the game px-<slug> it
//   1. reads art.ts: its drawing functions (a parameter typed PixelSurface), its sprites (lists of text rows), its
//      palettes, and what each needs of the rest;
//   2. runs the real game without a browser, first its cover script (staged play), then a seeded autopilot, and
//      records every call the game itself makes of a drawing function of art.ts, and every sprite it draws;
//   3. picks one recorded call for each function, replays it alone with the original TypeScript on an empty
//      surface, and writes the picture (cut to what was drawn), the arguments and what the function needs;
//   4. lays the frames of each sprite in a strip, drawn by the original surface.sprite;
//   5. writes a cut of the source for whoever ports the example to Lua.
// It writes under --out (the book's folder in this repository) and --cuts only, never into the checkout.
import { mkdirSync, readFileSync, writeFileSync, existsSync, readdirSync, unlinkSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { declarations, palettes, paletteKeys, rowsOf, charMap, closure, trimmed } from './scan.mjs';
import { encodePng } from './png.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2);
const flag = (name, or) => { const i = argv.indexOf(name); if (i < 0) return or; const v = argv[i + 1]; argv.splice(i, 2); return v; };
const has = (name) => { const i = argv.indexOf(name); if (i < 0) return false; argv.splice(i, 1); return true; };
const OUT = flag('--out', join(HERE, '../../crates/pxs-book/book'));
const CUTS = flag('--cuts', join(HERE, 'cuts'));
const SECONDS_ARG = flag('--seconds', null);
const SCAFFOLD = has('--scaffold');
const [slug] = argv;
if (!slug) { console.error('usage: book.mjs <slug> [--out dir] [--cuts dir] [--seconds n] [--scaffold]'); process.exit(2); }
if (!process.env.ORIGINALS) { console.error('ORIGINALS is not set: the checkout of the games'); process.exit(2); }
const CHECKOUT = process.env.ORIGINALS.replace(/\/+$/, '');
const ROOT = `${CHECKOUT}/packages`;
const ART = `packages/px-${slug}/art.ts`;

// Ten games whose sprites were not drawn in their code but compiled from models: there is nothing of them to show here.
const NEVER = ['skyport-airport', 'neon-ward-courier', 'gulch-express', 'kindergarten-pickup', 'castle-siege', 'station-under-fire', 'cannon-cove', 'emberdeep-dungeon', 'frostpeak-run', 'rollercoaster-park'];
if (NEVER.includes(slug)) { console.error(`${slug} is one of the ten games whose sprites are no code: it does not go into the book.`); process.exit(2); }

const cfgPath = join(HERE, 'games', `${slug}.json`);
const choice = existsSync(cfgPath) ? JSON.parse(readFileSync(cfgPath, 'utf8')) : {};
const SECONDS = Number(SECONDS_ARG ?? choice.seconds ?? 40);
const BACKGROUND = (choice.background ?? '#1d2233').toLowerCase();

const listed = JSON.parse(readFileSync(`${CHECKOUT}/site/data/pixelart.json`, 'utf8')).games.find((g) => g.slug === slug);
if (!listed) { console.error(`${slug} is not in site/data/pixelart.json`); process.exit(2); }
const GAME = { slug, title: listed.title, url: `https://pixelart.studio/games/${slug}` };

const artSrc = readFileSync(`${CHECKOUT}/${ART}`, 'utf8');
const decls = declarations(artSrc);
const byName = new Map(decls.filter((d) => d.name).map((d) => [d.name, d]));
const pals = palettes(decls);

// ---- a browser, as far as a game needs one to start

const noop = () => {};
const store = new Map();
globalThis.window = globalThis;
globalThis.localStorage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, String(v)), removeItem: (k) => store.delete(k) };
globalThis.addEventListener = noop; globalThis.removeEventListener = noop;
globalThis.matchMedia = () => ({ matches: false, addEventListener: noop, removeEventListener: noop });
const waiting = { waiting: 0, fetched: 0 };
const { install } = await import('./browser.mjs');
const canvas = install(`${ROOT}/px-${slug}/public`, waiting);
const node = (tag) => Object.assign(tag === 'canvas' ? canvas() : { getContext: () => null, style: {} }, { classList: { add: noop, remove: noop, toggle: noop }, appendChild: noop, append: noop, remove: noop, setAttribute: noop, addEventListener: noop, removeEventListener: noop, querySelector: () => null });
globalThis.document = { createElement: node, addEventListener: noop, removeEventListener: noop, body: node() };
// a seeded clock and dice, so a run is the same every time
let seed = 0; for (const ch of slug) seed = (seed * 31 + ch.charCodeAt(0)) >>> 0;
let dice = seed || 1;
const rnd = () => { dice ^= dice << 13; dice >>>= 0; dice ^= dice >>> 17; dice ^= dice << 5; dice >>>= 0; return dice / 4294967296; };
Math.random = rnd;
let clock = 1_700_000_000_000;
Date.now = () => clock; globalThis.performance = { now: () => clock - 1_700_000_000_000 };
const audio = new Proxy(function () {}, { get: (_t, k) => (k === 'then' ? undefined : audio), apply: () => audio, set: () => true });

// ---- the recorder

const { PixelSurface } = await import(`${ROOT}/pixel-core/src/surface.ts`);

const book = {
  depth: 0,            // how many functions of art.ts are running inside each other
  recording: false,
  fns: new Map(),      // name -> {orig, calls: Map(key -> {args, n, first}), direct, inner, callers: Set}
  sprites: new Map(),  // rows constant -> {palettes: Map(name -> n), opts: first options seen, n}
  consts: {},
  constName: new Map(),
  colourName: new Map(),
  stack: [],
  draws: 0,
  wrap(name, fn) {
    const rec = { orig: fn, calls: new Map(), direct: 0, inner: 0, callers: new Set(), odd: new Set() };
    book.fns.set(name, rec);
    return function (...args) {
      if (book.recording) {
        if (book.depth === 0) {
          rec.direct++;
          const odd = new Set();
          const said = args.map((a, i) => tell(a, byName.get(name)?.params?.[i]?.type ?? '', odd, 0));
          odd.forEach((o) => rec.odd.add(o));
          const key = JSON.stringify(said);
          const seen = rec.calls.get(key);
          if (seen) seen.n++;
          else if (rec.calls.size < 4000) rec.calls.set(key, { args: said, n: 1, first: book.draws, odd: odd.size > 0 });
        } else {
          rec.inner++;
          rec.callers.add(book.stack[book.stack.length - 1]);
        }
      }
      book.depth++; book.stack.push(name);
      try { return fn.apply(this, args); } finally { book.depth--; book.stack.pop(); }
    };
  },
  consts(all) {
    book.consts = all;
    for (const [name, v] of Object.entries(all)) {
      if (v && typeof v === 'object') book.constName.set(v, name);
    }
    // the colours of the palettes, and of what is made of them, by the object they are
    for (const name of pals.keys()) {
      for (const [key, rgba] of Object.entries(all[name] ?? {})) if (Array.isArray(rgba) && !book.colourName.has(rgba)) book.colourName.set(rgba, `${name}.${key}`);
    }
  },
};
globalThis.__book = book;

const isRgba = (v) => Array.isArray(v) && v.length === 4 && v.every((n) => Number.isInteger(n) && n >= 0 && n <= 255);
const hexOf = (c) => '#' + [c[0], c[1], c[2]].map((n) => n.toString(16).padStart(2, '0')).join('') + (c[3] < 255 ? c[3].toString(16).padStart(2, '0') : '');

/** An argument as the fixture keeps it: numbers, words, lists and tables; a colour as {$color, name}; the surface as
 *  {$surface}. What cannot be kept is named in `odd`. */
function tell(v, type, odd, depth, key = '') {
  if (v instanceof PixelSurface) return { $surface: true };
  if (v === undefined || v === null) return null;
  if (typeof v === 'number') { if (!Number.isFinite(v)) { odd.add('a number that is not finite'); return null; } return v; }
  if (typeof v === 'string' || typeof v === 'boolean') return v;
  if (typeof v === 'function') { odd.add('a function'); return null; }
  if (depth > 8) { odd.add('nested deeper than 8'); return null; }
  if (Array.isArray(v)) {
    const named = book.colourName.get(v);
    if (named) return { $color: hexOf(v), name: named };
    if (isRgba(v) && (/\bRGBA\b/.test(type) && !/RGBA\s*\[\]|RGBA\[\]|readonly RGBA\[\]/.test(type) || /colou?r|tint|fill|rim|glow|outline|flash|shade|light|dark|stroke|ink/i.test(key))) return { $color: hexOf(v) };
    const inner = /RGBA/.test(type) ? 'RGBA' : '';
    return v.map((x) => tell(x, inner, odd, depth + 1, key));
  }
  if (ArrayBuffer.isView(v) || v instanceof Map || v instanceof Set) { odd.add(v.constructor.name); return null; }
  if (typeof v === 'object') {
    const out = {};
    for (const k of Object.keys(v)) {
      if (typeof v[k] === 'function') continue;
      out[k] = tell(v[k], '', odd, depth + 1, k);
    }
    return out;
  }
  odd.add(typeof v);
  return null;
}

/** The argument again, for a replay: the surface in its place, a palette's colour as the palette's own object. */
function revive(v, surface) {
  if (v === null) return undefined;
  if (Array.isArray(v)) return v.map((x) => revive(x, surface));
  if (typeof v === 'object') {
    if (v.$surface) return surface;
    if (v.$color) {
      if (v.name) { const [p, k] = v.name.split('.'); const own = book.consts[p]?.[k]; if (own) return own; }
      const h = v.$color.slice(1);
      return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16), h.length === 8 ? parseInt(h.slice(6, 8), 16) : 255];
    }
    const out = {};
    for (const k of Object.keys(v)) { const r = revive(v[k], surface); if (r !== undefined) out[k] = r; }
    return out;
  }
  return v;
}

// what the surface is asked for, counted while an example is replayed: its outermost calls only (a frame is four
// rects, a line many pixels), and where a call cannot be said exactly in the engine's Lua
const PRIMS = ['clear', 'px', 'blendPx', 'addPx', 'rect', 'rectBlend', 'frame', 'panel', 'ditherGradV', 'ditherRect', 'line', 'circle', 'glow', 'ring', 'sprite', 'drawText', 'drawTiny'];
const count = { on: false, depth: 0, uses: {}, notes: {} };
const whole = (n) => Number.isInteger(n);
const note = (k) => { count.notes[k] = (count.notes[k] ?? 0) + 1; };
const NOTES = {
  px: (a) => { if (!whole(a[0]) || !whole(a[1])) note('px at a fraction (the surface rounds, gfx.pixel floors)'); if (a[2] && a[2][3] < 255) note('px in a colour with alpha'); },
  blendPx: (a) => { note("blendPx (alpha as a fraction: gfx.pixel's fourth argument)"); if (!whole(a[0]) || !whole(a[1])) note('blendPx at a fraction'); },
  addPx: (a) => { note('addPx (strength as a fraction: gfx.pixel\'s fourth argument under gfx.blend("add"))'); if (!whole(a[0]) || !whole(a[1])) note('addPx at a fraction'); },
  rect: (a) => { if (!a.slice(0, 4).every(whole)) note('rect at a fraction (the surface rounds x and x + w, gfx.rect floors x and w)'); },
  rectBlend: (a) => { if (!a.slice(0, 4).every(whole)) note('rectBlend at a fraction'); },
  frame: (a) => { if (!a.slice(0, 4).every(whole)) note('frame at a fraction'); },
  panel: (a) => { if (!a.slice(0, 4).every(whole)) note('panel at a fraction'); },
  ditherGradV: (a) => { if (!a.slice(0, 4).every(whole)) note('ditherGradV at a fraction'); },
  ditherRect: (a) => { if (!a.slice(0, 4).every(whole)) note('ditherRect at a fraction'); },
  line: (a) => { if (!a.slice(0, 4).every(whole)) note('line between fractions (the surface rounds, gfx.line floors)'); },
  circle: (a) => { if (!whole(a[0]) || !whole(a[1])) note('circle round a fraction (gfx.circle keeps the fraction too: the centre goes on unrounded)'); },
  glow: (a) => { if (!whole(a[0]) || !whole(a[1])) note('glow round a fraction (gfx.glow keeps the fraction too: the centre goes on unrounded)'); },
  ring: (a) => { if (!whole(a[0]) || !whole(a[1])) note('ring round a fraction (gfx.ring keeps the fraction too: the centre goes on unrounded)'); },
  sprite: (a) => {
    const o = a[4] ?? {};
    if (!whole(a[2]) || !whole(a[3])) note('sprite at a fraction (the surface rounds, gfx.draw floors)');
    if (o.alpha !== undefined && o.alpha < 1) note('sprite with alpha');
    if (o.outline && Math.round(o.scale ?? 1) > 1) note('sprite with an outline at scale > 1 (the surface scales the outline, the engine keeps it 1 px)');
    if (a[0].some((r) => r.length !== a[0][0].length)) note('sprite with rows of different lengths');
  },
};
for (const name of PRIMS) {
  const orig = PixelSurface.prototype[name];
  PixelSurface.prototype[name] = function (...args) {
    if (name === 'sprite' && book.recording && book.depth === 0) seeSprite(args);
    if (count.on && count.depth === 0) { count.uses[name] = (count.uses[name] ?? 0) + 1; NOTES[name]?.(args); }
    count.depth++;
    try { return orig.apply(this, args); } finally { count.depth--; }
  };
}

function seeSprite([rows, palette, , , opts]) {
  const name = book.constName.get(rows);
  if (!name) return;
  let rec = book.sprites.get(name);
  if (!rec) book.sprites.set(name, (rec = { palettes: new Map(), outlines: new Map(), n: 0 }));
  rec.n++;
  const pal = book.constName.get(palette);
  if (pal) rec.palettes.set(pal, (rec.palettes.get(pal) ?? 0) + 1);
  else if (!rec.own) rec.own = palette;   // (a palette the game builds for itself, outside art.ts)
  if (opts && opts.outline) { const k = hexOf(opts.outline); const o = rec.outlines.get(k) ?? { colour: opts.outline, n: 0 }; o.n++; rec.outlines.set(k, o); }
}

// ---- the real game, run without a browser

const W = 384, H = 216;
const played = { cover: null, steps: 0, errors: [] };

// 1. the cover script: play staged by the game's own authors, so what the game is about happens
try {
  const cover = await import(`${ROOT}/px-${slug}/cover.ts`);
  if (typeof cover.renderCover === 'function') {
    book.recording = true;
    const bundle = cover.renderCover();
    book.recording = false;
    played.cover = (bundle?.frames?.length ?? 0) + 1;
    book.draws += played.cover;
  }
} catch (e) { book.recording = false; played.errors.push(`cover: ${String(e).slice(0, 160)}`); }

// 2. the game as the site mounts it, driven by a seeded autopilot: it wanders, presses the two actions in bursts and
//    drags the pointer on a slow curve
const mod = await import(`${ROOT}/px-${slug}/mount.ts`);
(mod.mount ?? mod.default)(node(), { lang: 'en' });
for (let i = 0, idle = 0; i < 1500 && idle < 25; i++) { const before = waiting.fetched; await new Promise((r) => setTimeout(r, 20)); idle = (!waiting.waiting && waiting.fetched === before) ? idle + 1 : 0; }
const cfg = globalThis.__pxcfg;
if (!cfg) { console.error('the game gave no config to its shell'); process.exit(2); }
if ((cfg.width ?? W) !== W || (cfg.height ?? H) !== H) { console.error(`the game is ${cfg.width} x ${cfg.height}, the book takes 384 x 216`); process.exit(2); }
{
  const surface = new PixelSurface(W, H);
  const DIRS = [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1], [1, 1], [1, -1], [-1, 1], [-1, -1], [1, 0], [-1, 0], [0, -1]];
  let dir = [0, 0], dirLeft = 0, aLeft = 0, aGap = 20, bGap = 90, bLeft = 0, pDown = false, pLeft = 30;
  let prevA = false, prevB = false, prevP = false, prevKeys = new Set(), prev = null, still = 0;
  const STEP = 1 / 60, steps = Math.round(SECONDS * 60);
  for (let i = 0; i < steps; i++) {
    clock += 1000 / 60;
    if (dirLeft-- <= 0) { dir = DIRS[Math.floor(rnd() * DIRS.length)]; dirLeft = 12 + Math.floor(rnd() * 40); }
    if (aLeft > 0) aLeft--; else if (aGap-- <= 0) { aLeft = 2 + Math.floor(rnd() * 14); aGap = 8 + Math.floor(rnd() * 40); }
    if (bLeft > 0) bLeft--; else if (bGap-- <= 0) { bLeft = 2 + Math.floor(rnd() * 8); bGap = 50 + Math.floor(rnd() * 120); }
    if (pLeft-- <= 0) { pDown = !pDown; pLeft = pDown ? 6 + Math.floor(rnd() * 40) : 10 + Math.floor(rnd() * 50); }
    const a = aLeft > 0, b = bLeft > 0, t = i / 60;
    const px = W / 2 + Math.sin(t * 1.3 + seed) * W * 0.38 + Math.sin(t * 3.1) * 18, py = H / 2 + Math.cos(t * 0.9 + seed * 2) * H * 0.34 + Math.cos(t * 2.3) * 12;
    const keys = new Set();
    if (dir[0] < 0) keys.add('ArrowLeft'); if (dir[0] > 0) keys.add('ArrowRight');
    if (dir[1] < 0) keys.add('ArrowUp'); if (dir[1] > 0) keys.add('ArrowDown');
    if (a) { keys.add('Space'); keys.add('KeyZ'); keys.add('Enter'); }
    if (b) { keys.add('ShiftLeft'); keys.add('KeyX'); }
    const pressed = new Set([...keys].filter((k) => !prevKeys.has(k))), released = new Set([...prevKeys].filter((k) => !keys.has(k)));
    const input = { held: keys, pressed, released,
      pointer: { x: px, y: py, inside: true, down: pDown, justPressed: pDown && !prevP, justReleased: !pDown && prevP, rightPressed: b && !prevB },
      left: dir[0] < 0, right: dir[0] > 0, up: dir[1] < 0, down: dir[1] > 0, a, aPressed: a && !prevA, b, bPressed: b && !prevB };
    prevA = a; prevB = b; prevP = pDown; prevKeys = keys;
    try { cfg.onStep(STEP, input, audio); } catch (e) { played.errors.push(`step ${i}: ${String(e).slice(0, 160)}`); break; }
    played.steps++;
    if (i % 3 === 2) {
      book.recording = true;
      try { cfg.onDraw(surface, 'en'); } catch (e) { book.recording = false; played.errors.push(`draw ${i}: ${String(e).slice(0, 160)}`); break; }
      book.recording = false;
      book.draws++;
      const d = surface.data;
      let changed = 0;
      if (prev) for (let p = 0; p < d.length; p += 4) if (d[p] !== prev[p] || d[p + 1] !== prev[p + 1] || d[p + 2] !== prev[p + 2]) changed++;
      still = prev && changed / (d.length / 4) < 0.0005 ? still + 1 : 0;
      if (still > 50 && cfg.onRestart) { cfg.onRestart(); still = 0; }   // nothing moves for 2.5 s: start again
      prev = Uint8ClampedArray.from(d);
    }
  }
}

// ---- which declarations become examples

const bg = (() => { const h = BACKGROUND.slice(1); return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16), 255]; })();
const kebab = (s) => s.replace(/([a-z0-9])([A-Z])/g, '$1-$2').replace(/_/g, '-').toLowerCase();
const fnName = (f) => choice.names?.[f] ?? kebab(f.replace(/^(draw|render|paint)(?=[A-Z])/, ''));

/** Plays calls of an original function on a fresh surface: empty (see-through) or filled with the background. */
function replay(fn, calls, filled, counted = false) {
  const s = new PixelSurface(W, H);
  if (filled) s.clear(bg);
  count.on = counted;
  try { for (const args of calls) fn.apply(null, revive(args, s)); } finally { count.on = false; }
  return s;
}

/** What a replay drew: the box of the pixels it touched, how many, how many colours, whether it reaches the edge. */
function drawn(fn, calls) {
  const empty = replay(fn, calls, false);
  let x0 = W, y0 = H, x1 = -1, y1 = -1, n = 0;
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    if (empty.data[(y * W + x) * 4 + 3] === 0) continue;
    n++;
    if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y;
  }
  if (n === 0) return null;
  const full = replay(fn, calls, true);
  const colours = new Set();
  for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) { const i = (y * W + x) * 4; colours.add((full.data[i] << 16) | (full.data[i + 1] << 8) | full.data[i + 2]); }
  return { x0, y0, x1, y1, n, colours: colours.size, clipped: x0 === 0 || y0 === 0 || x1 === W - 1 || y1 === H - 1, full };
}

const examples = [];   // {name, kind, ...}
const open = [];       // what could not be made an example, and why
const folded = {};     // helper -> the examples it went into

const functions = decls.filter((d) => d.kind === 'function' && d.name);
const drawing = functions.filter((d) => d.surface >= 0);
const impure = (names) => { const hit = new Set(); for (const d of names) for (const w of ['Math.random', 'Date.now', 'performance.now']) if (d.text.includes(w)) hit.add(w); return [...hit]; };

for (const d of drawing) {
  const rec = book.fns.get(d.name);
  const given = choice.calls?.[d.name];
  if (choice.skip?.[d.name]) { open.push({ name: d.name, why: choice.skip[d.name] }); continue; }
  let calls = null, picked = null, also = [];
  if (given?.args) {
    calls = given.args.map((a) => [{ $surface: true }, ...a]);
    if (d.surface !== 0) { open.push({ name: d.name, why: 'its surface is not its first parameter: arguments written by hand are not supported' }); continue; }
    picked = { rule: 'arguments written by hand in tools/book/games' };
    also = (given.also ?? []).map((a) => [[{ $surface: true }, ...a]]);
  } else if (rec && rec.calls.size > 0) {
    const all = [...rec.calls.values()].filter((c) => !c.odd);
    if (all.length === 0) { open.push({ name: d.name, why: `its arguments cannot be written down (${[...rec.odd].join(', ')})` }); continue; }
    // up to 48 of the different calls, spread over the run, each replayed alone to see what it shows
    const stepBy = Math.max(1, Math.ceil(all.length / 48));
    const shows = (x, than) => !than || (than.seen.clipped && !x.seen.clipped) || (than.seen.clipped === x.seen.clipped && (x.seen.colours > than.seen.colours || (x.seen.colours === than.seen.colours && x.seen.n > than.seen.n)));
    const seenAll = [];
    for (let i = 0; i < all.length; i += stepBy) {
      let seen = null;
      try { seen = drawn(rec.orig, [all[i].args]); } catch (e) { continue; }
      // (the kind of a call: its arguments with every number left out, so a flag, a word or an option tells calls apart)
      if (seen) seenAll.push({ i, seen, kind: JSON.stringify(all[i].args, (k, v) => (typeof v === 'number' ? 0 : v)) });
    }
    let mainIndex;
    if (given?.pick) {
      calls = given.pick.map((i) => all[i].args);
      picked = { rule: 'calls chosen by hand in tools/book/games', of: all.length, index: given.pick };
      mainIndex = given.pick;
    } else {
      // the one that shows the most wins: whole on the surface first, then the most colours, then the most pixels,
      // then the earliest
      let best = null;
      for (const x of seenAll) if (shows(x, best)) best = x;
      if (!best) { open.push({ name: d.name, why: 'none of its recorded calls drew a pixel when replayed alone' }); continue; }
      calls = [all[best.i].args];
      picked = { rule: 'whole on the surface, then the most colours, then the most pixels, then the earliest', of: all.length, index: [best.i] };
      mainIndex = [best.i];
    }
    // further calls the port is held to as well, so it is the whole function and not the photographed call: the
    // best of every other kind of call (up to two), then the latest and the earliest of the rest, three in all
    {
      const rest = seenAll.filter((x) => !mainIndex.includes(x.i));
      const mainKinds = new Set(seenAll.filter((x) => mainIndex.includes(x.i)).map((x) => x.kind));
      const byKind = new Map();
      for (const x of rest) if (!mainKinds.has(x.kind) && shows(x, byKind.get(x.kind))) byKind.set(x.kind, x);
      const chosen = [...byKind.values()].slice(0, 2);
      for (const x of [rest[rest.length - 1], rest[0]]) if (x && chosen.length < 3 && !chosen.includes(x)) chosen.push(x);
      chosen.sort((a, b) => a.i - b.i);
      also = chosen.map((x) => [all[x.i].args]);
      picked.also = chosen.map((x) => x.i);
      // (and after them the calls a person wrote down, for what no run shows: a time below zero, a bumper just hit)
      if (given?.also) {
        if (d.surface !== 0) { open.push({ name: d.name, why: 'its surface is not its first parameter: arguments written by hand are not supported' }); continue; }
        also.push(...given.also.map((a) => [[{ $surface: true }, ...a]]));
        picked.byHand = given.also.length;
      }
    }
  } else if (rec && rec.inner > 0) {
    folded[d.name] = { into: [...rec.callers].sort(), why: 'drawn only from inside other functions of art.ts' };
    continue;
  } else {
    open.push({ name: d.name, why: `never called in the cover script and ${SECONDS} s of autopilot play` });
    continue;
  }
  examples.push({ kind: 'function', name: fnName(d.name), fn: d.name, decl: d, orig: rec?.orig ?? book.fns.get(d.name).orig, calls, also, picked, params: d.params.filter((_, i) => i !== d.surface).map((p) => p.name) });
}

// helpers without a surface go into whatever uses them
for (const d of functions.filter((f) => f.surface < 0)) folded[d.name] = { into: [], why: 'a helper without a surface' };

// sprites: every list of rows no drawing function of art.ts needs is an example of its own, frames together
const spriteDecls = decls.filter((d) => rowsOf(d));
const neededBy = new Map();   // constant -> the example functions whose source needs it
for (const ex of examples) for (const d of closure(decls, [ex.fn])) { if (d.name !== ex.fn) { if (!neededBy.has(d.name)) neededBy.set(d.name, []); neededBy.get(d.name).push(ex.name); } }
for (const [name, f] of Object.entries(folded)) {
  // (a helper is folded into the examples that reach it, through other helpers too)
  f.into = [...new Set([...f.into.flatMap((c) => (examples.some((e) => e.fn === c) ? [fnName(c)] : neededBy.get(c) ?? [])), ...(neededBy.get(name) ?? [])])].sort();
  if (f.into.length === 0 && f.why === 'a helper without a surface') f.why = 'a helper without a surface that no example needs';
}
// (rows the game also draws by itself, outside every drawing function of art.ts, stay an example of their own)
const free = spriteDecls.filter((d) => !neededBy.has(d.name) || book.sprites.has(d.name));
for (const d of spriteDecls.filter((s) => !free.includes(s))) folded[d.name] = { into: [...new Set(neededBy.get(d.name))].sort(), why: 'rows a drawing function draws' };
const groups = new Map();   // example name -> [constant names]
const grouped = new Set();
const frameNames = new Map();   // constant -> the frame's name, where tools/book/games gives one
for (const [name, members] of Object.entries(choice.sprites ?? {})) {
  // (a list of constants, or frame name -> constant)
  const list = Array.isArray(members) ? members : Object.values(members);
  if (!Array.isArray(members)) for (const [frame, m] of Object.entries(members)) frameNames.set(m, frame);
  groups.set(name, list);
  list.forEach((m) => grouped.add(m));
}
for (const d of free) {
  if (grouped.has(d.name)) continue;
  const stem = d.name.replace(/_(\d+|[A-Z])$/, '');
  const name = kebab(stem.replace(/^SPR_/, '').replace(/_SPRITE$/, ''));
  if (!groups.has(name)) groups.set(name, []);
  groups.get(name).push(d.name);
}
const charMaps = decls.filter((d) => charMap(d)).map((d) => d.name);
const gameSrc = existsSync(`${ROOT}/px-${slug}/game.ts`) ? readFileSync(`${ROOT}/px-${slug}/game.ts`, 'utf8') : '';
for (const [name, members] of groups) {
  if (members.some((m) => !byName.has(m) || !rowsOf(byName.get(m)))) { open.push({ name, why: `tools/book/games names rows that art.ts does not have: ${members.filter((m) => !byName.has(m)).join(', ')}` }); continue; }
  // the palette these rows are drawn with: as the game drew them, else as the source says, else the only one
  const seen = new Map();
  for (const m of members) for (const [p, n] of book.sprites.get(m)?.palettes ?? []) seen.set(p, (seen.get(p) ?? 0) + n);
  let pal = choice.palettes?.[name] ?? [...seen].sort((a, b) => b[1] - a[1])[0]?.[0];
  if (!pal) for (const m of members) { const hit = (gameSrc + artSrc).match(new RegExp(`sprite\\(\\s*${m}\\s*,\\s*(\\w+)`)); if (hit && book.consts[hit[1]]) { pal = hit[1]; break; } }
  if (!pal && charMaps.length === 1) pal = charMaps[0];
  const own = pal ? null : members.map((m) => book.sprites.get(m)?.own).find(Boolean);
  if (!pal && !own) { open.push({ name, why: 'the palette its rows are drawn with is not known: name it under "palettes" in tools/book/games' }); continue; }
  const common = members.length > 1 ? members.reduce((a, b) => { let i = 0; while (i < a.length && a[i] === b[i]) i++; return a.slice(0, i); }).replace(/[^_]*$/, '') : '';
  const frames = members.map((m, i) => ({ constant: m, frame: members.length > 1 ? (frameNames.get(m) ?? (m.slice(common.length).toLowerCase() || String(i + 1))) : null, rows: book.consts[m] }));
  // outlined as the game outlines them most often, or not at all where most calls draw them bare
  const lines = new Map(); let drawnN = 0;
  for (const m of members) { const r = book.sprites.get(m); if (!r) continue; drawnN += r.n; for (const [k, o] of r.outlines) { const t = lines.get(k) ?? { colour: o.colour, n: 0 }; t.n += o.n; lines.set(k, t); } }
  const top = [...lines.values()].sort((a, b) => b.n - a.n)[0];
  const opts = top && top.n * 2 >= drawnN ? { outline: top.colour } : null;
  const drawnInRun = members.filter((m) => book.sprites.get(m)).length;
  // the strip: frames from left to right, standing on one line, a new line where the surface ends
  const pad = 6, gap = 5;
  let x = pad, y = pad, lineH = 0;
  const calls = [];
  const tallest = Math.max(...frames.map((f) => f.rows.length));
  for (const f of frames) {
    const w = f.rows[0].length, h = f.rows.length;
    if (x + w + pad > W) { x = pad; y += lineH + gap; lineH = 0; }
    const o = opts ? { outline: tell(opts.outline, 'RGBA', new Set(), 0) } : null;
    calls.push({ frame: f.frame, at: [x, y + (tallest - h)], opts: o, rows: f.rows });
    x += w + gap; lineH = Math.max(lineH, tallest);
  }
  examples.push({ kind: 'sprites', name, palette: pal ?? null, own, frames, calls, opts, drawnInRun, decls: members.map((m) => byName.get(m)) });
}
examples.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
{
  const seen = new Set();
  for (const ex of examples) { if (seen.has(ex.name)) { console.error(`two examples are called ${ex.name}: name one of them under "names" in tools/book/games/${slug}.json`); process.exit(2); } seen.add(ex.name); }
}

// ---- the pictures and the files

const outDir = join(OUT, slug), cutDir = join(CUTS, slug);
mkdirSync(outDir, { recursive: true });
mkdirSync(cutDir, { recursive: true });
const nameOf = (rgba) => book.colourName.get(rgba)?.split('.')[1] ?? null;

function photograph(run) {
  // twice empty and twice filled: what an example draws must not depend on what ran before it
  const s1 = run(false), s2 = run(false), f1 = run(true), f2 = run(true);
  const same = (a, b) => { for (let i = 0; i < a.data.length; i++) if (a.data[i] !== b.data[i]) return false; return true; };
  if (!same(s1, s2) || !same(f1, f2)) return { why: 'it draws differently each time it is called with the same arguments' };
  let x0 = W, y0 = H, x1 = -1, y1 = -1;
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    if (s1.data[(y * W + x) * 4 + 3] === 0) {
      const i = (y * W + x) * 4;
      if (f1.data[i] !== bg[0] || f1.data[i + 1] !== bg[1] || f1.data[i + 2] !== bg[2]) return { why: 'it changes pixels it does not mark as drawn' };
      continue;
    }
    if (x < x0) x0 = x; if (x > x1) x1 = x; if (y < y0) y0 = y; if (y > y1) y1 = y;
  }
  if (x1 < 0) return { why: 'it draws nothing' };
  const w = x1 - x0 + 1, h = y1 - y0 + 1;
  const rgba = new Uint8ClampedArray(w * h * 4);
  for (let y = 0; y < h; y++) rgba.set(f1.data.subarray(((y0 + y) * W + x0) * 4, ((y0 + y) * W + x0 + w) * 4), y * w * 4);
  return { at: [x0, y0], size: [w, h], png: encodePng(w, h, rgba) };
}

/** JSON a person can read and a diff can follow: a list or table on one line where it fits 110 characters. */
function json(v, indent = '') {
  if (v === null || typeof v !== 'object') return JSON.stringify(v);
  const flat = JSON.stringify(v, null, 1).replace(/\n\s*/g, ' ').replace(/\[ /g, '[').replace(/ \]/g, ']').replace(/\{ /g, '{ ').replace(/ \}/g, ' }');
  if (indent.length + flat.length <= 110) return flat;
  const inner = indent + '  ';
  if (Array.isArray(v)) return `[\n${v.map((x) => inner + json(x, inner)).join(',\n')}\n${indent}]`;
  return `{\n${Object.entries(v).map(([k, x]) => `${inner}${JSON.stringify(k)}: ${json(x, inner)}`).join(',\n')}\n${indent}}`;
}

/** What an example's source needs of art.ts, and the cut of it for whoever ports it. */
function cut(roots, title, say) {
  const need = closure(decls, roots);
  const rowsUsed = need.filter((d) => rowsOf(d));
  const chars = new Set(rowsUsed.flatMap((d) => rowsOf(d).join('').split('')));
  const maps = need.filter((d) => charMap(d));
  const palKeys = new Map([...pals.keys()].map((p) => [p, new Set()]));
  let allKeys = false;
  for (const d of need) {
    const map = charMap(d);
    if (map && rowsUsed.length > 0) { for (const [ch, [p, k]] of map) if (chars.has(ch)) palKeys.get(p)?.add(k); continue; }
    for (const p of pals.keys()) {
      if (d.name === p) continue;
      const keys = paletteKeys(d, p);
      if (keys === null) allKeys = true; else keys.forEach((k) => palKeys.get(p).add(k));
    }
  }
  const imports = decls.filter((d) => d.kind === 'import' && !d.typeOnly).flatMap((d) => d.names.filter((n) => need.some((x) => !pals.has(x.name) && x.ids.has(n)) && !['PixelSurface', 'RGBA', 'makePalette'].includes(n)).map((n) => `${n} (${d.from.replace(/^.*\/(pixel-core)\/.*$/, '$1')})`));
  const parts = [];
  for (const d of need) {
    if (pals.has(d.name) && !allKeys) parts.push(trimmed(d, palKeys.get(d.name)));
    else if (charMap(d) && rowsUsed.length > 0) parts.push(trimmed(d, chars));
    else parts.push(d.text);
  }
  const head = [`// ${title}`, `// ${GAME.title}, ${ART}`, ...say.map((l) => `// ${l}`), imports.length ? `// From outside the file: ${imports.join(', ')}` : null, '// A cut for porting: only what this example needs, palettes and character maps cut down to what it uses.', ''].filter((l) => l !== null);
  const needs = {
    functions: need.filter((d) => d.kind === 'function' && !roots.includes(d.name)).map((d) => d.name),
    constants: need.filter((d) => d.kind === 'const' && !pals.has(d.name) && !roots.includes(d.name)).map((d) => d.name),
    palette: Object.fromEntries([...palKeys].filter(([, k]) => k.size > 0).map(([p, k]) => [p, [...k].sort()])),
    outside: imports,
    unsteady: impure(need),
  };
  const body = parts.join('\n\n');
  return { text: head.join('\n') + body + '\n', needs, lines: body.split('\n').length };
}

const luaValue = (v) => {
  if (v === null || v === undefined) return 'nil';
  if (typeof v === 'number' || typeof v === 'boolean') return String(v);
  if (typeof v === 'string') return JSON.stringify(v);
  if (Array.isArray(v)) return `{ ${v.map(luaValue).join(', ')} }`;
  if (v.$color) return JSON.stringify(v.$color);
  return `{ ${Object.entries(v).map(([k, x]) => `${/^[A-Za-z_]\w*$/.test(k) ? k : `[${JSON.stringify(k)}]`} = ${luaValue(x)}`).join(', ')} }`;
};

const written = [];
for (const ex of examples) {
  const base = join(outDir, ex.name);
  let shot, fixture, source;
  if (ex.kind === 'function') {
    count.uses = {}; count.notes = {};
    shot = photograph((filled) => replay(ex.orig, ex.calls, filled, filled));
    if (shot.why) { open.push({ name: ex.fn, why: shot.why }); continue; }
    // (the counts are of one filled replay: photograph runs two)
    const halve = (o) => Object.fromEntries(Object.entries(o).map(([k, n]) => [k, n / 2]));
    const calls = ex.calls.map((a) => a.filter((_, i) => i !== ex.decl.surface));
    // (the further calls: each photographed alone, like the first; one that draws nothing alone is left out)
    ex.more = [];
    for (const list of ex.also) {
      let more = null;
      try { more = photograph((filled) => replay(ex.orig, list, filled)); } catch (e) { continue; }
      if (more.why) continue;
      const picture = `${ex.name}.${ex.more.length + 2}.png`;
      ex.more.push({ calls: list.map((a) => a.filter((_, i) => i !== ex.decl.surface)), at: more.at, size: more.size, picture, png: more.png });
    }
    source = cut([ex.fn], `${ex.fn}: the example ${slug}/${ex.name}`, [`lines ${ex.decl.lines[0]} to ${ex.decl.lines[1]}`, `photographed as: ${ex.fn}(s, ${calls[0].map(luaValue).join(', ')})${calls.length > 1 ? ` and ${calls.length - 1} more` : ''}`]);
    fixture = { example: `${slug}/${ex.name}`, kind: 'function', function: ex.fn, params: ex.params, calls, surface: [W, H], background: BACKGROUND, at: shot.at, size: shot.size,
      also: ex.more.map(({ png, ...m }) => m),
      source: { file: ART, lines: ex.decl.lines }, needs: source.needs, uses: halve(count.uses), notes: halve(count.notes), picked: ex.picked };
  } else {
    const pal = ex.palette ? book.consts[ex.palette] : ex.own;
    const run = (filled) => { const s = new PixelSurface(W, H); if (filled) s.clear(bg); for (const c of ex.calls) s.sprite(c.rows, pal, c.at[0], c.at[1], ex.opts ?? {}); return s; };
    shot = photograph(run);
    if (shot.why) { open.push({ name: ex.name, why: shot.why }); continue; }
    const used = [...new Set(ex.frames.flatMap((f) => f.rows.join('').split('')))].filter((ch) => ch !== '.' && ch !== ' ');
    const colours = {}, unknown = [];
    for (const ch of used) { if (pal[ch]) colours[ch] = { $color: hexOf(pal[ch]), name: nameOf(pal[ch]) }; else unknown.push(ch); }
    // (the outline the game draws it with is the example's own: called plainly, it draws its picture)
    const calls = ex.calls.map((c) => [c.at[0], c.at[1], ...(c.frame ? [c.frame] : [])]);
    const outline = ex.calls[0].opts?.outline ?? null;
    const palSaid = ex.palette ?? 'a palette the game builds outside art.ts (its colours are in the example\'s .json)';
    source = cut([...ex.frames.map((f) => f.constant), ...(ex.palette ? [ex.palette] : [])], `${ex.frames.map((f) => f.constant).join(', ')}: the example ${slug}/${ex.name}`, [`drawn with ${ex.palette ? 'the palette ' : ''}${palSaid}${ex.opts ? ', outlined' : ''}`]);
    fixture = { example: `${slug}/${ex.name}`, kind: 'sprites', frames: ex.frames.map((f) => ({ frame: f.frame, constant: f.constant, size: [f.rows[0].length, f.rows.length] })), palette: ex.palette ?? 'built by the game outside art.ts',
      params: ['x', 'y', ...(ex.frames.length > 1 ? ['frame'] : []), 'opts'], calls, outline, surface: [W, H], background: BACKGROUND, at: shot.at, size: shot.size,
      source: { file: ART, lines: [Math.min(...ex.decls.map((d) => d.lines[0])), Math.max(...ex.decls.map((d) => d.lines[1]))] },
      colours, notes: { ...(unknown.length ? { [`characters the palette does not name, so nothing is drawn for them: ${unknown.join(' ')}`]: 1 } : {}), ...(ex.drawnInRun < ex.frames.length ? { [`${ex.frames.length - ex.drawnInRun} of ${ex.frames.length} frames were not drawn in the run`]: 1 } : {}) } };
    ex.colours = colours; ex.unknown = unknown; ex.outline = outline;
  }
  writeFileSync(`${base}.png`, shot.png);
  writeFileSync(`${base}.json`, json(fixture) + '\n');
  // (the pictures of its further calls, and none left over from a run that had more of them)
  for (const m of ex.more ?? []) writeFileSync(join(outDir, m.picture), m.png);
  for (const f of readdirSync(outDir)) {
    const n = f.startsWith(`${ex.name}.`) && /^\d+\.png$/.test(f.slice(ex.name.length + 1)) ? Number(f.slice(ex.name.length + 1, -4)) : 0;
    if (n > (ex.more?.length ?? 0) + 1) unlinkSync(join(outDir, f));
  }
  writeFileSync(join(cutDir, `${ex.name}.ts`), source.text);
  if (SCAFFOLD && !existsSync(`${base}.lua`)) writeFileSync(`${base}.lua`, scaffold(ex, fixture));
  written.push({ name: ex.name, kind: ex.kind, of: ex.kind === 'function' ? ex.fn : ex.frames.map((f) => f.constant), size: shot.size, lines: source.lines });
}

/** The start of an example's Lua: its header to fill in, its colours and rows, and for a sprite all of it. */
function scaffold(ex, fixture) {
  const head = (title) => [`-- ${title}`, '-- Shows: TODO', '-- How: TODO', '-- Subjects: TODO', '-- Techniques: TODO', '-- Parameters: TODO', `-- From: ${GAME.title}, ${GAME.url}`, ''];
  const row = (r, unknown) => `  "${[...r].map((ch) => (unknown.includes(ch) ? '.' : ch)).join('')}",`;
  if (ex.kind === 'sprites') {
    const out = head('TODO');
    out.push('local colours = {');
    for (const [ch, c] of Object.entries(ex.colours)) out.push(`  ${/^[A-Za-z_]\w*$/.test(ch) ? ch : `["${ch}"]`} = "${c.$color}",${c.name ? ` -- ${c.name}` : ''}`);
    out.push('}', '');
    const fn = ex.name.replace(/-/g, '_');
    // (an outline the game draws it with is the example's own default; opts may change it or take it off)
    const lookOf = ex.outline ? ['  local look = { outline = outline } -- opts.outline = false leaves it off', '  for k, v in pairs(opts or {}) do look[k] = v end'] : [];
    const look = ex.outline ? 'look' : 'opts';
    const outlineOf = ex.outline ? ['-- the game draws it with a 1 px outline in this colour', `local outline = "${ex.outline.$color}"${ex.outline.name ? ` -- ${ex.outline.name.replace(/^.*\./, '')}` : ''}`, ''] : [];
    if (ex.frames.length === 1) {
      out.push('local rows = {', ...ex.frames[0].rows.map((r) => row(r, ex.unknown)), '}', '', ...outlineOf, `local function ${fn}(x, y, opts)`, ...lookOf, `  gfx.draw(gfx.art(rows, colours), x, y, ${look})`, 'end', '', `return ${fn}`, '');
    } else {
      out.push('local frames = {');
      for (const f of ex.frames) out.push(`  ${/^[A-Za-z_]\w*$/.test(f.frame) ? f.frame : `["${f.frame}"]`} = {`, ...f.rows.map((r) => '  ' + row(r, ex.unknown)), '  },');
      // (a frame it does not have is its first, as with the engine's own sprites)
      const first = /^[A-Za-z_]\w*$/.test(ex.frames[0].frame) ? `frames.${ex.frames[0].frame}` : `frames["${ex.frames[0].frame}"]`;
      out.push('}', '', ...outlineOf, `local function ${fn}(x, y, frame, opts)`, ...lookOf, `  gfx.draw(gfx.art(frames[frame] or ${first}, colours), x, y, ${look})`, 'end', '', `return ${fn}`, '');
    }
    return out.join('\n');
  }
  const out = head('TODO');
  const keys = Object.entries(fixture.needs.palette);
  if (keys.length) {
    out.push('local pal = {');
    for (const [p, ks] of keys) for (const k of ks) out.push(`  ${k} = "${pals.get(p).get(k)}",`);
    out.push('}', '');
  }
  const fn = ex.name.replace(/-/g, '_');
  out.push(`local function ${fn}(${ex.params.join(', ')})`, `  -- TODO: port ${ex.fn} (tools/book/cuts/${slug}/${ex.name}.ts)`, 'end', '', `return ${fn}`, '');
  return out.join('\n');
}

// ---- what the game holds, for the test and for the count

const contents = {
  game: GAME,
  art: { file: ART, lines: artSrc.split('\n').length - (artSrc.endsWith('\n') ? 1 : 0), drawingFunctions: drawing.length, helpers: functions.length - drawing.length, sprites: spriteDecls.length },
  run: { cover: played.cover, autopilotSeconds: played.steps / 60, errors: played.errors },
  examples: written,
  folded: Object.fromEntries(Object.entries(folded).sort()),
  open: open.sort((a, b) => (a.name < b.name ? -1 : 1)),
};
writeFileSync(join(outDir, 'contents.json'), json(contents) + '\n');

console.log(`${GAME.title} (${slug}): art.ts ${contents.art.lines} lines, ${drawing.length} drawing functions, ${functions.length - drawing.length} helpers, ${spriteDecls.length} sprites`);
console.log(`  run: cover ${played.cover ?? 'none'} pictures, autopilot ${(played.steps / 60).toFixed(0)} s${played.errors.length ? `, errors: ${played.errors.join('; ')}` : ''}`);
for (const w of written) console.log(`  ${w.kind === 'function' ? 'fn ' : 'spr'} ${w.name.padEnd(28)} ${String(w.size[0]).padStart(3)} x ${String(w.size[1]).padEnd(3)} ${String(w.lines).padStart(4)} lines  ${Array.isArray(w.of) ? w.of.join(' ') : w.of}`);
for (const [k, f] of Object.entries(contents.folded)) console.log(`  folded ${k} -> ${f.into.join(', ') || '(nothing)'}: ${f.why}`);
for (const o of contents.open) console.log(`  OPEN ${o.name}: ${o.why}`);
process.exit(0);
