// A signal that a long solve has finished, for when the window is in the background or the user
// has looked away: a short two-note chime, a mark in the window title, and (in the desktop app) a
// flash of the taskbar button. Short solves stay silent. The sound can be the chime, an engine
// starting up, or nothing; both sounds are made here from simple tones, so no sound file is shipped.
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
/** A big engine turning over, catching, revving once and settling to idle: about two and a half seconds. */
function engine() {
  try {
    const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    const ctx = new Ctx(); const t0 = ctx.currentTime + 0.02;
    const out = ctx.createGain(); out.gain.value = 0.5; out.connect(ctx.destination);
    // the starter: a whine that pulses as it turns the engine over
    const st = ctx.createOscillator(); st.type = "sawtooth"; st.frequency.setValueAtTime(150, t0); st.frequency.linearRampToValueAtTime(205, t0 + 0.55);
    const stBand = ctx.createBiquadFilter(); stBand.type = "bandpass"; stBand.frequency.value = 900; stBand.Q.value = 1.2;
    const stGain = ctx.createGain(); stGain.gain.setValueAtTime(0.0001, t0); stGain.gain.exponentialRampToValueAtTime(0.3, t0 + 0.04); stGain.gain.setValueAtTime(0.3, t0 + 0.5); stGain.gain.exponentialRampToValueAtTime(0.0001, t0 + 0.68);
    const pulse = ctx.createOscillator(); pulse.type = "sine"; pulse.frequency.value = 11; const pulseAmt = ctx.createGain(); pulseAmt.gain.value = 0.17;
    pulse.connect(pulseAmt).connect(stGain.gain);
    st.connect(stBand).connect(stGain).connect(out);
    // the engine: two rough tones an octave apart through a soft clip, with the uneven beat of a big idle
    const at = t0 + 0.5;
    const curve = new Float32Array(257); for (let i = 0; i < 257; i++) { const x = (i - 128) / 128; curve[i] = Math.tanh(3.2 * x); }
    const clip = ctx.createWaveShaper(); clip.curve = curve;
    const low = ctx.createBiquadFilter(); low.type = "lowpass"; low.Q.value = 0.8;
    low.frequency.setValueAtTime(260, at); low.frequency.linearRampToValueAtTime(1500, at + 0.45); low.frequency.exponentialRampToValueAtTime(420, at + 1.3);
    const eng = ctx.createGain();
    eng.gain.setValueAtTime(0.0001, at); eng.gain.exponentialRampToValueAtTime(0.5, at + 0.12); eng.gain.setValueAtTime(0.5, at + 0.6);
    eng.gain.exponentialRampToValueAtTime(0.3, at + 1.3); eng.gain.setValueAtTime(0.3, at + 1.7); eng.gain.exponentialRampToValueAtTime(0.0001, at + 2.15);
    const rev = (o: OscillatorNode, k: number) => { // idle, one blip of the throttle, back to idle
      o.frequency.setValueAtTime(38 * k, at); o.frequency.linearRampToValueAtTime(52 * k, at + 0.15);
      o.frequency.exponentialRampToValueAtTime(128 * k, at + 0.5); o.frequency.exponentialRampToValueAtTime(46 * k, at + 1.3);
    };
    const a = ctx.createOscillator(); a.type = "sawtooth"; rev(a, 1); const b = ctx.createOscillator(); b.type = "square"; rev(b, 2.01); const c = ctx.createOscillator(); c.type = "sawtooth"; rev(c, 0.5);
    const mix = ctx.createGain(); mix.gain.value = 0.5; const bMix = ctx.createGain(); bMix.gain.value = 0.22; const cMix = ctx.createGain(); cMix.gain.value = 0.6;
    a.connect(mix); b.connect(bMix).connect(mix); c.connect(cMix).connect(mix);
    // the beat: loudness wobbles at the firing rate, slower and deeper at idle
    const beat = ctx.createOscillator(); beat.type = "triangle"; rev(beat, 0.25); const beatAmt = ctx.createGain(); beatAmt.gain.value = 0.22; const beaten = ctx.createGain(); beaten.gain.value = 0.75;
    beat.connect(beatAmt).connect(beaten.gain);
    mix.connect(beaten).connect(clip).connect(low).connect(eng).connect(out);
    // exhaust: a little filtered noise under it
    const len = Math.floor(ctx.sampleRate * 2.3); const buf = ctx.createBuffer(1, len, ctx.sampleRate); const d = buf.getChannelData(0); for (let i = 0; i < len; i++) d[i] = Math.random() * 2 - 1;
    const noise = ctx.createBufferSource(); noise.buffer = buf; const nBand = ctx.createBiquadFilter(); nBand.type = "lowpass"; nBand.frequency.value = 520; const nGain = ctx.createGain();
    nGain.gain.setValueAtTime(0.0001, at); nGain.gain.exponentialRampToValueAtTime(0.1, at + 0.3); nGain.gain.exponentialRampToValueAtTime(0.03, at + 1.3); nGain.gain.exponentialRampToValueAtTime(0.0001, at + 2.15);
    noise.connect(nBand).connect(nGain).connect(out);
    for (const o of [st, pulse]) { o.start(t0); o.stop(t0 + 0.72); }
    for (const o of [a, b, c, beat]) { o.start(at); o.stop(at + 2.2); }
    noise.start(at); noise.stop(at + 2.2);
    window.setTimeout(() => void ctx.close(), 3200);
  } catch { /* no sound device: the title still changes */ }
}
export type SoundKind = "chime" | "engine" | "off";
/** Plays the chosen sound now (also used by the "Hear it" button). */
export function playSound(kind: SoundKind) { if (kind === "engine") engine(); else if (kind === "chime") chime(); }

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
