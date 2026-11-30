// Tools for widening and tightening ranges written as text ("TT+,AJs+,KQo:0.5").
// STRENGTH lists the 169 starting hands from most to least playable. The order blends all-in equity
// against any hand, against the best half of hands and against the best fifth, then nudges suited
// and connected hands up and big cards with weak offsuit kickers down, the way opening ranges are built.
export const STRENGTH: string[] = ["AA", "KK", "QQ", "JJ", "AKs", "TT", "AQs", "99", "AKo", "AJs", "88", "AQo", "ATs", "KQs", "77", "AJo", "KJs", "66", "A9s", "ATo", "QJs", "A8s", "55", "KQo", "KTs", "QTs", "A9o", "A7s", "JTs", "44", "A6s", "A5s", "KJo", "A4s", "A8o", "A3s", "K9s", "33", "A2s", "Q9s", "J9s", "KTo", "T9s", "QJo", "K8s", "22", "K7s", "A7o", "QTo", "K6s", "98s", "Q8s", "T8s", "J8s", "JTo", "K5s", "K9o", "87s", "A6o", "K4s", "A5o", "Q7s", "97s", "K3s", "Q6s", "76s", "Q9o", "Q5s", "K8o", "K2s", "T7s", "A4o", "J7s", "65s", "86s", "Q4s", "A3o", "J9o", "Q3s", "T9o", "J6s", "75s", "96s", "Q8o", "Q2s", "J5s", "A2o", "T6s", "J4s", "K7o", "J8o", "J3s", "98o", "K6o", "T5s", "T8o", "J2s", "85s", "95s", "54s", "T4s", "K5o", "64s", "T3s", "Q7o", "74s", "T7o", "87o", "T2s", "97o", "53s", "84s", "Q6o", "K4o", "94s", "93s", "63s", "43s", "J7o", "76o", "K3o", "73s", "Q5o", "T6o", "92s", "86o", "96o", "83s", "52s", "82s", "65o", "K2o", "Q4o", "62s", "75o", "J6o", "42s", "T5o", "72s", "32s", "85o", "Q3o", "54o", "95o", "J5o", "T4o", "64o", "T3o", "Q2o", "74o", "J4o", "53o", "T2o", "84o", "94o", "J3o", "93o", "63o", "43o", "73o", "92o", "83o", "J2o", "52o", "82o", "62o", "42o", "72o", "32o"];

// Hands that normally re-raise before the flop instead of calling. A calling range gets these last.
export const RERAISE = ["AA", "KK", "QQ", "AKs", "AKo"];
// The order hands join a calling range: pairs that can flop a set, suited big cards and suited
// connectors first; offsuit hands later; the re-raising hands only at the very end.
const CALL_FIRST = [
  "JJ", "TT", "99", "AQs", "88", "AJs", "KQs", "77", "ATs", "KJs", "QJs", "66", "JTs", "55", "KTs", "QTs", "AQo", "44", "T9s", "33", "22",
  "98s", "A5s", "87s", "A9s", "76s", "J9s", "65s", "A4s", "K9s", "Q9s", "T8s", "AJo", "KQo", "54s", "A8s", "97s", "A3s", "A2s", "A7s", "A6s",
  "86s", "75s", "64s", "KJo", "QJo", "ATo", "JTo",
];
export const CALLING: string[] = [...CALL_FIRST, ...STRENGTH.filter((h) => !CALL_FIRST.includes(h) && !RERAISE.includes(h)), ...RERAISE.slice().reverse()];
export type RangeKind = "open" | "call";
/** A range with no aces or kings in it at full weight is treated as a calling range. */
export const guessKind = (p: ParsedRange): RangeKind => ((p.weights.get("AA") ?? 0) >= 0.5 || (p.weights.get("KK") ?? 0) >= 0.5 ? "open" : "call");

const RANKS = "AKQJT98765432";
const rank = new Map(STRENGTH.map((h, i) => [h, i]));
export const comboCount = (h: string) => (h.length === 2 ? 6 : h[2] === "s" ? 4 : 12);
const TOTAL = 1326;

/** A range split into hand classes with weights, plus any exact-card entries ("KhJh") kept as written. */
export interface ParsedRange { weights: Map<string, number>; extras: string[] }

