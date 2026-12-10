<template>
  <nav
    class="metal-bar sticky flex top-0 z-30 w-full h-10 shadow-lg px-4 justify-center text-gray-50 font-body"
  >
    <div class="busy-bar" :class="activity.busy && !activity.solve ? 'on' : ''" aria-hidden="true"></div>
    <div class="grid w-full h-full items-stretch" style="grid-template-columns: minmax(max-content, 1fr) auto minmax(max-content, 1fr)">
      <div class="flex items-center order-1">
        <div class="pr-3 whitespace-nowrap">
          <span class="chrome-text text-lg font-display font-extrabold tracking-tight">Lockpick</span><span class="ml-1 text-xs font-bold tracking-wide" style="color: #c9a13d">GTO</span>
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
        <button class="flex px-3 h-full items-center text-sm font-semibold transition-colors hover:bg-white/10" :class="store.proMode ? 'text-white' : 'text-gray-400'" :aria-pressed="store.proMode" :title="store.proMode ? 'Pro mode is on: explanations are hidden and panels are packed tighter. Click to bring the explanations back.' : 'Pro mode: hide the explanations and pack the panels tighter'" @click="togglePro">
          Pro<span class="ml-1.5 inline-block w-7 h-3.5 rounded-full relative transition-colors" :class="store.proMode ? 'bg-felt' : 'bg-white/20'"><span class="absolute top-0.5 w-2.5 h-2.5 rounded-full bg-white transition-all" :class="store.proMode ? 'left-4' : 'left-0.5'"></span></span>
        </button>
        <button class="flex px-3 h-full items-center text-sm font-semibold transition-colors hover:bg-white/10" :class="store.soundKind === 'off' ? 'text-gray-400' : 'text-white'" :title="`The sound played when a long solve finishes: ${SOUND_NAME[store.soundKind]}. Click to change it; the new one is played once.`" :aria-label="`Finished-solve sound: ${SOUND_NAME[store.soundKind]}`" @click="nextSound">
          <component :is="store.soundKind === 'off' ? SpeakerXMarkIcon : SpeakerWaveIcon" class="w-5 h-5" />
          <span class="pl-1.5 hidden 2xl:inline">{{ SOUND_SHORT[store.soundKind] }}</span>
        </button>
        <button class="flex px-3 items-center font-semibold transition-colors hover:bg-white/10" :class="colourSafe ? 'text-white' : 'text-gray-400'" :aria-pressed="colourSafe" :title="colourSafe ? 'Colour-blind-safe colours are on: blue, green, yellow, orange and purple for the actions, and suits that stay apart. Click for the usual colours.' : 'Switch to colour-blind-safe colours: actions and suits in colours that stay apart without telling red from green'" @click="toggleColours">
          <EyeIcon class="w-5 h-5" />
          <span class="pl-1.5 text-sm hidden 2xl:inline">{{ colourSafe ? "Safe colours" : "Colours" }}</span>
        </button>
        <button class="flex px-3 items-center font-semibold transition-colors hover:bg-white/10" :title="store.theme === 'dark' ? 'Switch to the light look' : 'Switch to the dark look'" @click="toggleTheme">
          <component :is="store.theme === 'dark' ? SunIcon : MoonIcon" class="w-5 h-5" />
          <span class="pl-2 text-sm hidden 2xl:inline">{{ store.theme === "dark" ? "Light" : "Dark" }}</span>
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
          :class="'flex relative px-2.5 xl:px-4 whitespace-nowrap items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'builder' ? 'nav-on text-white' : '')"
          @click="store.navView = 'builder'"
        >
          <AcademicCapIcon class="w-6 h-6" />
          <span class="pl-2 xl:pl-3">Study a spot</span>
        </button>
        <button
          v-if="store.lastResult"
          :class="'flex relative px-2.5 xl:px-4 whitespace-nowrap items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'guided' || store.navView === 'threeway' ? 'nav-on text-white' : '')"
          @click="store.navView = store.lastResult"
        >
          <ChartBarIcon class="w-6 h-6" />
          <span class="pl-2 xl:pl-3">Result</span>
        </button>
        <button
          :class="'flex relative px-2.5 xl:px-4 whitespace-nowrap items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'library' ? 'nav-on text-white' : '')"
          @click="store.navView = 'library'"
        >
          <BookmarkIcon class="w-6 h-6" />
          <span class="pl-2 xl:pl-3">Library</span>
        </button>
        <button
          :class="'flex relative px-2.5 xl:px-4 whitespace-nowrap items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'practice' ? 'nav-on text-white' : '')"
          @click="store.navView = 'practice'"
        >
          <PuzzlePieceIcon class="w-6 h-6" />
          <span class="pl-2 xl:pl-3">Practice</span>
        </button>
        <button
          :class="'flex relative px-2.5 xl:px-4 whitespace-nowrap items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'pushfold' ? 'nav-on text-white' : '')"
          @click="store.navView = 'pushfold'"
        >
          <BoltIcon class="w-6 h-6" />
          <span class="pl-2 xl:pl-3">Tools</span>
        </button>
        <button
          :class="'flex relative px-2.5 xl:px-4 whitespace-nowrap items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'about' ? 'nav-on text-white' : '')"
          @click="store.navView = 'about'"
        >
          <InformationCircleIcon class="w-6 h-6" />
          <span class="pl-2 xl:pl-3">About</span>
        </button>
      </div>
    </div>
  </nav>
