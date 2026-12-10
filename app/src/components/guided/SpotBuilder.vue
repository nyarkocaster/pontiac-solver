<template>
  <div class="h-full overflow-hidden bg-paper text-ink font-body">
    <div class="max-w-[1560px] h-full mx-auto px-6 pt-4 pb-3 flex flex-col">
      <div class="shrink-0">
        <!-- the spot on this page and the spot being solved can differ: say which is which, one click between them -->
        <div v-if="elsewhere && !leaksRunning && !queueRunning" class="mb-2 rounded-lg border border-mine bg-mine-light px-3 py-1.5 text-sm flex items-center gap-3" role="status" data-elsewhere>
          <span><b>A different spot is being solved.</b> This page has been changed since the solve started; the solve goes on with the spot as it was.</span>
          <button class="btn-quiet !py-1 ml-auto shrink-0" @click="showSolving">Show the spot being solved</button>
        </div>
        <div v-else-if="draftAside" class="mb-2 rounded-lg border border-mine bg-mine-light px-3 py-1.5 text-sm flex items-center gap-3" role="status" data-draftaside>
          <span><b>{{ solving ? "This is the spot being solved." : "This is the spot that was solved." }}</b> The spot you were setting up has been kept.</span>
          <button class="btn-quiet !py-1 ml-auto shrink-0" @click="backToDraft">Back to the spot I was setting up</button>
          <button class="underline shrink-0" @click="draftAside = null">Drop it</button>
        </div>
        <div class="flex items-center justify-between gap-3">
          <h1 class="font-display font-extrabold text-2xl leading-tight tracking-tight whitespace-nowrap">Study a spot</h1>
        <div class="flex gap-1.5">
            <button v-for="q in quickStarts.filter((x) => (x.id !== 'bvb' && x.id !== 'squeeze') || table.size > 2)" :key="q.id" class="pill" :title="q.help" @click="applyQuick(q.id)">{{ q.label }}</button>
            <button v-if="user.queue.length" class="pill" :class="queueOpen ? 'pill-on' : ''" title="Spots lined up to be solved one after another" @click="queueOpen = !queueOpen">Queue ({{ waiting }} waiting)</button>
            <button class="pill" :class="mineOpen ? 'pill-on' : ''" title="Setups you saved, and the last spots you solved" @click="mineOpen = !mineOpen">My spots{{ user.setups.length + user.recent.length ? ` (${user.setups.length + user.recent.length})` : "" }}</button>
            <button class="pill" :class="hhOpen ? 'pill-on' : ''" title="Fill everything in from a hand you played" @click="hhOpen = !hhOpen">Paste a hand history</button>
          </div>
        </div>
        <p class="explain text-muted text-sm mt-0.5">Describe the table and what each player did before the flop. The solver that fits is picked for you: two players, three players, or the closest it can get.</p>
      </div>
      <div class="grid gap-5 mt-3 flex-1 min-h-0 grid-cols-[minmax(0,1fr)_350px]">
        <div ref="stepsCol" class="space-y-4 min-w-0 h-full overflow-y-auto pr-2 pb-2">
      <p v-if="fromPreflop && !headsUpFlow" class="rounded-lg border border-mine bg-mine-light px-3 py-2 text-sm">Loaded from the heads-up preflop solver: both ranges in step 3 are its ranges for this line. Pick a flop in step 4 and solve. <button class="underline font-bold" @click="fromPreflop = ''">Dismiss</button></p>
      <section v-if="queueOpen && user.queue.length" class="panel">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <h2 class="font-bold">Queue</h2>
          <div class="flex items-center gap-2">
            <button v-if="!queueRunning" class="btn-quiet" :disabled="!waiting || !!solving" @click="runQueue">Solve the {{ waiting }} waiting</button>
            <button v-else class="btn-quiet" @click="stopQueue">Stop the queue</button>
            <button class="text-xs underline text-muted" :disabled="queueRunning" @click="user.queue = user.queue.filter((q) => q.state === 'waiting')">Clear finished</button>
            <button class="text-xs underline text-danger" :disabled="queueRunning" @click="user.queue = []">Clear all</button>
          </div>
        </div>
        <p class="hint mt-1">Each spot is solved in turn and saved to the library under its name, so the queue can run while you are away. The page shows each spot while it is solved and comes back to the one you had when the queue ends.</p>
        <ol class="mt-2 space-y-1 max-h-56 overflow-y-auto pr-1">
          <li v-for="(q, i) in user.queue" :key="i" class="flex items-start gap-2 text-sm border-t border-rule pt-1">
            <span class="w-16 shrink-0 text-xs font-bold" :class="q.state === 'saved' ? 'text-accent' : q.state === 'failed' || q.state === 'skipped' ? 'text-danger' : 'text-muted'">{{ q.state === "solving" ? "Solving…" : q.state.charAt(0).toUpperCase() + q.state.slice(1) }}</span>
            <span class="flex-1 min-w-0"><span class="block truncate" :title="q.name">{{ q.name }}</span><span v-if="q.note" class="block text-xs text-muted">{{ q.note }}</span></span>
            <button v-if="q.state !== 'solving'" class="text-xs underline text-muted shrink-0" :disabled="queueRunning" @click="user.queue = user.queue.filter((_x, j) => j !== i)">Remove</button>
          </li>
        </ol>
      </section>
      <section v-if="mineOpen" class="panel">
        <div class="flex flex-wrap items-end justify-between gap-3">
          <h2 class="font-bold">My spots</h2>
          <form class="flex items-center gap-2" @submit.prevent="keepSetup">
            <input v-model="setupName" class="input w-72" placeholder="Name for the setup on screen" aria-label="Name for the setup on screen" />
            <button class="btn-quiet" :disabled="!setupName.trim()">Save this setup</button>
          </form>
        </div>
        <p class="hint mt-1">A saved setup keeps the table, every seat's action, the ranges as you changed them, the board and the extras. The page also opens the way you left it.</p>
        <div class="grid gap-4 mt-3 md:grid-cols-2">
          <div>
            <h3 class="text-sm font-bold">Saved</h3>
            <p v-if="!user.setups.length" class="text-sm text-muted mt-1">None yet.</p>
            <ul class="mt-1 space-y-1 max-h-56 overflow-y-auto pr-1">
              <li v-for="x in user.setups" :key="x.name" class="flex items-center gap-2 text-sm border-t border-rule pt-1">
                <button class="flex-1 min-w-0 text-left truncate font-bold hover:text-accent" :title="`Load “${x.name}”`" @click="useSetup(x)">{{ x.name }}</button>
                <button class="text-xs text-danger underline shrink-0" @click="removeSetup(x.name)">Delete</button>
              </li>
            </ul>
          </div>
          <div>
            <h3 class="text-sm font-bold">Solved lately</h3>
            <p v-if="!user.recent.length" class="text-sm text-muted mt-1">Spots you solve are listed here.</p>
            <ul class="mt-1 space-y-1 max-h-56 overflow-y-auto pr-1">
              <li v-for="x in user.recent" :key="x.at" class="flex items-center gap-2 text-sm border-t border-rule pt-1">
                <button class="flex-1 min-w-0 text-left truncate hover:text-accent" :title="`Load this spot: ${x.name}`" @click="useSetup(x)">{{ x.name }}</button>
                <span class="text-xs text-muted shrink-0">{{ new Date(x.at).toLocaleDateString() }}</span>
              </li>
            </ul>
          </div>
        </div>
      </section>
      <section v-if="hhOpen" class="panel">
        <h2 class="font-bold">Load a hand you played, or a whole session</h2>
        <p class="hint mt-1">Paste the hand's text as the site saved it. PokerStars, GGPoker, Winamax, 888poker, partypoker, Americas Cardroom, Ignition and Bovada, iPoker sites and PokerNow logs are read. The table, each player's preflop action, the stacks, the flop and your cards are filled in below for you to check. Paste or open a whole session and you get a list of the hands worth studying, biggest first.</p>
        <textarea v-model="hhText" rows="7" class="input w-full mt-2 font-mono text-xs" placeholder="Paste one hand, or a whole session, here" aria-label="Hand history text" @input="hhFile = ''; hhFileText = ''"></textarea>
        <div class="mt-2 flex items-center gap-3 flex-wrap">
          <button class="btn-quiet" :disabled="!hhSource.trim()" @click="loadPasted">Load</button>
          <label class="btn-quiet cursor-pointer">Open a file<input type="file" accept=".txt,.xml,.csv,.log,text/plain" class="hidden" @change="openFile" /></label>
          <span v-if="hhFile" class="text-sm">{{ hhFile }}</span>
          <span v-if="hhDone" class="text-sm font-bold text-accent">Loaded{{ hhSite ? ` (${hhSite} hand)` : "" }}. Check steps 1 to 4 below{{ heroHand ? `; your hand ${heroHand} will be tracked on the result` : "" }}.</span>
        </div>
        <p v-if="hhError" class="mt-2 text-sm font-bold text-danger">{{ hhError }}</p>
        <div v-if="asPlayer" class="mt-2 flex flex-wrap items-center gap-2 text-sm">
          <label for="as-player">This record shows several players' cards. Read it as the hands of</label>
          <select id="as-player" v-model="asPlayer" class="input !py-1 !w-auto" :disabled="leaksRunning" @change="loadPasted"><option v-for="p in shown" :key="p.name" :value="p.name">{{ p.name }} ({{ p.hands }} hands)</option></select>
        </div>
        <div v-if="session" class="mt-3">
          <p class="text-sm"><b>{{ session.total }} hands in this session.</b>
            {{ session.hands.length ? `${session.hands.length} can be studied` : "None can be studied" }}<template v-if="session.left.length">; left out: {{ session.left.map((l) => `${l.count} ${l.why}`).join(", ") }}</template>.
            <template v-if="session.hands.length"> Listed by how much you put in after the flop. Each one is solved when you study it, which takes minutes, so start with the big ones.</template></p>
          <div v-if="session.hands.length" class="mt-2 max-h-80 overflow-auto border border-rule rounded">
            <table class="w-full text-sm">
              <thead class="text-left text-muted sticky top-0 bg-surface"><tr><th class="px-2 py-1">Hand</th><th class="px-2">Your cards</th><th class="px-2">Seat</th><th class="px-2">Board</th><th class="px-2">Players</th><th class="px-2 text-right">You put in after the flop</th><th class="px-2"></th></tr></thead>
              <tbody>
                <tr v-for="h in session.hands.slice(0, sessionShown)" :key="h.no" class="border-t border-rule" :class="h.no === sessionAt ? 'bg-felt/10' : ''">
                  <td class="px-2 py-1 tabular-nums">#{{ h.no }}</td><td class="px-2 font-mono">{{ h.heroHand }}</td><td class="px-2">{{ h.hero }}</td><td class="px-2 font-mono">{{ h.board }}</td>
                  <td class="px-2">{{ h.players }}<span v-if="h.kind === 'study'" class="hint fact" title="With three players the spot can be solved, but the decision-by-decision review is for two players"> (no review)</span></td>
                  <td class="px-2 text-right tabular-nums">{{ h.heroPut }}bb</td>
                  <td class="px-2 text-right"><button class="btn-quiet !py-0.5" @click="studyFromSession(h)">{{ h.no === sessionAt ? "Loaded" : "Study" }}</button></td>
                </tr>
              </tbody>
            </table>
          </div>
          <button v-if="session.hands.length > sessionShown" class="btn-quiet mt-2" @click="sessionShown += 100">Show more ({{ session.hands.length - sessionShown }} left)</button>

          <!-- the leak finder: the session's hands solved one after another and every decision after the flop priced -->
          <div v-if="session.hands.length" class="mt-3 rounded-lg border border-rule px-3 py-2" aria-label="Leak finder">
            <h3 class="text-sm font-bold">Find the leaks in this session</h3>
            <p class="hint mt-1">Solves the hands one after another, biggest first, and prices every decision made after the flop against its solve: what the action taken gave up, added up by street and by kind of mistake. Each hand takes minutes, so choose how many; it can run overnight and be stopped at any time, and what is done is kept. Pots with two or three players at the flop are covered; bigger ones are not available yet.</p>
            <div class="flex flex-wrap items-center gap-2 mt-2 text-sm">
              <label for="leak-count">Review the</label>
              <input id="leak-count" v-model.number="leakCount" type="number" min="0" :max="session.hands.length" class="input !py-1 !px-2 !w-24" :disabled="leaksRunning" list="leak-counts" :title="`Any number up to ${session.hands.length}; 0 means all of them`" /><datalist id="leak-counts"><option value="5"></option><option value="10"></option><option value="25"></option><option value="50"></option><option value="100"></option></datalist>
              <span>biggest hands{{ leakCount ? "" : " (0: all " + session.hands.length + ")" }},</span>
              <label for="leak-size">leaving out solves over</label>
              <span class="inline-flex items-center gap-1"><input id="leak-size" v-model.number="leakMaxMb" type="number" min="0" step="250" class="input !py-1 !px-2 !w-28" :disabled="leaksRunning" list="leak-sizes" title="A solve's size is the best guide to how long it takes; the big ones are deep-stacked pots with wide ranges. Any number; 0 means no limit, and a solve bigger than the free memory still asks first." /> MB{{ leakMaxMb ? "" : " (0: no limit)" }}</span><datalist id="leak-sizes"><option value="250"></option><option value="1000"></option><option value="3000"></option><option value="8000"></option></datalist>
              <label class="flex items-center gap-1" title="One bet size on each street. Deep pots then fit in memory and each hand takes far less time; the price of a mistake moves a little."><input id="leak-simple" v-model="leakSimple" type="checkbox" class="rounded border-rule text-accent focus:ring-felt" :disabled="leaksRunning" /> one bet size a street</label>
              <button v-if="!leaksRunning" class="btn-quiet" :disabled="!!solving || queueRunning || leaksLeft === 0" @click="runLeaks">{{ leaks.length ? (leaksLeft ? `Go on (${leaksLeft} to do)` : "All done") : "Start" }}</button>
              <button v-else class="btn-quiet" @click="stopLeaks">Stop</button>
              <button v-if="leaks.length && !leaksRunning" class="text-xs underline text-muted" @click="clearLeaks">Clear the results</button>
            </div>
            <div v-if="leaksRunning" class="mt-2" role="status">
              <div class="flex justify-between text-sm font-bold"><span>Hand {{ leakAt }} of {{ leakGoal }}: {{ solving ? `solving, ${solving} players` : "getting ready" }}</span><span class="font-normal text-muted tabular-nums">{{ leakClock }}</span></div>
              <div class="h-2 bg-paper rounded mt-1.5 overflow-hidden"><div class="h-full bg-felt transition-all" :style="{ width: (leakGoal ? ((leakAt - 1) / leakGoal) * 100 : 0) + '%' }"></div></div>
              <p class="hint fact mt-1">{{ leakPace }}</p>
            </div>
            <template v-if="leakSum && leakSum.hands">
              <p class="text-sm mt-3">
                <b>{{ leakSum.hands }} hand{{ leakSum.hands === 1 ? "" : "s" }} reviewed, {{ leakSum.decisions }} decision{{ leakSum.decisions === 1 ? "" : "s" }}.</b>
                Given up in total: <b :class="leakSum.perHandBb >= 1 ? 'text-danger' : ''">{{ bb1(leakSum.totalBb) }}</b>, or {{ bb1(leakSum.perHandBb) }} a hand. {{ leakSum.mistakes }} real mistake{{ leakSum.mistakes === 1 ? "" : "s" }} (5% of the pot or more).
                <template v-if="leakSum.cutShort"> {{ leakSum.cutShort }} review{{ leakSum.cutShort === 1 ? "" : "s" }} ended before the hand did, usually at a bet the solve has no size for.</template>
              </p>
              <div class="grid gap-4 mt-2 md:grid-cols-2">
                <div>
                  <h4 class="text-xs font-bold text-muted uppercase tracking-wide">Where it goes</h4>
                  <table class="w-full text-sm mt-1 tabular-nums">
                    <thead class="text-left text-xs text-muted"><tr><th class="font-normal">Kind of mistake</th><th class="font-normal text-right">Times</th><th class="font-normal text-right">Gave up</th></tr></thead>
                    <tbody>
                      <tr v-for="k in leakSum.byKind.slice(0, 8)" :key="k.label" class="border-t border-rule"><td class="py-0.5 pr-2">{{ k.label }}</td><td class="text-right">{{ k.count }}</td><td class="text-right font-bold">{{ bb1(k.lossBb) }}</td></tr>
                      <tr v-if="!leakSum.byKind.length" class="border-t border-rule"><td colspan="3" class="py-0.5 text-muted">No decision gave up more than half a percent of the pot.</td></tr>
                    </tbody>
                  </table>
                </div>
                <div>
                  <h4 class="text-xs font-bold text-muted uppercase tracking-wide">By street</h4>
                  <table class="w-full text-sm mt-1 tabular-nums">
                    <thead class="text-left text-xs text-muted"><tr><th class="font-normal">Street</th><th class="font-normal text-right">Decisions</th><th class="font-normal text-right">Real mistakes</th><th class="font-normal text-right">Gave up</th></tr></thead>
                    <tbody><tr v-for="x in leakSum.byStreet" :key="x.street" class="border-t border-rule"><td class="py-0.5 capitalize">{{ x.street }}</td><td class="text-right">{{ x.decisions }}</td><td class="text-right">{{ x.mistakes }}</td><td class="text-right font-bold">{{ bb1(x.lossBb) }}</td></tr></tbody>
                  </table>
                </div>
              </div>
              <template v-if="leakSum.worst.length">
                <h4 class="text-xs font-bold text-muted uppercase tracking-wide mt-3">The costliest decisions</h4>
                <table class="w-full text-sm mt-1">
                  <tbody>
                    <tr v-for="(w, i) in leakSum.worst" :key="i" class="border-t border-rule">
                      <td class="py-0.5 pr-2 tabular-nums">#{{ w.no }}</td><td class="pr-2 font-mono">{{ w.cards }}</td><td class="pr-2 font-mono">{{ w.board }}</td>
                      <td class="pr-2"><span class="capitalize">{{ w.street }}</span>: {{ w.what }} <span class="text-muted">(pot {{ bb1(w.potBb) }})</span></td>
                      <td class="pr-2 text-right tabular-nums font-bold">{{ bb1(w.lossBb) }}</td>
                      <td class="text-right whitespace-nowrap">
                        <button v-if="w.players === 2 && w.street !== PRE_STREET" class="btn-quiet !py-0.5 mr-1" :disabled="leaksRunning || !!solving" data-leak-practice title="Solves this hand again and opens Practice at its costliest decision: the same cards, dealt again and again against new cards for the other player" @click="practiceLeak(w.no)">Practice</button>
                        <button class="btn-quiet !py-0.5" :disabled="leaksRunning" @click="studyLeak(w.no)">Study</button>
                      </td>
                    </tr>
                  </tbody>
                </table>
              </template>
            </template>
            <p v-else-if="leaks.length && !leaksRunning" class="text-sm mt-3 rounded-lg border border-mine bg-mine-light px-3 py-2" role="status">
              <b>None of the {{ leaks.length }} hand{{ leaks.length === 1 ? "" : "s" }} tried could be reviewed.</b>
              <template v-if="leaks.some((h) => /over the limit|free memory|more than this computer/.test(h.note))"> Most were left out for the size of their solve: raise the size limit, tick "one bet size a street", or try more hands, since smaller pots come later in the list.</template>
              The list below says why for each.
            </p>
            <details v-if="leaks.length" class="mt-2" :open="!leakSum?.hands && !leaksRunning">
              <summary class="cursor-pointer text-xs text-muted">Each hand ({{ leaks.length }})</summary>
              <ul class="mt-1 max-h-40 overflow-y-auto text-xs">
                <li v-for="h in leaks" :key="h.no" class="border-t border-rule py-0.5 flex gap-2"><span class="tabular-nums w-12">#{{ h.no }}</span><span class="font-mono w-12">{{ h.cards }}</span>
                  <span class="flex-1" :class="h.state === 'failed' ? 'text-danger' : ''">{{ h.state === "done" ? `${h.rows.length} decision${h.rows.length === 1 ? "" : "s"}, gave up ${bb1(h.rows.reduce((a, r) => a + r.lossBb, 0))}${h.stopped ? "; ended early: " + h.stopped : ""}${h.note ? ". " + h.note : ""}` : h.note }}</span>
                  <span class="text-muted tabular-nums">{{ h.secs }}s</span></li>
              </ul>
            </details>
            <p v-if="leakError" class="text-sm font-bold text-danger mt-1" role="alert">{{ leakError }}</p>
          </div>
          <details :key="hhSource.length" class="mt-3 rounded-lg border border-rule px-3 py-2" @toggle="($event.target as HTMLDetailsElement).open && loadStats()">
            <summary class="cursor-pointer text-sm font-bold">How each player played in this session (statistics)</summary>
            <div v-if="stats" class="mt-2">
              <p class="hint">Counted from the actions in all {{ stats.hands }} hands that could be read{{ stats.unread ? ` (${stats.unread} could not)` : "" }}, including hands that ended before the flop. Each figure shows how often it happened out of the times it could have. Figures from fewer than about 20 chances say little. Winnings are not counted.</p>
              <div class="overflow-x-auto mt-2 max-h-96">
                <table class="w-full text-xs tabular-nums whitespace-nowrap">
                  <thead><tr class="text-left text-muted align-bottom">
                    <th class="pr-3 py-1 font-bold">Player</th><th class="pr-3 py-1 font-bold text-right">Hands</th>
                    <th v-for="c in STAT_COLS" :key="c.key" class="pr-3 py-1 font-bold text-right" :title="c.tip">{{ c.name }}<div class="font-normal">{{ c.short }}</div></th>
                    <th class="py-1 font-bold text-right" title="Bets and raises after the flop for each call after the flop. Above 2 is aggressive, below 1 is passive.">Bets and raises<div class="font-normal">per call</div></th>
                  </tr></thead>
                  <tbody>
                    <tr v-for="pl in stats.players.slice(0, statsShown)" :key="pl.name" class="border-t border-rule" :class="pl.hero ? 'bg-felt/10 font-bold' : ''">
                      <td class="pr-3 py-1 max-w-[160px] truncate">{{ pl.name }}{{ pl.hero ? " (you)" : "" }}</td><td class="pr-3 py-1 text-right">{{ pl.hands }}</td>
                      <td v-for="c in STAT_COLS" :key="c.key" class="pr-3 py-1 text-right" :title="`${pl[c.key][0]} of ${pl[c.key][1]}`">{{ pl[c.key][1] ? Math.round((pl[c.key][0] / pl[c.key][1]) * 100) + "%" : "–" }} <span class="text-muted font-normal">{{ pl[c.key][0] }}/{{ pl[c.key][1] }}</span></td>
                      <td class="py-1 text-right" :title="`${pl.aggr} bets and raises, ${pl.calls} calls`">{{ pl.calls ? (pl.aggr / pl.calls).toFixed(1) : pl.aggr ? "no calls" : "–" }}</td>
                    </tr>
                  </tbody>
                </table>
              </div>
              <button v-if="stats.players.length > statsShown" class="btn-quiet mt-2" @click="statsShown += 50">Show more players ({{ stats.players.length - statsShown }} left)</button>
            </div>
          </details>
        </div>
        <ul v-if="hhNotes.length" class="mt-2 space-y-1 text-sm">
          <li v-for="(n, i) in hhNotes" :key="i" class="flex gap-2"><span class="text-accent font-bold">•</span><span>{{ n }}</span></li>
        </ul>
      </section>

          <!-- 1 table -->
          <section class="panel">
            <h2 class="step-title"><span class="step-num">1</span>The table</h2>
            <div class="flex flex-wrap items-end gap-x-6 gap-y-3 mt-3">
              <div>
                <div class="lbl">Game</div>
                <div class="flex gap-1.5">
                  <button class="pill" :class="table.game === 'cash' ? 'pill-on' : ''" @click="setGame('cash')">Cash game</button>
                  <button class="pill" :class="table.game === 'tourney' ? 'pill-on' : ''" @click="setGame('tourney')">Tournament</button>
                </div>
              </div>
              <div>
                <div class="lbl">Players at the table</div>
                <div class="flex flex-wrap gap-1.5">
                  <button v-for="s in TABLE_SIZES" :key="s.n" class="pill" :class="table.size === s.n ? 'pill-on' : ''" @click="setSize(s.n)">{{ s.label }}</button>
                </div>
              </div>
              <template v-if="table.game === 'cash'">
                <label class="field"><span>Blinds</span>
                  <select v-model="blindId" class="input w-32" @change="setBlinds">
                    <option v-for="b in BLINDS" :key="b.id" :value="b.id">{{ b.label }}</option>
                    <option value="custom">Other…</option>
                  </select>
                </label>
                <template v-if="blindId === 'custom'">
                  <label class="field"><span>Small blind ($)</span><input v-model.number="table.sb" type="number" min="0" step="any" class="input w-24" /></label>
                  <label class="field"><span>Big blind ($)</span><input v-model.number="table.bb" type="number" min="0" step="any" class="input w-24" /></label>
                </template>
              </template>
              <label v-else class="field"><span>Antes</span>
                <select v-model="table.ante" class="input w-56">
                  <option value="bb">Big-blind ante (1 bb)</option>
                  <option value="each">Each player (0.125 bb)</option>
                  <option value="none">None</option>
                </select>
              </label>
              <label class="field"><span>Usual stack ({{ unit }})</span><input v-model.number="table.startStack" type="number" min="1" step="any" class="input w-28" @change="setAllStacks" /></label>
              <div v-if="table.game === 'tourney'" class="flex flex-wrap gap-1.5 pb-0.5">
                <button v-for="n in [10, 15, 20, 25, 30, 40, 60, 100]" :key="n" class="pill !py-1" :class="table.startStack === n ? 'pill-on' : ''" @click="table.startStack = n; setAllStacks()">{{ n }} bb</button>
              </div>
              <div v-else class="text-sm text-muted pb-2">{{ Math.round(table.startStack / table.bb) }} big blinds deep</div>
            </div>
          </section>

          <!-- 2 preflop action -->
          <section class="panel">
            <div class="flex flex-wrap items-baseline justify-between gap-2">
              <h2 class="step-title"><span class="step-num">2</span>{{ headsUpFlow ? "Before the flop: follow the line" : "Before the flop, seat by seat" }}</h2>
              <span v-if="!headsUpFlow" class="text-sm text-muted">Seats are in the order they act. “This is me” is optional: it marks one seat as yours for hand review and labels.</span>
              <button v-if="table.size === 2" class="text-sm font-bold text-accent underline" @click="byHand = !byHand">{{ byHand ? "Follow the preflop line instead" : "Set the actions and ranges by hand instead" }}</button>
            </div>
            <!-- heads-up: the play before the flop is walked through action by action, and the line's ranges go on to the flop -->
            <div v-if="headsUpFlow" class="mt-3">
              <p v-if="fromPreflop" class="rounded-lg border border-felt bg-felt-light px-3 py-2 text-sm mb-3" role="status"><b>Line chosen: {{ plainLine(fromPreflop) }}.</b> Both ranges below are this line's ranges. Pick the flop in step 4 and solve; or click another line here.</p>
              <p v-else class="hint mb-3">No line chosen yet. Until one is, the ranges in step 3 are the usual raise and call.</p>
              <PreflopHU embedded :start-stack="Math.round(table.startStack / table.bb)" :start-ante="table.game === 'tourney' ? (table.ante === 'bb' ? 0.5 : table.ante === 'each' ? 0.125 : 0) : 0" :start-rake="table.game === 'cash' && adv.rakePct > 0" @flop="onPreflopLine" @chart-setup="useChartSetup" />
            </div>
            <div v-show="!headsUpFlow" class="grid gap-2.5 mt-3" style="grid-template-columns: repeat(auto-fill, minmax(178px, 1fr))">
              <div v-for="st in seats" :key="st.seat" class="seat" :class="[inHand(st.seat) ? 'seat-in' : 'seat-out', hero === st.seat ? 'seat-me' : '']">
                <div class="flex items-center justify-between gap-2">
                  <div class="min-w-0">
                    <div class="font-display font-extrabold leading-tight">{{ st.seat }}</div>
                    <div class="text-[11px] text-muted truncate">{{ SEAT_NAME[st.seat] }}</div>
                  </div>
                  <button class="me-btn" :class="hero === st.seat ? 'me-on' : ''" :aria-pressed="hero === st.seat" :title="hero === st.seat ? 'Click to unmark: the spot is then solved with no seat called yours' : 'Optional: mark this seat as yours'" @click="hero = hero === st.seat ? '' : st.seat">{{ hero === st.seat ? "You" : "This is me" }}</button>
                </div>
                <select v-model="st.act" class="input w-full mt-2 !py-1.5 font-bold" :aria-label="`${st.seat} action`" @change="onAct(st)">
                  <option v-for="a in pre.options[st.seat]?.acts ?? ['fold']" :key="a" :value="a">{{ actLabel(st.seat, a) }}</option>
                </select>
                <label v-if="st.act === 'raise'" class="flex items-center gap-1.5 text-xs mt-1.5">
                  <span class="text-muted">to</span>
                  <input v-model.number="st.raiseTo" type="number" min="0" step="any" class="input w-20 !py-1" :aria-label="`${st.seat} raise size`" /><span class="text-muted">{{ unit }}</span>
                </label>
                <select v-if="pre.options[st.seat]?.needsReply" v-model="st.reply" class="input w-full mt-1.5 !py-1 text-xs" :aria-label="`${st.seat} answer to the raise`">
                  <option value="call">then calls the raise</option>
                  <option value="fold">then folds to the raise</option>
                  <option v-if="pre.options[st.seat]?.canReraise || st.reply === 'raise'" value="raise">then raises again</option>
                </select>
                <label v-if="pre.options[st.seat]?.needsReply && st.reply === 'raise' && pre.options[st.seat]?.canReraise" class="flex items-center gap-1.5 text-xs mt-1.5">
                  <span class="text-muted">to</span>
                  <input v-model.number="st.replyTo" type="number" min="0" step="any" class="input w-20 !py-1" :placeholder="String(Math.round((pre.options[st.seat]?.reFacing ?? 0) * 2.3 * 10) / 10)" :aria-label="`${st.seat} second raise size`" /><span class="text-muted">{{ unit }}</span>
                </label>
                <template v-if="st.act !== 'fold'">
                  <label class="flex items-center gap-1.5 text-xs mt-1.5">
                    <span class="text-muted w-9">Stack</span>
                    <input v-model.number="st.stack" type="number" min="0" step="any" class="input w-20 !py-1" :aria-label="`${st.seat} stack`" /><span class="text-muted">{{ unit }}</span>
                  </label>
                  <select v-if="hero !== st.seat" v-model="st.type" class="input w-full mt-1.5 !py-1 text-xs" :title="typeHelp(st.type)" :aria-label="`${st.seat} player type`">
                    <option v-for="t in PLAYER_TYPES" :key="t.id" :value="t.id">{{ t.label }}</option>
                  </select>
                </template>
              </div>
            </div>
            <p v-show="!headsUpFlow" class="hint mt-3">{{ pre.story }} Player types change the starting ranges below. A player who acted before a later raise gets a “then calls / then folds” choice, and one who had raised can also “then raise again” (once a hand).</p>
          </section>

          <!-- 3 who sees the flop -->
          <section class="panel">
            <h2 class="step-title"><span class="step-num">3</span>Who sees the flop</h2>
            <div class="route mt-3" :class="route.kind === 'many' ? 'route-warn' : route.kind === 'none' ? 'route-none' : 'route-ok'">
              <div class="font-bold">{{ route.title }}</div>
              <p v-for="(t, i) in route.text" :key="i" class="text-sm mt-1">{{ t }}</p>
              <div v-if="route.kind === 'many'" class="mt-3">
                <div class="text-sm font-bold">Opponents to keep (pick two for a three-way solve, or one for an exact two-player solve)</div>
                <div class="grid gap-2 mt-2 md:grid-cols-2">
                  <label v-for="p in opponents" :key="p.seat" class="keep" :class="keep.includes(p.seat) ? 'keep-on' : ''">
                    <input type="checkbox" class="mt-0.5 rounded text-accent focus:ring-felt" :checked="keep.includes(p.seat)" :disabled="!keep.includes(p.seat) && keep.length >= 2" @change="toggleKeep(p.seat)" />
                    <span>
                      <b>{{ p.name }}</b> <span class="text-muted">· {{ p.role }}</span>
                      <span v-if="route.keep.includes(p.seat)" class="ml-1 text-xs font-bold text-accent">suggested</span>
                      <span class="block text-xs text-muted">{{ p.why ? cap(p.why) + "." : "Average influence on the hand." }}</span>
                    </span>
                  </label>
                </div>
                <p v-if="spot.left.length" class="text-sm mt-2">
                  Left out: <b>{{ spot.left.map((x) => x.name).join(", ") }}</b>. Their {{ amt(leftMoney) }} stays in the pot.
                </p>
              </div>
            </div>

            <div class="grid gap-3 mt-4" :class="spot.players.length >= 3 ? 'lg:grid-cols-3' : 'lg:grid-cols-2'">
              <div v-for="p in spot.players" :key="p.seat" class="rounded-lg border border-rule p-3" :class="p.hero ? 'bg-felt-light border-felt' : 'bg-surface'">
                <div class="flex items-start justify-between gap-2">
                  <div class="min-w-0">
                    <div class="font-bold truncate">{{ p.name }}</div>
                    <div class="text-xs text-muted">{{ cap(p.role) }} · {{ amt(p.behind) }} behind</div>
                  </div>
                  <div class="text-right shrink-0">
                    <div class="font-display font-extrabold tabular-nums">{{ pctOf(p.seat).toFixed(1) }}%</div>
                    <div class="text-[11px] text-muted">of hands</div>
                  </div>
                </div>
                <div class="flex gap-3 mt-2">
                  <button type="button" class="mini shrink-0 w-[104px]" :title="`Edit ${p.name}'s range by hand: click or drag over hands to put them in or take them out`" :aria-label="`Edit ${p.name}'s range on a grid`" @click="paintSeat = p.seat">
                    <span class="grid gap-px w-[104px] h-[104px]" style="grid-template-columns: repeat(13, 1fr)" aria-hidden="true">
                      <span v-for="(w, i) in miniGrid(p.seat)" :key="i" :style="{ background: w > 0 ? `rgb(var(--felt) / ${0.3 + 0.7 * w})` : 'rgb(var(--rule) / 0.55)' }"></span>
                    </span>
                    <span class="block text-[11px] font-bold text-accent mt-0.5">Edit on the grid</span>
                  </button>
                  <div class="min-w-0 flex-1">
                    <textarea v-model="edits[p.seat]" rows="5" class="input w-full text-[11px] leading-snug font-body" :aria-label="`${p.name} range`"></textarea>
                  </div>
                </div>
                <RangeSlider v-model="edits[p.seat]" :label="p.name" />
                <div class="mt-1.5">
                  <select class="input w-full !py-1 text-xs" :aria-label="`Load a saved range for ${p.name}`" @change="loadPreset(p.seat, $event)">
                    <option value="">Load a range…</option>
                    <optgroup v-if="user.ranges.length" label="Your saved ranges">
                      <option v-for="r in user.ranges" :key="r.name" :value="'mine:' + r.name">{{ r.name }} ({{ rangePercent(parseRange(r.range)).toFixed(1) }}%)</option>
                    </optgroup>
                    <optgroup label="Built in">
                      <option v-for="(r, k) in RANGES" :key="k" :value="k">{{ r.label }}</option>
                    </optgroup>
                  </select>
                  <form v-if="saveAs.seat === p.seat" class="flex items-center gap-1.5 mt-1.5" @submit.prevent="keepRange(p.seat)">
                    <input v-model="saveAs.name" class="input flex-1 min-w-0 !py-1 text-xs" placeholder="Name for this range" :aria-label="`Name to save ${p.name}'s range under`" />
                    <button class="btn-quiet !py-1 !px-2 text-xs" :disabled="!saveAs.name.trim()">Save</button>
                    <button type="button" class="text-xs underline text-muted" @click="saveAs.seat = ''">Cancel</button>
                  </form>
                  <div v-else class="flex items-center gap-3 mt-1 text-xs">
                    <button class="text-accent underline font-bold" title="Keep this range under a name, to load into any seat later" @click="saveAs.seat = p.seat; saveAs.name = ''">Save this range</button>
                    <span v-if="savedNote.seat === p.seat" class="text-muted" role="status">{{ savedNote.text }}</span>
                    <button v-if="user.ranges.length" class="underline text-muted ml-auto" @click="rangesOpen = true">Manage saved ranges</button>
                  </div>
                </div>
                <details class="mt-1.5 text-xs" :open="imp.seat === p.seat" @toggle="($event.target as HTMLDetailsElement).open ? (imp.seat = p.seat) : imp.seat === p.seat && (imp.seat = '')">
                  <summary class="cursor-pointer text-accent font-bold">Bring in a range from another program</summary>
                  <div v-if="imp.seat === p.seat" class="mt-1">
                    <p class="text-muted">Paste the range text, or choose a text file. Lists like “TT+, AJs+, KQo”, weights like “AKs:0.5” or “[50]AQo[/50]”, and card-by-card lists like “AhKh:0.25, …” are read.</p>
                    <textarea v-model="imp.text" rows="3" class="input w-full text-[11px] leading-snug font-body mt-1" :aria-label="`Range text from another program for ${p.name}`"></textarea>
                    <div class="flex flex-wrap items-center gap-2 mt-1">
                      <button class="btn-quiet !py-1" :disabled="!imp.text.trim()" @click="useImport(p.seat)">Use this range</button>
                      <label class="underline cursor-pointer">Choose a file<input type="file" accept=".txt,.csv,.rng,text/plain" class="sr-only" @change="importFile($event)" /></label>
                    </div>
                    <p v-if="imp.note" class="mt-1" :class="imp.bad ? 'text-danger font-bold' : ''" role="status">{{ imp.note }}</p>
                  </div>
                </details>
                <button v-if="edits[p.seat] !== p.range" class="text-xs text-accent underline font-bold mt-1" @click="edits[p.seat] = p.range">Back to the suggested range</button>
              </div>
            </div>
            <p v-if="spot.players.length" class="hint mt-2">
              <template v-if="fromPreflop && headsUpFlow">These are the ranges that reach the flop on the line chosen in step 2. They can still be changed with the sliders, by typing, or by clicking a grid and painting hands in and out.</template>
              <template v-else>Ranges are starting points worked out from each seat, action and player type. They are not solved preflop ranges: adjust them with the sliders, by typing, or by clicking a grid and painting hands in and out.</template>
            </p>
          </section>

          <!-- 4 board -->
          <section class="panel">
            <div class="flex flex-wrap items-baseline justify-between gap-2">
              <h2 id="board-step" class="step-title"><span class="step-num">4</span>The board</h2>
              <div class="flex flex-wrap gap-1.5">
                <button v-for="t in TEXTURES" :key="t.id" class="pill !py-1" @click="randomBoard(t.id)">{{ t.label }}</button>
                <button class="pill !py-1" @click="board = []">Clear</button>
              </div>
            </div>
            <div class="grid gap-[3px] mt-3 max-w-[760px]" style="grid-template-columns: repeat(13, minmax(0, 1fr))" role="group" aria-label="Board cards">
              <template v-for="s in [3, 2, 1, 0]" :key="s">
                <button
                  v-for="r in RANKS_DESC" :key="r * 4 + s" class="deck-btn"
                  :class="[SUIT_COLOR[SUIT_CHARS[s]], board.includes(r * 4 + s) ? 'deck-on' : '']"
                  :disabled="!board.includes(r * 4 + s) && board.length >= maxBoard"
                  @click="toggleCard(r * 4 + s)"
                >{{ RANK_CHARS[r] }}{{ SUIT_SYMBOL[SUIT_CHARS[s]] }}</button>
              </template>
            </div>
            <p class="hint fact mt-2">{{ boardHint }}</p>
            <details v-if="spot.players.length === 2" class="mt-3 border-t border-rule pt-3" :open="reportOpen" @toggle="reportOpen = ($event.target as HTMLDetailsElement).open">
              <summary class="cursor-pointer font-bold text-sm">Not sure which flop? Compare many flops at once</summary>
              <FlopReport v-if="reportOpen" class="mt-3" :hero="reportNames.hero" :oop="reportNames.oop" :ip="reportNames.ip" :disabled="!!reportProblem || !!solving" :solve="reportSolve" :cancel="studyCancel" @pick="board = $event" @busy="reporting = $event" />
              <p v-if="reportOpen && reportProblem" class="mt-2 text-sm font-bold text-danger">{{ reportProblem }}</p>
            </details>
          </section>

          <!-- 5 options -->
          <section class="panel">
            <h2 class="step-title"><span class="step-num">5</span>Extras <span class="font-body font-normal text-muted text-base">(optional)</span></h2>
            <div class="flex flex-wrap items-end gap-5 mt-3">
              <label class="field"><span>Exploit a habit</span>
                <select v-model="exploitSeat" class="input w-72">
                  <option value="">No: just the balanced strategy</option>
                  <option v-for="p in opponentsInSpot" :key="p.seat" :value="p.seat">{{ p.name }}: {{ profileLabel(p.type) }}</option>
                </select>
              </label>
              <p class="hint max-w-[60ch] pb-1">
                Solves the hand twice: balanced play first, then your best counter when that opponent plays their type's habits on every street. Pick a player type other than “Solid regular” in step 2 to choose the habit.
              </p>
            </div>
            <template v-if="true">
              <div v-if="route.kind === 'two' || spot.players.length === 2" class="flex flex-wrap items-end gap-4 mt-4">
                <label class="field"><span>Raiser's flop bets</span><input v-model="sizes.pfrFlop" class="input w-32" /></label>
                <label class="field"><span>Caller's flop bets</span><input v-model="sizes.callerFlop" class="input w-32" /></label>
                <label class="field"><span>Turn bets</span><input v-model="sizes.turn" class="input w-28" /></label>
                <label class="field"><span>River bets</span><input v-model="sizes.river" class="input w-28" /></label>
                <label class="field"><span>Raises</span><input v-model="sizes.raise" class="input w-24" /></label>
                <label class="field"><span>Accuracy (% of pot)</span><input v-model.number="accuracyPct" type="number" min="0.05" max="5" step="0.05" class="input w-24" /></label>
                <p class="hint basis-full">Bet sizes are shares of the pot, separated by commas (“33%, 75%”). Raises are multiples of the bet (“3x”). “e” is the size that puts the stacks in with equal-sized bets over the streets left (“2e”: over two streets), and “a” is all-in. More sizes mean a slower solve and more memory.</p>
                <label class="flex items-start gap-2 basis-full cursor-pointer">
                  <input v-model="autoSizes" type="checkbox" class="mt-1" />
                  <span><b>Pick the bet sizes for me.</b> <span class="hint">A rough first solve tries 33, 50, 75, 100 and 150% of the pot on the {{ board.length === 3 ? "flop" : board.length === 4 ? "turn" : "river" }} and keeps the two each player uses most; the real solve then uses those instead of the sizes typed above for that street. Later streets keep the sizes above. Adds time, and the first solve needs more memory than the figure shown.</span></span>
                </label>
              </div>
              <details v-if="route.kind === 'two' || spot.players.length === 2" class="mt-4 rounded-lg border border-rule px-3 py-2" :open="advOpen" @toggle="advOpen = ($event.target as HTMLDetailsElement).open">
                <summary class="cursor-pointer font-bold text-sm">More control over the tree{{ advCount ? ` (${advCount} set)` : "" }}</summary>
                <div class="mt-3 space-y-5">
                  <div v-if="table.game === 'cash'">
                    <h4 class="font-bold text-sm">Rake</h4>
                    <div class="flex flex-wrap items-end gap-4 mt-1">
                      <label class="field"><span>Rake (% of pot)</span><input v-model.number="adv.rakePct" type="number" min="0" max="20" step="0.5" class="input w-24" /></label>
                      <label class="field"><span>Rake cap ($)</span><input v-model.number="adv.rakeCap" type="number" min="0" class="input w-24" /></label>
                    </div>
                    <p class="hint mt-1">What the house takes from a pot that sees a flop. 0% means none, which is what two-player solves here have always used. A cap of 0 means no cap.</p>
                  </div>
                  <div>
                    <h4 class="font-bold text-sm">Lead sizes</h4>
                    <div class="flex flex-wrap items-end gap-4 mt-1">
                      <label class="field"><span>Turn leads</span><input v-model="adv.turnLead" class="input w-28" placeholder="e.g. 33%" /></label>
                      <label class="field"><span>River leads</span><input v-model="adv.riverLead" class="input w-28" placeholder="e.g. 33%" /></label>
                    </div>
                    <p class="hint mt-1">Sizes the first player to act may bet on the turn or river after calling a bet on the street before. Left empty, the ordinary turn and river sizes apply there too.</p>
                  </div>
                  <div>
                    <h4 class="font-bold text-sm">Change the tree line by line</h4>
                    <TreeLines v-if="advOpen && treeSpec" class="mt-1" :spec="treeSpec" :edits="adv.edits" :names="[spot.players[0].name, spot.players[1].name]" :fmt="(c: number) => amt(c / chipK)" :scale="chipK" :unit="table.game === 'tourney' ? 'bb' : '$'" @update:edits="adv.edits = $event" />
                    <p v-else class="hint mt-1">Finish steps 1 to 4 first: the tree needs the pot, the stacks and the flop.</p>
                  </div>
                  <div>
                    <h4 class="font-bold text-sm">Cards the folded players took</h4>
                    <p class="hint mt-1">Players who folded before the flop mostly folded weak hands, so the good cards are a little more likely to be with the two players left. Type what each folded player folds (up to four) and the solve counts it. This makes the solve several times slower: a spot that takes 20 seconds took 2 minutes with one or two folded players in our test.</p>
                    <div class="space-y-1.5 mt-2">
                      <div v-for="(_r, i) in adv.folded" :key="i" class="flex items-center gap-2">
                        <input v-model="adv.folded[i]" class="input flex-1 min-w-0" :aria-label="`Hands folded by folded player ${i + 1}`" placeholder="e.g. A9o-A2o, K9o-K2o, 72o+ …" />
                        <button class="text-xs underline text-muted" @click="adv.folded.splice(i, 1)">Remove</button>
                      </div>
                    </div>
                    <div class="flex gap-3 mt-2 text-sm">
                      <button class="btn-quiet" :disabled="adv.folded.length >= 4" @click="adv.folded.push(TYPICAL_FOLDS)">Add a folded player (typical folds)</button>
                      <button v-if="adv.folded.length" class="underline text-muted" @click="adv.folded.splice(0)">Clear</button>
                    </div>
                    <p v-if="adv.folded.length && icmActive" class="text-sm font-bold text-danger mt-1">Folded players' cards cannot be combined with prize money. Clear one of the two.</p>
                  </div>
                </div>
              </details>
              <div v-else-if="spot.players.length === 3" class="flex flex-wrap items-end gap-4 mt-4">
                <label class="field"><span>Bet sizes</span>
                  <select v-model="sizing3" class="input w-80" @change="touched3 = true">
                    <option value="std">Standard: one size early, river 33% or 75%</option>
                    <option value="simple">Simple: one size, 66% (fastest; best for flops)</option>
                    <option value="big">Detailed: two sizes early, three river sizes</option>
                    <option value="own">Your own sizes…</option>
                  </select>
                </label>
                <label class="field"><span>Later cards</span>
                  <select v-model="later3" class="input w-80" @change="touched3 = true">
                    <option value="fast">Balanced sample (fastest)</option>
                    <option value="better">Larger sample</option>
                    <option value="exact">Every card (exact; flops need a lot of memory)</option>
                    <option value="own">Your own sample…</option>
                  </select>
                </label>
                <template v-if="later3 === 'own'">
                  <label v-if="board.length === 3" class="field" title="Turn cards dealt in the solve. Every card of a suit that can make a flush always comes; of the other suits, this many cards of each rank stand in for the rest."><span>Turn cards a rank</span>
                    <select v-model.number="ownTurn" class="input w-36"><option :value="1">1</option><option :value="2">2</option><option :value="3">3</option><option :value="0">every card</option></select></label>
                  <label class="field" title="River cards dealt in the solve, chosen the same way."><span>River cards a rank</span>
                    <select v-model.number="ownRiver" class="input w-36"><option :value="1">1</option><option :value="2">2</option><option :value="3">3</option><option :value="0">every card</option></select></label>
                </template>
                <label class="field" title="How close to balanced play the solve gets before it stops, as a share of the pot. Empty: 0.5% on a flop, 0.3% on a turn, 0.1% on a river. Smaller takes longer, and a three-player solve can level off before a very small target: it then stops at its step limit and the result shows what it reached."><span>Accuracy (% of pot)</span><input v-model.number="acc3" type="number" min="0.01" max="5" step="0.05" class="input w-24" placeholder="usual" /></label>
                <template v-if="table.game === 'cash'">
                  <label class="field"><span>Rake (% of pot)</span><input v-model.number="rakePct" type="number" min="0" max="20" step="0.5" class="input w-24" /></label>
                  <label class="field"><span>Rake cap ($)</span><input v-model.number="rakeCap" type="number" min="0" class="input w-24" /></label>
                </template>
              </div>
              <div v-if="spot.players.length === 3 && sizing3 === 'own'" class="mt-3 rounded-lg border border-rule p-3">
                <div class="flex flex-wrap items-end gap-3">
                  <label class="field"><span>Flop bets</span><input v-model="own3.flop" class="input w-32" placeholder="66%" aria-label="Three-player flop bets" /></label>
                  <label class="field"><span>Turn bets</span><input v-model="own3.turn" class="input w-32" placeholder="66%" aria-label="Three-player turn bets" /></label>
                  <label class="field"><span>River bets</span><input v-model="own3.bet" class="input w-36" placeholder="33%, 75%" aria-label="Three-player river bets" /></label>
                  <label class="field"><span>Raises</span><input v-model="own3.raise" class="input w-24" placeholder="60%" aria-label="Three-player raises" /></label>
                  <label class="field"><span>Most raises a street</span><input v-model.number="own3.max" type="number" min="1" max="6" class="input w-24" aria-label="Most raises a street" /></label>
                </div>
                <p class="hint mt-2">Sizes are percentages of the pot, separated by commas. Nothing is ruled out, but every extra size multiplies a three-player tree, on the flop most of all: the estimate on the right says what a choice needs before anything is solved.</p>
              </div>
            </template>
          </section>
        </div>

        <!-- summary -->
        <aside class="panel h-full min-h-0 flex flex-col">
         <div class="flex-1 min-h-0 overflow-y-auto pr-1">
          <div class="flex gap-2 flex-wrap">
            <div v-for="c in boardCards" :key="c" class="w-11 h-14 rounded-md border border-rule bg-surface flex flex-col items-center justify-center font-display font-extrabold" :class="SUIT_COLOR[c[1]]">
              <span>{{ c[0] === "T" ? "10" : c[0] }}</span><span class="text-lg leading-none">{{ SUIT_SYMBOL[c[1]] }}</span>
            </div>
            <div v-if="!boardCards.length" class="text-sm text-muted h-14 flex items-center">No board yet</div>
          </div>
          <p class="text-sm mt-3">{{ pre.story }}</p>
          <dl class="grid grid-cols-3 gap-2 mt-3">
            <div class="stat"><dt>Pot</dt><dd>{{ amt(pre.pot) }}</dd></div>
            <div class="stat"><dt>Players</dt><dd>{{ spot.players.length }}<span v-if="spot.left.length" class="text-muted text-xs"> of {{ pre.players.length }}</span></dd></div>
            <div class="stat"><dt>Stack-to-pot</dt><dd>{{ sprText }}</dd></div>
          </dl>
          <ol class="mt-3 space-y-1 text-sm">
            <li v-for="(p, i) in spot.players" :key="p.seat" class="flex justify-between gap-2">
              <span class="truncate"><span class="text-muted">{{ i + 1 }}.</span> <b>{{ p.name }}</b></span>
              <span class="text-muted whitespace-nowrap">{{ amt(p.behind) }} · {{ pctOf(p.seat).toFixed(0) }}%</span>
            </li>
          </ol>
          <p v-if="spot.players.length" class="hint mt-1">Listed in the order they act after the flop.</p>
          <div v-if="spot.players.length" class="mt-3 grid gap-3" :class="spot.players.length >= 3 ? 'grid-cols-3' : 'grid-cols-2'">
            <button v-for="p in spot.players" :key="p.seat" type="button" class="mini text-left" :title="`Edit ${p.name}'s range on a grid`" @click="paintSeat = p.seat">
              <span class="block text-xs font-bold truncate">{{ p.name }}</span>
              <span class="grid gap-px w-full aspect-square mt-0.5" style="grid-template-columns: repeat(13, 1fr)" aria-hidden="true">
                <span v-for="(w, i) in miniGrid(p.seat)" :key="i" :style="{ background: w > 0 ? `rgb(var(--felt) / ${0.3 + 0.7 * w})` : 'rgb(var(--rule) / 0.55)' }"></span>
              </span>
              <span class="block text-[11px] text-muted tabular-nums mt-0.5">{{ pctOf(p.seat).toFixed(1) }}% of hands</span>
            </button>
          </div>
          <div class="mt-3 text-sm font-bold">{{ engineText }}</div>
          <p v-if="stackNote" class="hint fact mt-1">{{ stackNote }}</p>
          <div v-if="table.game === 'tourney' && (spot.players.length === 2 || spot.players.length === 3)" class="mt-3 rounded-xl border border-rule p-3 text-sm">
            <label class="flex items-center gap-2 font-bold"><input v-model="icmOn" type="checkbox" class="accent-current" /> Play for prize money, not chips</label>
            <template v-if="icmOn">
              <label class="field mt-2"><span>Prizes, first place first</span><input v-model="icmPayouts" class="input w-full" placeholder="50, 30, 20" aria-label="Prizes, first place first" /></label>
              <label class="field mt-2"><span>Stacks at other tables (bb), if any</span><input v-model="icmExtra" class="input w-full" placeholder="e.g. 35, 22" aria-label="Stacks at other tables in big blinds" /></label>
              <p class="hint fact mt-2">
                Sitting out of this hand: {{ icmOthers.length ? icmOthers.map((x) => `${x} bb`).join(", ") : "nobody" }}.
                Each result of the hand is valued by what the stacks it leaves are worth in prizes (the Independent Chip Model), so a player who can be knocked out plays tighter.
                Stacks at this table come from step 1.
              </p>
              <label class="field mt-2">
                <span>Bounties</span>
                <select v-model="bountyKind" class="input w-full" aria-label="Kind of bounty">
                  <option value="none">None</option>
                  <option value="ko">Knockout or mystery (all paid at once)</option>
                  <option value="pko">Progressive (half paid at once)</option>
                </select>
              </label>
              <template v-if="bountyKind !== 'none'">
                <label class="field mt-2"><span>Bounty on {{ spot.players.map((p) => p.name).join(", ") }}</span><input v-model="bountyText" class="input w-full" :placeholder="spot.players.map(() => '5').join(', ')" aria-label="The bounty on each player in the hand, in the order named, in the units of the prizes" /></label>
                <p class="hint fact mt-2">
                  In the same units as the prizes. Whoever wins all of a player's chips at a showdown wins that player's bounty, so a player who has the others covered calls and bets wider.
                  {{ bountyKind === "pko" ? "Half of a bounty is paid at once; the other half goes on the winner's own bounty." : "For a mystery bounty, enter the average bounty." }}
                  <template v-if="bountyKind === 'pko'">
                    What that second half is worth is an estimate, so it is a setting: count it at
                    <input v-model.number="bountyAdded" type="number" min="0" max="100" step="5" class="input !w-16 !py-0 inline-block" aria-label="Percent of the half added to the winner's bounty that is counted" />%.
                    At 0 only the money paid at once counts.
                  </template>
                </p>
              </template>
              <p v-if="icmProblem" class="mt-1 font-bold text-danger">{{ icmProblem }}</p>
            </template>
          </div>
         </div>
         <div class="shrink-0 border-t border-rule pt-2 mt-2">
          <p v-if="!problem && estimate.text && !solving" class="hint fact transition-opacity" :class="estimating ? 'opacity-50' : ''" :title="estimating ? 'Being worked out again for the change just made' : ''">{{ estimate.text }}</p>
          <div v-if="estimate.slow && !problem && !estimate.problem && !solving" class="mt-2 rounded-lg border border-mine bg-mine-light px-3 py-2 text-sm" role="status">
            <b>This solve is bigger than the free memory.</b> <span class="explain">{{ estimate.slow }}</span>
            <label class="flex items-start gap-2 mt-1.5 font-bold cursor-pointer"><input v-model="memory.allowSlow" type="checkbox" class="mt-1" /> Solve anyway; it may take a long time</label>
          </div>
          <div v-if="solving" class="mt-2 rounded-lg border border-felt bg-felt-light p-3" role="status" aria-live="polite">
            <div class="flex items-center gap-2">
              <span class="lockpins" aria-hidden="true"><i v-for="k in 5" :key="k" :class="solvePct >= k * 20 ? 'set' : solvePct >= (k - 1) * 20 ? 'now' : ''"></i></span>
              <b class="flex-1 min-w-0">{{ phaseText }}</b>
              <span class="text-sm tabular-nums font-bold">{{ elapsedText }}</span>
            </div>
            <div class="h-3 bg-paper rounded-full mt-2 overflow-hidden" role="progressbar" aria-valuemin="0" aria-valuemax="100" :aria-valuenow="Math.round(solvePct)">
              <div class="h-full bg-felt bar-live rounded-full" style="transition: width 0.5s" :style="{ width: Math.max(3, solvePct) + '%' }"></div>
            </div>
            <p class="text-sm mt-1.5 fact">{{ stageText }}</p>
            <button class="btn-quiet w-full mt-2" :disabled="stopping" @click="stopNow">{{ stopping ? "Stopping…" : "Stop early" }}</button>
            <p class="hint mt-1.5">The result opens by itself when this finishes. The rest of the app stays usable meanwhile; changes made on this page apply to the next solve.</p>
          </div>
          <div v-else class="flex items-stretch gap-2 mt-2">
            <button class="btn-solve" :disabled="!!problem || !!estimate.problem || reporting || queueRunning || leaksRunning || (!!estimate.slow && !memory.allowSlow)" @click="go">Solve this spot</button>
            <button class="btn-quiet shrink-0 !px-2.5" :disabled="!!problem || !!estimate.problem || queueRunning" title="Line this spot up to be solved later with others, one after another, each saved to the library" @click="addToQueue">Queue</button>
          </div>
          <p v-if="problem || estimate.problem || runError" class="mt-2 text-sm font-bold text-danger">{{ problem || estimate.problem || runError }}</p>
          <p v-if="spot.players.length && board.length >= 3 && !solving" class="mt-1.5 text-xs">
            <button class="underline text-muted hover:text-accent" title="Ranges, board, pot, stacks and bet sizes as plain text, to paste into another solver or a note" @click="copySetup">{{ setupCopied || "Copy this setup as text" }}</button>
          </p>
          <div v-if="!problem && !solving && (estimate.problem || estimate.slow) && canShrink" class="mt-2 text-sm">
            <button class="btn-quiet" @click="shrink">Make it smaller: one bet size per street</button>
            <p class="hint mt-1">Keeps the first size typed for each street{{ spot.players.length === 3 ? " and a sample of later cards" : "" }}. Starting on the turn (a fourth board card) shrinks a spot far more.</p>
          </div>
         </div>
        </aside>
        <div v-if="rangesOpen" class="fixed inset-0 z-50 flex items-center justify-center bg-ink/40 p-4" @click.self="rangesOpen = false">
          <div class="bg-surface text-ink rounded-xl border border-rule shadow-2xl p-4 w-[560px] max-w-full max-h-full overflow-y-auto" role="dialog" aria-modal="true" aria-label="Your saved ranges">
            <div class="flex items-center justify-between"><h2 class="font-display font-extrabold text-lg">Your saved ranges</h2><button class="btn-quiet" @click="rangesOpen = false">Close</button></div>
            <p v-if="!user.ranges.length" class="text-sm text-muted mt-2">None saved.</p>
            <ul class="mt-2 space-y-1.5">
              <li v-for="r in user.ranges" :key="r.name" class="border-t border-rule pt-1.5 text-sm">
                <div class="flex items-center gap-2"><b class="flex-1 min-w-0 truncate">{{ r.name }}</b><span class="text-muted tabular-nums">{{ rangePercent(parseRange(r.range)).toFixed(1) }}%</span><button class="text-xs text-danger underline" @click="removeRange(r.name)">Delete</button></div>
                <div class="text-xs text-muted break-words">{{ r.range }}</div>
              </li>
            </ul>
          </div>
        </div>
        <RangePaint v-if="paintSeat && edits[paintSeat] !== undefined" v-model="edits[paintSeat]" :name="spot.players.find((x) => x.seat === paintSeat)?.name ?? paintSeat" @close="paintSeat = ''" />
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from "vue";
import RangeSlider from "./RangeSlider.vue";
import PreflopHU from "./PreflopHU.vue";
import { reviewPreflop, type PreLine, type PreStep } from "../../guided/preflopReview";
import { preRows, PRE_STREET } from "../../guided/leaks";
import { chartsAt } from "../../guided/preflopCharts";
import RangePaint from "./RangePaint.vue";
import { memory } from "../../guided/memory";
import { solveFinished } from "../../guided/done";
import { user, saveRange, removeRange, saveSetup, removeSetup, noteRecent, lastSetup, type SavedSetup } from "../../guided/userData";
import FlopReport, { type FlopRow } from "./FlopReport.vue";
import { sessionStats, type PlayerStats, type SessionStats } from "../../guided/handStats";
import { parseHandHistory, readSession, dealtPlayers, type LaterStep, type Session, type SessionHand } from "../../guided/handHistory";
import { summarise, toBb, type LeakHand, type ReviewOutcome } from "../../guided/leaks";
import { splitHands } from "../../guided/handFormats";
import type { ReviewStep } from "../../guided/api";
import { useStore } from "../../store";
import { RANGES, RANK_CHARS, SUIT_CHARS, SUIT_COLOR, SUIT_SYMBOL, cardStr, PROFILES, type ScenarioResult } from "../../guided/data";
import { importRange, parseRange, rangePercent } from "../../guided/rangeTools";
import { report, solvePercent } from "../../guided/activity";
import { studyCancel, studyProgress } from "../../guided/api";
import type { StudySpec } from "../../guided/api";
import TreeLines from "./TreeLines.vue";
import { mwCancel, mwProgress } from "../../guided/api3";
import { PLAYER_TYPES, SEAT_NAME, TABLE_SIZES, buildPreflop, fmtAmt, routeFor, seatsFor, spotFor, type Act, type SeatInput, type TableSetup, type TypeId } from "../../guided/preflop";

