<template>
  <!-- The difference between the decision on screen and the same decision in another solve: another result tab, or this result with its locks. -->
  <div class="flex-1 min-h-0 flex flex-col gap-2" data-diff>
    <div class="shrink-0 flex flex-wrap items-center gap-x-4 gap-y-1 rounded-lg border border-rule bg-surface px-3 py-1.5 text-sm">
      <b class="font-display text-base">Difference</b>
      <label v-if="choices.length" class="flex items-center gap-1.5">This decision, compared with
        <select v-model="pick" class="d-input max-w-[26rem]" aria-label="What to compare this decision with">
          <option v-for="c in choices" :key="c.key" :value="c.key">{{ c.label }}</option>
        </select>
      </label>
      <span class="ml-auto flex gap-2">
        <button v-if="canBeside" class="d-btn" :aria-pressed="beside" title="Shows the result next to this page. Walk through the hand there and the difference follows it." data-beside @click="$emit('beside')">{{ beside ? "Hide the result" : "Show the result beside" }}</button>
        <button class="d-btn" @click="$emit('close')">Back to the result</button>
      </span>
    </div>

    <!-- nothing to compare with: say how to get something -->
    <div v-if="!choices.length" class="flex-1 min-h-0 overflow-y-auto rounded-xl border border-rule bg-surface p-6 flex items-center justify-center">
      <div class="max-w-[44rem]">
        <h2 class="font-display font-extrabold text-xl">Nothing to compare with yet</h2>
        <p class="mt-1 text-sm">Difference puts one decision from two solves next to each other and shows what moved: how often the range bets, what it is worth, and which hands changed. It needs a second solve. There are two ways to get one.</p>
        <div class="mt-4 grid gap-3" :class="narrow ? 'grid-cols-1' : 'grid-cols-2'">
          <div class="d-way"><span class="d-num">1</span><div><b>Solve the spot again with one thing changed.</b><p>Press New spot, change a bet size, a stack, a range or a board card, and solve. Both results stay open as tabs. Come back to either one and press Difference.</p></div></div>
          <div class="d-way"><span class="d-num">2</span><div><b>Change how a player plays in this result.</b><p>At any decision, open “Change how … plays here (node lock)”, set what the player does, and solve again. Difference then compares this result with and without the lock.</p></div></div>
        </div>
        <p class="mt-4 text-sm text-muted">Good first comparisons: a small bet against a big one on the flop; the same flop with a different turn card; an opponent who never bluffs the river.</p>
      </div>
    </div>
    <div v-else-if="busy && !here" class="flex-1 rounded-xl border border-rule bg-surface p-6 text-sm text-muted flex items-center justify-center" role="status">Working out the difference…</div>
    <div v-else-if="error" class="flex-1 rounded-xl border border-rule bg-surface p-6 flex items-center justify-center"><p class="max-w-[40rem] text-sm font-bold text-danger" role="alert">{{ error }}</p></div>

    <div v-else-if="here && there" class="flex-1 min-h-0 grid gap-2" :class="narrow ? 'grid-cols-2 overflow-y-auto content-start' : 'grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)_minmax(0,0.9fr)]'">
      <!-- 1. the chart, hand by hand -->
      <section class="d-panel" :class="narrow ? '' : 'min-h-0 overflow-y-auto'">
        <div class="flex flex-wrap items-center gap-x-3 gap-y-1.5">
          <h2 class="d-title">Hand by hand</h2>
          <div class="seg" role="group" aria-label="What the chart shows">
            <button :class="view === 'change' ? 'seg-on' : ''" data-view="change" @click="view = 'change'">Change</button>
            <button :class="view === 'here' ? 'seg-on' : ''" data-view="here" @click="view = 'here'">This solve</button>
            <button :class="view === 'there' ? 'seg-on' : ''" data-view="there" @click="view = 'there'">The other</button>
          </div>
          <label v-show="view === 'change'" class="flex items-center gap-1 text-sm">in
            <select v-model="measure" class="d-input" aria-label="Which play the chart shows the change in">
              <option value="raise">betting and raising</option>
              <option value="call">checking and calling</option>
              <option value="fold">folding</option>
            </select>
          </label>
        </div>
        <div class="mt-2 grid grid-cols-13 gap-[2px] mx-auto w-full" style="max-width: min(100%, calc(100vh - 17rem))" role="group" :aria-label="view === 'change' ? `Change in ${GROUPS.find((g) => g.id === measure)!.word.toLowerCase()} for each kind of hand` : 'How each kind of hand plays'" data-diffgrid>
          <button v-for="(c, i) in cells" :key="i" class="d-cell" :class="sel === i ? 'd-cell-on' : ''" :style="{ background: c.bg, color: c.fg }" :title="c.tip" @click="sel = sel === i ? -1 : i">{{ label(i) }}</button>
        </div>
        <div class="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-xs">
          <template v-if="view === 'change'">
            <span class="flex items-center gap-1.5"><i class="d-swatch" style="background: rgba(27,127,79,0.95)"></i>the other solve does it more</span>
            <span class="flex items-center gap-1.5"><i class="d-swatch" style="background: rgba(153,27,27,0.95)"></i>less</span>
            <span class="flex items-center gap-1.5"><i class="d-swatch" style="background: rgb(var(--paper)); border: 1px solid rgb(var(--rule))"></i>the same</span>
          </template>
          <template v-else>
            <span v-for="(a, k) in (view === 'here' ? here : there).actions" :key="k" class="flex items-center gap-1.5"><i class="d-swatch" :style="{ background: (view === 'here' ? hereColors : thereColors)[k] }"></i>{{ actName(view === 'here' ? here : there, k) }}</span>
          </template>
          <span class="flex items-center gap-1.5 text-muted"><i class="d-swatch" style="background: rgb(var(--rule))"></i>not in the range here</span>
        </div>
        <p class="explain mt-2 text-xs text-muted">“Change” colours each kind of hand by how much more or less often it makes the chosen play in the other solve. “This solve” and “The other” show the two strategies themselves. Click a square to see that hand's numbers.</p>
      </section>

      <!-- 2. the whole range, and one hand -->
      <section class="d-panel" :class="narrow ? '' : 'min-h-0 overflow-y-auto'">
        <div class="flex items-baseline justify-between gap-2"><h2 class="d-title">{{ names[here.player] }}</h2><span class="text-sm text-muted">to act · pot {{ fmt(here.pot) }}</span></div>
        <p class="mt-1 text-sm" data-headline>{{ headline }}</p>
        <div class="mt-3 space-y-2" data-bars>
          <div v-for="side in sides" :key="side.id">
            <div class="flex items-baseline justify-between text-xs"><span class="font-bold">{{ side.name }}</span><span class="text-muted truncate ml-2">{{ side.title }}</span></div>
            <div class="mt-0.5 flex h-7 rounded-md overflow-hidden border border-rule">
              <div v-for="(a, k) in side.v.actions" v-show="side.v.action_freqs[k] > 0.004" :key="k" class="d-seg" :style="{ width: `${side.v.action_freqs[k] * 100}%`, background: side.colors[k] }" :title="`${actName(side.v, k)}: ${pc(side.v.action_freqs[k])}`"><span v-if="side.v.action_freqs[k] > 0.12">{{ actName(side.v, k) }} {{ pc(side.v.action_freqs[k]) }}</span></div>
            </div>
          </div>
        </div>
        <table class="mt-3 w-full text-sm tabular-nums" data-totals>
          <thead><tr class="text-xs text-muted text-left"><th class="font-normal">Whole range</th><th class="font-normal text-right">This solve</th><th class="font-normal text-right">The other</th><th class="font-normal text-right">Change</th></tr></thead>
          <tbody>
            <tr v-for="g in GROUPS" :key="g.id" :class="g.id === measure && view === 'change' ? 'font-bold' : ''">
              <td>{{ g.word }}</td><td class="text-right">{{ pc(total(here, g.id)) }}</td><td class="text-right">{{ pc(total(there, g.id)) }}</td>
              <td class="text-right" :class="tone(total(there, g.id) - total(here, g.id))">{{ signed(total(there, g.id) - total(here, g.id)) }}</td>
            </tr>
            <tr class="border-t border-rule"><td>Worth to {{ names[here.player] }}</td><td class="text-right">{{ fmt(r1(here.ev[here.player])) }}</td><td class="text-right">{{ fmt(r1(there.ev[here.player])) }}</td><td class="text-right" :class="tone((there.ev[here.player] - here.ev[here.player]) / Math.max(1e-9, here.pot))">{{ (there.ev[here.player] - here.ev[here.player] >= 0 ? "+" : "−") + fmt(r1(Math.abs(there.ev[here.player] - here.ev[here.player]))) }}</td></tr>
            <tr><td>Pot</td><td class="text-right">{{ fmt(here.pot) }}</td><td class="text-right">{{ fmt(there.pot) }}</td><td></td></tr>
          </tbody>
        </table>
        <p v-if="approx.length" class="mt-2 text-xs text-muted">The other solve does not have this exact line: {{ approx.join("; ") }}. The nearest line it has is shown.</p>
        <p v-if="rangesDiffer" class="mt-2 text-xs text-muted">The two solves bring different ranges to this decision, so part of the change is who is still here, not how the same hand is played.</p>

        <div class="mt-3 rounded-lg border border-rule p-2.5" data-onehand>
          <template v-if="one">
            <div class="flex items-baseline justify-between"><h3 class="font-bold">{{ one.name }}</h3><button class="underline text-xs" @click="sel = -1">clear</button></div>
            <table class="mt-1 w-full text-sm tabular-nums">
              <thead><tr class="text-xs text-muted text-left"><th class="font-normal">Play</th><th class="font-normal text-right">This solve</th><th class="font-normal text-right">The other</th><th class="font-normal text-right">Change</th></tr></thead>
              <tbody>
                <tr v-for="g in GROUPS" :key="g.id"><td>{{ g.word }}</td><td class="text-right">{{ one.a[g.id] === null ? "–" : pc(one.a[g.id]!) }}</td><td class="text-right">{{ one.b[g.id] === null ? "–" : pc(one.b[g.id]!) }}</td><td class="text-right" :class="one.a[g.id] === null || one.b[g.id] === null ? 'text-muted' : tone(one.b[g.id]! - one.a[g.id]!)">{{ one.a[g.id] === null || one.b[g.id] === null ? "" : signed(one.b[g.id]! - one.a[g.id]!) }}</td></tr>
                <tr class="border-t border-rule"><td>Worth</td><td class="text-right">{{ one.evA === null ? "–" : fmt(r1(one.evA)) }}</td><td class="text-right">{{ one.evB === null ? "–" : fmt(r1(one.evB)) }}</td><td></td></tr>
              </tbody>
            </table>
            <p v-if="one.evA === null || one.evB === null" class="mt-1 text-xs text-muted">“–”: the hand is not in the range at this decision in that solve.</p>
          </template>
          <p v-else class="text-sm text-muted">Click a square in the chart, or a hand in the list, to see that hand in both solves.</p>
        </div>
      </section>

      <!-- 3. how to read it, and the hands that move most -->
      <section class="flex gap-2" :class="narrow ? 'col-span-2 flex-row items-start' : 'flex-col min-h-0 overflow-y-auto'">
        <div v-if="!introGone" class="d-panel explain" :class="narrow ? 'flex-1' : ''" data-walk>
          <div class="flex items-start gap-3">
            <h2 class="d-title">How to read this</h2>
            <button class="d-btn ml-auto shrink-0" @click="hideIntro">Got it</button>
          </div>
          <ol class="mt-1.5 space-y-1.5 text-[13px] leading-snug">
            <li class="d-step"><span class="d-num">1</span><span><b>Two solves, one decision.</b> “This solve” is the result you came from. “The other” is what you picked at the top. Both are at the same point in the hand.</span></li>
            <li class="d-step"><span class="d-num">2</span><span><b>Start with the two bars.</b> They show how the whole range splits its plays in each solve. The table under them gives the change in points, and what the spot is worth to the player.</span></li>
            <li class="d-step"><span class="d-num">3</span><span><b>Then the chart.</b> Green squares do the chosen play more in the other solve, red ones less. That tells you which hands the change comes from.</span></li>
            <li class="d-step"><span class="d-num">4</span><span><b>Ask why.</b> If strong hands move, the change is about value. If weak hands move, it is about bluffs. If the middle moves, it is about protection or pot control.</span></li>
            <li v-if="canBeside" class="d-step"><span class="d-num">5</span><span><b>Walk the hand.</b> “Show the result beside” keeps the result open next to this page; every step you take there is compared here.</span></li>
          </ol>
          <p class="mt-2 text-xs text-muted">Pro mode hides this box.</p>
        </div>
        <div class="d-panel flex-1">
          <h2 class="d-title">Hands that change most</h2>
          <p class="text-xs text-muted">in {{ GROUPS.find((g) => g.id === measure)!.word.toLowerCase() }}</p>
          <ul class="mt-1.5 space-y-1" data-movers>
            <li v-for="m in movers" :key="m.name">
              <button class="d-mover" :class="sel === m.i ? 'd-mover-on' : ''" @click="sel = m.i">
                <b class="w-9 text-left">{{ m.name }}</b>
                <span class="flex-1 flex flex-col gap-[3px]">
                  <span class="d-track"><span :style="{ width: `${m.a * 100}%`, background: 'rgb(var(--muted))' }"></span></span>
                  <span class="d-track"><span :style="{ width: `${m.b * 100}%`, background: m.b >= m.a ? '#2e9e6a' : '#d0523f' }"></span></span>
                </span>
                <span class="w-[5.5rem] text-right tabular-nums text-xs">{{ pc(m.a) }} → {{ pc(m.b) }}</span>
                <span class="w-[5.75rem] text-right tabular-nums whitespace-nowrap" :class="tone(m.b - m.a)">{{ signed(m.b - m.a) }}</span>
              </button>
            </li>
            <li v-if="!movers.length" class="text-sm text-muted">No hand changes by more than 5 points.</li>
          </ul>
          <p v-if="movers.length" class="mt-2 text-xs text-muted">Grey bar: this solve. Coloured bar: the other.</p>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import * as api from "../../guided/api";
