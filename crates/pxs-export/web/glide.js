// A game whose camera glides (camera.glide = true) lies between two of its own pixels. This draws such a picture as
// large as the screen shows it, where a part of a pixel is a few whole pixels of the screen: the world moved, the HUD
// still. The runtime gives one picture or up to four (crates/pxs-runtime/src/glide.rs says why), and every pixel of
// the screen is picked from one of them; nothing is blurred. It needs WebGL; without it the page shows the picture on
// whole pixels, as of any other game.
//
// It draws any other picture of the runtime too. What it drew stands on `canvas`, and a page does best to show that very
// canvas (`draw`): a copy of it to a "2d" one (`show`) comes back from the graphics card and goes there again, eight
// megabytes each way on a whole television, and a small computer has no time left for the game.

const EVERYWHERE = "attribute vec2 a; void main() { gl_Position = vec4(a, 0.0, 1.0); }";
const PICK = `precision highp float;
uniform sampler2D pictures;
uniform vec2 game, large, held, next, part;
uniform float plain; // 1: a plain picture (red first), 0: one that glides (blue first)
void main() {
  vec2 p = vec2(gl_FragCoord.x, large.y - gl_FragCoord.y) * game / large; // where on the game's screen
  vec2 pixel = floor(p);
  vec2 over = step(1.0, p - pixel + part); // 1: the part of it that shows the world's next pixel
  vec3 c = texture2D(pictures, (pixel + over * next + 0.5) / held).rgb;
  gl_FragColor = vec4(mix(c.bgr, c, plain), 1.0);
}`;

// How large a picture of w × h stands in W × H of the screen's own pixels (`large`): at the largest whole scale once that
// is 2 or more, so that every pixel of the game is the same number of the screen's, else as large as fits. `fill`: the
// player wants it as large as it can be; where a whole scale would leave more than a twentieth of the room empty, it
// takes all of it. A picture between two whole scales is drawn at the next one (`drawn`) and the browser makes it that
// little smaller (`soft`): every pixel of the game is still as wide as its neighbour, only its edges are soft by a part of
// one of the screen's. (With pixels of one and of two in turn small text could not be read.)
export const fitted = (w, h, W, H, fill) => {
  const raw = Math.min(W / w, H / h), whole = raw >= 2 ? Math.floor(raw) : raw;
  const k = fill && whole < raw * 0.95 ? raw : whole;
  const size = (by) => [Math.max(1, Math.floor(w * by)), Math.max(1, Math.floor(h * by))];
  const soft = k > 1 && k % 1 > 0.001;
  return { large: size(k), drawn: size(soft ? Math.ceil(k) : k), soft };
};

// Which of the runtime's two files a browser gets: the one that lays several pixels at once, which takes a quarter less
// time, if it knows how (iPhones do since iOS 16.4); it is asked with the smallest program that needs it.
const several = WebAssembly.validate(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11]));
export const runtimeFile = (f) => (several && f === "pxs_web.wasm" ? "pxs_web.simd.wasm" : f);

