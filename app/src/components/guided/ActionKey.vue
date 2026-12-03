<template>
  <!-- the chart's colour key; clicking an action shows only the hands that take it, clicking it again shows all -->
  <ul class="flex flex-wrap gap-x-1 gap-y-1 text-xs text-muted" aria-label="Colour key: click an action to show only its hands">
    <li v-for="(a, i) in actions" :key="i">
      <button class="key-btn" :class="modelValue === i ? 'key-on' : modelValue !== null ? 'opacity-50' : ''" :aria-pressed="modelValue === i" :title="modelValue === i ? 'Show every action again' : `Show only the hands that choose: ${a}`" @click="emit('update:modelValue', modelValue === i ? null : i)">
        <span class="w-2.5 h-2.5 rounded-sm" :style="{ background: colors[i] }"></span>{{ a }}
      </button>
    </li>
    <li class="flex items-center gap-1 px-1.5"><span class="w-2.5 h-2.5 rounded-sm bg-paper border border-rule"></span>not in range</li>
  </ul>
</template>

<script setup lang="ts">
defineProps<{ actions: string[]; colors: string[]; modelValue: number | null }>();
const emit = defineEmits<{ (e: "update:modelValue", v: number | null): void }>();
</script>

<style scoped>
.key-btn { display: flex; align-items: center; gap: 0.25rem; padding: 0.1rem 0.4rem; border-radius: 0.4rem; border: 1px solid transparent; cursor: pointer; }
.key-btn:hover { border-color: rgb(var(--rule)); color: rgb(var(--ink)); }
.key-on { border-color: rgb(var(--ink)); color: rgb(var(--ink)); font-weight: 700; }
</style>
