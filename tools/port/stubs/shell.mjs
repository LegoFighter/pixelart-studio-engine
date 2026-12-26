// The browser shell of our pixel games without a page. It is the shell's own logic as far as a player's hands reach
// it, and nothing of its looks: which key is which button, what the keys of the shell itself do (R starts again with
// a click, M mutes, ? and H open the card of controls, Escape closes it), how the pointer becomes a press, and the
// fixed step that hands the game its input and then forgets what was pressed. The runner drives it with a script's
// events (port.key, port.pointer, port.step, port.draw); the best score lies in the page's storage as it does on the
// site.
// The games' own synthesizer, as it is: it plays into the page's audio, which hook.mjs replaced by a silent one.
// Every voice it is asked for is noted with its numbers as it hands them to the browser (a tone: wave, pitch, slide,
// length, loudness, delay; a burst of noise: length, loudness, the middle of its band, delay), unless it is muted.
const { RetroAudio } = await import(`${process.env.ORIGINALS}/packages/pixel-core/src/audio.ts`);
const voices = [];
const tone = RetroAudio.prototype.tone, noise = RetroAudio.prototype.noise;
RetroAudio.prototype.tone = function (freq, dur, wave = 'triangle', gain = 0.09, slideTo, delay = 0) {
  if (!this.muted) voices.push({ wave, freq: Math.max(40, freq), to: slideTo && slideTo > 20 ? slideTo : null, dur, vol: gain, delay });
  return tone.call(this, freq, dur, wave, gain, slideTo, delay);
};
RetroAudio.prototype.noise = function (dur, gain = 0.06, filterFreq = 1200, delay = 0) {
  if (!this.muted) voices.push({ wave: 'noise', dur, vol: gain, filter: filterFreq, delay });
  return noise.call(this, dur, gain, filterFreq, delay);
};

const store = () => globalThis.localStorage;

export function loadBest(slug) {
  const n = Number(store().getItem(`best.${slug}`));
  return Number.isFinite(n) && n > 0 ? n : 0;
}

export function saveBest(slug, score) {
  const best = Math.max(loadBest(slug), Math.floor(score));
  store().setItem(`best.${slug}`, String(best));
  return best;
}

export function createPixelShell(_element, _ctx, cfg) {
  const w = cfg.width ?? 384, h = cfg.height ?? 216;
  const audio = new RetroAudio();
  const held = new Set(), pressed = new Set(), released = new Set();
  const pointer = { x: Math.floor(w / 2), y: Math.floor(h / 2), inside: false, down: false, justPressed: false, justReleased: false, rightPressed: false, rightDown: false };
  const port = { cfg, audio, help: false, steps: 0, voices: () => voices.splice(0) };

  // a key goes down (`key` is what it types, `code` where it lies) or up
  port.key = (code, down, key = '') => {
    if (!down) {
      if (held.has(code)) { held.delete(code); released.add(code); }
      return;
    }
    if (key === '?' || code === 'KeyH') { port.help = !port.help; return; }
    if (code === 'Escape' && port.help) { port.help = false; return; }
    if (code === 'KeyM') { audio.toggleMute(); return; }
    if (code === 'KeyR' && cfg.onRestart) { cfg.onRestart(); audio.play('click', 1.1); return; }
    if (port.help) port.help = false;
    if (!held.has(code)) pressed.add(code);
    held.add(code);
  };

  // the pointer, in the game's own pixels: 'move', 'down' or 'up' with the button (0 left, 2 right). While the card
  // of controls is open it lies over the picture: a press closes it and never reaches the game.
  port.pointer = (what, x, y, button = 0) => {
    pointer.x = Math.max(0, Math.min(w - 1, Math.floor(x)));
    pointer.y = Math.max(0, Math.min(h - 1, Math.floor(y)));
    pointer.inside = true;
    if (what === 'down') {
      if (port.help) { port.help = false; return; }
      if (button === 2) { pointer.rightPressed = true; pointer.rightDown = true; return; }
      pointer.down = true;
      pointer.justPressed = true;
    } else if (what === 'up' && button !== 2) {
      pointer.down = false;
      pointer.justReleased = true;
    } else if (what === 'up') pointer.rightDown = false;
  };

  // the window lost the focus: everything held goes up
  port.blur = () => { held.clear(); pointer.down = false; pointer.rightDown = false; };

  port.step = () => {
    const has = (set, ...codes) => codes.some((c) => set.has(c));
    cfg.onStep(1 / 60, {
      held: new Set(held), pressed: new Set(pressed), released: new Set(released), pointer: { ...pointer },
      left: has(held, 'ArrowLeft', 'KeyA'), right: has(held, 'ArrowRight', 'KeyD'),
      up: has(held, 'ArrowUp', 'KeyW'), down: has(held, 'ArrowDown', 'KeyS'),
      a: has(held, 'Space', 'KeyZ', 'KeyJ', 'Enter'), aPressed: has(pressed, 'Space', 'KeyZ', 'KeyJ', 'Enter'),
      b: has(held, 'KeyX', 'KeyK', 'ShiftLeft', 'ShiftRight'), bPressed: has(pressed, 'KeyX', 'KeyK', 'ShiftLeft', 'ShiftRight'),
    }, audio);
    pressed.clear();
    released.clear();
    pointer.justPressed = false;
    pointer.justReleased = false;
    pointer.rightPressed = false;
    port.steps += 1;
  };

  port.draw = (surface) => { surface.setOffset(0, 0); cfg.onDraw(surface, 'en'); };

  globalThis.__port = port;
  return () => {};
}
