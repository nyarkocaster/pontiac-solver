<template>
  <nav class="action-bar flex items-stretch gap-2" aria-label="Hand so far">
    <slot name="before" />
    <div ref="strip" class="flex-1 min-w-0 flex items-stretch gap-1.5 overflow-x-auto pb-0.5">
      <!-- the board; in a narrow window the flop sits above the turn and river so the line has more room -->
      <div v-if="board && board.length" class="board" :class="compact ? 'board-2' : ''" :aria-label="'Board: ' + board.join(' ')">
        <span v-if="!compact" class="tile-top">Board</span>
        <span v-for="(row, ri) in boardRows" :key="ri" class="flex gap-1">
          <template v-for="(c, ci) in row" :key="ci">
            <span v-if="c" class="bcard" :class="SUIT_COLOR[c[1]]">{{ c[0] === "T" ? "10" : c[0] }}<span class="text-[0.8em]">{{ SUIT_SYMBOL[c[1]] }}</span></span>
            <span v-else class="bcard bcard-empty" aria-hidden="true"></span>
          </template>
        </span>
      </div>
      <!-- the play before the flop, as a small card: one row a player -->
      <div v-if="pre" class="tile tile-fold cursor-default hover:!border-rule" :title="pre">
        <span class="tile-top">{{ preTitle }}</span>
        <template v-if="preLines"><span class="tile-main !text-xs">{{ preLines[0] }}</span><span class="tile-sub">{{ preLines[1] }}</span></template>
        <span v-else-if="preRows" class="rows"><template v-for="(r, k) in preRows" :key="k"><b :class="r.you ? 'text-mine' : ''">{{ r.pos }}</b><span>{{ r.text }}</span></template></span>
        <span v-else class="tile-main max-w-[16rem] truncate">{{ pre }}</span>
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
            <span class="rows"><template v-for="(r, k) in g.rows" :key="k"><b :class="r.you ? 'text-mine' : ''">{{ r.pos }}</b><span>{{ r.text }}</span></template></span>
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
      <slot />
    </div>
    <!-- outside the scrolling line, so it is always there to click -->
    <button v-if="steps.length" class="shrink-0 self-center text-sm text-accent underline font-bold whitespace-nowrap" title="Back one step (left arrow key)" @click="$emit('goto', steps.length - 1)"><span aria-hidden="true">‹</span><span :class="compact ? 'sr-only' : ''">&nbsp;Back<span class="hidden 2xl:inline"> one step</span></span></button>
    <!-- kept at the right edge whatever the length of the line: how good the solve is, saving, the notebook -->
    <div v-if="$slots.after" class="shrink-0 flex items-stretch gap-2 pl-2 pb-0.5 border-l border-rule"><slot name="after" /></div>
  </nav>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { SUIT_COLOR, SUIT_SYMBOL } from "../../guided/data";
