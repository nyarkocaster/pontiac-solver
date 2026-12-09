<template>
  <!-- The trainer: hands dealt through the solve on screen, one decision at a time, each one priced. -->
  <div class="practice flex-1 min-h-0 flex flex-col gap-2" data-practice>
    <div class="shrink-0 flex flex-wrap items-center gap-x-4 gap-y-1 rounded-lg border border-rule bg-surface px-3 py-1.5 text-sm" @change="letGo">
      <b>Practice</b>
      <label class="flex items-center gap-1">Play as
        <select v-model.number="hero" class="p-input" aria-label="Which player to play" :disabled="midHand">
          <option v-for="(n, i) in names" :key="i" :value="i">{{ n }}</option>
        </select>
      </label>
      <label v-if="(packSize ?? 0) > 1" class="flex items-center gap-1" title="Each new hand is dealt on another of the small library files, picked at random. A turn is solved when it is dealt. The result behind Practice changes to the spot being played.">Spots
        <select v-model="rotate" class="p-input" aria-label="Which spots to practice" :disabled="midHand">
          <option :value="false">this spot only</option>
          <option :value="true">all {{ packSize }} small library files, in turn</option>
        </select>
      </label>
      <label v-if="lockedName" class="flex items-center gap-1">Against
        <select v-model="foe" class="p-input max-w-[16rem]" aria-label="How the other player plays" :disabled="midHand">
          <option value="locked">{{ lockedName }}</option>
          <option value="base">balanced play</option>
        </select>
      </label>
      <label v-if="canStartHere" class="flex items-center gap-1">Start at
        <select v-model="fromHere" class="p-input" aria-label="Where each hand starts" :disabled="midHand">
          <option :value="false">the start of the spot</option>
          <option :value="true">the decision that was on screen</option>
        </select>
      </label>
      <label class="flex items-center gap-1" title="Leave empty to be dealt hands as often as the solve holds them. Type a hand to be dealt it every time, against a new hand for the other player and new cards.">My hand
        <input v-model.trim="fixedIn" class="p-input !font-normal w-20" placeholder="any" maxlength="4" aria-label="Always deal me this hand, like AhKd; empty for any hand" :disabled="midHand" @keyup.enter="setFixed" @blur="setFixed" />
        <button v-if="hand && hand.length === 4 && fixed !== hand" class="underline text-xs" :disabled="midHand" data-usehand @click="fixedIn = hand; setFixed()">use {{ hand }}</button>
        <button v-else-if="fixed" class="underline text-xs" :disabled="midHand" @click="fixedIn = ''; setFixed()">any hand</button>
      </label>
      <label class="flex items-center gap-1" title="Close decisions: only hands whose first decision has two plays within 3% of the pot of each other, the ones worth practising. Missed hands: a hand that cost something comes back every third hand until it is played without a costly play.">Deal
        <select v-model="dealKind" class="p-input" aria-label="Which hands to deal" :disabled="midHand">
          <option value="all">every hand</option>
          <option value="close">close decisions only</option>
        </select>
      </label>
      <label class="flex items-center gap-1" title="Shows a number from 1 to 100 at each decision, for choosing between plays the way a mixed strategy asks: say, bet when it is 30 or under."><input v-model="roll" type="checkbox" class="accent-felt" /> Roll</label>
      <label class="flex items-center gap-1">Stop
        <select v-model="stopOn" class="p-input" aria-label="When to stop and show the answer">
          <option value="wrong">only when a play costs something</option>
          <option value="always">after every decision</option>
          <option value="end">at the end of the hand</option>
        </select>
      </label>
      <label class="flex items-center gap-1">Clock
        <select v-model.number="clock" class="p-input" aria-label="Seconds for each decision">
          <option :value="0">off</option>
          <option :value="10">10 s</option>
          <option :value="20">20 s</option>
          <option :value="30">30 s</option>
        </select>
      </label>
      <span class="text-xs text-muted" :title="`The solve behind every grade is accurate to within ${accNow.toFixed(2)}% of the starting pot, which is ${cost(noise)}. A play that gives up less than that is never called a mistake, because the solve cannot tell the two apart.`">graded to within {{ cost(noise) }}</span>
      <button class="p-btn ml-auto" @click="$emit('close')">Back to the result</button>
    </div>

    <p v-if="basis" class="shrink-0 text-xs text-muted px-1" data-basis>{{ basis }}</p>
    <div class="flex-1 min-h-0 grid gap-2" :class="narrow ? 'grid-cols-1 overflow-y-auto' : 'grid-cols-[minmax(0,1fr)_20rem]'">
      <!-- the table and the decision -->
      <div class="min-h-0 overflow-y-auto rounded-xl border border-rule bg-surface p-3 flex flex-col gap-3">
        <div v-if="error" class="rounded-lg border border-danger px-3 py-2 text-sm" role="alert">{{ error }} <button class="underline font-bold" @click="deal">Deal another hand</button></div>
        <template v-if="cur">
          <div v-if="rotate && spotName" class="text-center text-xs text-muted" data-spot>{{ spotName }}</div>
          <div v-if="again" class="text-center text-xs font-bold text-felt" data-again>Back again: this hand cost something earlier</div>
          <!-- the other players -->
          <div class="flex items-center justify-center gap-6 flex-wrap">
            <div v-for="p in others" :key="p" class="flex items-center gap-2" :class="cur.folded[p] ? 'opacity-50' : ''">
              <div class="flex gap-1">
                <PlayingCard size="md" :card="shownCards(p).slice(0, 2)" />
                <PlayingCard size="md" :card="shownCards(p).slice(2)" />
              </div>
              <div class="seat"><b>{{ names[p] }}</b><span v-if="cur.folded[p]" class="text-muted">folded</span><span v-else class="tabular-nums">{{ fmt(Math.max(0, cur.stacks[p] - cur.bets[p])) }} behind</span><span v-if="streetIn(p) > 0" class="tabular-nums text-muted">{{ fmt(streetIn(p)) }} in this street</span></div>
            </div>
          </div>
          <!-- the middle -->
          <div class="felt">
            <div class="flex gap-1.5 justify-center">
              <PlayingCard v-for="i in 5" :key="i" size="lg" :card="cur.board[i - 1] ?? ''" :class="cur.board[i - 1] ? '' : 'opacity-20'" />
            </div>
            <div class="mt-2 text-center text-white font-bold tabular-nums">Pot {{ fmt(cur.pot) }}</div>
            <ol class="mt-1 text-center text-xs text-white/85 leading-snug min-h-[1rem]" aria-live="polite">
              <li v-for="(l, i) in log.slice(-4)" :key="log.length - i + l">{{ l }}</li>
            </ol>
          </div>
          <!-- you -->
          <div class="flex items-center justify-center gap-3">
            <div class="seat" :class="deciding ? 'ring-2 ring-felt border-felt' : ''"><b>{{ names[hero] }}<span v-if="!names[hero].startsWith('You')" class="font-normal text-muted"> you</span></b><span class="tabular-nums">{{ fmt(Math.max(0, cur.stacks[hero] - cur.bets[hero])) }} behind</span><span v-if="streetIn(hero) > 0" class="tabular-nums text-muted">{{ fmt(streetIn(hero)) }} in this street</span></div>
            <div class="flex gap-1">
              <PlayingCard size="lg" :card="hands?.[hero]?.slice(0, 2) ?? ''" />
              <PlayingCard size="lg" :card="hands?.[hero]?.slice(2) ?? ''" />
            </div>
          </div>

          <!-- the decision -->
          <div v-if="deciding && cur.price" class="flex flex-col items-center gap-1.5">
            <div v-if="clock" class="w-full max-w-md h-1.5 rounded bg-rule overflow-hidden" role="timer" :aria-label="`${Math.ceil(left)} seconds left`"><div class="h-full bg-felt" :style="{ width: `${Math.max(0, (left / clock) * 100)}%` }"></div></div>
            <div v-if="roll" class="text-sm tabular-nums" data-roll>Roll: <b>{{ rolled }}</b></div>
            <div class="flex flex-wrap justify-center gap-2">
              <button v-for="(a, i) in cur.price.actions" :key="i" class="act" :style="{ borderColor: colors[i] }" :disabled="busy" :data-act="i" @click="choose(i)">
                <span class="key">{{ i + 1 }}</span>
                <span class="font-bold">{{ curNames[i] }}</span>
                <span v-if="actNote(cur.price, i)" class="text-xs text-muted">{{ actNote(cur.price, i) }}</span>
              </button>
            </div>
          </div>

          <!-- the answer to the decision just made -->
          <div v-if="shown" class="answer" :class="`g-${shown.g.grade}`" role="status" data-answer>
            <div class="flex items-baseline gap-2 flex-wrap">
              <span class="badge" :class="`b-${shown.g.grade}`">{{ GRADE_WORD[shown.g.grade] }}</span>
              <span class="font-bold">{{ shown.timedOut ? "Out of time: " : "" }}{{ shown.names[shown.chosen] }}</span>
              <span class="text-sm">{{ shown.g.why }}</span>
            </div>
            <table class="mt-2 w-full text-sm tabular-nums">
              <thead><tr class="text-xs text-muted text-left"><th class="font-normal">Play</th><th class="font-normal">The solve, with this hand</th><th class="font-normal text-right">Gives up</th></tr></thead>
              <tbody>
                <tr v-for="(a, i) in shown.price.actions" :key="i" :class="i === shown.chosen ? 'font-bold' : ''">
                  <td class="pr-2 whitespace-nowrap"><span class="inline-block w-2.5 h-2.5 rounded-sm mr-1.5 align-middle" :style="{ background: shownColors[i] }"></span>{{ shown.names[i] }}<span v-if="i === shown.chosen" class="text-xs font-normal text-muted"> (yours)</span></td>
                  <td class="w-1/2"><div class="flex items-center gap-2"><div class="flex-1 h-2.5 rounded bg-rule overflow-hidden"><div class="h-full" :style="{ width: `${shown.price.freqs[i] * 100}%`, background: shownColors[i] }"></div></div><span class="w-10 text-right">{{ Math.round(shown.price.freqs[i] * 100) }}%</span></div></td>
                  <td class="text-right whitespace-nowrap">{{ i === shown.price.best ? "best" : cost(shown.price.evs[shown.price.best] - shown.price.evs[i]) }}</td>
                </tr>
              </tbody>
            </table>
            <!-- the same play against balanced play: what the adjustment is worth, or what it would cost elsewhere -->
            <div v-if="shown.base" class="mt-2 rounded-md border border-rule px-2.5 py-1.5 text-sm" data-balanced>
              <span class="text-xs text-muted">Against balanced play</span>
              <span class="badge ml-2" :class="`b-${shown.base.g.grade}`">{{ GRADE_WORD[shown.base.g.grade] }}</span>
              <span class="ml-2">{{ shown.base.text }}</span>
            </div>
            <p v-else-if="shown.baseNote" class="mt-2 text-xs text-muted" data-balanced>{{ shown.baseNote }}</p>
            <p v-if="shown.price.hand_weight <= 0" class="mt-1 text-xs text-muted">The solve would not be here with this hand: it plays it another way earlier. The numbers are still what each play is worth from here.</p>
            <div class="mt-2 flex flex-wrap gap-2">
              <button v-if="paused" class="p-btn p-go" data-continue @click="resume">{{ over ? "Next hand" : "Carry on" }} <span class="key">Enter</span></button>
              <button v-if="canShow" class="p-btn" @click="$emit('show', shown.history)">Open this decision in the result</button>
            </div>
          </div>

          <!-- the end of the hand -->
          <div v-if="over" class="rounded-lg border border-rule px-3 py-2 text-sm" data-over>
            <b>{{ endText }}</b>
            <span v-if="cur.note" class="block text-muted">{{ cur.note }}</span>
            <span class="block">This hand: {{ handLoss > 0 ? `gave up ${cost(handLoss)}` : "nothing given up" }} over {{ handRows.length }} decision{{ handRows.length === 1 ? "" : "s" }}.</span>
            <ul v-if="stopOn === 'end' && handRows.length" class="mt-1 space-y-0.5">
              <li v-for="(r, i) in handRows" :key="i"><span class="badge" :class="`b-${r.g.grade}`">{{ GRADE_WORD[r.g.grade] }}</span> {{ r.street }}: {{ r.names[r.chosen] }}. {{ r.g.why }} <button v-if="canShow" class="underline" @click="$emit('show', r.history)">Open</button></li>
            </ul>
            <div v-if="!paused || !shown" class="mt-2"><button class="p-btn p-go" data-next @click="deal">Next hand <span class="key">Enter</span></button></div>
          </div>
        </template>
        <div v-else-if="!error" class="text-sm text-muted" role="status">{{ waiting || "Dealing…" }}</div>
        <div v-if="cur && waiting" class="text-sm text-muted" role="status">{{ waiting }}</div>
      </div>

      <!-- the session -->
      <aside class="min-h-0 overflow-y-auto rounded-xl border border-rule bg-surface p-3 text-sm" data-session>
        <h3 class="font-bold">This session</h3>
        <div class="mt-1 grid grid-cols-2 gap-x-3 gap-y-0.5 tabular-nums">
          <span>Hands</span><span class="text-right font-bold">{{ tally.hands }}</span>
          <span>Decisions</span><span class="text-right font-bold">{{ tally.decisions }}</span>
          <span>Right</span><span class="text-right font-bold">{{ tally.decisions ? Math.round(((tally.counts.best + tally.counts.good) / tally.decisions) * 100) + "%" : "–" }}</span>
          <span title="Everything the plays graded Slip, Mistake or Blunder gave up, divided by all decisions">Given up a decision</span><span class="text-right font-bold">{{ tally.decisions ? cost(tally.loss / tally.decisions) : "–" }}</span>
          <span v-if="adjust.spots" title="Decisions where the best play against this opponent is one that balanced play makes under 5% of the time with the hand, and how many of them you found">Adjustments found</span><span v-if="adjust.spots" class="text-right font-bold" data-adjust>{{ adjust.found }} of {{ adjust.spots }}</span>
          <span v-if="missed.length" title="Hands that cost something. Every third hand dealt is one of these, until it is played without a costly play.">Waiting to come back</span><span v-if="missed.length" class="text-right font-bold" data-due>{{ missed.length }}</span>
          <span v-if="tally.timeouts">Out of time</span><span v-if="tally.timeouts" class="text-right font-bold">{{ tally.timeouts }}</span>
        </div>
        <div class="mt-2 space-y-1">
          <div v-for="g in GRADES" :key="g" class="flex items-center gap-2">
            <span class="badge w-16 text-center" :class="`b-${g}`">{{ GRADE_WORD[g] }}</span>
            <div class="flex-1 h-2.5 rounded bg-rule overflow-hidden"><div class="h-full" :class="`f-${g}`" :style="{ width: `${tally.decisions ? (tally.counts[g] / tally.decisions) * 100 : 0}%` }"></div></div>
            <span class="w-6 text-right tabular-nums">{{ tally.counts[g] }}</span>
          </div>
        </div>
        <table v-if="Object.keys(tally.byStreet).length" class="mt-3 w-full tabular-nums">
          <thead><tr class="text-xs text-muted text-left"><th class="font-normal">Street</th><th class="font-normal text-right">Decisions</th><th class="font-normal text-right">Wrong</th><th class="font-normal text-right">Given up</th></tr></thead>
          <tbody><tr v-for="s in ['flop', 'turn', 'river'].filter((x) => tally.byStreet[x])" :key="s"><td class="capitalize">{{ s }}</td><td class="text-right">{{ tally.byStreet[s].n }}</td><td class="text-right">{{ tally.byStreet[s].wrong }}</td><td class="text-right">{{ cost(tally.byStreet[s].loss) }}</td></tr></tbody>
        </table>
        <template v-if="worst.length">
          <h3 class="mt-3 font-bold">Most costly plays</h3>
          <ul class="mt-1 space-y-1">
            <li v-for="(w, i) in worst" :key="i" class="leading-snug">
              <span class="badge" :class="`b-${w.g.grade}`">{{ GRADE_WORD[w.g.grade] }}</span>
              {{ w.hand }} on {{ w.board }}: {{ w.names[w.chosen] }}, {{ cost(w.g.loss) }}
              <button v-if="canShow" class="underline" @click="$emit('show', w.history)">Open</button>
            </li>
          </ul>
        </template>
        <p class="mt-3 text-xs text-muted">Keys: 1 to 9 pick a play, Enter carries on, Esc goes back to the result. {{ names.length > 2 ? "The other players play" : "The other player plays" }} exactly as the {{ foe === "locked" ? "solve with the locks" : "solve" }} does with the {{ names.length > 2 ? "hands they hold" : "hand it holds" }}.</p>
        <button v-if="tally.decisions" class="mt-2 underline text-xs" @click="reset">Start the count again</button>
      </aside>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import PlayingCard from "./PlayingCard.vue";
