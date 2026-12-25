// Runs a ported game in the web player, as its Web export ships it, under the scripts of the game, and holds what it
// shows and plays to the original's traces:
//
//   node tools/port/web.mjs <unpacked web export> <game> [--cues <folder>] [<script> ...]
//
// <unpacked web export> is the folder a Web export unpacks to (index.html, player.js, pxs-web.js, pxs_web.wasm,
// data/). The runtime is the export's own WebAssembly, loaded here in Node; the game's files are the export's own
// data/. The script's events are handed over through the functions the page calls (keys by name, the pointer, the
// buttons), every step is one call with a sixtieth of a second, and every sampled picture must have the fingerprint
// the original's picture has. The pictures the port is known to draw differently are counted and must be as many as
// the game's differences file states (a strip beside a shaken world; the card of controls, which the port draws
// itself). With --cues, every cue is held, sample for sample, to what the desktop runtime played in that step
// (written by `cargo run -p pxs-port --example run -- <game> <script> --cues <folder>/<script>.txt`).
//
// The page itself (player.js: the canvas, the real keyboard, Web Audio) is not run here; see web-page.mjs.
// Needs Node 22 and nothing else.
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { join } from 'node:path';

const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const args = process.argv.slice(2);
const cuesAt = args.indexOf('--cues');
const cuesDir = cuesAt >= 0 ? args.splice(cuesAt, 2)[1] : null;
const [site, game, ...asked] = args;
if (!site || !game) { console.error('usage: web.mjs <unpacked web export> <game> [--cues <folder>] [<script> ...]'); process.exit(2); }
const names = asked.length ? asked : readdirSync(here(`./scripts/${game}`)).filter((f) => f.endsWith('.json')).map((f) => f.slice(0, -5)).sort();
const held = JSON.parse(readFileSync(here(`./games/${game}.differences.json`), 'utf8'));

const { default: pxsPlayer } = await import(pathToFileURL(join(site, 'pxs-web.js')).href);
const wasm = readFileSync(join(site, 'pxs_web.wasm'));
const manifest = JSON.parse(readFileSync(join(site, 'data/manifest.json'), 'utf8'));
const enc = new TextEncoder();

// the Engine's name of a key, as the players name it (crates/pxs-port/src/lib.rs: key_name)
const NAMED = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'up', ArrowDown: 'down', Space: 'space', Enter: 'enter', Escape: 'escape', Backspace: 'backspace', Tab: 'tab', ShiftLeft: 'shift', ShiftRight: 'shift', ControlLeft: 'ctrl', ControlRight: 'ctrl' };
const keyName = (code, key) => NAMED[code] ?? (/^Key[A-Z]$/.test(code) ? code[3].toLowerCase() : /^Digit\d$/.test(code) ? code[5] : [...(key ?? '')].length === 1 ? key.toLowerCase() : null);

// FNV-1a over the bytes of a cue's samples, as the desktop side writes it
const fnv = (bytes) => { let h = 0xcbf29ce484222325n; for (const b of bytes) h = ((h ^ BigInt(b)) * 0x100000001b3n) & 0xffffffffffffffffn; return h.toString(16).padStart(16, '0'); };

