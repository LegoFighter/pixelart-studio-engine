// The twin of the port's exact.lua: sine, cosine, arc tangent and the exponential in plain arithmetic, operation for
// operation the same, so both give the same bits. A browser's own Math.sin and its like differ in the last bit from
// one browser and machine to the next; for a comparison step by step the original is given these (original.mjs,
// during its steps only), and what its own functions change is measured separately (--native).
const PIO2_1 = 1.57079632673412561417e+00, PIO2_1T = 6.07710050650619224932e-11, INVPIO2 = 6.36619772367581382433e-01;
const S1 = -1.66666666666666324348e-01, S2 = 8.33333333332248946124e-03, S3 = -1.98412698298579493134e-04;
const S4 = 2.75573137070700676789e-06, S5 = -2.50507602534068634195e-08, S6 = 1.58969099521155010221e-10;
const C1 = 4.16666666666666019037e-02, C2 = -1.38888888888741095749e-03, C3 = 2.48015872894767294178e-05;
const C4 = -2.75573143513906633035e-07, C5 = 2.08757232129817482790e-09, C6 = -1.13596475577881948265e-11;

function ksin(x, y) {
  const z = x * x;
  const w = z * z;
  const r = S2 + z * (S3 + z * S4) + z * w * (S5 + z * S6);
  const v = z * x;
  return x - ((z * (0.5 * y - v * r) - y) - v * S1);
}

function kcos(x, y) {
  const z = x * x;
  let w = z * z;
  const r = z * (C1 + z * (C2 + z * C3)) + w * w * (C4 + z * (C5 + z * C6));
  const hz = 0.5 * z;
  w = 1.0 - hz;
  return w + (((1.0 - w) - hz) + (z * r - x * y));
}

function quarter(x) {
  const n = Math.floor(x * INVPIO2 + 0.5);
  const r = x - n * PIO2_1;
  const w = n * PIO2_1T;
  const y0 = r - w;
  return [((n % 4) + 4) % 4, y0, (r - y0) - w];
}

export function sin(x) {
  const [q, y0, y1] = quarter(x);
  return q === 0 ? ksin(y0, y1) : q === 1 ? kcos(y0, y1) : q === 2 ? -ksin(y0, y1) : -kcos(y0, y1);
}

export function cos(x) {
  const [q, y0, y1] = quarter(x);
  return q === 0 ? kcos(y0, y1) : q === 1 ? -ksin(y0, y1) : q === 2 ? -kcos(y0, y1) : ksin(y0, y1);
}

const AT = [
  3.33333333333329318027e-01, -1.99999999998764832476e-01, 1.42857142725034663711e-01, -1.11111104054623557880e-01,
  9.09088713343650656196e-02, -7.69187620504482999495e-02, 6.66107313738753120669e-02, -5.83357013379057348645e-02,
  4.97687799461593236017e-02, -3.65315727442169155270e-02, 1.62858201153657823623e-02,
];
const ATAN_HI = [0, 4.63647609000806093515e-01, 7.85398163397448278999e-01, 9.82793723247329054082e-01, 1.57079632679489655800e+00];
const ATAN_LO = [0, 2.26987774529616870924e-17, 3.06161699786838301793e-17, 1.39033110312309984516e-17, 6.12323399573676603587e-17];

function atanPos(x) {
  let id = 0;
  if (x < 0.4375) {
    if (x < 1.862645149230957e-09) return x;
  } else if (x < 0.6875) {
    id = 1; x = (2.0 * x - 1.0) / (2.0 + x);
  } else if (x < 1.1875) {
    id = 2; x = (x - 1.0) / (x + 1.0);
  } else if (x < 2.4375) {
    id = 3; x = (x - 1.5) / (1.0 + 1.5 * x);
  } else {
    id = 4; x = -1.0 / x;
  }
  const z = x * x;
  const w = z * z;
  const s1 = z * (AT[0] + w * (AT[2] + w * (AT[4] + w * (AT[6] + w * (AT[8] + w * AT[10])))));
  const s2 = w * (AT[1] + w * (AT[3] + w * (AT[5] + w * (AT[7] + w * AT[9]))));
  if (id === 0) return x - x * (s1 + s2);
  return ATAN_HI[id] - ((x * (s1 + s2) - ATAN_LO[id]) - x);
}

