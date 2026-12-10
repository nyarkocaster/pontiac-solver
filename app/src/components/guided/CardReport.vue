<template>
  <div>
    <div v-if="!rows.length && !busy">
      <button class="btn-quiet" @click="run">Compare every {{ street }} card</button>
      <p class="hint mt-1.5">Shows which cards help which player, and how often the next player bets on each. Takes a few seconds.</p>
    </div>
    <p v-else-if="busy" class="text-sm font-bold text-accent" role="status">Looking at each card… {{ done }} of {{ cards.length }}</p>
    <template v-else>
      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="seg" role="group" aria-label="What the cards show">
          <button :class="metric === 'bet' ? 'seg-on' : ''" @click="metric = 'bet'">How often {{ actor }} bets</button>
          <button :class="metric === 'eq' ? 'seg-on' : ''" @click="metric = 'eq'">{{ names[hero] }}'s chance to win</button>
          <button v-if="hasEv" :class="metric === 'ev' ? 'seg-on' : ''" data-card-value :title="`What the whole of ${names[hero]}'s range is worth on average once the card falls, with the play that follows`" @click="metric = 'ev'">Worth to {{ names[hero] }}</button>
        </div>
        <button class="text-xs text-accent font-bold underline" @click="table = !table">{{ table ? "Show the cards" : "Show as a table" }}</button>
      </div>
      <div v-if="!table" class="mt-3 grid gap-[3px]" style="grid-template-columns: repeat(13, minmax(0, 1fr))">
        <template v-for="s in [3, 2, 1, 0]" :key="s">
          <template v-for="r in [12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0]" :key="r">
            <button v-if="byId.get(r * 4 + s)" class="cell" :title="tip(byId.get(r * 4 + s)!)" @click="$emit('pick', r * 4 + s)">
              <span :class="SUIT_COLOR[SUIT_CHARS[s]]" class="font-bold">{{ RANK_CHARS[r] }}{{ SUIT_SYMBOL[SUIT_CHARS[s]] }}</span>
              <span class="tabular-nums text-[10px] leading-none text-muted">{{ metric === 'ev' ? short(evOf(byId.get(r * 4 + s)!)) : Math.round(val(byId.get(r * 4 + s)!) * 100) }}</span>
              <span class="bar"><span :style="{ width: val(byId.get(r * 4 + s)!) * 100 + '%' }"></span></span>
            </button>
            <span v-else class="cell cell-off" aria-hidden="true"></span>
          </template>
        </template>
      </div>
      <table v-else class="w-full text-sm mt-2 tabular-nums">
        <thead><tr class="text-left text-xs text-muted"><th class="font-normal py-1">Card</th><th class="font-normal text-right">{{ actor }} bets</th><th v-for="(n, i) in names" :key="i" class="font-normal text-right">{{ n }} wins</th><th v-if="hasEv" class="font-normal text-right">Worth to {{ names[hero] }}</th></tr></thead>
        <tbody>
          <tr v-for="r in sorted" :key="r.id" class="border-t border-rule">
            <td class="py-0.5 font-bold" :class="SUIT_COLOR[r.label[1]]">{{ r.label[0] }}{{ SUIT_SYMBOL[r.label[1]] }}</td>
            <td class="text-right">{{ pc(r.bet) }}</td><td v-for="(_n, i) in names" :key="i" class="text-right">{{ r.equity[i] === undefined ? "–" : pc(r.equity[i]) }}</td>
            <td v-if="hasEv" class="text-right">{{ money(evOf(r)) }}</td>
          </tr>
        </tbody>
      </table>
      <!-- the cards by what they do to the board: the same numbers as averages, which is what carries over to other hands -->
      <div v-if="groups.length > 1" class="mt-3" data-kinds>
        <h4 class="text-xs font-bold text-muted uppercase tracking-wide">By kind of {{ street }} card</h4>
        <table class="w-full text-sm mt-1 tabular-nums">
          <thead><tr class="text-left text-xs text-muted"><th class="font-normal py-1">Kind</th><th class="font-normal text-right">Cards</th><th class="font-normal pl-3">{{ actor }} bets</th><th class="font-normal pl-3">{{ names[hero] }} wins</th><th v-if="hasEv" class="font-normal text-right pl-3" :title="`What ${names[hero]}'s range is worth on these cards, on average`">Worth</th></tr></thead>
          <tbody>
            <tr v-for="g in groups" :key="g.name" class="border-t border-rule" :title="g.cards">
              <td class="py-0.5 pr-2 font-bold">{{ g.name }}</td><td class="text-right">{{ g.n }}</td>
              <td class="pl-3 w-[32%]"><div class="flex items-center gap-2"><span class="bar !h-2"><span :style="{ width: g.bet * 100 + '%' }"></span></span><span class="w-9 text-right">{{ pc(g.bet) }}</span></div></td>
              <td class="pl-3 w-[32%]"><div class="flex items-center gap-2"><span class="bar !h-2"><span :style="{ width: g.eq * 100 + '%' }"></span></span><span class="w-9 text-right">{{ pc(g.eq) }}</span></div></td>
              <td v-if="hasEv" class="pl-3 text-right" :class="g.ev > allEv * 1.03 ? 'v-up' : g.ev < allEv * 0.97 ? 'v-down' : ''">{{ money(g.ev) }}</td>
            </tr>
            <tr class="border-t border-rule text-muted"><td class="py-0.5">Every card</td><td class="text-right">{{ rows.length }}</td><td class="pl-3 text-right">{{ pc(avg((r) => r.bet, rows)) }}</td><td class="pl-3 text-right">{{ pc(avg((r) => r.equity[hero] ?? 0, rows)) }}</td><td v-if="hasEv" class="pl-3 text-right">{{ money(allEv) }}</td></tr>
          </tbody>
        </table>
        <p v-if="kindNote" class="mt-1.5 text-sm">{{ kindNote }}</p>
        <p class="hint mt-1">Each card counts once, under the first kind it fits, in the order shown. Hover a row for its cards.</p>
      </div>
      <ul class="mt-3 space-y-1 text-sm">
        <li v-for="(t, i) in notes" :key="i" class="flex gap-2"><span class="text-accent font-bold">•</span><span>{{ t }}</span></li>
      </ul>
      <p class="hint mt-1.5">{{ metric === "ev" ? `The number on each card is what ${names[hero]}'s range is worth on it; the bar runs from the worst card to the best.` : "The number and bar on each card are percentages." }} Click a card to deal it.</p>
    </template>
    <p v-if="error" class="mt-2 text-sm font-bold text-danger">{{ error }}</p>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { RANK_CHARS, SUIT_CHARS, SUIT_SYMBOL, SUIT_COLOR } from "../../guided/data";

