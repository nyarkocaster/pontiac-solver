<!-- The list of lock sets on a result: what each holds, what it came to, and the buttons to manage them. -->
<template>
  <div>
    <div class="flex items-center justify-between gap-2">
      <h4 class="font-bold">Lock sets on this result</h4>
      <button v-if="canAdd" class="text-xs text-accent underline font-bold" :disabled="busy" @click="$emit('add')">New empty set</button>
    </div>
    <p class="hint">Each set is one “what if”: its locks, the habit, or a simplification. It is solved on its own and kept, so you switch between sets with the buttons above the line. Changing one set never changes another.</p>
    <p v-if="!sets.length" class="hint fact mt-1">No sets yet. Adding a lock below starts the first one.</p>
    <ul v-else class="mt-1.5 space-y-1">
      <li v-for="s in sets" :key="s.id" class="rounded-lg border px-2 py-1.5" :class="s.id === cur ? 'border-felt bg-felt-light' : 'border-rule'">
        <div class="flex flex-wrap items-center gap-x-2 gap-y-1">
          <template v-if="renaming === s.id">
            <input ref="nameBox" v-model="newName" class="input !py-0.5 !w-44 text-sm" :aria-label="`New name for ${s.name}`" @keydown.enter.prevent="finish(s.id)" @keydown.esc.prevent="renaming = 0" />
            <button class="text-xs text-accent underline font-bold" @click="finish(s.id)">Save name</button>
          </template>
          <b v-else class="text-sm">{{ s.name }}</b>
          <span class="text-xs font-bold rounded px-1.5 py-0.5" :class="s.id === cur ? 'bg-felt text-onfelt' : 'bg-rule'">{{ s.id === cur ? (shown ? "shown" : "being edited") : s.ready ? "solved" : "not solved" }}</span>
          <span v-if="s.ready && s.stale" class="text-xs font-bold text-mine">changed since solved</span>
          <span v-if="s.ev !== null && s.baseEv !== null" class="text-xs tabular-nums text-muted">{{ fmt(s.ev) }} for {{ who }} ({{ s.ev - s.baseEv >= 0 ? "+" : "−" }}{{ fmt(Math.abs(s.ev - s.baseEv)) }})</span>
          <span class="ml-auto flex items-center gap-2.5 text-xs">
            <button v-if="s.id !== cur" class="text-accent underline font-bold" :disabled="busy" @click="$emit('pick', s.id)">{{ s.ready ? "Show" : "Edit" }}</button>
            <button class="text-accent underline" :disabled="busy" @click="start(s.id, s.name)">Rename</button>
            <button v-if="s.kind === 'locks' && canAdd" class="text-accent underline" :disabled="busy" title="A copy to change and solve beside this one" @click="$emit('duplicate', s.id)">Duplicate</button>
            <button class="text-danger underline" :disabled="busy" @click="$emit('remove', s.id)">Delete</button>
          </span>
        </div>
        <p class="text-xs text-muted mt-0.5">{{ s.what || "Nothing in it yet." }}</p>
      </li>
    </ul>
    <p v-if="note" class="text-sm font-bold text-accent mt-1.5" role="status">{{ note }}</p>
  </div>
</template>
<script setup lang="ts">
import { nextTick, ref } from "vue";
defineProps<{ sets: { id: number; name: string; kind: string; ready: boolean; stale: boolean; ev: number | null; baseEv: number | null; what: string }[]; cur: number; shown: boolean; busy?: boolean; canAdd?: boolean; note?: string; who: string; fmt: (x: number) => string }>();
const emit = defineEmits<{ pick: [id: number]; add: []; remove: [id: number]; duplicate: [id: number]; rename: [id: number, name: string] }>();
const renaming = ref(0); const newName = ref(""); const nameBox = ref<HTMLInputElement[] | null>(null);
async function start(id: number, name: string) { renaming.value = id; newName.value = name; await nextTick(); nameBox.value?.[0]?.focus(); nameBox.value?.[0]?.select(); }
function finish(id: number) { emit("rename", id, newName.value); renaming.value = 0; }
</script>
