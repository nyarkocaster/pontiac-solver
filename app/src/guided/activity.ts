// What the app is doing right now, in one place, so every page can show it the same way.
// `busy` is on while any call to the backend has been waiting for more than a moment; `solve` describes a solve
// in progress so the menu bar can show it on every page.
import { reactive, ref, watch, type Ref } from "vue";

export interface SolveNow { label: string; pct: number; clock: string; detail: string }
export const activity = reactive({ busy: false, solve: null as SolveNow | null });

// Readings taken many times a second, and calls that only stop something, are not work to show.
const QUIET = /progress|memory_status|cancel|cpu_threads/;
const SHOW_AFTER = 150; // shorter waits pass unseen: a bar that flashes for an instant reads as a flicker
const SHOW_FOR = 350; // once shown it stays long enough to be seen
let pending = 0; let showTimer = 0; let shownAt = 0;

/** Wraps one call to the backend. */
export async function tracked<T>(cmd: string, work: () => Promise<T>): Promise<T> {
  if (QUIET.test(cmd)) return work();
  pending++;
  if (!activity.busy && !showTimer) showTimer = window.setTimeout(() => { showTimer = 0; if (pending) { activity.busy = true; shownAt = Date.now(); } }, SHOW_AFTER);
  try { return await work(); }
  finally {
    pending = Math.max(0, pending - 1);
    if (!pending) {
      window.clearTimeout(showTimer); showTimer = 0;
      if (activity.busy) window.setTimeout(() => { if (!pending) activity.busy = false; }, Math.max(0, SHOW_FOR - (Date.now() - shownAt)));
    }
  }
}

export interface Reading { step: number; gap: number }
/** The step at which a solve should reach its target, from its first and latest accuracy readings: the gap to balanced
 *  play shrinks as a power of the step count, so two readings give the pace. 0 when it cannot be told yet. */
export function stepsToTarget(first: Reading, last: Reading, target: number, maxSteps: number): number {
  if (!(first.gap > 0) || !(last.gap > 0) || !(target > 0)) return 0;
  if (last.gap <= target) return last.step;
  if (last.step < 2 * first.step || last.gap >= first.gap) return 0;
  const pace = Math.log(last.gap / first.gap) / Math.log(last.step / first.step); // negative: how fast the gap closes
  return Math.min(maxSteps, last.step * Math.pow(target / last.gap, 1 / pace));
}
/** How far a solve has come, 0 to 100: the share done of the steps it should need, which moves evenly with time and
 *  goes on moving between readings. Until that can be told, the share of the most steps it may take. */
export function solvePercent(first: Reading, last: Reading, step: number, target: number, maxSteps: number): number {
  const total = stepsToTarget(first, last, target, maxSteps);
  if (total > 0 && last.gap <= target) return 100;
  return Math.min(total > 0 ? 97 : 100, (100 * step) / Math.max(1, total || maxSteps));
}

/** True once `on` has stayed true for a moment: for dimming what is being replaced without a flicker on quick loads. */
export function lingering(on: Ref<boolean>, after = SHOW_AFTER): Ref<boolean> {
  const out = ref(false); let timer = 0;
  watch(on, (v) => { window.clearTimeout(timer); if (v) timer = window.setTimeout(() => (out.value = true), after); else out.value = false; });
  return out;
}