import { actionColors } from "../../guided/coach";

const props = defineProps<{
  /** this result's own functions and number */
  api: typeof api;
  /** the other two-player results that are open */
  others: { id: number; title: string }[];
  /** whether this result has a solve with locks, and what it is called */
  lockedName: string;
  /** which of this result's solves is on screen */
  which: "base" | "locked";
  history: number[];
  names: [string, string];
  fmt: (chips: number) => string;
  narrow?: boolean;
  /** whether the result is shown beside this page, and whether that can be asked for */
  beside?: boolean;
  canBeside?: boolean;
}>();
defineEmits<{ (e: "close"): void; (e: "beside"): void }>();

const GROUPS = [
  { id: "raise", word: "Bets and raises", verb: "bets or raises" },
  { id: "call", word: "Checks and calls", verb: "checks or calls" },
  { id: "fold", word: "Folds", verb: "folds" },
] as const;
type Group = (typeof GROUPS)[number]["id"];
const groupOf = (label: string): Group => (/^Fold/.test(label) ? "fold" : /^(Check|Call)/.test(label) ? "call" : "raise");

const choices = computed(() => [
  ...(props.lockedName ? [{ key: "own", label: props.which === "locked" ? "this result without the locks" : `this result with ${props.lockedName}` }] : []),
  ...props.others.map((o) => ({ key: `tab:${o.id}`, label: `the result “${o.title}”` })),
]);
const pick = ref("");
const measure = ref<Group>("raise");
const here = ref<api.NodeView | null>(null);
const there = ref<api.NodeView | null>(null);
const approx = ref<string[]>([]);
const busy = ref(false);
const error = ref("");