function classesOf(tok: string): string[] | null {
  const pair = (r: number) => RANKS[r] + RANKS[r];
  const two = (a: number, b: number, suf: string) => (suf ? [RANKS[a] + RANKS[b] + suf] : [RANKS[a] + RANKS[b] + "s", RANKS[a] + RANKS[b] + "o"]);
  const m = /^([AKQJT2-9])([AKQJT2-9])([so]?)(\+)?$/.exec(tok);
  const d = /^([AKQJT2-9])([AKQJT2-9])([so]?)-([AKQJT2-9])([AKQJT2-9])([so]?)$/.exec(tok);
  if (m) {
    let a = RANKS.indexOf(m[1]), b = RANKS.indexOf(m[2]);
    if (a === b) { if (m[3]) return null; const out = []; for (let r = m[4] ? 0 : a; r <= a; r++) out.push(pair(r)); return out; }
    if (a > b) [a, b] = [b, a];
    const out: string[] = [];
    for (let k = m[4] ? a + 1 : b; k <= b; k++) out.push(...two(a, k, m[3]));
    return out;
  }
  if (d) {
    let a = RANKS.indexOf(d[1]), b = RANKS.indexOf(d[2]), c = RANKS.indexOf(d[4]), e = RANKS.indexOf(d[5]);
    if (d[3] !== d[6]) return null;
    if (a === b && c === e) { const out = []; for (let r = Math.min(a, c); r <= Math.max(a, c); r++) out.push(pair(r)); return out; }
    if (a > b) [a, b] = [b, a]; if (c > e) [c, e] = [e, c];
    if (a !== c || a === b || c === e) return null;
    const out: string[] = [];
    for (let k = Math.min(b, e); k <= Math.max(b, e); k++) out.push(...two(a, k, d[3]));
    return out;
  }
  return null;
}

export function parseRange(text: string): ParsedRange {
  const weights = new Map<string, number>(); const extras: string[] = [];
  for (const raw of (text ?? "").split(",")) {
    const t = raw.trim(); if (!t) continue;
    const [body, w] = t.split(":");
    const cls = classesOf(body.trim());
    if (!cls) { extras.push(t); continue; }
    const weight = w === undefined ? 1 : Math.max(0, Math.min(1, parseFloat(w) || 0));
    for (const c of cls) weights.set(c, weight);
  }
  return { weights, extras };
}

/** Share of all starting hands in the range, 0 to 100 (exact-card entries count one hand each). */
export function rangePercent(p: ParsedRange): number {
  let n = p.extras.length;
  p.weights.forEach((w, h) => { n += w * comboCount(h); });
  return (n / TOTAL) * 100;
}

/** Writes hand classes back as compact text: "TT+", "99-66", "A5s+", "K9s-K6s". */
export function formatRange(p: ParsedRange): string {
  const out: string[] = [];
  const full = (h: string) => (p.weights.get(h) ?? 0) >= 1;
  // pairs
  for (let r = 0; r < 13; ) {
    if (!full(RANKS[r] + RANKS[r])) { r++; continue; }
    let e = r; while (e + 1 < 13 && full(RANKS[e + 1] + RANKS[e + 1])) e++;
    const lo = RANKS[e] + RANKS[e], hi = RANKS[r] + RANKS[r];
    out.push(r === 0 ? (e === 0 ? "AA" : lo + "+") : e === r ? hi : `${hi}-${lo}`);
    r = e + 1;
  }
  for (const suf of ["s", "o"]) for (let a = 0; a < 12; a++) {
    for (let k = a + 1; k < 13; ) {
      if (!full(RANKS[a] + RANKS[k] + suf)) { k++; continue; }
      let e = k; while (e + 1 < 13 && full(RANKS[a] + RANKS[e + 1] + suf)) e++;
      const hi = RANKS[a] + RANKS[k] + suf, lo = RANKS[a] + RANKS[e] + suf;
      out.push(k === a + 1 ? (e === k ? hi : lo + "+") : e === k ? hi : `${hi}-${lo}`);
      k = e + 1;
    }
  }
  for (const h of STRENGTH) { const w = p.weights.get(h) ?? 0; if (w > 0 && w < 1) out.push(`${h}:${Math.round(w * 100) / 100}`); }
  return [...out, ...p.extras].join(",");
}

/**
 * Moves a range to about `target` percent of all hands. Going up adds the next hands in the order
 * that are not yet fully in; going down removes the last hands in the order that are in. The order
 * is hand strength for an opening range, and the calling order (re-raising hands last) for a call. Hands the base range already
 * has stay as they are (including part weights) unless they are the ones removed.
 */
export function resize(base: ParsedRange, target: number, kind: RangeKind = "open"): ParsedRange {
  const ORDER = kind === "call" ? CALLING : STRENGTH;
  const weights = new Map(base.weights);
  let pct = rangePercent({ weights, extras: base.extras });
  const step = (h: string, from: number, to: number) => { weights.set(h, to); pct += ((to - from) * comboCount(h) / TOTAL) * 100; };
  if (target > pct) {
    for (const h of ORDER) {
      const w = weights.get(h) ?? 0; if (w >= 1) continue;
      const gain = ((1 - w) * comboCount(h) / TOTAL) * 100;
      if (pct + gain / 2 > target) break;
      step(h, w, 1);
    }
  } else {
    for (let i = ORDER.length - 1; i >= 0; i--) {
      const h = ORDER[i]; const w = weights.get(h) ?? 0; if (w <= 0) continue;
      const loss = (w * comboCount(h) / TOTAL) * 100;
      if (pct - loss / 2 < target) break;
      step(h, w, 0);
    }
  }
  for (const [h, w] of [...weights]) if (w <= 0) weights.delete(h);
  return { weights, extras: base.extras };
}

/** The strongest `target` percent of hands, as text. */
export const topPercent = (target: number) => formatRange(resize({ weights: new Map(), extras: [] }, target));
export const strengthRank = (h: string) => rank.get(h) ?? 999;