export interface Step { who: string; text: string; card?: string; color?: string }
const props = withDefaults(defineProps<{ start: string; steps: Step[]; now: string; pot?: string; board?: string[]; /** fold each finished street into one tile (it opens again on a click) */ condense?: boolean; /** the play before the flop in words, shown as one folded tile */ pre?: string; /** the first card's heading, and two short lines to show in place of the rows read from `pre` */ preTitle?: string; preLines?: string[]; /** a narrow window: the board on two rows and the smallest controls, leaving the room to the line */ compact?: boolean }>(), { pot: undefined, board: undefined, condense: true, pre: undefined, preTitle: "Before the flop", preLines: undefined, compact: false });
// the five places of the board: one row, or the flop above the turn and river
const boardRows = computed(() => { const five: (string | null)[] = [0, 1, 2, 3, 4].map((i) => props.board?.[i] ?? null); return props.compact ? [five.slice(0, 3), five.slice(3)] : [five]; });
// Seats by their usual short names, so a folded street can say who did what in little room.
const POS: Record<string, string> = { "big blind": "BB", "small blind": "SB", button: "BTN", cutoff: "CO", hijack: "HJ", lojack: "LJ", "under the gun": "UTG", "middle position": "MP" };
const seat = (who: string) => { const m = /^You \((.*)\)$/.exec(who.trim()); const name = (m ? m[1] : who).trim(); return { pos: POS[name.toLowerCase()] ?? name, you: !!m || /^you$/i.test(name) }; };
interface Row { pos: string; you: boolean; text: string }
/** One row a player, in the order they first acted, with everything that player did on the street. */
function byPlayer(acts: { who: string; text: string }[]): Row[] {
  const rows: Row[] = [];
  for (const a of acts) { const s = seat(a.who); const r = rows.find((x) => x.pos === s.pos); if (r) r.text += ", " + a.text; else rows.push({ ...s, text: a.text }); }
  return rows;
}
// "Button raises to 2 bb. Big blind calls." -> BTN raise 2 bb / BB call. Anything it cannot read is shown as written.
const VERB: Record<string, string> = { "re-raises to": "re-raise", "raises to": "raise", raises: "raise", calls: "call", limps: "limp", checks: "check", folds: "fold", bets: "bet", completes: "complete", shoves: "all-in" };
const preRows = computed<Row[] | null>(() => {
  const acts: { who: string; text: string }[] = [];
  for (const part of (props.pre ?? "").split(/\.(?:\s+|$)/).filter(Boolean)) {
    const m = /^(.+?) (re-raises to|raises to|raises|calls|limps|checks|folds|bets|completes|shoves)\b ?(.*)$/i.exec(part.trim());
    if (!m) return null;
    acts.push({ who: m[1], text: `${VERB[m[2].toLowerCase()]}${m[3] ? " " + m[3] : ""}` });
  }
  return acts.length ? byPlayer(acts) : null;
});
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
  return out.map((g) => { const canFold = props.condense && !!g.card && g.steps.length > 1; return { ...g, canFold, folded: canFold && !opened.value.has(g.key), full: g.steps.map((s) => `${s.step.who} ${s.step.text.toLowerCase()}`).join(", "), rows: byPlayer(g.steps.map((s) => ({ who: s.step.who, text: s.step.text.replace(/ \(\d+% pot\)/, "").toLowerCase() }))) }; });
});
// A long line is wider than the strip: keep the newest step in view.
const strip = ref<HTMLElement | null>(null);
const toEnd = () => { if (strip.value) strip.value.scrollLeft = strip.value.scrollWidth; };
watch(() => [props.steps.length, props.now, props.pot], () => nextTick(toEnd));
// also when the window, or the room the line has, changes size
let sized: ResizeObserver | null = null;
onMounted(() => { toEnd(); if (strip.value && "ResizeObserver" in window) { sized = new ResizeObserver(toEnd); sized.observe(strip.value); } });
onBeforeUnmount(() => sized?.disconnect());
defineEmits<{ (e: "goto", n: number): void }>();
</script>

<style scoped>
.action-bar { @apply -mx-2 px-2 pt-0 pb-0.5 border-b border-rule; }
.board { @apply shrink-0 sticky left-0 z-10 flex flex-col justify-center gap-0.5 pl-1 pr-3 mr-1 bg-paper border-r border-rule; }
.bcard { @apply inline-flex items-center justify-center w-8 h-9 rounded-md bg-surface border border-rule font-display font-extrabold text-base leading-none shadow-sm; }
.bcard-empty { @apply bg-transparent border-dashed shadow-none; }
.board-2 { @apply gap-1 pr-2; }
.board-2 .bcard { @apply w-6 h-6 text-sm rounded; }
.tile { @apply shrink-0 flex flex-col justify-center text-left min-w-[5rem] px-2.5 py-1 rounded-lg bg-surface border border-rule hover:border-felt transition-colors whitespace-nowrap; }
.tile-card { @apply min-w-[3.75rem] items-center text-center; }
.tile-now { @apply border-felt bg-felt-light hover:border-felt cursor-default; }
.tile-here { @apply border-ink; }
.tile-fold { @apply border-dashed; }
.tile-fold .tile-main { @apply font-bold text-[13px]; }
.rows { display: grid; grid-template-columns: auto auto; column-gap: 0.6rem; font-size: 12px; line-height: 1.2; }
.rows > b { @apply font-display font-extrabold; }
.rows > span { @apply text-ink; }
.fold-btn { @apply shrink-0 self-center px-1 text-muted hover:text-ink rounded; }
.tile-top { @apply flex items-center gap-1.5 text-[11px] leading-tight text-muted; }
.tile-main { @apply font-display font-extrabold text-sm leading-snug; }
.tile-sub { @apply text-[11px] leading-tight text-muted tabular-nums; }
.dot { @apply inline-block w-2 h-2 rounded-full; }
button:focus-visible { @apply outline-none ring-2 ring-felt ring-offset-1; }
</style>
