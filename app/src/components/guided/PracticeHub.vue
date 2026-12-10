<template>
  <!-- Practice, as a page of its own: the preflop charts, and the ways into practice on a solved spot. -->
  <div class="h-full overflow-hidden bg-paper text-ink font-body">
    <div class="h-full mx-auto px-6 pt-4 pb-3 flex flex-col max-w-[1560px]">
      <div class="shrink-0 flex items-center justify-between gap-4 flex-wrap">
        <h1 class="font-display font-extrabold text-2xl leading-tight tracking-tight">{{ mode === "charts" ? "Practice the preflop charts" : "Practice a solved spot" }}</h1>
        <div class="flex gap-1.5" role="tablist">
          <button class="pill" :class="mode === 'charts' ? 'pill-on' : ''" role="tab" :aria-selected="mode === 'charts'" @click="mode = 'charts'">Preflop charts</button>
          <button class="pill" :class="mode === 'spots' ? 'pill-on' : ''" role="tab" :aria-selected="mode === 'spots'" @click="mode = 'spots'">Solved spots</button>
        </div>
      </div>
      <div class="flex-1 min-h-0 mt-2">
        <ChartDrill v-if="mode === 'charts'" />
        <div v-else class="h-full overflow-y-auto" data-practicehub>
          <p class="explain text-sm text-muted max-w-[80ch]">Practice deals hands through a solve. You play one seat, the other player plays as the solve does, and every play is graded and priced. It runs on any result: one you have just solved, one from the library, or a hand of your own.</p>
          <div class="mt-3 grid gap-3 grid-cols-3">
            <section class="panel">
              <h2 class="font-display font-extrabold text-lg">A result that is open</h2>
              <p class="hint">Each open result has a Practice button at its top left. A result solved with a lock or a habit also has Adjust: questions on which way to move your whole range against that player. These are open now:</p>
              <ul class="mt-2 space-y-1.5" data-open>
                <li v-for="t in open" :key="t.id" class="flex items-center gap-2 rounded-lg border border-rule px-2.5 py-1.5">
                  <span class="flex-1 min-w-0 truncate text-sm font-bold" :title="t.full || t.title">{{ t.title }}</span>
                  <span class="text-xs text-muted shrink-0">{{ t.kind === "two" ? "two players" : "three players" }}</span>
                  <button class="btn-go shrink-0" @click="store.askPractice = t.id">Practice</button>
                </li>
                <li v-if="!open.length" class="text-sm text-muted">No result is open. Solve a spot, or open one from the library.</li>
              </ul>
              <button class="btn-plain mt-3" @click="store.navView = 'builder'">Set up and solve a spot</button>
            </section>
            <section class="panel">
              <h2 class="font-display font-extrabold text-lg">Through the library</h2>
              <p class="mt-1 text-sm">Open any saved spot and press Practice. With the small library files, set “Spots” to “all, in turn” and each new hand is dealt on another spot.</p>
              <button class="btn-plain mt-3" @click="store.navView = 'library'">Open the library</button>
            </section>
            <section class="panel">
              <h2 class="font-display font-extrabold text-lg">From your own hands</h2>
              <p class="mt-1 text-sm">In Study a spot, paste a hand or open a session file. A reviewed hand has a Practice link on each decision; the leak finder has one on each of the costliest decisions. Either opens Practice at that decision, with your cards.</p>
              <button class="btn-plain mt-3" @click="store.navView = 'builder'">Go to Study a spot</button>
            </section>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import { useStore } from "../../store";
import ChartDrill from "./ChartDrill.vue";

const store = useStore();
const mode = ref<"charts" | "spots">("charts");
const open = computed(() => store.tabs.filter((t) => t.ready));
</script>

<style scoped>
.pill { @apply px-3 py-1.5 rounded-full border border-rule bg-surface text-sm font-bold hover:border-felt; }
.pill-on { @apply bg-felt text-onfelt border-felt; }
.panel { @apply bg-surface rounded-xl border border-rule p-4; }
.hint { @apply mt-1 text-xs text-muted; }
.btn-go { @apply px-3 py-1 rounded-md bg-felt text-onfelt text-sm font-bold; }
.btn-plain { @apply px-3 py-1.5 rounded-md border border-rule bg-surface text-sm font-bold hover:border-felt; }
</style>