export interface CardRow { actor: string; bet: number; equity: number[]; /** what each player's range is worth on the card, in the solve's chips */ ev?: number[] }
const props = defineProps<{ /** the board before the card, like ["Ks", "7h", "2d"]: with it the cards are also grouped by kind */ board?: string[]; cards: [string, number][]; names: string[]; hero: number; street: string; resetKey: string; /** writes an amount of the solve's chips as money or big blinds */ fmt?: (chips: number) => string; load: (id: number) => Promise<CardRow> }>();
defineEmits<{ (e: "pick", id: number): void }>();
interface Row extends CardRow { id: number; label: string }
const rows = ref<Row[]>([]); const busy = ref(false); const done = ref(0); const error = ref("");
const metric = ref<"bet" | "eq" | "ev">("bet"); const table = ref(false);
let token = 0;
watch(() => props.resetKey, () => { token++; rows.value = []; busy.value = false; error.value = ""; });
async function run() {
  const mine = ++token; busy.value = true; done.value = 0; error.value = ""; const out: Row[] = [];
  try {
    for (const [label, id] of props.cards) { const r = await props.load(id); if (mine !== token) return; out.push({ ...r, id, label }); done.value++; }
    rows.value = out;
  } catch (e) { if (mine === token) error.value = String((e as Error).message ?? e); }
  finally { if (mine === token) busy.value = false; }
}
const byId = computed(() => new Map(rows.value.map((r) => [r.id, r])));
const actor = computed(() => rows.value[0]?.actor ?? "the next player");
const hasEv = computed(() => rows.value.length > 0 && rows.value.every((r) => Number.isFinite(r.ev?.[props.hero])));
const evOf = (r: Row) => r.ev?.[props.hero] ?? 0;
const evSpan = computed(() => { const v = rows.value.map(evOf); return v.length ? [Math.min(...v), Math.max(...v)] : [0, 1]; });
const allEv = computed(() => avg(evOf, rows.value));
const money = (x: number) => (props.fmt ? props.fmt(Math.round(x * 10) / 10) : String(Math.round(x * 10) / 10));
/** an amount short enough for a card: the digits only */
const short = (x: number) => money(x).replace(/[^\d.,-]/g, "");
/** the bar's length, 0 to 1: a share for the two percentages, the place between the worst and best card for value */
const val = (r: Row) => (metric.value === "bet" ? r.bet : metric.value === "eq" ? r.equity[props.hero] ?? 0 : evSpan.value[1] > evSpan.value[0] ? (evOf(r) - evSpan.value[0]) / (evSpan.value[1] - evSpan.value[0]) : 0.5);
const pc = (v: number) => Math.round(v * 100) + "%";
const sorted = computed(() => [...rows.value].sort((a, b) => val(b) - val(a)));
const tip = (r: Row) => `${r.label}: ${r.actor} bets ${pc(r.bet)}. ` + props.names.map((n, i) => (r.equity[i] === undefined ? "" : `${n} wins ${pc(r.equity[i])}`)).filter(Boolean).join(", ") + (hasEv.value ? `. ${props.names[props.hero]}'s range is worth ${money(evOf(r))}` : "");
const avg = (f: (r: Row) => number, list: Row[]) => (list.length ? list.reduce((a, r) => a + f(r), 0) / list.length : 0);
const RANKS = "23456789TJQKA";
/** What a card does to the board, most telling first. */
function kindOf(label: string, board: string[]): string {
  const r = RANKS.indexOf(label[0]), s = label[1];
  const ranks = board.map((c) => RANKS.indexOf(c[0])), suits = board.map((c) => c[1]);
  if (ranks.includes(r)) return ranks.filter((x) => x === r).length >= 2 ? "Makes three of a kind on the board" : "Pairs the board";
  const same = suits.filter((x) => x === s).length;
  if (same >= 2) return same >= 3 ? "Fourth card of a suit" : "Third card of a suit (a flush is possible)";
  // four to a straight: four different ranks inside a run of five (the ace also counts low)
  const all = [...new Set([...ranks, r])]; const low = all.includes(12) ? [...all, -1] : all;
  const fourBefore = (set: number[]) => { for (let lo = -1; lo <= 8; lo++) if (set.filter((x) => x >= lo && x <= lo + 4).length >= 4) return true; return false; };
  const before = [...new Set(ranks)]; const lowBefore = before.includes(12) ? [...before, -1] : before;
  if (fourBefore(low) && !fourBefore(lowBefore)) return "Four to a straight";
  if (r > Math.max(...ranks)) return "Higher than the board";
  return r < Math.min(...ranks) ? "Low card" : "Middle card";
}
const ORDER = ["Makes three of a kind on the board", "Pairs the board", "Fourth card of a suit", "Third card of a suit (a flush is possible)", "Four to a straight", "Higher than the board", "Middle card", "Low card"];
const groups = computed(() => {
  const b = props.board ?? []; if (b.length < 3 || !rows.value.length) return [];
  const by = new Map<string, Row[]>();
  for (const r of rows.value) { const k = kindOf(r.label, b); by.set(k, [...(by.get(k) ?? []), r]); }
  return ORDER.filter((k) => by.has(k)).map((k) => { const list = by.get(k)!; return { name: k, n: list.length, bet: avg((r) => r.bet, list), eq: avg((r) => r.equity[props.hero] ?? 0, list), ev: avg(evOf, list), cards: names5(list) }; });
});
/** the kinds that stand furthest from the average, in a sentence */
const kindNote = computed(() => {
  const g = groups.value.filter((x) => x.n >= 2); if (g.length < 2) return "";
  const hi = [...g].sort((a, b) => b.bet - a.bet)[0], lo = [...g].sort((a, b) => a.bet - b.bet)[0];
  if (hi.bet - lo.bet < 0.08) return `${actor.value} bets about as often on every kind of card (between ${pc(lo.bet)} and ${pc(hi.bet)}).`;
  return `${actor.value} bets most when the card is “${hi.name.toLowerCase()}” (${pc(hi.bet)}) and least when it is “${lo.name.toLowerCase()}” (${pc(lo.bet)}).`;
});
const names5 = (list: Row[]) => list.map((r) => r.label[0] + SUIT_SYMBOL[r.label[1]]).join(" ");
const notes = computed(() => {
  const rs = rows.value; if (rs.length < 4) return [];
  const eq = [...rs].sort((a, b) => (b.equity[props.hero] ?? 0) - (a.equity[props.hero] ?? 0));
  const bet = [...rs].sort((a, b) => b.bet - a.bet);
  const k = Math.min(5, Math.floor(rs.length / 2));
  const avgBet = rs.reduce((a, r) => a + r.bet, 0) / rs.length;
  const evs = [...rs].sort((a, b) => evOf(b) - evOf(a));
  const worth = hasEv.value ? [`Worth most to ${props.names[props.hero]}: ${names5(evs.slice(0, k))} (${money(evOf(evs[0]))} on the best, ${money(allEv.value)} on an average card). Worth least: ${names5(evs.slice(-k).reverse())} (${money(evOf(evs[evs.length - 1]))}). Where this order differs from the chance to win, the card changes who can bet, not only who is ahead.`] : [];
  return [
    ...worth,
    `Best cards for ${props.names[props.hero]}: ${names5(eq.slice(0, k))} (wins ${pc(eq[0].equity[props.hero] ?? 0)} on the best). Worst: ${names5(eq.slice(-k).reverse())} (${pc(eq[eq.length - 1].equity[props.hero] ?? 0)}).`,
    `${actor.value} bets ${pc(avgBet)} of the time on an average card; most on ${names5(bet.slice(0, k))} (${pc(bet[0].bet)}), least on ${names5(bet.slice(-k).reverse())} (${pc(bet[bet.length - 1].bet)}).`,
  ];
});
</script>

<style scoped>
.cell { @apply flex flex-col items-center gap-[2px] rounded border border-rule bg-surface pt-1 pb-[3px] px-[2px] text-[11px] leading-none hover:border-felt transition-colors; }
.cell-off { @apply border-dashed bg-transparent opacity-40 min-h-[2.4rem]; }
.bar { @apply block w-full h-[4px] rounded-sm bg-paper overflow-hidden; }
.bar > span { @apply block h-full bg-felt; }
.hint { @apply text-xs text-muted; }
.v-up { color: #1f9d57; font-weight: 700; }
.v-down { color: #d9463f; font-weight: 700; }
.btn-quiet { @apply px-3 py-1.5 rounded-lg border border-rule bg-surface text-sm font-bold hover:border-felt; }
.seg { @apply inline-flex rounded-lg border border-rule overflow-hidden text-xs font-bold; }
.seg button { @apply px-2.5 py-1 bg-surface; }
.seg .seg-on { @apply bg-felt text-onfelt; }
</style>
