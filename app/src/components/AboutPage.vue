<template>
  <div class="h-full overflow-hidden bg-paper text-ink font-body">
    <div class="max-w-[1180px] h-full mx-auto px-6 pt-4 pb-3 grid gap-6 grid-cols-[230px_minmax(0,1fr)]">
      <nav class="h-full overflow-y-auto pr-1" aria-label="Guide sections">
        <div class="font-display font-extrabold text-lg">Guide</div>
        <ul class="mt-2 space-y-0.5 text-sm">
          <li v-for="s in SECTIONS" :key="s.id">
            <button class="w-full text-left px-2.5 py-1.5 rounded-lg hover:bg-surface" :class="at === s.id ? 'bg-surface border border-rule font-bold' : 'border border-transparent'" @click="go(s.id)">{{ s.title }}</button>
          </li>
        </ul>
        <div class="mt-5 text-xs text-muted leading-relaxed">
          <p>Pontiac Solver v0.15.0</p>
          <p>Free and open source under the AGPL-3.0-or-later licence.</p>
          <p class="mt-1"><a target="_blank" class="link" href="https://github.com/nyarkocaster/pontiac-solver">github.com/nyarkocaster/pontiac-solver</a></p>
          <p class="mt-2">Built on Desktop Postflop and postflop-solver, Copyright (C) 2022 Wataru Inariba.</p>
          <p class="mt-1"><a target="_blank" class="link" href="https://github.com/b-inary/desktop-postflop">github.com/b-inary/desktop-postflop</a></p>
        </div>
      </nav>

      <article ref="page" class="guide h-full overflow-y-auto pr-3 pb-10" @scroll="onScroll">
        <section id="what">
          <h1>What Pontiac Solver does</h1>
          <p>Pontiac works out how no-limit hold'em hands should be played after the flop, and how the answer changes against a player with a known habit. You describe a spot, it plays that spot against itself until neither player can gain by changing strategy, and then it shows the result hand by hand.</p>
          <p>Everything runs on this computer. Nothing is sent anywhere, and there is no account.</p>
          <ul>
            <li><b>Two players after the flop</b>: exact solves from the flop, the turn or the river, with every later card.</li>
            <li><b>Three players after the flop</b>: flop, turn and river spots, with a sample of later cards on the earlier streets.</li>
            <li><b>Before the flop</b>: heads-up push or fold, heads-up limps and raises at short stacks, and three-handed push or fold with prize money.</li>
          </ul>
        </section>

        <section id="first">
          <h1>Your first solve</h1>
          <ol>
            <li><b>The table.</b> On <i>Study a spot</i>, choose cash game or tournament, the number of players, and the usual stack.</li>
            <li><b>What each player did.</b> Mark your own seat, then set each seat's action before the flop: fold, call, raise and so on. Give opponents a player type if you know one.</li>
            <li><b>Who sees the flop.</b> Each remaining player gets a starting range. Change it with the Tighter and Wider buttons, by typing (“TT+, AJs+, KQo”), by loading a built-in range, or by clicking the small grid and painting hands in and out.</li>
            <li><b>The board.</b> Click the three flop cards. Turn and river cards are all solved, and you pick them while reading the result. Click a fourth or fifth card to start on the turn or the river instead: a much smaller solve, for which the ranges should be the ones that reach that street.</li>
            <li><b>Solve.</b> The box on the right shows the pot, the stacks, how much memory the solve needs and roughly how long it takes. Press <i>Solve this spot</i>. The result opens by itself.</li>
          </ol>
          <p>Shortcuts at the top of the page fill in common spots, and <i>Paste a hand history</i> fills everything in from a hand you played.</p>
          <p>The page opens the way you left it. <i>My spots</i> saves the setup on screen under a name and lists the spots you solved lately. <i>Save this range</i> under a player's range keeps that range by name for any seat.</p>
        </section>

        <section id="result">
          <h1>Reading the result</h1>
          <p>The line across the top is the hand so far. Click any step to go back to that decision and choose differently; click a card to deal a different one.</p>
          <ul>
            <li><b>The chart</b> colours each of the 169 starting hands by what it does at this decision. Split colours mean the hand mixes. The fill height shows how much of the hand is still in the range; a sliver means it rarely gets here. Switch the chart to show each hand's value or its chance of winning.</li>
            <li><b>The decision</b> lists the actions with how often the whole range takes each. Click an action to follow it.</li>
            <li><b>Overview</b> has your tracked hand, the hand you clicked in the chart suit by suit, coach notes in plain words, and play by hand strength.</li>
            <li><b>Range details</b> has the equity graph (who has the stronger range), play by type of hand (top pair, flush draw and so on) and blockers.</li>
            <li><b>Every hand</b> lists each exact hand with its frequencies, value and equity. Click a column to sort.</li>
          </ul>
          <p>Type your own cards under <i>Your hand</i> (like AhKd) to follow one hand through the line. At that hand's own decisions a roll from 1 to 100 picks one action in proportion to the frequencies, for playing a mix the way the solver does.</p>
          <p><i>Copy as range text</i> under the chart copies the hands a player holds here, or the hands taking one action, to paste into a range box.</p>
          <h2>Several results at once</h2>
          <p>Each solve, with two players or three, opens in its own tab above the result, up to six (three-player tabs are marked with a 3). A tab keeps its place in the hand, its locks and its tracked hand. The ◫ button on a tab puts it beside the result on screen, to compare two boards or two versions of a spot; click in either result to give it the keyboard. Results that are not on screen wait on disk and come back when you return to them. Closing a tab drops the solve, so save it to the library first if you want it later.</p>
          <h2>Solving further</h2>
          <p><i>Solve further</i>, beside the accuracy figure, carries a solve on to a tighter accuracy from where it stopped. This also works after <i>Stop early</i>, which keeps the answer so far.</p>
          <h2>Making it simpler to play</h2>
          <p>The <i>Simplify and notes</i> tab on a result has two tools. <i>Fewer sizes</i> finds the bets and raises the solve hardly uses and solves the spot again without them, in a new tab. <i>Less mixing</i> has each of your hands drop the actions it rarely takes and solves the other side again against it. The answer appears under the button: what it costs a hand and as a share of the pot, a plain verdict, and how many hands at the decision on screen play differently. Both tools take any percentage. A high one is a fair question ("what if this size is never used?"), and a note says when the number is past what counts as tidying up.</p>
          <p>Click any square in the chart and that hand opens beside it, suit by suit.</p>
          <h2>Words used on the result</h2>
          <dl>
            <dt>Accurate to within x% of the pot</dt><dd>The most either player could still gain by changing strategy. The usual setting, 0.5%, is enough for study; lower it under Extras in step 5 for a closer answer.</dd>
            <dt>Average result, or value</dt><dd>What a hand or a range wins from the pot on average, counting every way the hand can go from here.</dd>
            <dt>Wins at showdown (equity)</dt><dd>How often the hand wins if all the cards are dealt with no more betting.</dd>
          </dl>
        </section>

        <section id="exploit">
          <h1>Habits and node locks</h1>
          <p>A balanced strategy assumes the other player also plays well. Two tools show what to do when they do not.</p>
          <h2>Exploit a habit</h2>
          <p>In step 2 of <i>Study a spot</i> give an opponent a player type other than “Solid regular”, then pick that player under <i>Exploit a habit</i> in step 5. The spot is solved twice: balanced play first, then your best answer when that player follows the habit on every street. The result has a switch between the two, and can show what changed at each step.</p>
          <h2>Node locks</h2>
          <p>A node lock fixes what a player does at one exact decision. On the result, go to the decision, open <i>Change how … plays here</i>, set the percentages for every hand or for the one hand selected in the chart, and add the lock. Add as many as you like, then solve again.</p>
          <ul>
            <li>Each lock in the list has a tick box. Untick it to leave it out of the next solve without losing it.</li>
            <li><i>Change</i> goes back to the lock's decision with its numbers filled in.</li>
            <li>If the first solve used a habit, the habit has its own tick box, so you can see your locks with or without it.</li>
            <li>With no locks and no habit ticked, the normal solve comes back at once.</li>
            <li><i>Lock sets solved so far</i> keeps the value of each set you tried, side by side.</li>
          </ul>
          <p>Real players are less consistent than a lock. Trust the direction of a change more than its size.</p>
        </section>

        <section id="three">
          <h1>Three players</h1>
          <p>When three players see the flop, the three-player solver is chosen for you. If more than three would see it, pick the two opponents who matter most; the others' money stays in the pot.</p>
          <p>A three-player result has the same tabs, side-by-side view, <i>Solve further</i>, range copy, chart picture and <i>less mixing</i> as a two-player one. It does not list rarely used bet sizes; choose fewer sizes in Study a spot instead.</p>
          <p>Three-player games have no single correct answer the way two-player games do. The result is a strategy where no one player can gain much by changing alone, and the screen shows how much is left for each. On flops and turns the later cards are a sample unless you choose every card, which needs much more memory.</p>
        </section>

        <section id="preflop">
          <h1>Tools: before the flop, and equity</h1>
          <ul>
            <li><b>Heads-up, push or fold</b>: the all-in and calling ranges for short stacks, for any stack, blinds and ante. Click a hand to see how close its decision is.</li>
            <li><b>Heads-up, limps and raises</b>: full heads-up play before the flop at short stacks. A line can be sent to <i>Study a spot</i> with both ranges filled in.</li>
            <li><b>3-handed, with prize money</b>: push or fold with three players, valuing chips by what they are worth in prizes.</li>
          </ul>
          <p><b>Range against range</b>, on the same page, counts each side's chance to win for two ranges on a board of three to five cards, by kind of hand and hand by hand. Nothing is solved, so it answers at once.</p>
          <p>Ranges for other spots before the flop are starting points, not solved ranges. Replace them with your own where you have better ones.</p>
        </section>

        <section id="hands">
          <h1>Hands you played</h1>
          <p><i>Paste a hand history</i> on <i>Study a spot</i> reads one hand or a whole session from most poker sites. A single hand fills in the table, the action, the flop and your cards. After the solve, the result prices each of your decisions against the solver's play and shows how much each one gave up.</p>
          <p>A session is listed by how much you put in after the flop, so the hands that mattered come first, with statistics for each player in the session.</p>
        </section>

        <section id="library">
          <h1>The library and sharing</h1>
          <p><i>Save to library</i> on the result keeps a solve so it opens again without solving.</p>
          <ul>
            <li><b>Save whole</b> keeps every turn and river. The file is large.</li>
            <li><b>Save small, to share</b> keeps the flop only, in a file small enough to send to someone. When a turn card is picked, that turn is solved on the spot, usually in a few seconds.</li>
          </ul>
          <p>Add a file someone sent you with <i>Add a library file</i> on the Library page.</p>
        </section>

        <section id="memory">
          <h1>Memory and speed</h1>
          <p>A solve holds the whole hand in memory at once: every bet size, on every turn and river card. That is what decides whether a spot fits, and the estimate on <i>Study a spot</i> shows it before you start.</p>
          <ul>
                        <li>Each extra bet size or raise multiplies the size. One or two sizes a street is usually enough to learn from. <i>Pick the bet sizes for me</i> finds the two that matter on a board.</li>
            <li>Deeper stacks allow more raises, so they need more.</li>
            <li>If a solve is bigger than the free memory but smaller than what is installed, you can start it anyway. Windows moves other programs to disk to make room, which can make the solve many times slower. Closing other programs helps at once, even after the solve has started.</li>
            <li>A solve bigger than the installed memory cannot run. Use fewer bet sizes or fewer raises, or start on the turn: a turn spot is a small fraction of the size of its flop.</li>
          </ul>
          <p>Speed depends mostly on the number of processor cores. Stopping a solve early keeps the answer so far, with its accuracy shown, and <i>Solve further</i> on the result picks it up again.</p>
          <p><i>Queue</i>, beside the Solve button, lines spots up; they are then solved one after another and each is saved to the library.</p>
        </section>

        <section id="keys">
          <h1>Keyboard and display</h1>
          <dl>
            <dt>1 to 9</dt><dd>Take that action on the result.</dd>
            <dt>Up, Down, Enter</dt><dd>Move through the actions and take one.</dd>
            <dt>Left or Backspace</dt><dd>Back one step.</dd>
            <dt>Home</dt><dd>Back to the start of the hand.</dd>
          </dl>
          <p><b>Pro</b>, at the right of the top bar, hides the explanations on every page and packs the panels tighter. <b>Light</b> and <b>Dark</b> next to it switch the look.</p>
          <p>The <b>speaker</b> beside them sets the sound played when a solve of more than a few seconds finishes: a chime, an engine starting up, or nothing. Each click moves to the next and plays it once.</p>
          <p>While the solver is working, a thin line moves under the top bar. A solve in progress also shows there, on every page, with how far along it is; clicking it goes to the solve.</p>
        </section>

        <section id="headless">
          <h1>Scripts and AI assistants</h1>
          <p>The same solver runs without a screen, for scripts and for AI assistants. A spot goes in as a small text file and the answer comes out the same way. It can solve one spot, the same spot across many flops with a summary by board type, and answer questions about any decision in a saved solve.</p>
          <p>The instructions are in <span class="font-mono text-[0.9em]">docs/HEADLESS.md</span> on the project's GitHub page.</p>
        </section>
      </article>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref } from "vue";