import type * as Api from "../../guided/api";
import type { PEngine, PStep } from "../../guided/practice";
import { actionColors } from "../../guided/coach";
import { addTo, grade, newTally, GRADES, GRADE_WORD, MIXED, type Graded } from "../../guided/practice";

const props = defineProps<{
  /** how hands are dealt and priced: two players or three */
  engine: PEngine;
  /** whether a decision can be opened in the result from here */
  canShow?: boolean;
  /** opened from one decision of a reviewed hand: start there, with that hand */
  initHere?: boolean;
  initHand?: string;
  /** a line shown under the bar (what the grades are measured in, when that is not chips) */
  basis?: string;
  /** how a cost is written, when not in big blinds */
  costFmt?: (chips: number) => string;
  which: "base" | "locked";
  /** what the locked solve on this result is called ("" when there is none) */
  lockedName: string;
  lockedAccuracyPct: number;
  /** the line of the decision that was on screen */
  start: number[];
  /** whether that line ends at a decision a hand can start from */
  canStartHere: boolean;
  names: string[];
  heroDefault: number;
  fmt: (chips: number) => string;
  chipsPerBb: number;
  startPot: number;
  accuracyPct: number;
  narrow?: boolean;
  active?: boolean;
  /** how many library spots can be played in turn (0 or 1: none), how to open the next one, and what the one on screen is called */
  packSize?: number;
  nextSpot?: () => Promise<void>;
  spotName?: string;
  /** names the spot, so the count is still there the next time Practice is opened on it */
  sessionKey?: string;
  /** a hand to start with as "My hand" (the hand tracked or reviewed on the result) */
  hand?: string;
}>();
const emit = defineEmits<{ (e: "close"): void; (e: "show", history: number[]): void }>();

