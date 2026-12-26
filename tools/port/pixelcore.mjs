// What the Engine's library pixelcore is held to (crates/pxs-runtime/tests/pixelcore.rs): the same calls on
// pixel-core's own surface, and its numbers. Writes traces/pixelcore.json, which needs no Node to be compared with:
//   ORIGINALS=<checkout of the games> tools/port/node.sh pixelcore.mjs
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import * as maths from './maths.mjs';

const { PixelSurface, makeRng, hash2d, hex, mixColor } = await import(`${process.env.ORIGINALS}/packages/pixel-core/src/surface.ts`);
const { Juice } = await import(`${process.env.ORIGINALS}/packages/pixel-core/src/juice.ts`);

const fnv = (bytes) => {
  let h = 0xcbf29ce484222325n;
  for (const b of bytes) h = BigInt.asUintN(64, (h ^ BigInt(b)) * 0x100000001b3n);
  return h.toString(16).padStart(16, '0');
};
const bits = (numbers) => Buffer.from(new Float64Array(numbers.map((v) => v + 0)).buffer);

const rng = makeRng(20261225);
const pick = (list) => list[Math.floor(rng() * list.length)];
const num = (a, b) => { const v = a + rng() * (b - a); return pick([Math.round(v), Math.round(v), v, Math.round(v * 2) / 2]); };
const colour = () => [0, 1, 2].map(() => Math.floor(rng() * 256)).concat(pick([255, 255, 255, 128, 61, 200, 0]));
const W = 96, H = 64;
const x = () => num(-12, W + 12), y = () => num(-12, H + 12), size = () => num(-2, 40);
const ART = [['.kk.', 'kwrk', 'k r?', '.kk.'], ['..k', '.kw', 'kwwr', ''], ['#']];
const INKS = { k: [10, 12, 20, 255], w: [250, 240, 220, 255], r: [220, 40, 60, 140], '#': [90, 200, 120, 255] };
const MAKE = {
  setOffset: () => [num(-4, 4), num(-4, 4)],
  px: () => [x(), y(), colour()],
  blendPx: () => [x(), y(), colour(), pick([rng(), 0, 1, 1.4, -0.2])],
  addPx: () => [x(), y(), colour(), ...pick([[], [rng() * 1.5]])],
  rect: () => [x(), y(), size(), size(), colour()],
  rectBlend: () => [x(), y(), size(), size(), colour(), rng() * 1.2 - 0.1],
  frame: () => [x(), y(), size(), size(), colour()],
  panel: () => [x(), y(), size(), size(), colour(), colour(), ...pick([[], [colour()]])],
  ditherGradV: () => [x(), y(), size(), size(), Array.from({ length: 1 + Math.floor(rng() * 5) }, colour)],
  ditherRect: () => [x(), y(), size(), size(), colour(), colour(), rng()],
  line: () => [x(), y(), x(), y(), colour()],
  circle: () => [x(), y(), num(-1, 18), colour()],
  glow: () => [x(), y(), num(0.5, 24), colour(), ...pick([[], [rng()]])],
  ring: () => [x(), y(), num(0, 22), colour(), ...pick([[], [num(1, 5), num(-6, 9)]])],
  sprite: () => [pick(ART), INKS, x(), y(), ...pick([[], [{ flipX: rng() < 0.5, flipY: rng() < 0.5, scale: pick([1, 1, 2, 2.6]), alpha: pick([1, 0.5]), ...pick([{}, { flash: colour() }]), ...pick([{}, { outline: colour() }]) }]])],
  drawText: () => [pick(['Ready?', 'x12 · 3:07', '★ 100%', '', 'q']), x(), y(), colour(), ...pick([[], [{ align: pick(['left', 'center', 'right']), scale: pick([1, 2]), ...pick([{}, { shadow: colour() }]) }]])],
  drawTiny: () => [pick(['Score 1200', 'A+B', '', 'hi-5/2']), x(), y(), colour(), ...pick([[], ['center'], ['right']])],
};

const s = new PixelSurface(W, H);
const calls = [], prints = [];
maths.withMaths(() => {
  s.clear([20, 24, 40, 255]);
  for (let i = 0; i < 1400; i++) {
    const name = pick(Object.keys(MAKE)), args = MAKE[name]();
    s[name](...args);
    calls.push([name, ...args]);
    if (i % 20 === 19) prints.push(fnv(s.data));
  }
});

