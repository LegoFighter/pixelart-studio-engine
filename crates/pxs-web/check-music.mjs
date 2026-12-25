// Checks that the web player makes the same music as the desktop: it runs the built web player
// (crates/pxs-export/web/) in Node, plays the four tunes of examples/music-box and the medley of
// crates/pxs-runtime/tests/data/medley.lua (changes at the bar line, fades, channels up and down), and holds their
// samples against the golden hashes of crates/pxs-runtime/tests/music.rs (which `cargo test` holds the native build
// against). Then it says what the music costs here: the time a piece of it takes, and the memory.
//
//   node crates/pxs-web/check-music.mjs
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

// the golden table of the tests: ("calm", 2_116_864, 0x0b48_eac4_4f0a_8c72),
const tests = readFileSync(here("../pxs-runtime/tests/music.rs"), "utf8");
const golden = [...tests.matchAll(/^    \("(\w+)", ([\d_]+), 0x([0-9a-f_]{19})\),$/gm)].map((m) => [m[1], Number(m[2].replaceAll("_", "")), m[3].replaceAll("_", "")]);
if (golden.length !== 5) throw new Error(`expected five golden hashes in tests/music.rs, found ${golden.length}`);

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
const events = () => {
  const p = M._pxs_events(), n = M._pxs_out_len();
  const ev = JSON.parse(new TextDecoder().decode(M.HEAPU8.slice(p, p + n)));
  if (ev.error) throw new Error(ev.error);
  if (ev.log?.length) throw new Error(`the log says: ${ev.log.join(" / ")}`);
  return ev;
};
const game = (main) => {
  file("game.json", JSON.stringify({ name: "Music", width: 64, height: 32 }));
  file("scripts/songs.lua", readFileSync(here("../../examples/music-box/scripts/songs.lua"), "utf8"));
  file("scripts/main.lua", main);
  if (M._pxs_start() !== 0) throw new Error("the game did not start");
};

// FNV-1a over the samples' bytes, as the tests hash them (in two halves of 32 bits: a BigInt a byte takes minutes)
const hasher = () => {
  let lo = 0x84222325, hi = 0xcbf29ce4;
  return {
    add(bytes) {
      for (const b of bytes) {
        lo = (lo ^ b) >>> 0;
        // times 0x100000001b3 = 2^40 + 0x1b3
        const l = lo * 0x1b3;
        hi = (Math.imul(hi, 0x1b3) + Math.floor(l / 0x100000000) + (lo << 8)) >>> 0;
        lo = l >>> 0;
      }
    },
    get: () => hi.toString(16).padStart(8, "0") + lo.toString(16).padStart(8, "0"),
  };
};

const PIECE = 2048; // (what player.js asks for at a time)
let bad = 0;
const times = [];
const pull = (n, h) => {
  const t = performance.now();
  const p = M._pxs_music(n, 0);
  const took = performance.now() - t;
  if (n === PIECE) times.push(took);
  // (no music, as at the end of the medley: silence)
  h.add(p ? M.HEAPU8.subarray(p, p + n * 4) : new Uint8Array(n * 4));
  return took;
};
for (const [name, len, want] of golden) {
  const h = hasher();
  times.length = 0;
  let first = 0;
  if (name === "medley") {
    game(readFileSync(here("../pxs-runtime/tests/data/medley.lua"), "utf8"));
    for (let i = 0; i < len / 735; i++) {
      M._pxs_run(1 / 60);
      events();
      pull(735, h);
    }
  } else {
    game(`for name, song in pairs(require("songs")) do music.define(name, song) end
          function init() music.play("${name}") end`);
    // (the time until the first quarter of a second is there: the step that starts the song, and its first six pieces)
    const t = performance.now();
    M._pxs_run(1 / 60);
    first = performance.now() - t;
    if (events().sounds?.[0]?.music !== name) throw new Error(`${name} did not begin`);
    for (let left = len; left > 0; left -= PIECE) {
      const took = pull(Math.min(PIECE, left), h);
      if (len - left < 6 * PIECE) first += took;
    }
  }
  const same = h.get() === want;
  if (!same) bad += 1;
  let cost = "";
  if (times.length) {
    times.sort((a, b) => a - b);
    const sum = times.reduce((a, b) => a + b, 0);
    cost = `  ${((sum / len) * 735 * 1000).toFixed(0).padStart(3)} µs a picture, a piece ${times[times.length >> 1].toFixed(2)} ms (longest ${times.at(-1).toFixed(2)}), starts in ${first.toFixed(1)} ms`;
  }
  console.log(`${same ? "same " : "OTHER"}  ${name.padEnd(8)} ${String(len).padStart(8)} samples  ${h.get()}${cost}`);
}
console.log(`memory of the player: ${(M.HEAPU8.length / 1e6).toFixed(1)} MB`);
console.log(bad ? `${bad} of the tunes differ from the desktop's` : "the web player's music is the desktop's, sample for sample");
process.exit(bad ? 1 : 0);
