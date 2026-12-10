<template>
  <div class="h-full overflow-hidden bg-paper text-ink font-body">
    <div class="h-full mx-auto px-6 pt-4 pb-3 flex flex-col" :class="tab === 'packs' ? 'max-w-[84rem]' : 'max-w-4xl'">
      <div class="flex items-end gap-6">
        <h1 class="font-display font-extrabold text-2xl">Library</h1>
        <div class="seg mb-0.5" role="tablist">
          <button role="tab" :aria-selected="tab === 'saved'" :class="tab === 'saved' ? 'seg-on' : ''" data-tab="saved" @click="tab = 'saved'">Saved solves<span v-if="saved.length" class="opacity-60 ml-1.5">{{ saved.length }}</span></button>
          <button role="tab" :aria-selected="tab === 'packs'" :class="tab === 'packs' ? 'seg-on' : ''" data-tab="packs" @click="tab = 'packs'">Packs<span v-if="packs.length" class="opacity-60 ml-1.5">{{ packs.length }}</span></button>
        </div>
      </div>
      <p v-if="error" class="mt-3 text-sm font-bold text-danger" role="alert">{{ error }}</p>

      <!-- ---- solves saved from the Result page ---- -->
      <template v-if="tab === 'saved'">
        <p class="explain text-muted mt-1">Solves you saved from the Result page. They open straight away, without solving again.</p>
        <div class="mt-3 flex items-center gap-3 text-sm">
          <label class="btn-quiet cursor-pointer">Add a library file<input type="file" accept=".plib" class="sr-only" @change="addFile" /></label>
          <span class="text-muted">A small file someone shared with you, or one made by the headless program (.plib).</span>
        </div>
        <p v-if="!saved.length && loaded" class="panel mt-5 text-sm">Nothing saved yet. After a solve, press <b>Save to library</b> at the top of the Result page.</p>
        <ul class="mt-4 space-y-2 flex-1 min-h-0 overflow-y-auto pr-1">
          <li v-for="e in saved" :key="e.id" class="panel flex items-center gap-4">
            <div class="flex-1 min-w-0">
              <div class="font-bold truncate">{{ e.name }}</div>
              <div class="text-xs text-muted mt-0.5">
                {{ when(e.saved_at) }} · {{ e.kind === "flop" ? "two players, flop only: each turn is solved when you pick its card" : e.kind === "two" ? "two players" : stored(e) ? "three players" : "three players, spot only: solved again when opened" }}<template v-if="e.bytes"> · {{ size(e.bytes) }} on disk</template>
                <template v-if="e.summary?.locked"> · includes the locked version</template>
              </div>
            </div>
            <span v-if="busy === e.id" class="text-sm font-bold text-accent" role="status">{{ e.kind !== "three" || stored(e) ? "Opening…" : "Solving again…" }}</span>
            <template v-else>
              <button class="btn-quiet" :disabled="!!busy" @click="open(e)">Open</button>
              <button v-if="e.kind === 'flop'" class="btn-quiet" :disabled="!!busy" title="Saves this entry as one small file you can send to someone" @click="getFile(e)">Get the file</button>
              <button v-if="asking !== e.id" class="text-xs text-muted underline" :disabled="!!busy" @click="asking = e.id">Delete</button>
              <button v-else class="text-xs font-bold text-danger underline" @click="remove(e)">Really delete?</button>
            </template>
          </li>
        </ul>
        <p v-if="saved.length" class="hint fact mt-4">{{ size(total) }} used in total. Whole flop solves are large files; delete the ones you no longer need. "Flop only" entries are small.</p>
      </template>

      <!-- ---- packs: one spot solved over many flops, opened flop by flop ---- -->
      <template v-else>
        <p class="explain text-muted mt-1">A pack is one spot solved in advance on many flops. Pick a flop and it opens at once; each turn and river is solved when you pick its card, usually in about a second.</p>
        <div class="mt-3 flex flex-wrap items-center gap-2 text-sm">
          <button v-if="desktop" class="btn-quiet" :disabled="adding" data-browse @click="browse">Add a pack folder…</button>
          <input v-model="folder" class="rounded-lg border border-rule px-2.5 py-1.5 text-sm w-[26rem] max-w-full" :placeholder="desktop ? 'or paste the folder\'s path here' : 'The folder\'s path'" aria-label="Path of a pack folder" data-folder @keydown.enter="addFolder(folder)" />
          <button class="btn-quiet" :disabled="adding || !folder.trim()" data-addfolder @click="addFolder(folder)">Add</button>
          <span class="text-muted">One pack's folder, or a folder holding several. Nothing is copied; the folder stays where it is.</span>
        </div>
        <p v-if="!packs.length && loaded" class="panel mt-5 text-sm">No packs yet. A pack is what a sweep writes: a folder with one small file for each flop. Add its folder above.</p>
        <div v-else class="mt-4 flex-1 min-h-0 grid grid-cols-[19rem_minmax(0,1fr)] gap-4">
          <ul class="min-h-0 overflow-y-auto pr-1 space-y-1.5" data-packs>
            <li v-for="p in packs" :key="p.id">
              <button class="pack" :class="cur?.id === p.id ? 'pack-on' : ''" @click="pick = p.id">
                <b class="block leading-snug">{{ p.title }}</b>
                <span class="block text-xs opacity-75 mt-0.5">{{ p.found ? `${ready(p)} flop${ready(p) === 1 ? "" : "s"} ready` : "folder not found" }}<template v-if="p.found && ready(p) < p.flops.length"> · {{ p.flops.length - ready(p) }} missing</template></span>
              </button>
            </li>
          </ul>
          <section v-if="cur" class="min-h-0 min-w-0 panel flex flex-col" data-pack>
            <div class="flex items-start gap-3">
              <div class="flex-1 min-w-0">
                <h2 class="font-display font-extrabold text-lg leading-tight">{{ cur.title }}</h2>
                <p class="text-xs text-muted mt-0.5 truncate" :title="cur.path">{{ cur.detail || cur.name }} · {{ cur.path }}</p>
              </div>
              <button v-if="asking !== cur.id" class="text-xs text-muted underline shrink-0" @click="asking = cur.id">Take off the list</button>
              <button v-else class="text-xs font-bold text-danger underline shrink-0" title="The folder and its files are left alone" @click="dropPack(cur)">Really? (files are kept)</button>
            </div>
            <p v-if="!cur.found" class="mt-3 text-sm font-bold text-danger">This pack's folder was not found. If it is on a drive that is unplugged, plug it in and come back; otherwise take it off the list and add it again from where it is now.</p>
            <template v-else>
              <div class="mt-3 flex flex-wrap items-center gap-x-4 gap-y-1.5 text-sm">
                <div class="seg" aria-label="High card"><button v-for="o in HEIGHTS" :key="o.id" :class="fHeight === o.id ? 'seg-on' : ''" @click="fHeight = o.id">{{ o.word }}</button></div>
                <div class="seg" aria-label="Pairing"><button v-for="o in PAIRS" :key="o.id" :class="fPair === o.id ? 'seg-on' : ''" @click="fPair = o.id">{{ o.word }}</button></div>
                <div class="seg" aria-label="Suits"><button v-for="o in SUITS" :key="o.id" :class="fSuit === o.id ? 'seg-on' : ''" @click="fSuit = o.id">{{ o.word }}</button></div>
                <label class="flex items-center gap-1.5">Order by
                  <select v-model="order" class="rounded-md border border-rule py-0.5 pl-2 pr-7 text-sm" aria-label="Order the flops by">
                    <option value="high">high card</option>
                    <option value="first">how often {{ cur.flops[0]?.first_player || "the first player" }} bets</option>
                    <option value="second">how often {{ cur.flops[0]?.second_player || "the other player" }} bets after a check</option>
                    <option value="ev">what {{ cur.players[0] || "the first player" }}'s range is worth</option>
                  </select>
                </label>
                <span class="text-muted tabular-nums ml-auto">{{ shown.length }} of {{ cur.flops.length }}</span>
              </div>
              <div class="mt-3 flex-1 min-h-0 overflow-y-auto pr-1">
                <div class="grid gap-2 grid-cols-[repeat(auto-fill,minmax(13.5rem,1fr))]" data-flops>
                  <button v-for="f in shown" :key="f.file" class="flop" :disabled="!f.present || !!busy" :title="f.present ? `${f.height}, ${f.pairing}, ${f.suits}, ${f.connected} · solved to ${f.accuracy_pct.toFixed(2)}% of the pot` : 'This flop\'s file is not in the folder'" :data-flop="f.flop" @click="openFlop(cur, f)">
                    <span class="flex gap-1">
                      <span v-for="(c, i) in cards(f.flop)" :key="i" class="mini" :class="'s-' + c[1]">{{ c[0] === "T" ? "10" : c[0] }}<i>{{ SYM[c[1]] }}</i></span>
                    </span>
                    <span class="flex-1 min-w-0 text-left text-xs leading-tight">
                      <span v-if="busy === cur.id + f.file" class="font-bold text-accent" role="status">Opening…</span>
                      <template v-else-if="f.present">
                        <span class="block truncate">{{ f.first_player || "First" }} bets <b class="tabular-nums">{{ pc(f.first_bets) }}</b></span>
                        <span class="block truncate">{{ f.second_player || "Other" }} bets <b class="tabular-nums">{{ pc(f.second_bets) }}</b></span>
                      </template>
                      <span v-else class="text-muted">not solved yet</span>
                    </span>
                  </button>
                </div>
                <p v-if="!shown.length" class="text-sm text-muted mt-2">No flop of this pack fits these filters.</p>
              </div>
              <p class="hint fact mt-3">“Bets”: how often the first player bets the flop, and how often the other bets after a check.</p>
            </template>
          </section>
        </div>
      </template>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import * as api from "../../guided/api";