// the numbers: each function over the same arguments, its answers as one fingerprint
const at = [];
for (let i = 0; i < 4000; i++) at.push([(i * 7919 % 20011 - 10005) / 13, (i * 104729 % 30011 - 15005) / 1877]);
const numbers = {};
for (const [name, take] of Object.entries({
  sin: ([a]) => a, cos: ([a]) => a, tan: ([a]) => a, asin: ([, b]) => b / 8, acos: ([, b]) => b / 8, exp: ([, b]) => b * 3,
  log: ([a]) => Math.abs(a) + 0.001,
})) numbers[name] = fnv(bits(at.map((v) => maths[name](take(v)))));
numbers.atan2 = fnv(bits(at.map(([a, b]) => maths.atan2(a, b))));
numbers.hypot = fnv(bits(at.map(([a, b]) => maths.hypot(a, b))));
numbers.pow = fnv(bits(at.map(([a, b]) => maths.pow(Math.abs(a), b))));
numbers.powWhole = fnv(bits(at.map(([a, b]) => maths.pow(a / 50, Math.round(b)))));
numbers.round = fnv(bits(at.map(([a]) => Math.round(a * 6.5))));
numbers.int = fnv(bits(at.map(([a]) => (a * 987654321) | 0)));
numbers.imul = fnv(bits(at.map(([a, b]) => Math.imul(a * 1e5, b * 1e6))));
numbers.shr = fnv(bits(at.map(([a]) => (a * 1e6) >>> 5)));
numbers.shl = fnv(bits(at.map(([a]) => (a * 1e6) << 7)));
numbers.fround = fnv(bits(at.map(([a]) => Math.fround(a))));
numbers.hash2d = fnv(bits(at.map(([a, b]) => hash2d(a, b, a * b))));
const roll = makeRng(-77);
numbers.makeRng = fnv(bits(at.map(() => roll())));
numbers.mixColor = fnv(bits(at.flatMap(([a, b]) => mixColor(hex('#13f'), hex('#a0b1c2d3'), (a + b) / 100))));
numbers.toFixed = fnv(Buffer.from(at.map(([a]) => `${(a / 7).toFixed(2)} ${(Math.round(a) / 8).toFixed(1)} ${(Math.round(a) / 2).toFixed(0)}`).join('|')));
numbers.text = fnv(Buffer.from(at.map(([a, b]) => `${a} ${b / 1e9} ${Math.round(b)}`).filter((t) => !t.includes('e')).join('|')));

// how far Math's own are from these, in steps of the last bit: what one browser may differ from another in
const ulp = (v) => { const d = new DataView(new ArrayBuffer(8)); d.setFloat64(0, Math.abs(v)); const b = d.getBigUint64(0); d.setBigUint64(0, b + 1n); return d.getFloat64(0) - Math.abs(v); };
const apart = {};
for (const [name, args] of Object.entries({ sin: ([a]) => [a], cos: ([a]) => [a], tan: ([a]) => [a], asin: ([, b]) => [b / 8], acos: ([, b]) => [b / 8], log: ([a]) => [Math.abs(a) + 0.001], hypot: (v) => v, pow: ([a, b]) => [Math.abs(a), b] })) {
  apart[name] = Math.max(...at.map((v) => { const m = maths[name](...args(v)), t = Math[name](...args(v)); return m === t ? 0 : Math.abs(m - t) / ulp(t); }));
}

// juice, seen through the picture it draws
const j = new Juice(), js = new PixelSurface(W, H), juice = [];
maths.withMaths(() => {
  for (let i = 0; i < 160; i++) {
    if (i % 37 === 0) j.burst(20 + i / 3, 30, 9 + i, [255, 180, 40, 255], i % 2 ? { angle: 1.2, spread: 2, speed: 90, size: 3 } : {});
    if (i % 50 === 5) { j.popup(40, 40, `+${i}`, [120, 255, 200, 255]); j.shake(0.6); j.freeze(3.4); }
    const still = j.step(1 / 60);
    js.clear([12, 12, 24, 255]);
    js.setOffset(j.shakeX, j.shakeY);
    j.draw(js);
    if (i % 8 === 0) juice.push(fnv(js.data) + (still ? '+' : '-'));
  }
});

const out = fileURLToPath(new URL('./traces/pixelcore.json', import.meta.url));
writeFileSync(out, JSON.stringify({ width: W, height: H, clear: [20, 24, 40, 255], calls, every: 20, prints, numbers, juice }) + '\n');
console.log(`${calls.length} calls, ${prints.length} pictures of them, ${Object.keys(numbers).length} functions; furthest from Math's own, in steps of the last bit: ${JSON.stringify(apart)}`);
