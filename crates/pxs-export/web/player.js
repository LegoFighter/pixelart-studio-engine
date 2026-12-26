// The web player of a game made with the pixelart.studio Engine. The game runs in the engine's runtime compiled to
// WebAssembly (pxs-web.js, pxs_web.wasm); this file hands it the game's files from data/ and what the game saved in
// this browser, sends keys, touches and the mouse, calls it from each animation frame with the real time passed (it
// runs the game's fixed steps of 1/60 s), draws its pictures on the canvas at a whole scale, plays the sounds the game
// asks for with Web Audio, pauses when the page is hidden or loses the focus, and keeps the save. The sounds are the
// game's own files (game.json "sounds"), or cues the game makes in code (sound.synth, sound.sfx): those the runtime
// renders itself, so they are the same samples here as in the desktop player, and this file only plays them. The music
// a game makes in code (music.play) and the sounds it holds (sound.hold) come from the runtime too, a quarter and a tenth
// of a second ahead of what is heard.
//
// The page may run in a sandboxed frame (pixelart.studio plays a posted game so: <iframe sandbox="allow-scripts
// allow-pointer-lock">), where touching localStorage throws. Every use of the storage is in try/catch; the save and
// the mute then live in memory for as long as the page is open.
import pxsPlayer from "./pxs-web.js";
import { fitted, glider } from "./glide.js";

const KEYS = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down", " ": "space", Enter: "enter", Escape: "escape", Backspace: "backspace" };
const STOP = new Set(["left", "right", "up", "down", "space", "backspace"]); // keys the page must not scroll with
const DIRS = ["left", "right", "up", "down"];
// keys that never start or wake the game: moving the focus, and what alt-tab and its kind leave behind
const ASIDE = new Set(["Tab", "Shift", "Control", "Alt", "AltGraph", "Meta", "OS", "CapsLock"]);

function keyName(e) {
  if (KEYS[e.key]) return KEYS[e.key];
  if (/^F\d+$/.test(e.key)) return e.key.toLowerCase();
  return e.key.length === 1 ? e.key.toLowerCase() : "";
}

// the browser's storage where the page may use it, else memory
const memory = new Map();
function stored(key) {
  try {
    const v = window.localStorage.getItem(key);
    if (v !== null) return v;
  } catch {
    // (a sandboxed frame: no storage)
  }
  return memory.has(key) ? memory.get(key) : null;
}
function store(key, value) {
  memory.set(key, value);
  try {
    window.localStorage.setItem(key, value);
  } catch {
    // (no storage, or it is full: memory keeps it while the page is open)
  }
}

