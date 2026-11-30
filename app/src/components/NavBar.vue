<template>
  <nav
    class="metal-bar sticky flex top-0 z-30 w-full h-10 shadow-lg px-4 justify-center text-gray-50 font-body"
  >
    <div class="flex relative w-full">
      <div class="flex items-center z-10">
        <div class="px-4">
          <span class="chrome-text text-lg font-display font-extrabold tracking-tight">Pontiac Solver</span>
          <span class="pl-2 font-semibold text-gray-400">beta</span>
        </div>
      </div>

      <div class="flex ml-auto h-full items-center z-10">
        <button class="flex px-3 h-full items-center text-sm font-semibold transition-colors hover:bg-white/10" :class="store.proMode ? 'text-white' : 'text-gray-400'" :aria-pressed="store.proMode" :title="store.proMode ? 'Pro mode is on: explanations are hidden and panels are packed tighter. Click to bring the explanations back.' : 'Pro mode: hide the explanations and pack the panels tighter'" @click="togglePro">
          Pro<span class="ml-1.5 inline-block w-7 h-3.5 rounded-full relative transition-colors" :class="store.proMode ? 'bg-felt' : 'bg-white/20'"><span class="absolute top-0.5 w-2.5 h-2.5 rounded-full bg-white transition-all" :class="store.proMode ? 'left-4' : 'left-0.5'"></span></span>
        </button>
        <button class="flex px-3 items-center font-semibold transition-colors hover:bg-white/10" :title="store.theme === 'dark' ? 'Switch to the light look' : 'Switch to the dark look'" @click="toggleTheme">
          <component :is="store.theme === 'dark' ? SunIcon : MoonIcon" class="w-5 h-5" />
          <span class="pl-2 text-sm">{{ store.theme === "dark" ? "Light" : "Dark" }}</span>
        </button>
        <a
          href="https://github.com/nyarkocaster/pontiac-solver"
          class="flex px-4 h-full items-center font-semibold hover:bg-slate-700"
          target="_blank"
        >
          <img
            src="../assets/GitHub-Mark-Light-32px.png"
            class="inline-block w-5 h-5 mr-2.5"
          />
          GitHub
        </a>
      </div>

      <div
        class="flex absolute w-full h-full left-0 top-0 gap-3 justify-center"
      >
        <button
          :class="'flex relative w-40 items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'builder' ? 'nav-on text-white' : '')"
          @click="store.navView = 'builder'"
        >
          <AcademicCapIcon class="w-6 h-6" />
          <span class="pl-3">Study a spot</span>
        </button>
        <button
          v-if="store.lastResult"
          :class="'flex relative w-36 items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'guided' || store.navView === 'threeway' ? 'nav-on text-white' : '')"
          @click="store.navView = store.lastResult"
        >
          <ChartBarIcon class="w-6 h-6" />
          <span class="pl-3">Result</span>
        </button>
        <button
          :class="'flex relative w-36 items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'library' ? 'nav-on text-white' : '')"
          @click="store.navView = 'library'"
        >
          <BookmarkIcon class="w-6 h-6" />
          <span class="pl-3">Library</span>
        </button>
        <button
          :class="'flex relative w-36 items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'pushfold' ? 'nav-on text-white' : '')"
          @click="store.navView = 'pushfold'"
        >
          <BoltIcon class="w-6 h-6" />
          <span class="pl-3">Preflop</span>
        </button>
        <button
          :class="'flex relative w-32 items-center justify-center font-semibold transition-colors hover:bg-white/10 hover:text-white ' + (store.navView === 'about' ? 'nav-on text-white' : '')"
          @click="store.navView = 'about'"
        >
          <InformationCircleIcon class="w-6 h-6" />
          <span class="pl-3">About</span>
        </button>
      </div>
    </div>
  </nav>
</template>

<script setup lang="ts">
import { useStore } from "../store";
import { ComputerDesktopIcon, ChartBarIcon, AcademicCapIcon, InformationCircleIcon, BoltIcon, SunIcon, MoonIcon, BookmarkIcon } from "@heroicons/vue/24/solid";

const store = useStore();
const applyTheme = () => { document.documentElement.classList.toggle("dark", store.theme === "dark"); };
const toggleTheme = () => { store.theme = store.theme === "dark" ? "light" : "dark"; try { localStorage.setItem("pontiac-theme", store.theme); } catch { /* not remembered */ } applyTheme(); };
const applyPro = () => { document.documentElement.classList.toggle("pro", store.proMode); };
const togglePro = () => { store.proMode = !store.proMode; try { localStorage.setItem("pontiac-pro", store.proMode ? "on" : "off"); } catch { /* not remembered */ } applyPro(); };
applyTheme();
applyPro();
</script>

<style scoped>
.nav-on { background: linear-gradient(180deg, rgb(var(--felt-hi)), rgb(var(--felt-dark))); box-shadow: inset 0 1px 0 rgb(255 255 255 / 0.2); }
</style>