// For a runtime with a game of w × h loaded.
export const glider = (M, w, h) => {
  let gl = null, at = null, size = "", have = null;
  let slow = false, none = false; // WebGL is only there as a program without a graphics card; it is not there, or gone
  const canvas = document.createElement("canvas");
  M._pxs_glides(1);

  const begin = () => {
    const program = gl.createProgram();
    for (const [kind, text] of [[gl.VERTEX_SHADER, EVERYWHERE], [gl.FRAGMENT_SHADER, PICK]]) {
      const s = gl.createShader(kind);
      gl.shaderSource(s, text);
      gl.compileShader(s);
      gl.attachShader(program, s);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return false;
    gl.useProgram(program);
    at = Object.fromEntries(["game", "large", "held", "next", "part", "plain"].map((n) => [n, gl.getUniformLocation(program, n)]));
    // one triangle over everything
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const a = gl.getAttribLocation(program, "a");
    gl.enableVertexAttribArray(a);
    gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.NEAREST], [gl.TEXTURE_MAG_FILTER, gl.NEAREST], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    return true;
  };

  // Is there a card to draw with? A camera glides without one too (`any`); a plain picture is then better off without.
  const ready = (any) => {
    if (!gl && !none && !(slow && !any)) {
      const how = { alpha: false, antialias: false, depth: false, stencil: false };
      if (!slow) gl = canvas.getContext("webgl", { ...how, failIfMajorPerformanceCaveat: true });
      slow = !gl;
      if (slow && any) gl = canvas.getContext("webgl", how);
      none = gl ? !begin() : any;
    }
    none ||= !!gl && gl.isContextLost();
    return !!gl && !none && (any || !slow);
  };
  const upload = (p, tw, th) => {
    const pixels = new Uint8Array(M.HEAPU8.buffer, p, tw * th * 4);
    if (size === `${tw} ${th}`) gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, tw, th, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, tw, th, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    size = `${tw} ${th}`;
  };

  return {
    canvas,
    // The runtime has a new picture: takes it, if it is one that glides. False: the page shows the runtime's plain one.
    take() {
      const p = M._pxs_glide();
      have = null;
      if (!p) return false;
      if (!ready(true)) {
        M._pxs_glides(0); // (from now on the runtime makes plain ones)
        return false;
      }
      const [tw, th, nx, ny, px, py] = [0, 1, 2, 3, 4, 5].map((i) => M._pxs_glide_at(i));
      upload(p, tw, th);
      have = { held: [tw, th], next: [nx, ny], part: [px, py], plain: 0 };
      return true;
    },
    // Takes the runtime's plain picture at `p`. False: the page draws it itself.
    plain(p) {
      have = null;
      if (!ready(false)) return false;
      upload(p, w, h);
      have = { held: [w, h], next: [0, 0], part: [0, 0], plain: 1 };
      return true;
    },
    // Draws the picture taken last on `canvas`, W × H of the screen's pixels. False: there is none.
    draw(W, H) {
      if (!have || gl.isContextLost()) return false;
      if (canvas.width !== W || canvas.height !== H) (canvas.width = W), (canvas.height = H);
      gl.viewport(0, 0, W, H);
      gl.uniform2f(at.game, w, h);
      gl.uniform2f(at.large, W, H);
      gl.uniform1f(at.plain, have.plain);
      gl.uniform2f(at.held, ...have.held);
      gl.uniform2f(at.next, ...have.next);
      // (moved by whole pixels of the screen)
      gl.uniform2f(at.part, Math.round((have.part[0] * W) / w) / (W / w), Math.round((have.part[1] * H) / h) / (H / h));
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      return true;
    },
    // The same, and copies it to `to` (a "2d" context).
    show(to, W, H) {
      if (!this.draw(W, H)) return false;
      if (to.canvas.width !== W || to.canvas.height !== H) (to.canvas.width = W), (to.canvas.height = H);
      to.drawImage(canvas, 0, 0);
      return true;
    },
    // Lets the graphics card's memory go: the game is over (a page has only so many of these).
    end() {
      have = null;
      gl?.getExtension("WEBGL_lose_context")?.loseContext();
    },
  };
};

// The gamepads, for every page that plays a game (it lies here because this file goes wherever a player goes). The returned
// `read` is called before each picture. A page only says what is there: `pad(n, x, y, there)`, how far a left stick is out,
// and `button("pad2:a", down)`. What they do in a game, and which keys they stand for, the runtime knows (input.rs).
const BUTTONS = ["a", "b", "x", "y", "l", "r", "lt", "rt", "select", "start", 0, 0, "up", "down", "left", "right"];
export const gamepad = ({ button, pad }) => {
  const held = new Set(), numbers = new Map(); // (the browser's index of each, and its number from 1)
  return {
    read() {
      let all = [];
      try {
        all = [...(navigator.getGamepads?.() || [])];
      } catch {
        return; // (a frame that may not)
      }
      all = all.filter((p) => p?.connected && p.mapping === "standard");
      for (const [index, n] of [...numbers]) {
        if (all.some((p) => p.index === index)) continue;
        numbers.delete(index);
        for (const b of [...held]) if (b.startsWith(`pad${n}:`)) held.delete(b);
        pad(n, 0, 0, 0);
      }
      for (const p of all) {
        // (a number stays a player's as long as the gamepad is there; the next one takes the lowest that is free)
        if (!numbers.get(p.index)) numbers.set(p.index, [1, 2, 3, 4].find((n) => ![...numbers.values()].includes(n)));
        const n = numbers.get(p.index);
        if (!n) continue;
        pad(n, p.axes[0] || 0, p.axes[1] || 0, 1);
        p.buttons.forEach((b, i) => {
          const name = `pad${n}:${BUTTONS[i]}`, down = b.pressed || b.value > 0.4;
          if (!BUTTONS[i] || held.has(name) === down) return;
          down ? held.add(name) : held.delete(name);
          button(name, down);
        });
      }
    },
  };
};

