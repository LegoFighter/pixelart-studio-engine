// Writes a script of inputs by playing the original: a pilot (games/<game>.pilot.mjs) looks at the running game and
// says what it wants in each step (pilot.mjs); what it presses is written down as the events of a script.
//
//   ORIGINALS=<checkout of the games> tools/port/node.sh autopilot.mjs <game> --seed 7 --steps 4000
//     [--start '{"peak":2}'] [--tries 40] [--until 'playing peak 3'] [--more 240]
//     [--out <script.json>] [--name <name>] [--frames 30] [--shots 0,300,...]
//
// With --tries it plays that many seeds from --seed on and prints how each went (nothing is written). --start is
// handed to the game's own start (games/<game>.mjs). --until ends a run --more steps after the game first stood
// where the words say: they are the beginning of what games/<game>.mjs calls where the game stands. The steps are
// played with the port's four functions (exact.mjs), as original.mjs plays them, so a script written here runs the
// same there. It only reads the checkout.
import { writeFileSync } from 'node:fs';
import { withExact } from './exact.mjs';
import { mounted, apply } from './mounted.mjs';
import { driver, rng } from './pilot.mjs';

const args = process.argv.slice(2);
const game = args.shift();
const opt = (name, otherwise) => { const i = args.indexOf(`--${name}`); return i >= 0 ? args[i + 1] : otherwise; };
if (!game) { console.error("usage: autopilot.mjs <game> --seed N --steps N [--start '{...}'] [--tries N] [--until <where it stands>] [--more N] [--out file]"); process.exit(2); }
const seed0 = Number(opt('seed', 1)), steps = Number(opt('steps', 3000)), tries = Number(opt('tries', 0)), more = Number(opt('more', 240));
const start = opt('start') ? JSON.parse(opt('start')) : null;
const until = opt('until', null);
const { pilot, habits, outcome } = await import(`./games/${game}.pilot.mjs`);

async function play(seed) {
  const script = { game, steps, ...(start ? { start } : {}) };
  const { adapter, port, game: g } = await mounted(script);
  const rnd = rng(seed), m = habits(rnd), events = [];
  const drive = driver((e) => { events.push(e); apply(port, e); });
  let reached = null, last = steps;
  for (let step = 1; step <= steps; step++) {
    drive(step, pilot(g, rnd, m));
    withExact(() => port.step());
    port.voices();
    if (until && reached === null && adapter.stands(g).startsWith(until)) { reached = step; last = Math.min(steps, step + more); }
    if (step >= last) break;
  }
  return { script: { ...script, steps: Math.min(steps, last), events }, reached, end: outcome(g) };
}

if (tries > 0) {
  for (let seed = seed0; seed < seed0 + tries; seed++) {
    const r = await play(seed);
    console.log(`seed ${seed}: ${until ? (r.reached === null ? 'never' : `at step ${r.reached}`) : ''} ${JSON.stringify(r.end)}`);
  }
} else {
  const r = await play(seed0);
  const name = opt('name', `pilot-${seed0}`);
  const script = { game, name, steps: r.script.steps, frames: Number(opt('frames', 30)), shots: (opt('shots', '') || '').split(',').filter(Boolean).map(Number), ...(start ? { start } : {}), events: r.script.events };
  const out = opt('out');
  const text = JSON.stringify(script).replace('"events":[', '"events":[\n').replace(/\],\[/g, '],\n[') + '\n';
  if (out) writeFileSync(out, text); else process.stdout.write(text);
  console.error(`${name}: ${script.steps} steps, ${script.events.length} events; ${until ? (r.reached === null ? 'never there' : `there at step ${r.reached}`) : ''} ${JSON.stringify(r.end)}`);
}
