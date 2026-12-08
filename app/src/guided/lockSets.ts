// Lock sets: several what-ifs kept side by side on one result (AGPL-3.0-or-later).
// A set is everything one locked solve is made of: its node locks, whether the first solve's habit
// is in, or a simplification. One set at a time is "current": the lock panel edits it, and its
// solve is the locked solve on screen. The solves of the other sets are put aside by the engine,
// so switching back to them needs no solving.
import { computed, ref, type Ref } from "vue";

export interface LockSetRow<S> {
  id: number;
  name: string;
  /** "locks": built from node locks and the habit; "simple": made by a Simplify tool, not edited by hand */
  kind: "locks" | "simple";
  /** the page's working state for this set, saved while another set is current */
  snap: S;
  /** the average result of the player the result is read for, with this set and normally, once solved */
  ev: number | null; baseEv: number | null;
  /** one line saying what is in the set */
  what: string;
}
export interface LockSetHooks<S> {
  /** the page's working state, read out and written back */
  take(): S; put(s: S): void; blank(): S;
  /** whether a locked solve is on screen (it always belongs to the current set) */
  lockedNow(): boolean;
  /** the sets whose solves the engine has put aside */
  shelf(): number[];
  /** puts the locked solve on screen aside under a set's number (or drops it where it cannot be kept) */
  shelve(id: number): Promise<void>;
  /** shows a set's solve that was put aside; `keep` puts the one on screen aside first */
  unshelve(id: number, keep?: number): Promise<void>;
  /** drops a set's solve that was put aside */
  unshelf(id: number): Promise<void>;
  /** drops the locked solve on screen, leaving the normal one */
  dropLocked(): Promise<void>;
  /** shows the locked solve (true) or the normal one, and reads the decision on screen again */
  show(locked: boolean): Promise<void>;
  /** one line saying what the working state holds */
  describe(s: S): string;
}
/** How many sets one result holds. */
export const MAX_SETS = 8;

export function useLockSets<S>(h: LockSetHooks<S>) {
  const sets = ref([]) as Ref<LockSetRow<S>[]>;
  const cur = ref(0);
  const busy = ref(false);
  const note = ref("");
  let next = 1;
  const row = (id: number) => sets.value.find((x) => x.id === id);
  const current = computed(() => row(cur.value) ?? null);
  /** whether a set's solve can be shown without solving */
  const ready = (id: number) => (id === cur.value ? h.lockedNow() : h.shelf().includes(id));
  const full = computed(() => sets.value.length >= MAX_SETS);
  function stash() { const r = row(cur.value); if (r) { r.snap = h.take(); r.what = h.describe(r.snap); } }
  function freeName(base: string) {
    const names = new Set(sets.value.map((x) => x.name));
    if (!names.has(base)) return base;
    for (let n = 2; ; n++) if (!names.has(`${base} ${n}`)) return `${base} ${n}`;
  }
  /** Leaves the current set: its working state is saved and its solve put aside. */
  async function leave() { stash(); if (h.lockedNow() && cur.value) await h.shelve(cur.value); else if (h.lockedNow()) await h.dropLocked(); }
  /** Makes a new, empty set current. Returns its number, or 0 when the result holds as many as it can. */
  async function add(kind: "locks" | "simple", name: string, snap?: S): Promise<number> {
    if (full.value) { note.value = `A result holds up to ${MAX_SETS} lock sets. Delete one to make room.`; return 0; }
    busy.value = true; note.value = "";
    try {
      await leave();
      const s = snap ?? h.blank();
      const r: LockSetRow<S> = { id: next++, name: freeName(name), kind, snap: s, ev: null, baseEv: null, what: h.describe(s) };
      sets.value = [...sets.value, r]; cur.value = r.id; h.put(s);
      await h.show(false);
      return r.id;
    } finally { busy.value = false; }
  }
  /** Takes over a locked solve that is on screen without a set (the first solve's habit, a saved file's locks). */
  function adopt(name: string, kind: "locks" | "simple" = "locks") {
    if (cur.value && row(cur.value)) return cur.value;
    const s = h.take();
    const r: LockSetRow<S> = { id: next++, name: freeName(name), kind, snap: s, ev: null, baseEv: null, what: h.describe(s) };
    sets.value = [...sets.value, r]; cur.value = r.id;
    return r.id;
  }
  /** Makes a set current and shows its solve if there is one. */
  async function pick(id: number) {
    const r = row(id); if (!r || busy.value) return;
    if (id === cur.value) { await h.show(h.lockedNow()); return; }
    busy.value = true; note.value = "";
    try {
      stash();
      const had = h.lockedNow() && cur.value ? cur.value : 0;
      const loose = h.lockedNow() && !had; // a locked solve on screen that belongs to no set
      cur.value = id; h.put(r.snap);
      if (h.shelf().includes(id)) await h.unshelve(id, had || undefined);
      else if (had) await h.shelve(had);
      else if (loose) await h.dropLocked();
      await h.show(h.lockedNow());
      if (!h.lockedNow()) note.value = `“${r.name}” has no solve to show yet. Solve it to see its effect.`;
    } catch (e) { note.value = String((e as Error).message ?? e).replace(/^"|"$/g, ""); }
    finally { busy.value = false; }
  }
  async function remove(id: number) {
    const r = row(id); if (!r || busy.value) return;
    busy.value = true; note.value = "";
    try {
      if (id === cur.value) {
        if (h.lockedNow()) await h.dropLocked();
        cur.value = 0; h.put(h.blank());
        await h.show(false);
      } else if (h.shelf().includes(id)) await h.unshelf(id);
      sets.value = sets.value.filter((x) => x.id !== id);
    } catch (e) { note.value = String((e as Error).message ?? e).replace(/^"|"$/g, ""); }
    finally { busy.value = false; }
  }
  /** A copy of a set, to change and solve beside the original. `fresh` marks the copy's state as not solved. */
  async function duplicate(id: number, fresh: (s: S) => S) {
    const r = id === cur.value ? (stash(), row(id)) : row(id); if (!r) return 0;
    return add("locks", `${r.name} copy`, fresh(JSON.parse(JSON.stringify(r.snap)) as S));
  }
  function rename(id: number, name: string) { const r = row(id); const n = name.trim(); if (r && n && n !== r.name) r.name = freeName(n); }
  /** Writes down what the current set's solve came to. */
  function record(ev: number, baseEv: number) { const r = row(cur.value); if (r) { r.ev = ev; r.baseEv = baseEv; r.snap = h.take(); r.what = h.describe(r.snap); } }
  /** Keeps the current row's description in step with the working state. */
  function touch() { const r = row(cur.value); if (r) { r.what = h.describe(h.take()); } }
  /** A new solve: nothing carries over. */
  function reset() { sets.value = []; cur.value = 0; next = 1; note.value = ""; }
  /** The normal solve changed (solved further): every set has to be solved again. */
  function unsolveAll() { for (const r of sets.value) { r.ev = null; r.baseEv = null; } }
  return { sets, cur, current, busy, note, full, ready, add, adopt, pick, remove, duplicate, rename, record, touch, reset, unsolveAll, stash };
}
