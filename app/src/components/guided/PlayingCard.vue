<template>
  <!-- the look of a card on a table: a light face with the rank and suit in the corner, or a patterned back -->
  <div v-if="look === 'table'" class="tcard select-none font-display" :class="[tableSize, back ? 'tcard-back' : empty ? 'tcard-slot' : 'tcard-face', empty || back ? '' : `tc-${card[1]}`]" :aria-label="back ? 'a card face down' : empty ? 'empty card slot' : name">
    <template v-if="!empty && !back">
      <!-- one rank and one suit, both centred; the suits are drawn, so all four are the same size on every computer -->
      <b class="tcard-rank">{{ rankLabel }}</b>
      <svg class="tcard-suit" viewBox="0 0 24 24" aria-hidden="true">
        <path v-if="card[1] === 'h'" d="M12 21.2C9.4 19.3 2.5 14.6 2.5 9.1 2.5 6 4.8 3.8 7.5 3.8c1.8 0 3.4 1 4.5 2.6 1.1-1.6 2.7-2.6 4.5-2.6 2.7 0 5 2.2 5 5.3 0 5.500-6.900 10.200-9.500 12.100z" />
        <path v-else-if="card[1] === 'd'" d="M12 2.300 19.800 12 12 21.700 4.200 12z" />
        <path v-else-if="card[1] === 's'" d="M12 2.300c2.800 4.100 8.700 6.700 8.700 11.300 0 2.400-1.900 4.200-4.200 4.200-1.300 0-2.500-.600-3.300-1.500.200 2 1 3.700 2.400 5.400H8.400c1.400-1.700 2.200-3.400 2.400-5.400-.800.900-2 1.500-3.300 1.500-2.300 0-4.200-1.800-4.200-4.200C3.300 9 9.200 6.400 12 2.300z" />
        <g v-else><circle cx="12" cy="7" r="4.400" /><circle cx="6.900" cy="13.700" r="4.400" /><circle cx="17.100" cy="13.700" r="4.400" /><path d="M12 11c.100 4.400-.900 7.700-3.400 10.700h6.800C12.900 18.700 11.900 15.400 12 11z" /></g>
      </svg>
    </template>
  </div>
  <div
    v-else
    class="relative inline-flex flex-col justify-between bg-surface border border-rule rounded-[10%/7%] shadow-[0_1px_0_#c9d0db,0_2px_6px_rgba(23,32,51,0.08)] select-none font-display"
    :class="[sizeClass, colorClass, empty ? '!bg-paper border-dashed shadow-none' : '']"
    :aria-label="empty ? 'empty card slot' : name"
  >
    <template v-if="!empty">
      <span class="leading-none font-extrabold pl-[12%] pt-[8%]">{{ rankLabel }}</span>
      <span class="self-center leading-none -mt-[8%] mb-[14%]" :class="suitSize">{{ suitSym }}</span>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";

const props = withDefaults(defineProps<{ card?: string; size?: "sm" | "md" | "lg" | "xl"; /** "table": a light card face, as on a card table */ look?: "flat" | "table"; /** face down (table look) */ back?: boolean }>(), { card: "", size: "md", look: "flat", back: false });
const empty = computed(() => props.card.length !== 2);
const rankLabel = computed(() => (props.card[0] === "T" ? "10" : props.card[0]));
const SYM: Record<string, string> = { s: "♠", h: "♥", d: "♦", c: "♣" };
const NAME: Record<string, string> = { s: "spades", h: "hearts", d: "diamonds", c: "clubs" };
const suitSym = computed(() => SYM[props.card[1]] ?? "");
const name = computed(() => `${rankLabel.value} of ${NAME[props.card[1]] ?? ""}`);
// four-colour deck: easier to read suits at a glance
const colorClass = computed(() => ({ s: "text-ink", h: "suit-h", d: "suit-d", c: "suit-c" } as Record<string, string>)[props.card[1]] ?? "");
const sizeClass = computed(() => ({ sm: "w-8 h-11 text-sm", md: "w-12 h-[4.25rem] text-xl", lg: "w-16 h-[5.75rem] text-2xl", xl: "w-20 h-28 text-3xl" })[props.size]);
const suitSize = computed(() => ({ sm: "text-base", md: "text-3xl", lg: "text-4xl", xl: "text-5xl" })[props.size]);
const tableSize = computed(() => `tcard-${props.size}`);
</script>

<style scoped>
.tcard { box-sizing: border-box; position: relative; display: inline-block; flex: none; border-radius: 0.5em; font-size: var(--tc, 1rem); width: 3.5em; height: 4.9em; }
.tcard-sm { --tc: 0.6rem; } .tcard-md { --tc: 0.86rem; } .tcard-lg { --tc: 1.12rem; } .tcard-xl { --tc: 1.4rem; }
.tcard-face { background: linear-gradient(160deg, #ffffff 0%, #f4f2ec 60%, #e7e4db 100%); border: 1px solid rgba(0, 0, 0, 0.28); box-shadow: 0 0.12em 0 rgba(0, 0, 0, 0.35), 0 0.3em 0.7em rgba(0, 0, 0, 0.35); }
.tcard-face { display: inline-flex; flex-direction: column; align-items: center; justify-content: center; gap: 0.12em; }
.tcard-rank { font-size: 2em; line-height: 1; font-weight: 800; letter-spacing: -0.04em; }
.tcard-suit { width: 1.75em; height: 1.75em; fill: currentColor; display: block; }
/* four colours, chosen to read on a light face */
.tc-s { color: #14161b; } .tc-h { color: #cf2a27; } .tc-d { color: #1f67d2; } .tc-c { color: #177a3c; }
html.cb .tc-h { color: #c25400; } html.cb .tc-d { color: #0072b2; } html.cb .tc-c { color: #008762; }
.tcard-back { border: 0.22em solid #f4f2ec; box-shadow: 0 0.12em 0 rgba(0, 0, 0, 0.35), 0 0.3em 0.7em rgba(0, 0, 0, 0.35);
  background: repeating-linear-gradient(45deg, rgb(166 124 31 / 0.55) 0 0.08em, transparent 0.08em 0.5em), repeating-linear-gradient(-45deg, rgb(166 124 31 / 0.55) 0 0.08em, transparent 0.08em 0.5em), rgb(34 33 30); background-blend-mode: multiply; }
.tcard-slot { border: 0.1em dashed rgba(255, 255, 255, 0.28); background: rgba(0, 0, 0, 0.12); }
</style>
