// Draws a strategy chart as a picture, for sharing or teaching: the 13×13 grid with each hand's
// actions as coloured bars (height = how much of the hand is still in the range), a title line
// and a colour key. Drawn by hand on a canvas so it looks the same everywhere and needs no library.
import type { Cell } from "./api";

export interface ChartPicture { title: string; sub: string; grid: Cell[]; actions: string[]; freqs: number[]; colors: string[]; dark: boolean }
const R = "AKQJT98765432";
const name = (i: number) => { const r = Math.floor(i / 13), c = i % 13; return r === c ? R[r] + R[c] : r < c ? R[r] + R[c] + "s" : R[c] + R[r] + "o"; };

export function drawChart(p: ChartPicture): HTMLCanvasElement {
  const S = 2, cell = 46, gap = 2, pad = 18, head = 78;
  const side = 13 * cell + 12 * gap;
  const W = side + 2 * pad, H = head + side + pad;
  const cv = document.createElement("canvas"); cv.width = W * S; cv.height = H * S;
  const g = cv.getContext("2d")!; g.scale(S, S);
  const ink = p.dark ? "#EEE9EB" : "#1B1417", muted = p.dark ? "#A89FA5" : "#6B6268", paper = p.dark ? "#110F12" : "#FAF7F8", empty = p.dark ? "#1D1A1E" : "#EFEAEC";
  g.fillStyle = paper; g.fillRect(0, 0, W, H);
  g.fillStyle = ink; g.font = "800 17px system-ui, sans-serif"; g.textBaseline = "top";
  g.fillText(clip(g, p.title, side), pad, 12);
  g.fillStyle = muted; g.font = "13px system-ui, sans-serif"; g.fillText(clip(g, p.sub, side), pad, 34);
  // colour key with each action's share of the whole range
  let x = pad; g.font = "600 12px system-ui, sans-serif";
  p.actions.forEach((a, i) => {
    const label = `${a} ${Math.round((p.freqs[i] ?? 0) * 100)}%`;
    const w = g.measureText(label).width + 22;
    if (x + w > pad + side) return;
    g.fillStyle = p.colors[i]; g.fillRect(x, 57, 11, 11);
    g.fillStyle = ink; g.fillText(label, x + 15, 56);
    x += w + 8;
  });
  g.textAlign = "center"; g.textBaseline = "middle";
  p.grid.forEach((c, i) => {
    const cx = pad + (i % 13) * (cell + gap), cy = head + Math.floor(i / 13) * (cell + gap);
    g.fillStyle = empty; g.fillRect(cx, cy, cell, cell);
    const left = c.weight <= 0 ? 0 : c.full && c.reach !== undefined ? Math.min(1, c.reach / c.full) : 1;
    if (left > 0) {
      const h = Math.max(2, cell * left); let bx = cx;
      c.freqs.forEach((f, a) => { const w = cell * f; if (w <= 0) return; g.fillStyle = p.colors[a]; g.fillRect(bx, cy + cell - h, w, h); bx += w; });
    }
    g.font = "700 12px system-ui, sans-serif";
    if (left > 0) { g.lineWidth = 3; g.strokeStyle = "rgba(255,255,255,0.85)"; g.strokeText(name(i), cx + cell / 2, cy + cell / 2); g.fillStyle = "#1B1417"; }
    else g.fillStyle = muted;
    g.fillText(name(i), cx + cell / 2, cy + cell / 2);
  });
  return cv;
}
function clip(g: CanvasRenderingContext2D, t: string, w: number) { if (g.measureText(t).width <= w) return t; while (t.length > 4 && g.measureText(t + "…").width > w) t = t.slice(0, -1); return t + "…"; }

const blobOf = (cv: HTMLCanvasElement) => new Promise<Blob>((ok, no) => cv.toBlob((b) => (b ? ok(b) : no(new Error("The picture could not be made."))), "image/png"));
/** Puts the picture on the clipboard, ready to paste into a chat or a document. */
export async function copyPicture(cv: HTMLCanvasElement) {
  const blob = await blobOf(cv);
  await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
}
/** Saves the picture as a PNG file: a save dialog in the desktop app, a download in a browser. */
export async function savePicture(cv: HTMLCanvasElement, fileName: string): Promise<boolean> {
  const blob = await blobOf(cv);
  if ("__TAURI_IPC__" in (window as unknown as Record<string, unknown>)) {
    const { save } = await import("@tauri-apps/api/dialog"); const { writeBinaryFile } = await import("@tauri-apps/api/fs");
    const path = await save({ defaultPath: fileName, filters: [{ name: "Picture", extensions: ["png"] }] });
    if (!path) return false;
    await writeBinaryFile(path, new Uint8Array(await blob.arrayBuffer()));
    return true;
  }
  const a = document.createElement("a"); a.href = URL.createObjectURL(blob); a.download = fileName; a.click();
  window.setTimeout(() => URL.revokeObjectURL(a.href), 5000);
  return true;
}