const hero = ref(props.heroDefault);
/** which solve the other player plays from, and the grades are made against */
const foe = ref<"base" | "locked">(props.lockedName ? props.which : "base");
const adjust = ref({ spots: 0, found: 0 });
/** which hands are dealt, and the dice for mixed plays */
const dealKind = ref<"all" | "close">("all");
const roll = ref(false);
const rolled = ref(1);
/** hands that cost something, waiting to be dealt again; and whether the hand on the table is one of them */
const missed = ref<{ hero: number; hand: string }[]>([]);
const again = ref(false);
let dealt = 0;
/** each new hand on another library spot */
const rotate = ref(false);
/** the hand dealt every time; empty: hands come as the solve holds them */
const fixed = ref(props.initHand && props.initHand.length === 4 ? props.initHand : "");
const fixedIn = ref(fixed.value);
function setFixed() {
  const h = fixedIn.value.length === 4 ? fixedIn.value[0].toUpperCase() + fixedIn.value[1].toLowerCase() + fixedIn.value[2].toUpperCase() + fixedIn.value[3].toLowerCase() : "";
  if (fixedIn.value && !h) return;
  if (h !== fixed.value) { fixed.value = h; if (!midHand.value) void deal(); }
}
const fromHere = ref(!!props.initHere && props.canStartHere);
const stopOn = ref<"wrong" | "always" | "end">("wrong");
const clock = ref(0);
try {
  const s = JSON.parse(localStorage.getItem("pontiac-practice") || "{}");
  if (s.stopOn === "wrong" || s.stopOn === "always" || s.stopOn === "end") stopOn.value = s.stopOn;
  if ([0, 10, 20, 30].includes(s.clock)) clock.value = s.clock;
} catch { /* defaults */ }
watch([stopOn, clock], () => { try { localStorage.setItem("pontiac-practice", JSON.stringify({ stopOn: stopOn.value, clock: clock.value })); } catch { /* not remembered */ } });