const PI = 3.141592653589793, PI_LO = 1.2246467991473531772e-16;

export function atan2(y, x) {
  if (y === 0) return x >= 0 ? 0 : PI;
  if (x === 0) return y < 0 ? -PI / 2 : PI / 2;
  const z = atanPos(Math.abs(y / x));
  if (x > 0) return y > 0 ? z : -z;
  return y > 0 ? PI - (z - PI_LO) : (z - PI_LO) - PI;
}

const LN2_HI = 6.93147180369123816490e-01, LN2_LO = 1.90821492927058770002e-10, INVLN2 = 1.44269504088896338700e+00;
const P1 = 1.66666666666666019037e-01, P2 = -2.77777777770155933842e-03, P3 = 6.61375632143793436117e-05;
const P4 = -1.65339022054652515390e-06, P5 = 4.13813679705723846039e-08;

export function exp(x) {
  let k = 0, hi = x, lo = 0.0;
  if (Math.abs(x) > 0.34657359027997264) {
    k = x < 0 ? -Math.floor(-x * INVLN2 + 0.5) : Math.floor(x * INVLN2 + 0.5);
    hi = x - k * LN2_HI;
    lo = k * LN2_LO;
    x = hi - lo;
  }
  const t = x * x;
  const c = x - t * (P1 + t * (P2 + t * (P3 + t * (P4 + t * P5))));
  if (k === 0) return 1.0 - ((x * c) / (c - 2.0) - x);
  let y = 1.0 - ((lo - (x * c) / (2.0 - c)) - hi);
  for (; k > 0; k--) y *= 2.0;
  for (; k < 0; k++) y *= 0.5;
  return y;
}

/** Runs `run` with Math's own four replaced by the ones above, and puts them back. */
export function withExact(run) {
  const own = { sin: Math.sin, cos: Math.cos, atan2: Math.atan2, exp: Math.exp };
  Object.assign(Math, { sin, cos, atan2, exp });
  try { return run(); } finally { Object.assign(Math, own); }
}

// The numbers both twins are tried with, and the fingerprint of what they answer (64-bit FNV-1a over the bits of
// every answer): `node exact.mjs` prints it with the largest distance to Math's own answers; the port's test holds
// exact.lua to the same fingerprint (traces/exact.json).
export function fingerprint() {
  const bits = new DataView(new ArrayBuffer(8));
  let h = 0xcbf29ce484222325n, worst = { sin: 0, cos: 0, atan2: 0, exp: 0 };
  const ulp = (v) => { bits.setFloat64(0, Math.abs(v)); const b = bits.getBigUint64(0); bits.setBigUint64(0, b + 1n); return bits.getFloat64(0) - Math.abs(v); };
  const take = (name, mine, theirs) => {
    bits.setFloat64(0, mine + 0);
    h = BigInt.asUintN(64, (h ^ bits.getBigUint64(0)) * 0x100000001b3n);
    worst[name] = Math.max(worst[name], Math.abs(mine - theirs) / ulp(theirs));
  };
  for (let i = 0; i < 40000; i++) {
    const a = (i * 7919 % 20011 - 10005) / 13;      // -770 to 770
    const b = (i * 104729 % 30011 - 15005) / 1877;  // -8 to 8
    take('sin', sin(a), Math.sin(a));
    take('cos', cos(a), Math.cos(a));
    take('sin', sin(b), Math.sin(b));
    take('cos', cos(b), Math.cos(b));
    take('atan2', atan2(b, a), Math.atan2(b, a));
    take('atan2', atan2(a, b), Math.atan2(a, b));
    take('exp', exp(b), Math.exp(b));
    take('exp', exp(b / 64), Math.exp(b / 64));
  }
  return { answers: 320000, fnv: h.toString(16).padStart(16, '0'), worst };
}

if (import.meta.url === `file://${process.argv[1]}`) console.log(JSON.stringify(fingerprint()));
