// A signal that a long solve has finished, for when the window is in the background or the user
// has looked away: a short two-note chime, a mark in the window title, and (in the desktop app) a
// flash of the taskbar button. Short solves stay silent. The sound can be the chime, an engine
// starting up, or nothing; both sounds are made here from simple tones, and a recording of an engine is used in place of the made-up one when one is shipped.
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
// A recording, when one is shipped in src/assets/sounds (engine.ogg, .mp3 or .wav), is played in place of the made-up
// engine below. None is shipped yet.
const ENGINE_FILE = Object.values(import.meta.glob("../assets/sounds/engine.*", { eager: true, query: "?url", import: "default" }))[0] as string | undefined;
/** A big V8 turning over, catching, revving once and settling into a lumpy idle: about three and a half seconds.
 *  Built to sound low on small speakers too: those cannot play the 40 to 50 Hz of a real idle, so the weight is put
 *  in the 100 to 400 Hz its exhaust pulses excite, and the pulses themselves are kept slow and uneven. */
function engine() {
  if (ENGINE_FILE) { try { const a = new Audio(ENGINE_FILE); a.volume = 0.7; void a.play(); return; } catch { /* fall through to the made-up one */ } }
  try {
    const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    const ctx = new Ctx(); const t0 = ctx.currentTime + 0.02;
    const out = ctx.createGain(); out.gain.value = 0.4; // loud enough, and short of the point where it would clip
    const top = ctx.createBiquadFilter(); top.type = "lowpass"; top.frequency.value = 1700; top.Q.value = 0.5; // nothing thin or fizzy gets out
    out.connect(top).connect(ctx.destination);
    const noiseBuf = (secs: number) => { const n = Math.floor(ctx.sampleRate * secs); const b = ctx.createBuffer(1, n, ctx.sampleRate); const d = b.getChannelData(0); for (let i = 0; i < n; i++) d[i] = Math.random() * 2 - 1; return b; };
    const shaper = (drive: number) => { const c = new Float32Array(513); for (let i = 0; i < 513; i++) c[i] = Math.tanh(drive * ((i - 256) / 256)); const w = ctx.createWaveShaper(); w.curve = c; return w; };

    // 1. the starter: not a whine but the engine being dragged round, "ruh-ruh-ruh", five heavy turns
    const crank = 0.75;
    const st = ctx.createOscillator(); st.type = "sawtooth"; st.frequency.setValueAtTime(62, t0); st.frequency.linearRampToValueAtTime(74, t0 + crank);
    const stNoise = ctx.createBufferSource(); stNoise.buffer = noiseBuf(crank + 0.1); const stNoiseAmt = ctx.createGain(); stNoiseAmt.gain.value = 0.5;
    const stBody = ctx.createBiquadFilter(); stBody.type = "bandpass"; stBody.frequency.value = 260; stBody.Q.value = 0.9;
    const stGain = ctx.createGain(); stGain.gain.setValueAtTime(0.0001, t0); stGain.gain.exponentialRampToValueAtTime(0.5, t0 + 0.05); stGain.gain.setValueAtTime(0.5, t0 + crank - 0.1); stGain.gain.exponentialRampToValueAtTime(0.0001, t0 + crank + 0.08);
    const turn = ctx.createOscillator(); turn.type = "sine"; turn.frequency.setValueAtTime(6, t0); turn.frequency.linearRampToValueAtTime(7.5, t0 + crank);
    const turnAmt = ctx.createGain(); turnAmt.gain.value = 0.42; turn.connect(turnAmt).connect(stGain.gain);
    st.connect(stBody); stNoise.connect(stNoiseAmt).connect(stBody); stBody.connect(shaper(2.5)).connect(stGain).connect(out);

    // 2. the engine. `fire` is the firing rate: it catches, revs once and falls back to a slow idle
    const at = t0 + crank - 0.12; const end = at + 2.75;
    const fire = (p: AudioParam, k: number) => {
      p.setValueAtTime(30 * k, at); p.linearRampToValueAtTime(50 * k, at + 0.14);
      p.exponentialRampToValueAtTime(118 * k, at + 0.55); p.exponentialRampToValueAtTime(43 * k, at + 1.45); p.setValueAtTime(43 * k, end);
    };
    const a = ctx.createOscillator(); a.type = "sawtooth"; fire(a.frequency, 1);      // each cylinder firing
    const b = ctx.createOscillator(); b.type = "sawtooth"; fire(b.frequency, 0.502);  // the bank-to-bank growl under it
    const c = ctx.createOscillator(); c.type = "square"; fire(c.frequency, 1.5);      // the off-beat that makes a V8 burble
    const aMix = ctx.createGain(); aMix.gain.value = 0.55; const bMix = ctx.createGain(); bMix.gain.value = 0.7; const cMix = ctx.createGain(); cMix.gain.value = 0.16;
    const tones = ctx.createGain(); a.connect(aMix).connect(tones); b.connect(bMix).connect(tones); c.connect(cMix).connect(tones);
    // exhaust: noise let out in pulses at the firing rate, which is most of what "throaty" is
    const ex = ctx.createBufferSource(); ex.buffer = noiseBuf(2.9);
    const exBand = ctx.createBiquadFilter(); exBand.type = "bandpass"; exBand.frequency.value = 210; exBand.Q.value = 0.7;
    const exGate = ctx.createGain(); exGate.gain.value = 0.5; const gate = ctx.createOscillator(); gate.type = "sawtooth"; fire(gate.frequency, 1); const gateAmt = ctx.createGain(); gateAmt.gain.value = 0.5; gate.connect(gateAmt).connect(exGate.gain);
    const exMix = ctx.createGain(); exMix.gain.value = 0.9; ex.connect(exBand).connect(exGate).connect(exMix).connect(tones);
    // the lope of a big cam: every fourth pulse lands harder, slow enough at idle to be heard as a beat
    const loped = ctx.createGain(); loped.gain.value = 0.7; const lope = ctx.createOscillator(); lope.type = "triangle"; fire(lope.frequency, 0.25);
    const lopeAmt = ctx.createGain(); lopeAmt.gain.setValueAtTime(0.12, at); lopeAmt.gain.linearRampToValueAtTime(0.34, at + 1.5); lope.connect(lopeAmt).connect(loped.gain);
    // the pipe: driven hard, then a resonant low-pass that opens with the rev, and a hump where a chest would feel it
    const throat = ctx.createBiquadFilter(); throat.type = "lowpass"; throat.Q.value = 2.2;
    throat.frequency.setValueAtTime(240, at); throat.frequency.linearRampToValueAtTime(820, at + 0.5); throat.frequency.exponentialRampToValueAtTime(330, at + 1.45);
    const body = ctx.createBiquadFilter(); body.type = "peaking"; body.frequency.value = 150; body.Q.value = 0.9; body.gain.value = 9;
    const eng = ctx.createGain();
    eng.gain.setValueAtTime(0.0001, at); eng.gain.exponentialRampToValueAtTime(0.55, at + 0.1); eng.gain.setValueAtTime(0.55, at + 0.7);
    eng.gain.exponentialRampToValueAtTime(0.4, at + 1.45); eng.gain.setValueAtTime(0.4, end - 0.55); eng.gain.exponentialRampToValueAtTime(0.0001, end);
    tones.connect(loped).connect(shaper(4.5)).connect(throat).connect(body).connect(eng).connect(out);

    for (const o of [st, turn]) { o.start(t0); o.stop(t0 + crank + 0.1); }
    stNoise.start(t0); stNoise.stop(t0 + crank + 0.1);
    for (const o of [a, b, c, gate, lope]) { o.start(at); o.stop(end + 0.05); }
    ex.start(at); ex.stop(end + 0.05);
    window.setTimeout(() => void ctx.close(), 4200);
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
