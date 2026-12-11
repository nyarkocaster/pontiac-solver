<template>
  <div class="settings bg-paper text-ink font-body" role="dialog" aria-label="Settings" data-settings @keydown.esc.stop="emit('close')">
    <div class="flex items-center">
      <h2 class="font-display font-extrabold text-xl flex-1">Settings</h2>
      <button class="text-sm text-muted underline" @click="emit('close')">Close</button>
    </div>

    <section>
      <h3>Look</h3>
      <div class="seg" role="group" aria-label="Look">
        <button :aria-pressed="store.theme === 'light'" :class="store.theme === 'light' ? 'seg-on' : ''" data-look="light" @click="setTheme('light')">Light page</button>
        <button :aria-pressed="store.theme === 'dark'" :class="store.theme === 'dark' ? 'seg-on' : ''" data-look="dark" @click="setTheme('dark')">Night page</button>
      </div>
    </section>

    <section>
      <h3>Chart colours</h3>
      <div class="space-y-1.5" role="radiogroup" aria-label="Chart colours">
        <button v-for="c in COLOUR_SETS" :key="c.id" class="opt" :class="colourSet === c.id ? 'opt-on' : ''" role="radio" :aria-checked="colourSet === c.id" :data-colours="c.id" @click="setColours(c.id)">
          <span class="flex-1 min-w-0 text-left"><b class="block">{{ c.name }}</b><span class="block text-xs text-muted">{{ c.note }}</span></span>
          <span class="swatch" aria-hidden="true"><i v-for="(col, i) in strip(c.id)" :key="i" :style="{ background: col }"></i></span>
        </button>
      </div>
      <p class="text-xs text-muted mt-1.5">In order: check or call, three bets from small to large, fold.</p>
    </section>

    <section>
      <h3>Pro view</h3>
      <button class="opt" :class="store.proMode ? 'opt-on' : ''" role="switch" :aria-checked="store.proMode" data-pro @click="setPro(!store.proMode)">
        <span class="flex-1 text-left"><b class="block">Pro view is {{ store.proMode ? "on" : "off" }}</b><span class="block text-xs text-muted">Hides the explanations and packs the panels tighter.</span></span>
        <span class="tog" :class="store.proMode ? 'tog-on' : ''"><i></i></span>
      </button>
    </section>

    <section>
      <h3>When a long solve finishes</h3>
      <div class="seg" role="group" aria-label="Finished-solve sound">
        <button v-for="k in SOUNDS" :key="k.id" :aria-pressed="store.soundKind === k.id" :class="store.soundKind === k.id ? 'seg-on' : ''" :data-sound="k.id" @click="setSound(k.id)">{{ k.name }}</button>
      </div>
      <p class="text-xs text-muted mt-1.5">Picking one plays it once. It sounds after solves of 20 seconds or more, or when the window is in the background.</p>
    </section>
  </div>
</template>

<script setup lang="ts">
// Everything that is a standing choice about how the program looks and sounds, in one place (it used to be four
// buttons in the menu bar). Each choice is kept on this computer.
import { useStore } from "../store";
import { playSound, type SoundKind } from "../guided/done";
import { COLOUR_SETS, PALETTES, colourSet, setColours, type ColourSet } from "../guided/palette";

const emit = defineEmits<{ (e: "close"): void }>();
const store = useStore();
const keep = (k: string, v: string) => { try { localStorage.setItem(k, v); } catch { /* not remembered */ } };
function setTheme(t: "light" | "dark") { store.theme = t; keep("pontiac-theme", t); document.documentElement.classList.toggle("dark", t === "dark"); }
function setPro(on: boolean) { store.proMode = on; keep("pontiac-pro", on ? "on" : "off"); document.documentElement.classList.toggle("pro", on); }
const SOUNDS: { id: SoundKind; name: string }[] = [{ id: "chime", name: "Chime" }, { id: "lock", name: "Lock opening" }, { id: "off", name: "Silent" }];
function setSound(k: SoundKind) { store.soundKind = k; store.soundOn = k !== "off"; keep("pontiac-sound", k === "chime" ? "on" : k); playSound(k); }
const strip = (id: ColourSet) => { const p = PALETTES[id]; return [p.passive, p.bets[0], p.bets[2], p.bets[4], p.fold]; };
</script>

<style scoped>
.settings { @apply absolute right-2 top-full mt-1.5 z-50 w-[25rem] max-h-[calc(100vh-4rem)] overflow-y-auto rounded-xl border border-rule p-4 text-sm; box-shadow: 0 0 0 1px rgb(var(--ink) / 0.25); }
section { @apply mt-4; }
h3 { @apply font-bold mb-1.5; }
.seg { @apply inline-flex rounded-lg border border-rule overflow-hidden; }
.seg button { @apply px-3 py-1.5 font-semibold bg-surface border-r border-rule last:border-r-0; }
.seg .seg-on { @apply bg-felt text-onfelt; }
.opt { @apply w-full flex items-center gap-3 rounded-lg border border-rule bg-surface px-3 py-2; }
.opt-on { @apply border-felt; box-shadow: inset 3px 0 0 rgb(var(--gold)); }
.swatch { @apply inline-flex rounded overflow-hidden border border-rule shrink-0; }
.swatch i { @apply block w-5 h-6; }
.tog { @apply relative inline-block w-9 h-5 rounded-full bg-rule shrink-0; }
.tog i { @apply absolute top-0.5 left-0.5 w-4 h-4 rounded-full bg-surface; transition: left 0.2s ease; }
.tog-on { background: rgb(var(--gold-hi)); }
.tog-on i { @apply left-[1.125rem]; }
</style>
