<template>
  <!-- One window's tabs. A single view has one strip; side by side has two, each above its own result, like two
       browser windows: drag a tab to reorder it, or onto the other strip to show it there. -->
  <div v-if="store.tabs.filter((t) => t.ready).length > 1 || split" class="tabstrip" :class="[split && store.focusWin === win && onResults ? 'strip-key' : '', drag && drag.overWin === win ? 'strip-drop' : '']" role="tablist" :aria-label="split ? (win === 0 ? 'Results in the left window' : 'Results in the right window') : 'Open results'" :data-win="win">
    <span v-if="split" class="strip-name" :title="store.focusWin === win ? 'This window has the keyboard' : 'Click inside this window to give it the keyboard'">{{ win === 0 ? "Left" : "Right" }}<span v-if="store.focusWin === win && onResults" class="strip-keys">keys</span></span>
    <button v-if="split && win === 0 && onResults" class="rtab-new" title="Set up another spot" @click="store.navView = 'builder'">New spot</button>
    <template v-for="t in mine" :key="t.id">
      <span v-if="drag && drag.overWin === win && drag.before === t.id" class="drop-mark" aria-hidden="true"></span>
      <div class="rtab" :class="[shown(t.id) ? 'rtab-on' : '', drag && drag.id === t.id ? 'opacity-40' : '']" :data-tab="t.id">
        <form v-if="renaming === t.id" class="px-1" @submit.prevent="rename(t.id)">
          <input ref="box" v-model="newName" class="rtab-input" maxlength="40" aria-label="Name for this tab" @blur="rename(t.id)" @keydown.esc.prevent="renaming = 0" />
        </form>
        <button v-else class="rtab-name" role="tab" :aria-selected="shown(t.id)" :title="`${t.full ?? t.title}\nDrag to reorder${otherLabel ? ', or onto the other window' : ''}. Double-click to rename.`" @pointerdown="down($event, t.id)" @click="clicked(t.id)" @dblclick="startRename(t.id, t.title)"><span v-if="t.kind === 'three'" class="rtab-3" title="Three players">3</span>{{ t.title }}</button>
        <button v-if="canBeside(t.id)" class="rtab-x" :title="split ? `Move “${t.title}” to the ${win === 0 ? 'right' : 'left'} window` : `Show “${t.title}” beside the result on screen`" :aria-label="split ? `Move ${t.title} to the other window` : `Show ${t.title} beside the result on screen`" @click="$emit('beside', t.id)">{{ split ? (win === 0 ? "→" : "←") : "◫" }}</button>
        <button class="rtab-x" :title="`Close “${t.title}”. Save it to the library first if you want to keep it.`" :aria-label="`Close ${t.title}`" @click="$emit('close', t.id)">×</button>
      </div>
    </template>
    <span v-if="drag && drag.overWin === win && drag.before === 0" class="drop-mark" aria-hidden="true"></span>
    <button v-if="split && win === 1 && onResults" class="ml-auto text-xs font-bold text-accent underline whitespace-nowrap" @click="$emit('beside', 0)">Back to one result</button>
    <span v-else-if="!split && mine.length > 1 && onResults && !store.proMode" class="ml-auto text-xs text-muted whitespace-nowrap">drag a tab to reorder · ◫ puts a result beside this one · double-click to rename</span>
    <!-- what is being dragged, following the pointer -->
    <Teleport to="body"><div v-if="drag && drag.moved" class="drag-ghost" :style="{ left: drag.x + 12 + 'px', top: drag.y + 8 + 'px' }">{{ drag.title }}</div></Teleport>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref } from "vue";
import { useStore } from "../store";
const store = useStore();
const props = defineProps<{ /** 0 = the left (or only) window, 1 = the right */ win: 0 | 1 }>();
const emit = defineEmits<{ (e: "show", id: number): void; (e: "close", id: number): void; (e: "beside", id: number): void; (e: "move", id: number, win: 0 | 1, before: number): void }>();
const onResults = computed(() => store.navView === "guided");
const split = computed(() => store.tabs.some((t) => t.ready && t.win === 1));
const mine = computed(() => store.tabs.filter((t) => t.ready && t.win === props.win));
const otherLabel = computed(() => split.value);
const shown = (id: number) => onResults.value && id === store.shown[props.win];
// a result can go beside another when it would not leave its own window empty, or is not the one on screen
const canBeside = (id: number) => (split.value ? true : store.tabs.filter((t) => t.ready).length > 1 && id !== store.shown[0]);

// a tab is renamed in place: double-click, type, Enter (Esc leaves it as it was)
const renaming = ref(0); const newName = ref(""); const box = ref<HTMLInputElement[] | null>(null);
async function startRename(id: number, now: string) { renaming.value = id; newName.value = now; await nextTick(); box.value?.[0]?.select(); }
function rename(id: number) {
  if (renaming.value !== id) return;
  const name = newName.value.trim(); const t = store.tabs.find((x) => x.id === id);
  if (t && name) t.title = name;
  renaming.value = 0;
}

