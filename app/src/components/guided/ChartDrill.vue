<template>
  <!-- Practice on the solved heads-up preflop charts: one decision at a time, graded by what the chart says each play is worth. -->
  <div class="h-full min-h-0 grid gap-3 grid-cols-[minmax(0,1fr)_22rem]" data-chartdrill>
    <div class="min-h-0 rounded-xl border border-rule bg-surface flex flex-col overflow-hidden">
      <div class="shrink-0 px-4 pt-3 pb-2 border-b border-rule">
        <div class="flex flex-wrap items-center gap-x-4 gap-y-2 text-sm">
          <div class="flex flex-wrap gap-1.5" role="group" aria-label="Which chart to practice">
            <button v-for="(c, k) in charts" :key="k" class="pill !px-2.5" :class="k === pick ? 'pill-on' : ''" :title="chartName(c)" @click="pick = k">{{ c.stack }} bb{{ sameStack(c) ? `, ${chartName(c)}` : "" }}</button>
          </div>
          <label class="flex items-center gap-1">Play as
            <select v-model="seat" class="cd-input" aria-label="Which seat to practice">
              <option value="both">both seats</option>
              <option value="Small blind">the button (small blind)</option>
              <option value="Big blind">the big blind</option>
            </select>
          </label>
          <label class="flex items-center gap-1">Decisions
            <select v-model="depth" class="cd-input" aria-label="Which decisions to practice">
              <option value="all">all, as often as they come up</option>
              <option value="first">each seat's first decision only</option>
              <option value="later">later decisions only (facing raises and all-ins)</option>
            </select>
          </label>
          <label class="flex items-center gap-1">Stop
            <select v-model="stopOn" class="cd-input" aria-label="When to stop and show the answer">
              <option value="wrong">only when a play costs something</option>
              <option value="always">after every decision</option>
            </select>
          </label>
        </div>
        <p v-if="chart?.chart" class="mt-1.5 text-xs text-muted">{{ chart.chart.stack_bb }} bb each{{ chart.ante ? `, ${chart.ante} bb ante each` : ", no ante" }}. {{ chart.chart.sizes }} Graded to within {{ noise.toFixed(2) }} bb: plays closer than that count as right.</p>
      </div>
      <div v-if="!charts.length" class="p-4 text-sm">No solved chart is built in yet.</div>
      <div v-else-if="!q" class="flex-1 flex items-center justify-center text-sm text-muted" role="status">{{ empty ? "No decision of that kind comes up in this chart." : "Loading the chart…" }}</div>
      <template v-else>
        <!-- the table: the other seat face down across it, the situation in the middle, your hand on the near rail -->
        <div class="cd-stage flex-1 min-h-0 overflow-y-auto">
          <div class="min-h-full flex flex-col items-center justify-center px-3 py-4">
            <div class="cd-table">
              <div class="cd-row cd-top">
                <div class="flex gap-1"><PlayingCard look="table" size="lg" back /><PlayingCard look="table" size="lg" back /></div>
                <div class="cd-plate"><b>{{ q.node.player === "Small blind" ? "Big blind" : "Button (small blind)" }}</b><span class="tabular-nums">{{ chart?.chart?.stack_bb ?? charts[pick].stack }} bb</span></div>
              </div>
              <div class="cd-felt">
                <div class="text-white/75 text-sm">{{ q.node.player === "Small blind" ? "You are the button (small blind)" : "You are the big blind" }}</div>
                <div class="font-display font-extrabold text-2xl text-white mt-1" data-situation>{{ q.node.situation }}</div>
                <div class="text-white/90 text-base mt-1">{{ q.node.path || "First to act" }}</div>
                <div v-if="q.again" class="mt-2 inline-block rounded-full bg-black/40 px-3 py-0.5 text-sm font-bold text-white">Back again: missed earlier</div>
              </div>
              <div class="cd-row cd-bottom">
                <div class="flex gap-1.5"><PlayingCard look="table" size="xl" :card="q.cards.slice(0, 2)" /><PlayingCard look="table" size="xl" :card="q.cards.slice(2)" /></div>
                <div class="cd-plate cd-plate-on"><b>You: {{ q.name }}</b><span class="tabular-nums">{{ chart?.chart?.stack_bb ?? charts[pick].stack }} bb</span></div>
              </div>
            </div>
          </div>
        </div>
        <div class="cd-dock shrink-0">
          <div v-if="!answer" class="flex flex-col items-center gap-2">
            <span class="text-sm font-bold">Your play</span>
            <div class="flex flex-wrap justify-center gap-2.5">
              <button v-for="(a, i) in q.node.actions" :key="i" class="cd-act" :style="{ '--act': colors[i] }" :data-act="i" @click="choose(i)">
                <span class="cd-key">{{ i + 1 }}</span><span class="font-bold text-base">{{ a }}</span>
              </button>
            </div>
            <p class="text-sm min-h-[1.5rem]" role="status"><template v-if="flash"><span class="cd-badge" :class="`b-${flash.grade}`">{{ GRADE_WORD[flash.grade] }}</span> {{ flash.text }}</template></p>
          </div>
          <div v-if="answer" class="cd-answer" :class="`g-${answer.g.grade}`" role="status" data-answer>
            <div class="flex items-center gap-2 flex-wrap">
              <span class="cd-badge !text-sm !px-2.5 !py-1" :class="`b-${answer.g.grade}`">{{ GRADE_WORD[answer.g.grade] }}</span>
              <span class="font-bold text-base">{{ q.name }}: {{ q.node.actions[answer.chosen] }}</span>
              <span class="text-sm">{{ answer.g.why }}</span>
              <button class="cd-btn cd-go ml-auto" data-continue @click="next">Next hand <span class="cd-key">Enter</span></button>
            </div>
            <table class="mt-2 w-full text-sm tabular-nums">
              <thead><tr class="text-xs text-muted text-left"><th class="font-normal">Play</th><th class="font-normal">The chart, with {{ q.name }}</th><th class="font-normal text-right">Gives up</th></tr></thead>
              <tbody>
                <tr v-for="(a, i) in q.node.actions" :key="i" :class="i === answer.chosen ? 'font-bold' : ''">
                  <td class="pr-2 whitespace-nowrap"><span class="inline-block w-2.5 h-2.5 rounded-sm mr-1.5 align-middle" :style="{ background: colors[i] }"></span>{{ a }}<span v-if="i === answer.chosen" class="text-xs font-normal text-muted"> (yours)</span></td>
                  <td class="w-1/2"><div class="flex items-center gap-2"><div class="flex-1 h-2.5 rounded bg-rule overflow-hidden"><div class="h-full" :style="{ width: `${q.freqs[i] * 100}%`, background: colors[i] }"></div></div><span class="w-10 text-right">{{ Math.round(q.freqs[i] * 100) }}%</span></div></td>
                  <td class="text-right whitespace-nowrap">{{ i === q.best ? "best" : cost(q.evs[q.best] - q.evs[i]) }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
      </template>
    </div>

    <aside class="min-h-0 overflow-y-auto rounded-xl border border-rule bg-surface p-3 text-sm" data-session>
      <h3 class="font-bold">This session</h3>
      <div class="mt-1 grid grid-cols-2 gap-x-3 gap-y-0.5 tabular-nums">
        <span>Decisions</span><span class="text-right font-bold">{{ tally.decisions }}</span>
        <span>Right</span><span class="text-right font-bold">{{ tally.decisions ? Math.round(((tally.counts.best + tally.counts.good) / tally.decisions) * 100) + "%" : "–" }}</span>
        <span>Given up a decision</span><span class="text-right font-bold">{{ tally.decisions ? cost(tally.loss / tally.decisions) : "–" }}</span>
        <span title="Hands answered wrong come back a few hands later, and again the next time this chart is opened, until they are answered right twice in a row">Waiting to come back</span><span class="text-right font-bold" data-due>{{ missed.length }}</span>
      </div>
      <div class="mt-2 space-y-1">
        <div v-for="g in GRADES" :key="g" class="flex items-center gap-2">
          <span class="cd-badge w-16 text-center" :class="`b-${g}`">{{ GRADE_WORD[g] }}</span>
          <div class="flex-1 h-2.5 rounded bg-rule overflow-hidden"><div class="h-full" :class="`b-${g}`" :style="{ width: `${tally.decisions ? (tally.counts[g] / tally.decisions) * 100 : 0}%` }"></div></div>
          <span class="w-6 text-right tabular-nums">{{ tally.counts[g] }}</span>
        </div>
      </div>
      <table v-if="spots.length" class="mt-3 w-full tabular-nums" data-spots>
        <thead><tr class="text-xs text-muted text-left"><th class="font-normal">Decision</th><th class="font-normal text-right">Seen</th><th class="font-normal text-right">Wrong</th><th class="font-normal text-right">Given up</th></tr></thead>
        <tbody><tr v-for="s in spots" :key="s.name"><td class="leading-tight pr-1">{{ s.name }}</td><td class="text-right">{{ s.n }}</td><td class="text-right">{{ s.wrong }}</td><td class="text-right">{{ cost(s.loss) }}</td></tr></tbody>
      </table>
      <template v-if="worst.length">
        <h3 class="mt-3 font-bold">Most costly plays</h3>
        <ul class="mt-1 space-y-1"><li v-for="(w, i) in worst" :key="i" class="leading-snug"><span class="cd-badge" :class="`b-${w.grade}`">{{ GRADE_WORD[w.grade] }}</span> {{ w.text }}</li></ul>
      </template>
      <p class="mt-3 text-xs text-muted">Keys: 1 to 9 pick a play, Enter goes on. Hands are dealt as often as each seat holds them at that decision. A play the chart makes at least 5% of the time with the hand counts as right.</p>
      <button v-if="tally.decisions" class="mt-2 underline text-xs" @click="reset">Start the count again</button>
    </aside>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import PlayingCard from "./PlayingCard.vue";
import { charts, chartName, type ChartFile } from "../../guided/preflopCharts";
import type { Preflop, PreNode } from "../../guided/api3";
import { actionColors } from "../../guided/coach";
import { addTo, grade, newTally, GRADES, GRADE_WORD, type Grade, type Graded } from "../../guided/practice";

const pick = ref(0);
const seat = ref<"both" | "Small blind" | "Big blind">("both");
const depth = ref<"all" | "first" | "later">("all");
const stopOn = ref<"wrong" | "always">("wrong");
const chart = ref<Preflop | null>(null);
const sameStack = (c: ChartFile) => charts.filter((x) => x.stack === c.stack).length > 1;
/** plays closer together than this cannot be told apart by the chart */
const noise = computed(() => Math.max(0.02, chart.value?.chart?.own_cost_bb ?? 0));
const cost = (bb: number) => `${bb < 0.995 ? bb.toFixed(2) : bb.toFixed(1)} bb`;

interface Q { node: PreNode; cls: number; name: string; cards: string; freqs: number[]; evs: number[]; best: number; again: boolean }
const q = ref<Q | null>(null);
const empty = ref(false);
const answer = ref<{ g: Graded; chosen: number } | null>(null);
const flash = ref<{ grade: Grade; text: string } | null>(null);
const tally = ref(newTally());
const bySpot = ref<Record<string, { n: number; wrong: number; loss: number }>>({});
const worst0 = ref<{ grade: Grade; text: string; loss: number }[]>([]);
const spots = computed(() => Object.entries(bySpot.value).map(([name, v]) => ({ name, ...v })).sort((a, b) => b.loss - a.loss || b.n - a.n));
const worst = computed(() => [...worst0.value].sort((a, b) => b.loss - a.loss).slice(0, 6));
const colors = computed(() => actionColors(q.value?.node.actions ?? []));

// hands answered wrong: they come back after a few hands, and are kept between visits
interface Miss { node: number; cls: number; due: number; streak: number }
const missed = ref<Miss[]>([]);
let asked = 0;
let lastAgain = false;
const key = () => { const c = charts[pick.value]; return c ? `pontiac-chartdrill-${c.stack}-${c.ante}-${c.rake ? 1 : 0}` : ""; };
const load = () => { try { const m = JSON.parse(localStorage.getItem(key()) || "[]") as Miss[]; missed.value = Array.isArray(m) ? m.map((x) => ({ ...x, due: 0 })) : []; } catch { missed.value = []; } };
const save = () => { try { localStorage.setItem(key(), JSON.stringify(missed.value)); } catch { /* not kept */ } };

const SUITS = "shdc";
function cardsOf(name: string): string {
  const s = [...SUITS].sort(() => Math.random() - 0.5);
  if (name.length === 2) return `${name[0]}${s[0]}${name[1]}${s[1]}`;
  return name[2] === "s" ? `${name[0]}${s[0]}${name[1]}${s[0]}` : `${name[0]}${s[0]}${name[1]}${s[1]}`;
}
const combos = (name: string) => (name.length === 2 ? 6 : name[2] === "s" ? 4 : 12);
function weighted<T>(items: T[], w: (x: T) => number): T | null {
  const total = items.reduce((s, x) => s + Math.max(0, w(x)), 0);
  if (!(total > 0)) return null;
  let r = Math.random() * total;
  for (const x of items) { r -= Math.max(0, w(x)); if (r < 0) return x; }
  return items[items.length - 1];
}
function make(node: PreNode, cls: number, again: boolean): Q | null {
  const c = chart.value; if (!c || !node.values) return null;
  const evs = node.values.map((v) => v[cls]); const freqs = node.strategy.map((v) => v[cls]);
  const best = evs.indexOf(Math.max(...evs));
  return { node, cls, name: c.classes[cls], cards: cardsOf(c.classes[cls]), freqs, evs, best, again };
}
function deal() {
  const c = chart.value; answer.value = null;
  if (!c) { q.value = null; return; }
  asked += 1;
  const fits = (n: PreNode) => (seat.value === "both" || n.player === seat.value) && !!n.values && n.reach >= 0.0005 && n.actions.length > 1
    && (depth.value === "all" || (depth.value === "first") === (n.path === "" || !n.path.includes(">") && n.player === "Big blind"));
  // at most every other hand is one that comes back, so new hands keep coming
  const due = lastAgain ? undefined : missed.value.find((m) => m.due <= asked && c.nodes[m.node] && fits(c.nodes[m.node]));
  lastAgain = !!due;
  if (due) { const x = make(c.nodes[due.node], due.cls, true); if (x) { q.value = x; return; } }
  const node = weighted(c.nodes.filter(fits), (n) => n.reach);
  if (!node) { q.value = null; empty.value = true; return; }
  empty.value = false;
  const cls = weighted(c.classes.map((_n, i) => i), (i) => node.range[i] * combos(c.classes[i]));
  q.value = cls === null ? null : make(node, cls, false);
}
function choose(i: number) {
  const x = q.value; if (!x || answer.value) return;
  const g = grade(x, i, 5, noise.value, cost, false);
  addTo(tally.value, g, x.node.player);
  const wrong = g.grade !== "best" && g.grade !== "good";
  const spot = `${x.node.player === "Small blind" ? "Button" : "Big blind"}: ${x.node.situation.replace(/^(Small blind \(button\)|Small blind|Big blind) /, "")}`;
  const s = (bySpot.value[spot] ??= { n: 0, wrong: 0, loss: 0 }); s.n += 1;
  const at = missed.value.findIndex((m) => m.node === x.node.id && m.cls === x.cls);
  if (wrong) {
    s.wrong += 1; s.loss += g.loss;
    worst0.value.push({ grade: g.grade, loss: g.loss, text: `${x.name}, ${spot}: ${x.node.actions[i]}, ${cost(g.loss)}` });
    const m = { node: x.node.id, cls: x.cls, due: asked + 4 + Math.floor(Math.random() * 4), streak: 0 };
    if (at >= 0) missed.value[at] = m; else missed.value.push(m);
  } else if (at >= 0) {
    // right twice in a row clears it; the second time comes later
    const m = missed.value[at];
    if (m.streak >= 1) missed.value.splice(at, 1); else missed.value[at] = { ...m, streak: 1, due: asked + 12 + Math.floor(Math.random() * 8) };
  }
  save();
  if (wrong || stopOn.value === "always") { answer.value = { g, chosen: i }; flash.value = null; }
  else { flash.value = { grade: g.grade, text: `${x.name}: ${x.node.actions[i]}. ${g.why}` }; deal(); }
}
function next() { flash.value = null; deal(); }
function reset() { tally.value = newTally(); bySpot.value = {}; worst0.value = []; }

async function open() {
  const c = charts[pick.value]; chart.value = null; q.value = null;
  if (!c) return;
  const got = await c.load();
  chart.value = got; load(); asked = 0; deal();
}
watch(pick, () => { reset(); void open(); });
watch([seat, depth], () => { flash.value = null; deal(); });

function onKey(ev: KeyboardEvent) {
  const root = document.querySelector("[data-chartdrill]") as HTMLElement | null;
  if (!root || root.offsetParent === null || ev.ctrlKey || ev.metaKey || ev.altKey) return;
  const t = ev.target as HTMLElement | null;
  if (t && (t.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName))) return;
  if (ev.key === "Enter" || ev.key === " ") { if (answer.value) { ev.preventDefault(); next(); } return; }
  const n = Number(ev.key);
  if (n >= 1 && n <= 9 && q.value && !answer.value && n <= q.value.node.actions.length) { ev.preventDefault(); choose(n - 1); }
}
onMounted(() => { window.addEventListener("keydown", onKey); void open(); });
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));
</script>

