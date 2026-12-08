<template>
  <!-- the notebook, opened from a result: the same list whichever tab opens it -->
  <div v-if="open" class="fixed inset-0 z-40 flex justify-end bg-ink/30" @click.self="emit('update:open', false)" @keydown.esc="emit('update:open', false)">
    <aside class="w-[440px] h-full bg-surface shadow-xl p-6 overflow-y-auto" aria-label="Notebook">
      <div class="flex items-center justify-between">
        <h2 class="font-display font-extrabold text-xl">Notebook</h2>
        <button class="nb-btn" @click="emit('update:open', false)">Close</button>
      </div>
      <p class="hint mt-1 text-sm text-muted">Saved takeaways. They stay on this computer.</p>
      <div class="flex gap-2 mt-3">
        <button class="nb-btn" :disabled="!notebook.length" @click="copyAll">{{ copied ? "Copied" : "Copy all" }}</button>
        <button class="nb-btn" :disabled="!notebook.length" @click="downloadNotebook">Download as text</button>
      </div>
      <p v-if="!notebook.length" class="mt-6 text-muted">Nothing saved yet. Solve a spot and press "Save to notebook".</p>
      <ul class="mt-4 space-y-3">
        <li v-for="(n, i) in notebook" :key="n.at" class="border border-rule rounded-lg p-3">
          <div class="text-xs text-muted">{{ new Date(n.at).toLocaleString() }}</div>
          <p class="text-sm mt-1 whitespace-pre-wrap">{{ n.text }}</p>
          <button class="text-xs text-danger underline mt-2" @click="removeNote(i)">Delete</button>
        </li>
      </ul>
    </aside>
  </div>
</template>

<script setup lang="ts">
import { ref } from "vue";
import { notebook, notebookText, removeNote, downloadNotebook } from "../../guided/notebook";

defineProps<{ open: boolean }>();
const emit = defineEmits<{ (e: "update:open", v: boolean): void }>();
const copied = ref(false);
async function copyAll() {
  try { await navigator.clipboard.writeText(notebookText.value); copied.value = true; setTimeout(() => (copied.value = false), 1500); } catch { /* clipboard refused: nothing copied */ }
}
</script>

<style scoped>
.nb-btn { @apply px-3 py-1.5 rounded-md border border-rule bg-surface text-sm font-bold hover:border-felt disabled:opacity-40; }
button:focus-visible { @apply outline-none ring-2 ring-felt ring-offset-1; }
</style>