/** the most the solve can be off by, in chips; never under a hundredth of a big blind */
const accNow = computed(() => (foe.value === "locked" ? props.lockedAccuracyPct : props.accuracyPct));
const noise = computed(() => Math.max((accNow.value / 100) * props.startPot, props.chipsPerBb / 100));
const baseNoise = computed(() => Math.max((props.accuracyPct / 100) * props.startPot, props.chipsPerBb / 100));
const cost = (chips: number) => {
  if (props.costFmt) return props.costFmt(chips);
  const bb = chips / props.chipsPerBb;
  return `${bb < 0.995 ? bb.toFixed(2) : bb.toFixed(1)} bb`;
};

interface Row { base?: { g: Graded; text: string }; baseNote?: string; names: string[]; g: Graded; price: Api.DrillPrice; chosen: number; history: number[]; street: string; hand: string; board: string; timedOut: boolean }
const hands = ref<string[] | null>(null);
const cur = ref<PStep | null>(null);
const others = computed(() => props.names.map((_n, i) => i).filter((i) => i !== hero.value));
const seed = ref(0);
const busy = ref(false);
const waiting = ref("");
const error = ref("");
const log = ref<string[]>([]);
const shown = ref<Row | null>(null);
const paused = ref(false);
const handRows = ref<Row[]>([]);
const all = ref<Row[]>([]);
const tally = ref(newTally());
/** chips each player had in when the street on screen began */
const streetBase = ref<number[]>([0, 0, 0]);

