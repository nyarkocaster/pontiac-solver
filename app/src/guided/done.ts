// A signal that a long solve has finished, for when the window is in the background or the user
// has looked away: a short two-note chime, a mark in the window title, and (in the desktop app) a
// flash of the taskbar button. Short solves stay silent. The sound can be the chime, a lock opening, or nothing; both are made here from simple tones.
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
// A lock opening: three pins click into place, each a little higher than the last, then the bolt turns with a low
// knock and a short ring. Made from tones and a puff of noise, so nothing is shipped as a recording.
function lock() {
  try {
    const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    const ctx = new Ctx(); const t0 = ctx.currentTime + 0.02;
    const out = ctx.createGain(); out.gain.value = 0.9; out.connect(ctx.destination);
    const noise = (at: number, len: number, hz: number, q: number, vol: number) => {
      const n = Math.floor(ctx.sampleRate * len), buf = ctx.createBuffer(1, n, ctx.sampleRate), d = buf.getChannelData(0);
      for (let i = 0; i < n; i++) d[i] = (Math.random() * 2 - 1) * Math.pow(1 - i / n, 3);
      const src = ctx.createBufferSource(); src.buffer = buf;
      const f = ctx.createBiquadFilter(); f.type = "bandpass"; f.frequency.value = hz; f.Q.value = q;
      const g = ctx.createGain(); g.gain.value = vol;
      src.connect(f).connect(g).connect(out); src.start(t0 + at);
    };
    const tone = (at: number, len: number, hz: number, to: number, vol: number, type: OscillatorType = "sine") => {
      const o = ctx.createOscillator(), g = ctx.createGain(); o.type = type;
      o.frequency.setValueAtTime(hz, t0 + at); o.frequency.exponentialRampToValueAtTime(to, t0 + at + len);
      g.gain.setValueAtTime(0.0001, t0 + at); g.gain.exponentialRampToValueAtTime(vol, t0 + at + 0.004); g.gain.exponentialRampToValueAtTime(0.0001, t0 + at + len);
      o.connect(g).connect(out); o.start(t0 + at); o.stop(t0 + at + len + 0.02);
    };
    // the pins
    [[0, 2300], [0.11, 2600], [0.21, 2950]].forEach(([at, hz]) => { noise(at, 0.03, hz, 9, 0.5); tone(at, 0.035, hz, hz * 0.9, 0.05, "triangle"); });
    // the bolt
    noise(0.36, 0.09, 700, 1.2, 0.55); tone(0.36, 0.16, 170, 90, 0.3); tone(0.37, 0.4, 1320, 1300, 0.035, "triangle"); tone(0.37, 0.3, 1985, 1970, 0.018);
    window.setTimeout(() => void ctx.close(), 1300);
  } catch { /* no sound device: the title still changes */ }
}
export type SoundKind = "chime" | "lock" | "off";
/** Plays the chosen sound now (also used when a sound is picked in Settings). */
export function playSound(kind: SoundKind) { if (kind === "chime") chime(); else if (kind === "lock") lock(); }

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
