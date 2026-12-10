<template>
  <!-- Each player's average result under two strategies, as paired bars: small, and read at a glance. -->
  <div class="text-sm" role="img" :aria-label="names.map((n, i) => `${n}: ${fmt(before[i])} ${beforeLabel}, ${fmt(after[i])} ${afterLabel}`).join('; ')">
    <div class="flex items-center gap-3 text-xs text-muted mb-1">
      <span class="inline-flex items-center gap-1"><i class="w-2.5 h-2.5 rounded-sm bg-muted/60 inline-block"></i>{{ beforeLabel }}</span>
      <span class="inline-flex items-center gap-1"><i class="w-2.5 h-2.5 rounded-sm bg-felt inline-block"></i>{{ afterLabel }}</span>
    </div>
    <div v-for="(n, i) in names" :key="i" class="grid items-center gap-x-2 py-0.5" style="grid-template-columns: minmax(4.5rem, 30%) 1fr auto">
      <span class="truncate" :class="i === mark ? 'font-bold' : ''" :title="n">{{ n }}</span>
      <span class="block">
        <span class="block h-1.5 rounded-sm bg-muted/60" :style="{ width: w(before[i]) }"></span>
        <span class="block h-1.5 rounded-sm bg-felt mt-0.5" :style="{ width: w(after[i]) }"></span>
      </span>
      <span class="tabular-nums whitespace-nowrap text-right">
        {{ fmt(after[i]) }}
        <b v-if="Math.abs(after[i] - before[i]) >= tiny" :class="after[i] > before[i] ? 'text-accent' : 'text-danger'">{{ after[i] > before[i] ? "▲" : "▼" }} {{ fmt(Math.abs(after[i] - before[i])) }}</b>
        <span v-else class="text-muted">same</span>
      </span>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
const props = withDefaults(defineProps<{ names: string[]; before: number[]; after: number[]; fmt: (x: number) => string; beforeLabel?: string; afterLabel?: string; /** the player to set in bold */ mark?: number }>(), { beforeLabel: "Normal play", afterLabel: "With the locks", mark: -1 });
const top = computed(() => Math.max(1e-9, ...props.before, ...props.after));
const tiny = computed(() => top.value * 0.002); // under a fifth of a percent of the largest bar is "the same"
const w = (x: number) => `${Math.max(0, Math.min(100, (100 * x) / top.value)).toFixed(1)}%`;
</script>
