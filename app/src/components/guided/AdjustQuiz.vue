<template>
  <!-- Adjust to a player: questions about which way the whole range should move against the opponent the locks describe.
       Every answer is read from the two solves of this result: the normal one, and the one solved against the locks. -->
  <div class="flex-1 min-h-0 flex flex-col gap-2" data-adjust>
    <div class="shrink-0 flex flex-wrap items-center gap-x-4 gap-y-1 rounded-lg border border-rule bg-surface px-3 py-1.5 text-sm">
      <b class="font-display text-base">Adjust to a player</b>
      <label v-if="choices.length > 1" class="flex items-center gap-1.5">The read
        <select v-model="src" class="rounded-md border border-rule py-0.5 pl-2 pr-7 text-sm max-w-[22rem]" data-source>
          <option v-for="c in choices" :key="c.key" :value="c.key">{{ c.label }}</option>
        </select>
      </label>
      <span v-else-if="foeLabel" class="text-muted truncate max-w-[40rem]" :title="read || foeLabel">Against {{ foeLabel }}</span>
      <span v-if="asked" class="tabular-nums" data-score><b>{{ right }}</b> of {{ asked }} right<span v-if="streak > 1"> · {{ streak }} in a row</span></span>
      <span class="ml-auto flex gap-2">
        <button v-if="canBeside" class="q-btn" :aria-pressed="beside" title="Shows the result next to the questions; each answered decision opens there" @click="$emit('beside')">{{ beside ? "Hide the result" : "Show the result beside" }}</button>
        <button class="q-btn" @click="$emit('close')">Back to the result</button>
      </span>
    </div>

    <!-- no read to adjust to: say how to make one -->
    <div v-if="!choices.length" class="flex-1 min-h-0 overflow-y-auto rounded-xl border border-rule bg-surface p-6 flex items-center justify-center">
      <div class="max-w-[46rem]">
        <h2 class="font-display font-extrabold text-xl">This result has no player to adjust to yet</h2>
        <p class="mt-1 text-sm">Here you are told how a player differs from balanced play, shown a decision, and asked which way your whole range should move: fold more or less, bet more or less. The answers come from two solves of this spot, the normal one and one solved against that player. So the result needs a second solve first. Either way works:</p>
        <div class="mt-4 grid gap-3" :class="narrow ? 'grid-cols-1' : 'grid-cols-2'">
          <div class="q-way"><span class="q-num">1</span><div><b>Lock one decision.</b><p>Go to a decision of the other player, open “Change how … plays here (node lock)”, set what that player really does there (never bluffs, always bets, folds too much), and solve again.</p></div></div>
          <div class="q-way"><span class="q-num">2</span><div><b>Give the player a habit.</b><p>On the setup page, under Extras, pick a habit for the other player before solving. It changes that player's play across the whole hand.</p></div></div>
        </div>
        <div class="mt-3 q-way"><span class="q-num">3</span><div><b>Give the player a different range.</b><p>For a read about which hands a player has (“only 3-bets strong hands”, “never has a small pair here”): solve the same spot a second time with that player's range changed on the setup page, so two results are open. Adjust then asks how your play should change against the second range.</p></div></div>
        <p class="mt-4 text-sm text-muted">Then press Adjust again. Several reads can be kept on one result as lock sets; the questions are about the one that is switched on.</p>
      </div>
    </div>
    <div v-else-if="scanning" class="flex-1 rounded-xl border border-rule bg-surface p-6 text-sm text-muted flex flex-col items-center justify-center gap-2" role="status">
      <span>Looking through both solves for the decisions where this player changes your play…</span>
      <span class="tabular-nums">{{ seen }} decisions read</span>
    </div>
    <div v-else-if="error" class="flex-1 rounded-xl border border-rule bg-surface p-6 flex items-center justify-center"><p class="max-w-[40rem] text-sm font-bold text-danger" role="alert">{{ error }}</p></div>
    <div v-else-if="!q" class="flex-1 rounded-xl border border-rule bg-surface p-6 flex items-center justify-center">
      <p class="max-w-[42rem] text-sm" data-none>Nothing to ask: in the lines that are played against this player at least 1 time in 50, the solve against {{ foeLabel }} plays {{ heroNames }}'s decisions the same way as the normal solve, to within 4 points. The read does not change much here, which is worth knowing too. A stronger lock, or one earlier in the hand, moves more.</p>
    </div>

    <div v-else class="flex-1 min-h-0 grid gap-2" :class="narrow ? 'grid-cols-1 overflow-y-auto content-start' : 'grid-cols-[minmax(0,1fr)_23rem]'">
      <section class="min-h-0 min-w-0 rounded-xl border border-rule bg-surface flex flex-col overflow-hidden">
        <div class="q-stage flex-1 min-h-0 overflow-y-auto">
          <div class="min-h-full flex flex-col items-center justify-center gap-2 px-4 py-3">
            <!-- the read, in words -->
            <div class="q-read" data-read>
              <span class="q-tag">The read</span>
              <span v-if="isRange" data-rangeread><b>{{ names[q.foe] }}</b> does not hold the usual range: {{ rangeRead || "the range in " + foeLabel }}.</span>
              <span v-else><b>{{ names[q.foe] }}</b> does not play balanced poker: {{ readText || lockedName }}.</span>
            </div>
            <div class="q-table">
              <div class="q-row q-top">
                <div class="flex gap-1"><PlayingCard look="table" size="lg" back /><PlayingCard look="table" size="lg" back /></div>
                <div class="q-plate"><b>{{ names[q.foe] }}</b><span>the player in the read</span></div>
              </div>
              <div class="q-felt ink-table">
                <div class="flex gap-1.5 justify-center"><PlayingCard v-for="i in 5" :key="i" look="table" :size="narrow ? 'lg' : 'xl'" :card="q.here.board[i - 1] ?? ''" /></div>
                <div class="mt-2.5 flex justify-center"><span class="q-pot tabular-nums">Pot {{ fmt(q.here.pot) }}</span></div>
              </div>
              <div class="q-row q-bottom">
                <div class="q-plate q-plate-on seat-on"><b>{{ names[q.hero] }}</b><span>your whole range at this point</span></div>
              </div>
            </div>
            <ol class="q-story" data-line>
              <li v-for="(l, i) in q.line.slice(-4)" :key="i" :class="i === Math.min(4, q.line.length) - 1 ? 'q-now' : ''">{{ l }}</li>
              <li v-if="!q.line.length" class="q-now">{{ /^You\b/.test(names[q.hero]) ? "You are" : names[q.hero] + " is" }} first to act</li>
            </ol>
          </div>
        </div>
        <div class="q-dock shrink-0">
          <template v-if="!answered">
            <p class="text-center text-base" data-question>Against this player, should {{ names[q.hero] }}'s range <b>{{ q.verb }}</b> more or less often than against {{ isRange ? "the usual range" : "balanced play" }}?</p>
            <div class="mt-2 flex flex-wrap justify-center gap-2.5">
              <button v-for="(o, i) in OPTIONS" :key="o.id" class="q-act" :data-opt="o.id" @click="answer(o.id)"><span class="q-key">{{ i + 1 }}</span><span class="font-bold text-base">{{ o.word }}</span><span class="text-xs text-muted">{{ o.note }}</span></button>
            </div>
          </template>
          <div v-else class="q-answer" :class="`g-${grade}`" role="status" data-answer>
            <div class="flex items-center gap-2 flex-wrap">
              <span class="q-badge" :class="`b-${grade}`">{{ grade === "right" ? "Right" : grade === "close" ? "Close" : "Wrong" }}</span>
              <span class="font-bold text-base">{{ truth }}</span>
              <span class="ml-auto flex gap-2">
                <button v-if="!beside" class="q-btn" @click="$emit('show', q.history)">Open this decision in the result</button>
                <button class="q-btn q-go" data-next @click="next">Next question <span class="q-key">Enter</span></button>
              </span>
            </div>
            <p class="mt-1 text-sm">{{ why }}</p>
          </div>
        </div>
      </section>

      <!-- the numbers behind the answer, shown once it is given -->
      <aside class="flex flex-col gap-2 text-sm" :class="narrow ? '' : 'min-h-0 overflow-y-auto'">
        <div class="q-panel" data-numbers>
          <h3 class="q-title">The two solves at this decision</h3>
          <template v-if="answered">
            <div class="mt-2 space-y-2">
              <div v-for="side in sides" :key="side.id">
                <div class="text-xs font-bold">{{ side.name }}</div>
                <div class="mt-0.5 flex h-7 rounded-md overflow-hidden border border-rule">
                  <div v-for="(a, k) in side.v.actions" v-show="side.v.action_freqs[k] > 0.004" :key="k" class="q-seg" :style="{ width: `${side.v.action_freqs[k] * 100}%`, background: side.colors[k] }" :title="`${actName(side.v, k)}: ${pc(side.v.action_freqs[k])}`"><span v-if="side.v.action_freqs[k] > 0.14">{{ actName(side.v, k) }} {{ pc(side.v.action_freqs[k]) }}</span></div>
                </div>
              </div>
            </div>
            <table class="mt-2 w-full tabular-nums">
              <thead><tr class="text-xs text-muted text-left"><th class="font-normal">Whole range</th><th class="font-normal text-right">Balanced</th><th class="font-normal text-right">This player</th><th class="font-normal text-right">Change</th></tr></thead>
              <tbody>
                <tr v-for="g in groupsHere" :key="g.id" :class="g.id === q.group ? 'font-bold' : ''"><td>{{ g.word }}</td><td class="text-right">{{ pc(total(q.here, g.id)) }}</td><td class="text-right">{{ pc(total(q.there, g.id)) }}</td><td class="text-right" :class="tone(total(q.there, g.id) - total(q.here, g.id))">{{ signed(total(q.there, g.id) - total(q.here, g.id)) }}</td></tr>
                <tr class="border-t border-rule"><td>Worth to {{ names[q.hero] }}</td><td class="text-right">{{ fmt(r1(q.here.ev[q.hero])) }}</td><td class="text-right">{{ fmt(r1(q.there.ev[q.hero])) }}</td><td></td></tr>
              </tbody>
            </table>
            <p class="mt-1 text-xs text-muted">“Worth” is the decision's value with the best play against each opponent. The gap is what the read is worth here once you adjust.</p>
          </template>
          <p v-else class="mt-1 text-muted">Shown after you answer.</p>
        </div>
        <div class="q-panel flex-1" data-movers>
          <h3 class="q-title">Hands that move most</h3>
          <template v-if="answered">
            <ul class="mt-1.5 space-y-1">
              <li v-for="m in movers" :key="m.name" class="flex items-center gap-2">
                <b class="w-9">{{ m.name }}</b>
                <span class="flex-1 flex flex-col gap-[3px]"><span class="q-track"><span :style="{ width: `${m.a * 100}%`, background: 'rgb(var(--muted))' }"></span></span><span class="q-track"><span :style="{ width: `${m.b * 100}%`, background: m.b >= m.a ? '#2e9e6a' : '#d0523f' }"></span></span></span>
                <span class="w-[5.5rem] text-right tabular-nums text-xs">{{ pc(m.a) }} → {{ pc(m.b) }}</span>
              </li>
              <li v-if="!movers.length" class="text-muted">No single hand moves by more than 5 points.</li>
            </ul>
            <p v-if="movers.length" class="mt-2 text-xs text-muted">How often each hand {{ q.verb }}s. Grey: against {{ isRange ? "the usual range" : "balanced play" }}. Coloured: against this player.</p>
          </template>
          <p v-else class="mt-1 text-muted">Shown after you answer.</p>
        </div>
        <p class="explain text-xs text-muted px-1">{{ pool.length }} decisions in this result are changed by the read; they are asked in turn, the biggest changes first, then again in a new order. Keys: 1 more, 2 the same, 3 less, Enter for the next.</p>
      </aside>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type * as apiT from "../../guided/api";