const pc = (x: number) => `${Math.round(x * 100)}%`;
const signed = (x: number) => `${x >= 0.005 ? "+" : x <= -0.005 ? "−" : ""}${Math.round(Math.abs(x) * 100)} points`.replace(/^0 points$/, "no change");
const tone = (x: number) => (x >= 0.02 ? "d-up" : x <= -0.02 ? "d-down" : "text-muted");
const r1 = (x: number) => Math.round(x * 10) / 10;
const R = "AKQJT98765432";
const label = (i: number) => { const r = Math.floor(i / 13), c = i % 13; return r === c ? R[r] + R[r] : r < c ? R[r] + R[c] + "s" : R[c] + R[r] + "o"; };
const total = (v: api.NodeView, g: Group) => v.actions.reduce((s, a, i) => s + (groupOf(a) === g ? v.action_freqs[i] : 0), 0);
const cellShare = (v: api.NodeView, i: number, g: Group) => { const c = v.grid[i]; return !c || c.weight <= 0 ? null : v.actions.reduce((s, a, k) => s + (groupOf(a) === g ? c.freqs[k] ?? 0 : 0), 0); };
const sizes = (v: api.NodeView) => v.actions.map((a, i) => `${a.replace(/\s*-?\d+(\.\d+)?$/, "")}${v.action_amounts[i] ? " " + props.fmt(v.action_amounts[i]) : ""} ${pc(v.action_freqs[i])}`).join(", ");
const sameUnits = computed(() => !!here.value && !!there.value);
const rangesDiffer = computed(() => {
  // each range as shares of itself; the two differ when more than 8% of one would have to move to make the other
  const a = here.value, b = there.value; if (!a || !b) return false;
  const sa = a.grid.reduce((s, c) => s + Math.max(0, c?.weight ?? 0), 0), sb = b.grid.reduce((s, c) => s + Math.max(0, c?.weight ?? 0), 0);
  if (!(sa > 0) || !(sb > 0)) return false;
  let d = 0;
  for (let i = 0; i < 169; i++) d += Math.abs(Math.max(0, a.grid[i]?.weight ?? 0) / sa - Math.max(0, b.grid[i]?.weight ?? 0) / sb);
  return d / 2 > 0.08;
});
const headline = computed(() => {
  const a = here.value, b = there.value; if (!a || !b) return "";
  const parts = GROUPS.map((g) => ({ g, d: total(b, g.id) - total(a, g.id) })).sort((x, y) => Math.abs(y.d) - Math.abs(x.d));
  const top = parts[0];
  if (Math.abs(top.d) < 0.02) return "The whole range plays this decision the same way in both, to within 2 points.";
  return `In the other solve the range ${top.g.verb} ${top.d > 0 ? "more" : "less"}: ${pc(total(b, top.g.id))} against ${pc(total(a, top.g.id))} here.`;
});
/** what the chart shows: the change in one play, or one of the two strategies as it is */
const view = ref<"change" | "here" | "there">("change");
/** the square picked in the chart (-1: none) */
const sel = ref(-1);
const hereColors = computed(() => (here.value ? actionColors(here.value.actions) : []));
const thereColors = computed(() => (there.value ? actionColors(there.value.actions) : []));
const actName = (v: api.NodeView, k: number) => `${v.actions[k].replace(/\s*-?\d+(\.\d+)?$/, "")}${v.action_amounts[k] ? " " + props.fmt(v.action_amounts[k]) : ""}`;
const pickedTitle = computed(() => choices.value.find((c) => c.key === pick.value)?.label ?? "");
const sides = computed(() => (here.value && there.value ? [
  { id: "here", name: "This solve", title: props.which === "locked" && props.lockedName ? `with ${props.lockedName}` : "", v: here.value, colors: hereColors.value },
  { id: "there", name: "The other", title: pickedTitle.value, v: there.value, colors: thereColors.value },
] : []));
/** a square coloured by how the hand plays: one band a play, as wide as the play is often made */
function strategyCell(v: api.NodeView, colors: string[], i: number) {
  const c = v.grid[i];
  if (!c || c.weight <= 0) return { bg: "rgb(var(--rule))", fg: "rgb(var(--muted))", tip: `${label(i)}: not in the range here` };
  let at = 0; const stops: string[] = [];
  c.freqs.forEach((f, k) => { const to = at + f * 100; if (f > 0.001) stops.push(`${colors[k]} ${at.toFixed(1)}% ${to.toFixed(1)}%`); at = to; });
  return { bg: `linear-gradient(90deg, ${stops.join(", ")})`, fg: "#111", tip: `${label(i)}: ` + v.actions.map((_a, k) => `${actName(v, k)} ${pc(c.freqs[k] ?? 0)}`).join(", ") };
}
const one = computed(() => {
  const a = here.value, b = there.value, i = sel.value; if (!a || !b || i < 0) return null;
  const share = (v: api.NodeView) => Object.fromEntries(GROUPS.map((g) => [g.id, cellShare(v, i, g.id)])) as Record<Group, number | null>;
  const ev = (v: api.NodeView) => { const c = v.grid[i]; return !c || c.weight <= 0 ? null : c.ev; };
  return { name: label(i), a: share(a), b: share(b), evA: ev(a), evB: ev(b) };
});
const INTRO_KEY = "pontiac-diff-intro";
const introGone = ref((() => { try { return localStorage.getItem(INTRO_KEY) === "1"; } catch { return false; } })());
function hideIntro() { introGone.value = true; try { localStorage.setItem(INTRO_KEY, "1"); } catch { /* shown again next time */ } }

