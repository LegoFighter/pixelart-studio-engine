// The browser shell of the pixel games, as far as a headless run needs it: it keeps the game's config and shows nothing.
export function loadBest() { return 0; }
export function saveBest(_slug, score) { return Math.floor(score); }
export function createPixelShell(_element, _ctx, cfg) { globalThis.__pxcfg = cfg; return () => {}; }
