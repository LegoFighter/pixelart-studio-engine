// Mounts one of our own pixel games, the original, without a page: its own mount on the shell and the audio of
// stubs/. Used by original.mjs (which runs a script) and autopilot.mjs (which writes one). Run under the hooks:
//   ORIGINALS=<checkout of the games> node --experimental-transform-types --no-warnings --import ./register.mjs ...
// It only reads the checkout.
if (!process.env.ORIGINALS) { console.error('ORIGINALS is not set: the checkout of the games'); process.exit(2); }
export const ROOT = `${process.env.ORIGINALS}/packages`;

const stored = new Map();
globalThis.window = globalThis;
globalThis.localStorage = { getItem: (k) => stored.get(k) ?? null, setItem: (k, v) => stored.set(k, String(v)), removeItem: (k) => stored.delete(k) };

/** The game of a script, mounted and at the script's start: `{ adapter, port, game, best() }`. The page's storage
    is as a first visit finds it, but for the best score the script names. */
export async function mounted(script) {
  const adapter = await import(`./games/${script.game}.mjs`);
  stored.clear();
  const BEST = `best.${adapter.slug}`;
  if (script.best) stored.set(BEST, String(script.best));
  const reach = await adapter.capture(ROOT);
  const mod = await import(`${ROOT}/px-${adapter.slug}/mount.ts`);
  (mod.mount ?? mod.default)({}, { lang: 'en', slug: adapter.slug, site: false, assets: '.', save: null });
  const port = globalThis.__port, game = reach();
  if (!port || !game) throw new Error('the game did not mount');
  if (script.start) adapter.start(game, script.start);
  port.voices();
  return { adapter, port, game, best: () => Number(stored.get(BEST) ?? 0) };
}

/** Applies a script's event `[step, kind, ...]` to the mounted game's shell. */
export function apply(port, e) {
  if (e[1] === 'key') port.key(e[2], !!e[3], e[4] ?? '');
  else if (e[1] === 'pointer') port.pointer(e[2], e[3], e[4], e[5] ?? 0);
  else if (e[1] === 'blur') port.blur();
  else throw new Error(`step ${e[0]}: no event "${e[1]}"`);
}
