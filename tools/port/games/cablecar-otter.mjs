// What the runner needs to know of Cablecar Otter: how to get hold of the running game, how to start it at another
// peak, and its whole state as one row of numbers and words, in an order the port's probe (probe.lua) repeats.
const MODES = ['ground', 'air', 'roof', 'swing', 'cable'];
const STATUS = ['playing', 'peak_clear', 'victory', 'gameover'];
const id = (v) => (v === null || v === undefined ? -1 : v);
const rgba = (c) => ((c[0] * 256 + c[1]) * 256 + c[2]) * 256 + c[3];

export const slug = 'cablecar-otter';

/** Before the game is mounted: notes the game the mount makes. Returns how to reach it. */
export async function capture(root) {
  const mod = await import(`${root}/px-cablecar-otter/game.ts`);
  let game = null;
  const start = mod.CablecarOtterGame.prototype.startNewRun;
  mod.CablecarOtterGame.prototype.startNewRun = function (...args) { game = this; return start.apply(this, args); };
  return () => game;
}

/** A script's own start: another seed, another peak (the mounted game always begins at peak 1 with seed 2026). */
export function start(game, at) {
  if (at.seed !== undefined) game.seed = at.seed;
  game.startNewRun(at.peak ?? 1);
}

/** A sound as the rules name one: the game plays it after its next step. */
export function sound(game, kind, pitch) {
  game.sfxQueue.push(pitch === null || pitch === undefined ? { kind } : { kind, pitch });
}

/** Where the game stands, in a word: a trace notes each change of it. */
export function stands(game) {
  return `${game.status} peak ${game.peak} hearts ${game.otter.hearts}`;
}

/** How a run ended, for the trace's last lines. */
export function end(game) {
  return { status: game.status, peak: game.peak, score: game.score, hearts: game.otter.hearts, rescued: game.rescuedTotal, time: game.time };
}

/** How far the screen is shaken now, in whole pixels. */
export function shake(game) {
  return [game.juice.shakeX + 0, game.juice.shakeY + 0];
}

/** The state after a step: numbers in a fixed order, and the words of the popups. */
export function state(game) {
  const g = game, o = g.otter, j = g.juice, n = [], words = [];
  n.push(g.seed, g.bestScore, g.peak, STATUS.indexOf(g.status), g.score, g.combo, g.comboTimer, g.time, g.statusLockTimer, g.peakBannerTimer, g.peakClearTimer);
  n.push(g.rescuedTotal, g.carriedSkiers, g.peakSkiersTotal, g.peakSkiersSaved, g.counterweightShifts, g.catapultLaunches, g.iciclesShattered, g.swingLaunches);
  n.push(g.levelLength, g.chaletX, g.chaletY, g.avalancheX, g.avalancheBaseSpeed, g.avalancheWarnCooldown, g.camX);
  n.push(id(g.aimGondolaId), id(g.aimIcicleId), id(g.grappleGondolaId), g.nextId);
  n.push(j.trauma, j.hitstop, j.shakeX, j.shakeY, j.tick);
  n.push(o.x, o.y, o.vx, o.vy, o.facing, MODES.indexOf(o.mode), id(o.attachedGondolaId), id(o.attachedSpanId), o.swingAngle, o.swingAngVel, o.swingRopeLen);
  n.push(o.coyoteTimer, o.jumpBuffer, o.invulnTimer, o.throwAnimTimer, o.throwCooldown, o.snowballs, o.snowballRegen, o.hearts, o.runCycle, id(o.regrabLockId), o.regrabTimer);
  for (const p of o.scarf) n.push(p.x, p.y);
  n.push(g.ridges.length, g.spans.length, g.gondolas.length, g.skiers.length, g.bells.length, g.icicles.length, g.snowballs.length, j.particles.length, j.popups.length);
  for (const r of g.ridges) n.push(r.id, r.x, r.y, r.w, r.isChaletDeck ? 1 : 0, r.seed);
  for (const s of g.spans) n.push(s.id, s.x0, s.x1, s.midX, s.pylonTopY0, s.pylonTopY1, s.midTopY, s.balance, s.balanceVel, s.maxTravel, s.pulleyAngle, s.cabinAId, s.cabinBId);
  for (const c of g.gondolas) n.push(c.id, c.spanId, c.side === 'A' ? 1 : 2, c.t, c.dir, c.minX, c.maxX, c.baseY, c.x, c.y, c.cableY, c.vx, c.vy, c.snowLoad, c.snowHoldTimer, c.sway, c.swayVel, c.hitFlash);
  for (const s of g.skiers) n.push(s.id, s.x, s.y, s.rescued ? 1 : 0, s.bobPhase);
  for (const b of g.bells) n.push(b.id, b.x, b.y, b.collected ? 1 : 0, b.bobPhase);
  for (const i of g.icicles) n.push(i.id, i.x, i.y, i.shattered ? 1 : 0);
  for (const s of g.snowballs) n.push(s.id, s.x, s.y, s.vx, s.vy, s.life);
  for (const p of j.particles) n.push(p.x, p.y, p.vx, p.vy, p.life, p.maxLife, p.size, p.gravity, rgba(p.color));
  for (const p of j.popups) { n.push(p.x, p.y, p.vy, p.life, rgba(p.color)); words.push(p.text); }
  return { n, words };
}

/** The names of the first numbers of a state, for a report of where two runs part (the lists that follow are named
    by their place). */
export const NAMES = ['seed', 'bestScore', 'peak', 'status', 'score', 'combo', 'comboTimer', 'time', 'statusLockTimer', 'peakBannerTimer', 'peakClearTimer',
  'rescuedTotal', 'carriedSkiers', 'peakSkiersTotal', 'peakSkiersSaved', 'counterweightShifts', 'catapultLaunches', 'iciclesShattered', 'swingLaunches',
  'levelLength', 'chaletX', 'chaletY', 'avalancheX', 'avalancheBaseSpeed', 'avalancheWarnCooldown', 'camX',
  'aimGondolaId', 'aimIcicleId', 'grappleGondolaId', 'nextId',
  'juice.trauma', 'juice.hitstop', 'juice.shakeX', 'juice.shakeY', 'juice.tick',
  'otter.x', 'otter.y', 'otter.vx', 'otter.vy', 'otter.facing', 'otter.mode', 'otter.attachedGondolaId', 'otter.attachedSpanId', 'otter.swingAngle', 'otter.swingAngVel', 'otter.swingRopeLen',
  'otter.coyoteTimer', 'otter.jumpBuffer', 'otter.invulnTimer', 'otter.throwAnimTimer', 'otter.throwCooldown', 'otter.snowballs', 'otter.snowballRegen', 'otter.hearts', 'otter.runCycle', 'otter.regrabLockId', 'otter.regrabTimer'];