type Outcome = { ok: boolean; error: string };
type Preview = { text: string; problem: string; slow?: string; /** memory the solve needs, in MB */ mb?: number };
const props = defineProps<{
  run2: (p: Solve2, saveAs?: string) => Promise<Outcome>; run3: (p: Solve3, saveAs?: string) => Promise<Outcome>;
  preview2: (p: Solve2) => Promise<Preview>; preview3: (p: Solve3) => Promise<Preview>;
  quickFlop: (p: Solve2, flop: number[]) => Promise<FlopRow>;
  /** solves one hand out of sight and prices its decisions, for the leak finder */
  review2: (p: Solve2) => Promise<ReviewOutcome>; review3: (p: Solve3) => Promise<ReviewOutcome>;
}>();
export interface Solve2 { /** open Practice at the costliest reviewed decision once the solve is done */ practiceWorst?: boolean; /** a heads-up hand's plays before the flop, for pricing them from a solved chart */ pre?: PreLine; autoSizes?: boolean; res: ScenarioResult; format: "live" | "hu"; chips?: number; board: number[]; profile: string | null; heroHand?: string; overrides: Record<string, unknown>;
  /** from a pasted hand history: what happened after the flop, for the hand review (amounts in the solve's chips) */
  line?: ReviewStep[] }