import { apiFor } from "../../guided/api";
import { actionColors } from "../../guided/coach";
import PlayingCard from "./PlayingCard.vue";

type NodeView = apiT.NodeView;
const props = defineProps<{
  /** this result's own functions */
  api: Pick<typeof apiT, "studyNode">;
  /** the name of the locked solve on screen ("" when the result has none) */
  lockedName: string;
  /** one line saying what the locks are, for the read */
  read?: string;
  /** the other two-player results that are open: a result of the same spot with a different range is a read too */
  others?: { id: number; title: string }[];
  names: [string, string];
  fmt: (chips: number) => string;
  narrow?: boolean;
  beside?: boolean;
  canBeside?: boolean;
  /** false while the page is hidden behind another tab: keys are left alone */
  active?: boolean;
}>();
const emit = defineEmits<{ (e: "close"): void; (e: "beside"): void; (e: "show", history: number[]): void }>();

const GROUPS = [
  { id: "raise", word: "Bets and raises" },
  { id: "call", word: "Checks and calls" },
  { id: "fold", word: "Folds" },
] as const;
type Group = (typeof GROUPS)[number]["id"];
const OPTIONS = [
  { id: "more", word: "More often", note: "by 4 points or more" },
  { id: "same", word: "About the same", note: "within 4 points" },
  { id: "less", word: "Less often", note: "by 4 points or more" },
] as const;
type Opt = (typeof OPTIONS)[number]["id"];
/** a change smaller than this is "about the same"; between EDGE and CLEAR either neighbouring answer is taken */
const CLEAR = 0.04, EDGE = 0.025;
const groupOf = (label: string): Group => (/^Fold/.test(label) ? "fold" : /^(Check|Call)/.test(label) ? "call" : "raise");
const total = (v: NodeView, g: Group) => v.actions.reduce((s, a, i) => s + (groupOf(a) === g ? v.action_freqs[i] : 0), 0);
const cellShare = (v: NodeView, i: number, g: Group) => { const c = v.grid[i]; return !c || c.weight <= 0 ? null : v.actions.reduce((s, a, k) => s + (groupOf(a) === g ? c.freqs[k] ?? 0 : 0), 0); };
const pc = (x: number) => `${Math.round(x * 100)}%`;
const signed = (x: number) => `${x >= 0.005 ? "+" : x <= -0.005 ? "−" : ""}${Math.round(Math.abs(x) * 100)} points`.replace(/^0 points$/, "no change");
const tone = (x: number) => (x >= 0.02 ? "q-up" : x <= -0.02 ? "q-down" : "text-muted");
const r1 = (x: number) => Math.round(x * 10) / 10;
const R = "AKQJT98765432";
const label = (i: number) => { const r = Math.floor(i / 13), c = i % 13; return r === c ? R[r] + R[r] : r < c ? R[r] + R[c] + "s" : R[c] + R[r] + "o"; };
const bare = (a: string) => a.replace(/\s*-?\d+(\.\d+)?$/, "");
const actName = (v: NodeView, k: number) => `${bare(v.actions[k])}${v.action_amounts[k] ? " " + props.fmt(v.action_amounts[k]) : ""}`;
/** "Button bets 3.8bb", "You check": a play as a short sentence */
function say(name: string, act: string, cap = true): string {
  const you = /^You\b/.test(name); const who = you ? (cap ? "You" : "you") : name; const a = act.trim(); const z = you ? "" : "s";
  const m = (re: RegExp) => a.match(re);
  let x: RegExpMatchArray | null;
  if (m(/^check/i)) return `${who} check${z}`;
  if (m(/^call/i)) return `${who} call${z}`;
  if (m(/^fold/i)) return `${who} fold${z}`;
  if ((x = m(/^bet\s*(.*)$/i))) return `${who} bet${z} ${x[1]}`.trim();
  if ((x = m(/^raise(?: to)?\s*(.*)$/i))) return `${who} raise${z} to ${x[1]}`.trim();
  if ((x = m(/^all-?in\s*(.*)$/i))) return `${who} ${you ? "go" : "goes"} all-in${x[1] ? ` for ${x[1]}` : ""}`;
  return `${who}: ${a.toLowerCase()}`;
}
/** The read as a sentence, from the lock set's own one-line description ("1 lock: where: player with who: play 100%"). */
const readText = computed(() => {
  const raw = (props.read ?? "").trim(); if (!raw) return "";
  const body = raw.replace(/^\d+ locks?: /, "");
  const parts = body.split(" · "); const locks = parts[0].split("; ");
  const told = locks.map((l) => {
    const m = l.match(/^(.*): (.+?) with (.+?): (.+)$/); if (!m) return l;
    const where = m[1] === "First decision" ? "at the first decision" : "after " + m[1].split(" › ").map((c, i) => { const k = c.indexOf(": "); return k < 0 ? c : say(c.slice(0, k), c.slice(k + 2), i === 0 ? false : false); }).join(", ");
    const plays = m[4].split(", ").map((t) => { const k = t.match(/^(.*) (\d+(?:\.\d+)?)%$/); return k ? { act: k[1], pct: Number(k[2]) } : { act: t, pct: NaN }; });
    const verb = (act: string) => say("it", act, false).replace(/^it /, "");
    const what = plays.length === 1 && plays[0].pct >= 99.5 ? `always ${verb(plays[0].act)}` : plays.map((x) => `${verb(x.act)} ${Number.isFinite(x.pct) ? x.pct + "% of the time" : ""}`.trim()).join(", ");
    return `${where}, ${m[2]} ${what}${m[3] === "every hand" ? "" : ` with ${m[3]}`}`;
  });
  return [told.join("; "), ...parts.slice(1)].join(" · ");
});

