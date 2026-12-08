<template>
  <div class="h-full overflow-hidden bg-paper text-ink font-body">
    <div class="h-full mx-auto px-6 pt-4 pb-3 flex flex-col max-w-[1560px]">
     <div class="shrink-0 flex items-center justify-between gap-4 flex-wrap">
      <h1 class="font-display font-extrabold text-2xl leading-tight tracking-tight">{{ mode === "equity" ? "Range against range" : mode === "charts" ? "Practice the preflop charts" : "Push or fold" }}</h1>
      <div class="flex gap-1.5" role="tablist">
        <button class="pill" :class="mode === 'hu' ? 'pill-on' : ''" role="tab" :aria-selected="mode === 'hu'" @click="mode = 'hu'">Heads-up, push or fold</button>
        <button class="pill" :class="mode === 'three' ? 'pill-on' : ''" role="tab" :aria-selected="mode === 'three'" @click="mode = 'three'">3-handed, with prize money</button>
        <button class="pill" :class="mode === 'equity' ? 'pill-on' : ''" role="tab" :aria-selected="mode === 'equity'" @click="mode = 'equity'">Range against range</button>
        <button class="pill" :class="mode === 'charts' ? 'pill-on' : ''" role="tab" :aria-selected="mode === 'charts'" @click="mode = 'charts'">Practice the preflop charts</button>
      </div>
     </div>
     <div class="flex-1 min-h-0 mt-2">
      <EquityPage v-if="mode === 'equity'" />
      <ChartDrill v-else-if="mode === 'charts'" />
      <PushFoldThree v-else-if="mode === 'three'" />
      <div v-else class="tools-two">
      <div class="tools-side">
      <p class="explain text-muted text-sm">
        For short stacks heads-up: the small blind (the button) either moves all-in or folds, and the big blind calls
        or folds. These are the ranges where neither player can do better by changing their own.
      </p>

      <div class="panel mt-3">
        <div class="grid grid-cols-2 gap-3">
          <label class="field"><span>Shorter stack</span><input v-model.number="stack" type="number" min="0" step="any" class="input w-full" /></label>
          <label class="field"><span>Big blind</span><input v-model.number="bb" type="number" min="0" step="any" class="input w-full" /></label>
          <label class="field"><span>Small blind</span><input v-model.number="sb" type="number" min="0" step="any" class="input w-full" /></label>
          <label class="field"><span>Ante, each</span><input v-model.number="ante" type="number" min="0" step="any" class="input w-full" /></label>
        </div>
        <div class="flex flex-wrap gap-1.5 mt-3" role="group" aria-label="Set the stack in big blinds">
          <button v-for="n in [5, 8, 10, 12, 15, 20]" :key="n" class="pill !px-2.5" :class="Math.abs(stackBb - n) < 0.005 ? 'pill-on' : ''" @click="setBb(n)">{{ n }} bb</button>
        </div>
        <div class="flex items-baseline justify-between mt-3 border-t border-rule pt-2">
          <span class="text-xs text-muted">Stack in big blinds</span>
          <span class="font-display font-extrabold text-2xl tabular-nums">{{ isFinite(stackBb) ? stackBb.toFixed(1) : "…" }}</span>
        </div>
      </div>
      <p class="hint mt-2">
        Use chips or big blinds, as long as all four boxes use the same unit. The stack is the smaller of the two
        stacks, counted before the blinds go in. Heads-up a sit-and-go pays the winner only, so no prize adjustment is needed.
      </p>
      <p v-if="error" class="mt-3 text-sm font-bold text-danger" role="alert">{{ error }}</p>
      <div v-if="res" class="panel mt-3 text-sm">
        <h3 class="font-bold">What this means</h3>
        <ul class="mt-2 space-y-1.5">
          <li v-for="(t, i) in meaning" :key="i" class="flex gap-2"><span class="text-felt font-bold">•</span><span>{{ t }}</span></li>
        </ul>
      </div>
      </div>

      <div class="tools-main">
      <div v-if="res" class="grid grid-cols-2 gap-5">
        <div v-for="side in sides" :key="side.id" class="panel">
          <div class="flex items-baseline justify-between">
            <h2 class="font-display font-extrabold text-lg">{{ side.title }}</h2>
            <span class="font-display font-extrabold text-xl tabular-nums">{{ (side.pct * 100).toFixed(1) }}%</span>
          </div>
          <p class="hint">{{ side.help }}</p>
          <div class="grid gap-[2px] mt-3 mx-auto select-none" style="grid-template-columns: repeat(13, minmax(0, 1fr)); max-width: max(300px, calc(100vh - 20rem))">
            <div
              v-for="(f, i) in side.freqs"
              :key="i"
              class="relative aspect-square rounded-[3px] overflow-hidden cursor-pointer border"
              :class="picked && picked.side === side.id && picked.i === i ? 'border-ink ring-2 ring-ink z-10' : 'border-transparent'"
              :title="`${res.classes[i]}: ${side.verb} ${Math.round(f * 100)}%`"
              @click="picked = picked && picked.side === side.id && picked.i === i ? null : { side: side.id, i }"
            >
              <div class="absolute inset-0 bg-surface"></div>
              <div class="absolute inset-y-0 left-0" :style="{ width: f * 100 + '%', background: side.color }"></div>
              <div class="absolute inset-0 flex items-center justify-center text-[10px] font-bold font-display" :class="f > 0.5 ? 'text-white' : 'text-muted'">{{ res.classes[i] }}</div>
            </div>
          </div>
          <p class="mt-3 text-sm min-h-[2.5rem]">
            <template v-if="picked && picked.side === side.id">
              <b>{{ res.classes[picked.i] }}</b>: {{ side.verb }} {{ Math.round(side.freqs[picked.i] * 100) }}% of the time.
              {{ side.edgeWord }} {{ side.edges[picked.i] >= 0 ? "gains" : "loses" }} {{ Math.abs(side.edges[picked.i]).toFixed(2) }} big blinds compared with folding{{ Math.abs(side.edges[picked.i]) < 0.03 ? ", so it is a close decision" : "" }}.
            </template>
            <span v-else class="text-muted">Click a hand to see how close the decision is.</span>
          </p>
          <details class="mt-1 text-sm">
            <summary class="cursor-pointer font-bold text-felt">Range as text</summary>
            <textarea readonly rows="4" class="input w-full mt-2 text-xs font-body" :value="side.text" @focus="($event.target as HTMLTextAreaElement).select()"></textarea>
          </details>
        </div>
      </div>

      </div>
      </div>
     </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { pushfoldSolve, type PushFold } from "../../guided/api3";
