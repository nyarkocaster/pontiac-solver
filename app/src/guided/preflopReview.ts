// Prices the hero's decisions before the flop in a heads-up hand against a solved chart.
import type { Preflop, PreNode } from "./api3";
import { chartFor } from "./preflopCharts";

/** One play before the flop: who made it and what it was. `size` is the amount raised to, in big blinds. */
export interface PreStep { who: "SB" | "BB"; what: "limp" | "check" | "call" | "raise"; size?: number }
/** What a hand needs to be looked up: the stack each player started with and the ante each paid (big blinds), the plays, and which seat is the hero's. */
export interface PreLine { stack: number; ante: number; heroIsSB: boolean; steps: PreStep[] }

export interface PreRow {
  /** what the hero was facing, in the chart's words */
  situation: string;
  actions: string[]; freqs: number[]; values: number[];
  chosen: number; best: number;
  /** what the play gave up against the best one, in big blinds */
  loss: number;
  /** set when the size played is not in the chart and the nearest one was priced */
  playedAs: string;
}
export interface PreReview { rows: PreRow[]; total: number; chart: string; note: string }

/** "AhKd" -> "AKo", "7s7d" -> "77" */
export function handClass(hand: string): string {
  const R = "23456789TJQKA";
  const [a, b] = [hand[0].toUpperCase(), hand[2].toUpperCase()];
  if (a === b) return a + b;
  const [hi, lo] = R.indexOf(a) > R.indexOf(b) ? [a, b] : [b, a];
  return hi + lo + (hand[1].toLowerCase() === hand[3].toLowerCase() ? "s" : "o");
}

/** A play in the chart's own list of actions: the nearest raise when the size is not there. */
function findAction(node: PreNode, step: PreStep, stack: number): { index: number; exact: boolean } | null {
  const at = (re: RegExp) => node.actions.findIndex((a) => re.test(a));
  if (step.what === "limp") { const i = at(/^Limp/); return i < 0 ? null : { index: i, exact: true }; }
  if (step.what === "check") { const i = at(/^Check/); return i < 0 ? null : { index: i, exact: true }; }
  if (step.what === "call") { const i = at(/^Call/); return i < 0 ? null : { index: i, exact: true }; }
  const size = step.size ?? 0;
  const allIn = at(/^All-in/);
  if (allIn >= 0 && size >= stack - 0.26) return { index: allIn, exact: true };
  const raises = node.actions.map((a, i) => ({ i, to: Number((/(?:Raise|Re-raise) to ([\d.]+)/.exec(a) ?? [])[1]) })).filter((x) => Number.isFinite(x.to));
  const all = allIn >= 0 ? [...raises, { i: allIn, to: stack }] : raises;
  if (!all.length) return null;
  const best = all.sort((p, q) => Math.abs(p.to - size) - Math.abs(q.to - size))[0];
  return { index: best.i, exact: Math.abs(best.to - size) < 0.051 };
}

/** Follows the plays through the chart and prices each of the hero's. */
export function priceLine(chart: Preflop, line: PreLine, hand: string): PreReview {
  const cls = chart.classes.indexOf(handClass(hand));
  const out: PreReview = { rows: [], total: 0, chart: `${line.stack} bb${line.ante ? " with the ante" : ", no ante"}`, note: "" };
  if (cls < 0) { out.note = "The hand could not be found in the chart."; return out; }
  let node: PreNode | undefined = chart.nodes[0];
  for (const step of line.steps) {
    if (!node) break;
    const seat = node.player === "Small blind" ? "SB" : "BB";
    if (seat !== step.who) { out.note = "The plays before the flop do not follow the order the chart has, so they were not priced past this point."; break; }
    const hit = findAction(node, step, line.stack);
    if (!hit) { out.note = `The chart has no “${step.what}” at “${node.situation}”, so the plays from there on were not priced.`; break; }
    if ((line.heroIsSB ? "SB" : "BB") === step.who && node.values) {
      const values = node.values.map((v) => v[cls]); const freqs = node.strategy.map((v) => v[cls]);
      const best = values.indexOf(Math.max(...values));
      const loss = Math.max(0, values[best] - values[hit.index]);
      out.rows.push({ situation: node.situation, actions: node.actions, freqs, values, chosen: hit.index, best, loss, playedAs: hit.exact ? "" : `raise to ${step.size}` });
      // a play the chart makes at least 5% of the time, or one within 0.02 bb of the best, costs nothing worth counting
      if (!(freqs[hit.index] >= 0.05 || loss <= 0.02)) out.total += loss;
    }
    const next: number = node.next[hit.index];
    node = next >= 0 ? chart.nodes[next] : undefined;
  }
  return out;
}

/** The whole lookup: the chart for the stack and ante, loaded and read. `null` when no chart covers the hand. */
export async function reviewPreflop(line: PreLine, hand: string): Promise<PreReview | null> {
  const c = chartFor(Math.round(line.stack), line.ante > 0 ? 0.125 : 0);
  if (!c || Math.abs(line.stack - Math.round(line.stack)) > 0.26) return null;
  return priceLine(await c.load(), line, hand);
}
export const preVerdict = (r: PreRow) => {
  const share = r.freqs[r.chosen] ?? 0;
  if (r.chosen === r.best || r.loss <= 0.02) return share >= 0.05 ? "Fine: the chart does this too" : "Costs almost nothing, though the chart rarely does it";
  if (share >= 0.05) return "Fine: the chart mixes this in";
  return r.loss >= 0.25 ? "A real mistake" : "A small mistake";
};