const over = computed(() => !!cur.value?.over);
const deciding = computed(() => !!cur.value?.price && !over.value && !paused.value && !busy.value);
const midHand = computed(() => !!cur.value && !over.value && handRows.value.length > 0);
const colors = computed(() => actionColors(cur.value?.price?.actions ?? []));
const shownColors = computed(() => actionColors(shown.value?.price.actions ?? []));
const shownCards = (p: number) => (over.value && cur.value?.over !== "unsolved" ? hands.value?.[p] ?? "" : "");
const handLoss = computed(() => handRows.value.reduce((s, r) => s + (r.g.grade === "best" || r.g.grade === "good" ? 0 : r.g.loss), 0));
const worst = computed(() => all.value.filter((r) => r.g.grade !== "best" && r.g.grade !== "good").sort((a, b) => b.g.loss - a.g.loss).slice(0, 6));
const streetIn = (p: number) => Math.max(0, (cur.value?.bets[p] ?? 0) - (cur.value?.street_base ?? streetBase.value[p] ?? 0));
const endText = computed(() => {
  const c = cur.value; if (!c?.over) return "";
  const two = props.names.length === 2;
  if (c.over === "fold_hero") return two ? `You fold. ${props.names[1 - hero.value]} takes the pot.` : "You fold.";
  if (c.over === "fold_others") return two ? `${props.names[1 - hero.value]} folds. You take the pot of ${props.fmt(c.pot)}.` : `Everyone else folds. You take the pot of ${props.fmt(c.pot)}.`;
  if (c.over === "showdown") {
    const me = c.winners.includes(hero.value);
    if (me && c.winners.length === 1) return two ? `Showdown: you win the pot of ${props.fmt(c.pot)}.` : "Showdown: you have the best hand.";
    if (me) return "Showdown: the pot is split.";
    return two ? `Showdown: ${props.names[c.winners[0]]} wins the pot of ${props.fmt(c.pot)}.` : `Showdown: ${c.winners.map((w) => props.names[w]).join(" and ")} ${c.winners.length > 1 ? "have" : "has"} the best hand.`;
  }
  return "The hand stops here.";
});

