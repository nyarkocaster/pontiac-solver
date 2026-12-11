<template>
  <nav
    class="metal-bar sticky flex top-0 z-30 w-full h-10 shadow-lg px-4 justify-center text-gray-50 font-body"
  >
    <div class="busy-bar" :class="activity.busy && !activity.solve ? 'on' : ''" aria-hidden="true"></div>
    <div class="grid w-full h-full items-stretch" style="grid-template-columns: minmax(max-content, 1fr) auto minmax(max-content, 1fr)">
      <div class="flex items-center order-1">
        <div class="pr-3 whitespace-nowrap">
          <img src="/favicon.png" alt="" class="inline-block align-middle w-6 h-6 mr-2 -mt-0.5 rounded-md ring-1 ring-white/15" /><span class="chrome-text text-lg font-display font-extrabold tracking-tight">Lockpick</span><span class="ml-1 text-xs font-bold tracking-wide" style="color: #c9a13d">GTO</span>
          <span class="pl-2 font-semibold text-gray-400">beta</span>
        </div>
        <!-- the slot is always there, so the page buttons do not move when a solve starts -->
        <div class="solve-slot">
          <button v-if="activity.solve" class="solve-pill" :title="`${activity.solve.label}. ${activity.solve.detail} Click to see it.`" @click="store.navView = activity.solve.view ?? 'builder'; activity.solve.open?.()">
            <span class="thinking" aria-hidden="true"><i></i><i></i><i></i></span>
            <span class="hidden 2xl:inline truncate">{{ activity.solve.label }}</span>
            <span class="tabular-nums opacity-90 ml-auto">{{ Math.round(activity.solve.pct) }}%<span class="hidden 2xl:inline"> · {{ activity.solve.clock }}</span></span>
          </button>
        </div>
      </div>

      <div class="flex justify-end h-full items-center order-3">
        <button class="flex px-3 h-full items-center font-semibold transition-colors hover:bg-white/10" :class="settingsOpen ? 'nav-on text-white' : ''" :aria-expanded="settingsOpen" title="Settings: the look, chart colours, Pro view and the finished-solve sound" data-settings-open @click.stop="settingsOpen = !settingsOpen">
          <Cog6ToothIcon class="w-5 h-5" />
          <span class="pl-2 text-sm">Settings</span>
          <span v-if="store.proMode" class="ml-2 text-[10px] font-bold tracking-wide px-1.5 py-0.5 rounded" style="background: #c9a13d; color: #1e1d1b">PRO</span>
        </button>
        <a
          href="https://github.com/nyarkocaster/pontiac-solver"
          class="flex px-3 h-full items-center font-semibold hover:bg-slate-700" title="The project on GitHub"
          target="_blank"
        >
          <img
            src="../assets/GitHub-Mark-Light-32px.png"
            class="inline-block w-5 h-5 xl:mr-2.5"
          />
          <span class="hidden 2xl:inline">GitHub</span>
        </a>
      </div>

      <div class="flex h-full gap-0.5 xl:gap-1.5 justify-center order-2">
        <button
          :class="'flex relative px-2.5 xl:px-3 whitespace-nowrap items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'builder' ? 'nav-on text-white' : '')"
          @click="store.navView = 'builder'"
        >
          <AcademicCapIcon class="w-6 h-6" />
          <span class="pl-2 xl:pl-3">Study a spot</span>
        </button>
        <button
          v-if="store.lastResult"
          :class="'flex relative px-2.5 xl:px-3 whitespace-nowrap items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'guided' || store.navView === 'threeway' ? 'nav-on text-white' : '')"
          @click="store.navView = store.lastResult"
        >
          <ChartBarIcon class="w-6 h-6" />
          <span class="pl-2 xl:pl-3">Result</span>
        </button>
        <button
          :class="'flex relative px-2.5 xl:px-3 whitespace-nowrap items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'library' ? 'nav-on text-white' : '')"
          @click="store.navView = 'library'"
        >
          <BookmarkIcon class="w-6 h-6" />
          <span class="pl-2 xl:pl-3">Library</span>
        </button>
        <button
          :class="'flex relative px-2.5 xl:px-3 whitespace-nowrap items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'practice' ? 'nav-on text-white' : '')"
          @click="store.navView = 'practice'"
        >
          <PuzzlePieceIcon class="w-6 h-6" />
          <span class="pl-2 xl:pl-3">Practice</span>
        </button>
        <button
          :class="'flex relative px-2.5 xl:px-3 whitespace-nowrap items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'pushfold' ? 'nav-on text-white' : '')"
          @click="store.navView = 'pushfold'"
        >
          <BoltIcon class="w-6 h-6" />
          <span class="pl-2 xl:pl-3">Tools</span>
        </button>
        <button
          :class="'flex relative px-2.5 xl:px-3 whitespace-nowrap items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'about' ? 'nav-on text-white' : '')"
          @click="store.navView = 'about'"
        >
          <InformationCircleIcon class="w-6 h-6" />
          <span class="pl-2 xl:pl-3">About</span>
        </button>
      </div>
    </div>
    <SettingsPanel v-if="settingsOpen" @close="settingsOpen = false" />
  </nav>
</template>

<script setup lang="ts">
import { watch, ref, onMounted, onBeforeUnmount } from "vue";
import { useStore } from "../store";
import { activity } from "../guided/activity";
import { PuzzlePieceIcon, ComputerDesktopIcon, ChartBarIcon, AcademicCapIcon, InformationCircleIcon, BoltIcon, BookmarkIcon, Cog6ToothIcon } from "@heroicons/vue/24/solid";
import { applyColours } from "../guided/palette";
import SettingsPanel from "./SettingsPanel.vue";

const store = useStore();
const applyTheme = () => { document.documentElement.classList.toggle("dark", store.theme === "dark"); };
const applyPro = () => { document.documentElement.classList.toggle("pro", store.proMode); };
// Settings opens under the bar; a click anywhere else, or Esc, closes it
const settingsOpen = ref(false);
const outside = (e: MouseEvent) => { if (settingsOpen.value && !(e.target as HTMLElement)?.closest?.("[data-settings], [data-settings-open]")) settingsOpen.value = false; };
const esc = (e: KeyboardEvent) => { if (e.key === "Escape" && settingsOpen.value) settingsOpen.value = false; };
onMounted(() => { window.addEventListener("mousedown", outside); window.addEventListener("keydown", esc); });
onBeforeUnmount(() => { window.removeEventListener("mousedown", outside); window.removeEventListener("keydown", esc); });
applyTheme();
applyPro();
applyColours();
watch(() => activity.busy || !!activity.solve, (on) => document.documentElement.classList.toggle("is-busy", on));
</script>

<style scoped>
/* a fixed width at each window size: the figures change inside it and nothing around it moves */
.solve-slot { @apply w-[5.25rem] xl:w-[9.5rem] 2xl:w-[17rem] shrink-0; }
.solve-pill { @apply flex items-center gap-2 px-2.5 h-7 w-full rounded-full text-sm font-semibold text-white bg-white/10 border border-white/20 hover:bg-white/20 whitespace-nowrap overflow-hidden; }
.nav-on { background: rgb(255 255 255 / 0.06); }
</style>