const cells = computed(() => Array.from({ length: 169 }, (_x, i) => {
  if (view.value === "here" && here.value) return strategyCell(here.value, hereColors.value, i);
  if (view.value === "there" && there.value) return strategyCell(there.value, thereColors.value, i);
  const a = here.value ? cellShare(here.value, i, measure.value) : null, b = there.value ? cellShare(there.value, i, measure.value) : null;
  if (a === null && b === null) return { bg: "rgb(var(--rule))", fg: "rgb(var(--muted))", tip: `${label(i)}: in neither range here` };
  const d = (b ?? 0) - (a ?? 0); const k = Math.min(1, Math.abs(d));
  const bg = Math.abs(d) < 0.02 ? "rgb(var(--paper))" : d > 0 ? `rgba(27,127,79,${0.2 + 0.8 * k})` : `rgba(153,27,27,${0.2 + 0.8 * k})`;
  return { bg, fg: k > 0.45 ? "#fff" : "rgb(var(--ink))", tip: `${label(i)}: ${a === null ? "not in range" : pc(a)} here, ${b === null ? "not in range" : pc(b)} there` };
}));
const movers = computed(() => {
  const a = here.value, b = there.value; if (!a || !b) return [];
  const out: { name: string; i: number; a: number; b: number }[] = [];
  for (let i = 0; i < 169; i++) { const x = cellShare(a, i, measure.value), y = cellShare(b, i, measure.value); if (x !== null && y !== null && Math.abs(y - x) >= 0.05) out.push({ name: label(i), i, a: x, b: y }); }
  return out.sort((p, q) => Math.abs(q.b - q.a) - Math.abs(p.b - p.a)).slice(0, 10);
});