// ---- where the read comes from: this result's locks, or another open result of the same spot with a different range
const choices = computed(() => [
  ...(props.lockedName ? [{ key: "own", label: `the locks: ${props.lockedName}` }] : []),
  ...(props.others ?? []).map((o) => ({ key: `tab:${o.id}`, label: `the range in “${o.title}”` })),
]);
const src = ref("");
const isRange = computed(() => src.value.startsWith("tab:"));
const foeLabel = computed(() => (isRange.value ? `the range in “${(props.others ?? []).find((o) => `tab:${o.id}` === src.value)?.title ?? "the other result"}”` : props.lockedName));
/** what is different about the other player's range, in a sentence (range reads only) */
const rangeRead = ref("");
/** The same play in the other result's decision: same kind of play, then the nearest size against the pot. -1: it has none. */
function samePlay(a: NodeView, i: number, b: NodeView): number {
  const g = groupOf(a.actions[i]), word = bare(a.actions[i]);
  const frac = (v: NodeView, k: number) => (v.pot > 0 ? v.action_amounts[k] / v.pot : 0);
  const same = b.actions.map((x, k) => ({ x, k })).filter((o) => groupOf(o.x) === g && (g !== "call" || /^Check/.test(o.x) === /^Check/.test(word)));
  if (!same.length) return -1;
  const best = same.sort((p, r) => Math.abs(frac(b, p.k) - frac(a, i)) - Math.abs(frac(b, r.k) - frac(a, i)))[0];
  return Math.abs(frac(b, best.k) - frac(a, i)) > 0.12 ? -1 : best.k;
}
/** "A5s, K9s, 76s and 9 more" */
const listOf = (names: string[], n = 6) => (names.length <= n ? names.join(", ") : `${names.slice(0, n).join(", ")} and ${names.length - n} more`);

