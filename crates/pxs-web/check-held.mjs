// Checks that the web player makes the same held sounds (sound.hold) as the desktop: it runs the built web player
// (crates/pxs-export/web/) in Node, plays the scenes of crates/pxs-runtime/tests/data/held.lua and holds their samples against
// the golden hashes of crates/pxs-runtime/tests/hold.rs (which `cargo test` holds the native build against). Then it
// says what they cost here.
//
//   node crates/pxs-web/check-held.mjs
//
// It needs Node and nothing else: no package, no network, no sound device.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const { default: pxsPlayer } = await import("../pxs-export/web/pxs-web.js");
const wasm = readFileSync(here("../pxs-export/web/pxs_web.wasm"));
const M = await pxsPlayer({
  instantiateWasm: (imports, done) => {
    WebAssembly.instantiate(wasm, imports).then((r) => done(r.instance, r.module));
    return {};
  },
});

// the golden table of the tests: ("wind", 0x0b48_eac4_4f0a_8c72),
const tests = readFileSync(here("../pxs-runtime/tests/hold.rs"), "utf8");
const golden = [...tests.matchAll(/^    \("(\w+)", 0x([0-9a-f_]{19})\),$/gm)].map((m) => [m[1], m[2].replaceAll("_", "")]);
if (golden.length !== 3) throw new Error(`expected three golden hashes in tests/hold.rs, found ${golden.length}`);

const enc = new TextEncoder();
const file = (path, text) => {
  const [pp, dp] = [enc.encode(path), enc.encode(text)].map((b) => {
    const p = M._pxs_alloc(b.length);
    M.HEAPU8.set(b, p);
    return [p, b.length];
  });
  M._pxs_file(...pp, ...dp);
  M._pxs_free(...pp);
  M._pxs_free(...dp);
};
const game = (main) => {
  file("game.json", JSON.stringify({ name: "Held", width: 16, height: 16 }));
  file("scripts/main.lua", main);
  if (M._pxs_start() !== 0) throw new Error("the game did not start");
};
const events = () => {
  const p = M._pxs_events(), n = M._pxs_out_len();
  const ev = JSON.parse(new TextDecoder().decode(M.HEAPU8.slice(p, p + n)));
  if (ev.error || ev.log?.length) throw new Error(ev.error || ev.log.join(" / "));
  return ev;
};

const N = 735; // (a picture's)
let bad = 0;
for (const [name, want] of golden) {
  game(`SCENE = "${name}"\n` + readFileSync(here("../pxs-runtime/tests/data/held.lua"), "utf8"));
  // (FNV-1a, in two halves of 32 bits)
  let lo = 0x84222325, hi = 0xcbf29ce4, held = false;
  for (let i = 0; i < 120; i++) {
    M._pxs_run(1 / 60);
    held ||= events().sounds.some((s) => s.hold);
    const p = held ? M._pxs_held(N) : 0;
    for (const b of p ? M.HEAPU8.subarray(p, p + N * 8) : new Uint8Array(N * 8)) {
      lo = (lo ^ b) >>> 0;
      const l = lo * 0x1b3;
      hi = (Math.imul(hi, 0x1b3) + Math.floor(l / 0x100000000) + (lo << 8)) >>> 0;
      lo = l >>> 0;
    }
  }
  const is = hi.toString(16).padStart(8, "0") + lo.toString(16).padStart(8, "0");
  if (is !== want) bad += 1;
  console.log(`${is === want ? "same " : "OTHER"}  ${name.padEnd(8)} ${is}`);
}

// as many as there may be, all of them moving in every step
game(`function init() all = {} for i = 1, 8 do all[i] = sound.hold({ { wave = "noise", filter = 300 * i }, { wave = "noise", filter = 900 * i }, { wave = "sine", freq = 60 * i }, { wave = "sawtooth", freq = 50 * i } }) end end
      function update() for i, w in ipairs(all) do w:set({ volume = 1 + math.sin(game.time + i), pitch = 1 + 0.1 * math.sin(game.time), side = math.sin(game.time * i) }) end end`);
const times = [];
for (let i = 0; i < 600; i++) {
  M._pxs_run(1 / 60);
  events();
  const t = performance.now();
  M._pxs_held(N);
  times.push(performance.now() - t);
}
times.sort((a, b) => a - b);
console.log(`8 sounds of 4 voices: ${(times[300] * 1000).toFixed(0)} µs a picture (longest ${times.at(-1).toFixed(2)} ms)`);
console.log(bad ? `${bad} of the scenes differ from the desktop's` : "what the web player holds is the desktop's, sample for sample");
process.exit(bad ? 1 : 0);