/** The same line in another tree: cards by the card, plays by their kind and then by the nearest size against the pot. */
async function sameLine(theirs: typeof api, which: "base" | "locked"): Promise<{ history: number[]; notes: string[] }> {
  const out: number[] = []; const notes: string[] = [];
  for (let k = 0; k < props.history.length; k++) {
    const mine = await props.api.studyNode(props.which, props.history.slice(0, k));
    const other = await theirs.studyNode(which, out);
    const step = props.history[k];
    if (mine.kind !== other.kind) throw new Error("The other solve's line ends before this decision: one of them has no more play where the other goes on.");
    if (mine.kind === "chance") {
      if (!other.cards.some((c) => c[1] === step)) throw new Error(`The other solve cannot deal the ${mine.cards.find((c) => c[1] === step)?.[0] ?? "same"} here (it is in its starting board or was left out).`);
      out.push(step); continue;
    }
    const word = mine.actions[step]; const g = groupOf(word);
    const frac = mine.pot > 0 ? mine.action_amounts[step] / mine.pot : 0;
    const same = other.actions.map((a, i) => ({ a, i })).filter((x) => groupOf(x.a) === g && (g !== "call" || /^Check/.test(x.a) === /^Check/.test(word)));
    if (!same.length) throw new Error(`The other solve has no ${g === "raise" ? "bet or raise" : word.toLowerCase()} where this line has one, so the decision on screen does not exist in it.`);
    const best = same.sort((p, q) => Math.abs((other.pot > 0 ? other.action_amounts[p.i] / other.pot : 0) - frac) - Math.abs((other.pot > 0 ? other.action_amounts[q.i] / other.pot : 0) - frac))[0];
    const ofrac = other.pot > 0 ? other.action_amounts[best.i] / other.pot : 0;
    if (g === "raise" && Math.abs(ofrac - frac) > 0.03) notes.push(`${props.names[mine.player]}'s ${word.replace(/\s*-?\d+(\.\d+)?$/, "").toLowerCase()} is ${Math.round(frac * 100)}% of the pot here and ${Math.round(ofrac * 100)}% there`);
    out.push(best.i);
  }
  return { history: out, notes };
}

