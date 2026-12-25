// A player of Cablecar Otter that looks at the running game and says what it wants to hold and press in the next
// step. It is here to write scripts that go somewhere (autopilot.mjs): it runs to the rim of a ridge and leaps,
// catches a cabin or the rope in the air, drives a cabin to the end of its track, throws snow at the partner cabin
// and leaps on. How boldly it does each is drawn from the seed, so different seeds play differently.
const reachOfRope = (g) => {
  const o = g.otter;
  for (const span of g.spans) {
    if (o.x >= span.x0 + 8 && o.x <= span.x1 - 8 && Math.abs(o.y - (g.getCableYAt(span, o.x) + 8)) <= 22) return true;
  }
  return false;
};

/** The habits of one player, from a random number generator. */
export function habits(rnd) {
  return {
    lead: -3 + rnd() * 12,          // how far before the rim it leaps
    hold: 4 + Math.floor(rnd() * 18), // how many steps it holds a jump
    catchVy: -140 + rnd() * 200,    // from which speed of fall on it reaches for something
    catchP: 0.25 + rnd() * 0.75,
    leaveP: rnd() * 0.02,           // leaving a roof before the end of the track
    throwOnRoof: rnd() * 0.09,
    throwOnGround: rnd() * 0.03,
    reel: rnd() < 0.5,              // on a swing: reel in, or pump and let go
    drop: rnd() * 0.01,             // dropping from a roof into a swing
  };
}

/** What it wants now: `{ left, right, up, down }` held, `a` (the jump: how many steps to hold it) and `b` (the
    throw) pressed; see pilot.mjs for all a pilot may want. */
export function pilot(g, rnd, m) {
  const o = g.otter, want = { right: true };
  // after an ending it waits a little and presses jump to play again
  if (g.status === 'victory' || g.status === 'gameover') return rnd() < 0.02 ? { a: 2 } : {};
  if (g.status !== 'playing') return want;
  if (o.mode === 'ground') {
    const ridge = g.ridges.find((r) => o.x >= r.x - 4 && o.x <= r.x + r.w + 4 && Math.abs(r.y - 6 - o.y) < 3);
    if (ridge && !ridge.isChaletDeck && o.x >= ridge.x + ridge.w - m.lead) want.a = m.hold;
    if (rnd() < m.throwOnGround) want.b = true;
  } else if (o.mode === 'air') {
    const reach = g.grappleGondolaId !== null || reachOfRope(g);
    if (reach && o.coyoteTimer <= 0 && o.vy > m.catchVy && rnd() < m.catchP) want.a = 1;
  } else if (o.mode === 'roof') {
    const c = g.getGondola(o.attachedGondolaId);
    if (rnd() < m.throwOnRoof) want.b = true;
    if (rnd() < m.drop) { want.down = true; want.a = 1; }
    else if ((c && c.t >= 0.97) || rnd() < m.leaveP) want.a = m.hold;
  } else if (o.mode === 'swing') {
    if (m.reel) want.up = true;
    else if (o.swingAngle > 0.55 && o.swingAngVel > 0.5) want.a = m.hold;
  }
  return want;
}

/** What an attempt is judged by, and what is said of it. */
export function outcome(g) {
  return {
    status: g.status, peak: g.peak, score: g.score, hearts: g.otter.hearts, rescued: g.rescuedTotal,
    shifts: g.counterweightShifts, hoists: g.catapultLaunches, swings: g.swingLaunches, ice: g.iciclesShattered,
  };
}
