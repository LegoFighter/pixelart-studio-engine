// Module hooks for running one of our own pixel games without a browser, whole: the browser shell is replaced by one
// that has no page (stubs/shell.mjs: the same keys, the same pointer, the same steps), the page's audio by a context
// that makes no sound and notes every voice asked of it (stubs/page-audio.mjs), style sheets by nothing. The game's
// own files, its synthesizer included, run as they are. Nothing is written anywhere.
// (a few places are read otherwise than they stand there, the same as the converter reads them; a copy of the
// repository without the converter reads all as it stands)
const { mend } = await import('./convert/mends.mjs').catch(() => ({ mend: (_, text) => text }));

const SHELL = new URL('./stubs/shell.mjs', import.meta.url).href;
const AUDIO = new URL('./stubs/page-audio.mjs', import.meta.url).href;

export async function resolve(specifier, context, next) {
  if (specifier.endsWith('.css')) return { url: 'data:text/javascript,export default {}', shortCircuit: true };
  if (specifier.endsWith('/kit/audio')) return { url: AUDIO, shortCircuit: true };
  const r = await next(specifier, context);
  if (r.url.endsWith('/pixel-core/src/shell.ts')) return { url: SHELL, shortCircuit: true };
  return r;
}

export async function load(url, context, next) {
  const r = await next(url, context);
  if (/\/px-[a-z0-9-]+\/[a-z]+\.ts$/.test(url) && r.source) return { ...r, source: mend(url, r.source.toString()) };
  return r;
}
