// Live memory figures shared by both study tabs. Refreshed every few seconds so closing other
// programs, or finishing a solve, shows up without restarting the app.
import { reactive } from "vue";
import { invoke } from "@tauri-apps/api";

const inTauri = () => typeof window !== "undefined" && "__TAURI_IPC__" in window;
async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (inTauri()) return (await invoke(cmd, args)) as T;
  const res = await fetch(`http://127.0.0.1:8765/${cmd}`, { method: "POST", body: JSON.stringify(args) });
  return JSON.parse(await res.text()) as T;
}

const MB = 1048576;
export const memory = reactive({
  availMb: 0, // free right now, as Windows reports it
  totalMb: 0, // installed
  heldGuidedMb: 0, // kept by the Guided Study solve you can still browse
  heldThreeMb: 0, // kept by the 3-Way Pots solve you can still browse
  swapFreeMb: 0, // room left in the page file, which a solve can spill into (slowly)
  allowSlow: false, // the user agreed to start a solve that does not fit in the free memory
  released: { guided: 0, threeway: 0 }, // bumped when a tab's stored solve is dropped
});

/**
 * Whether a solve needing `needMb` can start with `freeMb` free. "ok": it fits. "slow": it is larger
 * than the free memory but smaller than what is installed, so Windows makes room by moving other
 * programs to disk; it runs, far slower, until memory frees up. "no": it is larger than the computer
 * can hold at all, and starting it would end the program.
 */
export function fit(needMb: number, freeMb: number): "ok" | "slow" | "no" {
  if (!freeMb || needMb <= freeMb * 0.85) return "ok";
  const ceiling = Math.min(memory.totalMb * 0.9, freeMb + memory.swapFreeMb * 0.8);
  return needMb <= ceiling ? "slow" : "no";
}
export const slowText = (needMb: number, freeMb: number) =>
  `This needs about ${gb(needMb)} of memory and ${gb(freeMb)} of your ${gb(memory.totalMb)} is free right now. It can still run: Windows makes room by moving other programs to disk, which can make the solve many times slower and the computer sluggish while it runs. Closing other programs helps at once, also after the solve has started.`;
export const noFitText = (needMb: number) =>
  `This needs about ${gb(needMb)} of memory, more than this computer can give a solve (${gb(memory.totalMb)} installed). Use fewer bet sizes or fewer raises, or start on the turn by adding a fourth board card.`;

export async function refreshMemory() {
  try {
    const [avail, total, guided, three, swap] = await call<[number, number, number, number, number?]>("memory_status");
    memory.swapFreeMb = (swap ?? 0) / MB;
    memory.availMb = avail / MB; memory.totalMb = total / MB; memory.heldGuidedMb = guided / MB; memory.heldThreeMb = three / MB;
  } catch { /* keep the last reading */ }
}

/** Drops the other tab's stored solve so its memory can be used. */
export async function releaseSolve(which: "guided" | "threeway") {
  await call<void>("release_solve", { which });
  memory.released[which]++;
  await refreshMemory();
}

let started = false;
export function startMemoryWatch() {
  if (started) return;
  started = true;
  refreshMemory();
  window.setInterval(() => { if (!document.hidden) refreshMemory(); }, 4000);
}

export const gb = (mb: number) => `${(mb / 1024).toFixed(1)} GB`;
