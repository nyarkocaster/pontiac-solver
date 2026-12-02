<template>
  <div class="min-w-[1080px]" :style="{ height: clientHeight + 'px' }">
    <NavBar />

    <div v-show="store.navView === 'builder'" style="height: calc(100% - 2.5rem)">
      <SpotBuilder :run2="run2" :run3="run3" :preview2="preview2" :preview3="preview3" :quick-flop="quickFlop" :review2="review2" :review3="review3" @done="showResult" />
    </div>

    <div v-show="store.navView === 'guided'" class="flex flex-col" style="height: calc(100% - 2.5rem)">
      <ResultTabs @show="showTab" @close="closeTab" @beside="beside" />
      <div class="flex-1 min-h-0 flex">
        <div
          v-for="t in store.tabs" v-show="t.ready && (t.id === store.activeTab || t.id === store.splitTab)" :key="t.id"
          class="h-full min-w-0" :class="[store.splitTab ? 'w-1/2' : 'w-full', store.splitTab && t.id === store.activeTab ? 'pane-key' : '']"
          @pointerdown.capture="takeKeys(t.id)"
        >
          <GuidedStudy v-if="t.kind === 'two'" :ref="(el) => setPane(t.id, el)" :slot="t.id" :active="store.navView === 'guided' && t.id === store.activeTab" :narrow="!!store.splitTab" :open-new="openNew" @new="store.navView = 'builder'" />
          <ThreeWayRiver v-else :ref="(el) => setPane3(t.id, el)" :slot="t.id" :active="store.navView === 'guided' && t.id === store.activeTab" :narrow="!!store.splitTab" :open-new="openNew3" @new="store.navView = 'builder'" />
        </div>
        <div v-if="!store.tabs.some((t) => t.ready)" class="w-full h-full"><GuidedStudy :slot="0" :active="false" @new="store.navView = 'builder'" /></div>
      </div>
    </div>
    <!-- never shown: do the estimates and the flop report's quick solves, away from the open results -->
    <div v-show="false"><GuidedStudy ref="scratch" :slot="0" :active="false" /><ThreeWayRiver ref="scratch3" :slot="0" :active="false" /></div>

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
import { mwDrop, mwPark } from "../guided/api3";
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
type Pane3 = InstanceType<typeof ThreeWayRiver>;
const scratch = ref<Pane | null>(null);
const scratch3 = ref<Pane3 | null>(null);
const fail = { ok: false, error: "The solver screen is not ready yet. Try again." };

