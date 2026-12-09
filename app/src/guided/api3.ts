// Three-way river solver API. Same transport as api.ts (Tauri in the app, dev server in a browser).
import { tracked } from "./activity";
import { invoke } from "@tauri-apps/api";
import * as me from "./api3";

const inTauri = () => typeof window !== "undefined" && "__TAURI_IPC__" in window;
const DEV_URL = "http://127.0.0.1:8765";

// Which result tab a call is for (see api.ts): each tab holds its own solve in the backend.
let slotNow = 0;
const call = <T>(cmd: string, args0: Record<string, unknown> = {}): Promise<T> => tracked(cmd, () => call0<T>(cmd, args0));
async function call0<T>(cmd: string, args0: Record<string, unknown> = {}): Promise<T> {
  const args = { slot: slotNow, ...args0 };
  if (inTauri()) return (await invoke(cmd, args)) as T;
  const res = await fetch(`${DEV_URL}/${cmd}`, { method: "POST", body: JSON.stringify(args) });
  const text = await res.text();
  if (!res.ok) throw new Error(JSON.parse(text));
  return JSON.parse(text) as T;
}

export interface Leak3 { player: number; street: string; effect: string; strength: number }
export interface Spec3 {
  ranges: [string, string, string]; board: string; pot: number; stack: number;
  /** the smallest legal opening bet, in the units of `pot` (the big blind); 0 or absent = none */
  min_bet?: number;
  flop_bet_sizes: string; flop_max_raises: number; turn_bet_sizes: string; turn_max_raises: number; turn_cards: number; river_cards: number; bet_sizes: string; raise_sizes: string; max_raises: number; allin_spr: number; threads: number;
  accuracy_pct: number; max_iter: number; leaks: Leak3[];
  stacks?: [number, number, number] | null; rake_rate?: number; rake_cap?: number;
  /** play for tournament prize money: prizes (first place first) and the stacks of players not in the hand, in the spot's chips */
  icm_payouts?: number[]; icm_others?: number[]; icm_bounties?: number[]; icm_bounty_paid_pct?: number; icm_bounty_added_pct?: number;
  /** bets and raises left out of the tree, as mwRare lists them */
  removed_lines?: string[];
  /** sizes added at single decisions: NodeView3.edit_line, "+", chips (a bet's size, or what a raise goes to on that street) */
  added_sizes?: string[];
}
export interface Summary3 {
  /** lock sets whose solves are kept aside and can be shown again without solving */
  shelf?: number[];
  base_ev: number[]; base_gain_pct: number[]; base_secs: number; base_iters: number;
  locked: boolean; locked_ev: number[]; locked_gain_pct: number[]; locked_secs: number; locked_iters: number;
  locked_nodes: number; combos: number[]; nodes: number; memory_mb: number; cancelled: boolean; error: string | null;
  /** the solver's working numbers are in memory, so the normal solve can be taken further */
  can_continue?: boolean;
  /** share of the prize pool (percent) per player, when solved for prize money */
  icm?: { base_share: number[]; locked_share: number[]; split: number[]; pct_per_chip?: number } | null;
}
export interface Cell3 { full: number; weight: number; freqs: number[]; equity: number; ev: number }
export interface Bucket3 { name: string; share: number; freqs: number[] }
export interface Combo3 { hand: string; cell: number; weight: number; freqs: number[]; equity: number; ev: number }
/** One exact hand followed through the result (see Tracked3 in multiway/src/study.rs). */
export interface Tracked3 { player: number; blocked: boolean; folded: boolean; in_range: boolean; left: number; acting: boolean; freqs: number[]; equity: number; ev: number }
export interface NodeView3 {
  tracked?: Tracked3 | null;
  /** the betting line to this point, as added_sizes and removed_lines write it */
  edit_line?: string;
  /** chips in at the start of this street by whoever has most in */
  street_base?: number;
  kind: "player" | "chance" | "terminal"; board: string[]; street: string; cards: [string, number][]; result: string; winner: number; player: number; pot: number;
  invested: number[]; folded: boolean[]; stack: number; actions: string[]; action_amounts: number[];
  action_freqs: number[]; grid: Cell3[]; buckets: Bucket3[]; combos: Combo3[]; ev: number[]; equity: number[];
  range_combos: number[]; locked: boolean; has_ev: boolean; cards_possible: number; stacks: number[]; exact: boolean; curves: [number, number][][];
}

