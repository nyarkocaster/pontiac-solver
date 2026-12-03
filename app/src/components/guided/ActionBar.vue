<template>
  <nav class="action-bar" aria-label="Hand so far">
    <div ref="strip" class="flex items-stretch gap-1.5 overflow-x-auto pb-1">
      <div v-if="board && board.length" class="board" :aria-label="'Board: ' + board.join(' ')">
        <span class="tile-top">Board</span>
        <span class="flex gap-1">
          <span v-for="c in board" :key="c" class="bcard" :class="SUIT_COLOR[c[1]]">{{ c[0] === "T" ? "10" : c[0] }}<span class="text-[0.8em]">{{ SUIT_SYMBOL[c[1]] }}</span></span>
          <span v-for="k in Math.max(0, 5 - board.length)" :key="'e' + k" class="bcard bcard-empty" aria-hidden="true"></span>
        </span>
      </div>
      <!-- the play before the flop, folded into one tile the same way -->
      <div v-if="pre" class="tile tile-fold cursor-default hover:!border-rule" :title="'Before the flop: ' + pre">
        <span class="tile-top">Before the flop</span>
        <span class="tile-main max-w-[16rem] truncate">{{ preShort }}</span>
      </div>
      <span v-if="pre" class="shrink-0 self-center text-muted" aria-hidden="true">›</span>
      <button class="tile" :class="steps.length === 0 ? 'tile-here' : ''" title="Back to the start" @click="$emit('goto', 0)">
        <span class="tile-top">Start</span>
        <span class="tile-main">{{ start }}</span>
      </button>
      <template v-for="g in groups" :key="g.key">
        <!-- a finished street, folded into one tile: click to open it out again -->
        <template v-if="g.folded">
          <span class="shrink-0 self-center text-muted" aria-hidden="true">›</span>
          <button class="tile tile-fold" :title="`${g.name}: ${g.full}. Click to show each step.`" :aria-expanded="false" @click="toggle(g.key)">
            <span class="tile-top">{{ g.name }} <span aria-hidden="true">▸</span></span>
            <span class="tile-main"><template v-for="(s, k) in g.steps" :key="k"><span v-if="k" class="text-muted font-normal"> · </span><span class="dot mr-1" :style="{ background: s.step.color || '#98A2B3' }"></span>{{ s.step.text.replace(/ \(\d+% pot\)/, "") }}</template></span>
          </button>
        </template>
        <template v-else>
          <button v-if="g.canFold" class="fold-btn" :title="`Fold the ${g.name.toLowerCase()} into one tile`" :aria-expanded="true" @click="toggle(g.key)"><span aria-hidden="true">◂</span><span class="sr-only">Fold the {{ g.name }}</span></button>
          <template v-for="{ step: s, i } in g.steps" :key="i">
            <span class="shrink-0 self-center text-muted" aria-hidden="true">›</span>
            <button class="tile" :title="`Back to ${s.who}'s decision here (${s.text.toLowerCase()} was chosen)`" @click="$emit('goto', i)">
              <span class="tile-top"><span class="dot" :style="{ background: s.color || '#98A2B3' }"></span>{{ s.who }}</span>
              <span class="tile-main">{{ s.text }}</span>
            </button>
          </template>
        </template>
        <template v-if="g.card">
          <span class="shrink-0 self-center text-muted" aria-hidden="true">›</span>
          <button class="tile tile-card" :title="`Back to the ${g.card.step.who.toLowerCase()} card, to pick a different one`" @click="$emit('goto', g.card.i)">
            <span class="tile-top">{{ g.card.step.who }}</span>
            <span class="tile-main" :class="SUIT_COLOR[g.card.step.card![1]]">{{ g.card.step.card![0] === "T" ? "10" : g.card.step.card![0] }}{{ SUIT_SYMBOL[g.card.step.card![1]] }}</span>
          </button>
        </template>
      </template>
      <span class="shrink-0 self-center text-muted" aria-hidden="true">›</span>
      <div class="tile tile-now" aria-current="step">
        <span class="tile-top">Now</span>
        <span class="tile-main">{{ now }}</span>
        <span v-if="pot" class="tile-sub">Pot {{ pot }}</span>
      </div>
      <button v-if="steps.length" class="shrink-0 self-center ml-2 text-sm text-felt underline font-bold whitespace-nowrap" @click="$emit('goto', steps.length - 1)">Back one step</button>
      <slot />
    </div>
  </nav>
