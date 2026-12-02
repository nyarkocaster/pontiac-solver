// Solved heads-up preflop charts shipped with the app. One file per game: stack, ante and rake are read from the name,
// so a chart can be found without loading it.
//   hu_20bb.json              20 bb, each player antes an eighth of a big blind (the tournament set)
//   hu_20bb_noante.json       20 bb, no ante, no rake (tournament without antes, and cash without rake)
//   hu_100bb_noante_rake.json 100 bb, no ante, raked (cash)
import type { Preflop } from "./api3";
const FILES = import.meta.glob("../assets/preflop/hu_*bb*.json") as Record<string, () => Promise<{ default: Preflop }>>;
export const SET_ANTE = 0.125;
export interface ChartFile { stack: number; ante: number; rake: boolean; load: () => Promise<Preflop> }
export const charts: ChartFile[] = Object.keys(FILES).map((path) => {
  const m = /hu_([\d.]+)bb((?:_[a-z]+)*)\.json$/.exec(path)!; const tags = m[2].split("_");
  return { stack: Number(m[1]), ante: tags.includes("noante") ? 0 : SET_ANTE, rake: tags.includes("rake"), load: async () => (await FILES[path]()).default };
}).sort((a, b) => a.stack - b.stack || a.ante - b.ante || Number(a.rake) - Number(b.rake));
export const chartFor = (stack: number, ante: number, rake = false) => charts.find((c) => c.stack === stack && Math.abs(c.ante - ante) < 1e-9 && c.rake === rake);
// the charts for a stack, whatever their ante and rake: what the page offers when the table's own does not match
export const chartsAt = (stack: number) => charts.filter((c) => c.stack === stack);
export const chartName = (c: { ante: number; rake: boolean }) => `${c.ante ? `${c.ante} bb ante each` : "no ante"}${c.rake ? ", raked" : ""}`;
