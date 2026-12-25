// Opens a ported game's Web export as a page in a real browser without a window, on this machine alone, and plays
// it with the browser's own keyboard, mouse and touch:
//
//   node tools/port/web-page.mjs <unpacked web export> <game> [--browser <path to a Chromium>]
//
// It serves the folder on 127.0.0.1 (a port the system picks), starts a headless Chromium (by default the one a
// Playwright installation left in ~/.cache/ms-playwright; nothing is installed or downloaded) and drives it over
// its debugging socket. What it holds:
//
//   - the page loads, and the picture that stands before the first key is the original's first picture, pixel for
//     pixel (the fingerprint of step 0 in the game's traces);
//   - a key starts the game, and the page reports no error;
//   - Shift, the right button of the mouse, Space and the touch button B each make the game play a sound (a throw,
//     a throw, a jump, a throw), and the right button opens no menu;
//   - holding the right arrow changes the picture.
//
// A game that is played with other hands says so in games/<game>.page.mjs: what to do instead of the third point, each
// with the number of sounds the game must start by it (its default export is called with the hands below: tap, mouse
// and touch, at a share of the picture's width and height).
//
// A page runs in real time, so nothing after the first picture can be held step by step here: that is web.mjs,
// which runs the same WebAssembly under the scripts. Needs Node 22 and nothing else.
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';

const args = process.argv.slice(2);
const at = args.indexOf('--browser');
let browser = at >= 0 ? args.splice(at, 2)[1] : null;
const [site, game] = args;
if (!site || !game) { console.error('usage: web-page.mjs <unpacked web export> <game> [--browser <path>]'); process.exit(2); }
if (!browser) {
  const cache = join(homedir(), '.cache/ms-playwright');
  for (const d of existsSync(cache) ? readdirSync(cache).filter((n) => n.startsWith('chromium_headless_shell')).sort().reverse() : []) {
    for (const sub of readdirSync(join(cache, d))) {
      const bin = join(cache, d, sub, 'chrome-headless-shell');
      if (!browser && existsSync(bin)) browser = bin;
    }
  }
}
if (!browser) { console.error('no Chromium found: name one with --browser'); process.exit(2); }
const trace = JSON.parse(readFileSync(fileURLToPath(new URL(`./traces/${game}/${readdirSync(fileURLToPath(new URL(`./traces/${game}`, import.meta.url))).find((f) => f.endsWith('.json'))}`, import.meta.url)), 'utf8'));
const first = trace.frames[0][1];
const ownActs = fileURLToPath(new URL(`./games/${game}.page.mjs`, import.meta.url));
const acts = existsSync(ownActs) ? (await import(ownActs)).default : null;

// the folder, on this machine alone
const TYPES = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript', '.css': 'text/css', '.wasm': 'application/wasm', '.json': 'application/json', '.png': 'image/png' };
const server = createServer((req, res) => {
  const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)).replace(/^(\.\.[/\\])+/, '');
  const file = join(site, path.endsWith('/') ? path + 'index.html' : path);
  if (!file.startsWith(site) || !existsSync(file)) { res.writeHead(404).end(); return; }
  res.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' }).end(readFileSync(file));
});
await new Promise((ok) => server.listen(0, '127.0.0.1', ok));
const url = `http://127.0.0.1:${server.address().port}/`;

