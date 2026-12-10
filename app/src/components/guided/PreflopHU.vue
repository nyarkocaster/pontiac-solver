<template>
  <div class="grid gap-4" :class="embedded ? '' : 'h-full !gap-5'" :style="{ gridTemplateColumns: embedded ? (res?.chart ? 'minmax(0, 1fr) minmax(0, 1fr)' : res ? '250px minmax(0, 1fr) minmax(0, 1fr)' : 'minmax(0, 1fr)') : res ? '340px minmax(0, 1fr) minmax(0, 1.05fr)' : '340px minmax(0, 1fr)' }">
    <div v-show="!(embedded && res?.chart)" class="tools-side">
    <p v-if="!embedded" class="explain text-muted text-sm">
      Heads-up before the flop with every option open: the small blind (the button) can fold, limp, raise or move all-in, and the big blind
      can check, call, re-raise or move all-in. Use it for stacks where push-or-fold is too blunt, roughly 12 big blinds and up.
    </p>
    <div v-if="embedded" class="panel text-sm">
      <template v-if="others.length"><b>{{ stack }} bb is solved for: {{ others.map(chartName).join("; ") }}.</b>
        <span class="text-muted"> This table is set up differently, so only the estimate below fits it exactly.</span>
        <button v-for="c in others" :key="chartName(c)" class="btn-solve w-full mt-2" @click="emit('chartSetup', c.ante, c.rake)">Switch the table to {{ chartName(c) }}</button></template>
      <template v-else><b>{{ stack }} bb: no solved chart yet.</b>
        <span class="text-muted"> Solved so far: {{ [...new Set(charts.map((c) => c.stack + " bb"))].join(", ") }}. For this stack, set the sizes below and press Estimate; it takes a few minutes.</span></template>
    </div>
    <div v-if="!embedded" class="panel mt-3">
      <h3 class="font-bold text-sm">Solved charts</h3>
      <p class="hint mt-0.5 explain">Worked out with every flop line solved, not estimated. Pick a stack to open its chart.</p>
      <div class="flex flex-wrap gap-1.5 mt-2" role="group" aria-label="Open a solved chart">
        <button v-for="c in charts" :key="c.stack + chartName(c)" class="pill !px-2.5" :title="chartName(c)" :disabled="busy" @click="openChart(c.stack, c.ante, c.rake)">{{ c.stack }} bb</button>
      </div>
      <p class="hint mt-2">{{ charts.length === 1 ? "One stack so far" : charts.length + " stacks so far" }}; more are being solved. For any other stack or other bet sizes, use the quick estimate below.</p>
    </div>
    <div v-if="!embedded || !res?.chart" class="panel mt-3 space-y-3">
      <h3 class="font-bold text-sm">{{ embedded ? "Quick estimate" : "Quick estimate, any stack" }}</h3>
      <div v-if="!embedded" class="grid grid-cols-2 gap-3">
        <label class="block"><span class="lbl">Shorter stack, in bb</span><input v-model.number="stack" type="number" min="2" max="250" step="1" class="input w-full" /></label>
        <label class="block"><span class="lbl">Ante, each</span><input v-model.number="ante" type="number" min="0" step="0.05" class="input w-full" /></label>
      </div>
      <div v-if="!embedded" class="flex flex-wrap gap-1.5" role="group" aria-label="Set the stack in big blinds">
        <button v-for="n in [12, 15, 20, 25, 30, 40]" :key="n" class="pill !px-2.5" :class="stack === n ? 'pill-on' : ''" @click="stack = n">{{ n }} bb</button>
      </div>
      <div>
        <span class="lbl">Button may open to</span>
        <div class="flex flex-wrap gap-1.5">
          <button v-for="s in openChoices" :key="s" class="pill whitespace-nowrap" :class="opens.includes(s) ? 'pill-on' : ''" :aria-pressed="opens.includes(s)" @click="toggleOpen(s)">{{ s }} bb</button>
          <form class="flex items-center gap-1" title="Any other opening size, in big blinds. Each size added makes the solve longer." @submit.prevent="addOpen"><input v-model.number="otherOpen" type="number" min="2" :max="stack" step="0.1" class="input !py-1 !w-20" placeholder="other" aria-label="Another opening size in big blinds" /><button class="pill" :disabled="!(Number(otherOpen) >= 2)">Add</button></form>
        </div>
      </div>
      <label class="flex items-center gap-2 text-sm"><input v-model="limp" type="checkbox" class="rounded text-accent" />Button may limp</label>
      <label class="block"><span class="lbl">Re-raise size</span>
        <span class="flex items-center gap-2"><input v-model.number="reraise" type="number" min="2" max="10" step="0.1" class="input w-24" list="reraise-usual" aria-label="Re-raise size as a multiple of the raise" /> × the raise</span><datalist id="reraise-usual"><option value="2.5"></option><option value="3"></option><option value="3.5"></option><option value="4"></option></datalist>
      </label>
      <button class="btn-solve w-full" :disabled="busy || !opens.length && !limp" @click="run">{{ busy ? "Solving…" : res && !res.chart ? "Estimate again" : "Estimate" }}</button>
    </div>
    <div v-if="!embedded" class="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2 text-sm">
      <label class="text-accent font-bold underline cursor-pointer">Open a result file<input type="file" accept=".json,application/json" class="hidden" @change="openFile" /></label>
    </div>
    <p v-if="error" class="mt-3 text-sm font-bold text-danger" role="alert">{{ error }}</p>

    </div>

    <template v-if="res">
      <div class="tools-main">
      <details v-if="res.chart && embedded" class="rounded-xl border border-felt bg-felt-light px-3 py-2 text-sm">
        <summary class="cursor-pointer"><b>Solved chart, {{ res.chart.stack_bb }} bb heads-up.</b> <span class="text-muted">What it is and how to read it</span></summary>
        <div class="mt-2">
        <b>Solved chart, {{ res.chart.stack_bb }} bb heads-up{{ res.ante ? `, ${res.ante} bb ante each` : "" }}.</b>
        {{ chartFacts }}
        <span class="block mt-1">{{ res.chart.sizes }}</span>
        <span class="block mt-1 text-muted">How to read it: the overall percentages and which hands clearly prefer an action are solid. Many hands are worth almost the same two ways, and
          for those the exact split is a tie-break from a {{ res.chart.flops_per_line }}-flop sample, not a rule to memorise. “Close calls as either” under the chart shows which hands those are.</span>
        <details class="mt-1"><summary class="cursor-pointer font-bold">How it settled, round by round</summary>
          <table class="mt-1 text-xs tabular-nums"><tbody>
            <tr v-for="p in res.accurate ?? []" :key="p.pass"><td class="pr-3 py-0.5 align-top">Round {{ p.pass }}</td><td>{{ p.root_actions.map((a, i) => `${a.toLowerCase()} ${pc(p.root_freqs[i])}`).join(", ") }}</td></tr>
          </tbody></table>
        </details>
      </div>
      </details>
      <div v-else-if="res.chart" class="rounded-xl border border-felt bg-felt-light p-3 text-sm">
        <b>Solved chart, {{ res.chart.stack_bb }} bb heads-up{{ res.ante ? `, ${res.ante} bb ante each` : "" }}.</b>
        {{ chartFacts }}
        <span class="block mt-1">{{ res.chart.sizes }}</span>
        <span class="block mt-1 text-muted">How to read it: the overall percentages and which hands clearly prefer an action are solid. Many hands are worth almost the same two ways, and
          for those the exact split is a tie-break from a {{ res.chart.flops_per_line }}-flop sample, not a rule to memorise. “Close calls as either” under the chart shows which hands those are.</span>
        <details class="mt-1"><summary class="cursor-pointer font-bold">How it settled, round by round</summary>
          <table class="mt-1 text-xs tabular-nums"><tbody>
            <tr v-for="p in res.accurate ?? []" :key="p.pass"><td class="pr-3 py-0.5 align-top">Round {{ p.pass }}</td><td>{{ p.root_actions.map((a, i) => `${a.toLowerCase()} ${pc(p.root_freqs[i])}`).join(", ") }}</td></tr>
          </tbody></table>
        </details>
      </div>
      <div v-else-if="res.accurate" class="rounded-xl border border-danger p-3 text-sm">
        <b>Experimental result from the command line's flop-solving mode. Do not study from it.</b> It values each hand on a small sample of flops
        ({{ res.accurate[0]?.lines[0]?.flops ?? 0 }} per line), and hands that happen to connect with that sample come out too strong (72o limping while 93o folds, for example).
        The overall percentages are less affected but are not reliable either.
        <b v-if="drift >= 1" class="block mt-1">Not fully settled: the first decision was still moving by {{ drift.toFixed(1) }} points in the last round, so treat the exact percentages as provisional.</b>
        <details class="mt-1"><summary class="cursor-pointer font-bold">How it settled, round by round</summary>
          <table class="mt-1 text-xs tabular-nums"><tbody>
            <tr v-for="p in res.accurate" :key="p.pass"><td class="pr-3 py-0.5 align-top">Round {{ p.pass }}</td><td>{{ p.root_actions.map((a, i) => `${a.toLowerCase()} ${pc(p.root_freqs[i])}`).join(", ") }}<span class="text-muted"> · {{ p.lines.map((l) => `${plain(l.path)}: button's share ${pc(l.share_before)} going in, flops gave ${pc(l.share_solved)}`).join("; ") }}</span></td></tr>
          </tbody></table>
        </details>
      </div>
      <div v-else class="rounded-xl border border-mine bg-mine-light p-3 text-sm">
        <b>This is an estimate, not a solution.</b> Pots where all the chips go in before the flop are exact. Pots that see a flop are estimated, not solved:
        each hand gets its all-in share of the pot, shifted toward the button (who acts last), the last raiser, and hands that play well after the flop.
        Treat these ranges as a rough starting point, check them against a published chart if the exact hands matter, and solve the flops that matter with the buttons under "Ways to see a flop".
      </div>
      <p class="text-sm text-muted mt-2 mb-3">
        Button averages <b class="text-ink">{{ signed(res.ev_button_bb) }} bb</b> a hand, big blind <b class="text-ink">{{ signed(res.ev_big_blind_bb) }} bb</b>.
        <template v-if="!res.chart">Inside this model neither player can gain more than {{ res.max_gain_bb.toFixed(3) }} bb by changing strategy.</template>
      </p>
        <section class="panel">
          <div class="flex flex-wrap items-center gap-1.5 text-sm">
            <button class="crumb" :class="trail.length ? '' : 'crumb-on'" @click="trail = []">Start</button>
            <template v-for="(t, k) in trail" :key="k"><span class="text-muted">›</span><button class="crumb" :class="k === trail.length - 1 ? 'crumb-on' : ''" @click="trail = trail.slice(0, k + 1)">{{ t.label }}</button></template>
          </div>
          <h2 class="font-display font-extrabold text-xl mt-3">{{ node.situation }}</h2>
          <p v-if="unreached" class="mt-1 rounded-lg border border-mine bg-mine-light px-2.5 py-1.5 text-sm" role="note"><b>Never reached.</b> The play that leads here is used {{ node.reach > 0 ? "in under 1 hand in 2,000" : "in no hands" }}, so the solve had nothing to settle these replies with. They are shown for completeness; do not study them.</p>
          <p v-else class="text-sm text-muted">Happens in {{ pc(node.reach) }} of hands. Click an action to follow it{{ embedded ? "; one that sees a flop takes both ranges on to the flop" : "" }}.</p>
          <div class="mt-3 space-y-1.5">
            <component :is="node.next[a] >= 0 || toFlop(a) ? 'button' : 'div'" v-for="(act, a) in node.actions" :key="a" class="action-row" :class="node.next[a] >= 0 || toFlop(a) ? 'action-go' : ''" @click="go(a)">
              <span class="w-3.5 h-3.5 rounded-sm shrink-0" :style="{ background: colors[a] }"></span>
              <span class="w-36 font-bold text-left">{{ act }}{{ act === "All-in" ? ` (${node.amounts_bb[a]} bb)` : "" }}</span>
              <span class="flex-1 h-2.5 bg-paper rounded-full overflow-hidden"><span class="block h-full rounded-full" :style="{ width: node.freqs[a] * 100 + '%', background: colors[a] }"></span></span>
              <span class="w-12 text-right tabular-nums font-bold">{{ pc(node.freqs[a]) }}</span>
              <span class="w-24 text-right text-xs text-muted">{{ notUsed(a) ? "not used" : node.next[a] >= 0 ? "other player acts ›" : toFlop(a) ? "pick the flop ›" : ends(act) }}</span>
            </component>
          </div>
          <ul class="mt-3 space-y-1 text-sm">
            <li v-for="(t, i) in notes" :key="i" class="flex gap-2"><span class="text-accent font-bold">•</span><span>{{ t }}</span></li>
          </ul>
        </section>

      <section class="panel mt-4">
        <h3 class="font-bold">Ways to see a flop</h3>
        <p class="hint">{{ embedded ? "Every line that reaches a flop, with how often it happens. Any of them can be taken straight to the flop." : `Each line with both players' ranges. "Study on a flop" loads it into Study a spot, where the flop is solved properly.` }}</p>
        <ul class="mt-2 text-sm">
          <li v-for="l in res.lines" :key="l.path" class="border-t border-rule py-1.5">
            <div class="flex items-baseline justify-between gap-2">
              <span class="font-bold">{{ plain(l.path) }} <span v-if="res.accurate" class="text-xs font-normal" :class="l.solved ? 'text-accent font-bold' : 'text-muted'">{{ l.solved ? "solved" : "estimated" }}</span></span>
              <span class="tabular-nums shrink-0">{{ pc(l.freq) }} of hands</span>
            </div>
            <div class="flex flex-wrap items-center justify-between gap-x-3 gap-y-1 mt-0.5">
              <span class="text-xs text-muted tabular-nums">pot {{ l.pot_bb }} bb · {{ l.behind_bb }} bb behind · <span title="The model's estimate of the button's share of the pot">button's share {{ pc(l.button_share) }}</span></span>
              <span class="whitespace-nowrap">
                <button class="btn-quiet" @click="study(l)">{{ embedded ? "Pick the flop" : "Study on a flop" }}</button>
                <button class="text-xs text-accent font-bold underline ml-2" @click="copy(l)">{{ copied === l.path ? "Copied" : "Copy ranges" }}</button>
              </span>
            </div>
          </li>
        </ul>
      </section>
      </div>
      <div class="tools-main">
        <section class="panel">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <h3 class="font-bold">{{ node.player }}'s hands here</h3>
            <ul class="flex flex-wrap gap-x-3 gap-y-1 text-xs text-muted" aria-label="Colour key">
              <li v-for="(act, a) in node.actions" :key="a" class="flex items-center gap-1"><span class="w-2.5 h-2.5 rounded-sm" :style="{ background: colors[a] }"></span>{{ act }}</li>
            </ul>
          </div>
          <div class="grid gap-[2px] mt-2 mx-auto select-none" style="grid-template-columns: repeat(13, minmax(0, 1fr)); max-width: max(300px, calc(100vh - 14.5rem))">
            <div v-for="(name, i) in res.classes" :key="i" class="relative aspect-square rounded-[3px] overflow-hidden bg-paper" :title="tip(i)">
              <div v-if="node.range[i] > 0.005" class="absolute inset-x-0 bottom-0 flex" :class="unreached ? 'opacity-40' : ''" :style="{ height: Math.max(6, node.range[i] * 100) + '%' }">
                <div v-for="(_act, a) in node.actions" :key="a" :style="{ width: share(a, i) * 100 + '%', background: colors[a] }"></div>
              </div>
              <div class="absolute inset-0 flex items-center justify-center text-[10px] font-bold font-display" :class="node.range[i] > 0.5 ? 'text-[#1B1417]' : node.range[i] > 0.005 ? 'text-ink' : 'text-muted opacity-60'" :style="node.range[i] > 0.5 ? 'text-shadow: 0 0 2px #fff, 0 0 2px #fff' : ''">{{ name }}</div>
            </div>
          </div>
          <div v-if="closeCount.of" class="mt-1.5 flex flex-wrap items-center gap-2 text-xs">
            <button class="crumb" :class="either ? 'crumb-on' : ''" :aria-pressed="either" title="A hand whose two best actions are worth within 0.02 big blinds of each other is shown split evenly between them, in place of the solver's exact mix" @click="either = !either">Close calls as “either”</button>
            <span class="text-muted">{{ closeCount.n }} of {{ closeCount.of }} hands here are close calls: their two best actions are within 0.02 bb.{{ either ? " Those squares are split evenly between the actions that are as good as each other." : "" }}</span>
          </div>
          <p class="hint mt-1.5">Split colours mean the hand mixes. The fill height shows how much of the hand is still in the range at this point.</p>
        </section>
      </div>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { charts, chartFor, chartsAt, chartName, SET_ANTE } from "../../guided/preflopCharts";