<style scoped>
.pill { @apply px-3 py-1.5 rounded-full border border-rule bg-surface text-sm font-bold hover:border-felt transition-colors; }
.pill-on { @apply border-felt bg-felt text-white; }
.cd-input { @apply rounded-md border border-rule bg-surface px-1.5 py-0.5 text-sm font-bold; }
.cd-btn { @apply px-3 py-1 rounded-md border border-rule bg-surface text-sm font-bold hover:border-felt; }
.cd-go { @apply bg-felt text-white border-felt; }
.cd-stage { background: radial-gradient(ellipse 70% 60% at 50% 45%, rgb(var(--felt) / 0.10), transparent 75%); }
.cd-table { @apply relative w-full max-w-[42rem] flex flex-col items-center; }
.cd-row { @apply relative z-10 flex items-end justify-center gap-2.5; }
.cd-top { margin-bottom: -1.9rem; }
.cd-bottom { margin-top: -2.6rem; }
.cd-plate { @apply rounded-xl border border-rule px-3.5 py-1.5 bg-surface flex flex-col text-sm leading-tight min-w-[9.5rem] text-center shadow-md; }
.cd-plate-on { @apply border-felt; box-shadow: 0 0 0 2px rgb(var(--felt)), 0 0 18px rgb(var(--felt) / 0.55); }
.cd-felt { @apply w-full rounded-[999px] px-8 pt-14 pb-16 text-center; border: 10px solid #2b1d12;
  background: radial-gradient(ellipse at 50% 40%, #2f8a5e 0%, #206644 55%, #154a31 100%);
  box-shadow: inset 0 0 0 3px rgba(0, 0, 0, 0.35), inset 0 0 40px rgba(0, 0, 0, 0.45), 0 10px 28px rgba(0, 0, 0, 0.45), 0 0 0 2px #4a3523; }
.cd-dock { @apply border-t border-rule px-4 py-3 max-h-[50%] overflow-y-auto; background: rgb(var(--paper) / 0.5); }
.cd-act { @apply relative flex flex-col items-center justify-center min-w-[9.5rem] min-h-[4rem] rounded-xl border-2 bg-surface px-5 py-2 transition-transform; border-color: var(--act); box-shadow: inset 0 -4px 0 var(--act), 0 2px 6px rgba(0, 0, 0, 0.25); }
.cd-act:hover { transform: translateY(-2px); box-shadow: inset 0 -4px 0 var(--act), 0 6px 14px rgba(0, 0, 0, 0.35); }
.cd-act .cd-key { @apply absolute top-1.5 left-1.5; }
.cd-key { @apply inline-block text-[10px] leading-none font-bold text-muted border border-rule rounded px-1 py-0.5; }
.cd-go .cd-key { @apply text-white border-white/60; }
.cd-answer { @apply rounded-lg border-2 px-3 py-2 bg-surface; }
.cd-badge { @apply inline-block rounded px-1.5 py-0.5 text-xs font-bold text-white; }
.b-best { background: #1b7f4f; } .b-good { background: #4f9f7a; } .b-slip { background: #b7791f; } .b-mistake { background: #c2410c; } .b-blunder { background: #991b1b; }
.g-best, .g-good { border-color: #1b7f4f; } .g-slip { border-color: #b7791f; } .g-mistake { border-color: #c2410c; } .g-blunder { border-color: #991b1b; }
</style>
