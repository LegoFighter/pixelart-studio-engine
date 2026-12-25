// Runs one of our own pixel games, the original, under a script and writes down what it did:
//
//   ORIGINALS=<checkout of the games> node --experimental-transform-types --no-warnings \
//     --import tools/port/register.mjs tools/port/original.mjs <script.json> <out folder> [--full <file>]
//
// The game is mounted as the site mounts it (its own mount, its own rules, drawing and synthesizer), on a shell without
// a page (stubs/shell.mjs) and an audio context without a sound (stubs/page-audio.mjs). The script's events are
// applied before the step they name; after every step the game's whole state is taken, and the voices its synthesizer
// was asked for; every `frames` steps the picture. What is written, into <out folder>:
//
//   <name>.json       the trace the port is held to: a fingerprint of the state after every step, the voices by step,
//                     two fingerprints of every sampled picture (all of it, and the part the shaken world covers),
//                     where the game stood when (`marks`: each change of its state, with the step), and how
//                     the run ended
//   <name>.<step>.png the pictures of the steps the script lists under "shots"
//
// and with --full, one line a step with every number of the state (for finding where two runs part; not kept).
// With --every <steps> a picture is compared every that many steps, whatever the script says (1: every picture).
// With --film a picture is drawn after every step, as a player's screen shows them, and all are written to one file
// (red, green and blue of every pixel, picture after picture): for comparing every picture of a run, not kept.
//
// The original leaves sine, cosine, arc tangent and the exponential to the browser, whose answers differ in the last
// bit from one browser and machine to the next. For a comparison step by step its steps are given the port's own four
// (exact.mjs, the twin of the port's exact.lua); `--native` leaves it its own, to measure what that changes.
// It only reads the checkout. Needs Node 22, no package, no network.
import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, writeFileSync, createWriteStream, openSync, writeSync, closeSync } from 'node:fs';
import { basename } from 'node:path';
import { encodePng } from './png.mjs';
import { withExact } from './exact.mjs';
import { ROOT, mounted, apply } from './mounted.mjs';

const args = process.argv.slice(2);
const native = args.includes('--native') && args.splice(args.indexOf('--native'), 1).length > 0;
const filmAt = args.indexOf('--film');
const filmFile = filmAt >= 0 ? args.splice(filmAt, 2)[1] : null;
const everyAt = args.indexOf('--every');
const everyAsked = everyAt >= 0 ? Number(args.splice(everyAt, 2)[1]) : null;
const fullAt = args.indexOf('--full');
const fullFile = fullAt >= 0 ? args.splice(fullAt, 2)[1] : null;
const [scriptFile, outDir] = args;
if (!scriptFile || !outDir) { console.error('usage: original.mjs <script.json> <out folder> [--full <file>] [--film <file>] [--every <steps>] [--native]'); process.exit(2); }
const script = JSON.parse(readFileSync(scriptFile, 'utf8'));
const name = script.name ?? basename(scriptFile, '.json');
const { adapter, port, game, best } = await mounted(script);

const { PixelSurface } = await import(`${ROOT}/pixel-core/src/surface.ts`);
const W = port.cfg.width ?? 384, H = port.cfg.height ?? 216;
const surface = new PixelSurface(W, H);

