// The colours of actions and suits. Four sets to choose from in Settings: three warm ones made for the paper-and-ink
// look (bets run light to dark as they grow, and none of them uses gold, which is kept for "chosen"), and one made to
// stay apart for people who see red and green alike (the Okabe-Ito colours: blue, green, yellow, orange, vermilion, purple).
import { ref, computed } from "vue";

export type ColourSet = "moss" | "brick" | "wine" | "safe";
export const COLOUR_SETS: { id: ColourSet; name: string; note: string }[] = [
  { id: "moss", name: "Moss and clay", note: "Check and call in a mossy green, bets from clay to rust." },
  { id: "brick", name: "Sand and brick", note: "Check and call in pale sand, bets from salmon to brick." },
  { id: "wine", name: "Straw and wine", note: "The most muted: bets from dusty rose to wine." },
  { id: "safe", name: "Colour-blind safe", note: "Blue, green, yellow, orange and purple, and card suits that stay apart." },
];
const read = (): ColourSet => { try { const v = localStorage.getItem("pontiac-colours"); return v === "safe" || v === "brick" || v === "wine" ? v : "moss"; } catch { return "moss"; } };
export const colourSet = ref<ColourSet>(read());
/** true = the colour-blind-safe set */
export const colourSafe = computed(() => colourSet.value === "safe");
export function applyColours() { document.documentElement.classList.toggle("cb", colourSet.value === "safe"); }
export function setColours(id: ColourSet) {
  colourSet.value = id;
  try { localStorage.setItem("pontiac-colours", id); } catch { /* not remembered */ }
  applyColours();
}

export interface Palette { fold: string; passive: string; limp: string; bets: string[]; allIn: string }
export const PALETTES: Record<ColourSet, Palette> = {
  moss: { fold: "#c5bdae", passive: "#93a67f", limp: "#b3c0a2", bets: ["#e6b894", "#d48f66", "#b04a32", "#812c23", "#5c1b1d"], allIn: "#5c1b1d" },
  brick: { fold: "#a3a5a0", passive: "#d8cfa6", limp: "#e6dfc2", bets: ["#edbfa5", "#e09272", "#c0553d", "#94342a", "#6e2020"], allIn: "#6e2020" },
  wine: { fold: "#b0aca4", passive: "#d9cc9c", limp: "#e6dcba", bets: ["#e3bbb3", "#cf8f8c", "#a8505a", "#7c3045", "#5b2233"], allIn: "#5b2233" },
  // bets run light to dark as they grow: yellow, orange, vermilion, purple, deep purple
  safe: { fold: "#56B4E9", passive: "#009E73", limp: "#009E73", bets: ["#F0E442", "#E69F00", "#D55E00", "#CC79A7", "#7B3F9E"], allIn: "#7B3F9E" },
};
export const actionPalette = () => PALETTES[colourSet.value];
