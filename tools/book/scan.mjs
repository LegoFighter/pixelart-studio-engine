// Reads a game's art.ts as far as the book needs it: its top-level declarations (functions, constants, types), what
// each of them uses of the others, and the entries of its palettes. No compiler: a small tokenizer that knows
// comments, strings and templates, and the rule that a declaration starts at a keyword outside every bracket.

const KEYWORDS = new Set(['export', 'function', 'const', 'let', 'var', 'type', 'interface', 'class', 'enum', 'import', 'declare', 'async']);

/** The tokens of TypeScript source: {kind: 'id' | 'num' | 'str' | 'punct' | 'comment', text, at, end}. */
export function tokens(src) {
  const out = [];
  let i = 0;
  const n = src.length;
  const idStart = /[A-Za-z_$]/, idPart = /[A-Za-z0-9_$]/;
  // (a slash starts a regex where a value may start: after these, or at the very beginning)
  const regexAfter = (t) => !t || (t.kind === 'punct' && !')]}'.includes(t.text)) || (t.kind === 'id' && ['return', 'typeof', 'case', 'in', 'of'].includes(t.text));
  let last = null;
  const push = (kind, at, end) => { const t = { kind, text: src.slice(at, end), at, end }; out.push(t); if (kind !== 'comment') last = t; };
  const template = (from) => {            // from: the index after the opening backtick; returns the index after the closing one
    let j = from;
    while (j < n && src[j] !== '`') {
      if (src[j] === '\\') j += 2;
      else if (src[j] === '$' && src[j + 1] === '{') {
        let depth = 1; j += 2;
        while (j < n && depth > 0) {
          if (src[j] === '`') j = template(j + 1);
          else { if (src[j] === '{') depth++; else if (src[j] === '}') depth--; j++; }
        }
      } else j++;
    }
    return j + 1;
  };
  while (i < n) {
    const c = src[i];
    if (c === ' ' || c === '\t' || c === '\n' || c === '\r') { i++; continue; }
    if (c === '/' && src[i + 1] === '/') { let j = src.indexOf('\n', i); if (j < 0) j = n; push('comment', i, j); i = j; continue; }
    if (c === '/' && src[i + 1] === '*') { let j = src.indexOf('*/', i + 2); j = j < 0 ? n : j + 2; push('comment', i, j); i = j; continue; }
    if (c === '"' || c === "'") { let j = i + 1; while (j < n && src[j] !== c) j += src[j] === '\\' ? 2 : 1; push('str', i, j + 1); i = j + 1; continue; }
    if (c === '`') { const j = template(i + 1); push('str', i, j); i = j; continue; }
    if (c === '/' && regexAfter(last)) {
      let j = i + 1, cls = false;
      while (j < n && (cls || src[j] !== '/') && src[j] !== '\n') { if (src[j] === '\\') j++; else if (src[j] === '[') cls = true; else if (src[j] === ']') cls = false; j++; }
      if (src[j] === '/') { j++; while (j < n && idPart.test(src[j])) j++; push('str', i, j); i = j; continue; }
    }
    if (idStart.test(c)) { let j = i + 1; while (j < n && idPart.test(src[j])) j++; push('id', i, j); i = j; continue; }
    if (/[0-9]/.test(c) || (c === '.' && /[0-9]/.test(src[i + 1] ?? ''))) { let j = i + 1; while (j < n && /[0-9a-fA-FxXoObB_.eE]/.test(src[j])) { if ((src[j] === 'e' || src[j] === 'E') && (src[j + 1] === '-' || src[j + 1] === '+') && !/^0[xX]/.test(src.slice(i, j))) j++; j++; } push('num', i, j); i = j; continue; }
    push('punct', i, i + 1); i++;
  }
  return out;
}

/** The lines a span of the source covers, counted from 1. */
function lines(src, at, end) {
  let a = 1;
  for (let i = 0; i < at; i++) if (src.charCodeAt(i) === 10) a++;
  let b = a;
  for (let i = at; i < end; i++) if (src.charCodeAt(i) === 10) b++;
  return [a, b];
}