// How far a wheel was turned, in notches, away from the hand (up) being more: browsers say it in pixels, lines or pages.
export const turned = (e) => -(e.deltaY || 0) / [100, 3, 1][e.deltaMode || 0];

const KEYS = { ArrowLeft: "left", ArrowRight: "right", ArrowUp: "up", ArrowDown: "down", " ": "space" };
const NAMED = /^(Enter|Escape|Backspace|Shift|F\d+)$/;
const named = (e) => KEYS[e.key] || (NAMED.test(e.key) || e.key.length === 1 ? e.key.toLowerCase() : "");

// The names of the keys as the game knows them; "": the game has none for it. A key comes up under the name it went
// down with: whoever types "?" and lets Shift go first lets "/" go, and "?" would stay down for ever.
export const keyboard = () => {
  const down = new Map();
  return {
    name(e, on) {
      const at = e.code || e.key;
      const n = down.get(at) ?? named(e);
      on ? down.set(at, n) : down.delete(at);
      return n;
    },
    clear: () => down.clear(),
  };
};

// Whether a key writes its sign (`e.key`): with Alt Gr too, which some systems report as Control and Alt.
export const writes = (e) => [...e.key].length === 1 && (!(e.ctrlKey || e.metaKey) || !!e.getModifierState?.("AltGraph"));

// ---------- sound ----------

const TUNE = 44100;

// A sound from a side goes to each ear as loud as the runtime says (left, right), mixed to one channel first; one without
// a side goes out as it is.
export const ears = (audio, gain, { left, right }, to) => {
  if (left === undefined) return void gain.connect(to);
  gain.channelCount = 1;
  gain.channelCountMode = "explicit";
  const both = audio.createChannelMerger(2);
  for (const [i, loud] of [left, right].entries()) {
    const ear = audio.createGain();
    ear.gain.value = loud;
    gain.connect(ear);
    ear.connect(both, 0, i);
  }
  both.connect(to);
};

// The next n samples of what the game M holds, the left ear's and then the right one's; null: nothing is held.
export const heldPiece = (M, n) => {
  const p = M._pxs_held(n);
  return p ? new Float32Array(M.HEAPU8.buffer, p, 2 * n) : null;
};

// The sounds a game holds (sound.hold): pieces as with the music, but fewer of them wait, so what the game does to a sound
// is heard soon. What was given falls to silence at its end, and with each new piece that fall moves on; so when a picture
// takes longer than what waited, there is a gap and no click, and from then on more waits.
//   audio(): the page's AudioContext, or null while there is none; take(n): heldPiece; loud(): how loud they are now
export const holder = ({ audio, take, loud }) => {
  const BIT = 1024, FALL = 0.01, LATE = 0.02;
  let holding = false, on = null;
  // how loud they are, within a moment and without a click
  const turn = (to = loud()) => {
    if (!on) return;
    const g = on.loud.gain, now = audio().currentTime;
    g.cancelScheduledValues(now);
    g.setValueAtTime(g.value, now);
    g.linearRampToValueAtTime(to, now + 0.025);
  };
  return {
    turn,
    sounds: () => !!on,
    ask() {
      holding = true;
    },
    // once for each picture
    feed() {
      const a = audio();
      if (!holding || !a) return;
      const now = a.currentTime;
      if (!on) {
        on = { edge: a.createGain(), loud: a.createGain(), pieces: new Set(), upto: 0, fall: 0, lead: 0.1, fed: false };
        on.edge.gain.value = 0;
        on.loud.gain.value = loud();
        on.edge.connect(on.loud);
        on.loud.connect(a.destination);
      }
      const h = on, late = h.fall - LATE < now;
      if (late && h.fed) h.lead = Math.min(0.3, h.lead * 1.5);
      const from = late ? Math.max(h.upto, Math.ceil((now + LATE) * TUNE)) : h.upto;
      let upto = from;
      while (upto < (now + h.lead) * TUNE) {
        const both = take(BIT);
        if (!both) {
          holding = false;
          break;
        }
        const b = a.createBuffer(2, BIT, TUNE);
        b.getChannelData(0).set(both.subarray(0, BIT));
        b.getChannelData(1).set(both.subarray(BIT));
        const src = a.createBufferSource();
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
    },
    hush() {
      turn(0);
      if (on) for (const p of on.pieces) p.stop(audio().currentTime + 0.03);
      on = null;
      holding = false;
    },
  };
};
