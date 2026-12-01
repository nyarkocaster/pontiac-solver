<template>
  <!-- the open results: one tab per two-player solve, plus the three-player result when there is one -->
  <div v-if="ready.length > 1 || store.splitTab" class="tabstrip" role="tablist" aria-label="Open results">
    <button v-if="store.splitTab && store.navView === 'guided'" class="rtab-new" title="Set up another spot" @click="store.navView = 'builder'">New spot</button>
    <div v-for="t in ready" :key="t.id" class="rtab" :class="[shown(t.id) ? 'rtab-on' : '', t.id === store.splitTab && store.navView === 'guided' ? 'rtab-side' : '']">
      <form v-if="renaming === t.id" class="px-1" @submit.prevent="rename(t.id)">
        <input ref="box" v-model="newName" class="rtab-input" maxlength="40" aria-label="Name for this tab" @blur="rename(t.id)" @keydown.esc.prevent="renaming = 0" />
      </form>
      <button v-else class="rtab-name" role="tab" :aria-selected="shown(t.id)" :title="`${t.full ?? t.title}\nDouble-click to rename this tab.`" @click="$emit('show', t.id)" @dblclick="startRename(t.id, t.title)"><span v-if="t.kind === 'three'" class="rtab-3" title="Three players">3</span>{{ t.title }}</button>
      <button v-if="ready.length > 1 && t.id !== store.activeTab && t.id !== store.splitTab" class="rtab-x" :title="`Show “${t.title}” beside the result on screen`" :aria-label="`Show ${t.title} beside the result on screen`" @click="$emit('beside', t.id)">◫</button>
      <button class="rtab-x" :title="`Close “${t.title}”. Save it to the library first if you want to keep it.`" :aria-label="`Close ${t.title}`" @click="$emit('close', t.id)">×</button>
    </div>
    <button v-if="store.splitTab && store.navView === 'guided'" class="ml-auto text-xs font-bold text-felt underline whitespace-nowrap" @click="$emit('beside', 0)">Back to one result</button>
    <span v-else-if="ready.length > 1 && store.navView === 'guided' && !store.proMode" class="ml-auto text-xs text-muted whitespace-nowrap">◫ puts a result beside this one · double-click a tab to rename it</span>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import { useStore } from "../store";
const store = useStore();
const ready = computed(() => store.tabs.filter((t) => t.ready));
defineEmits<{ (e: "show", id: number): void; (e: "close", id: number): void; (e: "beside", id: number): void }>();
// a tab is renamed in place: double-click, type, Enter (Esc leaves it as it was)
const renaming = ref(0); const newName = ref(""); const box = ref<HTMLInputElement[] | null>(null);
async function startRename(id: number, now: string) { renaming.value = id; newName.value = now; await nextTick(); box.value?.[0]?.select(); }
function rename(id: number) {
  if (renaming.value !== id) return;
  const name = newName.value.trim(); const t = store.tabs.find((x) => x.id === id);
  if (t && name) t.title = name;
  renaming.value = 0;
}
const shown = (id: number) => store.navView === "guided" && (id === store.activeTab || id === store.splitTab);
</script>

<style scoped>
.tabstrip { @apply flex items-end gap-1 h-8 px-4 pt-1 bg-paper text-ink font-body border-b border-rule overflow-x-auto; }
.rtab { @apply flex items-center max-w-[22rem] rounded-t-lg border border-transparent text-sm text-muted; }
.rtab-on { @apply bg-surface border-rule border-b-transparent text-ink font-bold; }
.rtab-side { @apply border-mine; }
.rtab-name { @apply px-2.5 py-1 truncate hover:text-ink; }
.rtab-input { @apply w-40 h-6 px-1.5 py-0 text-sm rounded border-felt bg-surface text-ink focus:ring-felt focus:border-felt; }
.rtab-new { @apply self-center mr-2 px-2.5 py-0.5 rounded-lg border border-rule bg-surface text-sm font-bold text-ink hover:border-felt whitespace-nowrap; }
.rtab-3 { @apply inline-block mr-1.5 px-1 rounded bg-felt text-white text-[10px] font-bold align-middle; }
.rtab-x { @apply px-1.5 py-1 text-muted hover:text-felt; }
button:focus-visible { @apply outline-none ring-2 ring-felt; }
</style>