/** The parameters of a function, as its source names them: [{name, type, optional}]. */
function params(toks, open) {
  const list = [];
  let depth = 0, cur = [], close = open;
  for (let k = open; k < toks.length; k++) {
    const t = toks[k];
    if (t.kind === 'comment') continue;
    if (t.kind === 'punct' && '([{<'.includes(t.text)) { depth++; if (depth === 1 && k === open) continue; }
    if (t.kind === 'punct' && ')]}>'.includes(t.text)) {
      // ("=>" inside a type is no closing bracket)
      if (t.text === '>' && toks[k - 1]?.text === '=') { cur.push(t); continue; }
      depth--;
      if (depth === 0) { close = k; break; }
    }
    if (depth === 1 && t.kind === 'punct' && t.text === ',') { if (cur.length) list.push(cur); cur = []; continue; }
    cur.push(t);
  }
  if (cur.length) list.push(cur);
  const read = (ts) => {
    const name = ts[0].kind === 'id' ? ts[0].text : null;
    const colon = ts.findIndex((t) => t.kind === 'punct' && t.text === ':');
    const eq = ts.findIndex((t, k) => t.kind === 'punct' && t.text === '=' && ts[k + 1]?.text !== '>');
    const typeEnd = eq > colon && eq >= 0 ? eq : ts.length;
    const type = colon >= 0 ? ts.slice(colon + 1, typeEnd).map((t) => t.text).join(' ') : '';
    return { name, type, optional: (colon > 0 && ts[colon - 1].text === '?') || eq >= 0 };
  };
  return { list: list.map(read), close };
}

/**
 * The top-level declarations of a source, in its order. Each: {kind, name, exported, at, end, text, lines, ids, uses}
 * where text includes the comment right above it, ids are the identifiers it mentions and uses the names of other
 * declarations among them. Functions also carry params and `surface` (the index of the parameter typed PixelSurface,
 * or -1).
 */
