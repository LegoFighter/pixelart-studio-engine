// The twin of the numbers in the Engine's library pixelcore (crates/pxs-runtime/src/pixelcore.rs, `maths`): exact.mjs
// and what the other games need besides. A browser's own differ in the last bit from one browser and machine to the
// next; an original that is compared step by step and picture by picture is run with these (whole.mjs).
import { sin, cos, atan2, exp } from './exact.mjs';
export { sin, cos, atan2, exp };

export const tan = (x) => sin(x) / cos(x);
export const asin = (x) => (Math.abs(x) <= 1 ? atan2(x, Math.sqrt((1 - x) * (1 + x))) : NaN);
export const acos = (x) => (Math.abs(x) <= 1 ? atan2(Math.sqrt((1 - x) * (1 + x)), x) : NaN);

const LN2_HI = 6.93147180369123816490e-01, LN2_LO = 1.90821492927058770002e-10;
const LG = [6.666666666666735130e-01, 3.999999999940941908e-01, 2.857142874366239149e-01, 2.222219843214978396e-01, 1.818357216161805012e-01, 1.531383769920937332e-01, 1.479819860511658591e-01];

export function log(x) {
  if (!(x > 0)) return x === 0 ? -Infinity : NaN;
  if (x === Infinity) return x;
  let m = x, k = 0;
  while (m > Math.SQRT2) { m *= 0.5; k += 1; }
  while (m < Math.SQRT1_2) { m *= 2; k -= 1; }
  const f = m - 1, hfsq = 0.5 * f * f, s = f / (2 + f), z = s * s, w = z * z;
  const t1 = w * (LG[1] + w * (LG[3] + w * LG[5]));
  const t2 = z * (LG[0] + w * (LG[2] + w * (LG[4] + w * LG[6])));
  return s * (hfsq + (t2 + t1)) + k * LN2_LO - hfsq + f + k * LN2_HI;
}

export function pow(x, y) {
  if (Math.floor(y) === y && Math.abs(y) <= 64) {
    let out = 1, base = x;
    for (let n = Math.abs(y); n > 0; n >>= 1) {
      if (n & 1) out *= base;
      base *= base;
    }
    return y < 0 ? 1 / out : out;
  }
  if (y === 0.5) return Math.sqrt(x);
  if (x === 0) return y > 0 ? 0 : Infinity;
  return exp(y * log(x));
}

export function hypot(...v) {
  let max = 0;
  for (const x of v) max = Number.isNaN(x) || Number.isNaN(max) ? NaN : Math.max(max, Math.abs(x));
  if (max === 0 || !Number.isFinite(max)) return max;
  let sum = 0, lost = 0;
  for (const x of v) {
    const n = Math.abs(x) / max, part = n * n - lost, next = sum + part;
    lost = next - sum - part;
    sum = next;
  }
  return Math.sqrt(sum) * max;
}

const MINE = { sin, cos, tan, asin, acos, atan2, exp, log, pow, hypot };

/** Runs `run` with Math's own replaced by these, and puts them back. */
export function withMaths(run) {
  const own = Object.fromEntries(Object.keys(MINE).map((k) => [k, Math[k]]));
  Object.assign(Math, MINE);
  try { return run(); } finally { Object.assign(Math, own); }
}

/** Puts these in the place of Math's own for good: for a run that does nothing but play a game. */
export const settle = () => { Object.assign(Math, MINE); };