export const mwSolve = (spec: Spec3) => call<Summary3>("mw_solve", { spec });
/** phase, step, most steps, gap to balanced play in % of the pot, and the step at which that gap was measured */
export const mwProgress = () => call<[number, number, number, number, number]>("mw_progress");
export const mwCancel = () => call<void>("mw_cancel");
export interface Estimate3 { nodes: number; memory_mb: number; combos: number[]; secs_per_iter: number; turn: boolean; start: number }
export const mwEstimate = (spec: Spec3) => call<Estimate3>("mw_estimate", { spec });
/** `hand` follows one exact hand of one player, e.g. { player: 1, hand: "AsKd" }; the answer comes back in `tracked`. */
export const mwNode = (which: "base" | "locked", history: number[], ev = true, hand?: { player: number; hand: string } | null) =>
  call<NodeView3>("mw_node", { which, history, ev, ...(hand && hand.hand ? { handPlayer: hand.player, hand: hand.hand } : {}) });
/** One thing that happened in a hand being reviewed. `who` is the player's number in the solve; `to` is the player's total on that street, in the solve's chips. */
export type Review3Step = { kind: "action"; who: number; verb: "fold" | "check" | "call" | "bet" | "raise"; to: number } | { kind: "card"; card: string };
export interface Review3Row { history: number[]; street: string; board: string[]; pot: number; player: number; hero: boolean; actions: string[]; chosen: number; played_as: string | null; freqs: number[]; evs: number[]; best: number; loss: number }
export interface Review3 { rows: Review3Row[]; total_loss: number; stopped: string | null; /** it stopped at a turn card the flop solve did not deal; solving that card exactly lets it go on */ needs_turn: { history: number[]; card: number; card_text: string } | null; /** rows from this index on come from an exact turn solve */ exact_from: number | null }
// ---- the trainer, three players
export interface Deal3 { hands: string[] }
export interface Step3 { history: number[]; events: { kind: string; who: number; label: string; amount: number; card: string; index: number }[]; board: string[]; street: string; pot: number; bets: number[]; stacks: number[]; folded: boolean[]; street_base: number; price: import("./api").DrillPrice | null; over: string | null; winners: number[]; note: string }
export const mwDrillDeal = (which: "base" | "locked", start: number[], hero: number, seed: number, hand = "") => call<Deal3>("mw_drill_deal", { which, start, hero, seed, hand });
export const mwDrillStep = (which: "base" | "locked", history: number[], hero: number, hands: string[], seed: number) => call<Step3>("mw_drill_step", { which, history, hero, hands, seed });
export const mwDrillPrice = (which: "base" | "locked", history: number[], hand: string) => call<import("./api").DrillPrice>("mw_drill_price", { which, history, hand });
export const mwReview = (which: "base" | "locked", hero: number, hand: string, steps: Review3Step[]) => call<Review3>("mw_review", { which, hero, hand, steps });
/** A bet or raise the solve hardly uses; `edit` goes into Spec3.removed_lines to solve without it. */
export interface RareLine3 { edit: string; label: string; player: number; street: string; used: number; reached: number }
export const mwRare = (threshold: number) => call<RareLine3[]>("mw_rare", { threshold });
/** After a flop solve: solve one turn card exactly (every river card) from the ranges that reach it. */
export const mwResolve = (which: "base" | "locked", history: number[], card: number) => call<Summary3>("mw_resolve", { which, history, card });

/** A strategy fixed by hand at one decision; `cells` empty = every hand. */
export interface ManualLock3 { history: number[]; cells: number[]; /** exact hands ("AhKd"): a group that can split a chart square; used in place of `cells` when given */ hands?: string[]; freqs: number[]; label?: string; /** kept in the list but left out of the next solve */ off?: boolean }
/** Solves again with hand-made locks, reusing the normal solve on screen. */
export const mwRelock = (locks: ManualLock3[], habit = true, round?: { player: number; share: number }) =>
  call<Summary3>("mw_relock", { habit, locks: locks.map((l) => ({ history: l.history, cells: l.cells, hands: l.hands ?? [], freqs: l.freqs })), ...(round ? { roundPlayer: round.player, roundShare: round.share } : {}) });
