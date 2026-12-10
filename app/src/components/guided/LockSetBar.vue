<!-- The switch above a result: the normal strategy and every lock set, one of them shown. -->
<template>
  <div class="flex flex-wrap items-center gap-1.5" role="group" aria-label="Which strategy is shown">
    <button class="set-chip" :class="view === 'base' ? 'set-on' : ''" :aria-pressed="view === 'base'" :disabled="busy" @click="$emit('normal')">Normal strategy</button>
    <button v-for="s in sets" :key="s.id" class="set-chip" :class="[view === 'locked' && s.id === cur ? 'set-on' : '', view === 'base' && s.id === cur ? 'set-edit' : '']" :aria-pressed="view === 'locked' && s.id === cur" :disabled="busy"
      :title="s.ready ? (s.stale ? `${s.name}: changed since it was solved. Shows the last solve; solve again to see the changes.` : `${s.name}: solved. Click to show it.`) : `${s.name}: not solved yet. Click to make it the set being edited, then solve it.`" @click="$emit('pick', s.id)">
      <span class="set-dot" :class="s.ready ? (s.stale ? 'bg-mine' : 'bg-felt') : 'set-dot-off'" aria-hidden="true"></span>{{ s.name }}<span class="sr-only">{{ s.ready ? (s.stale ? ", changed since it was solved" : ", solved") : ", not solved yet" }}{{ view === "base" && s.id === cur ? ", the set being edited" : "" }}</span>
    </button>
    <button v-if="canAdd" class="set-chip set-add" :disabled="busy" title="Start a new, empty lock set. The sets already here are kept." @click="$emit('add')">+ New lock set</button>
  </div>
</template>
<script setup lang="ts">
defineProps<{ sets: { id: number; name: string; ready: boolean; stale: boolean }[]; cur: number; view: "base" | "locked"; busy?: boolean; canAdd?: boolean }>();
defineEmits<{ normal: []; pick: [id: number]; add: [] }>();
</script>
<style scoped>
.set-chip { display: inline-flex; align-items: center; gap: .35rem; border: 1px solid var(--rule, #4a4046); border-radius: .5rem; padding: .28rem .65rem; font-size: .8rem; font-weight: 700; line-height: 1.1; max-width: 16rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.set-chip:hover:not(:disabled) { border-color: currentColor; }
.set-chip:focus-visible { outline: 2px solid currentColor; outline-offset: 2px; }
.set-chip:disabled { opacity: .6; }
.set-on { background: rgb(var(--felt)); border-color: rgb(var(--felt)); color: rgb(var(--on-felt)); }
.set-edit { border-style: dashed; border-color: currentColor; }
.set-add { border-style: dashed; font-weight: 600; opacity: .85; }
.set-dot { width: .5rem; height: .5rem; border-radius: 999px; flex: none; }
.set-dot-off { border: 1.5px solid currentColor; opacity: .7; }
.sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; }
</style>
