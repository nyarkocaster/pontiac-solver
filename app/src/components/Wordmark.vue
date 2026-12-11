<template>
  <canvas ref="cv" width="1400" height="280" class="block w-full h-auto cursor-pointer" role="img" aria-label="Lockpick GTO" title="Click to watch it form again" @click="form" />
</template>

<script setup lang="ts">
// The name, forming from grains of ink the way an e-reader's screen settles. The grains on the outline of each
// letter are always laid (a little under full strength) so the edge reads cleanly; the inside keeps its grain.
import { onMounted, onBeforeUnmount, ref } from "vue";

const cv = ref<HTMLCanvasElement | null>(null);
const C = 4, W = 1400, H = 280, cols = W / C, rows = H / C;
const dark = new Float32Array(cols * rows), gold = new Uint8Array(cols * rows), edge = new Uint8Array(cols * rows), thr = new Float32Array(cols * rows);
for (let i = 0; i < thr.length; i++) thr[i] = Math.random();
let run = 0, INK = "#262522", GOLD = "#c9a13d", GHOST = "#b9b6ad";
const reduce = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;

function colours() {
  const css = getComputedStyle(document.documentElement), v = (n: string) => `rgb(${css.getPropertyValue(n).trim().split(/\s+/).join(",")})`;
  INK = v("--ink"); GOLD = v("--gold-hi"); GHOST = v("--rule");
}
function target() {
  const off = document.createElement("canvas"); off.width = W; off.height = H; const o = off.getContext("2d")!;
  o.textBaseline = "alphabetic"; o.fillStyle = "#000";
  o.font = "800 190px Literata, Georgia, serif"; o.fillText("Lockpick", 8, 200);
  const w = o.measureText("Lockpick").width;
  o.font = "600 84px Literata, Georgia, serif"; o.fillStyle = "#f00"; o.fillText("GTO", 8 + w + 34, 200);
  const d = o.getImageData(0, 0, W, H).data;
  for (let y = 0; y < rows; y++) for (let x = 0; x < cols; x++) {
    let a = 0, r = 0;
    for (let dy = 0; dy < C; dy += 2) for (let dx = 0; dx < C; dx += 2) { const k = ((y * C + dy) * W + x * C + dx) * 4; a += d[k + 3]; r += d[k]; }
    dark[y * cols + x] = a / (4 * 255); gold[y * cols + x] = r > 300 ? 1 : 0;
  }
  const IN = 0.45, at = (x: number, y: number) => (x < 0 || y < 0 || x >= cols || y >= rows ? 0 : dark[y * cols + x]);
  for (let y = 0; y < rows; y++) for (let x = 0; x < cols; x++) {
    const k = y * cols + x;
    edge[k] = dark[k] >= IN && (at(x - 1, y) < IN || at(x + 1, y) < IN || at(x, y - 1) < IN || at(x, y + 1) < IN) ? 1 : 0;
  }
}
function draw(t: number) {
  const cx = cv.value?.getContext("2d"); if (!cx) return;
  cx.clearRect(0, 0, W, H);
  const e = t < 1 ? 1 - Math.pow(1 - t, 3) : 1;
  for (let y = 0; y < rows; y++) for (let x = 0; x < cols; x++) {
    const k = y * cols + x, d = dark[k];
    if (d < 0.05) { if (t < 0.8 && thr[k] > 0.992 + t * 0.008) { cx.globalAlpha = 1; cx.fillStyle = GHOST; cx.fillRect(x * C, y * C, C - 1, C - 1); } continue; }
    cx.fillStyle = gold[k] ? GOLD : INK;
    if (edge[k]) { if (thr[k] < e * 1.6) { cx.globalAlpha = 0.86; cx.fillRect(x * C, y * C, C - 0.6, C - 0.6); } continue; }
    if (thr[k] < d * e * 1.25) { cx.globalAlpha = 0.55 + 0.45 * Math.min(1, d * e * 1.4); cx.fillRect(x * C, y * C, C - 0.6, C - 0.6); }
  }
  cx.globalAlpha = 1;
}
function form() {
  colours();
  const mine = ++run, t0 = performance.now();
  if (reduce) { draw(1); return; }
  const step = (now: number) => { if (mine !== run) return; const t = Math.min(1, (now - t0) / 1500); draw(t); if (t < 1) requestAnimationFrame(step); };
  requestAnimationFrame(step);
}
// the look can change while the page is open: redraw in the new ink
let watcher: MutationObserver | null = null;
onMounted(() => {
  colours(); target(); draw(1);
  (document.fonts?.ready ?? Promise.resolve()).then(() => { target(); form(); });
  watcher = new MutationObserver(() => { colours(); draw(1); });
  watcher.observe(document.documentElement, { attributes: true, attributeFilter: ["class"] });
});
onBeforeUnmount(() => { run++; watcher?.disconnect(); });
defineExpose({ form });
</script>
