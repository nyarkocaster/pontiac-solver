// Finding leaks over a session: many hands are solved one after another, each decision made after
// the flop is priced against its solve, and the results are added up by street and by kind of
// difference. This file holds the plain data and the adding up; the solving is done by the result
// pages (`reviewCustom`) and driven from the setup page.

export type Verb = "fold" | "check" | "call" | "bet" | "raise" | "allin";

/** What kind of action a solve's action label is ("Bet 13", "Raise to 40", "All-in 100", "Call"...). */
export function verbOf(label: string): Verb {
  const l = label.toLowerCase();
  return l.startsWith("fold") ? "fold" : l.startsWith("check") ? "check" : l.startsWith("call") ? "call" : l.startsWith("raise") ? "raise" : l.startsWith("all") ? "allin" : "bet";
}

/** One decision as a result page reports it: amounts in the solve's own chips. */
export interface PricedRow { street: string; pot: number; did: string; best: string; didVerb: Verb; bestVerb: Verb; loss: number; share: number; nearest: boolean }
/** What a result page returns for one hand. */
export interface ReviewOutcome { ok: boolean; error: string; rows: PricedRow[]; startPot: number; stopped: string | null; secs: number }

/** One decision, in big blinds. */
export interface LeakRow { street: string; potBb: number; did: string; best: string; didVerb: Verb; bestVerb: Verb; lossBb: number; share: number; nearest: boolean }
export interface LeakHand {
  /** position in the file, from 1 */
  no: number; cards: string; board: string; players: number;
  state: "done" | "failed" | "skipped";
  note: string; secs: number; rows: LeakRow[];
  /** why the review ended before the hand did, when it did */
  stopped: string | null;
}

/** Turns a result page's rows into big blinds. `startPotBb` is the pot at the start of the solve in big blinds. */
export function toBb(o: ReviewOutcome, startPotBb: number): LeakRow[] {
  const k = o.startPot > 0 ? startPotBb / o.startPot : 0;
  return o.rows.map((r) => ({ street: r.street, potBb: r.pot * k, did: r.did, best: r.best, didVerb: r.didVerb, bestVerb: r.bestVerb, lossBb: r.loss * k, share: r.share, nearest: r.nearest }));
}

/** the name the plays before the flop go under in the report */
export const PRE_STREET = "before the flop";
/** A heads-up hand's plays before the flop, priced from a solved chart, as rows of the report. Amounts are big blinds already. */
export function preRows(rows: { actions: string[]; freqs: number[]; chosen: number; best: number; loss: number; playedAs: string }[]): LeakRow[] {
  const verb = (label: string): Verb => (/^limp/i.test(label) ? "call" : /^re-raise/i.test(label) ? "raise" : verbOf(label));
  return rows.map((r) => {
    // a play the chart makes at least 5% of the time, or within 0.02 bb of the best, gives up nothing worth counting
    const fine = (r.freqs[r.chosen] ?? 0) >= 0.05 || r.loss <= 0.02;
    const loss = fine ? 0 : r.loss;
    return { street: PRE_STREET, potBb: 2, did: r.actions[r.chosen], best: r.actions[fine ? r.chosen : r.best], didVerb: verb(r.actions[r.chosen]), bestVerb: verb(r.actions[fine ? r.chosen : r.best]), lossBb: loss, share: loss / 2, nearest: !!r.playedAs };
  });
}

const DID: Record<Verb, string> = { fold: "Folded", check: "Checked", call: "Called", bet: "Bet", raise: "Raised", allin: "Went all-in" };
const BEST: Record<Verb, string> = { fold: "folding", check: "checking", call: "calling", bet: "betting", raise: "raising", allin: "going all-in" };
/** "Called where folding was best". The same kind of action at another size is its own group. */
export const kindLabel = (did: Verb, best: Verb) => (did === best ? `${DID[did]}, but another size was best` : `${DID[did]} where ${BEST[best]} was best`);

/** A decision counts as a difference when it gives up more than half a percent of the pot, and as a real mistake from 5%. */
export const isDifference = (r: LeakRow) => r.lossBb > 0.005 * r.potBb;
export const isMistake = (r: LeakRow) => r.lossBb >= 0.05 * r.potBb;

export interface LeakSummary {
  hands: number; decisions: number; totalBb: number; perHandBb: number; mistakes: number; cutShort: number;
  byStreet: { street: string; decisions: number; lossBb: number; mistakes: number }[];
  byKind: { label: string; count: number; lossBb: number }[];
  /** `what` says it without amounts ("called where folding was best"): the solve's own chip amounts mean little across hands */
  worst: { no: number; cards: string; board: string; players: number; street: string; what: string; lossBb: number; potBb: number }[];
}

/** Adds up the reviewed hands. Only finished hands count. */
export function summarise(all: LeakHand[], worstCount = 10): LeakSummary {
  const hands = all.filter((h) => h.state === "done");
  const rows = hands.flatMap((h) => h.rows.map((r) => ({ h, r })));
  const totalBb = rows.reduce((a, x) => a + x.r.lossBb, 0);
  const byStreet = [PRE_STREET, "flop", "turn", "river"].map((street) => {
    const rs = rows.filter((x) => x.r.street === street);
    return { street, decisions: rs.length, lossBb: rs.reduce((a, x) => a + x.r.lossBb, 0), mistakes: rs.filter((x) => isMistake(x.r)).length };
  }).filter((s) => s.decisions > 0);
  const kinds = new Map<string, { label: string; count: number; lossBb: number }>();
  for (const { r } of rows) {
    if (!isDifference(r)) continue;
    const label = kindLabel(r.didVerb, r.bestVerb);
    const k = kinds.get(label) ?? { label, count: 0, lossBb: 0 };
    k.count++; k.lossBb += r.lossBb; kinds.set(label, k);
  }
  const worst = rows.filter((x) => isDifference(x.r)).sort((a, b) => b.r.lossBb - a.r.lossBb).slice(0, worstCount)
    .map(({ h, r }) => { const w = kindLabel(r.didVerb, r.bestVerb); return { no: h.no, cards: h.cards, board: h.board, players: h.players, street: r.street, what: w.charAt(0).toLowerCase() + w.slice(1), lossBb: r.lossBb, potBb: r.potBb }; });
  return {
    hands: hands.length, decisions: rows.length, totalBb, perHandBb: hands.length ? totalBb / hands.length : 0,
    mistakes: rows.filter((x) => isMistake(x.r)).length, cutShort: hands.filter((h) => h.stopped).length,
    byStreet, byKind: [...kinds.values()].sort((a, b) => b.lossBb - a.lossBb), worst,
  };
}