interface Q { history: number[]; line: string[]; here: NodeView; there: NodeView; hero: number; foe: number; group: Group; verb: string; d: number; reach: number }
const pool = ref<Q[]>([]);
const order = ref<number[]>([]);
const at = ref(0);
const q = computed<Q | null>(() => pool.value[order.value[at.value]] ?? null);
const scanning = ref(false);
const seen = ref(0);
const error = ref("");
const heroNames = ref("the other player");

/** The word for one kind of play at one decision: "fold", "call", "check", "bet", "raise". */
function verbFor(v: NodeView, g: Group): string {
  if (g === "fold") return "fold";
  const a = v.actions.find((x) => groupOf(x) === g) ?? "";
  return g === "call" ? (/^Check/.test(a) ? "check" : "call") : /^Raise/.test(a) ? "raise" : /^All/i.test(a) ? (v.actions.some((x) => /^Call/.test(x)) ? "raise" : "bet") : "bet";
}

let run = 0;
/** Reads both solves from the start of the tree, along the lines that are really played, and keeps the decisions of the
 *  player the locks are not on. Later cards are sampled: a few turns and rivers a line, the same in both solves. */
async function scan() {
  const mine = ++run;
  pool.value = []; order.value = []; at.value = 0; error.value = ""; seen.value = 0;
  rangeRead.value = "";
  if (!choices.value.some((c) => c.key === src.value)) src.value = choices.value[0]?.key ?? "";
  if (!src.value) return;
  const range = src.value.startsWith("tab:");
  const theirs = range ? apiFor(Number(src.value.slice(4))) : props.api;
  const thereWhich: "base" | "locked" = range ? "base" : "locked";
  scanning.value = true;
  try {
    // `reach`: how often play gets here in whichever solve gets here more; `real`: how often against this player
    // `hb`: the same line in the other solve (the same numbers, unless the other result's tree differs)
    type Item = { h: number[]; hb: number[]; line: string[]; reach: number; real: number };
    const queue: Item[] = [{ h: [], hb: [], line: [], reach: 1, real: 1 }];
    const found: { h: number[]; line: string[]; a: NodeView; b: NodeView; reach: number }[] = [];
    const lockedSeats = new Set<number>();
    let budget = 110;
    while (queue.length && budget > 0) {
      const it = queue.shift()!;
      let a: NodeView, b: NodeView;
      try { [a, b] = await Promise.all([props.api.studyNode("base", it.h), theirs.studyNode(thereWhich, it.hb)]); } catch { continue; } // a turn a library file has not solved
      if (mine !== run) return;
      budget--;
      if (a.kind === "terminal" || b.kind !== a.kind) continue;
      if (a.kind === "chance") {
        const cards = a.cards.filter((c) => b.cards.some((x) => x[0] === c[0]));
        // two cards a line, picked by the line itself so the same result gives the same questions
        const pickAt = (k: number) => cards[(it.h.reduce((s, x) => s * 31 + x + 7, 17) + k * 19) % cards.length];
        const picks = cards.length ? [...new Set([pickAt(0), pickAt(1)])] : [];
        for (const c of picks) queue.push({ h: [...it.h, c[1]], hb: [...it.hb, b.cards.find((x) => x[0] === c[0])![1]], line: [...it.line, `${a.board.length === 3 ? "Turn" : "River"}: ${c[0]}`], reach: it.reach, real: it.real });
        continue;
      }
      if (b.player !== a.player) continue;
      seen.value++;
      if (b.locked) lockedSeats.add(b.player);
      found.push({ h: it.h, line: it.line, a, b, reach: it.real });
      a.actions.forEach((name, i) => {
        // follow a play when either solve makes it often enough for what comes after to matter
        const j = range ? samePlay(a, i, b) : i; if (j < 0) return;
        const f = Math.max(a.action_freqs[i] ?? 0, b.action_freqs[j] ?? 0);
        if (it.reach * f < 0.02) return;
        queue.push({ h: [...it.h, i], hb: [...it.hb, j], line: [...it.line, say(props.names[a.player], actName(a, i))], reach: it.reach * f, real: it.real * (b.action_freqs[j] ?? 0) });
      });
    }
    // the player to adjust is the one the locks are not on; with locks on both, any decision that is not itself locked
    let heroSeats = [0, 1].filter((p) => !lockedSeats.has(p));
    if (range) {
      // a range read: the player whose starting range differs between the two results is the one being read
      const grids = (p: number): [apiT.Cell[], apiT.Cell[]] | null => {
        const own = found.find((f) => f.a.player === p && f.h.length <= 1), opp = found.find((f) => f.a.player !== p && f.a.other_grid && f.b.other_grid && f.h.length <= 1);
        return own ? [own.a.grid, own.b.grid] : opp ? [opp.a.other_grid!, opp.b.other_grid!] : null;
      };
      const moved = [0, 1].map((p) => {
        const g = grids(p); if (!g) return { p, gone: [] as string[], added: [] as string[], kept: [] as string[], counted: false, share: 1, size: 0 };
        // a square's own combos where the engine gives them (`reach`); its `weight` also counts the other player's hands,
        // so without `reach` only the shape of the range can be compared, each as shares of itself
        const counted = g[0].some((c) => c?.reach !== undefined) && g[1].some((c) => c?.reach !== undefined);
        const raw = (cs: apiT.Cell[]) => cs.map((c) => (counted ? c?.reach ?? 0 : c?.weight ?? 0));
        const unit = (w: number[]) => { if (counted) return w; const t = w.reduce((x, y) => x + y, 0); return t > 0 ? w.map((x) => x / t) : w; };
        const wa = unit(raw(g[0])), wb = unit(raw(g[1]));
        const ta = wa.reduce((x, y) => x + y, 0), tb = wb.reduce((x, y) => x + y, 0), top = Math.max(...wa, ...wb, 1e-9);
        const gone: string[] = [], added: string[] = [], kept: string[] = []; let size = 0;
        // how much of a kind of hand is in the range: against the combos the board leaves it, where the engine counts them
        const full = (cs: apiT.Cell[], i: number) => (counted ? cs[i]?.full || 0 : top);
        const fa = wa.map((w, i) => (full(g[0], i) > 0 ? w / full(g[0], i) : 0)), fb = wb.map((w, i) => (full(g[1], i) > 0 ? w / full(g[1], i) : 0));
        for (let i = 0; i < 169; i++) if (fb[i] >= 0.3) kept.push(label(i));
        for (let i = 0; i < 169; i++) { size += Math.abs(wa[i] - wb[i]); if (fa[i] >= 0.3 && fb[i] < 0.25 * fa[i]) gone.push(label(i)); else if (fb[i] >= 0.3 && fa[i] < 0.25 * fb[i]) added.push(label(i)); }
        return { p, gone, added, kept, counted, share: ta > 0 ? tb / ta : 1, size: ta > 0 ? size / ta : 0 };
      });
      const foe = moved[0].size >= moved[1].size ? moved[0] : moved[1];
      if (foe.size < 0.03) throw new Error(`The two results start from the same ranges, so there is no range read to adjust to. Solve the spot again with the other player's range changed, and pick that result here.`);
      heroSeats = moved[1 - foe.p].size > foe.size * 0.5 ? [0, 1] : [1 - foe.p];
      const parts: string[] = [];
      if (foe.counted && Math.abs(foe.share - 1) >= 0.05) parts.push(`${foe.share < 1 ? "a narrower range" : "a wider range"}, ${Math.max(1, Math.round(foe.share * 100))}% as many hands as usual`);
      // a range cut right down is told by what is left; a range with a few hands missing, by what is missing
      if (foe.gone.length > 12 && foe.kept.length && foe.kept.length <= 16) parts.push(`only ${listOf(foe.kept, 16)}`);
      else if (foe.gone.length) parts.push(`without ${listOf(foe.gone)}`);
      if (foe.added.length) parts.push(`with ${listOf(foe.added)} added`);
      rangeRead.value = parts.join(", ") || "the same hands in different amounts";
    }
    heroNames.value = heroSeats.length === 1 ? props.names[heroSeats[0]] : "either player";
    const out: Q[] = [];
    for (const f of found) {
      if (f.b.locked || (heroSeats.length && !heroSeats.includes(f.a.player))) continue;
      if (!(f.a.range_combos?.[f.a.player] > 0) || !(f.b.range_combos?.[f.b.player] > 0)) continue;
      // a line that is not played against this player teaches nothing about playing against this player
      if (f.reach < 0.02) continue;
      const here = GROUPS.filter((g) => f.a.actions.some((x) => groupOf(x) === g.id));
      const diffs = here.map((g) => ({ g: g.id, d: total(f.b, g.id) - total(f.a, g.id) })).sort((x, y) => Math.abs(y.d) - Math.abs(x.d));
      if (!diffs.length || Math.abs(diffs[0].d) < CLEAR) continue;
      // ask about the kind of play that moves most; with a fold on offer, folding is the plainest way to ask it
      const fold = diffs.find((x) => x.g === "fold");
      const ask = fold && Math.abs(fold.d) >= Math.abs(diffs[0].d) * 0.6 ? fold : diffs[0];
      out.push({ history: f.h, line: f.line, here: f.a, there: f.b, hero: f.a.player, foe: 1 - f.a.player, group: ask.g, verb: verbFor(f.a, ask.g), d: ask.d, reach: f.reach });
      // every so often the honest answer is "about the same": a second kind of play at the same decision that barely moves
      const flat = diffs.find((x) => Math.abs(x.d) < EDGE * 0.6 && x.g !== ask.g && total(f.a, x.g) > 0.1);
      if (flat && out.length % 3 === 0) out.push({ history: f.h, line: f.line, here: f.a, there: f.b, hero: f.a.player, foe: 1 - f.a.player, group: flat.g, verb: verbFor(f.a, flat.g), d: flat.d, reach: f.reach });
    }
    // biggest changes on lines that are really played come first
    out.sort((x, y) => Math.abs(y.d) * Math.sqrt(y.reach) - Math.abs(x.d) * Math.sqrt(x.reach));
    pool.value = out; order.value = out.map((_x, i) => i); at.value = 0;
  } catch (e) { if (mine === run) error.value = String(e).replace(/^Error: /, ""); }
  if (mine === run) scanning.value = false;
}

