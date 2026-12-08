<template>
  <!-- a three-player spot drawn as a table: you at the bottom, the other two across the top in the order they act after you -->
  <div class="relative mx-auto w-full max-w-3xl h-64 select-none" role="img" :aria-label="label">
    <div class="absolute inset-x-10 inset-y-10 rounded-[999px] border-[6px] border-[#3a2a1c] bg-[radial-gradient(ellipse_at_center,#2f7a56_0%,#1f5a3e_70%,#174631_100%)] shadow-[inset_0_0_30px_rgba(0,0,0,0.35)]"></div>

    <!-- middle: board and pot -->
    <div class="absolute inset-0 flex flex-col items-center justify-center gap-1">
      <div class="flex gap-1">
        <PlayingCard v-for="i in 5" :key="i" size="sm" :card="board[i - 1] ?? ''" :class="board[i - 1] ? '' : 'opacity-25'" />
      </div>
      <div class="text-sm font-bold text-white bg-black/35 rounded-full px-3 py-0.5 tabular-nums">Pot {{ fmt(pot) }}</div>
    </div>

    <!-- chips each player has put in, on the felt in front of the seat -->
    <div v-for="s in seats" :key="'b' + s.idx" class="absolute text-xs font-bold text-white tabular-nums" :class="s.chips">
      <span v-if="s.bet > 0" class="bg-black/35 rounded-full px-2 py-0.5 whitespace-nowrap"><span class="inline-block w-2 h-2 rounded-full bg-mine mr-1 align-middle"></span>{{ fmt(s.bet) }} in</span>
    </div>

    <!-- seats -->
    <div v-for="s in seats" :key="s.idx" class="absolute flex items-center gap-2" :class="s.place">
      <div v-if="s.cards.length" class="flex gap-0.5"><PlayingCard v-for="c in s.cards" :key="c" size="sm" :card="c" /></div>
      <div class="rounded-xl border px-3 py-1 bg-surface text-center min-w-[9.5rem]" :class="[s.acting ? 'border-felt ring-2 ring-felt' : 'border-rule', s.folded ? 'opacity-60' : '']">
        <div class="text-sm font-bold leading-tight">{{ s.name }}<span v-if="s.you && s.name.startsWith('You')" class="ml-1 text-xs font-normal text-muted">you</span></div>
        <div v-if="s.folded" class="text-xs text-muted">Folded</div>
        <template v-else>
          <div class="text-xs tabular-nums">{{ s.left > 0.5 ? fmt(s.left) + " behind" : "all-in" }}</div>
          <div class="text-[11px] text-muted tabular-nums leading-tight">wins {{ Math.round(s.equity * 100) }}%<template v-if="hasEv"> · worth {{ fmtEv(s.ev) }}</template></div>
        </template>
      </div>
      <span v-if="s.acting" class="text-xs font-bold text-felt whitespace-nowrap">to act</span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import PlayingCard from "./PlayingCard.vue";

const props = defineProps<{
  board: string[];
  pot: number;
  /** chips each player has put in since the spot began, by seat */
  invested: number[];
  /** chips each player has left, by seat */
  stacks: number[];
  folded: boolean[];
  /** who decides now, or -1 when nobody does (a card is dealt, or the hand is over) */
  acting: number;
  names: string[];
  /** which seat is drawn at the bottom */
  hero: number;
  /** the bottom seat's two cards when a hand is followed, e.g. "AhKd" */
  heroHand?: string;
  ev: number[];
  equity: number[];
  hasEv: boolean;
  fmt: (chips: number) => string;
  fmtEv: (chips: number) => string;
}>();

const PLACES = [
  { place: "bottom-0 left-1/2 -translate-x-1/2", chips: "bottom-[4.1rem] left-1/2 -translate-x-1/2" },
  { place: "top-0 left-[4%]", chips: "top-[4.1rem] left-[20%]" },
  { place: "top-0 right-[4%] flex-row-reverse", chips: "top-[4.1rem] right-[20%]" },
];
const seats = computed(() =>
  [0, 1, 2].map((k) => {
    const idx = (props.hero + k) % 3;
    return {
      idx, ...PLACES[k], you: k === 0, name: props.names[idx], bet: props.invested[idx] ?? 0, left: props.stacks[idx] ?? 0,
      folded: !!props.folded[idx], acting: props.acting === idx, ev: props.ev[idx] ?? 0, equity: props.equity[idx] ?? 0,
      cards: k === 0 && props.heroHand?.length === 4 ? [props.heroHand.slice(0, 2), props.heroHand.slice(2)] : [],
    };
  }),
);
const label = computed(() => `Table: pot ${props.fmt(props.pot)}, board ${props.board.join(" ") || "not dealt"}. ` + seats.value.map((s) => (s.folded ? `${s.name} has folded` : `${s.name} has ${props.fmt(s.left)} behind${s.acting ? " and is to act" : ""}`)).join("; ") + ".");
</script>
