// The colours of actions and suits, in two sets: the usual one (greens and reds), and one made to stay apart for
// people who see red and green alike (the Okabe-Ito colours: blue, green, yellow, orange, vermilion, purple).
import { ref } from "vue";

const read = () => { try { return localStorage.getItem("pontiac-colours") === "safe"; } catch { return false; } };
/** true = the colour-blind-safe set */
export const colourSafe = ref(read());
export function applyColours() { document.documentElement.classList.toggle("cb", colourSafe.value); }
export function toggleColours() {
  colourSafe.value = !colourSafe.value;
  try { localStorage.setItem("pontiac-colours", colourSafe.value ? "safe" : "usual"); } catch { /* not remembered */ }
  applyColours();
}

const USUAL = { fold: "#93c5fd", passive: "#6ee7b7", limp: "#9BD6B4", bets: ["#fca5a5", "#f87171", "#ef4444", "#b91c1c", "#7f1d1d"], allIn: "" };
// bets run light to dark as they grow: yellow, orange, vermilion, purple, deep purple
const SAFE = { fold: "#56B4E9", passive: "#009E73", limp: "#009E73", bets: ["#F0E442", "#E69F00", "#D55E00", "#CC79A7", "#7B3F9E"], allIn: "" };
export const actionPalette = () => (colourSafe.value ? SAFE : USUAL);