let run = 0;
async function load() {
  const mine = ++run;
  error.value = ""; approx.value = [];
  if (!pick.value) { here.value = null; there.value = null; return; }
  busy.value = true;
  try {
    const own = pick.value === "own";
    const theirs = own ? props.api : api.apiFor(Number(pick.value.slice(4)));
    const which: "base" | "locked" = own ? (props.which === "locked" ? "base" : "locked") : "base";
    const a = await props.api.studyNode(props.which, props.history);
    if (a.kind !== "player") throw new Error("Go to a decision first: there is nothing to compare at a card or at the end of a hand.");
    const line = own ? { history: [...props.history], notes: [] as string[] } : await sameLine(theirs, which);
    const b = await theirs.studyNode(which, line.history);
    if (mine !== run) return;
    if (b.kind !== "player" || b.player !== a.player) throw new Error("In the other solve this line does not lead to the same player's decision.");
    here.value = a; there.value = b; approx.value = line.notes;
  } catch (e) { if (mine === run) { here.value = null; there.value = null; error.value = String((e as Error).message ?? e).replace(/^Error: /, ""); } }
  if (mine === run) busy.value = false;
}
watch(pick, load);
// with the result beside this page, every step taken there is compared here
watch(() => [props.history.join("."), props.which], load);
watch(choices, (c) => { if (!c.some((x) => x.key === pick.value)) pick.value = c[0]?.key ?? ""; });
onMounted(() => { pick.value = choices.value[0]?.key ?? ""; });
</script>
<style scoped>
.d-input { @apply rounded-md border border-rule bg-surface px-1.5 py-0.5 text-sm font-bold; }
.d-btn { @apply px-3 py-1 rounded-md border border-rule bg-surface text-sm font-bold hover:border-felt; }
.d-panel { @apply rounded-xl border border-rule bg-surface p-3; }
.d-title { @apply font-display font-extrabold text-lg leading-tight; }
.seg { @apply inline-flex rounded-lg border border-ink overflow-hidden; }
.seg button { @apply px-2.5 py-1 text-sm font-bold bg-surface; }
.seg .seg-on { @apply bg-felt text-onfelt; }
.d-cell { @apply aspect-square flex items-center justify-center leading-none rounded-[3px] font-bold; font-size: clamp(9px, 0.85vw, 13px); }
.d-cell:hover { outline: 2px solid rgb(var(--ink) / 0.6); outline-offset: -2px; }
.d-cell-on { outline: 3px solid rgb(var(--mine)); outline-offset: -3px; }
.d-swatch { @apply inline-block w-3 h-3 rounded-sm; }
.d-seg { @apply h-full flex items-center justify-center overflow-hidden whitespace-nowrap text-xs font-bold; color: #111; }
.d-up { color: #2e9e6a; font-weight: 700; }
.d-down { color: #d0523f; font-weight: 700; }
.d-num { @apply inline-flex items-center justify-center shrink-0 w-5 h-5 rounded-full bg-felt text-onfelt text-xs font-bold; }
.d-step { @apply flex gap-2; }
.d-way { @apply flex gap-2.5 rounded-lg border border-rule p-3 text-sm; }
.d-way p { @apply mt-1 text-muted; }
.d-mover { @apply w-full flex items-center gap-2 rounded-md px-1.5 py-1 text-sm hover:bg-paper; }
.d-mover-on { @apply bg-paper; outline: 1px solid rgb(var(--mine)); }
.d-track { @apply block h-1.5 rounded bg-rule overflow-hidden; }
.d-track > span { @apply block h-full; }
.grid-cols-13 { grid-template-columns: repeat(13, minmax(0, 1fr)); }
</style>