// ---- results open as tabs, two-player and three-player alike; each tab's solve lives in its own backend slot
// Results not on screen wait on disk and hold no memory, so the limit is only what a tab strip can show and scroll.
const MAX_TABS = 24;
const panes: Record<number, Pane> = {};
const panes3: Record<number, Pane3> = {};
const setPane = (id: number, el: unknown) => { if (el) panes[id] = el as Pane; else delete panes[id]; };
const setPane3 = (id: number, el: unknown) => { if (el) panes3[id] = el as Pane3; else delete panes3[id]; };
const onScreen = (id: number) => id === store.activeTab || id === store.splitTab;
/** Puts every result that is not on screen aside on disk, so only what is looked at holds memory. */
async function parkHidden(all = false) {
  await Promise.all(store.tabs.filter((t) => t.ready && (all || !onScreen(t.id))).map((t) => (t.kind === "two" ? slotPark(t.id) : mwPark(t.id)).catch(() => undefined)));
  await refreshMemory();
}
function closeTab(id: number) {
  const tab = store.tabs.find((t) => t.id === id);
  store.tabs = store.tabs.filter((t) => t.id !== id);
  if (tab) void (tab.kind === "two" ? slotDrop(id) : mwDrop(id)).then(refreshMemory).catch(() => undefined);
  if (store.splitTab === id) store.splitTab = 0;
  if (store.activeTab === id) { store.activeTab = store.splitTab || store.tabs.filter((t) => t.ready).slice(-1)[0]?.id || 0; if (store.activeTab === store.splitTab) store.splitTab = 0; }
  if (!store.activeTab) { store.lastResult = ""; if (store.navView === "guided") store.navView = "builder"; }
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
// A tab's name is the board and the seats, short enough to read whole; the full description is its tooltip.
const SEAT_SHORT: [RegExp, string][] = [[/under the gun \+1/i, "UTG+1"], [/under the gun/i, "UTG"], [/middle position/i, "MP"], [/lojack/i, "LJ"], [/hijack/i, "HJ"], [/cutoff/i, "CO"], [/button/i, "BTN"], [/small blind/i, "SB"], [/big blind/i, "BB"]];
const seatShort = (name: string) => SEAT_SHORT.find(([re]) => re.test(name))?.[1] ?? name.replace(/^You \((.*)\)$/, "$1");
const tabName = (board: number[], names: string[]) => `${boardText(board)} ${names.map(seatShort).join(names.length === 2 ? " v " : ", ")}`;
/** Opens a new tab of one kind, runs `fill` on its screen, and keeps the tab only if that worked. */
async function inNewTab<K extends "two" | "three">(kind: K, title: string, full: string, fill: (p: K extends "two" ? Pane : Pane3) => Promise<{ ok: boolean; error: string }>) {
  await parkHidden(true); // a solve gets all the memory there is; the open results wait on disk
  while (store.tabs.length >= MAX_TABS) { const old = store.tabs.find((t) => !onScreen(t.id)) ?? store.tabs[0]; closeTab(old.id); }
  const id = store.nextTab++;
  store.tabs = [...store.tabs, { id, title: short(title), full, ready: false, kind }];
  await nextTick();
  const pane = (kind === "two" ? panes[id] : panes3[id]) as (K extends "two" ? Pane : Pane3) | undefined;
  let r = fail;
  try { if (pane) r = await fill(pane); } catch (e) { r = { ok: false, error: String((e as Error).message ?? e) }; }
  if (!r.ok) { closeTab(id); return r; }
  store.tabs = store.tabs.map((t) => (t.id === id ? { ...t, ready: true } : t));
  store.activeTab = id; store.splitTab = 0;
  void parkHidden();
  return r;
}
/** A result asks for a variant of its spot to be solved beside it (the simpler tree). */
/** A result made from the one on screen ("Simpler: …") is named after that one's tab, whatever it has been renamed to. */
const fromShown = (title: string) => { const m = /^(\w+): /.exec(title); const cur = store.tabs.find((t) => t.id === store.activeTab)?.title; return m && cur ? `${m[1]}: ${cur.replace(/^\w+: /, "")}` : title; };
const openNew = (p: Parameters<Pane["loadCustom"]>[0], title: string) => inNewTab("two", fromShown(title), title, (pane) => pane.loadCustom(p));
const openNew3 = (p: Parameters<Pane3["loadCustom"]>[0], title: string) => inNewTab("three", fromShown(title), title, (pane) => pane.loadCustom(p));
const boardText = (b: number[]) => b.map((c) => { const x = cardStr(c); return (x[0] === "T" ? "10" : x[0]) + SUIT_SYMBOL[x[1]]; }).join(" ");
// `saveAs`: also save the finished solve to the library under that name (the queue does this)
const run2 = (p: Solve2, saveAs?: string) => inNewTab("two", tabName(p.board, [p.res.oopName, p.res.ipName]), `${boardText(p.board)} · ${p.res.description}`, async (pane) => {
  const r = await pane.loadCustom(p);
  return r.ok && saveAs ? pane.saveNamed(saveAs) : r;
});
const run3 = (p: Solve3, saveAs?: string) => inNewTab("three", tabName(p.board, p.names), `${boardText(p.board)} · ${p.names.join(", ")}`, async (pane) => {
  const r = await pane.loadCustom(p);
  return r.ok && saveAs ? pane.saveNamed() : r;
});
const preview2 = async (p: Solve2) => (await scratch.value?.previewCustom(p)) ?? { text: "", problem: "" };
const preview3 = async (p: Solve3) => (await scratch3.value?.previewCustom(p)) ?? { text: "", problem: "" };
// one hand of a session solved and priced out of sight, for the leak finder; open results are put aside first to leave it the memory
const noReview = (error: string) => ({ ok: false, error, rows: [], startPot: 0, stopped: null, secs: 0 });
const review2 = async (p: Solve2) => { if (!scratch.value) return noReview(fail.error); await parkHidden(true); return scratch.value.reviewCustom(p); };
const review3 = async (p: Solve3) => { if (!scratch3.value) return noReview(fail.error); await parkHidden(true); return scratch3.value.reviewCustom(p); };
const quickFlop = async (p: Solve2, flop: number[]) => { if (!scratch.value) throw new Error(fail.error); await parkHidden(true); return scratch.value.quickFlop(p, flop); };
const open2 = (e: LibraryEntry) => inNewTab("two", e.name, e.name, (pane) => pane.openSaved(e));
const open3saved = (e: LibraryEntry) => inNewTab("three", e.name, e.name, (pane) => pane.openSaved(e));
const showResult = (_kind: "guided" | "threeway") => { store.lastResult = "guided"; store.navView = "guided"; };

const store = useStore();
// the three-player screen asked for the two-player results' memory: they are gone, so close their tabs
watch(() => memory.released.guided, () => { for (const t of store.tabs.filter((x) => x.kind === "two")) closeTab(t.id); });
watch(() => memory.released.threeway, () => { for (const t of store.tabs.filter((x) => x.kind === "three")) closeTab(t.id); });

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