// ---- dragging a tab: within a strip to reorder, onto the other strip to move it to that window.
// Done with pointer events, not the browser's own drag and drop, which the desktop shell swallows on Windows.
const drag = ref<{ id: number; title: string; x0: number; y0: number; x: number; y: number; moved: boolean; overWin: 0 | 1 | -1; before: number } | null>(null);
let dragged = false; // the pointer went far enough to count as a drag, so the click that follows is not a click
function down(e: PointerEvent, id: number) {
  if (e.button !== 0) return;
  const t = store.tabs.find((x) => x.id === id); if (!t) return;
  dragged = false;
  drag.value = { id, title: t.title, x0: e.clientX, y0: e.clientY, x: e.clientX, y: e.clientY, moved: false, overWin: -1, before: 0 };
  window.addEventListener("pointermove", move); window.addEventListener("pointerup", up, { once: true }); window.addEventListener("keydown", esc);
}
function move(e: PointerEvent) {
  const d = drag.value; if (!d) return;
  d.x = e.clientX; d.y = e.clientY;
  if (!d.moved && Math.hypot(d.x - d.x0, d.y - d.y0) < 6) return;
  d.moved = true; dragged = true;
  // which strip is under the pointer, and which tab it would go before (0 = the end). A strip's own result below it counts too.
  const strips = Array.from(document.querySelectorAll<HTMLElement>(".tabstrip[data-win]"));
  let over: HTMLElement | undefined = strips.find((s) => { const r = s.getBoundingClientRect(); return d.x >= r.left && d.x <= r.right && d.y >= r.top - 8 && d.y <= r.bottom + 60; });
  if (!over && strips.length === 2) over = strips.find((s) => { const r = s.getBoundingClientRect(); return d.x >= r.left && d.x <= r.right; });
  // in a single view, the right half of the results opens the second window
  const single = strips.length === 1; const half = window.innerWidth / 2;
  if (single && d.y > strips[0].getBoundingClientRect().bottom + 60) { d.overWin = d.x > half ? 1 : 0; d.before = 0; return; }
  if (!over) { d.overWin = -1; return; }
  d.overWin = Number(over.dataset.win) as 0 | 1; d.before = 0;
  for (const el of Array.from(over.querySelectorAll<HTMLElement>(".rtab[data-tab]"))) { const r = el.getBoundingClientRect(); if (d.x < r.left + r.width / 2) { d.before = Number(el.dataset.tab); break; } }
}
function finish() { window.removeEventListener("pointermove", move); window.removeEventListener("keydown", esc); drag.value = null; }
function up() {
  const d = drag.value; finish();
  if (!d || !d.moved || d.overWin < 0) return;
  // dropped where it already is: nothing to do
  const list = store.tabs.filter((t) => t.ready && t.win === d.overWin); const i = list.findIndex((t) => t.id === d.id);
  if (i >= 0 && (d.before === d.id || (d.before === 0 ? i === list.length - 1 : list[i + 1]?.id === d.before))) return;
  emit("move", d.id, d.overWin as 0 | 1, d.before);
}
function esc(e: KeyboardEvent) { if (e.key === "Escape") { window.removeEventListener("pointerup", up); finish(); } }
function clicked(id: number) { if (dragged) { dragged = false; return; } emit("show", id); }
onBeforeUnmount(finish);
</script>

<style scoped>
.tabstrip { @apply flex items-end gap-1 h-8 px-3 pt-1 bg-paper text-ink font-body border-b border-rule overflow-x-auto select-none; }
.strip-key { box-shadow: inset 0 3px 0 rgb(var(--gold)); }
.strip-drop { @apply bg-felt-light; }
.strip-name { @apply self-center mr-1 text-[11px] font-bold uppercase tracking-wide text-muted whitespace-nowrap; }
.strip-key .strip-name { @apply text-accent; }
.strip-keys { @apply ml-1 px-1 rounded bg-felt text-onfelt normal-case tracking-normal text-[10px]; }
.rtab { @apply flex items-center max-w-[22rem] rounded-t-lg border border-transparent text-sm text-muted; }
.rtab-on { @apply bg-surface border-rule border-b-transparent text-ink font-bold; }
.rtab-name { @apply px-2.5 py-1 truncate hover:text-ink cursor-grab; touch-action: none; }
.rtab-input { @apply w-40 h-6 px-1.5 py-0 text-sm rounded border-felt bg-surface text-ink focus:ring-felt focus:border-felt; }
.rtab-new { @apply self-center mr-2 px-2.5 py-0.5 rounded-lg border border-rule bg-surface text-sm font-bold text-ink hover:border-felt whitespace-nowrap; }
.rtab-3 { @apply inline-block mr-1.5 px-1 rounded bg-felt text-onfelt text-[10px] font-bold align-middle; }
.rtab-x { @apply px-1.5 py-1 text-muted hover:text-accent; }
.drop-mark { @apply self-stretch w-0.5 my-1 rounded bg-felt shrink-0; }
button:focus-visible { @apply outline-none ring-2 ring-felt; }
</style>
<style>
.drag-ghost { position: fixed; z-index: 100; pointer-events: none; padding: 0.2rem 0.6rem; border-radius: 0.5rem; font-size: 0.8rem; font-weight: 700; background: rgb(var(--surface)); color: rgb(var(--ink)); border: 1px solid rgb(var(--felt)); box-shadow: 0 4px 14px rgb(0 0 0 / 0.35); white-space: nowrap; }
</style>