/** `base` with every hand of `remove` taken out, as text. */
export function without(base: string, remove: string): string {
  const b = parseRange(base); const r = parseRange(remove);
  r.weights.forEach((_w, h) => b.weights.delete(h));
  return formatRange(b);
}

/** What `importRange` made of a pasted range. */
export interface Imported { text: string; percent: number; unknown: string[]; /** hand classes whose suits had different weights, now averaged */ uneven: string[] }

const classOfCombo = (a: string, b: string): string => {
  let r1 = RANKS.indexOf(a[0]), r2 = RANKS.indexOf(b[0]);
  if (r1 === r2) return a[0] + b[0];
  if (r1 > r2) [r1, r2] = [r2, r1];
  return RANKS[r1] + RANKS[r2] + (a[1] === b[1] ? "s" : "o");
};

/**
 * Reads a preflop range written by another program and returns it in this app's text form.
 * Understood: lists of hand classes with "+" and "-" ("TT+, AJs+ KQo"), weights after a colon as a
 * fraction or a percent ("AKs:0.5", "AKs:50"), weights as bracket blocks ("[50]AQo,KJs[/50]"), and
 * exact-card lists ("AhKh:0.25,AsKs:1,..."), which are averaged into hand classes because the solver's
 * preflop ranges do not depend on suits. Separators may be commas, spaces, semicolons or new lines.
 */
export function importRange(raw: string): Imported {
  const weights = new Map<string, number>(); const unknown: string[] = [];
  const comboSum = new Map<string, number>(); const comboSeen = new Map<string, Set<string>>(); const comboVals = new Map<string, number[]>();
  const norm = (w: string | undefined, dflt: number) => { if (w === undefined || w === "") return dflt; const v = parseFloat(w); if (!isFinite(v)) return NaN; return Math.max(0, Math.min(1, v > 1 ? v / 100 : v)); };
  const take = (chunk: string, blockW: number) => {
    for (const t0 of chunk.replace(/\s*:\s*/g, ":").split(/[,;\s]+/)) {
      const t = t0.trim(); if (!t) continue;
      const [body0, w0] = t.split(":");
      const w = norm(w0, 1) * blockW;
      const combo = /^([AKQJT2-9])([shdc])([AKQJT2-9])([shdc])$/i.exec(body0);
      if (combo && !isNaN(w)) {
        const a = combo[1].toUpperCase() + combo[2].toLowerCase(), b = combo[3].toUpperCase() + combo[4].toLowerCase();
        if (a === b) { unknown.push(t); continue; }
        const cls = classOfCombo(a, b); const key = [a, b].sort().join("");
        const seen = comboSeen.get(cls) ?? new Set<string>(); if (seen.has(key)) continue;
        seen.add(key); comboSeen.set(cls, seen); comboSum.set(cls, (comboSum.get(cls) ?? 0) + w); comboVals.set(cls, [...(comboVals.get(cls) ?? []), w]);
        continue;
      }
      const m = /^([AKQJT2-9])([AKQJT2-9])([so]?)(.*)$/i.exec(body0);
      const body = m ? m[1].toUpperCase() + m[2].toUpperCase() + m[3].toLowerCase() + m[4].toUpperCase().replace(/([AKQJT2-9]{2})([SO])/g, (_x, r, s) => r + s.toLowerCase()) : body0;
      const cls = classesOf(body);
      if (!cls || isNaN(w)) { unknown.push(t); continue; }
      for (const c of cls) weights.set(c, w);
    }
  };
  // bracket blocks first: [50]AQo,KJs[/50] or [50.0]...[/50.0]
  let rest = raw.replace(/\[(\d+(?:\.\d+)?)\]([\s\S]*?)\[\/[\d.]*\]/g, (_x, pct: string, inner: string) => { take(inner, Math.max(0, Math.min(1, parseFloat(pct) / 100))); return " "; });
  rest = rest.replace(/\[[^\]]*\]/g, " ");
  take(rest, 1);
  const uneven: string[] = [];
  comboSum.forEach((sum, cls) => {
    const vals = comboVals.get(cls)!; const n = comboCount(cls);
    if (vals.length < n || Math.max(...vals) - Math.min(...vals) > 0.02) { if (Math.max(...vals, 0) - (vals.length < n ? 0 : Math.min(...vals)) > 0.02) uneven.push(cls); }
    weights.set(cls, Math.round((sum / n) * 1000) / 1000);
  });
  for (const [h, w] of [...weights]) if (w <= 0) weights.delete(h);
  const p = { weights, extras: [] as string[] };
  return { text: formatRange3(p), percent: rangePercent(p), unknown, uneven };
}

/** Like `formatRange`, but part weights keep three decimal places (imported ranges are mostly mixed). */
function formatRange3(p: ParsedRange): string {
  const whole = formatRange({ weights: new Map([...p.weights].filter(([, w]) => w >= 1)), extras: [] });
  const parts = STRENGTH.filter((h) => { const w = p.weights.get(h) ?? 0; return w > 0 && w < 1; }).map((h) => `${h}:${p.weights.get(h)}`);
  return [whole, ...parts].filter(Boolean).join(",");
}
