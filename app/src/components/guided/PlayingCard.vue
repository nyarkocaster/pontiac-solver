<template>
  <!-- the look of a card on a table: a light face with the rank and suit in the corner, or a patterned back -->
  <div v-if="look === 'table'" class="tcard select-none font-display" :class="[tableSize, back ? 'tcard-back' : empty ? 'tcard-slot' : 'tcard-face', empty || back ? '' : `tc-${card[1]}`]" :aria-label="back ? 'a card face down' : empty ? 'empty card slot' : name">
    <template v-if="!empty && !back">
      <span class="tcard-corner"><b>{{ rankLabel }}</b><i>{{ suitSym }}</i></span>
      <span class="tcard-pip">{{ suitSym }}</span>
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
.tcard { position: relative; display: inline-block; flex: none; border-radius: 0.5em; font-size: var(--tc, 1rem); width: 3.5em; height: 4.9em; }
.tcard-sm { --tc: 0.6rem; } .tcard-md { --tc: 0.86rem; } .tcard-lg { --tc: 1.12rem; } .tcard-xl { --tc: 1.4rem; }
.tcard-face { background: linear-gradient(160deg, #ffffff 0%, #f4f2ec 60%, #e7e4db 100%); border: 1px solid rgba(0, 0, 0, 0.28); box-shadow: 0 0.12em 0 rgba(0, 0, 0, 0.35), 0 0.3em 0.7em rgba(0, 0, 0, 0.35); }
.tcard-corner { position: absolute; top: 0.3em; left: 0.36em; display: flex; flex-direction: column; align-items: center; line-height: 0.95; }
.tcard-corner b { font-size: 1.5em; font-weight: 800; letter-spacing: -0.04em; }
.tcard-corner i { font-style: normal; font-size: 1.05em; margin-top: 0.05em; }
.tcard-pip { position: absolute; right: 0.24em; bottom: 0.1em; font-size: 2.5em; line-height: 1; }
/* four colours, chosen to read on a light face */
.tc-s { color: #14161b; } .tc-h { color: #cf2a27; } .tc-d { color: #1f67d2; } .tc-c { color: #177a3c; }
html.cb .tc-h { color: #c25400; } html.cb .tc-d { color: #0072b2; } html.cb .tc-c { color: #008762; }
.tcard-back { border: 0.22em solid #f4f2ec; box-shadow: 0 0.12em 0 rgba(0, 0, 0, 0.35), 0 0.3em 0.7em rgba(0, 0, 0, 0.35);
  background: repeating-linear-gradient(45deg, rgb(var(--felt)) 0 0.28em, rgba(0, 0, 0, 0.25) 0.28em 0.56em), rgb(var(--felt)); background-blend-mode: multiply; }
.tcard-slot { border: 0.1em dashed rgba(255, 255, 255, 0.28); background: rgba(0, 0, 0, 0.12); }
</style>