const curNames = computed(() => {
  const c = cur.value; const p = c?.price; if (!c || !p) return [];
  const owed = Math.max(...c.bets) - c.bets[hero.value];
  return p.actions.map((label, i) => {
    if (label === "Call") return owed > 0 ? `Call ${props.fmt(owed)}` : "Call";
    return p.amounts[i] ? `${label.replace(/\s*-?\d+(\.\d+)?$/, "")} ${props.fmt(p.amounts[i])}` : label;
  });
});
/** a bet as a share of the pot */
function actNote(p: Api.DrillPrice, i: number): string {
  const c = cur.value; if (!c || !p.amounts[i] || !p.actions[i].startsWith("Bet")) return "";
  return c.pot > 0 ? `${Math.round((p.amounts[i] / c.pot) * 100)}% of the pot` : "";
}

function note(step: PStep) {
  let seen = step.board.length - step.events.filter((e) => e.kind === "card").length;
  for (const e of step.events) {
    if (e.kind === "card") {
      log.value.push(`${seen <= 3 ? "Turn" : "River"}: ${e.card}`); seen += 1;
      // the player has not acted since the card came, so what the player has in is what both had in when the street began
      streetBase.value = [step.bets[hero.value], step.bets[hero.value], step.bets[hero.value]];
    }
    else {
      const name = props.names[e.who];
      const word = e.label.replace(/\s*-?\d+(\.\d+)?$/, "");
      log.value.push(e.amount ? `${name}: ${word.toLowerCase()} ${props.fmt(e.amount)}` : `${name} ${word.toLowerCase()}s`);
    }
  }
}

async function advance(history: number[]) {
  const d = hands.value; if (!d) return;
  for (let tries = 0; tries < 4; tries++) {
    const s = await props.engine.step(foe.value, history, hero.value, d, seed.value);
    if (s.need_turn) {
      // a library file: the turn that was dealt is solved here, then the same step is asked for again
      note(s);
      waiting.value = "Solving this turn card…";
      await props.engine.solveTurn?.(s.need_turn);
      waiting.value = "";
      history = s.history;
      continue;
    }
    note(s);
    // a hand that starts part-way down a line: what both had in before the bet being faced
    if (startMid) { startMid = false; if (!s.events.some((e) => e.kind === "card")) { const m = Math.min(...s.bets); streetBase.value = [m, m, m]; } }
    cur.value = s;
    if (s.over) {
      tally.value.hands += 1; stopClock(); keep();
      // a hand that cost something waits to come back; one played clean on its return is done with
      const mine = hands.value?.[hero.value];
      if (mine && s.over !== "unsolved") {
        const at = missed.value.findIndex((m) => m.hero === hero.value && m.hand === mine);
        if (handLoss.value > 0) { if (at < 0) missed.value.push({ hero: hero.value, hand: mine }); }
        else if (at >= 0 && again.value) missed.value.splice(at, 1);
      }
    } else { rolled.value = 1 + Math.floor(Math.random() * 100); startClock(); }
    return;
  }
  throw new Error("The turn could not be solved.");
}