type Outcome = { ok: boolean; error: string };
const props = defineProps<{ active: boolean; open2: (e: api.LibraryEntry) => Promise<Outcome>; open3: (payload: never) => Promise<Outcome>; open3saved: (e: api.LibraryEntry) => Promise<Outcome> }>();
const emit = defineEmits<{ (e: "done", kind: "guided" | "threeway"): void }>();
const entries = ref<api.LibraryEntry[]>([]); const loaded = ref(false); const error = ref(""); const busy = ref(""); const asking = ref("");
const packs = ref<api.Pack[]>([]);
const refresh = async () => { try { [entries.value, packs.value] = await Promise.all([api.libraryEntries(), api.libraryPacks()]); loaded.value = true; } catch (e) { error.value = String((e as Error).message ?? e); } };
// ---- packs
const tab = ref<"saved" | "packs">("saved");
const desktop = typeof window !== "undefined" && "__TAURI_IPC__" in window;
const folder = ref(""); const adding = ref(false); const pick = ref("");
const cur = computed(() => packs.value.find((p) => p.id === pick.value) ?? packs.value[0] ?? null);
const ready = (p: api.Pack) => p.flops.filter((f) => f.present).length;
const HEIGHTS = [{ id: "", word: "Any high card" }, { id: "ace high", word: "Ace" }, { id: "king to jack high", word: "K to J" }, { id: "ten to eight high", word: "T to 8" }, { id: "low", word: "Low" }];
const PAIRS = [{ id: "", word: "Paired or not" }, { id: "unpaired", word: "Unpaired" }, { id: "paired", word: "Paired" }];
const SUITS = [{ id: "", word: "Any suits" }, { id: "rainbow", word: "Rainbow" }, { id: "two tone", word: "Two of a suit" }, { id: "monotone", word: "One suit" }];
const fHeight = ref(""), fPair = ref(""), fSuit = ref("");
const order = ref<"high" | "first" | "second" | "ev">("high");
const RANKS = "AKQJT98765432";
const SYM: Record<string, string> = { s: "♠", h: "♥", d: "♦", c: "♣" };
const cards = (flop: string) => (flop.match(/../g) ?? []).map((c) => [c[0], c[1]] as [string, string]);
const pc = (x: number) => `${Math.round(x * 100)}%`;
const heightOf = (f: api.PackFlop) => (HEIGHTS.some((h) => h.id === f.height) ? f.height : "low");
const shown = computed(() => {
  const p = cur.value; if (!p) return [];
  const rank = (f: api.PackFlop) => cards(f.flop).map((c) => RANKS.indexOf(c[0]).toString(16)).join("");
  const list = p.flops.filter((f) => (!fHeight.value || heightOf(f) === fHeight.value) && (!fPair.value || (fPair.value === "unpaired" ? f.pairing === "unpaired" : f.pairing !== "unpaired")) && (!fSuit.value || f.suits === fSuit.value));
  return [...list].sort((a, b) => (order.value === "first" ? b.first_bets - a.first_bets : order.value === "second" ? b.second_bets - a.second_bets : order.value === "ev" ? b.ev_bb[0] - a.ev_bb[0] : rank(a).localeCompare(rank(b))));
});
async function addFolder(path: string) {
  if (!path.trim() || adding.value) return;
  adding.value = true; error.value = "";
  try { const before = new Set(packs.value.map((p) => p.id)); packs.value = await api.libraryPackAdd(path.trim()); folder.value = ""; pick.value = packs.value.find((p) => !before.has(p.id))?.id ?? pick.value; }
  catch (x) { error.value = String((x as Error).message ?? x); }
  adding.value = false;
}
async function browse() {
  try { const { open: pickDir } = await import("@tauri-apps/api/dialog"); const got = await pickDir({ directory: true, title: "A pack's folder, or a folder of packs" }); if (typeof got === "string") await addFolder(got); }
  catch (x) { error.value = String((x as Error).message ?? x); }
}
async function dropPack(p: api.Pack) {
  try { packs.value = await api.libraryPackRemove(p.id); } catch (x) { error.value = String((x as Error).message ?? x); }
  asking.value = "";
}
async function openFlop(p: api.Pack, f: api.PackFlop) {
  busy.value = p.id + f.file; error.value = "";
  try {
    const e = await api.libraryPackEntry(p.id, f.file);
    const r = await props.open2(e);
    if (r.ok) emit("done", "guided"); else error.value = r.error || "That could not be opened.";
  } catch (x) { error.value = String((x as Error).message ?? x); }
  finally { busy.value = ""; }
}
/** entries copied in from a pack are kept with the pack, not in the saved list */
const saved = computed(() => entries.value.filter((e) => !(e.meta as Record<string, unknown>)?.pack));
watch(() => props.active, (on) => { if (on) { error.value = ""; asking.value = ""; refresh(); } }, { immediate: true });
/** Three-player entries from before 0.13.4 keep the spot only. */
const stored = (e: api.LibraryEntry) => e.meta.solved === true;
const total = computed(() => saved.value.reduce((a, e) => a + e.bytes, 0));
const size = (b: number) => (b >= 1 << 30 ? (b / (1 << 30)).toFixed(1) + " GB" : b >= 1 << 20 ? Math.round(b / (1 << 20)) + " MB" : Math.max(1, Math.round(b / 1024)) + " KB");
const when = (s: number) => new Date(s * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
async function open(e: api.LibraryEntry) {
  busy.value = e.id; error.value = "";
  try {
    const r = e.kind !== "three" ? await props.open2(e) : stored(e) ? await props.open3saved(e) : await props.open3(e.meta.payload as never);
    if (r.ok) emit("done", e.kind !== "three" ? "guided" : "threeway"); else error.value = r.error || "That could not be opened.";
  } catch (x) { error.value = String((x as Error).message ?? x); }
  finally { busy.value = ""; }
}
/** Adds a .plib file to the library. */
async function addFile(ev: Event) {
  const input = ev.target as HTMLInputElement; const f = input.files?.[0]; input.value = "";
  if (!f) return;
  error.value = "";
  try { await api.libraryImportFile(Array.from(new Uint8Array(await f.arrayBuffer())), f.name); await refresh(); }
  catch (x) { error.value = String((x as Error).message ?? x); }
}
/** Hands a flop-only entry over as a file. */
async function getFile(e: api.LibraryEntry) {
  error.value = "";
  try {
    const bytes = new Uint8Array(await api.libraryExportFile(e.id));
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([bytes], { type: "application/octet-stream" }));
    a.download = (e.name.replace(/[^A-Za-z0-9 ._-]+/g, " ").trim().slice(0, 80) || "pontiac") + ".plib"; a.click(); URL.revokeObjectURL(a.href);
  } catch (x) { error.value = String((x as Error).message ?? x); }
}
async function remove(e: api.LibraryEntry) {
  try { await api.libraryRemove(e.id); } catch (x) { error.value = String((x as Error).message ?? x); }
  asking.value = ""; await refresh();
}
</script>

