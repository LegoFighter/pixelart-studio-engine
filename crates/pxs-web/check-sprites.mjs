// Checks that a page gets a game's sprites out of the built web player (crates/pxs-export/web/): it runs it in Node with a
// small game of two sprites, reads the bytes of `pxs_sprites` as the page does, and looks at the pixels.
//
//   node crates/pxs-web/check-sprites.mjs                    the check
//   node crates/pxs-web/check-sprites.mjs <game> <file>      the bytes of a game's folder, written to a file
//
// It needs Node and nothing else: no package, no network.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { inflateSync } from "node:zlib";

const here = (p) => fileURLToPath(new URL(p, import.meta.url));
const { default: pxsPlayer } = await import("../pxs-export/web/pxs-web.js");
const enc = new TextEncoder();
const [folder, out] = process.argv.slice(2);

// What a page gets from this one of the two builds: all the bytes, the JSON, and each animation's PNG.
const from = async (build, files) => {
  const wasm = readFileSync(here("../pxs-export/web/" + build));
  const M = await pxsPlayer({
    instantiateWasm: (imports, done) => {
      WebAssembly.instantiate(wasm, imports).then((r) => done(r.instance, r.module));
      return {};
    },
  });
  const put = (bytes) => {
    const p = M._pxs_alloc(bytes.length);
    M.HEAPU8.set(bytes, p);
    return p;
  };
  for (const [path, data] of files) {
    const pb = enc.encode(path);
    const pp = put(pb), dp = put(data);
    M._pxs_file(pp, pb.length, dp, data.length);
    M._pxs_free(pp, pb.length);
    M._pxs_free(dp, data.length);
  }
  if (M._pxs_start() !== 0) {
    const p = M._pxs_events();
    throw new Error("the game did not start: " + new TextDecoder().decode(M.HEAPU8.slice(p, p + M._pxs_out_len())));
  }
  M._pxs_run(1 / 60);
  const p = M._pxs_sprites();
  const view = new DataView(M.HEAPU8.buffer);
  const all = M.HEAPU8.slice(p, p + 4 + view.getUint32(p, true));
  const words = view.getUint32(p + 4, true);
  const { sprites } = JSON.parse(new TextDecoder().decode(all.slice(8, 8 + words)));
  const png = (a) => Buffer.from(all.slice(8 + words + a.at, 8 + words + a.at + a.size));
  return { all, sprites, png, rest: all.length - 8 - words };
};

// The pixels of a PNG as the engine writes them: eight bits of red, green, blue and alpha.
const pixels = (png) => {
  if (png.subarray(0, 8).toString("latin1") !== "\x89PNG\r\n\x1a\n") throw new Error("this is no PNG");
  let w, h, data = [];
  for (let at = 8; at < png.length; ) {
    const n = png.readUInt32BE(at), kind = png.toString("latin1", at + 4, at + 8), body = png.subarray(at + 8, at + 8 + n);
    if (kind === "IHDR") [w, h] = [body.readUInt32BE(0), body.readUInt32BE(4)];
    if (kind === "IHDR" && (body[8] !== 8 || body[9] !== 6)) throw new Error("not eight bits of RGBA");
    if (kind === "IDAT") data.push(body);
    at += 12 + n;
  }
  const raw = inflateSync(Buffer.concat(data)), row = w * 4, px = Buffer.alloc(row * h);
  for (let y = 0; y < h; y++) {
    const how = raw[y * (row + 1)];
    for (let x = 0; x < row; x++) {
      const a = x < 4 ? 0 : px[y * row + x - 4], b = y ? px[(y - 1) * row + x] : 0, c = x < 4 || !y ? 0 : px[(y - 1) * row + x - 4];
      const near = [a, b, c].reduce((m, v) => (Math.abs(a + b - c - v) < Math.abs(a + b - c - m) ? v : m), a);
      px[y * row + x] = raw[y * (row + 1) + 1 + x] + [0, a, b, (a + b) >> 1, near][how];
    }
  }
  return { w, h, at: (x, y) => px.toString("hex", y * row + x * 4, y * row + x * 4 + 4) };
};

if (folder) {
  const files = readdirSync(folder, { recursive: true, withFileTypes: true })
    .filter((f) => f.isFile())
    .map((f) => join(f.parentPath, f.name))
    .filter((f) => /\.(json|lua)$/.test(f))
    .map((f) => [f.slice(join(folder, "/").length), readFileSync(f)]);
  const { all, sprites } = await from("pxs_web.wasm", files);
  if (out) writeFileSync(out, all);
  console.log(`${all.length} bytes: ${sprites.map((s) => s.name).join(", ")}`);
  process.exit(0);
}

const files = [
  ["game.json", { name: "Sprites", width: 64, height: 32 }],
  [
    "scripts/sprites.lua",
    `sprite.sheet("arrow", { w = 8, h = 4, dirs = 2, mirror = true,
       anims = { fly = { frames = 3, fps = 12, loop = false } },
       draw = function(f) gfx.rect(f.frame, f.dir, 1, 1, "#ff8000") end })
     sprite.art("dot", { "a" }, { a = "#00ff00" })`,
  ],
].map(([path, data]) => [path, enc.encode(typeof data === "string" ? data : JSON.stringify(data))]);

let bad = 0;
const same = (what, got, want) => {
  const is = JSON.stringify(got) === JSON.stringify(want);
  if (!is) bad += 1;
  console.log(`${is ? "same " : "OTHER"}  ${what}${is ? "" : `: ${JSON.stringify(got)}, and not ${JSON.stringify(want)}`}`);
};
let first;
for (const build of ["pxs_web.wasm", "pxs_web.simd.wasm"]) {
  const { all, sprites, png, rest } = await from(build, files);
  const told = sprites.map((s) => ({ ...s, anims: s.anims.map(({ at, size, ...a }) => a) }));
  same(`${build}: what is told of the sprites`, told, [
    { anchor: [4, 3], anims: [{ fps: 12, frames: 3, loop: false, name: "fly" }], cell: [8, 4], dirs: 2, name: "arrow" },
    { anchor: told[1]?.anchor, anims: [{ fps: told[1]?.anims[0].fps, frames: 1, loop: true, name: told[1]?.anims[0].name }], cell: [1, 1], dirs: 1, name: "dot" },
  ]);
  const anims = sprites.flatMap((s) => s.anims);
  same(`${build}: the PNGs lie one after the other`, anims.map((a) => a.at), anims.map((_, i) => anims.slice(0, i).reduce((n, a) => n + a.size, 0)));
  same(`${build}: nothing is left over`, rest, anims.reduce((n, a) => n + a.size, 0));
  const fly = pixels(png(anims[0])), dot = pixels(png(anims[1]));
  same(`${build}: a row a side, a column a frame`, [fly.w, fly.h, dot.w, dot.h], [24, 8, 1, 1]);
  const want = [], got = [];
  for (let y = 0; y < 8; y++)
    for (let x = 0; x < 24; x++) {
      const frame = Math.floor(x / 8) + 1;
      want.push((y === 0 && x % 8 === frame) || (y === 4 && x % 8 === 7 - frame) ? "ff8000ff" : "00000000");
      got.push(fly.at(x, y));
    }
  same(`${build}: the pixels, and the mirrored side's`, got.join() === want.join() && dot.at(0, 0), "00ff00ff");
  first ??= Buffer.from(all).toString("hex");
  same(`${build}: the same bytes`, Buffer.from(all).toString("hex") === first, true);
}
console.log(bad ? `${bad} things are not as they should be` : "a page gets the sprites, pixel for pixel");
process.exit(bad ? 1 : 0);
