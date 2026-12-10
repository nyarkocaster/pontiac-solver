<template>
  <!-- Range against range on a board: who is ahead, by how much, and with what. No solving. -->
  <div class="h-full flex flex-col">
    <p class="explain text-muted text-sm max-w-[110ch] shrink-0">Two ranges and a board of three to five cards. Each side's chance to win at showdown is counted over every card still to come, with ties as half. Nothing is solved here: it is the plain count, shown at once.</p>
    <div class="grid gap-4 mt-2 flex-1 min-h-0 grid-cols-[minmax(0,1fr)_minmax(0,1fr)_minmax(320px,0.9fr)]">
      <section v-for="(s, i) in sides" :key="i" class="panel min-h-0 overflow-y-auto">
        <div class="flex items-baseline justify-between gap-2">
          <input v-model="s.name" class="input !py-1 font-bold w-40" :aria-label="`Name of player ${i + 1}`" />
          <div v-if="out" class="text-right"><span class="font-display font-extrabold text-2xl tabular-nums">{{ (out[i].equity * 100).toFixed(1) }}%</span><div class="text-[11px] text-muted tabular-nums">{{ Math.round(out[i].combos) }} hands · {{ rangePercent(parseRange(s.range)).toFixed(1) }}% of all</div></div>
        </div>
        <div class="flex gap-3 mt-2">
          <button type="button" class="shrink-0 rounded p-0.5 hover:ring-2 hover:ring-felt" :title="`Edit ${s.name}'s range on a grid`" :aria-label="`Edit ${s.name}'s range on a grid`" @click="paint = i">
            <span class="grid gap-px w-[104px] h-[104px]" style="grid-template-columns: repeat(13, 1fr)" aria-hidden="true">
              <span v-for="(w, k) in mini(s.range)" :key="k" :style="{ background: w > 0 ? `rgb(var(--felt) / ${0.3 + 0.7 * w})` : 'rgb(var(--rule) / 0.55)' }"></span>
            </span>
            <span class="block text-[11px] font-bold text-accent mt-0.5">Edit on the grid</span>
          </button>
          <div class="min-w-0 flex-1">
            <textarea v-model="s.range" rows="4" class="input w-full text-[11px] leading-snug font-body" :aria-label="`${s.name}'s range`" placeholder="TT+, AJs+, KQo"></textarea>
            <select class="input w-full !py-1 text-xs mt-1" :aria-label="`Load a range for ${s.name}`" @change="load(i, $event)">
              <option value="">Load a range…</option>
              <optgroup v-if="user.ranges.length" label="Your saved ranges"><option v-for="r in user.ranges" :key="r.name" :value="'mine:' + r.name">{{ r.name }}</option></optgroup>
              <optgroup label="Built in"><option v-for="(r, k) in RANGES" :key="k" :value="k">{{ r.label }}</option></optgroup>
            </select>
          </div>
        </div>
        <template v-if="out">
          <div v-if="!tall" class="seg mt-3" role="group" :aria-label="`What to show for ${s.name}`">
            <button :class="show === 'kinds' ? 'seg-on' : ''" @click="show = 'kinds'">By kind of hand</button>
            <button :class="show === 'hands' ? 'seg-on' : ''" @click="show = 'hands'">Hand by hand</button>
          </div>
          <h3 v-show="tall || show === 'kinds'" class="font-bold text-sm mt-3">What {{ s.name }} holds, and how each kind does</h3>
          <table v-show="tall || show === 'kinds'" class="w-full text-sm mt-1 tabular-nums">
            <thead><tr class="text-left text-xs text-muted"><th class="font-normal py-0.5">Kind of hand</th><th class="font-normal text-right">Share of range</th><th class="font-normal text-right">Wins</th></tr></thead>
            <tbody>
              <tr v-for="r in kinds[i].made" :key="r.name" class="border-t border-rule"><td class="py-0.5">{{ r.name }}</td><td class="text-right">{{ share(r.share) }}</td><td class="text-right font-bold">{{ Math.round(r.equity * 100) }}%</td></tr>
              <tr v-if="kinds[i].draws.length" class="border-t border-rule"><td colspan="3" class="pt-1.5 text-xs text-muted">Draws (a hand can also be counted above)</td></tr>
              <tr v-for="r in kinds[i].draws" :key="r.name" class="border-t border-rule"><td class="py-0.5">{{ r.name }}</td><td class="text-right">{{ share(r.share) }}</td><td class="text-right font-bold">{{ Math.round(r.equity * 100) }}%</td></tr>
            </tbody>
          </table>
          <h3 v-show="tall || show === 'hands'" class="font-bold text-sm mt-3">Chance to win, hand by hand</h3>
          <div v-show="tall || show === 'hands'" class="grid gap-px mt-1 mx-auto select-none" :style="{ gridTemplateColumns: 'repeat(13, minmax(0, 1fr))', maxWidth: tall ? '430px' : 'max(260px, min(430px, calc(100vh - 27rem)))' }">
            <div v-for="(c, k) in cells[i]" :key="k" class="aspect-square flex flex-col items-center justify-center text-[9px] leading-none font-bold" :style="c.w > 0 ? { background: `rgb(var(--felt) / ${0.12 + 0.88 * c.eq})`, color: c.eq > 0.45 ? '#fff' : '' } : { background: 'rgb(var(--rule) / 0.4)', color: 'rgb(var(--muted))' }" :title="c.w > 0 ? `${HAND[k]}: wins ${Math.round(c.eq * 100)}%` : `${HAND[k]}: not in the range`">
              <span>{{ HAND[k] }}</span><span v-if="c.w > 0" class="font-normal mt-px">{{ Math.round(c.eq * 100) }}</span>
            </div>
          </div>
        </template>
      </section>

      <section class="panel min-h-0 overflow-y-auto">
        <div class="flex items-baseline justify-between gap-2">
          <h2 class="font-bold">The board</h2>
          <button class="text-xs underline text-muted" @click="board = []">Clear</button>
        </div>
        <div class="grid gap-[3px] mt-2" style="grid-template-columns: repeat(13, minmax(0, 1fr))" role="group" aria-label="Board cards">
          <template v-for="su in [3, 2, 1, 0]" :key="su">
            <button v-for="r in RANKS_DESC" :key="r * 4 + su" class="deck-btn" :class="[SUIT_COLOR[SUIT_CHARS[su]], board.includes(r * 4 + su) ? 'deck-on' : '']" :disabled="!board.includes(r * 4 + su) && board.length >= 5" @click="toggle(r * 4 + su)">{{ RANK_CHARS[r] }}{{ SUIT_SYMBOL[SUIT_CHARS[su]] }}</button>
          </template>
        </div>
        <p class="text-sm mt-2" :class="error ? 'text-danger font-bold' : 'text-muted'" role="status">{{ error || status }}</p>
        <template v-if="out">
          <h3 class="font-bold text-sm mt-3">Who has the stronger range</h3>
          <EquityGraph class="mt-1" :curves="[out[0].curve, out[1].curve]" :names="[sides[0].name, sides[1].name]" />
        </template>
      </section>
    </div>
    <RangePaint v-if="paint >= 0" v-model="sides[paint].range" :name="sides[paint].name" @close="paint = -1" />
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import RangePaint from "./RangePaint.vue";
import EquityGraph from "./EquityGraph.vue";
import { equityCount, type EquitySide } from "../../guided/api";
import { RANGES, RANK_CHARS, SUIT_CHARS, SUIT_COLOR, SUIT_SYMBOL, cardStr } from "../../guided/data";
import { parseRange, rangePercent } from "../../guided/rangeTools";
import { classify, MADE, DRAWS } from "../../guided/handClass";
import { user } from "../../guided/userData";