async function deal() {
  if (busy.value) return;
  busy.value = true; error.value = ""; shown.value = null; paused.value = false; handRows.value = []; log.value = []; cur.value = null; stopClock();
  try {
    seed.value = Math.floor(Math.random() * 9007199254740000);
    if (rotate.value && props.nextSpot) { waiting.value = "Opening the next spot…"; await props.nextSpot(); waiting.value = ""; }
    const start = !rotate.value && fromHere.value && props.canStartHere ? props.start : [];
    dealt += 1;
    // every third hand is one that cost something earlier, until it is played clean
    const back = !fixed.value && !rotate.value && dealt % 3 === 0 ? missed.value.find((m) => m.hero === hero.value) : undefined;
    again.value = !!back;
    for (let tries = 0; ; tries++) {
      if (tries) seed.value = Math.floor(Math.random() * 9007199254740000);
      hands.value = await props.engine.deal(foe.value, start, hero.value, seed.value, back ? back.hand : fixed.value);
      streetBase.value = [0, 0, 0]; startMid = start.length > 0; log.value = []; cur.value = null;
      await advance(start);
      if (dealKind.value !== "close" || back || fixed.value || tries >= 60) break;
      // a close decision: the two best plays within 3% of the pot of each other (and never closer than the solve can tell)
      const p = (cur.value as PStep | null)?.price; const pot = (cur.value as PStep | null)?.pot ?? 0;
      if (p && p.evs.length > 1) { const v = [...p.evs].sort((x, y) => y - x); if (v[0] - v[1] <= Math.max(0.03 * pot, noise.value)) break; }
      if ((cur.value as PStep | null)?.over) tally.value.hands -= 1;
    }
  } catch (e) { error.value = String((e as Error).message ?? e).replace(/^Error: /, ""); waiting.value = ""; }
  busy.value = false;
}

async function choose(i: number, timedOut = false) {
  const c = cur.value; const d = hands.value?.[hero.value];
  if (!c?.price || !d || busy.value || paused.value || over.value) return;
  stopClock();
  const g = grade(c.price, i, c.pot, noise.value, cost, !props.basis);
  const row: Row = { names: curNames.value, g, price: c.price, chosen: i, history: [...c.history], street: c.street, hand: d, board: c.board.join(" "), timedOut };
  if (foe.value === "locked") {
    // the same decision priced in the balanced solve: is this a play balanced poker makes, and what is the adjustment worth
    try {
      const bp = await props.engine.price("base", c.history, d);
      if (bp.reach < 0.001 || bp.actions.length !== c.price.actions.length) row.baseNote = "Balanced play never comes to this decision, so there is no balanced grade here.";
      else {
        const bg = grade(bp, i, c.pot, baseNoise.value, cost, !props.basis);
        const right = g.grade === "best" || g.grade === "good"; const bright = bg.grade === "best" || bg.grade === "good";
        const here = c.price; const gain = here.evs[i] - here.evs[bp.best];
        let text = "";
        if (right && !bright) text = `It would give up ${cost(bg.loss)} there. Against this opponent it is right${gain > noise.value ? `, and worth ${cost(gain)} more than the balanced play (${curNames.value[bp.best]})` : ""}.`;
        else if (right && bright) text = "The same play is right against both.";
        else if (!right && bright) text = `It is right there, but this opponent's play makes ${curNames.value[here.best]} better here.`;
        else text = `It gives up ${cost(bg.loss)} there too.`;
        row.base = { g: bg, text };
        if ((bp.freqs[here.best] ?? 0) < MIXED) { adjust.value.spots += 1; if (right) adjust.value.found += 1; }
      }
    } catch { row.baseNote = "The balanced grade could not be worked out for this decision."; }
  }
  handRows.value.push(row); all.value.push(row); addTo(tally.value, g, c.street);
  if (timedOut) tally.value.timeouts += 1;
  const word = c.price.actions[i].replace(/\s*-?\d+(\.\d+)?$/, "");
  log.value.push(c.price.amounts[i] ? `You: ${word.toLowerCase()} ${props.fmt(c.price.amounts[i])}` : `You ${word.toLowerCase()}`);
  const wrong = g.grade !== "best" && g.grade !== "good";
  const stop = stopOn.value === "always" || (stopOn.value === "wrong" && wrong);
  shown.value = stopOn.value === "end" ? null : row;
  busy.value = true;
  try {
    const next = [...c.history, i];
    if (stop) { paused.value = true; pending = next; }
    else await advance(next);
  } catch (e) { error.value = String((e as Error).message ?? e).replace(/^Error: /, ""); }
  busy.value = false;
}
let pending: number[] | null = null;
let startMid = false;
async function resume() {
  if (!paused.value) return;
  if (over.value) { paused.value = false; return deal(); }
  const next = pending; pending = null; paused.value = false;
  if (!next) return;
  busy.value = true; shown.value = null;
  try { await advance(next); } catch (e) { error.value = String((e as Error).message ?? e).replace(/^Error: /, ""); }
  busy.value = false;
}
// the count is kept for the spot: closing Practice, or the app, does not lose it
const storeAt = () => (rotate.value ? "pontiac-practice-count:library-pack" : props.sessionKey ? `pontiac-practice-count:${props.sessionKey}` : "");
function keep() {
  if (!storeAt()) return;
  try { localStorage.setItem(storeAt(), JSON.stringify({ tally: tally.value, adjust: adjust.value, worst: worst.value })); } catch { /* not kept */ }
}
function bringBack() {
  if (!storeAt()) return;
  try {
    const s = JSON.parse(localStorage.getItem(storeAt()) || "null");
    if (s?.tally?.counts && typeof s.tally.decisions === "number") { tally.value = { ...newTally(), ...s.tally }; adjust.value = s.adjust ?? { spots: 0, found: 0 }; all.value = Array.isArray(s.worst) ? s.worst : []; }
  } catch { /* start from nothing */ }
}
function reset() { tally.value = newTally(); all.value = []; adjust.value = { spots: 0, found: 0 }; keep(); }