const SECTIONS = [
  { id: "what", title: "What it does" }, { id: "first", title: "Your first solve" }, { id: "result", title: "Reading the result" },
  { id: "exploit", title: "Habits and node locks" }, { id: "three", title: "Three players" }, { id: "preflop", title: "Tools: preflop and equity" },
  { id: "hands", title: "Hands you played" }, { id: "library", title: "The library and sharing" }, { id: "memory", title: "Memory and speed" },
  { id: "keys", title: "Keyboard and display" }, { id: "headless", title: "Scripts and AI assistants" },
];
const at = ref("what");
const page = ref<HTMLElement | null>(null);
function go(id: string) {
  at.value = id;
  const el = page.value?.querySelector<HTMLElement>("#" + id);
  if (el && page.value) page.value.scrollTo({ top: el.offsetTop - page.value.offsetTop, behavior: "smooth" });
}
function onScroll() {
  const box = page.value; if (!box) return;
  let cur = SECTIONS[0].id;
  for (const s of SECTIONS) { const el = box.querySelector<HTMLElement>("#" + s.id); if (el && el.offsetTop - box.offsetTop <= box.scrollTop + 40) cur = s.id; }
  at.value = cur;
}
</script>

<style scoped>
.link { @apply text-felt underline; }
.guide section { @apply max-w-[78ch] pb-6 mb-6 border-b border-rule; }
.guide section:last-child { @apply border-b-0; }
.guide h1 { @apply font-display font-extrabold text-xl mb-2; }
.guide h2 { @apply font-bold text-base mt-4 mb-1; }
.guide p { @apply mt-2 leading-relaxed; }
.guide ul { @apply mt-2 space-y-1.5 list-disc pl-5 marker:text-felt; }
.guide ol { @apply mt-2 space-y-1.5 list-decimal pl-5 marker:font-bold; }
.guide dl { @apply mt-2 grid gap-x-4 gap-y-1.5; grid-template-columns: max-content minmax(0, 1fr); }
.guide dt { @apply font-bold; }
.guide dd { @apply text-muted; }
</style>