const RANKS_DESC = [12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
const R = "AKQJT98765432";
const HAND: string[] = [];
for (let r = 0; r < 13; r++) for (let c = 0; c < 13; c++) HAND.push(r === c ? R[r] + R[c] : c > r ? R[r] + R[c] + "s" : R[c] + R[r] + "o");

// a window too short for both the table of kinds and the hand-by-hand chart shows one at a time
const tall = ref(window.innerHeight >= 1000);
const onResize = () => { tall.value = window.innerHeight >= 1000; };
onMounted(() => window.addEventListener("resize", onResize));
onBeforeUnmount(() => window.removeEventListener("resize", onResize));
const show = ref<"kinds" | "hands">("kinds");

const sides = reactive([
  { name: "Player 1", range: RANGES.hero_open_BTN.range },
  { name: "Player 2", range: RANGES.hero_bbflat_BTN.range },
]);
const board = ref<number[]>([47, 22, 1]);
const paint = ref(-1);
const toggle = (c: number) => { const i = board.value.indexOf(c); if (i >= 0) board.value.splice(i, 1); else if (board.value.length < 5) board.value.push(c); };
const mini = (range: string) => { const w = parseRange(range).weights; return HAND.map((h) => w.get(h) ?? 0); };
function load(i: number, ev: Event) {
  const k = (ev.target as HTMLSelectElement).value;
  const mine = k.startsWith("mine:") ? user.ranges.find((r) => r.name === k.slice(5)) : undefined;
  if (mine) sides[i].range = mine.range; else if (k && RANGES[k]) sides[i].range = RANGES[k].range;
  (ev.target as HTMLSelectElement).value = "";
}

const out = ref<[EquitySide, EquitySide] | null>(null);
const error = ref(""); const busy = ref(false);
const status = computed(() => (board.value.length < 3 ? "Pick at least the three flop cards." : busy.value ? "Counting…" : out.value ? `${["Flop", "Turn", "River"][board.value.length - 3]}: every ${board.value.length === 5 ? "hand against every hand" : "later card counted"}.` : ""));
let token = 0; let timer: number | undefined;
watch(() => [sides[0].range, sides[1].range, board.value.join()], () => {
  window.clearTimeout(timer); const mine = ++token; error.value = "";
  if (board.value.length < 3 || !sides[0].range.trim() || !sides[1].range.trim()) { out.value = null; return; }
  busy.value = true;
  timer = window.setTimeout(async () => {
    try { const r = await equityCount(sides[0].range, sides[1].range, board.value.map(cardStr).join("")); if (mine === token) out.value = r; }
    catch (e) { if (mine === token) { out.value = null; error.value = String((e as Error).message ?? e).replace(/^"|"$/g, ""); } }
    finally { if (mine === token) busy.value = false; }
  }, 250);
}, { immediate: true });

const boardCards = computed(() => board.value.map(cardStr));
interface Row { name: string; share: number; equity: number }
const kinds = computed(() => (out.value ?? []).map((s) => {
  const acc = new Map<string, { w: number; e: number }>(); let total = 0;
  const add = (n: string, w: number, e: number) => { const g = acc.get(n) ?? { w: 0, e: 0 }; g.w += w; g.e += w * e; acc.set(n, g); };
  for (const c of s.hands) { total += c.weight; const k = classify(c.hand, boardCards.value); add(k.made, c.weight, c.equity); k.draws.forEach((d) => add(d, c.weight, c.equity)); }
  const row = (n: string): Row | null => { const g = acc.get(n); return g && total > 0 && g.w / total >= 0.0005 ? { name: n, share: g.w / total, equity: g.e / g.w } : null; };
  return { made: MADE.map(row).filter((r): r is Row => !!r), draws: DRAWS.map(row).filter((r): r is Row => !!r) };
}));
const cells = computed(() => (out.value ?? []).map((s) => {
  const acc = Array.from({ length: 169 }, () => ({ w: 0, eq: 0 }));
  for (const c of s.hands) { acc[c.cell].w += c.weight; acc[c.cell].eq += c.weight * c.equity; }
  return acc.map((a) => ({ w: a.w, eq: a.w > 0 ? a.eq / a.w : 0 }));
}));
const share = (v: number) => (v < 0.01 ? "<1%" : Math.round(v * 100) + "%");
</script>

<style scoped>
.seg { @apply inline-flex rounded-lg border border-ink overflow-hidden; }
.seg button { @apply px-2.5 py-1 text-xs font-bold bg-surface; }
.seg .seg-on { @apply bg-felt text-onfelt; }
.panel { @apply bg-surface rounded-xl border border-rule p-4; }
.input { @apply rounded-md border-rule text-sm font-normal focus:border-felt focus:ring-felt; }
.deck-btn { @apply h-8 rounded border border-rule bg-surface text-xs font-bold font-display hover:border-felt disabled:opacity-30 disabled:hover:border-rule; }
button:focus-visible, input:focus-visible, select:focus-visible, textarea:focus-visible { @apply outline-none ring-2 ring-felt ring-offset-1; }
</style>
