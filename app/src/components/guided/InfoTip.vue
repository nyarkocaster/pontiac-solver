<template>
  <!-- a small "i" that explains something: the note opens on a click or on the keyboard, and on hover -->
  <span class="relative inline-block align-middle" @mouseenter="open = true" @mouseleave="open = pinned">
    <button ref="mark" type="button" class="info-mark" :class="open ? 'info-on' : ''" :aria-expanded="open" :aria-label="'Explain: ' + text" @click.stop="toggle" @keydown.esc="close" @blur="close">i</button>
    <Teleport to="body">
      <span v-if="open" class="info-note" role="tooltip" :style="{ left: pos.x + 'px', top: pos.y + 'px', maxWidth: pos.w + 'px' }">{{ text }}</span>
    </Teleport>
  </span>
</template>

<script setup lang="ts">
import { nextTick, reactive, ref, watch } from "vue";
defineProps<{ text: string }>();
const open = ref(false); const pinned = ref(false); const mark = ref<HTMLElement | null>(null);
const pos = reactive({ x: 0, y: 0, w: 320 });
const toggle = () => { pinned.value = !pinned.value; open.value = pinned.value; };
const close = () => { pinned.value = false; open.value = false; };
// placed under the mark, kept inside the window
watch(open, async (on) => {
  if (!on) return;
  await nextTick();
  const r = mark.value?.getBoundingClientRect(); if (!r) return;
  pos.w = Math.min(340, window.innerWidth - 16);
  pos.x = Math.max(8, Math.min(r.left - 12, window.innerWidth - pos.w - 8));
  pos.y = r.bottom + 6;
});
</script>

<style scoped>
.info-mark { @apply inline-flex items-center justify-center w-4 h-4 ml-1 rounded-full border border-rule text-[10px] font-bold text-muted cursor-pointer align-middle leading-none; }
.info-mark:hover, .info-on { @apply border-felt text-accent; }
.info-mark:focus-visible { @apply outline-none ring-2 ring-felt; }
</style>
<style>
.info-note { position: fixed; z-index: 90; padding: 0.5rem 0.65rem; border-radius: 0.6rem; font-size: 0.8rem; line-height: 1.35; font-weight: 400; text-align: left; background: rgb(var(--surface)); color: rgb(var(--ink)); border: 1px solid rgb(var(--rule)); box-shadow: 0 6px 18px rgb(0 0 0 / 0.35); }
</style>
