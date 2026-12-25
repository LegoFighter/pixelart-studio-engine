// Turns what a pilot wants into the events of a script. A pilot (games/<game>.pilot.mjs) looks at the running
// original before each step and says what it wants, in the shell's own words:
//
//   left, right, up, down   held while true (the arrow keys)
//   a                       button A (Space): the number of steps to hold it from now
//   b                       button B (KeyX): pressed for one step
//   keys                    any other keys held while named: ['KeyW', 'ShiftLeft']
//   pointer                 { x, y, down, right }: where the pointer is (the game's pixels), whether its left button
//                           is held, and `right: true` for one click of the right button
//
// driver(send) returns the function to call before each step with (step, want): it presses and lets go what
// differs from the step before through send(event), an event being a script's `[step, 'key', code, down]` or
// `[step, 'pointer', what, x, y, button]`. Its .release(step) lets go of everything.
const HELD = { left: 'ArrowLeft', right: 'ArrowRight', up: 'ArrowUp', down: 'ArrowDown' };

export function driver(send) {
  const down = new Set();
  let aUp = 0, at = null, pressed = false;
  const key = (step, code, on) => { if (on !== down.has(code)) { send([step, 'key', code, on ? 1 : 0]); if (on) down.add(code); else down.delete(code); } };
  const drive = (step, want) => {
    for (const [name, code] of Object.entries(HELD)) key(step, code, !!want[name]);
    if (down.has('Space') && step >= aUp) key(step, 'Space', false);
    else if (want.a && !down.has('Space')) { key(step, 'Space', true); aUp = step + want.a; }
    if (down.has('KeyX')) key(step, 'KeyX', false); else if (want.b) key(step, 'KeyX', true);
    const more = new Set(want.keys ?? []);
    for (const code of [...down]) if (!more.has(code) && !Object.values(HELD).includes(code) && code !== 'Space' && code !== 'KeyX') key(step, code, false);
    for (const code of more) key(step, code, true);
    const p = want.pointer;
    if (p) {
      if (!at || at.x !== p.x || at.y !== p.y) send([step, 'pointer', 'move', p.x, p.y, 0]);
      at = { x: p.x, y: p.y };
      if (!!p.down !== pressed) { send([step, 'pointer', p.down ? 'down' : 'up', p.x, p.y, 0]); pressed = !!p.down; }
      if (p.right) { send([step, 'pointer', 'down', p.x, p.y, 2]); send([step, 'pointer', 'up', p.x, p.y, 2]); }
    }
  };
  drive.release = (step) => {
    for (const code of [...down]) key(step, code, false);
    if (pressed && at) { send([step, 'pointer', 'up', at.x, at.y, 0]); pressed = false; }
  };
  return drive;
}

/** Mulberry32, the games' own generator: the random numbers of a pilot, from its seed. */
export function rng(seed) {
  let s = seed | 0;
  return () => { s = (s + 0x6d2b79f5) | 0; let t = Math.imul(s ^ (s >>> 15), 1 | s); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}
