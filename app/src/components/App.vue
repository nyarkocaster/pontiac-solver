<template>
  <div class="min-w-[1080px]" :style="{ height: clientHeight + 'px' }">
    <NavBar />

    <div v-show="store.navView === 'builder'" style="height: calc(100% - 2.5rem)">
      <SpotBuilder :run2="run2" :run3="run3" :preview2="preview2" :preview3="preview3" :quick-flop="quickFlop" @done="showResult" />
    </div>

    <div v-show="store.navView === 'guided' || store.navView === 'threeway'" class="flex flex-col" style="height: calc(100% - 2.5rem)">
      <ResultTabs @show="showTab" @close="closeTab" @beside="beside" @three="store.navView = 'threeway'; store.lastResult = 'threeway'" />
      <div v-show="store.navView === 'guided'" class="flex-1 min-h-0 flex">
        <div
          v-for="t in store.tabs" v-show="t.ready && (t.id === store.activeTab || t.id === store.splitTab)" :key="t.id"
          class="h-full min-w-0" :class="[store.splitTab ? 'w-1/2' : 'w-full', store.splitTab && t.id === store.activeTab ? 'pane-key' : '']"
          @pointerdown.capture="takeKeys(t.id)"
        >
          <GuidedStudy :ref="(el) => setPane(t.id, el)" :slot="t.id" :active="store.navView === 'guided' && t.id === store.activeTab" :narrow="!!store.splitTab" :open-new="openNew" @new="store.navView = 'builder'" />
        </div>
        <div v-if="!store.tabs.some((t) => t.ready)" class="w-full h-full"><GuidedStudy :slot="0" :active="false" @new="store.navView = 'builder'" /></div>
      </div>
      <div v-show="store.navView === 'threeway'" class="flex-1 min-h-0">
        <ThreeWayRiver ref="threeway" @new="store.navView = 'builder'" />
      </div>
    </div>
    <!-- never shown: does the estimates and the flop report's quick solves, away from the open results -->
    <div v-show="false"><GuidedStudy ref="scratch" :slot="0" :active="false" /></div>

    <div v-show="store.navView === 'library'" style="height: calc(100% - 2.5rem)">
      <Library :active="store.navView === 'library'" :open2="open2" :open3="run3" :open3saved="open3saved" @done="showResult" />
    </div>

    <div v-show="store.navView === 'pushfold'" style="height: calc(100% - 2.5rem)">
      <PushFold />
    </div>

    <div v-if="store.navView === 'about'" style="height: calc(100% - 2.5rem)">
      <AboutPage />
    </div>
  </div>
</template>

<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import { useStore } from "../store";

import NavBar from "./NavBar.vue";
import ResultTabs from "./ResultTabs.vue";
import { slotDrop, slotPark } from "../guided/api";
import { memory, refreshMemory } from "../guided/memory";
import { SUIT_SYMBOL, cardStr } from "../guided/data";
import AboutPage from "./AboutPage.vue";
import GuidedStudy from "./guided/GuidedStudy.vue";
import ThreeWayRiver from "./guided/ThreeWayRiver.vue";
import PushFold from "./guided/PushFold.vue";
import Library from "./guided/Library.vue";
import type { LibraryEntry } from "../guided/api";
import SpotBuilder, { type Solve2, type Solve3 } from "./guided/SpotBuilder.vue";

type Pane = InstanceType<typeof GuidedStudy>;
const scratch = ref<Pane | null>(null);
const threeway = ref<InstanceType<typeof ThreeWayRiver> | null>(null);
const fail = { ok: false, error: "The solver screen is not ready yet. Try again." };

