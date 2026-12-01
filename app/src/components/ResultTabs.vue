<template>
  <!-- the open results: one tab per two-player solve, plus the three-player result when there is one -->
  <div v-if="ready.length + (store.threeOpen ? 1 : 0) > 1 || store.splitTab" class="tabstrip" role="tablist" aria-label="Open results">
    <div v-for="t in ready" :key="t.id" class="rtab" :class="[shown(t.id) ? 'rtab-on' : '', t.id === store.splitTab && store.navView === 'guided' ? 'rtab-side' : '']">
      <button class="rtab-name" role="tab" :aria-selected="shown(t.id)" :title="t.title" @click="$emit('show', t.id)">{{ t.title }}</button>
      <button v-if="ready.length > 1 && t.id !== store.activeTab && t.id !== store.splitTab" class="rtab-x" :title="`Show “${t.title}” beside the result on screen`" :aria-label="`Show ${t.title} beside the result on screen`" @click="$emit('beside', t.id)">◫</button>
      <button class="rtab-x" :title="`Close “${t.title}”. Save it to the library first if you want to keep it.`" :aria-label="`Close ${t.title}`" @click="$emit('close', t.id)">×</button>
    </div>
    <div v-if="store.threeOpen" class="rtab" :class="store.navView === 'threeway' ? 'rtab-on' : ''">
      <button class="rtab-name" role="tab" :aria-selected="store.navView === 'threeway'" @click="$emit('three')">Three-player result</button>
    </div>
    <button v-if="store.splitTab && store.navView === 'guided'" class="ml-auto text-xs font-bold text-felt underline whitespace-nowrap" @click="$emit('beside', 0)">Back to one result</button>
    <span v-else-if="ready.length > 1 && store.navView === 'guided' && !store.proMode" class="ml-auto text-xs text-muted whitespace-nowrap">◫ puts a result beside this one</span>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import { useStore } from "../store";
const store = useStore();
const ready = computed(() => store.tabs.filter((t) => t.ready));
defineEmits<{ (e: "show", id: number): void; (e: "close", id: number): void; (e: "beside", id: number): void; (e: "three"): void }>();
const shown = (id: number) => store.navView === "guided" && (id === store.activeTab || id === store.splitTab);
</script>

<style scoped>
.tabstrip { @apply flex items-end gap-1 h-8 px-4 pt-1 bg-paper text-ink font-body border-b border-rule overflow-x-auto; }
.rtab { @apply flex items-center max-w-[22rem] rounded-t-lg border border-transparent text-sm text-muted; }
.rtab-on { @apply bg-surface border-rule border-b-transparent text-ink font-bold; }
.rtab-side { @apply border-mine; }
.rtab-name { @apply px-2.5 py-1 truncate hover:text-ink; }
.rtab-x { @apply px-1.5 py-1 text-muted hover:text-felt; }
button:focus-visible { @apply outline-none ring-2 ring-felt; }
</style>
