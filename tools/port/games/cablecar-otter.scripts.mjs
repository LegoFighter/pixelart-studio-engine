// Writes the three scripts of Cablecar Otter that no pilot plays: one in which nobody touches anything until the
// avalanche has buried the otter, one that uses every key and every button the game knows, and one that asks for
// every sound.
//
//   ORIGINALS=<checkout of the games> tools/port/node.sh games/cablecar-otter.scripts.mjs tools/port/scripts/cablecar-otter
//
// Both are written by playing the original, because some of what they do depends on where things are when it is
// done (a click on a cabin needs the cabin's place on the screen; a press after the end needs the end).
import { writeFileSync } from 'node:fs';
import { withExact } from '../exact.mjs';
import { mounted, apply } from '../mounted.mjs';
import { driver, rng } from '../pilot.mjs';
import { pilot, habits } from './cablecar-otter.pilot.mjs';

const out = process.argv[2];
if (!out) { console.error('usage: cablecar-otter.scripts.mjs <folder of the scripts>'); process.exit(2); }

// a script in the making: events are applied to the running original as they are written down
async function writer(script) {
  const { port, game } = await mounted(script);
  const events = [];
  let step = 0;
  const rnd = rng(script.seed ?? 5);
  const m = habits(rnd);
  const w = {
    game,
    get step() { return step; },
    key(code, down, key) { events.push(key ? [step + 1, 'key', code, down ? 1 : 0, key] : [step + 1, 'key', code, down ? 1 : 0]); port.key(code, down, key ?? ''); },
    pointer(what, x, y, button = 0) { events.push([step + 1, 'pointer', what, x, y, button]); port.pointer(what, x, y, button); },
    blur() { events.push([step + 1, 'blur']); port.blur(); },
    run(n = 1) { for (let i = 0; i < n; i++) { withExact(() => port.step()); port.voices(); step += 1; } },
    until(test, most = 3000) { while (!test() && most-- > 0) w.run(); if (most <= 0) throw new Error(`${script.name}: never got there (step ${step})`); },
    tap(code, hold = 2, key) { w.key(code, true, key); w.run(hold); w.key(code, false, key); },
    // the pilot plays until `test` holds (games/<game>.pilot.mjs), and lets go of everything
    pilot(test, most = 600) {
      const drive = driver((e) => { events.push(e); apply(port, e); });
      while (!test() && most-- > 0) {
        drive(step + 1, pilot(game, rnd, m));
        w.run();
      }
      drive.release(step + 1);
      if (most <= 0) throw new Error(`${script.name}: the pilot never got there (step ${step})`);
    },
    write(shots) {
      const all = { game: script.game, name: script.name, steps: step, frames: 30, shots, ...(script.best ? { best: script.best } : {}), events };
      writeFileSync(`${out}/${script.name}.json`, JSON.stringify(all).replace('"events":[', '"events":[\n').replace(/\],\[/g, '],\n[') + '\n');
      console.log(`${script.name}: ${step} steps, ${events.length} events`);
    },
  };
  return w;
}

// ---- buried: nothing is pressed; the avalanche takes all three hearts. A best score from an earlier day is kept.
{
  const w = await writer({ game: 'cablecar-otter', name: 'buried', best: 4200 });
  w.until(() => w.game.otter.hearts === 2);
  const firstHit = w.step;
  w.until(() => w.game.status === 'gameover');
  const over = w.step;
  w.run(8);
  w.tap('Space');                                   // too early: the ending holds for half a second
  w.run(50);
  w.pointer('down', 190, 120); w.run(3); w.pointer('up', 190, 120);   // a click plays again
  w.run(150);
  w.write([0, firstHit + 6, over + 20, over + 70]);
}