// ---- two-player results open as tabs; each tab's solve lives in its own backend slot
const MAX_TABS = 6;
const panes: Record<number, Pane> = {};
const setPane = (id: number, el: unknown) => { if (el) panes[id] = el as Pane; else delete panes[id]; };
const onScreen = (id: number) => id === store.activeTab || id === store.splitTab;
/** Puts every result that is not on screen aside on disk, so only what is looked at holds memory. */
async function parkHidden(all = false) {
  await Promise.all(store.tabs.filter((t) => t.ready && (all || !onScreen(t.id))).map((t) => slotPark(t.id).catch(() => undefined)));
  await refreshMemory();
}
function closeTab(id: number) {
  store.tabs = store.tabs.filter((t) => t.id !== id);
  void slotDrop(id).then(refreshMemory).catch(() => undefined);
  if (store.splitTab === id) store.splitTab = 0;
  if (store.activeTab === id) { store.activeTab = store.splitTab || store.tabs.filter((t) => t.ready).slice(-1)[0]?.id || 0; if (store.activeTab === store.splitTab) store.splitTab = 0; }
  if (!store.activeTab) {
    if (store.lastResult === "guided") store.lastResult = store.threeOpen ? "threeway" : "";
    if (store.navView === "guided") store.navView = store.threeOpen ? "threeway" : "builder";
  }
}
function showTab(id: number) {
  if (id !== store.splitTab) store.activeTab = id; else [store.activeTab, store.splitTab] = [id, store.activeTab];
  store.lastResult = "guided"; store.navView = "guided";
  void parkHidden();
}
/** Shows a result beside the one on screen; 0 goes back to one result. */
function beside(id: number) { store.splitTab = id; store.lastResult = "guided"; store.navView = "guided"; void parkHidden(); }
/** In a side-by-side view the result last clicked takes the keyboard. */
function takeKeys(id: number) { if (store.splitTab === id) [store.activeTab, store.splitTab] = [id, store.activeTab]; }
const short = (t: string) => (t.length > 46 ? t.slice(0, 44).trimEnd() + "…" : t);
/** Opens a new tab, runs `fill` on its screen, and keeps the tab only if that worked. */
async function inNewTab(title: string, fill: (p: Pane) => Promise<{ ok: boolean; error: string }>) {
  await parkHidden(true); // a solve gets all the memory there is; the open results wait on disk
  while (store.tabs.length >= MAX_TABS) { const old = store.tabs.find((t) => !onScreen(t.id)) ?? store.tabs[0]; closeTab(old.id); }
  const id = store.nextTab++;
  store.tabs = [...store.tabs, { id, title: short(title), ready: false }];
  await nextTick();
  const pane = panes[id];
  let r = fail;
  try { if (pane) r = await fill(pane); } catch (e) { r = { ok: false, error: String((e as Error).message ?? e) }; }
  if (!r.ok) { closeTab(id); return r; }
  store.tabs = store.tabs.map((t) => (t.id === id ? { ...t, ready: true } : t));
  store.activeTab = id; store.splitTab = 0;
  void parkHidden();
  return r;
}
/** A result asks for a variant of its spot to be solved beside it (the simpler tree). */
const openNew = (p: Parameters<Pane["loadCustom"]>[0], title: string) => inNewTab(title, (pane) => pane.loadCustom(p));
const boardText = (b: number[]) => b.map((c) => { const x = cardStr(c); return (x[0] === "T" ? "10" : x[0]) + SUIT_SYMBOL[x[1]]; }).join(" ");
// `saveAs`: also save the finished solve to the library under that name (the queue does this)
const run2 = (p: Solve2, saveAs?: string) => inNewTab(`${p.res.description.replace(/\.$/, "")} · ${boardText(p.board)}`, async (pane) => {
  const r = await pane.loadCustom(p);
  return r.ok && saveAs ? pane.saveNamed(saveAs) : r;
});
const run3 = async (p: Solve3, saveAs?: string) => {
  const r = (await threeway.value?.loadCustom(p)) ?? fail;
  if (r.ok) store.threeOpen = true;
  return r.ok && saveAs && threeway.value ? threeway.value.saveNamed() : r;
};
const preview2 = async (p: Solve2) => (await scratch.value?.previewCustom(p)) ?? { text: "", problem: "" };
const preview3 = async (p: Solve3) => (await threeway.value?.previewCustom(p)) ?? { text: "", problem: "" };
const quickFlop = async (p: Solve2, flop: number[]) => { if (!scratch.value) throw new Error(fail.error); await parkHidden(true); return scratch.value.quickFlop(p, flop); };
const open2 = (e: LibraryEntry) => inNewTab(e.name, (pane) => pane.openSaved(e));
const open3saved = async (e: LibraryEntry) => (await threeway.value?.openSaved(e)) ?? fail;
const showResult = (kind: "guided" | "threeway") => { if (kind === "threeway") store.threeOpen = true; store.lastResult = kind; store.navView = kind; };

const store = useStore();
// the three-player screen asked for the two-player results' memory: they are gone, so close their tabs
watch(() => memory.released.guided, () => { for (const t of [...store.tabs]) closeTab(t.id); });
watch(() => memory.released.threeway, () => { store.threeOpen = false; if (store.lastResult === "threeway") store.lastResult = store.activeTab ? "guided" : ""; });

const clientHeight = ref(0);
const updateClientHeight = () => {
  clientHeight.value = document.documentElement.clientHeight - 0.01;
};

updateClientHeight();
window.addEventListener("resize", updateClientHeight);
</script>

<style scoped>
.pane-key { box-shadow: inset 0 2px 0 rgb(var(--felt)); }
</style>