// ---- answering
const picked = ref<Opt | null>(null);
const answered = computed(() => picked.value !== null);
const asked = ref(0), right = ref(0), streak = ref(0);
const truthOf = (d: number): Opt => (d >= CLEAR ? "more" : d <= -CLEAR ? "less" : "same");
const grade = computed<"right" | "close" | "wrong">(() => {
  const cur = q.value, p = picked.value; if (!cur || !p) return "wrong";
  const t = truthOf(cur.d);
  if (p === t) return "right";
  // near the line between two answers, the neighbouring answer is close and not wrong
  const near = Math.abs(Math.abs(cur.d) - CLEAR) < CLEAR - EDGE;
  return near && (p === "same" || t === "same") ? "close" : "wrong";
});
const truth = computed(() => {
  const cur = q.value; if (!cur) return "";
  const t = truthOf(cur.d);
  return t === "same" ? `About the same: ${cur.verb} as often as against ${isRange.value ? "the usual range" : "balanced play"}.` : `${cur.verb[0].toUpperCase() + cur.verb.slice(1)} ${t === "more" ? "more" : "less"} often.`;
});
const why = computed(() => {
  const cur = q.value; if (!cur) return "";
  const a = total(cur.here, cur.group), b = total(cur.there, cur.group);
  return `Against this player the range ${cur.verb}s ${pc(b)} of the time here; against ${isRange.value ? "the usual range" : "balanced play"}, ${pc(a)} (${signed(b - a)}).`;
});
function answer(o: Opt) {
  if (!q.value || picked.value) return;
  picked.value = o; asked.value++;
  if (grade.value === "right") { right.value++; streak.value++; } else streak.value = 0;
  if (props.beside) emit("show", q.value.history);
}
function next() {
  if (!picked.value) return;
  picked.value = null;
  if (at.value + 1 < order.value.length) { at.value++; return; }
  // through the list: again, in a new order
  const o = [...order.value];
  for (let i = o.length - 1; i > 0; i--) { const j = Math.floor(Math.random() * (i + 1)); [o[i], o[j]] = [o[j], o[i]]; }
  order.value = o; at.value = 0;
}