async function play(name) {
  const script = JSON.parse(readFileSync(here(`./scripts/${game}/${name}.json`), 'utf8'));
  const trace = JSON.parse(readFileSync(here(`./traces/${game}/${name}.json`), 'utf8'));
  if (script.start || script.sounds) return { name, skipped: 'it starts the game or asks it for sounds from inside, which only the probe can' };
  // a player of its own for every script: nothing of the run before is left
  const M = await pxsPlayer({ instantiateWasm: (imports, done) => { WebAssembly.instantiate(wasm, imports).then((r) => done(r.instance, r.module)); return {}; } });
  const put = (bytes) => { const p = M._pxs_alloc(bytes.length); M.HEAPU8.set(bytes, p); return p; };
  const give = (fn, text) => { const b = enc.encode(text), p = put(b); fn(p, b.length); M._pxs_free(p, b.length); };
  for (const path of manifest.files) {
    const data = readFileSync(join(site, 'data', path)), pb = enc.encode(path);
    const pp = put(pb), dp = put(data);
    M._pxs_file(pp, pb.length, dp, data.length);
    M._pxs_free(pp, pb.length);
    M._pxs_free(dp, data.length);
  }
  if (script.best) give((p, n) => M._pxs_load_save(p, n), JSON.stringify({ best: script.best }));
  if (M._pxs_start() !== 0) throw new Error(`${name}: the game did not start`);
  const w = M._pxs_width(), h = M._pxs_height();
  const read = () => { const p = M._pxs_events(), n = M._pxs_out_len(); return n ? JSON.parse(new TextDecoder().decode(M.HEAPU8.slice(p, p + n))) : {}; };

  const events = new Map();
  for (const e of script.events ?? []) events.set(e[0], [...(events.get(e[0]) ?? []), e]);
  const frames = new Map(trace.frames.map((f) => [f[0], f]));
  const theirSounds = new Map(trace.sounds.map((s) => [s[0], s[1]]));
  const cueFile = cuesDir && existsSync(join(cuesDir, `${name}.txt`)) ? readFileSync(join(cuesDir, `${name}.txt`), 'utf8').split('\n').filter(Boolean) : null;
  const desktop = new Map((cueFile ?? []).map((l) => { const [step, ...cues] = l.split(' '); return [Number(step), cues.join(' ')]; }));

  const out = { name, steps: script.steps, pictures: 0, same: 0, other: [], soundSteps: 0, soundOther: [], cues: 0, cuesSame: 0 };
  let ptr = 0;
  for (let step = 0; step <= script.steps; step++) {
    for (const e of step ? events.get(step) ?? [] : []) {
      if (e[1] === 'key') { const n = keyName(e[2], e[4]); if (n) give((p, len) => M._pxs_key(p, len, e[3] ? 1 : 0), n); }
      else if (e[1] === 'pointer' && e[5] === 2) { M._pxs_mouse(e[3], e[4], pointer.down); if (e[2] !== 'move') give((p, len) => M._pxs_button(p, len, e[2] === 'down' ? 1 : 0), 'mouse:right'); }
      else if (e[1] === 'pointer') pointer = { x: e[3], y: e[4], down: e[2] === 'down' ? 1 : e[2] === 'up' ? 0 : pointer.down }, M._pxs_mouse(pointer.x, pointer.y, pointer.down);
      else if (e[1] === 'blur') { M._pxs_pause(1); M._pxs_pause(0); pointer.down = 0; }   // everything held goes up
    }
    ptr = M._pxs_run(step ? 1 / 60 : 0) || ptr;
    const ev = read();
    if (ev.error) throw new Error(`${name} at step ${step}: ${ev.error}`);
    // sound: in the same steps as the original, and with --cues the same samples as the desktop
    const cues = (ev.sounds ?? []).filter((s) => s.cue !== undefined);
    if (cues.length || theirSounds.has(step)) {
      out.soundSteps += 1;
      if (!cues.length || !theirSounds.has(step)) out.soundOther.push(step);
      if (cueFile) {
        const mine = cues.map((s) => { const at = M._pxs_cue(s.cue); return `${s.name}:${s.samples}:${fnv(M.HEAPU8.subarray(at, at + s.samples * 4))}`; }).join(' ');
        out.cues += cues.length;
        if (mine === (desktop.get(step) ?? '')) out.cuesSame += cues.length; else out.soundOther.push(step);
      }
    }
    const theirs = frames.get(step);
    if (theirs) {
      const rgba = M.HEAPU8.subarray(ptr, ptr + w * h * 4), rgb = Buffer.alloc(w * h * 3);
      for (let i = 0, o = 0; i < w * h * 4; i += 4, o += 3) { rgb[o] = rgba[i]; rgb[o + 1] = rgba[i + 1]; rgb[o + 2] = rgba[i + 2]; }
      out.pictures += 1;
      if (createHash('sha256').update(rgb).digest('hex').slice(0, 16) === theirs[1]) out.same += 1; else out.other.push(step);
    }
  }
  return out;
}
let pointer = { x: 0, y: 0, down: 0 };

let bad = 0;
for (const name of names) {
  pointer = { x: 0, y: 0, down: 0 };
  const r = await play(name);
  if (r.skipped) { console.log(`${name}: not run here (${r.skipped})`); continue; }
  const n = held.scripts[name].numbers;
  // the pictures the port is known to draw differently: under a shake, and with its own card of controls
  const known = n.frames_equal_inside + n.frames_under_card;
  const ok = r.pictures === n.frames && r.other.length === known && r.soundOther.length === 0 && r.cuesSame === r.cues;
  if (!ok) bad += 1;
  console.log(`${ok ? 'same ' : 'OTHER'} ${name}: ${r.steps} steps, ${r.pictures} pictures, ${r.same} the original's in every pixel, ${r.other.length} others (${known} known: ${JSON.stringify(r.other)}), sound in ${r.soundSteps} steps${r.soundOther.length ? `, not as the original in ${JSON.stringify(r.soundOther)}` : ' as in the original'}${cuesDir ? `, ${r.cuesSame} of ${r.cues} cues the desktop's samples` : ''}`);
}
console.log(bad ? `${bad} scripts play differently in the web player` : 'the web player plays the scripts as the original');
process.exit(bad ? 1 : 0);
