// The notebook: takeaways saved from results, kept on this computer. One list shared by every
// result tab, two-player or three-player, so a note saved in one tab shows in the others at once.
import { computed, ref, watch } from "vue";

export interface Note { at: number; text: string }

const KEY = "ns-notebook";
const read = (): Note[] => { try { const v = JSON.parse(localStorage.getItem(KEY) ?? "[]"); return Array.isArray(v) ? v : []; } catch { return []; } };

export const notebook = ref<Note[]>(read());
watch(notebook, (n) => { try { localStorage.setItem(KEY, JSON.stringify(n)); } catch { /* storage full or off: kept for this session only */ } }, { deep: true });

/** Adds a note at the top; returns false when there is nothing to save. */
export function addNote(text: string): boolean {
  const t = text.trim(); if (!t) return false;
  notebook.value = [{ at: Date.now(), text: t }, ...notebook.value];
  return true;
}
export const removeNote = (i: number) => { notebook.value = notebook.value.filter((_n, j) => j !== i); };
export const notebookText = computed(() => notebook.value.map((n) => `${new Date(n.at).toLocaleDateString()}\n${n.text}`).join("\n\n"));
export function downloadNotebook() {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([notebookText.value], { type: "text/plain" }));
  a.download = "pontiac-solver-notebook.txt";
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 2000);
}