// the fingerprint of a state: 64-bit FNV-1a over the bits of every number (a zero below zero as zero) and the bytes
// of every word, of which the upper half is kept; the port's probe (crates/pxs-port/src/probe.lua) counts the same
const bits = new DataView(new ArrayBuffer(8));
const PRIME = 0x100000001b3n;
const print = (numbers, words) => {
  let h = 0xcbf29ce484222325n;
  for (const v of numbers) {
    bits.setFloat64(0, v + 0);
    h = BigInt.asUintN(64, (h ^ bits.getBigUint64(0)) * PRIME);
  }
  for (const w of words) {
    for (const byte of Buffer.from(w, 'utf8')) h = BigInt.asUintN(64, (h ^ BigInt(byte)) * PRIME);
    h = BigInt.asUintN(64, (h ^ 0xffn) * PRIME);
  }
  return (h >> 32n).toString(16).padStart(8, '0');
};
// the picture as it stands after this step, red, green and blue of every pixel
const picture = () => {
  port.draw(surface);
  const rgb = Buffer.alloc(W * H * 3);
  for (let i = 0, o = 0; i < W * H * 4; i += 4, o += 3) { rgb[o] = surface.data[i]; rgb[o + 1] = surface.data[i + 1]; rgb[o + 2] = surface.data[i + 2]; }
  return rgb;
};
// the part of a picture the shaken world covers: under a shake of (sx, sy) the game draws its world moved by that
// much and leaves the strips it moved out of as the picture before left them
const inner = (rgb, sx, sy) => {
  const x0 = Math.max(0, sx), x1 = Math.min(W, W + sx), y0 = Math.max(0, sy), y1 = Math.min(H, H + sy);
  const hash = createHash('sha256');
  for (let y = y0; y < y1; y++) hash.update(rgb.subarray((y * W + x0) * 3, (y * W + x1) * 3));
  return hash.digest('hex').slice(0, 16);
};
const whole = () => {
  const s = adapter.state(game);
  s.n.push(best(), port.help ? 1 : 0, port.audio.muted ? 1 : 0);
  return s;
};

mkdirSync(outDir, { recursive: true });
const full = fullFile ? createWriteStream(fullFile) : null;
const film = filmFile ? openSync(filmFile, 'w') : null;
const every = everyAsked ?? script.frames ?? 30;
const shots = new Set(script.shots ?? []);
const events = new Map();
for (const e of script.events ?? []) events.set(e[0], [...(events.get(e[0]) ?? []), e]);

const states = [], sounds = [], frames = [], marks = [];
let standing = '';
const look = (step) => {
  if (film === null && step % every !== 0 && !shots.has(step)) return;
  const rgb = picture();
  if (film !== null) writeSync(film, rgb);
  if (step % every !== 0 && !shots.has(step)) return;
  const [sx, sy] = adapter.shake(game);
  // (a fourth entry marks a picture taken while the page's card of controls lay over the game: the card is the
  // page's, not the picture's; the port draws its own card into the picture, and is compared without it)
  frames.push([step, createHash('sha256').update(rgb).digest('hex').slice(0, 16), inner(rgb, sx, sy), ...(port.help ? [1] : [])]);
  if (shots.has(step)) writeFileSync(`${outDir}/${name}.${step}.png`, encodePng(W, H, Buffer.from(surface.data.buffer, surface.data.byteOffset, surface.data.byteLength)));
};
const note = (step) => {
  const s = whole();
  states.push(print(s.n, s.words));
  const stands = adapter.stands(game);
  if (stands !== standing) marks.push([step, (standing = stands)]);
  full?.write(`${step}|${s.n.map((v) => (Object.is(v, -0) ? 0 : v)).join(',')}|${s.words.join('\x1f')}\n`);
};

note(0);
look(0);
for (let step = 1; step <= script.steps; step++) {
  for (const e of events.get(step) ?? []) apply(port, e);
  for (const s of script.sounds ?? []) if (s[0] === step) adapter.sound(game, s[1], s[2]);
  if (native) port.step(); else withExact(() => port.step());
  const voices = port.voices();
  if (voices.length) sounds.push([step, voices]);
  note(step);
  look(step);
}
full?.end();
if (film !== null) closeSync(film);

const end = { ...adapter.end(game), best: best() };
const trace = { game: script.game, script: name, maths: native ? 'native' : 'exact', steps: script.steps, every, end, marks, states: states.join(''), frames, sounds };
writeFileSync(`${outDir}/${name}.json`, JSON.stringify(trace) + '\n');
console.log(`${name}: ${script.steps} steps, ${frames.length} pictures, ${sounds.length} steps with sound; ends ${adapter.stands(game)}, score ${end.score}`);