const profile = mkdtempSync(join(tmpdir(), 'port-page-'));
const child = spawn(browser, ['--no-sandbox', '--disable-gpu', '--remote-debugging-port=0', `--user-data-dir=${profile}`, '--autoplay-policy=no-user-gesture-required', '--window-size=1280,800', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
const done = (code) => { child.kill(); server.close(); try { rmSync(profile, { recursive: true, force: true }); } catch {} process.exit(code); };
const socketUrl = await new Promise((ok, no) => {
  let text = '';
  child.stderr.on('data', (d) => { text += d; const m = text.match(/DevTools listening on (ws:\/\/\S+)/); if (m) ok(m[1]); });
  child.on('exit', () => no(new Error('the browser ended: ' + text.slice(-400))));
  setTimeout(() => no(new Error('the browser did not open its socket')), 20000);
});

const ws = new WebSocket(socketUrl);
await new Promise((ok, no) => { ws.onopen = ok; ws.onerror = () => no(new Error('no socket')); });
let next = 0;
const waiting = new Map();
ws.onmessage = (m) => { const d = JSON.parse(m.data); if (d.id && waiting.has(d.id)) { const [ok, no] = waiting.get(d.id); waiting.delete(d.id); d.error ? no(new Error(d.error.message)) : ok(d.result); } };
let session;
const send = (method, params = {}) => new Promise((ok, no) => { const id = ++next; waiting.set(id, [ok, no]); ws.send(JSON.stringify({ id, method, params, ...(session ? { sessionId: session } : {}) })); });
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const page = async (expression) => {
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text);
  return r.result.value;
};

const { targetId } = await send('Target.createTarget', { url: 'about:blank' });
session = (await send('Target.attachToTarget', { targetId, flatten: true })).sessionId;
await send('Page.enable');
await send('Runtime.enable');
// before the page's own scripts: count every sound the page starts and every menu the right button would open
await send('Page.addScriptToEvaluateOnNewDocument', {
  source: `window.__cues = 0; window.__menus = 0;
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...a) { window.__cues += 1; return start.apply(this, a); };
    window.addEventListener('contextmenu', (e) => { if (!e.defaultPrevented) window.__menus += 1; });`,
});
await send('Page.navigate', { url });

const said = [];
const hold = (ok, what) => { said.push(`${ok ? 'ok   ' : 'WRONG'} ${what}`); return ok; };
const until = async (expression, ms = 15000) => { for (let t = 0; t < ms; t += 100) { if (await page(expression)) return true; await sleep(100); } return false; };
const picture = () => page(`(async () => {
  const c = document.querySelector('canvas'), d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data;
  const rgb = new Uint8Array(c.width * c.height * 3);
  for (let i = 0, o = 0; i < d.length; i += 4, o += 3) { rgb[o] = d[i]; rgb[o + 1] = d[i + 1]; rgb[o + 2] = d[i + 2]; }
  return [...new Uint8Array(await crypto.subtle.digest('SHA-256', rgb))].slice(0, 8).map((b) => b.toString(16).padStart(2, '0')).join('');
})()`);
const key = async (type, k, code, vk, modifiers = 0) => send('Input.dispatchKeyEvent', { type, key: k, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, modifiers });
const tap = async (k, code, vk, ms = 60) => { await key('rawKeyDown', k, code, vk); await sleep(ms); await key('keyUp', k, code, vk); };
const cues = () => page('window.__cues');
// what an action makes the game play: the sounds the page started within a quarter of a second of it
const sounding = async (act) => { const before = await cues(); await act(); await sleep(250); return (await cues()) - before; };

let ok = true;
try {
  ok &= hold(await until(`!!document.querySelector('.gate') && !document.querySelector('.gate').hidden`), 'the page loads and waits for the player');
  const size = await page(`(() => { const c = document.querySelector('canvas'); return [c.width, c.height]; })()`);
  const before = await picture();
  ok &= hold(before === first, `the first picture (${size[0]} x ${size[1]}) is the original's, pixel for pixel (${before})`);

  await tap(' ', 'Space', 32);
  ok &= hold(await until(`document.querySelector('.gate').hidden`, 3000), 'a key starts the game');
  await sleep(150);
  if (acts) {
    const spot = (x, y) => page(`(() => { const r = document.querySelector('canvas').getBoundingClientRect(); return [r.left + r.width * ${x}, r.top + r.height * ${y}]; })()`);
    const mouse = async (type, x, y, button = 'left') => { const [px, py] = await spot(x, y); await send('Input.dispatchMouseEvent', { type, x: px, y: py, button, buttons: type === 'mouseReleased' ? 0 : button === 'right' ? 2 : 1, clickCount: 1 }); };
    const touch = async (type, x, y) => { const [px, py] = type === 'touchEnd' ? [] : await spot(x, y); await send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x: px, y: py }] }); };
    for (const { what, does, sounds = 0, touches = false } of acts({ tap, mouse, touch, sleep })) {
      if (touches) await send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 2 });
      const heard = await sounding(does);
      ok &= hold(heard >= sounds, `${what} (${heard} sounds, at least ${sounds})`);
      if (touches) await send('Emulation.setTouchEmulationEnabled', { enabled: false });
    }
    ok &= hold((await page('window.__menus')) === 0, 'and no menu was opened');
  } else {
    ok &= hold((await sounding(async () => { await key('rawKeyDown', 'Shift', 'ShiftLeft', 16, 8); await sleep(60); await key('keyUp', 'Shift', 'ShiftLeft', 16); })) >= 1, 'Shift throws (a sound)');
    await sleep(150);
    const box = await page(`(() => { const r = document.querySelector('canvas').getBoundingClientRect(); return [r.left + r.width * 0.8, r.top + r.height * 0.3]; })()`);
    ok &= hold((await sounding(async () => {
      await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: box[0], y: box[1] });
      await send('Input.dispatchMouseEvent', { type: 'mousePressed', x: box[0], y: box[1], button: 'right', buttons: 2, clickCount: 1 });
      await send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: box[0], y: box[1], button: 'right', buttons: 0, clickCount: 1 });
    })) >= 1, 'the right button throws (a sound)');
    ok &= hold((await page('window.__menus')) === 0, 'and opens no menu');
    await sleep(500);   // (the avalanche's first warning sounds about here: not counted as anybody's)
    ok &= hold((await sounding(() => tap(' ', 'Space', 32, 80))) >= 1, 'Space jumps (a sound)');
    await sleep(350);

    // a finger: the touch controls appear, and button B throws
    await send('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 2 });
    const touch = async (x, y) => { await send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] }); await sleep(60); await send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] }); };
    await touch(4, 4);
    const shown = await until(`!document.querySelector('.touch').hidden`, 2000);
    ok &= hold(shown, 'a touch shows the pad and the two buttons');
    if (shown) {
      if (await page(`!document.querySelector('.resume').hidden`)) await touch(4, 4);
      const b = await page(`(() => { const r = document.querySelector('.round.back').getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()`);
      ok &= hold((await sounding(() => touch(b[0], b[1]))) >= 1, 'the touch button B throws (a sound)');
    }
    await send('Emulation.setTouchEmulationEnabled', { enabled: false });
  }

  const standing = await picture();
  await key('rawKeyDown', 'ArrowRight', 'ArrowRight', 39);
  await sleep(700);
  await key('keyUp', 'ArrowRight', 'ArrowRight', 39);
  const moved = await picture();
  ok &= hold(moved !== standing && moved !== first, 'the right arrow moves the picture');
  const error = await page(`document.querySelector('.said').textContent`);
  ok &= hold(error === '', `the page reports no error${error ? ': ' + error : ''}`);
  ok &= hold(await page(`document.querySelector('.resume').hidden`), 'and the game is running, not paused');
  said.push(`      ${await cues()} sounds were started in all`);
} catch (e) {
  ok = false;
  said.push(`WRONG ${e.message}`);
  try { said.push(`      the page is at ${await page('location.href')}: ${await page('document.documentElement.outerHTML.slice(0, 300)')}`); } catch {}
}
console.log(said.join('\n'));
console.log(ok ? `the page plays ${game} in ${browser.split('/').slice(-2, -1)[0]} on ${url}` : 'the page does not play as it should');
done(ok ? 0 : 1);