const groupsHere = computed(() => (q.value ? GROUPS.filter((g) => q.value!.here.actions.some((x) => groupOf(x) === g.id)) : []));
const sides = computed(() => (q.value ? [
  { id: "here", name: isRange.value ? "Against the usual range" : "Against balanced play", v: q.value.here, colors: actionColors(q.value.here.actions) },
  { id: "there", name: `Against this player`, v: q.value.there, colors: actionColors(q.value.there.actions) },
] : []));
const movers = computed(() => {
  const cur = q.value; if (!cur) return [];
  const out: { name: string; a: number; b: number }[] = [];
  for (let i = 0; i < 169; i++) { const x = cellShare(cur.here, i, cur.group), y = cellShare(cur.there, i, cur.group); if (x !== null && y !== null && Math.abs(y - x) >= 0.05) out.push({ name: label(i), a: x, b: y }); }
  return out.sort((p, r) => Math.abs(r.b - r.a) - Math.abs(p.b - p.a)).slice(0, 8);
});

function onKey(ev: KeyboardEvent) {
  if (props.active === false || ev.ctrlKey || ev.metaKey || ev.altKey) return;
  const t = ev.target as HTMLElement | null;
  if (t && /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName)) return;
  if (!q.value) return;
  if (!picked.value && /^[1-3]$/.test(ev.key)) { ev.preventDefault(); answer(OPTIONS[Number(ev.key) - 1].id); }
  else if (picked.value && ev.key === "Enter") { ev.preventDefault(); next(); }
}
onMounted(() => { window.addEventListener("keydown", onKey); void scan(); });
onBeforeUnmount(() => { window.removeEventListener("keydown", onKey); run++; });
watch(() => [props.lockedName, src.value, (props.others ?? []).map((o) => o.id).join(",")], () => { asked.value = 0; right.value = 0; streak.value = 0; picked.value = null; void scan(); });
</script>