</template>

<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { SUIT_COLOR, SUIT_SYMBOL } from "../../guided/data";
export interface Step { who: string; text: string; card?: string; color?: string }
const props = withDefaults(defineProps<{ start: string; steps: Step[]; now: string; pot?: string; board?: string[]; /** fold each finished street into one tile (it opens again on a click) */ condense?: boolean; /** the play before the flop in words, shown as one folded tile */ pre?: string }>(), { pot: undefined, board: undefined, condense: true, pre: undefined });
// "Button raises to 2 bb. Big blind calls." -> "Button 2 bb · Big blind calls"
const preShort = computed(() => (props.pre ?? "").split(/\.\s*/).filter(Boolean).map((x) => x.replace(/ (re-)?raises to /i, " ").replace(/ limps$/i, " limps")).join(" · "));
// The line, street by street. A street that is over (its next card has been dealt) is shown as one tile, so a long
// hand fits a narrow window; the street being played is always shown step by step.
interface At { step: Step; i: number }
const opened = ref<Set<string>>(new Set());
const toggle = (key: string) => { const s = new Set(opened.value); if (s.has(key)) s.delete(key); else s.add(key); opened.value = s; };
const groups = computed(() => {
  const out: { key: string; name: string; steps: At[]; card: At | null }[] = [];
  let cur = { key: "0", name: props.start, steps: [] as At[], card: null as At | null };
  props.steps.forEach((step, i) => {
    if (step.card) { cur.card = { step, i }; out.push(cur); cur = { key: String(out.length), name: step.who, steps: [], card: null }; }
    else cur.steps.push({ step, i });
  });
  out.push(cur);
  return out.map((g) => { const canFold = props.condense && !!g.card && g.steps.length > 1; return { ...g, canFold, folded: canFold && !opened.value.has(g.key), full: g.steps.map((s) => `${s.step.who} ${s.step.text.toLowerCase()}`).join(", ") }; });
});
// A long line is wider than the strip: keep the newest step in view.
const strip = ref<HTMLElement | null>(null);
watch(() => props.steps.length, () => nextTick(() => { if (strip.value) strip.value.scrollLeft = strip.value.scrollWidth; }));
defineEmits<{ (e: "goto", n: number): void }>();
</script>

<style scoped>
.action-bar { @apply -mx-2 px-2 pt-1 pb-1 border-b border-rule; }
.board { @apply shrink-0 sticky left-0 z-10 flex flex-col justify-center gap-0.5 pl-1 pr-3 mr-1 bg-paper border-r border-rule; }
.bcard { @apply inline-flex items-center justify-center w-9 h-11 rounded-md bg-surface border border-rule font-display font-extrabold text-base leading-none shadow-sm; }
.bcard-empty { @apply bg-transparent border-dashed shadow-none; }
.tile { @apply shrink-0 flex flex-col justify-center text-left min-w-[5.5rem] px-3 py-1.5 rounded-lg bg-surface border border-rule hover:border-felt transition-colors whitespace-nowrap; }
.tile-card { @apply min-w-[3.75rem] items-center text-center; }
.tile-now { @apply border-felt bg-felt-light hover:border-felt cursor-default; }
.tile-here { @apply border-ink; }
.tile-fold { @apply border-dashed; }
.tile-fold .tile-main { @apply font-bold text-[13px]; }
.fold-btn { @apply shrink-0 self-center px-1 text-muted hover:text-ink rounded; }
.tile-top { @apply flex items-center gap-1.5 text-[11px] leading-tight text-muted; }
.tile-main { @apply font-display font-extrabold text-sm leading-snug; }
.tile-sub { @apply text-[11px] leading-tight text-muted tabular-nums; }
.dot { @apply inline-block w-2 h-2 rounded-full; }
button:focus-visible { @apply outline-none ring-2 ring-felt ring-offset-1; }
</style>