import { actionPalette, colourSafe } from "../../guided/palette";
import { preflopSolve, type Preflop, type FlopLine } from "../../guided/api3";
import { useStore } from "../../store";

const props = defineProps<{ /** shown inside Study a spot: follows that page's stack, and a line that reaches a flop carries on there */ embedded?: boolean; startStack?: number; startAnte?: number; startRake?: boolean }>();
const emit = defineEmits<{ (e: "flop"): void; (e: "chartSetup", ante: number, rake: boolean): void }>();
const store = useStore();
const stack = ref(20); const opens = ref<number[]>([2]); const limp = ref(true); const reraise = ref(3); const ante = ref(0);
const res = ref<Preflop | null>(null); const busy = ref(false); const error = ref("");
const trail = ref<{ id: number; step: string; label: string }[]>([]);
const otherOpen = ref<number | "">("");
const openChoices = computed(() => [...new Set([2, 2.5, 3, ...opens.value])].sort((a, b) => a - b));
function addOpen() { const v = Math.round(Number(otherOpen.value) * 100) / 100; if (v >= 2 && !opens.value.includes(v)) opens.value = [...opens.value, v].sort((a, b) => a - b); otherOpen.value = ""; }
const toggleOpen = (s: number) => { opens.value = opens.value.includes(s) ? opens.value.filter((x) => x !== s) : [...opens.value, s].sort((a, b) => a - b); };
// how far the button's first decision moved in the final round, in percentage points
const drift = computed(() => { const h = res.value?.accurate; if (!h || h.length < 2) return 0; const x = h[h.length - 1].root_freqs, y = h[h.length - 2].root_freqs; return Math.max(...x.map((v, i) => Math.abs(v - (y[i] ?? v)))) * 100; });
// Charts shipped with the app: one file per stack in src/assets/preflop, loaded when asked for.
const shownRake = ref(false);
const others = computed(() => chartsAt(stack.value));
async function openChart(s: number, a = SET_ANTE, rake = false) {
  const c = chartFor(s, a, rake); if (!c) return;
  busy.value = true; error.value = "";
  try { const r = await c.load(); res.value = r; stack.value = s; ante.value = r.ante ?? 0; trail.value = []; }
  catch { error.value = "That chart could not be opened."; }
  finally { busy.value = false; }
}
function openFile(ev: Event) {
  const f = (ev.target as HTMLInputElement).files?.[0]; if (!f) return;
  f.text().then((t) => { const r = JSON.parse(t) as Preflop; if (!r.nodes?.length || !r.classes) throw new Error(); res.value = r; stack.value = r.stack_bb; trail.value = []; error.value = ""; })
    .catch(() => { error.value = "That file is not a preflop result from Lockpick."; });
  (ev.target as HTMLInputElement).value = "";
}
async function run() {
  busy.value = true; error.value = "";
  try { res.value = await preflopSolve({ stack: stack.value, open_sizes: opens.value, limp: limp.value, reraise: Math.max(2, Math.min(10, Number(reraise.value) || 3)), ante: ante.value, small_blind: 0.5 }); trail.value = []; }
  catch (e) { error.value = String((e as Error).message ?? e); }
  finally { busy.value = false; }
}
const node = computed(() => res.value!.nodes[trail.value.length ? trail.value[trail.value.length - 1].id : 0]);
const colors = computed(() => {
  const p = actionPalette(); let k = 0;
  const fixed: Record<string, string> = { Fold: p.fold, Check: p.passive, Call: p.passive, Limp: p.limp, "All-in": colourSafe.value ? p.bets[3] : "#B4232F" };
  return node.value.actions.map((a) => fixed[a] ?? (colourSafe.value ? [p.bets[0], p.bets[1]] : ["#F2A65A", "#E8743B"])[k++ % 2]);
});
// a decision the strategy all but never gets to: its replies were not settled by the solve
const NEVER = 0.0005;
const unreached = computed(() => !!res.value?.chart && node.value.reach < NEVER);
const notUsed = (a: number) => !!res.value?.chart && !unreached.value && node.value.freqs[a] * node.value.reach < NEVER && node.value.freqs[a] < 0.002;
// close calls: the actions of a hand that are worth within 0.02 bb of its best one (two or more of them)
const CLOSE = 0.02; const either = ref(false);
const closeActs = computed(() => { const n = node.value; const v = n.values; return n.range.map((w, i) => { if (!v || w <= 0.005) return null; const best = Math.max(...v.map((x) => x[i])); const ok = v.map((x, a) => (best - x[i] < CLOSE ? a : -1)).filter((a) => a >= 0); return ok.length > 1 ? ok : null; }); });
const closeCount = computed(() => ({ n: closeActs.value.filter(Boolean).length, of: node.value.values ? node.value.range.filter((w) => w > 0.005).length : 0 }));
const share = (a: number, i: number) => { const c = either.value ? closeActs.value[i] : null; return c ? (c.includes(a) ? 1 / c.length : 0) : node.value.strategy[a][i]; };
const chartFacts = computed(() => { const c = res.value?.chart; if (!c) return ""; const r = res.value!;
  const start = c.start_bb !== undefined && r.ante ? ` Each player starts the hand with ${c.start_bb} bb and antes ${r.ante}.` : "";
  const reply = c.best_reply_bb?.length === 2 ? ` A best reply on the solved flops gains about ${c.best_reply_bb[0].toFixed(3)} bb a hand against the button's play and ${c.best_reply_bb[1].toFixed(3)} against the big blind's.` : "";
  return `Every line that reaches a flop was solved on ${c.flops_per_line} flops, the answers fed back into the choices before the flop, and the whole thing repeated for ${c.rounds} rounds. By its own values the strategy gives up about ${c.own_cost_bb.toFixed(3)} bb a hand, counted over every decision of both players${c.pass_mark_bb ? ` (the run had to stay under ${c.pass_mark_bb} for three rounds in a row)` : ""}.${reply}${start}`; });