/** Keeps the locked solve on screen aside under a lock set's number (dropped instead when memory is short). */
export const mwShelve = (id: number) => call<Summary3>("mw_shelve", { id });
/** Shows a lock set's solve that was kept aside; `keep` keeps the one on screen aside first. */
export const mwUnshelve = (id: number, keep?: number) => call<Summary3>("mw_unshelve", { id, ...(keep ? { keep } : {}) });
/** Drops a lock set's solve that was kept aside. */
export const mwUnshelf = (id: number) => call<Summary3>("mw_unshelf", { id });
/** Takes the normal solve on screen further, to a tighter accuracy or for more steps. */
export const mwContinue = (accuracyPct: number, moreIters: number) => call<Summary3>("mw_continue", { accuracyPct, moreIters });
/** Puts a tab's solve aside on disk to free its memory; it comes back by itself when read. */
export const mwPark = (slot: number) => call<void>("mw_park", { slot });
/** Frees a tab's solve and deletes its file. */
export const mwDrop = (slot: number) => call<void>("mw_drop", { slot });
type Fns = typeof import("./api3");
/** The same functions as this module, each addressed to one result tab's solve. */
export function api3For(slot: number): Fns {
  const out: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(me)) {
    out[k] = typeof v !== "function" ? v : (...a: unknown[]) => { const before = slotNow; slotNow = slot; try { return (v as (...x: unknown[]) => unknown)(...a); } finally { slotNow = before; } };
  }
  return out as Fns;
}

export interface PushFold {
  stack_bb: number; small_blind: number; ante: number; jam_pct: number; call_pct: number;
  jam: number[]; call: number[]; jam_edge_bb: number[]; call_edge_bb: number[];
  ev_small_blind_bb: number; ev_big_blind_bb: number; classes: string[];
}
export const pushfoldSolve = (stack: number, sb: number, ante: number) => call<PushFold>("pushfold_solve", { stack, sb, ante });

export interface Spot3P { stacks: [number, number, number]; small_blind: number; ante: number; bb_ante: number; payouts: number[]; others: number[]; bounties?: number[]; bounty_paid_pct?: number; bounty_added_pct?: number; iterations?: number }
export interface Decision3 { id: string; title: string; pct: number; freq: number[]; edge: number[]; range: string }
export interface PushFold3 { bounties?: number[]; bounty_worth?: number[];
  players: string[]; stacks_bb: number[]; playing_for: string; value_unit: string; value: number[]; value_before: number[] | null;
  max_gain: number[]; decisions: Decision3[]; classes: string[]; iterations: number;
}
export const pushfold3Solve = (spot: Spot3P) => call<PushFold3>("pushfold3_solve", { spot });
export const icmValues = (stacks: number[], payouts: number[]) => call<number[]>("icm_values", { stacks, payouts });

// heads-up preflop with limps and raises
export interface PreNode { id: number; path: string; player: string; situation: string; actions: string[]; amounts_bb: number[]; freqs: number[]; reach: number; strategy: number[][]; range: number[]; next: number[]; /** each action's worth in big blinds for each of the 169 hands (charts and solved runs) */ values?: number[][] }
export interface FlopLine { path: string; freq: number; pot_bb: number; behind_bb: number; button_range: string; big_blind_range: string; button_share: number; solved?: boolean }
export interface PassInfo { pass: number; root_actions: string[]; root_freqs: number[]; lines: { path: string; freq: number; share_before: number; share_solved: number; flops: number; worst_accuracy_pct: number }[] }
export interface Preflop { stack_bb: number; ev_button_bb: number; ev_big_blind_bb: number; max_gain_bb: number; iterations: number; nodes: PreNode[]; lines: FlopLine[]; model_note: string; classes: string[]; accurate?: PassInfo[];
  /** set on a chart shipped with the app: a settled run of the flop-solving mode that passed its checks */
  chart?: { stack_bb: number; flops_per_line: number; rounds: number; own_cost_bb: number; solved: string; sizes: string; /** the cost the run had to stay under */ pass_mark_bb?: number; /** what a best reply gains against the button and against the big blind */ best_reply_bb?: number[]; /** each player's chips at the start of the hand, ante included */ start_bb?: number }; ante?: number }
export const preflopSolve = (spec: { stack: number; open_sizes: number[]; limp: boolean; reraise: number; ante: number; small_blind: number }) => call<Preflop>("preflop_solve", { spec });