import PushFoldThree from "./PushFoldThree.vue";
import EquityPage from "./EquityPage.vue";
import ChartDrill from "./ChartDrill.vue";

const mode = ref<"hu" | "three" | "equity" | "charts">("hu");

const stack = ref(10);
const bb = ref(1);
const sb = ref(0.5);
const ante = ref(0);
const res = ref<PushFold | null>(null);
const error = ref("");
const picked = ref<{ side: string; i: number } | null>(null);
const stackBb = computed(() => stack.value / bb.value);
function setBb(n: number) { stack.value = Math.round(n * bb.value * 1000) / 1000; }

const text = (r: PushFold, f: number[]) => r.classes.map((c, i) => (f[i] >= 1 ? c : f[i] > 0 ? `${c}:${f[i]}` : "")).filter(Boolean).join(",");
const sides = computed(() => {
  const r = res.value; if (!r) return [];
  return [
    { id: "jam", title: "Small blind moves all-in with", help: "Everything else folds.", verb: "jams", edgeWord: "Jamming", pct: r.jam_pct, freqs: r.jam, edges: r.jam_edge_bb, color: "rgb(var(--felt))", text: text(r, r.jam) },
    { id: "call", title: "Big blind calls the all-in with", help: "Everything else folds.", verb: "calls", edgeWord: "Calling", pct: r.call_pct, freqs: r.call, edges: r.call_edge_bb, color: "#2F5FB3", text: text(r, r.call) },
  ];
});

const meaning = computed(() => {
  const r = res.value; if (!r) return [];
  return [
    `On average the small blind ${r.ev_small_blind_bb >= 0 ? "wins" : "loses"} ${Math.abs(r.ev_small_blind_bb).toFixed(3)} big blinds per hand playing this way${r.ev_small_blind_bb < -0.02 ? ". When that loss grows, push-or-fold is leaving money behind and smaller raises or limps start to do better; that usually begins somewhere past 10 to 13 big blinds" : ""}.`,
    "Partly filled squares are mixed: the hand is almost break-even, so either choice is fine.",
    "These ranges assume the other player also plays this way. Against someone who calls too tight, jam wider; against someone who calls too loose, jam tighter and stick to hands that do well when called.",
    "Limping and small raises are not part of this calculation.",
  ];
});

let timer: number | undefined; let token = 0;
async function run() {
  const t = ++token;
  if (!(bb.value > 0) || !(stack.value > 0) || !(sb.value > 0)) { error.value = "Enter a stack, a big blind and a small blind above zero."; return; }
  try {
    const r = await pushfoldSolve(stackBb.value, sb.value / bb.value, (ante.value || 0) / bb.value);
    if (t === token) { res.value = r; error.value = ""; }
  } catch (e) { if (t === token) error.value = String((e as Error).message ?? e); }
}
watch([stack, bb, sb, ante], () => { window.clearTimeout(timer); timer = window.setTimeout(run, 200); });
onMounted(run);
</script>

<style scoped>
.pill { @apply px-3 py-1.5 rounded-full border border-rule bg-surface text-sm hover:border-felt transition-colors; }
.pill-on { @apply border-felt bg-felt text-white hover:border-felt; }
.field { @apply flex flex-col text-sm gap-1 font-bold; }
.input { @apply rounded-md border-rule text-sm font-normal focus:border-felt focus:ring-felt; }
.hint { @apply text-sm text-muted; }
.panel { @apply bg-surface rounded-xl border border-rule p-4; }
button:focus-visible, input:focus-visible, textarea:focus-visible, summary:focus-visible { @apply outline-none ring-2 ring-felt ring-offset-1; }
</style>
