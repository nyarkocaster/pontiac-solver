<template>
  <div class="fixed inset-0 z-50 flex items-center justify-center bg-ink/40 p-4" @click.self="$emit('close')" @keydown.esc="$emit('close')">
    <div ref="box" class="bg-surface text-ink rounded-xl border border-rule shadow-2xl p-4 w-[640px] max-w-full max-h-full overflow-y-auto" role="dialog" aria-modal="true" :aria-label="`Range for ${name}`" tabindex="-1">
      <div class="flex items-baseline justify-between gap-3">
        <h2 class="font-display font-extrabold text-lg">{{ name }}'s range</h2>
        <span class="text-sm tabular-nums"><b>{{ pct.toFixed(1) }}%</b> of hands · {{ Math.round(pct * 13.26) }} of 1,326</span>
      </div>
      <div class="flex flex-wrap items-center gap-2 mt-2 text-sm">
        <span class="font-bold">Paint with</span>
        <div class="seg" role="group" aria-label="How much of each hand the brush puts in">
          <button v-for="b in BRUSHES" :key="b" :class="brush === b ? 'seg-on' : ''" @click="brush = b">{{ b === 0 ? "Erase" : b + "%" }}</button>
        </div>
        <button class="btn-quiet ml-auto" :disabled="!undo.length" @click="undoLast">Undo</button>
        <button class="btn-quiet" @click="clearAll">Clear</button>
      </div>
      <div class="grid gap-px bg-rule p-px rounded mt-3 select-none touch-none" style="grid-template-columns: repeat(13, minmax(0, 1fr))" @mouseleave="painting = false">
        <button
          v-for="(h, i) in HANDS" :key="h" type="button" class="cell" :class="i % 14 === 0 ? 'cell-pair' : ''"
          :style="cellStyle(i)" :title="`${h}: ${w[i] > 0 ? Math.round(w[i] * 100) + '% in' : 'not in the range'}`"
          :aria-label="`${h}, ${w[i] > 0 ? Math.round(w[i] * 100) + ' percent in' : 'out'}`" :aria-pressed="w[i] > 0"
          @mousedown.prevent="begin(i)" @mouseenter="painting && put(i)" @keydown.enter.prevent="tap(i)" @keydown.space.prevent="tap(i)"
        >{{ h }}</button>
      </div>
      <p v-if="!store.proMode" class="hint mt-2">Click a hand to put it in or take it out; hold the button and drag to paint several. Clicking a hand that already has the brush's amount takes it out. Suited hands are above the diagonal, offsuit below, pairs on it.</p>
      <p v-if="extras" class="hint fact mt-1">{{ extras }} exact-card entr{{ extras === 1 ? "y" : "ies" }} in this range (like “AhKh”) stay as written; edit those in the text box.</p>
      <div class="flex justify-end mt-3"><button class="btn-solve !w-auto px-6 !py-2 !text-base" @click="$emit('close')">Done</button></div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { formatRange, parseRange, rangePercent } from "../../guided/rangeTools";
import { useStore } from "../../store";

const props = defineProps<{ modelValue: string; name: string }>();
const emit = defineEmits<{ (e: "update:modelValue", v: string): void; (e: "close"): void }>();
const store = useStore();

const R = "AKQJT98765432";
const HANDS: string[] = [];
for (let r = 0; r < 13; r++) for (let c = 0; c < 13; c++) HANDS.push(r === c ? R[r] + R[c] : c > r ? R[r] + R[c] + "s" : R[c] + R[r] + "o");
const BRUSHES = [100, 75, 50, 25, 0];
const brush = ref(100);

const w = ref<number[]>(Array(169).fill(0));
let extraList: string[] = [];
const extras = ref(0);
let mine = "";
function read(text: string) {
  const p = parseRange(text);
  w.value = HANDS.map((h) => p.weights.get(h) ?? 0);
  extraList = p.extras; extras.value = p.extras.length;
}
read(props.modelValue);
watch(() => props.modelValue, (v) => { if (v !== mine) read(v); });
const pct = computed(() => rangePercent({ weights: new Map(HANDS.map((h, i) => [h, w.value[i]])), extras: extraList }));
function write() {
  const weights = new Map<string, number>();
  HANDS.forEach((h, i) => { if (w.value[i] > 0) weights.set(h, w.value[i]); });
  mine = formatRange({ weights, extras: extraList });
  emit("update:modelValue", mine);
}

// one press decides what the whole drag does: put the brush's amount in, or take hands out
const painting = ref(false);
let target = 1;
const undo = ref<number[][]>([]);
function begin(i: number) {
  undo.value = [...undo.value.slice(-30), [...w.value]];
  const b = brush.value / 100;
  target = b > 0 && Math.abs(w.value[i] - b) < 0.005 ? 0 : b;
  painting.value = true;
  put(i);
}
function put(i: number) { if (w.value[i] === target) return; w.value[i] = target; write(); }
function tap(i: number) { begin(i); painting.value = false; }
const stop = () => { painting.value = false; };
function undoLast() { const last = undo.value.pop(); if (last) { w.value = last; write(); } }
function clearAll() { undo.value = [...undo.value.slice(-30), [...w.value]]; w.value = Array(169).fill(0); write(); }

const cellStyle = (i: number) => {
  const x = w.value[i];
  return x > 0 ? { background: `rgb(var(--felt) / ${0.28 + 0.72 * x})`, color: x >= 0.5 ? "rgb(var(--on-felt))" : "" } : {};
};
const box = ref<HTMLElement | null>(null);
onMounted(() => { window.addEventListener("mouseup", stop); nextTick(() => box.value?.focus()); });
onBeforeUnmount(() => window.removeEventListener("mouseup", stop));
</script>

<style scoped>
.cell { @apply aspect-square flex items-center justify-center bg-surface text-[11px] font-bold leading-none cursor-pointer hover:outline hover:outline-2 hover:outline-felt hover:z-10; }
.cell-pair { @apply bg-paper; }
.seg { @apply inline-flex rounded-lg border border-rule overflow-hidden; }
.seg > button { @apply px-2.5 py-1 text-sm font-bold bg-surface hover:bg-paper; }
.seg > .seg-on { @apply bg-felt text-onfelt hover:bg-felt; }
.btn-quiet { @apply px-3 py-1 rounded-lg border border-rule bg-surface text-sm font-bold hover:border-felt disabled:opacity-50; }
.btn-solve { @apply rounded-lg bg-felt text-onfelt font-bold hover:opacity-90; }
.hint { @apply text-sm text-muted; }
button:focus-visible { @apply outline-none ring-2 ring-felt ring-offset-1; }
</style>
