// A game whose camera glides (camera.glide = true) lies between two of its own pixels. This draws such a picture as
// large as the screen shows it, where a part of a pixel is a few whole pixels of the screen: the world moved, the HUD
// still. The runtime gives one picture or up to four (crates/pxs-runtime/src/glide.rs says why), and every pixel of
// the screen is picked from one of them; nothing is blurred. It needs WebGL; without it the page shows the picture on
// whole pixels, as of any other game.

const EVERYWHERE = "attribute vec2 a; void main() { gl_Position = vec4(a, 0.0, 1.0); }";
const PICK = `precision highp float;
uniform sampler2D pictures;
uniform vec2 game, large, held, next, part;
void main() {
  vec2 p = vec2(gl_FragCoord.x, large.y - gl_FragCoord.y) * game / large; // where on the game's screen
  vec2 pixel = floor(p);
  vec2 over = step(1.0, p - pixel + part); // 1: the part of it that shows the world's next pixel
  gl_FragColor = vec4(texture2D(pictures, (pixel + over * next + 0.5) / held).bgr, 1.0);
}`;

// How large a picture of w × h stands in W × H of the screen's own pixels (`large`): at the largest whole scale once that
// is 2 or more, so that every pixel of the game is the same number of the screen's, else as large as fits. `fill`: the
// player wants it as large as it can be; where a whole scale would leave more than a twentieth of the room empty, it
// takes all of it. It is then drawn at the next whole scale (`drawn`) and the browser makes it that little smaller
// (`soft`): every pixel of the game is still as wide as its neighbour, only its edges are soft by a part of one of the
// screen's.
export const fitted = (w, h, W, H, fill) => {
  const raw = Math.min(W / w, H / h), whole = raw >= 2 ? Math.floor(raw) : raw;
  const k = fill && whole < raw * 0.95 ? raw : whole;
  const size = (by) => [Math.max(1, Math.floor(w * by)), Math.max(1, Math.floor(h * by))];
  const soft = !!fill && k > 1 && k % 1 > 0.001;
  return { large: size(k), drawn: size(soft ? Math.ceil(k) : k), soft };
};

// For a runtime with a game of w × h loaded.
export const glider = (M, w, h) => {
  let gl = null, at = null, size = "", have = null;
  const canvas = document.createElement("canvas");
  M._pxs_glides(1);

  const begin = () => {
    gl = canvas.getContext("webgl", { alpha: false, antialias: false, depth: false, stencil: false });
    if (!gl) return false;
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
    at = Object.fromEntries(["game", "large", "held", "next", "part"].map((n) => [n, gl.getUniformLocation(program, n)]));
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

  return {
    canvas,
    // The runtime has a new picture: takes it, if it is one that glides. False: the page shows the runtime's plain one.
    take() {
      const p = M._pxs_glide();
      have = null;
      if (!p) return false;
      if ((!gl && !begin()) || gl.isContextLost()) {
        M._pxs_glides(0); // (from now on the runtime makes plain ones)
        return false;
      }
      const [tw, th, nx, ny, px, py] = [0, 1, 2, 3, 4, 5].map((i) => M._pxs_glide_at(i));
      const pixels = new Uint8Array(M.HEAPU8.buffer, p, tw * th * 4);
      if (size === `${tw} ${th}`) gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, tw, th, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, tw, th, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
      size = `${tw} ${th}`;
      have = { held: [tw, th], next: [nx, ny], part: [px, py] };
      return true;
    },
    // Draws the picture taken last on `canvas`, W × H of the screen's pixels, and copies it to `to`. False: none.
    show(to, W, H) {
      if (!have) return false;
      if (canvas.width !== W || canvas.height !== H) (canvas.width = W), (canvas.height = H);
      gl.viewport(0, 0, W, H);
      gl.uniform2f(at.game, w, h);
      gl.uniform2f(at.large, W, H);
      gl.uniform2f(at.held, ...have.held);
      gl.uniform2f(at.next, ...have.next);
      // (moved by whole pixels of the screen)
      gl.uniform2f(at.part, Math.round((have.part[0] * W) / w) / (W / w), Math.round((have.part[1] * H) / h) / (H / h));
      gl.drawArrays(gl.TRIANGLES, 0, 3);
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
