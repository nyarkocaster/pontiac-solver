// A signal that a long solve has finished, for when the window is in the background or the user
// has looked away: a short two-note chime, a mark in the window title, and (in the desktop app) a
// flash of the taskbar button. Short solves stay silent. The sound can be the chime or nothing; the chime is made here from two simple tones.
import { useStore } from "../store";

const inTauri = () => typeof window !== "undefined" && "__TAURI_IPC__" in window;
let baseTitle = "";
function chime() {
  try {
    const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    const ctx = new Ctx(); const t0 = ctx.currentTime;
    [[660, 0], [880, 0.16]].forEach(([hz, at]) => {
      const o = ctx.createOscillator(); const g = ctx.createGain();
      o.type = "sine"; o.frequency.value = hz;
      g.gain.setValueAtTime(0.0001, t0 + at); g.gain.exponentialRampToValueAtTime(0.12, t0 + at + 0.02); g.gain.exponentialRampToValueAtTime(0.0001, t0 + at + 0.32);
      o.connect(g).connect(ctx.destination); o.start(t0 + at); o.stop(t0 + at + 0.35);
    });
    window.setTimeout(() => void ctx.close(), 900);
  } catch { /* no sound device: the title still changes */ }
}
export type SoundKind = "chime" | "off";
/** Plays the chosen sound now (also used by the "Hear it" button). */
export function playSound(kind: SoundKind) { if (kind === "chime") chime(); }

/** Call when a solve ends. `seconds` is how long it ran; `ok` whether it produced a result. */
export async function solveFinished(seconds: number, ok: boolean) {
  const away = document.hidden || !document.hasFocus();
  if (seconds < 20 && !away) return;
  playSound(useStore().soundKind);
  if (!away) return;
  if (!baseTitle) baseTitle = document.title;
  document.title = `${ok ? "✓ Solved" : "Stopped"} · ${baseTitle}`;
  const back = () => { document.title = baseTitle; window.removeEventListener("focus", back); };
  window.addEventListener("focus", back);
  if (inTauri()) {
    try { const w = await import("@tauri-apps/api/window"); await w.appWindow.requestUserAttention(w.UserAttentionType.Informational); } catch { /* not allowed on this system */ }
  }
}
