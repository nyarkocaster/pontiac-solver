// What the user keeps between sessions: their own named ranges, named setups and the last few
// spots solved. Stored on this computer by the app's own storage; nothing leaves the machine.
import { reactive, watch } from "vue";

export interface SavedRange { name: string; range: string; at: number }
export interface SavedSetup { name: string; at: number; data: unknown }

const read = <T>(k: string, fallback: T): T => { try { const v = localStorage.getItem(k); return v ? (JSON.parse(v) as T) : fallback; } catch { return fallback; } };
const write = (k: string, v: unknown) => { try { localStorage.setItem(k, JSON.stringify(v)); } catch { /* storage full or off: kept for this session only */ } };

export interface QueueItem { name: string; data: unknown; state: "waiting" | "solving" | "saved" | "skipped" | "failed"; note: string }

export const user = reactive({
  queue: read<QueueItem[]>("pontiac.queue", []).map((q) => (q.state === "solving" ? { ...q, state: "waiting" as const, note: "" } : q)),
  ranges: read<SavedRange[]>("pontiac.ranges", []),
  setups: read<SavedSetup[]>("pontiac.setups", []),
  recent: read<SavedSetup[]>("pontiac.recent", []),
});
watch(() => user.ranges, (v) => write("pontiac.ranges", v), { deep: true });
watch(() => user.setups, (v) => write("pontiac.setups", v), { deep: true });
watch(() => user.queue, (v) => write("pontiac.queue", v), { deep: true });
watch(() => user.recent, (v) => write("pontiac.recent", v), { deep: true });

/** Saves a range under a name; the same name again replaces it. */
export function saveRange(name: string, range: string) {
  const n = name.trim(); if (!n || !range.trim()) return;
  user.ranges = [{ name: n, range, at: Date.now() }, ...user.ranges.filter((r) => r.name.toLowerCase() !== n.toLowerCase())].slice(0, 200);
}
export const removeRange = (name: string) => { user.ranges = user.ranges.filter((r) => r.name !== name); };

export function saveSetup(name: string, data: unknown) {
  const n = name.trim(); if (!n) return;
  user.setups = [{ name: n, at: Date.now(), data }, ...user.setups.filter((s) => s.name.toLowerCase() !== n.toLowerCase())].slice(0, 100);
}
export const removeSetup = (name: string) => { user.setups = user.setups.filter((s) => s.name !== name); };
/** Notes a solved spot at the top of the recent list (the last eight different ones are kept). */
export function noteRecent(name: string, data: unknown) {
  const key = JSON.stringify(data);
  user.recent = [{ name, at: Date.now(), data }, ...user.recent.filter((s) => JSON.stringify(s.data) !== key)].slice(0, 8);
}
export const lastSetup = { read: () => read<unknown>("pontiac.setup.last", null), write: (d: unknown) => write("pontiac.setup.last", d) };