</template>

<script setup lang="ts">
import { watch } from "vue";
import { useStore } from "../store";
import { activity } from "../guided/activity";
import { playSound, type SoundKind } from "../guided/done";
import { PuzzlePieceIcon, ComputerDesktopIcon, ChartBarIcon, AcademicCapIcon, InformationCircleIcon, BoltIcon, SunIcon, MoonIcon, BookmarkIcon, SpeakerWaveIcon, SpeakerXMarkIcon, EyeIcon } from "@heroicons/vue/24/solid";
import { colourSafe, toggleColours, applyColours } from "../guided/palette";

const store = useStore();
const applyTheme = () => { document.documentElement.classList.toggle("dark", store.theme === "dark"); };
const toggleTheme = () => { store.theme = store.theme === "dark" ? "light" : "dark"; try { localStorage.setItem("pontiac-theme", store.theme); } catch { /* not remembered */ } applyTheme(); };
const applyPro = () => { document.documentElement.classList.toggle("pro", store.proMode); };
const togglePro = () => { store.proMode = !store.proMode; try { localStorage.setItem("pontiac-pro", store.proMode ? "on" : "off"); } catch { /* not remembered */ } applyPro(); };
const SOUND_NAME: Record<SoundKind, string> = { chime: "a chime", engine: "an engine starting up", off: "nothing" };
const SOUND_SHORT: Record<SoundKind, string> = { chime: "Chime", engine: "Engine", off: "Silent" };
function nextSound() {
  const kind: SoundKind = store.soundKind === "chime" ? "engine" : store.soundKind === "engine" ? "off" : "chime";
  store.soundKind = kind; store.soundOn = kind !== "off";
  try { localStorage.setItem("pontiac-sound", kind === "chime" ? "on" : kind); } catch { /* not remembered */ }
  playSound(kind);
}
applyTheme();
applyPro();
applyColours();
watch(() => activity.busy || !!activity.solve, (on) => document.documentElement.classList.toggle("is-busy", on));
</script>

<style scoped>
/* a fixed width at each window size: the figures change inside it and nothing around it moves */
.solve-slot { @apply w-[5.25rem] xl:w-[9.5rem] 2xl:w-[17rem] shrink-0; }
.solve-pill { @apply flex items-center gap-2 px-2.5 h-7 w-full rounded-full text-sm font-semibold text-white bg-white/10 border border-white/20 hover:bg-white/20 whitespace-nowrap overflow-hidden; }
.nav-on { background: linear-gradient(180deg, rgb(var(--felt-hi)), rgb(var(--felt-dark))); box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.2); }
</style>