export function declarations(src) {
  const toks = tokens(src);
  const code = toks.filter((t) => t.kind !== 'comment');
  const starts = [];
  let depth = 0, fresh = true;   // fresh: a statement may start here
  for (let k = 0; k < code.length; k++) {
    const t = code[k];
    if (t.kind === 'punct' && '([{'.includes(t.text)) depth++;
    else if (t.kind === 'punct' && ')]}'.includes(t.text)) depth--;
    // ("} as const" and "} satisfies T" go on with the declaration they close)
    if (depth === 0 && fresh && (t.kind === 'id' || t.kind === 'str') && !['as', 'satisfies', 'from'].includes(t.text)) starts.push(k);
    if (depth === 0) fresh = t.kind === 'punct' && (t.text === ';' || t.text === '}');
    else fresh = false;
  }
  // (an object or a body that closes at depth 0 lets the next statement start; a type that closes with "}" too)
  const decls = [];
  for (let s = 0; s < starts.length; s++) {
    const first = code[starts[s]];
    const endTok = s + 1 < starts.length ? code[starts[s + 1] - 1] : code[code.length - 1];
    // the comments right above belong to it: every comment between the previous declaration's end and its start
    let at = first.at;
    const prevEnd = s > 0 ? code[starts[s] - 1].end : 0;
    const above = toks.filter((t) => t.kind === 'comment' && t.at >= prevEnd && t.at < first.at);
    if (above.length) {
      // (a comment on the line the previous declaration ends on stays with that one)
      const own = above.filter((t) => src.slice(prevEnd, t.at).includes('\n') || prevEnd === 0);
      if (own.length) at = own[0].at;
    }
    const mine = code.slice(starts[s], s + 1 < starts.length ? starts[s + 1] : code.length);
    let k = 0, exported = false;
    if (mine[k]?.text === 'export') { exported = true; k++; }
    if (mine[k]?.text === 'declare') k++;
    if (mine[k]?.text === 'async') k++;
    const word = mine[k]?.text;
    let kind = 'statement', name = null, extra = {};
    if (first.kind === 'id' && KEYWORDS.has(first.text)) {
      if (word === 'function') {
        kind = 'function';
        name = mine[k + 1]?.text === '*' ? mine[k + 2]?.text : mine[k + 1]?.text;
        const open = mine.findIndex((t, j) => j > k && t.kind === 'punct' && t.text === '(');
        const p = params(mine, open);
        extra = { params: p.list, surface: p.list.findIndex((q) => /\bPixelSurface\b/.test(q.type)) };
      } else if (word === 'const' || word === 'let' || word === 'var') {
        kind = 'const';
        name = mine[k + 1]?.kind === 'id' ? mine[k + 1].text : null;
      } else if (word === 'type' || word === 'interface' || word === 'class' || word === 'enum') {
        kind = word === 'class' || word === 'enum' ? word : 'type';
        name = mine[k + 1]?.text ?? null;
      } else if (word === 'import') {
        kind = 'import';
        const from = mine.findLast((t) => t.kind === 'str');
        const names = [];
        for (let j = k + 1; j < mine.length; j++) {
          const t = mine[j];
          if (t.kind !== 'id' || ['type', 'from', 'as'].includes(t.text)) continue;
          if (mine[j + 1]?.text === 'as') continue;   // (the name after "as" is the local one)
          names.push(t.text);
        }
        extra = { from: from ? from.text.slice(1, -1) : '', names, typeOnly: mine[k + 1]?.text === 'type' };
      }
    }
    const ids = new Set();
    for (let j = 0; j < mine.length; j++) {
      const t = mine[j];
      if (t.kind === 'id' && mine[j - 1]?.text !== '.') ids.add(t.text);
      // (a property key "name:" in an object is no use of the name; a parameter or a type's field neither, but those
      // only matter when they are spelled like a declaration, which the games do not do)
    }
    decls.push({ kind, name, exported, at, end: endTok.end, text: src.slice(at, endTok.end), lines: lines(src, at, endTok.end), ids, toks: mine, ...extra });
  }
  const names = new Set(decls.map((d) => d.name).filter(Boolean));
  for (const d of decls) d.uses = [...d.ids].filter((id) => id !== d.name && names.has(id));
  return decls;
}