const pc = (v: number) => (v > 0 && v < 0.005 ? "<1%" : Math.round(v * 100) + "%");
const signed = (v: number) => (v >= 0 ? "+" : "−") + Math.abs(v).toFixed(2);
const ends = (a: string) => (a === "Fold" ? "hand over" : a === "Check" || node.value.amounts_bb[node.value.actions.indexOf(a)] < stack.value - ante.value - 1e-6 ? "to the flop" : "cards on their backs");
// the line so far in the result file's own words ("SB limp > BB raise 3"), to find the flop line an action leads to
const word = (player: string, act: string) => `${player === "Small blind" ? "SB" : "BB"} ${act === "Limp" ? "limp" : act === "Check" ? "check" : act === "Call" ? "call" : act.replace(/^(Re-)?[Rr]aise to /, "raise ")}`;
const pathWith = (a: number) => [...trail.value.map((t) => t.step), word(node.value.player, node.value.actions[a])].join(" > ");
const lineFor = (a: number) => (node.value.next[a] < 0 ? res.value!.lines.find((l) => l.path === pathWith(a)) : undefined);
const toFlop = (a: number) => !!props.embedded && !!lineFor(a);
function go(a: number) {
  const id = node.value.next[a];
  if (id < 0) { const l = props.embedded ? lineFor(a) : undefined; if (l) study(l); return; }
  trail.value = [...trail.value, { id, step: word(node.value.player, node.value.actions[a]), label: `${node.value.player === "Small blind" ? "Button" : "Big blind"}: ${node.value.actions[a].toLowerCase()}` }];
}
const tip = (i: number) => {
  const n = node.value; if (n.range[i] <= 0.005) return `${res.value!.classes[i]}: not in range here`;
  const c = closeActs.value[i];
  return `${res.value!.classes[i]}: ` + n.actions.map((a, k) => (n.strategy[k][i] >= 0.005 ? `${a.toLowerCase()} ${Math.round(n.strategy[k][i] * 100)}%` : "")).filter(Boolean).join(", ") + (c ? `. Close call: ${c.map((k) => n.actions[k].toLowerCase()).join(" and ")} are within ${CLOSE} bb, either is fine` : "");
};
const notes = computed(() => {
  const n = node.value; const out: string[] = [];
  const top = n.freqs.indexOf(Math.max(...n.freqs));
  out.push(`${n.player} mostly ${n.actions[top].toLowerCase()}s here (${pc(n.freqs[top])}).`.replace("all-ins", "moves all-in").replace("checks", "checks").replace(/re-raise to ([\d.]+)s/, "re-raises to $1").replace(/raise to ([\d.]+)s/, "raises to $1"));
  const jam = n.actions.indexOf("All-in");
  if (jam >= 0 && n.freqs[jam] >= 0.02) {
    const hands = res.value!.classes.map((c, i) => ({ c, w: n.range[i] * n.strategy[jam][i] })).filter((x) => x.w > 0.6).map((x) => x.c);
    if (hands.length) out.push(`All-in hands include ${hands.slice(0, 10).join(", ")}${hands.length > 10 ? " and more" : ""}.`);
  }
  return out;
});
const plain = (p: string) => p.replace(/SB/g, "Button").replace(/BB/g, "big blind").replace(/ > /g, ", ").replace(/raise ([\d.]+)/g, "raises to $1").replace(/\blimp\b/g, "limps").replace(/\bcheck\b/g, "checks").replace(/\bcall\b/g, "calls");
const copied = ref("");
async function copy(l: FlopLine) { try { await navigator.clipboard.writeText(`Button: ${l.button_range}\nBig blind: ${l.big_blind_range}`); copied.value = l.path; } catch { /* clipboard not available */ } }
function study(l: FlopLine) { store.preflopLine = { stack: stack.value, ante: ante.value, path: l.path, button: l.button_range, bigBlind: l.big_blind_range }; store.navView = "builder"; emit("flop"); }
// inside Study a spot: follow that page's stack. A stack with a solved chart opens it; any other gets the quick estimate.
if (props.embedded) watch(() => [props.startStack, props.startAnte, props.startRake] as const, ([s]) => {
  const a = props.startAnte ?? 0;
  if (!s || s === stack.value && a === ante.value && !!props.startRake === shownRake.value && res.value) return;
  shownRake.value = !!props.startRake;
  stack.value = s;
  // a chart is opened only for the table's own ante and rake; otherwise the estimate is the honest answer
  if (chartFor(s, a, !!props.startRake)) void openChart(s, a, !!props.startRake); else { ante.value = a; res.value = null; trail.value = []; }
}, { immediate: true });
</script>

<style scoped>
.panel { @apply bg-surface border border-rule rounded-xl p-4; }
.lbl { @apply block text-xs font-bold text-muted mb-1; }
.input { @apply rounded-lg border border-rule bg-surface px-3 py-2 text-sm; }
.hint { @apply text-xs text-muted; }
.pill { @apply px-3 py-1.5 rounded-full border border-rule bg-surface text-sm hover:border-felt transition-colors; }
.pill-on { @apply border-felt bg-felt text-onfelt hover:border-felt; }
.btn-solve { @apply px-6 py-2 rounded-lg bg-felt text-onfelt font-bold disabled:opacity-50; }
.btn-quiet { @apply px-3 py-1 rounded-lg border border-rule bg-surface text-sm font-bold hover:border-felt; }
.crumb { @apply px-2 py-0.5 rounded border border-rule; }
.crumb-on { @apply border-felt bg-felt text-onfelt; }
.action-row { @apply w-full flex items-center gap-3 px-3 py-2 rounded-lg border border-rule bg-surface text-sm; }
.action-go { @apply hover:border-felt cursor-pointer; }
</style>