/** One step of a played hand for the three-player review: `who` is the player's place in the solve. */
export type Line3Step = { kind: "action"; who: number; verb: "fold" | "check" | "call" | "bet" | "raise"; to: number } | { kind: "card"; card: string };
export interface Solve3 {
  /** the big blind, in the same money as `pot`: no opening bet is smaller */
  minBet?: number;
  format: "cash" | "tourney"; names: string[]; ranges: string[]; hero: number; pot: number; stacks: number[]; board: number[];
  rakePct: number; rakeCap: number; habitSeat: number; profile: string | null; sizingId: string; own?: { flop: string; turn: string; bet: string; raise: string; max: number }; accuracyPct?: number; laterId: string;
  /** the cards of a pasted hand, tracked on the result */
  heroHand?: string;
  /** the pasted hand's play after the flop, for the review: `who` is the index in `names`, amounts in the setup's units */
  line?: Line3Step[];
  /** play for prize money: prizes (first place first) and the stacks, in big blinds, of players not in the hand */
  icm?: { payouts: number[]; others: number[]; bounties?: number[]; bounty_paid_pct?: number; bounty_added_pct?: number };
}
const emit = defineEmits<{ (e: "done", kind: "guided" | "threeway"): void }>();

const BLINDS = [
  { id: "1/2", label: "$1 / $2", sb: 1, bb: 2 }, { id: "1/3", label: "$1 / $3", sb: 1, bb: 3 }, { id: "2/5", label: "$2 / $5", sb: 2, bb: 5 }, { id: "5/10", label: "$5 / $10", sb: 5, bb: 10 },
];
const RANKS_DESC = [12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
const table = reactive<TableSetup>({ game: "cash", size: 9, sb: 1, bb: 3, ante: "none", startStack: 300 });
const blindId = ref("1/3");
const unit = computed(() => (table.game === "tourney" ? "bb" : "$"));
const amt = (x: number) => fmtAmt(table, x);
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** set while a solve asked for from the leak report is being started: Practice opens when it is done */
let practiceNext = false;
const seats = reactive<SeatInput[]>([]);
const hero = ref("BTN");
const openTo = () => (table.game === "tourney" ? (table.size === 2 ? 2 : 2.2) : table.bb * (table.bb <= 3 ? 5 : 3));
function resetSeats(quick = "open_call") {
  seats.splice(0, seats.length, ...seatsFor(table.size).map((s) => ({ seat: s, act: "fold" as Act, raiseTo: 0, reply: "call" as const, stack: table.startStack, type: "solid" as TypeId })));
  applyQuick(quick);
}
const seat = (s: string) => seats.find((x) => x.seat === s);
const quickStarts = [
  { id: "open_call", label: "Raise and one call", help: "A raise and one caller: the most common pot" },
  { id: "open_two", label: "Raise, two callers", help: "A raise, a call in position and the big blind comes along" },
  { id: "threebet", label: "3-bet pot", help: "A raise, a re-raise, and the first raiser calls" },
  { id: "squeeze", label: "Squeeze pot", help: "A raise and a call, then a blind re-raises; the first raiser calls and the caller folds" },
  { id: "fourbet", label: "4-bet pot", help: "A raise, a re-raise, the first raiser raises again and gets called" },
  { id: "bvb", label: "Blind against blind", help: "Everyone folds to the small blind, who raises; the big blind calls" },
  { id: "limped", label: "Limped pot", help: "Two limpers and the blinds, no raise" },
];
function applyQuick(id: string) {
  seats.forEach((s) => { s.act = "fold"; s.raiseTo = 0; s.reply = "call"; s.replyTo = 0; });
  const o = seatsFor(table.size); const open = openTo();
  const again = (s: string, to: number) => { const x = seat(s); if (x) { x.reply = "raise"; x.replyTo = Math.round(to * 10) / 10; } };
  const set = (s: string, act: Act, to = 0) => { const x = seat(s); if (x) { x.act = act; x.raiseTo = to; } };
  if (table.size === 2) {
    if (id === "limped") { set("BTN", "limp"); set("BB", "limp"); }
    else if (id === "threebet") { set("BTN", "raise", open); set("BB", "raise", open * 4); }
    else if (id === "fourbet") { set("BTN", "raise", open); set("BB", "raise", open * 4); again("BTN", open * 4 * 2.3); }
    else { set("BTN", "raise", open); set("BB", "call"); }
    hero.value = "BB"; return;
  }
  const opener = o.includes("LJ") ? "LJ" : "BTN";
  if (id === "open_call") { set(opener, "raise", open); set(opener === "BTN" ? "BB" : "BTN", "call"); hero.value = opener === "BTN" ? "BB" : "BTN"; }
  else if (id === "open_two") { set(opener === "BTN" ? "BTN" : "CO", "raise", open); if (opener !== "BTN") set("BTN", "call"); else set("SB", "call"); set("BB", "call"); hero.value = opener === "BTN" ? "BTN" : "CO"; }
  else if (id === "threebet") { set(opener === "BTN" ? "BTN" : "CO", "raise", open); set(opener === "BTN" ? "BB" : "BTN", "raise", open * 3.2); hero.value = opener === "BTN" ? "BTN" : "CO"; }
  else if (id === "fourbet") { const a = opener === "BTN" ? "BTN" : "CO", b = opener === "BTN" ? "BB" : "BTN"; set(a, "raise", open); set(b, "raise", open * 3.2); again(a, open * 3.2 * 2.3); hero.value = b; }
  else if (id === "squeeze") {
    const a = opener === "BTN" ? "BTN" : "CO", c = opener === "BTN" ? "SB" : "BTN";
    set(a, "raise", open); set(c, "call"); set("BB", "raise", open * 4.5);
    const cx = seat(c); if (cx) cx.reply = "fold"; hero.value = "BB";
  }
  else if (id === "bvb") { set("SB", "raise", open); set("BB", "call"); hero.value = "BB"; }
  else { if (o.includes("LJ")) { set("LJ", "limp"); set("CO", "limp"); } set("BTN", "limp"); set("SB", "limp"); set("BB", "limp"); hero.value = "BTN"; }
}
function setGame(g: "cash" | "tourney") {
  table.game = g;
  if (g === "tourney") { table.sb = 0.5; table.bb = 1; table.ante = "bb"; table.startStack = 25; }
  else { setBlinds(); table.ante = "none"; }
  resetSeats();
}
function setSize(n: number) { table.size = n; resetSeats(); }
function setBlinds() {
  const b = BLINDS.find((x) => x.id === blindId.value);
  if (b) { table.sb = b.sb; table.bb = b.bb; }
  table.startStack = table.bb * 100; resetSeats();
}
function setAllStacks() { seats.forEach((s) => { s.stack = table.startStack; }); }
function onAct(st: SeatInput) { if (st.act === "raise" && !(st.raiseTo > (pre.value.options[st.seat]?.facing ?? 0))) st.raiseTo = pre.value.raises > 1 || (pre.value.options[st.seat]?.facing ?? 0) > table.bb ? Math.round((pre.value.options[st.seat]?.facing ?? table.bb) * 3.2 * 10) / 10 : openTo(); }
resetSeats();

const pre = computed(() => buildPreflop(table, seats, hero.value));
const inHand = (s: string) => pre.value.players.some((p) => p.seat === s);
const actLabel = (s: string, a: Act) => {
  const o = pre.value.options[s];
  if (a === "fold") return "Folds";
  if (a === "limp") return s === "BB" ? "Checks" : s === "SB" ? "Completes" : "Limps";
  if (a === "call") return `Calls ${amt(o?.facing ?? 0)}`;
  return (o?.facing ?? 0) > (table.game === "tourney" ? 1 : table.bb) ? "Re-raises" : "Raises";
};
const typeHelp = (t: TypeId) => PLAYER_TYPES.find((x) => x.id === t)?.help ?? "";
const profileLabel = (t: TypeId) => { const p = PLAYER_TYPES.find((x) => x.id === t)?.profile; return p ? PROFILES.find((x) => x.id === p)?.label ?? "habits" : "no habit set (solid regular)"; };

const route = computed(() => routeFor(pre.value));
const keep = ref<string[]>([]);
watch(() => route.value.keep.join(","), () => { keep.value = [...route.value.keep]; }, { immediate: true });
const toggleKeep = (s: string) => { keep.value = keep.value.includes(s) ? keep.value.filter((x) => x !== s) : [...keep.value, s]; };
const opponents = computed(() => pre.value.players.filter((p) => !p.hero));
const spot = computed(() => spotFor(pre.value, keep.value));
const opponentsInSpot = computed(() => spot.value.players.filter((p) => !p.hero));
const leftMoney = computed(() => spot.value.left.reduce((a, p) => a + p.put, 0));

// range text per seat: starts as the suggestion and follows it until the user edits
const edits = reactive<Record<string, string>>({});
const lastSuggested: Record<string, string> = {};
watch(() => pre.value.players.map((p) => p.seat + "=" + p.range).join("|"), () => {
  for (const p of pre.value.players) { if (edits[p.seat] === undefined || edits[p.seat] === lastSuggested[p.seat]) edits[p.seat] = p.range; lastSuggested[p.seat] = p.range; }
}, { immediate: true });
const paintSeat = ref("");
const pctOf = (s: string) => rangePercent(parseRange(edits[s] ?? ""));
const R = "AKQJT98765432";
const miniGrid = (s: string) => {
  const w = parseRange(edits[s] ?? "").weights; const out: number[] = [];
  for (let r = 0; r < 13; r++) for (let c = 0; c < 13; c++) out.push(w.get(r === c ? R[r] + R[c] : c > r ? R[r] + R[c] + "s" : R[c] + R[r] + "o") ?? 0);
  return out;
};
// a range pasted or loaded from another program
const imp = reactive({ seat: "", text: "", note: "", bad: false });
function useImport(seat: string) {
  const r = importRange(imp.text);
  if (!r.text) { imp.bad = true; imp.note = "No hands could be read from that text."; return; }
  edits[seat] = r.text; imp.bad = false;
  const short = (a: string[]) => a.slice(0, 6).join(", ") + (a.length > 6 ? ` and ${a.length - 6} more` : "");
  imp.note = `Read ${r.percent.toFixed(1)}% of hands.` + (r.unknown.length ? ` Not understood and left out: ${short(r.unknown)}.` : "") + (r.uneven.length ? ` ${r.uneven.length} hand${r.uneven.length === 1 ? "" : "s"} had different weights by suit and now use${r.uneven.length === 1 ? "s" : ""} the average (${short(r.uneven)}).` : "");
}
async function importFile(ev: Event) {
  const f = (ev.target as HTMLInputElement).files?.[0]; if (!f) return;
  imp.text = (await f.text()).slice(0, 200000); imp.note = ""; (ev.target as HTMLInputElement).value = "";
}
const loadPreset = (s: string, ev: Event) => {
  const k = (ev.target as HTMLSelectElement).value;
  const mine = k.startsWith("mine:") ? user.ranges.find((r) => r.name === k.slice(5)) : undefined;
  if (mine) edits[s] = mine.range; else if (k && RANGES[k]) edits[s] = RANGES[k].range;
  (ev.target as HTMLSelectElement).value = "";
};
// the user's own named ranges
const saveAs = reactive({ seat: "", name: "" });
const savedNote = reactive({ seat: "", text: "" });
const rangesOpen = ref(false);
function keepRange(seatId: string) {
  const replaced = user.ranges.some((r) => r.name.toLowerCase() === saveAs.name.trim().toLowerCase());
  saveRange(saveAs.name, edits[seatId] ?? "");
  savedNote.seat = seatId; savedNote.text = `${replaced ? "Replaced" : "Saved as"} “${saveAs.name.trim()}”.`;
  saveAs.seat = "";
}

// board
const board = ref<number[]>([47, 22, 1]);
const maxBoard = computed(() => 5);
watch(maxBoard, (m) => { if (board.value.length > m) board.value = board.value.slice(0, m); });
const toggleCard = (c: number) => { const i = board.value.indexOf(c); if (i >= 0) board.value.splice(i, 1); else if (board.value.length < maxBoard.value) board.value.push(c); };
const boardCards = computed(() => board.value.map(cardStr));
const boardHint = computed(() => (spot.value.players.length === 3 ? "Three players: pick 3 cards for a flop, 4 to start on the turn, or 5 for a river spot." : "Two players: pick the three flop cards; turn and river cards are all solved, and you choose them while reading the result. Add a fourth card to start on the turn, or a fifth for a river spot: far smaller and faster, with ranges that should be the ones reaching that street."));
const TEXTURES = [{ id: "any", label: "Random flop" }, { id: "dry", label: "Dry, high card" }, { id: "wet", label: "Wet and connected" }, { id: "paired", label: "Paired" }, { id: "mono", label: "One suit" }];
function randomBoard(kind: string) {
  const rnd = (n: number) => Math.floor(Math.random() * n);
  for (let tries = 0; tries < 400; tries++) {
    const cs = new Set<number>(); while (cs.size < 3) cs.add(rnd(52));
    const c = [...cs]; const ranks = c.map((x) => x >> 2).sort((a, b) => b - a); const suits = new Set(c.map((x) => x & 3)).size;
    const paired = new Set(ranks).size < 3; const span = ranks[0] - ranks[2];
    const ok = kind === "any" || (kind === "dry" && !paired && suits === 3 && ranks[0] >= 10 && span >= 5 && ranks[1] - ranks[2] >= 2)
      || (kind === "wet" && !paired && suits === 2 && span <= 4) || (kind === "paired" && paired && new Set(ranks).size === 2) || (kind === "mono" && suits === 1);
    if (ok) { board.value = c.sort((a, b) => b - a); return; }
  }
}

// extras
const exploitSeat = ref("");
watch(() => opponentsInSpot.value.map((p) => p.seat).join(","), () => { if (!opponentsInSpot.value.some((p) => p.seat === exploitSeat.value)) exploitSeat.value = ""; });
const sizes = reactive({ pfrFlop: "33%, 66%", callerFlop: "33%", turn: "75%", river: "75%", raise: "3x" });
// what the old Classic solver tab had and this page did not: lead sizes, hand-made tree changes, folded players' cards
/** Chips per big blind for tournament spots. It was 10, which rounded a pot with an ante in it (2.25 bb became 2.3). */
const TOURNEY_CHIPS = 100;
const advOpen = ref(false);
const adv = reactive({ turnLead: "", riverLead: "", edits: [] as string[], folded: [] as string[], rakePct: 0, rakeCap: 0 });
const advCount = computed(() => (table.game === "cash" && adv.rakePct > 0 ? 1 : 0) + (adv.turnLead.trim() ? 1 : 0) + (adv.riverLead.trim() ? 1 : 0) + adv.edits.length + adv.folded.filter((r) => r.trim()).length);
/** hands outside a roughly 30% opening range: what a typical player folds first in */
const TYPICAL_FOLDS = "A9o-A2o,K9o-K2o,Q9o-Q2o,J9o-J2o,T8o-T2o,98o-92o,87o-82o,76o-72o,65o-62o,54o-52o,43o,42o,32o,K8s-K2s,Q8s-Q2s,J7s-J2s,T6s-T2s,95s-92s,84s-82s,74s-72s,63s-62s,53s-52s,43s,42s,32s";
const chipK = computed(() => (table.game === "tourney" ? TOURNEY_CHIPS : 1));
const advOverrides = () => ({
  ...(table.game === "cash" && adv.rakePct > 0 ? { rake_pct: adv.rakePct, rake_cap: adv.rakeCap > 0 ? adv.rakeCap : 0 } : {}),
  ...(adv.turnLead.trim() ? { turn_lead: adv.turnLead.trim() } : {}), ...(adv.riverLead.trim() ? { river_lead: adv.riverLead.trim() } : {}),
  ...(adv.edits.length ? { tree_edits: [...adv.edits] } : {}), ...(adv.folded.some((r) => r.trim()) ? { folded_ranges: adv.folded.filter((r) => r.trim()) } : {}),
});
/** the spot as the tree editor needs it: everything but the hand-made changes */
const treeSpec = computed<StudySpec | null>(() => {
  if (pre.value.errors.length || spot.value.players.length !== 2 || board.value.length < 3 || spot.value.players.some((p) => !(pctOf(p.seat) > 0))) return null;
  const two = payload().two; if (!two) return null;
  const o = { ...two.overrides } as Record<string, unknown>; delete o.tree_edits; delete o.folded_ranges; delete o.icm;
  return { oop_range: two.res.oopRange, ip_range: two.res.ipRange, board: two.board.map(cardStr).join(""), pot: two.res.pot, stack: two.res.stack,
    oop_flop_bet: "", ip_flop_bet: "", turn_bet: "", river_bet: "", raise: "", allin_threshold: 1.5, accuracy_pct: 1, max_iter: 1, leaks: [], threads: 1, low_memory: false, freeze_rest: true, confidence: 1, ...o } as StudySpec;
});
const accuracyPct = ref(0.5);
const autoSizes = ref(false);
const sizing3 = ref("simple"); const later3 = ref("fast"); const ownTurn = ref(2); const ownRiver = ref(2);
const own3 = reactive({ flop: "66%", turn: "66%", bet: "33%, 75%", raise: "60%", max: 3 }); const acc3 = ref<number | "">("");
// flops default to the light tree and a card sample; later streets to fuller sizes and every card. A manual choice sticks.
const touched3 = ref(false);
watch(() => board.value.length, (n) => { if (touched3.value) return; sizing3.value = n <= 3 ? "simple" : "std"; later3.value = n <= 3 ? "fast" : "exact"; }, { immediate: true });
const rakePct = ref(0); const rakeCap = ref(0);

// tournament prize money (two-player pots): prizes, plus every stack not in the hand
const icmOn = ref(false); const icmPayouts = ref("50, 30, 20"); const icmExtra = ref("");
const bountyKind = ref<"none" | "ko" | "pko">("none"); const bountyText = ref(""); const bountyAdded = ref(0);
/** the bounties in the order of the players in the hand, with zeros allowed */
const bountyList = computed(() => bountyText.value.split(/[,\s]+/).filter(Boolean).map(Number));
/** what goes to the solver with the prizes: nothing when there are no bounties */
const bountyPart = computed(() => (bountyKind.value === "none" ? {} : { bounties: bountyList.value, bounty_paid_pct: bountyKind.value === "pko" ? 50 : 100, bounty_added_pct: bountyKind.value === "pko" ? Number(bountyAdded.value) || 0 : 0 }));
const numList = (t: string) => t.split(/[,\s]+/).map((x) => Number(x)).filter((x) => Number.isFinite(x) && x > 0);
const icmOthers = computed(() => [...pre.value.out.map((x) => x.behind), ...spot.value.left.map((x) => x.behind), ...numList(icmExtra.value)].filter((x) => x > 0));
const icmActive = computed(() => icmOn.value && table.game === "tourney" && (spot.value.players.length === 2 || spot.value.players.length === 3));
const icmProblem = computed(() => {
  if (!icmActive.value) return "";
  if (!numList(icmPayouts.value).length) return "Enter at least one prize.";
  if (icmOthers.value.length > 7) return "Prize money works with up to 7 players outside the hand. Combine or drop the smallest stacks.";
  if (!icmOthers.value.length) return "With nobody else left in the tournament, prize money and chips are the same game.";
  if (bountyKind.value !== "none") {
    const b = bountyList.value;
    if (b.length !== spot.value.players.length || b.some((x) => !(x >= 0))) return `Enter ${spot.value.players.length === 2 ? "two" : "three"} bounties, one for each player in the hand, in the order named.`;
    if (bountyKind.value === "pko" && !(Number(bountyAdded.value) >= 0 && Number(bountyAdded.value) <= 100)) return "The share counted runs from 0 to 100.";
  }
  return "";
});

const sprText = computed(() => {
  const b = spot.value.players.map((p) => p.behind); if (!b.length || !(pre.value.pot > 0)) return "–";
  const lo = Math.min(...b) / pre.value.pot, hi = Math.max(...b) / pre.value.pot;
  return Math.abs(hi - lo) < 0.05 ? lo.toFixed(1) : `${lo.toFixed(1)}–${hi.toFixed(1)}`;
});
const engineText = computed(() => (spot.value.players.length === 2 ? "Two-player solver, every card exact" : spot.value.players.length === 3 ? "Three-player solver" : "Pick who to keep in step 3"));
const stackNote = computed(() => {
  const ps = spot.value.players;
  if (ps.length === 2 && Math.abs(ps[0].behind - ps[1].behind) > 1e-9) return `Two-player solves use the shorter stack for both players: ${amt(Math.min(ps[0].behind, ps[1].behind))}. The extra chips could not be bet anyway.`;
  if (ps.length === 3 && new Set(ps.map((p) => p.behind)).size > 1) return "Stacks differ, so the solve includes side pots.";
  return "";
});
const problem = computed(() => {
  if (pre.value.errors.length) return pre.value.errors[0];
  const ps = spot.value.players;
  if (route.value.kind === "none") return route.value.text[0];
  if (ps.length > 3) return "Choose at most two opponents to keep in step 3.";
  if (ps.length < 2) return "Keep at least one opponent in step 3.";
  if (icmActive.value && icmProblem.value && icmOthers.value.length) return icmProblem.value;
  if (ps.some((p) => !(pctOf(p.seat) > 0))) return "Every player needs at least one hand in their range.";
  if (ps.length === 2 && board.value.length < 3) return "Pick the three flop cards in step 4.";
  if (ps.length === 2 && autoSizes.value && adv.edits.length) return "\"Pick the bet sizes for me\" changes the sizes your tree changes were made for. Turn one of the two off.";
  if (ps.length === 2 && adv.folded.some((r) => r.trim()) && icmActive.value && icmOthers.value.length) return "Folded players' cards cannot be combined with prize money. Clear one of the two.";
  if (ps.length === 3 && board.value.length < 3) return "Pick at least three board cards in step 4.";
  return "";
});

function payload(): { two?: Solve2; three?: Solve3 } {
  const ps = spot.value.players; const tourney = table.game === "tourney";
  const hab = ps.find((p) => p.seat === exploitSeat.value);
  const profile = hab ? PLAYER_TYPES.find((t) => t.id === hab.type)?.profile ?? "loose_rec" : null;
  const left = spot.value.left.length ? ` (${spot.value.left.map((p) => p.name).join(" and ")} left out; their chips stay in the pot.)` : "";
  if (ps.length === 2) {
    const k = tourney ? TOURNEY_CHIPS : 1; // tournament amounts go to the two-player screen in hundredths of a big blind
    const [oop, ip] = ps;
    return { two: {
      res: {
        heroIsOop: oop.hero, oopRange: edits[oop.seat], ipRange: edits[ip.seat], pot: Math.max(1, Math.round(pre.value.pot * k)),
        stack: Math.max(1, Math.round(Math.min(oop.behind, ip.behind) * k)), pfrIsOop: oop.raisedLast,
        description: pre.value.story + left, oopName: oop.name, ipName: ip.name,
      },
      format: tourney ? "hu" : "live", chips: k, board: [...board.value], profile, heroHand: heroHand.value, ...(practiceNext ? { practiceWorst: true } : {}), ...(preLine() ? { pre: preLine()! } : {}), line: board.value.length === 3 ? reviewLine(oop.seat, ip.seat, k) : undefined, autoSizes: autoSizes.value,
      overrides: { oop_flop_bet: oop.raisedLast ? sizes.pfrFlop : sizes.callerFlop, ip_flop_bet: oop.raisedLast ? sizes.callerFlop : sizes.pfrFlop, turn_bet: sizes.turn, river_bet: sizes.river, raise: sizes.raise, accuracy_pct: accuracyPct.value, min_bet: Math.max(1, Math.round(table.bb * k)), ...advOverrides(),
        ...(icmActive.value && icmOthers.value.length && numList(icmPayouts.value).length ? { icm: { payouts: numList(icmPayouts.value), oop_stack: Math.round(oop.behind * k), ip_stack: Math.round(ip.behind * k), others: icmOthers.value.map((x) => Math.round(x * k)), ...bountyPart.value } } : {}) },
    } };
  }
  return { three: {
    format: table.game, minBet: table.bb, names: ps.map((p) => p.name), ranges: ps.map((p) => edits[p.seat]), hero: ps.findIndex((p) => p.hero), pot: pre.value.pot, stacks: ps.map((p) => p.behind),
    board: [...board.value], rakePct: tourney ? 0 : rakePct.value, rakeCap: tourney ? 0 : rakeCap.value, habitSeat: hab ? ps.indexOf(hab) : -1, profile, sizingId: sizing3.value, ...(sizing3.value === "own" ? { own: { ...own3, max: Math.max(1, Math.min(6, Number(own3.max) || 3)) } } : {}), ...(Number(acc3.value) > 0 ? { accuracyPct: Number(acc3.value) } : {}), laterId: later3.value === "own" ? `t${board.value.length === 3 ? ownTurn.value : 0}r${ownRiver.value}` : later3.value,
    ...(heroHand.value ? { heroHand: heroHand.value } : {}),
    ...(board.value.length === 3 && reviewLine3(ps.map((p) => p.seat)) ? { line: reviewLine3(ps.map((p) => p.seat)) } : {}),
    ...(icmActive.value && icmOthers.value.length && numList(icmPayouts.value).length ? { icm: { payouts: numList(icmPayouts.value), others: [...icmOthers.value], ...bountyPart.value } } : {}),
  } };
}

// size and time of the spot as it stands, refreshed a moment after the last change
// flop report: the same two-player spot on a spread of flops
const reportOpen = ref(false); const reporting = ref(false);
const reportNames = computed(() => { const ps = spot.value.players; return { oop: ps[0]?.name ?? "", ip: ps[1]?.name ?? "", hero: ps.find((p) => p.hero)?.name ?? ps[0]?.name ?? "" }; });
const reportProblem = computed(() => (pre.value.errors.length ? pre.value.errors[0] : spot.value.players.some((p) => !edits[p.seat]?.trim()) ? "Give both players a range in step 3 first." : ""));
const reportSolve = (flop: number[]) => { const two = payload().two; if (!two) throw new Error("The flop report needs exactly two players."); return props.quickFlop({ ...two, profile: null }, flop); };
// a line from the heads-up preflop solver: set the table up and use its ranges as they are
const store = useStore();
const fromPreflop = ref("");
// Heads-up, the play before the flop is followed action by action on a solved chart (or a quick estimate where no chart
// exists yet), and the line's two ranges carry on to the flop. The seat-by-seat form stays one click away.
// Tournament heads-up follows the line unless told otherwise; a cash table starts seat by seat unless its stack has a no-ante chart
// with the line-follower one click away.
const byHandPick = ref<boolean | null>(null);
const byHand = computed({ get: () => byHandPick.value ?? (table.game !== "tourney" && !chartsAt(Math.round(table.startStack / table.bb)).some((c) => !c.ante)), set: (v: boolean) => { byHandPick.value = v; } });
const headsUpFlow = computed(() => table.size === 2 && !byHand.value);
const plainLine = (p: string) => p.replace(/SB/g, "Button").replace(/BB/g, "big blind").replace(/ > /g, ", ").replace(/raise ([\d.]+)/g, "raises to $1").replace(/\blimp\b/g, "limps").replace(/\bcheck\b/g, "checks").replace(/\bcall\b/g, "calls");
// match the table to a solved chart: an ante means a tournament table, none keeps the game as it is
function useChartSetup(ante: number, rake: boolean) {
  const bb = Math.round(table.startStack / table.bb);
  if (ante > 0) { if (table.game !== "tourney") setGame("tourney"); table.ante = "each"; table.startStack = bb; }
  else { if (table.game === "tourney") table.ante = "none"; if (!rake) adv.rakePct = 0; }
  setAllStacks();
}
async function onPreflopLine() { await nextTick(); await nextTick(); document.getElementById("board-step")?.scrollIntoView({ behavior: "smooth", block: "center" }); }
watch(() => store.preflopLine, async (l) => {
  if (!l) return;
  store.preflopLine = null;
  // a line followed inside this page keeps the table as it is set (its money units too); one sent from elsewhere sets the table up
  const keep = table.size === 2 && Math.round(table.startStack / table.bb) === l.stack && (l.ante > 0) === (table.ante !== "none");
  if (!keep) Object.assign(table, { game: "tourney", size: 2, sb: 0.5, bb: 1, ante: l.ante > 0 ? "each" : "none", startStack: l.stack });
  const unit = keep ? table.bb : 1;
  const mk = (seat: string): SeatInput => ({ seat, act: "fold", raiseTo: 0, reply: "call", stack: l.stack * unit, type: "solid" });
  const btn = mk("BTN"), bb = mk("BB"); let raised = false;
  for (const step of l.path.split(" > ")) {
    const [who, what, size] = step.split(" "); const x = who === "SB" ? btn : bb;
    if (what === "limp") x.act = "limp"; else if (what === "check") x.act = "limp";
    else if (what === "raise" && x.act === "raise") { x.reply = "raise"; x.replyTo = Number(size) * unit; }
    else if (what === "raise") { x.act = "raise"; x.raiseTo = Number(size) * unit; raised = true; }
    else if (what === "call") { if (x.act === "fold") x.act = raised ? "call" : "limp"; else x.reply = "call"; }
  }
  seats.splice(0, seats.length, btn, bb); hero.value = "BB";
  await nextTick(); await nextTick();
  edits.BTN = l.button; edits.BB = l.bigBlind; fromPreflop.value = l.path; hhOpen.value = false;
  chartSet.BTN = l.button; chartSet.BB = l.bigBlind;
}, { immediate: true });
// the ranges of a heads-up line belong to the heads-up table: at any other table size the button and big blind
// go back to the ranges suggested for their action, unless they were changed by hand since
const chartSet: Record<string, string> = {};
/** The plays before the flop of a heads-up tournament hand, as a solved chart names them. Nothing for other tables. */
function preLine(): PreLine | null {
  if (table.size !== 2 || !heroHand.value || (table.game === "cash" && rakePct.value > 0)) return null;
  const btn = seat("BTN"), bb = seat("BB"); if (!btn || !bb) return null;
  const unit = table.bb; const steps: PreStep[] = [];
  if (btn.act === "limp") {
    steps.push({ who: "SB", what: "limp" });
    if (bb.act === "raise") { steps.push({ who: "BB", what: "raise", size: bb.raiseTo / unit }); steps.push({ who: "SB", what: "call" }); }
    else steps.push({ who: "BB", what: "check" });
  } else if (btn.act === "raise") {
    steps.push({ who: "SB", what: "raise", size: btn.raiseTo / unit });
    if (bb.act === "raise") {
      steps.push({ who: "BB", what: "raise", size: bb.raiseTo / unit });
      if (btn.reply === "raise") { steps.push({ who: "SB", what: "raise", size: (btn.replyTo || bb.raiseTo * 2.3) / unit }); steps.push({ who: "BB", what: "call" }); }
      else steps.push({ who: "SB", what: "call" });
    }
    else steps.push({ who: "BB", what: "call" });
  } else return null;
  return { stack: table.startStack / unit, ante: table.ante === "none" ? 0 : 0.125, heroIsSB: hero.value === "BTN", steps };
}
watch(() => table.size, async (n) => {
  if (n === 2 || !fromPreflop.value) return;
  fromPreflop.value = "";
  await nextTick();
  for (const seat of ["BTN", "BB"]) {
    if (chartSet[seat] === undefined || edits[seat] !== chartSet[seat]) continue;
    const p = pre.value.players.find((x) => x.seat === seat);
    if (p) { edits[seat] = p.range; lastSuggested[seat] = p.range; } else delete edits[seat];
    delete chartSet[seat];
  }
});
// a pasted hand history fills the whole setup in
const hhOpen = ref(false); const hhText = ref(""); const hhError = ref(""); const hhNotes = ref<string[]>([]); const hhDone = ref(false);
const heroHand = ref("");
const hhSite = ref("");
const hhLater = ref<LaterStep[]>([]); const hhFlop = ref("");
/** The pasted hand's play after the flop, for the two players in the solve; nothing if anyone else acted or the flop was changed. */
function reviewLine(oopSeat: string, ipSeat: string, k: number): ReviewStep[] | undefined {
  if (!hhDone.value || !heroHand.value || !hhLater.value.length || board.value.slice(0, 3).join() !== hhFlop.value) return undefined;
  const out: ReviewStep[] = [];
  for (const st of hhLater.value) {
    if (st.kind === "card") { out.push({ kind: "card", card: st.card }); continue; }
    if (st.seat !== oopSeat && st.seat !== ipSeat) return undefined;
    out.push({ kind: "action", who: st.seat === oopSeat ? 0 : 1, verb: st.verb, to: Math.round(st.to * k * 100) / 100 });
  }
  return out;
}
/** The same for a three-player solve: `who` is the player's place in `seats`. */
function reviewLine3(seats: string[]) {
  if (!hhDone.value || !heroHand.value || !hhLater.value.length || board.value.slice(0, 3).join() !== hhFlop.value) return undefined;
  const out: Line3Step[] = [];
  for (const st of hhLater.value) {
    if (st.kind === "card") { out.push({ kind: "card", card: st.card }); continue; }
    const who = seats.indexOf(st.seat); if (who < 0) return undefined;
    out.push({ kind: "action", who, verb: st.verb, to: st.to });
  }
  return out;
}
// a whole session: pasted, or opened from a file (kept out of the text box, which is slow with megabytes of text)
const hhFile = ref(""); const hhFileText = ref("");
const hhSource = computed(() => hhFileText.value || hhText.value);
const session = ref<Session | null>(null); const sessionShown = ref(100); const sessionAt = ref(0);
const stats = ref<SessionStats | null>(null); const statsShown = ref(30);
type CountKey = "vpip" | "pfr" | "threeBet" | "foldTo3" | "sawFlop" | "cbet" | "foldToCbet" | "showdown";
const STAT_COLS: { key: CountKey & keyof PlayerStats; name: string; short: string; tip: string }[] = [
  { key: "vpip", name: "Played the hand", short: "VPIP", tip: "Called or raised before the flop, out of all hands dealt." },
  { key: "pfr", name: "Raised before the flop", short: "PFR", tip: "Raised before the flop, out of all hands dealt." },
  { key: "threeBet", name: "Re-raised a raise", short: "3-bet", tip: "Re-raised, out of the times they faced exactly one raise before the flop." },
  { key: "foldTo3", name: "Folded to a re-raise", short: "fold to 3-bet", tip: "Folded, out of the times they opened with a raise and were re-raised." },
  { key: "sawFlop", name: "Saw the flop", short: "", tip: "Still in the hand when the flop came, out of all hands dealt." },
  { key: "cbet", name: "Bet the flop after raising", short: "c-bet", tip: "Bet the flop, out of the times they made the last raise before the flop and nobody had bet the flop before them." },
  { key: "foldToCbet", name: "Folded to that bet", short: "fold to c-bet", tip: "Folded, out of the times they first faced a flop bet from the last raiser before the flop." },
  { key: "showdown", name: "Went to showdown", short: "WTSD", tip: "Reached the end of the river with another player still in, out of the hands where they saw the flop." },
];
function loadStats() { if (!stats.value && hhSource.value.trim()) { try { stats.value = sessionStats(hhSource.value); } catch { stats.value = null; } } }
async function openFile(e: Event) {
  const f = (e.target as HTMLInputElement).files?.[0]; (e.target as HTMLInputElement).value = "";
  if (!f) return;
  hhFileText.value = await f.text(); hhFile.value = `${f.name} (${Math.max(1, Math.round(f.size / 1024))} KB)`; hhText.value = "";
  await loadPasted();
}
async function loadPasted() {
  hhError.value = ""; hhNotes.value = []; hhDone.value = false; session.value = null; stats.value = null; statsShown.value = 30; sessionAt.value = 0; sessionShown.value = 100;
  let many = false;
  try { many = splitHands(hhSource.value).length > 1; } catch { /* one hand: let the reader explain */ }
  // a record that shows several players' cards: one of them has to be chosen as the player
  shown.value = dealtPlayers(hhSource.value);
  const several = shown.value.length > 1 && shown.value[0].hands + shown.value[1].hands > (many ? splitHands(hhSource.value).length : 1);
  if (!several) asPlayer.value = ""; else if (!shown.value.some((p) => p.name === asPlayer.value)) asPlayer.value = shown.value[0].name;
  if (!many) return loadHistory(hhSource.value);
  try { session.value = readSession(hhSource.value, asPlayer.value || undefined); loadLeaks(); } catch (e) { hhError.value = String((e as Error).message ?? e); }
}
// whose hands a file with several players' cards is read as
const shown = ref<{ name: string; hands: number }[]>([]); const asPlayer = ref("");
async function studyFromSession(h: SessionHand) { await loadHistory(h.text); if (hhDone.value) sessionAt.value = h.no; }
async function loadHistory(text: string) {
  hhError.value = ""; hhNotes.value = []; hhDone.value = false;
  try {
    const h = parseHandHistory(text, asPlayer.value || undefined);
    Object.assign(table, h.table);
    blindId.value = table.game === "cash" ? BLINDS.find((b) => b.sb === h.table.sb && b.bb === h.table.bb)?.id ?? "custom" : blindId.value;
    seats.splice(0, seats.length, ...h.seats);
    hero.value = h.hero;
    await nextTick();
    board.value = [...h.board]; heroHand.value = h.heroHand; hhNotes.value = h.notes; hhSite.value = h.site; hhDone.value = true;
    hhLater.value = h.later; hhFlop.value = h.board.join();
  } catch (e) { hhError.value = String((e as Error).message ?? e); }
}
watch(() => [hero.value, seats.map((x) => x.act).join()], () => { if (!hhDone.value) heroHand.value = ""; });
const estimate = reactive<Preview>({ text: "", problem: "", slow: "", mb: 0 });
const estimating = ref(false); // the size on screen is for the spot as it was a moment ago
let estTimer: number | undefined; let estToken = 0;
watch(() => (problem.value ? "" : JSON.stringify(payload())), (key) => {
  window.clearTimeout(estTimer); const token = ++estToken;
  if (!key) { estimate.text = ""; estimate.problem = ""; estimate.slow = ""; estimating.value = false; return; }
  estimating.value = true;
  estTimer = window.setTimeout(async () => {
    const p = payload();
    const r = p.two ? await props.preview2(p.two) : await props.preview3(p.three!);
    if (token === estToken) { estimating.value = false; estimate.text = r.text; estimate.problem = r.problem; estimate.slow = r.slow ?? ""; estimate.mb = r.mb ?? 0; }
  }, 500);
}, { immediate: true });

// ---- the setup as one value: remembered between sessions, saved by name, listed after each solve
const mineOpen = ref(false); const setupName = ref("");
interface Setup { v: 1; table: TableSetup; blindId: string; seats: SeatInput[]; hero: string; keep: string[]; edits: Record<string, string>; board: number[]; exploitSeat: string;
  sizes: typeof sizes; adv: typeof adv; accuracyPct: number; autoSizes: boolean; sizing3: string; later3: string; touched3: boolean; own3?: typeof own3; acc3?: number | ""; ownLater?: [number, number]; rakePct: number; rakeCap: number; icmOn: boolean; bountyKind?: string; bountyText?: string; bountyAdded?: number; icmPayouts: string; icmExtra: string }
const snapshot = (): Setup => JSON.parse(JSON.stringify({ v: 1, table, blindId: blindId.value, seats, hero: hero.value, keep: keep.value, edits, board: board.value, exploitSeat: exploitSeat.value,
  sizes, adv, accuracyPct: accuracyPct.value, autoSizes: autoSizes.value, sizing3: sizing3.value, later3: later3.value, touched3: touched3.value, own3, acc3: acc3.value, ownLater: [ownTurn.value, ownRiver.value], rakePct: rakePct.value, rakeCap: rakeCap.value,
  icmOn: icmOn.value, icmPayouts: icmPayouts.value, icmExtra: icmExtra.value, bountyKind: bountyKind.value, bountyText: bountyText.value, bountyAdded: bountyAdded.value }));
let restoring = false;
async function restore(d: unknown): Promise<boolean> {
  const x = d as Partial<Setup> | null;
  if (!x || x.v !== 1 || !x.table || !Array.isArray(x.seats) || !x.seats.length || x.seats.some((q) => !q || typeof q.seat !== "string" || typeof q.act !== "string")) return false;
  restoring = true;
  try {
    Object.assign(table, x.table); blindId.value = x.blindId ?? blindId.value;
    seats.splice(0, seats.length, ...x.seats); hero.value = x.hero ?? hero.value;
    // every player needs a range before the next draw, also when this runs before the page is first shown
    for (const p of pre.value.players) { if (edits[p.seat] === undefined) edits[p.seat] = x.edits?.[p.seat] ?? p.range; }
    await nextTick(); await nextTick();
    if (Array.isArray(x.keep)) keep.value = [...x.keep];
    await nextTick();
    for (const [k, v] of Object.entries(x.edits ?? {})) edits[k] = v;
    touched3.value = !!x.touched3;
    board.value = Array.isArray(x.board) ? [...x.board] : board.value;
    if (x.sizes) Object.assign(sizes, x.sizes);
    if (x.adv) Object.assign(adv, x.adv);
    accuracyPct.value = x.accuracyPct ?? 0.5; autoSizes.value = !!x.autoSizes;
    rakePct.value = x.rakePct ?? 0; rakeCap.value = x.rakeCap ?? 0;
    icmOn.value = !!x.icmOn; icmPayouts.value = x.icmPayouts ?? icmPayouts.value; icmExtra.value = x.icmExtra ?? "";
    bountyKind.value = x.bountyKind === "ko" || x.bountyKind === "pko" ? x.bountyKind : "none"; bountyText.value = x.bountyText ?? ""; bountyAdded.value = Number(x.bountyAdded) || 0;
    await nextTick();
    if (x.sizing3) sizing3.value = x.sizing3; if (x.later3) later3.value = x.later3; if (x.own3) Object.assign(own3, x.own3); acc3.value = x.acc3 ?? ""; if (x.ownLater) [ownTurn.value, ownRiver.value] = x.ownLater;
    exploitSeat.value = x.exploitSeat ?? "";
    heroHand.value = ""; hhDone.value = false; fromPreflop.value = "";
    return true;
  } catch { return false; }
  finally { await nextTick(); restoring = false; }
}
function keepSetup() { saveSetup(setupName.value, snapshot()); setupName.value = ""; }
async function useSetup(x: SavedSetup) { if (await restore(x.data)) mineOpen.value = false; }
// open the way it was left, unless another page is handing a spot over
if (!store.preflopLine) void restore(lastSetup.read());
let keepTimer: number | undefined;
watch(() => JSON.stringify(snapshot()), (key) => { setupKey.value = key; if (restoring) return; window.clearTimeout(keepTimer); keepTimer = window.setTimeout(() => lastSetup.write(snapshot()), 800); });

// the setup as plain text, for another solver or a note; ranges are in the text form most solvers read
const setupCopied = ref("");
async function copySetup() {
  const ps = spot.value.players; const two = ps.length === 2;
  const lines = [
    pre.value.story,
    `Board: ${boardCards.value.join(" ")}`,
    `Pot: ${amt(pre.value.pot)}`,
    ...ps.map((p, i) => `${i + 1}. ${p.name} (acts ${["first", "second", "third"][i]} after the flop), ${amt(p.behind)} behind\n   Range: ${edits[p.seat] ?? ""}`),
    ...(two ? [`Flop bets: raiser ${sizes.pfrFlop}; caller ${sizes.callerFlop}`, `Turn bets: ${sizes.turn}`, `River bets: ${sizes.river}`, `Raises: ${sizes.raise}`,
      ...(adv.turnLead.trim() ? [`Turn leads: ${adv.turnLead}`] : []), ...(adv.riverLead.trim() ? [`River leads: ${adv.riverLead}`] : []),
      ...(table.game === "cash" && adv.rakePct > 0 ? [`Rake: ${adv.rakePct}%${adv.rakeCap > 0 ? `, cap $${adv.rakeCap}` : ""}`] : [])] : []),
  ];
  try { await navigator.clipboard.writeText(lines.join("\n")); setupCopied.value = "Copied"; } catch { setupCopied.value = "Could not reach the clipboard"; }
  window.setTimeout(() => { setupCopied.value = ""; }, 2000);
}

// a spot that does not fit: the cheapest cut is one bet size a street
const firstSize = (t: string) => t.split(",")[0].trim();
const canShrink = computed(() => (spot.value.players.length === 3 ? sizing3.value !== "simple" || later3.value !== "fast" : [sizes.pfrFlop, sizes.callerFlop, sizes.turn, sizes.river].some((t) => t.includes(",")) || autoSizes.value));
function shrink() {
  if (spot.value.players.length === 3) { touched3.value = true; sizing3.value = "simple"; later3.value = "fast"; return; }
  sizes.pfrFlop = firstSize(sizes.pfrFlop); sizes.callerFlop = firstSize(sizes.callerFlop); sizes.turn = firstSize(sizes.turn); sizes.river = firstSize(sizes.river); autoSizes.value = false;
}

// solving stays on this page; the result opens when it is ready
const solving = ref<"" | "two" | "three">("");
const runError = ref("");
const progress = ref<[number, number, number, number]>([0, 0, 1, 100]);
const elapsed = ref(0);
const withHabit = ref(false);
const progressPct = computed(() => Math.min(100, Math.round((progress.value[1] / Math.max(1, progress.value[2])) * 100)));
const elapsedText = computed(() => (elapsed.value < 60 ? `${elapsed.value}s` : `${Math.floor(elapsed.value / 60)}m ${elapsed.value % 60}s`));
const phaseText = computed(() => (!withHabit.value ? "Solving…" : progress.value[0] >= 2 ? "Step 2 of 2: your best counter to the habit" : "Step 1 of 2: balanced play"));
const stopEarly = () => (solving.value === "two" ? studyCancel() : mwCancel());
// what the solve is doing, in words, and how far along it is
const stopping = ref(false);
function stopNow() { stopping.value = true; void stopEarly(); }
let first = { step: 0, gap: 0 }; let last = { step: 0, gap: 0 }; const solvePct = ref(0);
const gapAt = ref(0); // three players: the step at which the gap on show was measured (it is measured at widening intervals)
const targetGap = computed(() => (solving.value === "two" ? accuracyPct.value : 0));
const stageText = computed(() => {
  const [, step, , gap] = progress.value;
  if (stopping.value) return "Finishing the step under way, then opening what there is.";
  if (step === 0) return "Building the tree of every line and setting up the ranges…";
  if (gap >= 100) return `Step ${step}. Measuring how close to balanced play it is…`;
  const stale = gapAt.value > 0 && step - gapAt.value >= 5;
  return `Step ${step}. Within ${gap.toFixed(2)}% of the pot of balanced play${stale ? ` when last measured, at step ${gapAt.value}` : ""}${targetGap.value ? `; it stops at ${targetGap.value}%` : ""}.`;
});
watch(() => [solving.value, progress.value, elapsed.value] as const, ([on, g]) => {
  if (!on) { first = { step: 0, gap: 0 }; last = { step: 0, gap: 0 }; solvePct.value = 0; stopping.value = false; report("builder", null); return; }
  if (g[1] === 0 || g[1] < first.step) { first = { step: 0, gap: 0 }; last = { step: 0, gap: 0 }; solvePct.value = 0; } // a new solve, or the second of two
  const read = g[1] > 0 && g[3] !== 100; // 100 stands for "no reading yet"
  const readAt = gapAt.value > 0 ? gapAt.value : g[1];
  if (!first.gap && read) first = { step: readAt, gap: g[3] };
  if (read && g[3] !== last.gap) last = { step: readAt, gap: g[3] }; // the reading is taken every few steps and stands until the next
  solvePct.value = Math.max(solvePct.value, solvePercent(first, last, g[1], targetGap.value, g[2]));
  const what = leaksRunning.value ? `Leak finder, hand ${leakAt.value} of ${leakGoal.value}` : queueRunning.value ? "Queue" : "Solving";
  report("builder", { label: what, pct: solvePct.value, clock: elapsedText.value, detail: stageText.value, view: "builder", open: () => void showSolving() });
});
// The page can be changed while a solve runs. The setup the solve started from is kept, so a click on the solve in the
// menu bar comes back to it; the spot that was being set up meanwhile is put aside, one click away.
const solvingSetup = ref<Setup | null>(null);
const draftAside = ref<Setup | null>(null);
const setupKey = ref("");
const elsewhere = computed(() => !!solving.value && !!solvingSetup.value && setupKey.value !== JSON.stringify(solvingSetup.value));
async function showSolving() {
  if (!solvingSetup.value || !elsewhere.value || leaksRunning.value || queueRunning.value) return;
  draftAside.value = snapshot();
  await restore(solvingSetup.value); setupKey.value = JSON.stringify(snapshot());
}
async function backToDraft() { const d = draftAside.value; draftAside.value = null; if (d) await restore(d); }
/** Solves the spot on screen. With `saveAs` the result is also saved to the library and the page stays here. */
async function solveNow(saveAs?: string): Promise<{ ok: boolean; error: string }> {
  if (solving.value) return { ok: false, error: "A solve is already running." };
  if (problem.value || estimate.problem) return { ok: false, error: problem.value || estimate.problem };
  const p = payload(); const kind = p.two ? "two" : "three"; const snap = snapshot();
  solvingSetup.value = snap; setupKey.value = JSON.stringify(snap);
  solving.value = kind; runError.value = ""; progress.value = [0, 0, 1, 100]; withHabit.value = !!(p.two?.profile || (p.three && p.three.habitSeat >= 0));
  const began = Date.now(); elapsed.value = 0;
  const timer = window.setInterval(async () => {
    elapsed.value = Math.round((Date.now() - began) / 1000);
    try { const g = kind === "two" ? await studyProgress() : await mwProgress(); gapAt.value = kind === "three" ? (g as number[])[4] ?? 0 : 0; progress.value = [g[0], g[1], g[2] || 1, g[3] > 1e5 || g[1] === 0 ? 100 : g[3]]; } catch { /* keep the last reading */ }
  }, 400);
  let out = { ok: false, error: "" };
  try {
    const r = p.two ? await props.run2(p.two, saveAs) : await props.run3(p.three!, saveAs);
    out = { ok: r.ok, error: r.ok ? "" : r.error || "The solve was stopped before it produced a result." };
    if (r.ok) { noteRecent(spotName(), snap); if (!saveAs) emit("done", kind === "two" ? "guided" : "threeway"); }
  } catch (e) { out = { ok: false, error: String((e as Error).message ?? e) }; }
  finally { window.clearInterval(timer); solving.value = ""; if (!saveAs) void solveFinished((Date.now() - began) / 1000, out.ok); }
  return out;
}
const spotName = () => `${pre.value.story} ${boardCards.value.map((c) => (c[0] === "T" ? "10" : c[0]) + SUIT_SYMBOL[c[1]]).join(" ")}`.trim();
async function go() { const r = await solveNow(); runError.value = r.error; }

// ---- the queue: setups lined up to be solved one after another, each saved to the library
const queueOpen = ref(false); const queueRunning = ref(false); let queueStop = false;
const waiting = computed(() => user.queue.filter((q) => q.state === "waiting").length);
function addToQueue() { user.queue = [...user.queue, { name: spotName(), data: snapshot(), state: "waiting", note: "" }]; queueOpen.value = true; }
const settle = (ms: number) => new Promise((r) => window.setTimeout(r, ms));
async function runQueue() {
  if (queueRunning.value || solving.value) return;
  queueRunning.value = true; queueStop = false; const mine = snapshot(); const began = Date.now(); let saved = 0;
  try {
    for (const q of user.queue) {
      if (queueStop) break;
      if (q.state !== "waiting") continue;
      q.state = "solving"; q.note = "";
      if (!(await restore(q.data))) { q.state = "skipped"; q.note = "This setup could not be read."; continue; }
      await nextTick();
      if (leakSimple.value && canShrink.value) shrink(); // one bet size a street: a deep pot then fits, and a review asks less of the tree than a study does
      const outside = addHeldHand(); // a hand played from outside the suggested range still has to be in the solve to be priced
      await settle(1500); // the size estimate for the spot now on screen
      if (problem.value || estimate.problem) { q.state = "skipped"; q.note = problem.value || estimate.problem; continue; }
      if (estimate.slow && !memory.allowSlow) { q.state = "skipped"; q.note = "Bigger than the free memory. Tick “Solve anyway” before running the queue to include it."; continue; }
      const r = await solveNow(q.name);
      if (r.ok) { q.state = "saved"; q.note = "Saved to the library."; saved++; } else if (queueStop) { q.state = "waiting"; q.note = "Stopped."; } else { q.state = "failed"; q.note = r.error; }
    }
  } finally {
    await restore(mine);
    queueRunning.value = false;
    void solveFinished((Date.now() - began) / 1000, saved > 0);
  }
}
function stopQueue() { queueStop = true; stopEarly(); }

// ---- the leak finder: the session's hands solved one after another, each decision after the flop priced
const leakMaxMb = ref(1000);
const leakSimple = ref(true);
const RANKS = "AKQJT98765432";
let heldUndo: { seat: string; before: string } | null = null;
/** The range goes back to what it was, so the next hand starts from that seat's suggested range again. */
function undoHeldHand() { if (heldUndo) { edits[heldUndo.seat] = heldUndo.before; heldUndo = null; } }
/** The held hand's class ("ATs"), added to the player's range when it is missing; returns the class when it was added. */
function addHeldHand(): string {
  const c = heroHand.value; if (c.length !== 4) return "";
  const [a, b] = RANKS.indexOf(c[0]) <= RANKS.indexOf(c[2]) ? [c.slice(0, 2), c.slice(2)] : [c.slice(2), c.slice(0, 2)];
  const cls = a[0] === b[0] ? a[0] + b[0] : a[0] + b[0] + (a[1] === b[1] ? "s" : "o");
  const seat = spot.value.players.find((p) => p.hero)?.seat; if (!seat) return "";
  const now = edits[seat] ?? "";
  if ((parseRange(now).weights.get(cls) ?? 0) > 0) return "";
  heldUndo = { seat, before: now };
  edits[seat] = now.trim() ? `${now.replace(/,\s*$/, "")},${cls}` : cls;
  return cls;
}
const leaks = ref<LeakHand[]>([]); const leakCount = ref(10); const leaksRunning = ref(false); let leakStop = false;
const leakAt = ref(0); const leakGoal = ref(0); const leakError = ref(""); const leakBegan = ref(0); const leakNow = ref(0);
const leakSum = computed(() => (leaks.value.length ? summarise(leaks.value) : null));
const bb1 = (x: number) => `${x >= 9.95 ? x.toFixed(0) : x >= 0.95 || x === 0 ? x.toFixed(1) : x.toFixed(2)} bb`;
/** results are kept per record and player, so a run can be stopped and gone on with later */
const leakKey = () => { const t = hhSource.value; let h = 0; for (let i = 0; i < t.length; i += Math.max(1, Math.floor(t.length / 5000))) h = (h * 31 + t.charCodeAt(i)) | 0; return `pontiac.leaks.${t.length}.${h >>> 0}.${asPlayer.value}`; };
function loadLeaks() { try { const v = JSON.parse(localStorage.getItem(leakKey()) ?? "[]"); leaks.value = Array.isArray(v) ? v : []; } catch { leaks.value = []; } leakError.value = ""; }
function keepLeaks() { try { localStorage.setItem(leakKey(), JSON.stringify(leaks.value)); } catch { /* storage full: kept until the page closes */ } }
function clearLeaks() { leaks.value = []; try { localStorage.removeItem(leakKey()); } catch { /* nothing kept */ } }
const leakTodo = computed(() => { const s = session.value; if (!s) return []; const done = new Set(leaks.value.map((h) => h.no)); const n = Math.max(0, Math.round(Number(leakCount.value) || 0)); const pick = n ? s.hands.slice(0, n) : s.hands; return pick.filter((h) => !done.has(h.no)); });
const leaksLeft = computed(() => leakTodo.value.length);
const clock = (s: number) => (s < 60 ? `${s}s` : s < 3600 ? `${Math.floor(s / 60)}m ${String(s % 60).padStart(2, "0")}s` : `${Math.floor(s / 3600)}h ${String(Math.floor((s % 3600) / 60)).padStart(2, "0")}m`);
const leakClock = computed(() => clock(Math.max(0, Math.round((leakNow.value - leakBegan.value) / 1000))));
const leakPace = computed(() => {
  const done = leaks.value.filter((h) => h.state === "done" && h.secs > 0); const left = leakGoal.value - leakAt.value + 1;
  if (!done.length) return "The first hand shows how long each one takes on this computer.";
  const avg = done.reduce((a, h) => a + h.secs, 0) / done.length;
  return `About ${clock(Math.round(avg))} a hand so far, so roughly ${clock(Math.round(avg * left))} for the ${left} still to do.`;
});
async function runLeaks() {
  if (leaksRunning.value || solving.value || queueRunning.value || !session.value) return;
  const todo = [...leakTodo.value]; if (!todo.length) return;
  leaksRunning.value = true; leakStop = false; leakError.value = ""; leakGoal.value = todo.length; leakBegan.value = Date.now(); leakNow.value = Date.now();
  const mine = snapshot(); const tick = window.setInterval(() => (leakNow.value = Date.now()), 1000); let done = 0;
  try {
    for (const [i, h] of todo.entries()) {
      if (leakStop) break;
      leakAt.value = i + 1;
      const row: LeakHand = { no: h.no, cards: h.heroHand, board: h.board, players: h.players, state: "skipped", note: "", secs: 0, rows: [], stopped: null };
      undoHeldHand();
      await loadHistory(h.text);
      if (!hhDone.value) { row.note = hhError.value || "This hand could not be read."; hhError.value = ""; leaks.value.push(row); keepLeaks(); continue; }
      await nextTick();
      if (leakSimple.value && canShrink.value) shrink(); // one bet size a street: a deep pot then fits, and a review asks less of the tree than a study does
      const outside = addHeldHand(); // a hand played from outside the suggested range still has to be in the solve to be priced
      await settle(1500); // the size estimate for the spot now on screen
      if (problem.value || estimate.problem) { row.note = problem.value || estimate.problem; leaks.value.push(row); keepLeaks(); continue; }
      if (estimate.slow && !memory.allowSlow) { row.note = "Bigger than the free memory."; leaks.value.push(row); keepLeaks(); continue; }
      if (Number(leakMaxMb.value) > 0 && (estimate.mb ?? 0) > Number(leakMaxMb.value)) { row.note = `Left out: its solve needs about ${estimate.mb! >= 1024 ? (estimate.mb! / 1024).toFixed(1) + " GB" : Math.round(estimate.mb!) + " MB"}, over the limit chosen.`; leaks.value.push(row); keepLeaks(); continue; }
      const p = payload(); const kind = p.two ? "two" : "three";
      if ((p.two && !p.two.line?.length) || (p.three && !p.three.line?.length)) { row.note = "No play after the flop that the solve can follow."; leaks.value.push(row); keepLeaks(); continue; }
      solving.value = kind; withHabit.value = false; progress.value = [0, 0, 1, 100];
      const began = Date.now(); elapsed.value = 0;
      const timer = window.setInterval(async () => {
        elapsed.value = Math.round((Date.now() - began) / 1000);
        try { const g = kind === "two" ? await studyProgress() : await mwProgress(); gapAt.value = kind === "three" ? (g as number[])[4] ?? 0 : 0; progress.value = [g[0], g[1], g[2] || 1, g[3] > 1e5 || g[1] === 0 ? 100 : g[3]]; } catch { /* keep the last reading */ }
      }, 400);
      let out: ReviewOutcome;
      try { out = p.two ? await props.review2(p.two) : await props.review3(p.three!); }
      catch (e) { out = { ok: false, error: String((e as Error).message ?? e), rows: [], startPot: 0, stopped: null, secs: 0 }; }
      finally { window.clearInterval(timer); solving.value = ""; }
      row.secs = out.secs;
      if (leakStop && !out.ok) break; // stopped in the middle of this hand: it is not recorded, so it is done again next time
      if (out.ok && outside) row.note = `${outside} is not in the range suggested for this seat; it was added for the review.`;
      if (out.ok) { row.state = "done"; row.rows = toBb(out, pre.value.pot / (table.game === "cash" ? table.bb : 1)); row.stopped = out.stopped; done++;
        // a heads-up hand that a solved chart covers: its plays before the flop join the report
        if (p.two?.pre && p.two.heroHand) { try { const pr = await reviewPreflop(p.two.pre, p.two.heroHand); if (pr) row.rows = [...preRows(pr.rows), ...row.rows]; } catch { /* the hand is reported without them */ } }
      } else { row.state = "failed"; row.note = out.error; }
      leaks.value.push(row); keepLeaks();
    }
  } catch (e) { leakError.value = String((e as Error).message ?? e); }
  finally {
    window.clearInterval(tick); heldUndo = null;
    await restore(mine);
    leaksRunning.value = false;
    void solveFinished((Date.now() - leakBegan.value) / 1000, done > 0);
  }
}
function stopLeaks() { leakStop = true; stopEarly(); }
async function studyLeak(no: number) { const h = session.value?.hands.find((x) => x.no === no); if (h) await studyFromSession(h); }
/** One click from a costly decision to practising it: the hand is solved the way the report solved it, and Practice
 *  opens at the costliest decision with the cards held, dealt again and again against new cards for the other player. */
async function practiceLeak(no: number) {
  const h = session.value?.hands.find((x) => x.no === no); if (!h || solving.value || leaksRunning.value || queueRunning.value) return;
  runError.value = "";
  await studyFromSession(h); if (!hhDone.value) return;
  await nextTick();
  if (leakSimple.value && canShrink.value) shrink();
  addHeldHand(); heldUndo = null;
  await settle(1500);
  if (problem.value || estimate.problem) { runError.value = problem.value || estimate.problem; return; }
  if (estimate.slow && !memory.allowSlow) { runError.value = "This hand's solve is bigger than the free memory. It is set up below: tick “Solve anyway” and solve it, then open Practice from the review."; return; }
  practiceNext = true;
  try { await go(); } finally { practiceNext = false; }
}
</script>

<style scoped>
.btn-quiet { @apply px-3 py-1.5 rounded-lg border border-rule bg-surface text-sm font-bold hover:border-felt disabled:opacity-50; }
.pill { @apply px-3 py-1.5 rounded-full border border-rule bg-surface text-sm hover:border-felt transition-colors whitespace-nowrap; }
.pill-on { @apply border-felt bg-felt text-onfelt hover:border-felt; }
.field { @apply flex flex-col text-sm gap-1 font-bold; }
.lbl { @apply text-sm font-bold mb-1; }
.input { @apply rounded-md border-rule text-sm font-normal focus:border-felt focus:ring-felt; }
.hint { @apply text-sm text-muted; }
.panel { @apply bg-surface rounded-xl border border-rule p-4; }
.step-title { @apply font-display font-extrabold text-lg flex items-center gap-2; }
.step-num { @apply inline-flex items-center justify-center w-7 h-7 rounded-full bg-ink text-white text-sm; }
.seat { @apply rounded-lg border p-2.5 transition-colors; }
.seat-in { @apply bg-surface border-ink/40; }
.seat-out { @apply bg-paper border-rule; }
.seat-out select:first-of-type { @apply text-muted font-normal; }
.seat-me { @apply border-felt bg-felt-light ring-1 ring-felt; }
.me-btn { @apply shrink-0 px-2 py-0.5 rounded-full border border-rule bg-surface text-[11px] font-bold hover:border-felt whitespace-nowrap; }
.me-on { @apply bg-felt border-felt text-onfelt; }
.route { @apply rounded-lg border p-3; }
.route-ok { @apply border-felt bg-felt-light; }
.route-warn { @apply border-mine bg-mine-light; }
.route-none { @apply border-rule bg-paper; }
.keep { @apply flex items-start gap-2 rounded-lg border border-rule bg-surface p-2 text-sm cursor-pointer; }
.keep-on { @apply border-felt; }
.deck-btn { @apply h-9 rounded border border-rule bg-surface text-sm font-bold font-display hover:border-felt disabled:opacity-30 disabled:hover:border-rule; }
.mini { @apply rounded p-0.5 -m-0.5 hover:ring-2 hover:ring-felt cursor-pointer; }
.stat { @apply rounded-lg bg-paper px-2 py-1.5 text-center; }
.stat dt { @apply text-[11px] text-muted; }
.stat dd { @apply font-display font-extrabold tabular-nums; }
.btn-solve { @apply w-full py-3 rounded-lg bg-felt text-onfelt text-lg font-bold hover:opacity-90 disabled:opacity-40; }
button:focus-visible, input:focus-visible, select:focus-visible, textarea:focus-visible { @apply outline-none ring-2 ring-felt ring-offset-1; }
</style>