// ---- the clock
const left = ref(0);
let timer: number | undefined;
function stopClock() { if (timer !== undefined) { window.clearInterval(timer); timer = undefined; } }
function startClock() {
  stopClock();
  if (!clock.value || !cur.value?.price) return;
  left.value = clock.value;
  timer = window.setInterval(() => {
    left.value -= 0.1;
    if (left.value <= 0) {
      stopClock();
      const p = cur.value?.price; if (!p) return;
      // out of time: check when that is free, fold when it is not
      const i = p.actions.indexOf("Check") >= 0 ? p.actions.indexOf("Check") : Math.max(0, p.actions.indexOf("Fold"));
      void choose(i, true);
    }
  }, 100);
}
watch(clock, () => { if (deciding.value) startClock(); });
watch(rotate, () => { tally.value = newTally(); all.value = []; adjust.value = { spots: 0, found: 0 }; bringBack(); if (!midHand.value) void deal(); });
watch(() => props.lockedName, (n) => { if (!n) foe.value = "base"; });
watch(dealKind, () => { if (!midHand.value) void deal(); });
watch([hero, fromHere, foe], () => { if (!midHand.value) void deal(); });

/** after a choice in the bar, the keys go back to the table (a text box keeps them until Enter) */
function letGo(ev: Event) { const t = ev.target as HTMLElement | null; if (t && (t.tagName === "SELECT" || (t as HTMLInputElement).type === "checkbox")) t.blur(); }
function onKey(ev: KeyboardEvent) {
  if (props.active === false || ev.ctrlKey || ev.metaKey || ev.altKey) return;
  if (ev.key === "Escape") { ev.preventDefault(); emit("close"); return; }
  const t = ev.target as HTMLElement | null;
  if (t && (t.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName))) return;
  if (ev.key === "Enter" || ev.key === " ") {
    ev.preventDefault();
    if (paused.value) void resume(); else if (over.value || error.value) void deal();
    return;
  }
  const n = Number(ev.key);
  if (n >= 1 && n <= 9 && deciding.value && cur.value?.price && n <= cur.value.price.actions.length) { ev.preventDefault(); void choose(n - 1); }
}
onMounted(() => { bringBack(); window.addEventListener("keydown", onKey); void deal(); });
onBeforeUnmount(() => { window.removeEventListener("keydown", onKey); stopClock(); });
</script>

<style scoped>
.p-input { @apply rounded-md border border-rule bg-surface px-1.5 py-0.5 text-sm font-bold disabled:opacity-50; }
.p-btn { @apply px-3 py-1 rounded-md border border-rule bg-surface text-sm font-bold hover:border-felt disabled:opacity-40; }
.p-go { @apply bg-felt text-white border-felt; }
.seat { @apply rounded-xl border border-rule px-3 py-1.5 bg-surface flex flex-col text-sm leading-tight min-w-[9.5rem] text-center; }
.felt { @apply mx-auto w-full max-w-2xl rounded-[3rem] border-[6px] border-[#3a2a1c] px-4 py-4 bg-[radial-gradient(ellipse_at_center,#2f7a56_0%,#1f5a3e_70%,#174631_100%)]; }
.act { @apply flex flex-col items-center min-w-[7.5rem] rounded-xl border-2 bg-surface px-4 py-2 hover:bg-paper disabled:opacity-50; }
.key { @apply inline-block text-[10px] leading-none font-bold text-muted border border-rule rounded px-1 py-0.5; }
.p-go .key { @apply text-white border-white/60; }
.answer { @apply rounded-lg border-2 px-3 py-2; }
.badge { @apply inline-block rounded px-1.5 py-0.5 text-xs font-bold text-white; }
.b-best, .f-best { background: #1b7f4f; }
.b-good, .f-good { background: #4f9f7a; }
.b-slip, .f-slip { background: #b7791f; }
.b-mistake, .f-mistake { background: #c2410c; }
.b-blunder, .f-blunder { background: #991b1b; }
.g-best, .g-good { border-color: #1b7f4f; }
.g-slip { border-color: #b7791f; }
.g-mistake { border-color: #c2410c; }
.g-blunder { border-color: #991b1b; }
</style>
