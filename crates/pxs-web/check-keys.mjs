// Checks what the two web pages (the player of an export, and the site's frame) do with keys, the wheel and the save of a
// game, as far as it needs no browser: crates/pxs-export/web/glide.js.
//
//   node crates/pxs-web/check-keys.mjs
import assert from "node:assert/strict";
import { gamepad, keyboard, turned, writes } from "../pxs-export/web/glide.js";

const e = (key, code, more) => ({ key, code, getModifierState: () => false, ...more });

// Shift and /, in either order: what went down comes up
{
  const k = keyboard();
  assert.equal(k.name(e("Shift", "ShiftLeft"), true), "shift");
  assert.equal(k.name(e("?", "Slash"), true), "?");
  assert.equal(k.name(e("Shift", "ShiftLeft"), false), "shift");
  assert.equal(k.name(e("/", "Slash"), false), "?", "Shift first");
  assert.equal(k.name(e("?", "Slash"), true), "?");
  assert.equal(k.name(e("?", "Slash"), false), "?", "the sign first");
  assert.equal(k.name(e("/", "Slash"), true), "/", "and nothing is left of it");
  assert.equal(k.name(e("?", "Slash"), true), "/", "held on while Shift comes down: the same key");
  k.clear();
  assert.equal(k.name(e("?", "Slash"), true), "?", "the window lost the focus: nobody holds anything");
}
// the names
{
  const k = keyboard();
  for (const [key, name] of [["ArrowLeft", "left"], [" ", "space"], ["Enter", "enter"], ["Escape", "escape"], ["Backspace", "backspace"], ["A", "a"], ["F1", "f1"], ["F12", "f12"], ["ß", "ß"], ["Tab", ""], ["Control", ""], ["AudioVolumeUp", ""], ["Dead", ""]]) {
    assert.equal(k.name(e(key, key), true), name, key);
  }
}
// what writes
assert.ok(writes(e("a")) && writes(e("Ä")) && writes(e(" ")) && writes(e("字")));
assert.ok(!writes(e("Enter")) && !writes(e("c", "KeyC", { ctrlKey: true })) && !writes(e("c", "KeyC", { metaKey: true })));
assert.ok(writes(e("@", "KeyQ", { ctrlKey: true, altKey: true, getModifierState: (m) => m === "AltGraph" })));
// the wheel, in notches: up is more, whatever the browser counts in
assert.deepEqual([{ deltaY: -100, deltaMode: 0 }, { deltaY: 3, deltaMode: 1 }, { deltaY: 1, deltaMode: 2 }].map(turned), [1, -1, -1]);
assert.equal(turned({}) + 0, 0);
// the gamepads: each has its number as long as it is there (what they do in a game: crates/pxs-runtime/src/input.rs)
{
  const button = (on) => ({ pressed: on, value: on ? 1 : 0 });
  const one = (index, down, axes = [0, 0]) => ({ index, connected: true, mapping: "standard", axes, buttons: Array.from({ length: 16 }, (_, i) => button(down.includes(i))) });
  let there = [], said = [];
  Object.defineProperty(globalThis, "navigator", { configurable: true, value: { getGamepads: () => there } });
  const pads = gamepad({ button: (n, d) => said.push(`${n}${d ? "+" : "-"}`), pad: (n, x, y, is) => (is ? (x || y) && said.push(`${n} leans ${x} ${y}`) : said.push(`gone ${n}`)) });
  const after = (...now) => ((there = now), (said = []), pads.read(), said);
  assert.deepEqual(after(one(3, [0])), ["pad1:a+"], "whatever number the browser has for it, it is the first");
  assert.deepEqual(after(one(3, [0]), null, one(5, [1])), ["pad2:b+"]);
  assert.deepEqual(after(one(3, []), one(5, [1], [1, 0])), ["pad1:a-", "2 leans 1 0"]);
  assert.deepEqual(after(one(3, [15]), one(5, [1])), ["pad1:right+"]);
  assert.deepEqual(after(one(5, [1])), ["gone 1"], "the second stays the second");
  assert.deepEqual(after(one(5, []), one(9, [9, 10, 15])), ["pad2:b-", "pad1:start+", "pad1:right+"], "who comes next takes the place that is free, with nothing held on it");
}
console.log("check-keys: fine");
