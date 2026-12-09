<template>
  <!-- The difference between the decision on screen and the same decision in another solve: another result tab, or this result with its locks. -->
  <div class="flex-1 min-h-0 flex flex-col gap-2" data-diff>
    <div class="shrink-0 flex flex-wrap items-center gap-x-4 gap-y-1 rounded-lg border border-rule bg-surface px-3 py-1.5 text-sm">
      <b>Difference</b>
      <label class="flex items-center gap-1">This decision, compared with
        <select v-model="pick" class="d-input max-w-[26rem]" aria-label="What to compare this decision with">
          <option v-for="c in choices" :key="c.key" :value="c.key">{{ c.label }}</option>
        </select>
      </label>
      <label class="flex items-center gap-1">Show the change in
        <select v-model="measure" class="d-input" aria-label="Which play the chart shows the change in">
          <option value="raise">betting and raising</option>
          <option value="call">checking and calling</option>
          <option value="fold">folding</option>
        </select>
      </label>
      <button class="d-btn ml-auto" @click="$emit('close')">Back to the result</button>
    </div>
    <div class="flex-1 min-h-0 overflow-y-auto rounded-xl border border-rule bg-surface p-3">
      <p v-if="!choices.length" class="text-sm">Nothing to compare with yet. Open a second result (solve the same spot with another bet size, another stack or other ranges), or add a lock to this one. Then come back here.</p>
      <p v-else-if="busy" class="text-sm text-muted" role="status">Working out the difference…</p>
      <p v-else-if="error" class="text-sm font-bold text-danger" role="alert">{{ error }}</p>
      <template v-else-if="here && there">
        <p class="text-sm" data-headline>
          <b>{{ names[here.player] }}</b> to act. {{ headline }}
          <span v-if="approx.length" class="block text-muted">The other solve does not have this exact line: {{ approx.join("; ") }}. The nearest line it has is shown.</span>
          <span v-if="rangesDiffer" class="block text-muted">The two solves bring different ranges to this decision, so part of the change is who is still here, not how the same hand is played.</span>
        </p>
        <div class="mt-3 grid gap-4" :class="narrow ? 'grid-cols-1' : 'grid-cols-[minmax(0,26rem)_minmax(0,1fr)]'">
          <div>
            <table class="w-full text-sm tabular-nums" data-totals>
              <thead><tr class="text-xs text-muted text-left"><th class="font-normal">Whole range</th><th class="font-normal text-right">Here</th><th class="font-normal text-right">There</th><th class="font-normal text-right">Change</th></tr></thead>
              <tbody>
                <tr v-for="g in GROUPS" :key="g.id" :class="g.id === measure ? 'font-bold' : ''">
                  <td>{{ g.word }}</td><td class="text-right">{{ pc(total(here, g.id)) }}</td><td class="text-right">{{ pc(total(there, g.id)) }}</td>
                  <td class="text-right" :class="tone(total(there, g.id) - total(here, g.id))">{{ signed(total(there, g.id) - total(here, g.id)) }}</td>
                </tr>
                <tr class="border-t border-rule"><td>Worth to {{ names[here.player] }}</td><td class="text-right">{{ fmt(r1(here.ev[here.player])) }}</td><td class="text-right">{{ fmt(r1(there.ev[here.player])) }}</td><td class="text-right">{{ sameUnits ? (there.ev[here.player] - here.ev[here.player] >= 0 ? "+" : "−") + fmt(r1(Math.abs(there.ev[here.player] - here.ev[here.player]))) : "" }}</td></tr>
                <tr><td>Pot</td><td class="text-right">{{ fmt(here.pot) }}</td><td class="text-right">{{ fmt(there.pot) }}</td><td></td></tr>
              </tbody>
            </table>
            <p class="mt-2 text-xs text-muted">Here: {{ sizes(here) }}.<br />There: {{ sizes(there) }}.</p>
            <h3 class="mt-3 text-sm font-bold">Hands that change most</h3>
            <ul class="mt-1 text-sm space-y-0.5" data-movers>
              <li v-for="m in movers" :key="m.name"><b>{{ m.name }}</b>: {{ GROUPS.find((g) => g.id === measure)!.verb }} {{ pc(m.a) }} here, {{ pc(m.b) }} there <span :class="tone(m.b - m.a)">({{ signed(m.b - m.a) }})</span></li>
              <li v-if="!movers.length" class="text-muted">No hand changes by more than 5 points.</li>
            </ul>
          </div>
          <div>
            <div class="grid grid-cols-13 gap-px max-w-[34rem]" role="img" :aria-label="`Change in ${GROUPS.find((g) => g.id === measure)!.word.toLowerCase()} for each kind of hand`" data-diffgrid>
              <div v-for="(c, i) in cells" :key="i" class="aspect-square flex items-center justify-center text-[10px] leading-none rounded-[2px] font-bold" :style="{ background: c.bg, color: c.fg }" :title="c.tip">{{ label(i) }}</div>
            </div>
            <p class="mt-2 text-xs text-muted">Green: the other solve does it more with that hand. Red: less. Grey: the hand is in neither range here. Hover for the numbers.</p>
          </div>
        </div>
      </template>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import * as api from "../../guided/api";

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
}>();
defineEmits<{ (e: "close"): void }>();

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
const cells = computed(() => Array.from({ length: 169 }, (_x, i) => {
  const a = here.value ? cellShare(here.value, i, measure.value) : null, b = there.value ? cellShare(there.value, i, measure.value) : null;
  if (a === null && b === null) return { bg: "rgb(var(--rule))", fg: "rgb(var(--muted))", tip: `${label(i)}: in neither range here` };
  const d = (b ?? 0) - (a ?? 0); const k = Math.min(1, Math.abs(d));
  const bg = Math.abs(d) < 0.02 ? "rgb(var(--paper))" : d > 0 ? `rgba(27,127,79,${0.2 + 0.8 * k})` : `rgba(153,27,27,${0.2 + 0.8 * k})`;
  return { bg, fg: k > 0.45 ? "#fff" : "rgb(var(--ink))", tip: `${label(i)}: ${a === null ? "not in range" : pc(a)} here, ${b === null ? "not in range" : pc(b)} there` };
}));
const movers = computed(() => {
  const a = here.value, b = there.value; if (!a || !b) return [];
  const out: { name: string; a: number; b: number }[] = [];
  for (let i = 0; i < 169; i++) { const x = cellShare(a, i, measure.value), y = cellShare(b, i, measure.value); if (x !== null && y !== null && Math.abs(y - x) >= 0.05) out.push({ name: label(i), a: x, b: y }); }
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
  here.value = null; there.value = null; error.value = ""; approx.value = [];
  if (!pick.value) return;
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
  } catch (e) { if (mine === run) error.value = String((e as Error).message ?? e).replace(/^Error: /, ""); }
  if (mine === run) busy.value = false;
}
watch(pick, load);
watch(choices, (c) => { if (!c.some((x) => x.key === pick.value)) pick.value = c[0]?.key ?? ""; });
onMounted(() => { pick.value = choices.value[0]?.key ?? ""; });
</script>

<style scoped>
.d-input { @apply rounded-md border border-rule bg-surface px-1.5 py-0.5 text-sm font-bold; }
.d-btn { @apply px-3 py-1 rounded-md border border-rule bg-surface text-sm font-bold hover:border-felt; }
.d-up { color: #2e9e6a; font-weight: 700; }
.d-down { color: #d0523f; font-weight: 700; }
.grid-cols-13 { grid-template-columns: repeat(13, minmax(0, 1fr)); }
</style>
