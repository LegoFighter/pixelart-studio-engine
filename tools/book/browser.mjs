// What the sheet-based games need of a browser to read their PNG sprites: Image, createImageBitmap, a canvas that
// hands back the pixels, and fetch from the game's own public folder.
import { readFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';

export function decodePng(buf) {
  const b = Buffer.from(buf);
  let p = 8, w = 0, h = 0, depth = 8, type = 6, pal = null, trns = null; const idat = [];
  while (p < b.length) {
    const len = b.readUInt32BE(p), kind = b.toString('latin1', p + 4, p + 8), data = b.subarray(p + 8, p + 8 + len);
    if (kind === 'IHDR') { w = data.readUInt32BE(0); h = data.readUInt32BE(4); depth = data[8]; type = data[9]; if (data[12]) throw new Error('interlaced png'); }
    else if (kind === 'PLTE') pal = data; else if (kind === 'tRNS') trns = data; else if (kind === 'IDAT') idat.push(data);
    p += 12 + len;
  }
  const ch = { 0: 1, 2: 3, 3: 1, 4: 2, 6: 4 }[type];
  const bpp = Math.max(1, (ch * depth) >> 3), line = Math.ceil((w * ch * depth) / 8);
  const raw = inflateSync(Buffer.concat(idat)), out = Buffer.alloc(line * h);
  for (let y = 0; y < h; y++) {
    const f = raw[y * (line + 1)], src = y * (line + 1) + 1, dst = y * line;
    for (let x = 0; x < line; x++) {
      const a = x >= bpp ? out[dst + x - bpp] : 0, up = y ? out[dst - line + x] : 0, c = x >= bpp && y ? out[dst - line + x - bpp] : 0;
      let v = raw[src + x];
      if (f === 1) v += a; else if (f === 2) v += up; else if (f === 3) v += (a + up) >> 1;
      else if (f === 4) { const pp = a + up - c, pa = Math.abs(pp - a), pb = Math.abs(pp - up), pc = Math.abs(pp - c); v += pa <= pb && pa <= pc ? a : pb <= pc ? up : c; }
      out[dst + x] = v & 255;
    }
  }
  const rgba = new Uint8ClampedArray(w * h * 4);
  const sample = (y, i) => {           // the i-th sample of row y, for depths below 8 too
    if (depth === 8) return out[y * line + i];
    if (depth === 16) return out[y * line + i * 2];
    const bit = i * depth, byte = out[y * line + (bit >> 3)];
    return (byte >> (8 - depth - (bit & 7))) & ((1 << depth) - 1);
  };
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const o = (y * w + x) * 4;
    if (type === 6) { rgba[o] = sample(y, x * 4); rgba[o + 1] = sample(y, x * 4 + 1); rgba[o + 2] = sample(y, x * 4 + 2); rgba[o + 3] = sample(y, x * 4 + 3); }
    else if (type === 2) { rgba[o] = sample(y, x * 3); rgba[o + 1] = sample(y, x * 3 + 1); rgba[o + 2] = sample(y, x * 3 + 2); rgba[o + 3] = 255; }
    else if (type === 3) { const i = sample(y, x); rgba[o] = pal[i * 3]; rgba[o + 1] = pal[i * 3 + 1]; rgba[o + 2] = pal[i * 3 + 2]; rgba[o + 3] = trns && i < trns.length ? trns[i] : 255; }
    else if (type === 0) { const v = sample(y, x) * (depth < 8 ? 255 / ((1 << depth) - 1) : 1); rgba[o] = rgba[o + 1] = rgba[o + 2] = v; rgba[o + 3] = 255; }
    else { const v = sample(y, x * 2); rgba[o] = rgba[o + 1] = rgba[o + 2] = v; rgba[o + 3] = sample(y, x * 2 + 1); }
  }
  return { width: w, height: h, rgba };
}

export function install(publicDir, state) {
  const noop = () => {};
  const path = (url) => `${publicDir}/${String(url).replace(/^[a-z]+:\/\/[^/]+\//, '').replace(/^(\.\/|\/)+/, '').split('?')[0]}`;
  const canvas = () => {
    const c = { width: 0, height: 0, style: {} };
    c.getContext = () => ({ imageSmoothingEnabled: false, clearRect: noop, _img: null,
      drawImage(img) { this._img = img; },
      getImageData(x, y, w, h) {
        const src = this._img, data = new Uint8ClampedArray(w * h * 4);
        if (src) for (let r = 0; r < h && r + y < src.height; r++) data.set(src.rgba.subarray(((r + y) * src.width + x) * 4, ((r + y) * src.width + x + Math.min(w, src.width - x)) * 4), r * w * 4);
        return { data, width: w, height: h };
      } });
    return c;
  };
  globalThis.OffscreenCanvas = class { constructor(w, h) { Object.assign(this, canvas(), { width: w, height: h }); } };
  globalThis.Image = class {
    set src(u) {
      state.waiting++; state.fetched++;
      queueMicrotask(() => {
        try { Object.assign(this, decodePng(readFileSync(path(u)))); this.naturalWidth = this.width; this.naturalHeight = this.height; state.waiting--; this.onload?.(); }
        catch (e) { state.waiting--; console.error('missing', String(u), String(e).slice(0, 80)); this.onerror?.(e); }
      });
    }
    decode() { return Promise.resolve(); }
  };
  globalThis.createImageBitmap = async (blob) => { const bmp = decodePng(Buffer.from(await blob.arrayBuffer())); bmp.close = noop; return bmp; };
  globalThis.fetch = async (url) => {
    state.waiting++; state.fetched++;
    try { return new Response(readFileSync(path(url)), { status: 200 }); }
    catch (e) { console.error('missing', String(url)); return new Response('', { status: 404 }); }
    finally { state.waiting--; }
  };
  return canvas;
}
