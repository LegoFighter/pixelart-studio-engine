// Module hooks for a headless run of one of our browser games: the browser shell and the sound are replaced by
// stubs, style sheets by nothing, and a game's art.ts gets a few lines at its end that hand its functions and
// constants to the book (globalThis.__book), so their calls can be recorded and replayed. Nothing is written anywhere.
import { declarations } from './scan.mjs';

const SHELL = new URL('./stubs/shell.mjs', import.meta.url).href;
const AUDIO = new URL('./stubs/audio.mjs', import.meta.url).href;

export async function resolve(specifier, context, next) {
  if (specifier.endsWith('.css')) return { url: 'data:text/javascript,export default {}', shortCircuit: true };
  const r = await next(specifier, context);
  if (r.url.endsWith('/pixel-core/src/shell.ts')) return { url: SHELL, shortCircuit: true };
  if (r.url.endsWith('/pixel-core/src/audio.ts')) return { url: AUDIO, shortCircuit: true };
  return r;
}

export async function load(url, context, next) {
  const r = await next(url, context);
  if (!/\/packages\/px-[^/]+\/art\.ts$/.test(url) || r.source == null) return r;
  const src = String(r.source);
  const decls = declarations(src);
  // (a function declaration is a binding the module itself may set again, and what it exports follows: the game
  // then calls the wrapped one)
  const fns = decls.filter((d) => d.kind === 'function' && d.name).map((d) => d.name);
  const consts = decls.filter((d) => d.kind === 'const' && d.name).map((d) => d.name);
  const tail = `\n;{ const __b = globalThis.__book; if (__b) {\n${fns.map((f) => `  ${f} = __b.wrap(${JSON.stringify(f)}, ${f});`).join('\n')}\n  __b.consts({ ${consts.join(', ')} });\n} }\n`;
  return { ...r, source: src + tail };
}