/** The palettes of a source: constants made with makePalette({...}); name -> Map(key -> "#rrggbb"). */
export function palettes(decls) {
  const out = new Map();
  for (const d of decls) {
    if (d.kind !== 'const' || !/=\s*makePalette\s*\(/.test(d.text)) continue;
    const entries = new Map();
    for (const m of d.text.matchAll(/^\s*([A-Za-z_$][\w$]*|"[^"]+")\s*:\s*"(#?[0-9a-fA-F]{3,8})"\s*,?/gm)) entries.set(m[1].replace(/"/g, ''), m[2].startsWith('#') ? m[2].toLowerCase() : '#' + m[2].toLowerCase());
    out.set(d.name, entries);
  }
  return out;
}

/** The keys of the palette `pal` a declaration reads as `pal.key`; null when it reads it by a computed key. */
export function paletteKeys(d, pal) {
  const keys = new Set();
  const t = d.toks;
  for (let j = 0; j < t.length; j++) {
    if (t[j].kind !== 'id' || t[j].text !== pal || t[j - 1]?.text === '.') continue;
    if (t[j + 1]?.text === '.' && t[j + 2]?.kind === 'id') keys.add(t[j + 2].text);
    else if (t[j + 1]?.text === '[') return null;
  }
  return keys;
}

/** The rows of a constant that is a list of strings (a sprite), or null. */
export function rowsOf(d) {
  if (d.kind !== 'const') return null;
  const eq = d.toks.findIndex((t) => t.kind === 'punct' && t.text === '=');
  if (eq < 0 || d.toks[eq + 1]?.text !== '[') return null;
  const rows = [];
  for (let j = eq + 2; j < d.toks.length; j++) {
    const t = d.toks[j];
    if (t.kind === 'str') rows.push(t.text.slice(1, -1));
    else if (t.kind === 'punct' && t.text === ',') continue;
    else if (t.kind === 'punct' && t.text === ']') return rows.length ? rows : null;
    else return null;
  }
  return null;
}

/** A character map (`{ k: PAL.ink, ... }`): character -> [palette, key], or null when it is something else. */
export function charMap(d) {
  if (d.kind !== 'const') return null;
  const eq = d.toks.findIndex((t) => t.kind === 'punct' && t.text === '=');
  if (eq < 0 || d.toks[eq + 1]?.text !== '{') return null;
  const map = new Map();
  let j = eq + 2;
  while (j < d.toks.length && d.toks[j].text !== '}') {
    const key = d.toks[j];
    if (!(key.kind === 'id' || key.kind === 'str' || key.kind === 'num') || d.toks[j + 1]?.text !== ':') return null;
    const [p, dot, k] = [d.toks[j + 2], d.toks[j + 3], d.toks[j + 4]];
    if (p?.kind !== 'id' || dot?.text !== '.' || k?.kind !== 'id') return null;
    map.set(key.kind === 'str' ? key.text.slice(1, -1) : key.text, [p.text, k.text]);
    j += 5;
    if (d.toks[j]?.text === ',') j++;
  }
  return map.size ? map : null;
}

/** Everything a declaration needs of its file, itself included, in the file's order: what it names, what those
 *  name, and the bare statements of the file that belong to any of it: one that names it (a table set up when the
 *  file loads), and one that calls a function which writes into a constant it needs (`buildOakTile();` fills the
 *  `OAK_TILE` a drawing function only reads). */
export function closure(decls, roots) {
  const by = new Map(decls.filter((d) => d.name).map((d) => [d.name, d]));
  const seen = new Set();
  const loose = new Set();
  const walk = (name, into = seen) => {
    if (into.has(name) || !by.has(name)) return;
    into.add(name);
    for (const u of by.get(name).uses) walk(u, into);
  };
  roots.forEach((r) => walk(r));
  // (whether a function's text assigns into a constant: NAME[...] = or NAME.x =)
  const writes = (fn, name) => new RegExp(`\\b${name}\\s*(\\[[^\\]]*\\]|\\.\\w+)\\s*[-+*/]?=[^=]`).test(fn.text);
  for (let more = true; more;) {
    more = false;
    for (const d of decls) {
      if (d.kind !== 'statement' || loose.has(d)) continue;
      let belongs = [...d.ids].some((id) => seen.has(id));
      if (!belongs) {
        const reach = new Set();
        for (const id of d.ids) walk(id, reach);
        const fns = [...reach].map((n) => by.get(n)).filter((x) => x.kind === 'function');
        belongs = [...seen].some((n) => by.get(n)?.kind === 'const' && fns.some((f) => writes(f, n)));
      }
      if (!belongs) continue;
      loose.add(d);
      more = true;
      for (const id of d.ids) walk(id);
    }
  }
  return decls.filter((d) => (d.name && seen.has(d.name)) || loose.has(d));
}

/** A palette's or character map's source with only the entries whose key is in `keep`. */
export function trimmed(d, keep) {
  const out = [];
  let inside = false;   // between the line that opens the table and the one that closes it
  let pending = [];     // comment lines inside, kept when an entry after them is
  for (const line of d.text.split('\n')) {
    if (!inside) {
      out.push(line);
      if (/[({]\s*$/.test(line) && !/^\s*(\/\/|\/\*|\*)/.test(line)) inside = true;
      continue;
    }
    const m = line.match(/^\s+([A-Za-z_$][\w$]*|"[^"]+"|'[^']+')\s*:\s*[^{]*,?\s*(\/\/.*)?$/);
    if (m) {
      if (keep.has(m[1].replace(/["']/g, ''))) out.push(...pending, line);
      pending = [];
    } else if (!line.trim()) {
      pending = [];
    } else if (/^\s*(\/\/|\/\*|\*)/.test(line)) {
      pending.push(line);
    } else {
      out.push(line);
      pending = [];
      if (/^[})\]]/.test(line)) inside = false;
    }
  }
  return out.join('\n');
}