// ---- controls: every key and every button once, each where it does something. Between the parts the pilot plays,
// so the otter keeps ahead of the avalanche.
{
  const w = await writer({ game: 'cablecar-otter', name: 'controls' });
  const g = w.game;
  const shots = [0];
  const on = (mode) => () => g.status === 'playing' && g.otter.mode === mode;
  w.run(4);
  // the card of controls: H opens and closes it, ? opens it, Escape closes it; the game runs on under it
  w.tap('KeyH'); w.run(14); shots.push(w.step); w.tap('KeyH'); w.run(4);
  w.tap('Slash', 2, '?'); w.run(6); w.tap('Escape'); w.run(4);
  // open again: a click beside the card closes it and is no jump; open again: a key of the game closes it and counts
  w.tap('KeyH'); w.run(4); w.pointer('down', 8, 200); w.run(2); w.pointer('up', 8, 200); w.run(4);
  w.tap('KeyH'); w.run(4);
  // A and D, then the arrows
  w.key('KeyD', true); w.run(14); w.key('KeyD', false); w.run(3);
  w.key('KeyA', true); w.run(8); w.key('KeyA', false); w.run(3);
  w.key('ArrowLeft', true); w.run(5); w.key('ArrowLeft', false);
  w.key('ArrowRight', true);
  // the four keys that jump: Z off the rim of the ledge, J to catch what is in reach
  w.until(() => g.otter.x >= 96, 200);
  w.tap('KeyZ', 12);
  w.until(() => g.otter.vy > -40, 60);
  w.tap('KeyJ', 2);
  w.key('ArrowRight', false);
  w.pilot(on('roof'), 600);
  shots.push(w.step);
  // on a cabin's roof: the four keys that throw, each at the partner cabin
  w.tap('KeyX'); w.run(18);
  w.tap('KeyK'); w.run(18);
  w.tap('ShiftLeft'); w.run(18);
  w.tap('ShiftRight'); w.run(18);
  shots.push(w.step);
  // down and jump drop into a swing; W reels in to the roof; again with the arrows and Enter; then Space leaps off
  w.until(on('roof'), 200);
  w.key('KeyS', true); w.tap('Enter', 2); w.key('KeyS', false); w.run(10);
  w.key('KeyA', true); w.run(8); w.key('KeyA', false); w.key('KeyD', true); w.run(10); w.key('KeyD', false);
  shots.push(w.step);
  w.key('KeyW', true); w.until(on('roof'), 120); w.key('KeyW', false); w.run(4);
  w.key('ArrowDown', true); w.tap('Space', 2); w.key('ArrowDown', false); w.run(6);
  w.key('ArrowUp', true); w.until(on('roof'), 120); w.key('ArrowUp', false); w.run(4);
  // M turns the sound off: a throw and a leap without a sound; M turns it on again
  w.tap('KeyM'); w.run(3); w.tap('KeyX'); w.run(8);
  w.key('ArrowRight', true); w.tap('Space', 10); w.run(6); w.tap('KeyM'); w.key('ArrowRight', false);
  w.pilot(() => on('ground')() && g.otter.x > 280, 900);
  // the pointer: a click on a cabin throws at it
  const cabin = () => g.gondolas.map((c) => ({ x: Math.round(c.x - g.camX), y: Math.round(c.y) })).filter((p) => p.x > 20 && p.x < 364).sort((a, b) => Math.abs(a.x - 230) - Math.abs(b.x - 230))[0];
  w.until(() => g.otter.snowballs > 0 && g.otter.throwCooldown <= 0 && !!cabin(), 60);
  const at = cabin();
  w.pointer('move', at.x - 30, at.y - 30); w.run(2);
  w.pointer('down', at.x + 3, at.y - 2); w.run(2); w.pointer('up', at.x + 3, at.y - 2); w.run(18);
  shots.push(w.step);
  // the right button throws at where it points, whatever is there
  w.pointer('down', 300, 40, 2); w.run(2); w.pointer('up', 300, 40, 2); w.run(18);
  // a click on nothing is a jump, and holding the button holds the jump; a short click is a short jump
  w.pointer('down', 12, 30); w.run(20); w.pointer('up', 12, 30); w.run(24);
  w.pointer('down', 14, 32); w.run(1); w.pointer('up', 14, 32); w.run(24);
  // the window loses the focus while right is held: the key is let go, and its release that comes later is nothing
  w.key('ArrowRight', true); w.run(12); w.blur(); w.run(14); w.key('ArrowRight', false);
  shots.push(w.step);
  w.pilot(() => g.status === 'playing' && g.peak === 1 && g.otter.x > 520, 900);
  shots.push(w.step);
  // R starts again, with its click
  w.tap('KeyR'); w.run(50);
  shots.push(w.step);
  w.write(shots);
}

// ---- sounds: each of the sixteen sounds the rules name, asked of the game directly (a script's "sounds": the game
// plays them as if its rules had named them), three times: without a pitch, lower, higher. Then R, for its click.
{
  const kinds = ['jump', 'land', 'clamp', 'swing_launch', 'catapult', 'throw', 'snow_hit', 'pulley_shift', 'rescue', 'bell', 'shatter', 'hurt', 'avalanche_warn', 'peak_clear', 'victory', 'gameover'];
  const sounds = [];
  let step = 40;
  for (const pitch of [null, 0.85, 1.24]) for (const kind of kinds) { sounds.push([step, kind, pitch]); step += 6; }
  const script = { game: 'cablecar-otter', name: 'sounds', steps: step + 20, frames: 120, shots: [], sounds, events: [[step + 4, 'key', 'KeyR', 1], [step + 6, 'key', 'KeyR', 0]] };
  writeFileSync(`${out}/sounds.json`, JSON.stringify(script).replace('"sounds":[', '"sounds":[\n').replace(/\],\[/g, '],\n[') + '\n');
  console.log(`sounds: ${script.steps} steps, ${sounds.length} sounds`);
}