<style scoped>
.q-btn { @apply px-3 py-1 rounded-md border border-rule bg-surface text-sm font-bold hover:border-felt; }
.q-go { @apply bg-felt text-onfelt border-felt; }
.q-panel { @apply rounded-xl border border-rule bg-surface p-3; }
.q-title { @apply font-display font-extrabold text-base; }
.q-stage { background: radial-gradient(ellipse 70% 60% at 50% 45%, rgb(var(--gold) / 0.10), transparent 75%); }
.q-read { @apply w-full max-w-[46rem] rounded-xl border border-mine bg-mine-light px-4 py-2.5 text-base leading-snug flex items-start gap-3; }
.q-tag { @apply shrink-0 rounded-md bg-mine text-[rgb(var(--on-gold))] text-xs font-bold px-2 py-1 uppercase tracking-wide; }
.q-table { @apply relative w-full max-w-[44rem] flex flex-col items-center mt-1; }
.q-row { @apply relative z-10 flex items-end justify-center gap-2.5; }
.q-top { margin-bottom: -1.9rem; }
.q-bottom { margin-top: -1.4rem; }
.q-plate { @apply rounded-xl border border-rule px-3.5 py-1.5 bg-surface flex flex-col text-sm leading-tight min-w-[10rem] text-center shadow-md; }
.q-plate b { @apply text-[0.95rem]; }
.q-plate span { @apply text-muted; }
.q-plate-on { @apply border-felt; box-shadow: 0 0 0 2px rgb(var(--felt)), 0 0 18px rgb(var(--felt) / 0.55); }
.q-felt { @apply w-full rounded-[999px] px-6 pt-11 pb-9; border: 10px solid; }
.q-pot { @apply rounded-full px-4 py-1 text-white font-bold text-base; background: rgba(0, 0, 0, 0.38); box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14); }
.q-story { @apply mt-1 text-center text-base text-muted leading-snug min-h-[3rem]; }
.q-now { @apply text-lg font-bold text-ink; }
.q-dock { @apply border-t border-rule px-4 py-3; background: rgb(var(--paper) / 0.5); }
.q-act { @apply relative flex flex-col items-center justify-center min-w-[11rem] min-h-[4.25rem] rounded-xl border-2 border-rule bg-surface px-5 py-2 transition-transform; box-shadow: 0 2px 6px rgba(0, 0, 0, 0.25); }
.q-act:hover { @apply border-felt; transform: translateY(-2px); }
.q-act .q-key { @apply absolute top-1.5 left-1.5; }
.q-key { @apply inline-block text-[10px] leading-none font-bold text-muted border border-rule rounded px-1 py-0.5; }
.q-go .q-key { @apply text-white border-white/60; }
.q-answer { @apply rounded-lg border-2 px-3 py-2 bg-surface; }
.q-badge { @apply inline-block rounded px-2.5 py-1 text-sm font-bold text-white; }
.b-right { background: #1b7f4f; } .b-close { background: #b7791f; } .b-wrong { background: #991b1b; }
.g-right { border-color: #1b7f4f; } .g-close { border-color: #b7791f; } .g-wrong { border-color: #991b1b; }
.q-seg { @apply h-full flex items-center justify-center overflow-hidden whitespace-nowrap text-xs font-bold; color: #111; }
.q-track { @apply block h-1.5 rounded bg-rule overflow-hidden; }
.q-track > span { @apply block h-full; }
.q-up { color: #2e9e6a; font-weight: 700; }
.q-down { color: #d0523f; font-weight: 700; }
.q-num { @apply inline-flex items-center justify-center shrink-0 w-5 h-5 rounded-full bg-felt text-onfelt text-xs font-bold; }
.q-way { @apply flex gap-2.5 rounded-lg border border-rule p-3 text-sm; }
.q-way p { @apply mt-1 text-muted; }
</style>
