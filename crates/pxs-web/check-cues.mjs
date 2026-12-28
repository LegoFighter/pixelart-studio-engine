// Checks that the web player makes the same samples as the desktop: it runs the built web player
// (crates/pxs-export/web/) in Node, lets a game play the sixteen effects of our small pixel games
// (require("pixelcore").SOUNDS), and holds each cue's samples
// against the golden hashes of crates/pxs-runtime/tests/synth.rs (which `cargo test` holds the native build against).
//
//   node crates/pxs-web/check-cues.mjs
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

// the golden table of the tests: ("jump", 5733, 0x6786954e41be0844),
const tests = readFileSync(here("../pxs-runtime/tests/synth.rs"), "utf8");
const golden = [...tests.matchAll(/^    \("(\w+)", (\d+), 0x([0-9a-f]{16})\),$/gm)].map((m) => [m[1], Number(m[2]), m[3]]);
if (golden.length !== 16) throw new Error(`expected sixteen golden hashes in tests/synth.rs, found ${golden.length}`);

const enc = new TextEncoder();
const put = (bytes) => {
  const p = M._pxs_alloc(bytes.length);
  M.HEAPU8.set(bytes, p);
  return p;
};
const file = (path, text) => {
  const pb = enc.encode(path), data = enc.encode(text);
  const pp = put(pb), dp = put(data);
  M._pxs_file(pp, pb.length, dp, data.length);
  M._pxs_free(pp, pb.length);
  M._pxs_free(dp, data.length);
};
file("game.json", JSON.stringify({ name: "Cues", width: 64, height: 32 }));
file(
  "scripts/main.lua",
  `local names = { ${golden.map(([n]) => `"${n}"`).join(", ")} }
   for n, voices in pairs(require("pixelcore").SOUNDS) do sound.define(n, voices) end
   function init() for _, n in ipairs(names) do sound.sfx(n) end end`,
);
if (M._pxs_start() !== 0) throw new Error("the game did not start");
M._pxs_run(1 / 60);
const p = M._pxs_events(), n = M._pxs_out_len();
const ev = JSON.parse(new TextDecoder().decode(M.HEAPU8.slice(p, p + n)));
if (ev.error) throw new Error(ev.error);

// FNV-1a over the samples' bytes, as the tests hash them
const hash = (bytes) => {
  let h = 0xcbf29ce484222325n;
  for (const b of bytes) h = ((h ^ BigInt(b)) * 0x100000001b3n) & 0xffffffffffffffffn;
  return h.toString(16).padStart(16, "0");
};
const cues = (ev.sounds || []).filter((s) => s.cue !== undefined);
let bad = cues.length === 16 ? 0 : 1;
if (bad) console.log(`expected sixteen cues, the game made ${cues.length}`);
for (const [i, s] of cues.entries()) {
  const [name, len, want] = golden[i] ?? [];
  const at = M._pxs_cue(s.cue);
  const got = at ? hash(M.HEAPU8.subarray(at, at + s.samples * 4)) : "no samples";
  const same = s.name === name && s.samples === len && s.rate === 44100 && got === want;
  if (!same) bad += 1;
  console.log(`${same ? "same " : "OTHER"}  ${s.name.padEnd(8)} ${String(s.samples).padStart(6)} samples  ${got}`);
}
console.log(bad ? `${bad} of the cues differ from the desktop's` : "the web player's sixteen cues are the desktop's, sample for sample");
process.exit(bad ? 1 : 0);