export async function start(root) {
  // on a page of ours: the page says how large the game stands and has the two buttons itself (#bare), so nothing is
  // shown here but the game, and what it says when it breaks. It speaks to this frame in messages: {t: "fill", on},
  // {t: "again"}, {t: "mute", on}, {t: "on"} (one of the page's buttons was pressed, which took the focus from the
  // game: it goes on), {t: "look"}; the frame says {t: "here", muted} once it hears them. When the game offers its
  // result for sharing (game.share), and after a "look", the frame says {t: "seen", text, w, h, pixels}: the plain picture
  // as it stands, 4 bytes a pixel, with the game's sentence, or null after a "look"; {t: "seen", text: ""}: no longer.
  const here = root.hasAttribute("data-here") && window.parent !== window;
  root.toggleAttribute("data-bare", here && window.location.hash === "#bare");
  const stage = root.querySelector(".stage");
  const canvas = root.querySelector("canvas");
  const gate = root.querySelector(".gate");
  const resume = root.querySelector(".resume");
  const foot = root.querySelector(".foot");
  const say = root.querySelector(".said");
  const muteBtn = root.querySelector(".mute");
  const restartBtn = root.querySelector(".restart");
  const touch = root.querySelector(".touch");
  const base = new URL("data/", document.baseURI);
  const list = await (await fetch(new URL("manifest.json", base))).json();
  const files = await Promise.all(list.files.map(async (p) => [p, new Uint8Array(await (await fetch(new URL(p, base))).arrayBuffer())]));
  const def = JSON.parse(new TextDecoder().decode(files.find(([p]) => p === "game.json")[1]));
  const M = await pxsPlayer({ locateFile: (f) => new URL(f, import.meta.url).href });
  const put = (bytes) => {
    const p = M._pxs_alloc(bytes.length);
    M.HEAPU8.set(bytes, p);
    return p;
  };
  const enc = new TextEncoder();
  const give = (fn, s) => {
    const b = enc.encode(s), p = put(b);
    fn(p, b.length);
    M._pxs_free(p, b.length);
  };
  for (const [path, data] of files) {
    const pb = enc.encode(path);
    const pp = put(pb), dp = put(data);
    M._pxs_file(pp, pb.length, dp, data.length);
    M._pxs_free(pp, pb.length);
    M._pxs_free(dp, data.length);
  }
  const read = () => {
    const p = M._pxs_events(), n = M._pxs_out_len();
    return n ? JSON.parse(new TextDecoder().decode(M.HEAPU8.slice(p, p + n))) : {};
  };

  // what the game saved in this browser before (pxs.save.<name>), given before it starts
  const saveKey = `pxs.save.${def.name}`;
  const kept = stored(saveKey);
  if (kept) give((p, n) => M._pxs_load_save(p, n), kept);
  // (a page around the player may say the language itself: window.PXS_LANGUAGE)
  if (M._pxs_language) give((p, n) => M._pxs_language(p, n), String(window.PXS_LANGUAGE || navigator.language || "en"));
  if (M._pxs_start() !== 0) {
    say.textContent = "The game could not start: " + (read().error || "");
    return;
  }
  const w = M._pxs_width(), h = M._pxs_height();
  canvas.width = w;
  canvas.height = h;
  const g = canvas.getContext("2d", { alpha: false });
  const img = g.createImageData(w, h);
  const gliding = glider(M, w, h);
  let fill = false, soft = false, glides = false;
  let drawn = [w, h]; // how large a gliding picture, or a soft one, is drawn, in the screen's pixels
  const flat = document.createElement("canvas"), f = flat.getContext("2d", { alpha: false }); // the plain picture, drawn larger
  (flat.width = w), (flat.height = h);
  const plain = () => {
    const [W, H] = soft ? drawn : [w, h];
    if (canvas.width !== W || canvas.height !== H) (canvas.width = W), (canvas.height = H);
    if (!soft) return g.putImageData(img, 0, 0);
    f.putImageData(img, 0, 0);
    g.imageSmoothingEnabled = false;
    g.drawImage(flat, 0, 0, W, H);
  };
  const picture = (ptr) => {
    if (!ptr) return;
    glides = false;
    if (M._pxs_glide()) {
      if ((glides = gliding.take())) return gliding.show(g, ...drawn);
      ptr = M._pxs_frame();
    }
    img.data.set(M.HEAPU8.subarray(ptr, ptr + w * h * 4));
    plain();
  };

  // the size of the picture (glide.js, fitted), the rest is the page's colour
  const fit = () => {
    const dpr = window.devicePixelRatio || 1, was = String([soft, drawn]);
    const at = fitted(w, h, stage.clientWidth * dpr, stage.clientHeight * dpr, fill);
    ({ soft, drawn } = at);
    canvas.style.width = `${at.large[0] / dpr}px`;
    canvas.style.height = `${at.large[1] / dpr}px`;
    canvas.style.imageRendering = soft ? "auto" : "";
    if (glides) gliding.show(g, ...drawn);
    else if (was !== String([soft, drawn])) plain();
    root.style.setProperty("--foot", `${foot.offsetHeight}px`);
    // (is there room for the touch controls under the picture?)
    root.toggleAttribute("data-room", stage.clientHeight - at.large[1] / dpr >= 150);
  };
  fit();
  if (window.ResizeObserver) new ResizeObserver(fit).observe(stage);
  window.addEventListener("resize", fit);

  // the save: written when it changed, at most once a second, and at once when the page pauses or goes
  let waiting = null, savedAt = -Infinity;
  const keepSave = () => {
    if (waiting === null) return;
    store(saveKey, waiting);
    waiting = null;
    savedAt = performance.now();
  };
  const offerSave = (s) => {
    if (typeof s === "string") waiting = s;
    if (waiting !== null && performance.now() - savedAt >= 1000) keepSave();
  };
  window.addEventListener("pagehide", keepSave);

  // sounds: decoded once, on first use, through one gain for the game's own volume (sound.volume, sound.mute) and
  // one for the page's mute
  let audio = null, master = null, mix = null;
  let level = 1;
  let muted = stored("pxs.muted") === "1";
  const buffers = new Map(), loops = new Map(), wanted = new Set();
  const fileOf = (s) => s.file || (def.sounds || {})[s.play || s.loop];
  function buffer(file) {
    if (!buffers.has(file)) {
      const data = files.find(([p]) => p === file);
      buffers.set(file, data ? audio.decodeAudioData(data[1].slice().buffer).catch(() => null) : Promise.resolve(null));
    }
    return buffers.get(file);
  }
  // cues the game made in code, by the runtime's number for them: the samples are fetched from the runtime once and
  // kept as a buffer (the last 64 used), so a cue played often costs nothing after the first time
  const cues = new Map();
  const samples = (s) => {
    const p = M._pxs_cue(s.cue);
    return p && s.samples ? new Float32Array(M.HEAPU8.buffer, p, s.samples).slice() : null;
  };
  function cue(s) {
    let b = cues.get(s.cue);
    if (b) {
      cues.delete(s.cue);
    } else {
      const data = s.data || samples(s);
      if (!data) return;
      b = audio.createBuffer(1, s.samples, s.rate);
      b.getChannelData(0).set(data);
    }
    cues.set(s.cue, b);
    if (cues.size > 64) cues.delete(cues.keys().next().value);
    const src = audio.createBufferSource();
    src.buffer = b;
    out(src, s);
    src.start();
  }
  // a sound goes out as loud as the game says; one from a side as loud in each ear as the runtime says (left, right),
  // mixed to one channel first
  function out(src, s) {
    const gain = audio.createGain();
    gain.gain.value = s.volume ?? 1;
    src.connect(gain);
    if (s.left === undefined) return void gain.connect(mix);
    gain.channelCount = 1;
    gain.channelCountMode = "explicit";
    const ears = audio.createChannelMerger(2);
    for (const [i, loud] of [s.left, s.right].entries()) {
      const ear = audio.createGain();
      ear.gain.value = loud;
      gain.connect(ear);
      ear.connect(ears, 0, i);
    }
    ears.connect(mix);
  }
  // the music made in code: the runtime makes its samples when they are asked for; each piece starts on the sample
  // the one before ends on, and enough of them wait that a picture that takes long tears no hole into the music
  const TUNE = 44100, PIECE = 2048, AHEAD = TUNE / 4;
  let tune = false, upto = 0; // a song has begun; how far the pieces given reach, in samples of the audio's clock
  const pieces = new Set();
  function music() {
    if (!tune || !audio) return;
    const now = Math.ceil(audio.currentTime * TUNE);
    const left = () => Math.max(0, upto - now);
    while (left() < AHEAD) {
      const p = M._pxs_music(PIECE, left());
      if (!p) break;
      if (upto < now) upto = now + PIECE / 2; // (it begins, or a picture took longer than what waited)
      const b = audio.createBuffer(1, PIECE, TUNE);
      b.getChannelData(0).set(new Float32Array(M.HEAPU8.buffer, p, PIECE));
      const src = audio.createBufferSource();
      src.buffer = b;
      src.connect(mix);
      src.start(upto / TUNE);
      src.onended = () => pieces.delete(src);
      pieces.add(src);
      upto += PIECE;
    }
    M._pxs_music(0, left()); // (none: only how much waits, so music.now() says what is heard)
  }
  // the sounds a game holds (sound.hold): pieces as with the music, but fewer of them wait, so what the game does to a
  // sound is heard soon. What was given falls to silence at its end, and with each new piece that fall moves on; so when
  // a picture takes longer than what waited, there is a gap and no click, and from then on more waits.
  const BIT = 1024, FALL = 0.01, LATE = 0.02;
  let holding = false, lasting = null;
  const loudness = () => (muted || paused ? 0 : level);
  function hold() {
    if (!holding || !audio) return;
    const now = audio.currentTime;
    if (!lasting) {
      lasting = { edge: audio.createGain(), loud: audio.createGain(), pieces: new Set(), upto: 0, fall: 0, lead: 0.1, fed: false };
      lasting.edge.gain.value = 0;
      lasting.loud.gain.value = loudness();
      lasting.edge.connect(lasting.loud);
      lasting.loud.connect(audio.destination);
    }
    const h = lasting, late = h.fall - LATE < now;
    if (late && h.fed) h.lead = Math.min(0.3, h.lead * 1.5);
    const from = late ? Math.max(h.upto, Math.ceil((now + LATE) * TUNE)) : h.upto;
    let upto = from;
    while (upto < (now + h.lead) * TUNE) {
      const p = M._pxs_held(BIT);
      if (!p) {
        holding = false;
        break;
      }
      const both = new Float32Array(M.HEAPU8.buffer, p, 2 * BIT);
      const b = audio.createBuffer(2, BIT, TUNE);
      b.getChannelData(0).set(both.subarray(0, BIT));
      b.getChannelData(1).set(both.subarray(BIT));
      const src = audio.createBufferSource();
      src.buffer = b;
      src.connect(h.edge);
      src.start(upto / TUNE);
      src.onended = () => h.pieces.delete(src);
      h.pieces.add(src);
      upto += BIT;
    }
    h.fed = holding;
    if (upto === from) return;
    const g = h.edge.gain;
    if (late) {
      g.setValueAtTime(0, from / TUNE);
      g.linearRampToValueAtTime(1, from / TUNE + FALL);
    } else {
      g.cancelScheduledValues(h.fall);
    }
    h.upto = upto;
    h.fall = upto / TUNE - FALL;
    g.setValueAtTime(1, h.fall);
    g.linearRampToValueAtTime(0, upto / TUNE);
  }
  // how loud they are, within a moment and without a click
  function turn(to) {
    if (!lasting) return;
    const g = lasting.loud.gain, now = audio.currentTime;
    g.cancelScheduledValues(now);
    g.setValueAtTime(g.value, now);
    g.linearRampToValueAtTime(to, now + 0.025);
  }
  const hush = () => {
    turn(0);
    if (lasting) for (const p of lasting.pieces) p.stop(audio.currentTime + 0.03);
    lasting = null;
    holding = false;
  };
  // (what a game asks for before the first click, in init and its first step, waits for the sound to begin)
  const early = [];
  async function sound(s) {
    if (s.level !== undefined) {
      level = s.level;
      if (mix) mix.gain.value = level;
      turn(loudness());
      return;
    }
    if (s.hold !== undefined) {
      holding = true;
      return;
    }
    if (s.music !== undefined) {
      tune = true;
      return;
    }
    if (!audio) {
      if (s.cue !== undefined) s.data = samples(s);
      early.push(s);
      return;
    }
    // (at once, before anything is awaited: the samples are the runtime's only until it is asked the next time)
    if (s.cue !== undefined) return cue(s);
    if (s.stop !== undefined) {
      wanted.delete(s.stop);
      loops.get(s.stop)?.stop();
      loops.delete(s.stop);
      return;
    }
    const file = fileOf(s);
    if (!file) return;
    if (s.loop !== undefined) {
      if (wanted.has(s.loop)) return;
      wanted.add(s.loop);
    }
    const b = await buffer(file);
    // (a loop stopped while it was still being decoded stays stopped)
    if (!b || (s.loop !== undefined && (!wanted.has(s.loop) || loops.has(s.loop)))) return;
    const src = audio.createBufferSource();
    src.buffer = b;
    // (the pitch the game asked for, its jitter in it: faster is higher)
    src.playbackRate.value = s.pitch ?? 1;
    out(src, s);
    if (s.loop !== undefined) {
      src.loop = true;
      loops.set(s.loop, src);
    }
    src.start();
  }
  const stopSounds = () => {
    for (const s of loops.values()) s.stop();
    loops.clear();
    wanted.clear();
    early.length = 0;
    for (const p of pieces) p.stop();
    pieces.clear();
    tune = false;
    upto = 0;
    hush();
  };
  const syncMute = () => {
    muteBtn.setAttribute("aria-pressed", String(muted));
    if (master) master.gain.value = muted ? 0 : 1;
    turn(loudness());
  };

  const send = (name, down) => give((p, n) => M._pxs_key(p, n, down ? 1 : 0), name);
  // a button that is no key, by its name: "mouse:right", "touch:b"
  const button = (name, down) => give((p, n) => M._pxs_button(p, n, down ? 1 : 0), name);

  // running: after the first click; paused: the page was hidden or lost the focus; stopped: the game quit
  let running = false, paused = false, stopped = false, last = 0, raf = 0;
  syncMute();
  // the sound stands still; what is held falls to silence first
  const still = () => {
    const rest = () => paused && audio.suspend().catch(() => {});
    if (!lasting || audio.state !== "running") return rest();
    turn(0);
    const wait = audio.createBufferSource();
    wait.buffer = audio.createBuffer(1, Math.ceil(TUNE * 0.03), TUNE);
    wait.connect(mix);
    wait.onended = rest;
    wait.start();
  };
  const pause = () => {
    if (!running || paused || stopped) return;
    paused = true;
    M._pxs_pause(1);
    resetTouch();
    if (audio) still();
    picture(M._pxs_frame());
    resume.hidden = false;
    keepSave();
  };
  const goOn = () => {
    if (!paused) return;
    paused = false;
    M._pxs_pause(0);
    audio?.resume().catch(() => {});
    turn(loudness());
    resume.hidden = true;
    last = performance.now();
    canvas.focus({ preventScroll: true });
  };
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) pause();
  });
  window.addEventListener("blur", pause);

  // what the game asked for since the last look: sounds, printed lines, its save, an error, the end
  const handle = () => {
    const ev = read();
    for (const s of ev.sounds || []) sound(s);
    for (const l of ev.log || []) console.log(l);
    offerSave(ev.save);
    if (here && typeof ev.share === "string") seen(ev.share);
    say.textContent = ev.error ? "The game stopped: " + ev.error : "";
    return ev;
  };
  const seen = (text) => {
    if (text === "") return window.parent.postMessage({ t: "seen", text }, "*");
    // (a press on the page's button took the focus, so the game may be held: the picture is the game's, without that)
    if (paused) M._pxs_pause(0);
    const p = M._pxs_frame();
    const pixels = M.HEAPU8.slice(p, p + w * h * 4).buffer;
    if (paused) M._pxs_pause(1);
    window.parent.postMessage({ t: "seen", text, w, h, pixels }, "*", [pixels]);
  };
  const tick = (now) => {
    if (stopped) return;
    raf = requestAnimationFrame(tick);
    if (paused) return;
    picture(M._pxs_run(Math.max(0, (now - last) / 1000)));
    last = now;
    const { quit } = handle();
    music();
    hold();
    if (quit) {
      stopped = true;
      hush();
      cancelAnimationFrame(raf);
      keepSave();
    }
  };
  // the stick and the buttons lie under the picture, not over the way into the game
  // (a game that is played with the finger on the picture alone says so, "touch": "tap" in game.json: nothing lies over it)
  // (one that draws buttons of its own on the picture says "touch": "thumbs": it gets the round stick, and the two
  // round buttons only where they lie under the picture and not over it)
  const round = def.touch === "stick" || def.touch === "thumbs";
  let touchOn = false;
  const layTouch = () => {
    const pads = touchOn && def.touch !== "tap";
    root.toggleAttribute("data-stick", round);
    root.toggleAttribute("data-thumbs", def.touch === "thumbs");
    touch.hidden = !pads || !running;
    root.toggleAttribute("data-touch", pads);
    fit();
  };
  const play = () => {
    if (running) return;
    running = true;
    gate.hidden = true;
    layTouch();
    // (at the runtime's own rate, so its samples are played as they are and the music's pieces meet exactly)
    const Audio = window.AudioContext || window.webkitAudioContext;
    try {
      audio = new Audio({ sampleRate: TUNE });
    } catch {
      audio = new Audio();
    }
    master = audio.createGain();
    master.connect(audio.destination);
    mix = audio.createGain();
    mix.gain.value = level;
    mix.connect(master);
    syncMute();
    for (const s of early.splice(0)) sound(s);
    canvas.tabIndex = 0;
    canvas.focus({ preventScroll: true });
    last = performance.now();
    raf = requestAnimationFrame(tick);
  };

  // keys (the whole page is the game's); while paused the first key only lets it go on; a key hides the touch controls
  const key = (down) => (e) => {
    // (shift starts and wakes nothing, but a game that runs may use it as a key)
    if (e.key === "Shift" && running && !paused) return e.repeat || send("shift", down);
    if (ASIDE.has(e.key)) return;
    if (down) showTouch(false);
    if (!running) {
      if (down && !e.repeat && !e.target.closest?.("a, .bar")) {
        e.preventDefault();
        play();
      }
      return;
    }
    if (paused) {
      if (down && !e.repeat) {
        e.preventDefault();
        goOn();
      }
      return;
    }
    const n = keyName(e);
    if (!n) return;
    if (STOP.has(n)) e.preventDefault();
    if (down && e.repeat) return;
    send(n, down);
  };
  window.addEventListener("keydown", key(true));
  window.addEventListener("keyup", key(false));

  // the mouse, in the game's own pixels
  let held = 0;
  const mouse = (e, down) => {
    const r = canvas.getBoundingClientRect();
    if (r.width > 0 && r.height > 0) M._pxs_mouse(((e.clientX - r.left) / r.width) * w, ((e.clientY - r.top) / r.height) * h, down);
  };
  // every finger on the picture by itself (the game's input.touches()); the first of them is the mouse as well, and
  // another one neither moves the mouse nor lets go of it
  const fingers = new Map();
  let holds = null;
  const finger = (e, down) => {
    if (e.pointerType !== "touch") return;
    if (!fingers.has(e.pointerId)) {
      if (!down) return;
      let n = 1;
      while ([...fingers.values()].includes(n)) n++;
      fingers.set(e.pointerId, n);
    }
    const r = canvas.getBoundingClientRect(), n = fingers.get(e.pointerId);
    if (!down) fingers.delete(e.pointerId);
    if (r.width > 0 && r.height > 0) M._pxs_finger(n, ((e.clientX - r.left) / r.width) * w, ((e.clientY - r.top) / r.height) * h, down ? 1 : 0);
  };
  // the left button (and a finger) is the mouse's own "down"; the right and the middle one are buttons by name
  const OTHER = { 1: "mouse:middle", 2: "mouse:right" };
  const others = new Set();
  canvas.addEventListener("pointermove", (e) => {
    if (fingers.has(e.pointerId)) finger(e, true);
    if (!held || e.pointerId === holds) mouse(e, held);
  });
  canvas.addEventListener("pointerdown", (e) => {
    if (!running) return;
    finger(e, true);
    if (!OTHER[e.button]) {
      if (held && e.pointerId !== holds) return;
      holds = e.pointerId;
      return mouse(e, (held = 1));
    }
    mouse(e, held);
    others.add(e.button);
    button(OTHER[e.button], true);
  });
  const lift = (e) => {
    finger(e, false);
    if (others.delete(e.button)) button(OTHER[e.button], false);
    else if (held && e.pointerId === holds) mouse(e, (held = 0));
  };
  for (const t of ["pointerup", "pointercancel"]) window.addEventListener(t, lift);
  canvas.addEventListener("contextmenu", (e) => e.preventDefault());
  // while paused, a click or a touch anywhere but the bar only lets the game go on
  root.addEventListener(
    "pointerdown",
    (e) => {
      if (!paused || e.target.closest(".bar")) return;
      e.preventDefault();
      e.stopPropagation();
      goOn();
    },
    true,
  );
  // (the first click anywhere on the picture starts it, and is not the game's)
  stage.addEventListener("click", play);
  resume.addEventListener("click", goOn);

  // the bar: the mute (remembered, pxs.muted) and a restart that keeps the save
  muteBtn.addEventListener("click", () => {
    muted = !muted;
    store("pxs.muted", muted ? "1" : "0");
    syncMute();
    if (running) canvas.focus({ preventScroll: true });
  });
  restartBtn.addEventListener("click", () => {
    stopSounds();
    // (a game started again numbers its cues anew, and says its own volume again if it is not full)
    cues.clear();
    level = 1;
    if (mix) mix.gain.value = 1;
    resetTouch();
    if (M._pxs_restart() !== 0) {
      say.textContent = "The game could not start again: " + (read().error || "");
      return;
    }
    paused = false;
    resume.hidden = true;
    audio?.resume().catch(() => {});
    picture(M._pxs_run(0));
    handle();
    if (running) {
      last = performance.now();
      if (stopped) {
        stopped = false;
        raf = requestAnimationFrame(tick);
      }
      canvas.focus({ preventScroll: true });
    }
  });

  // what the page around it says
  if (here) {
    window.addEventListener("message", (e) => {
      if (e.source !== window.parent || !e.data) return;
      if (e.data.t === "fill") {
        fill = !!e.data.on;
        root.toggleAttribute("data-fill", fill);
        fit();
      } else if (e.data.t === "again") restartBtn.click();
      else if (e.data.t === "mute" && muted !== !!e.data.on) muteBtn.click();
      else if (e.data.t === "on") goOn();
      else if (e.data.t === "look") seen(null);
    });
    window.parent.postMessage({ t: "here", muted }, "*");
  }

  // touch: a d-pad (a thumb may roll from one direction to the next, diagonals too) and two round buttons, sending
  // the same names as the keys; on coarse pointers, hidden again by a key, back with the next touch. A game that says
  // "touch": "stick" or "thumbs" in game.json gets a round stick in the pad's place, which also says how far it leans
  const showTouch = (on) => {
    if (on === touchOn) return;
    touchOn = on;
    layTouch();
  };
  showTouch(!!window.matchMedia?.("(pointer: coarse)").matches);
  window.addEventListener("pointerdown", (e) => e.pointerType === "touch" && showTouch(true), true);
  const pad = root.querySelector(".dpad");
  let padId = null;
  const padOn = new Set();
  const setDirs = (dirs) => {
    for (const d of DIRS) {
      if (dirs.has(d) && !padOn.has(d)) {
        padOn.add(d);
        send(d, true);
      } else if (!dirs.has(d) && padOn.has(d)) {
        padOn.delete(d);
        send(d, false);
      }
    }
    pad.dataset.dirs = [...padOn].join(" ");
  };
  const aim = (e) => {
    const r = pad.getBoundingClientRect();
    const dx = e.clientX - (r.left + r.width / 2), dy = e.clientY - (r.top + r.height / 2);
    const d = Math.hypot(dx, dy);
    const dirs = new Set();
    // (pixel-core's stick: a dead middle, then a direction once it leans more than 0.38 that way)
    if (d > r.width * 0.12) {
      if (dx / d < -0.38) dirs.add("left");
      if (dx / d > 0.38) dirs.add("right");
      if (dy / d < -0.38) dirs.add("up");
      if (dy / d > 0.38) dirs.add("down");
    }
    setDirs(dirs);
    if (round) {
      // (the knob goes as far as the edge of its ring, and there it is all the way)
      const most = r.width * 0.36, k = Math.min(1, d / most);
      const x = d > 0 ? (dx / d) * k : 0, y = d > 0 ? (dy / d) * k : 0;
      lean(k > 0.12 ? x : 0, k > 0.12 ? y : 0);
      knob.style.transform = `translate(${x * most}px, ${y * most}px)`;
    }
  };
  const knob = pad.querySelector(".knob");
  const lean = (x, y) => M._pxs_stick(x, y);
  const middle = () => {
    lean(0, 0);
    knob.style.transform = "";
  };
  pad.addEventListener("pointerdown", (e) => {
    if (padId !== null || !running) return;
    e.preventDefault();
    padId = e.pointerId;
    pad.setPointerCapture?.(e.pointerId);
    aim(e);
  });
  pad.addEventListener("pointermove", (e) => {
    if (e.pointerId !== padId) return;
    e.preventDefault();
    aim(e);
  });
  const padEnd = (e) => {
    if (e.pointerId !== padId) return;
    padId = null;
    setDirs(new Set());
    middle();
  };
  for (const t of ["pointerup", "pointercancel", "lostpointercapture"]) pad.addEventListener(t, padEnd);
  const buttons = [...root.querySelectorAll(".round[data-key]")];
  for (const b of buttons) {
    // (a button is its key, and an input of its own name: a game may want the button and not the key)
    const name = b.classList.contains("act") ? "touch:a" : "touch:b";
    const down = (e) => {
      e.preventDefault();
      if (!running || b.dataset.down) return;
      b.setPointerCapture?.(e.pointerId);
      b.dataset.down = "1";
      send(b.dataset.key, true);
      button(name, true);
    };
    const up = (e) => {
      e.preventDefault();
      if (!b.dataset.down) return;
      delete b.dataset.down;
      send(b.dataset.key, false);
      button(name, false);
    };
    b.addEventListener("pointerdown", down);
    for (const t of ["pointerup", "pointercancel", "lostpointercapture"]) b.addEventListener(t, up);
  }
  // a finger that rests on the controls or the picture is playing: an iPhone would open its magnifier there and select,
  // and take the press away from the game. (What is pressed with a click keeps it: the first Play, the foot.)
  root.addEventListener(
    "touchstart",
    (e) => {
      if (running && e.cancelable && !e.target.closest(".foot, .gate, .resume")) e.preventDefault();
    },
    { passive: false },
  );
  for (const t of ["selectstart", "contextmenu"]) root.addEventListener(t, (e) => e.target.closest?.(".touch, .stage") && e.preventDefault());
  // (a pause lets go of everything in the runtime; the controls forget what they held, without sending it)
  function resetTouch() {
    padId = null;
    padOn.clear();
    pad.dataset.dirs = "";
    middle();
    others.clear();
    fingers.clear();
    held = 0;
    holds = null;
    for (const b of buttons) delete b.dataset.down;
  }

  // the first picture stands until the player starts (a browser plays sound only after a click or a key)
  picture(M._pxs_run(0));
  handle();
  // (data-here: the page around this frame has a Play of its own, and it was pressed; a browser that lets no sound
  // out of a frame nobody touched yet lets it out with the first key or touch)
  if (!root.hasAttribute("data-here")) {
    gate.textContent = touchOn ? "Tap to play" : "Click to play";
    gate.hidden = false;
    return;
  }
  // (an iPhone also says "interrupted": after a call, or a screen that was locked)
  const wake = () => {
    if (!paused && audio && !["running", "closed"].includes(audio.state)) audio.resume().catch(() => {});
  };
  window.addEventListener("keydown", wake, true);
  // (a finger may let sound out only when it is lifted)
  for (const t of ["pointerdown", "pointerup", "touchend"]) window.addEventListener(t, wake, true);
  play();
}

const root = document.querySelector("[data-pxs-game]");
if (root) start(root);