<style scoped>
.panel { @apply bg-surface border border-rule rounded-xl p-4; }
.hint { @apply text-xs text-muted; }
.seg { @apply inline-flex rounded-lg border border-rule overflow-hidden text-sm; }
.seg button { @apply px-2.5 py-1 font-semibold bg-surface border-r border-rule last:border-r-0; }
.seg .seg-on { @apply bg-felt text-onfelt; }
.pack { @apply w-full text-left rounded-xl border border-rule bg-surface px-3 py-2 text-sm hover:border-felt; }
.pack-on { @apply border-felt; box-shadow: inset 3px 0 0 rgb(var(--gold)); }
.flop { @apply flex items-center gap-2.5 rounded-xl border border-rule bg-paper px-2.5 py-2 hover:border-felt disabled:opacity-50; }
.mini { @apply inline-flex flex-col items-center justify-center w-8 h-11 rounded-md border border-rule font-display font-extrabold text-base leading-none; background: #f4f2ec; color: #1e1d1b; }
.mini i { @apply not-italic text-sm leading-none mt-0.5; }
.mini.s-h { color: #b81c32; } .mini.s-d { color: #1f5fbf; } .mini.s-c { color: #1e7a3c; }
.btn-quiet { @apply px-3 py-1.5 rounded-lg border border-rule bg-surface text-sm font-bold hover:border-felt disabled:opacity-50; }
</style>
