<template>
  <div class="h-full overflow-hidden bg-paper text-ink font-body">
    <div class="mx-auto h-full flex flex-col" :class="[step === 'results' ? 'pt-1.5 pb-1.5' : 'pt-3 pb-3', step === 'results' ? 'max-w-[2400px]' : 'max-w-[1180px]', narrow || step === 'results' ? 'px-3' : 'px-6']">
      <!-- nothing solved yet -->
      <div v-if="step === 'setup'" class="max-w-xl mx-auto mt-24 text-center">
        <h1 class="font-display font-extrabold text-2xl">No result yet</h1>
        <p class="text-muted mt-2">This page shows a solved spot: what each player does, hand by hand. Set a spot up first and it opens here when the solve finishes.</p>
        <button class="btn-solve mt-5 !w-auto px-6" @click="emit('new')">Study a spot</button>
      </div>

      <!-- ================= RESULTS: laid out like the two-player result; the page never scrolls, each column scrolls on its own ================= -->
      <Practice v-if="step === 'results' && node && summary && practiceOn" :engine="pEngine" :story="spotTitle" :session-key="`3:${spotTitle}:${startPot}`" :which="which === 'locked' && summary.locked ? 'locked' : 'base'" :locked-name="summary.locked ? (setRows.find((x) => x.id === curSet)?.name || 'the locked solve') : ''" :locked-accuracy-pct="Math.max(0, ...(summary.locked_gain_pct ?? [0]))" :accuracy-pct="Math.max(0, ...(summary.base_gain_pct ?? [0]))" :start="history" :can-start-here="node.kind === 'player' && history.length > 0" :names="players.map((p) => p.name)" :hero-default="hero" :fmt="money" :cost-fmt="prizeCost ?? money1" :basis="summary.icm ? 'Solved for prize money: a play is graded by what it does to the share of the prize pool, not to chips.' : ''" :chips-per-bb="solvedScale > 1 ? solvedScale : 1" :start-pot="startPot" :narrow="narrow" :active="active" :hand="myHand" @close="practiceOn = false" />
      <div v-if="step === 'results' && node && summary && !practiceOn" class="flex-1 min-h-0 flex flex-col">
        <!-- which solve is on screen -->
        <div v-if="summary.locked || lockSets.length" class="shrink-0 rounded-lg border border-mine bg-mine-light px-3 py-1.5">
          <LockSetBar :sets="setRows" :cur="curSet" :view="which" :busy="setsBusy || relocking" :can-add="!setsFull" @normal="setWhich('base')" @pick="pickSet" @add="newSet" />
        </div>

        <!-- line so far -->
        <ActionBar class="mt-1 shrink-0" :start="['Flop', 'Turn', 'River'][startLen - 3]" :board="node.board" :compact="narrow" :pre="spotTitle" pre-title="Three players" :pre-lines="startLines" :steps="steps" :now="nowText" :pot="money(node.pot)" @goto="goto">
          <template #before>
            <button v-if="!narrow" class="btn-quiet shrink-0 self-center" @click="newSpot">New spot</button>
            <button v-if="!summary.icm || summary.icm.pct_per_chip" class="btn-quiet shrink-0 self-center" title="Play hands through this solve: the other two players play as the solve does, and every decision is priced" :disabled="relocking" @click="startPot = rootPot(); practiceOn = true">Practice</button>
            <h1 class="sr-only" :title="spotTitle">{{ spotTitle }}</h1>
          </template>
          <template #after>
            <div class="self-center text-right leading-tight text-xs text-muted">
              <div class="whitespace-nowrap cursor-help" :title="`${summary.cancelled ? 'Stopped early, accurate' : 'Accurate'} to within ${worstGain.toFixed(2)}% of the pot: the most any one player could gain by changing only their own play. Solved in ${(which === 'base' ? summary.base_secs : summary.locked_secs).toFixed(0)}s.`"><b class="text-ink">±{{ worstGain.toFixed(2) }}%</b> · {{ (which === "base" ? summary.base_secs : summary.locked_secs).toFixed(0) }}s<template v-if="summary.cancelled"> · stopped</template></div>
              <div v-if="furthering" class="font-bold whitespace-nowrap" role="status">further: step {{ progress[1] }}</div>
            </div>
            <div class="self-center flex flex-col items-stretch gap-1 relative">
              <button class="btn-mini" :disabled="saveState === 'busy'" title="Keeps this solve, so it opens again without solving." @click="saveSpot">{{ saveState === "done" ? "Saved ✓" : "Save to library" }}</button>
              <button class="btn-mini" @click="notebookOpen = true">Notebook<span v-if="notebook.length" class="ml-1 inline-flex min-w-[1rem] justify-center rounded-full bg-felt text-onfelt text-[10px] px-1">{{ notebook.length }}</span></button>
              <p v-if="saveError" class="absolute right-0 top-full mt-1 z-30 rounded-lg border border-danger bg-surface px-2 py-1 text-xs font-bold text-danger whitespace-nowrap">{{ saveError }}</p>
            </div>
          </template>
          <span v-if="node.exact" class="self-center ml-2 text-xs font-bold bg-felt-light border border-felt rounded px-1.5 py-0.5 whitespace-nowrap" title="This turn card was solved on its own with every river card, starting from the ranges the flop solve sends here">exact turn solve</span>
        </ActionBar>

        <div class="res-grid mt-1.5 flex-1 min-h-0" :class="[wide ? 'res-wide' : '', slow ? 'stale' : '']" :aria-busy="slow">
          <!-- left: the chart, or the card to deal -->
          <div class="res-col">
            <div class="bg-surface rounded-xl border border-rule p-3">
              <template v-if="node.kind === 'player'">
                <div class="flex items-center justify-between gap-2 flex-wrap">
                  <h3 class="text-sm font-bold">{{ players[node.player].name }}'s hands <InfoTip text="The fill height shows how much of each hand is still in the range here. A sliver means that hand rarely reaches this point. A dot in the corner marks squares where the suits play differently; click one to see each suit." /></h3>
                  <ChartMode v-model="chartMode" />
                  <ActionKey v-model="soloAct" :actions="node.actions.map((x) => actionText(x))" :colors="colors" />
                </div>
                <p v-if="soloNote" class="mt-2 text-sm rounded-lg border border-rule bg-paper px-2.5 py-1.5" role="status">{{ soloNote }} <button class="font-bold text-accent underline" @click="soloAct = null">Show every action</button></p>
                <div class="mt-2">
                  <HandGrid :grid="node.grid" :colors="colors" :values="node.has_ev" :selected="selected" :mine="node.player === heroSolved ? myCell : null" :marks="suitMarks" :mode="node.has_ev ? chartMode : chartMode === 'ev' ? 'strategy' : chartMode" :fmt-ev="money" :lit="shownLit ?? undefined" :solo="soloAct" :painting="painting" :picked="pickedCells" @paint="paintCell" @select="selected = selected === $event ? null : $event" />
              <div class="flex flex-wrap items-center gap-1.5 mt-2 text-xs">
                <button class="chip" :class="painting ? '!border-ink !text-ink font-bold' : ''" :aria-pressed="painting" title="Pick squares by hand: click or drag across the chart to add them to a group, start on a picked square to take squares out. The group can then be given a node lock." @click="painting = !painting">{{ painting ? "Picking squares" : "Pick squares" }}<template v-if="pickedCells.size"> · {{ pickedCells.size }}</template></button>
                    <button v-if="pickedCells.size" class="text-xs underline text-accent font-bold" @click="pickedCells = new Set()">Clear</button>
                    <span class="font-bold">Copy range:</span>
                <button class="chip" title="Every hand this player still holds here, with how much of each is left" @click="copyRange(-1)">all hands here</button>
                <button v-for="(a, i) in node.actions" :key="i" class="chip" :title="`The hands that take this action here, each with how often`" @click="copyRange(i)"><span class="inline-block w-2 h-2 rounded-sm mr-1" :style="{ background: colors[i] }"></span>{{ actionText(a) }}</button>
                <span class="font-bold ml-2">Picture:</span>
                <button class="chip" title="Copy the chart as a picture, to paste into a chat or a document" @click="chartPicture('copy')">copy</button>
                <button class="chip" title="Save the chart as a PNG file" @click="chartPicture('save')">save</button>
                <span v-if="copied" class="text-accent font-bold" role="status">{{ copied }}</span>
              </div>
              <p v-if="typeOn" class="hint fact mt-2">{{ typeText }} <button class="underline text-accent font-bold" @click="typePick = {}">Show all hands</button></p>
                </div>
              </template>
              <template v-else-if="node.kind === 'chance'">
              <h2 class="font-display font-extrabold text-lg">Deal the {{ node.street === "flop" ? "turn" : "river" }}</h2>
              <p class="hint">The {{ node.street }} betting is over. Pick the next card to see how everyone plays it.</p>
              <div class="mt-3 grid gap-[3px]" style="grid-template-columns: repeat(13, minmax(0, 1fr))" role="group" :aria-label="node.street === 'flop' ? 'Choose the turn card' : 'Choose the river card'">
                <template v-for="s in [3, 2, 1, 0]" :key="s">
                  <button
                    v-for="r in RANKS_DESC"
                    :key="r * 4 + s"
                    class="deck-btn !h-8 !text-[11px] !px-0"
                    :class="[SUIT_COLOR[SUIT_CHARS[s]], canExact && !dealable.has(r * 4 + s) && !onBoard.has(r * 4 + s) ? 'deck-extra' : '', exactCard === r * 4 + s ? 'deck-done' : '']"
                    :disabled="resolving || onBoard.has(r * 4 + s) || (!dealable.has(r * 4 + s) && !canExact)"
                    :title="cardTitle(r * 4 + s)"
                    @click="deal(r * 4 + s)"
                  >
                    {{ RANK_CHARS[r] }}{{ SUIT_SYMBOL[SUIT_CHARS[s]] }}
                  </button>
                </template>
              </div>
              <template v-if="!resolving && node.cards.length > 1">
                <h3 class="font-bold mt-4">Which cards matter</h3>
                <CardReport class="mt-2" :board="node.board" :cards="node.cards" :names="players.map((p) => p.name)" :hero="heroSolved" :street="node.street === 'flop' ? 'turn' : 'river'" :reset-key="which + ':' + history.join(',')" :fmt="money" :load="loadCard" @pick="deal($event)" />
              </template>
              <div v-if="canExact" class="mt-3 text-sm">
                <label class="flex items-start gap-2 font-bold">
                  <input v-model="exactMode" type="checkbox" class="mt-0.5 rounded text-accent focus:ring-felt" :disabled="resolving" />
                  <span>Solve the card I pick exactly <span class="font-normal text-muted">(every river card, starting from the ranges that reach this point; usually a minute or more)</span></span>
                </label>
                <p v-if="node.cards.length < node.cards_possible" class="hint fact mt-1.5">
                  Cards with a dashed edge were not in the flop solve's sample. Picking one always solves it exactly.
                </p>
              </div>
              <div v-if="resolving" class="mt-3">
                <div class="flex justify-between text-sm font-bold">
                  <span>Solving this turn card exactly…</span>
                  <button class="text-accent underline" @click="api.mwCancel()">Stop early</button>
                </div>
                <div class="h-2 bg-paper rounded mt-1.5 overflow-hidden"><div class="h-full bg-felt transition-all" :style="{ width: progressPct + '%' }"></div></div>
                <p class="hint fact mt-1.5">Step {{ progress[1] }} of up to {{ progress[2] }}, {{ elapsedText }} so far. Best single-player improvement left: {{ progress[3] >= 100 ? "..." : progress[3].toFixed(2) + "% of the pot" }}<template v-if="progress[3] < 100 && progress[4] > 0 && progress[1] - progress[4] >= 5"> when last measured, at step {{ progress[4] }}</template></p>
              </div>
              <p v-if="resolveError" class="mt-2 text-sm font-bold text-danger">{{ resolveError }}</p>
              </template>
              <template v-else>
              <h2 class="font-display font-extrabold text-lg">{{ node.result === "fold" ? `${players[node.winner].name} wins the pot` : "Showdown" }}</h2>
              <p class="mt-1 text-sm">
                {{ node.result === "fold" ? "Everyone else folded." : `${stillIn} show their hands. The EV figures above are each player's average share of the ${money(node.pot)} pot.` }}
              </p>
              </template>
            </div>
          </div>

          <div class="res-right" :class="wide && node.kind === 'player' ? 'res-right-2' : ''">
            <!-- middle: the decision -->
            <div v-if="node.kind === 'player'" class="res-col">
              <div class="bg-surface rounded-xl border border-rule p-3">
                <div class="flex items-baseline justify-between gap-3">
                  <h2 class="font-display font-extrabold text-xl">
                    {{ players[node.player].name }}
                    <span v-if="node.locked" class="ml-1 align-middle text-xs font-body font-bold bg-mine text-[#1B1417] px-2 py-0.5 rounded">{{ onePlay || (roundedAt ? "simplified" : lockedHere ? "locked" : "habit applied") }}</span>
                  </h2>
                  <span class="text-sm text-muted">Pot {{ money(node.pot) }}</span>
                </div>
                <p class="text-sm mt-1" :class="lineProb < 0.03 ? 'text-danger' : 'text-muted'">
                  <template v-if="history.length">Players take this line {{ probText(lineProb) }} of the time<template v-if="node.board.length > startLen"> when {{ node.board.length - startLen === 1 ? "this card comes" : "these cards come" }}</template>.</template>
                  <template v-else>Click an action to see what happens next.</template>
                  <template v-if="lineProb < 0.03"> That's rare, so the solver spent little effort here: treat these numbers as rough.</template>
                </p>
                <div class="mt-4 flex h-7 rounded-lg overflow-hidden border border-rule" role="img" :aria-label="`How ${players[node.player].name} splits the whole range here: ${node.actions.map((a, i) => actionText(a) + ' ' + pct(node!.action_freqs[i])).join(', ')}`">
                  <span
                    v-for="(a, i) in node.actions"
                    v-show="node.action_freqs[i] >= 0.002"
                    :key="i"
                    class="h-full flex items-center justify-center overflow-hidden text-[11px] font-bold text-[#1B1417] whitespace-nowrap"
                    :style="{ width: node.action_freqs[i] * 100 + '%', background: colors[i] }"
                    :title="`${actionText(a)} ${pct1(node.action_freqs[i])}`"
                  >{{ node.action_freqs[i] >= 0.3 ? actionText(a) + " " + pct(node.action_freqs[i]) : node.action_freqs[i] >= 0.07 ? pct(node.action_freqs[i]) : "" }}</span>
                </div>
                <div class="mt-2 space-y-1.5">
                  <button v-for="(a, i) in node.actions" :key="i" class="action-row" :class="kbd === i ? 'action-row-kbd' : ''" @click="play(i)">
                    <kbd v-if="i < 9" class="w-5 text-center text-[11px] text-muted border border-rule rounded" aria-hidden="true">{{ i + 1 }}</kbd>
                    <span class="w-3.5 h-3.5 rounded-sm shrink-0" :style="{ background: colors[i] }"></span>
                    <span class="w-44 font-bold text-left">{{ actionText(a) }}</span>
                    <span class="flex-1 h-2.5 bg-paper rounded-full overflow-hidden"><span class="block h-full rounded-full" :style="{ width: node.action_freqs[i] * 100 + '%', background: colors[i] }"></span></span>
                    <span class="w-12 text-right tabular-nums font-bold">{{ pct1(node.action_freqs[i]) }}</span>
                    <span v-if="other && other.kind === 'player'" class="w-24 text-right text-xs tabular-nums text-muted" :title="which === 'base' ? (roundedAt || onePlay ? 'Simplified' : manualLocks.length ? 'With the locks' : 'Against the habit') : 'Normal strategy'">
                      {{ which === "base" ? (roundedAt || onePlay ? "simplified" : manualLocks.length ? "locked" : "vs habit") : "normally" }} {{ pct1(other.action_freqs[i] ?? 0) }}
                    </span>
                  </button>
                </div>
                <p class="text-xs text-muted mt-2" title="Press a number to take that action, or use the up and down arrows and Enter. The left arrow or Backspace goes back one step; Home goes to the start.">Keys: 1–9 take an action · ↑ ↓ Enter · ← back · Home</p>
              <details class="mt-3 rounded-lg border border-rule px-3 py-2" :open="lockOpen" @toggle="lockOpen = ($event.target as HTMLDetailsElement).open">
                <summary class="cursor-pointer text-sm font-bold">Change how {{ players[node.player].name }} plays here (node lock){{ manualLocks.length ? ` · ${manualLocks.length} set` : "" }}</summary>
                <div v-if="lockOpen" class="mt-2 text-sm">
                  <p class="hint">Fix what this player does at this exact point, then solve again to see how the other two should adjust. Use it for reads like "this player never raises here".</p>
                  <p v-if="node.exact" class="hint fact mt-1 font-bold">This point is inside an exact turn solve. Locks are set in the main solve: go back to the flop to add one.</p>
                  <template v-else>
                    <LockSetList class="mt-2 rounded-lg border border-rule px-2.5 py-2" :sets="setRows" :cur="curSet" :shown="which === 'locked'" :busy="setsBusy || relocking" :can-add="!setsFull" :note="setsNote" :who="players[heroSolved]?.name ?? 'you'" :fmt="money1" @pick="pickSet" @add="newSet" @remove="removeSet" @duplicate="copySet" @rename="renameSet" />
                    <h4 class="font-bold mt-3">Add a lock at this decision{{ currentSet && currentSet.kind === 'locks' ? ` to “${currentSet.name}”` : ", in a new set" }}</h4>
                    <p class="hint">No limit to the number of locks in a set. Where two locks at the same decision cover the same hand, the one added later decides.</p>
                    <div class="seg mt-2" role="group" aria-label="Which hands the lock covers">
                      <button :class="lockScope === 'all' ? 'seg-on' : ''" @click="lockScope = 'all'">Every hand</button>
                      <button :class="lockScope === 'cell' ? 'seg-on' : ''" :disabled="selected === null" :title="selected === null ? 'Click a square in the chart first' : ''" @click="lockScope = 'cell'">Only {{ selected !== null ? cellName(selected) : "the square I click" }}</button>
                      <button :class="lockScope === 'shown' ? 'seg-on' : ''" :disabled="!shownHands" :title="shownHands ? `The lock covers exactly these ${shownHands.size} hands, suit by suit` : 'Pick squares with “Pick squares” under the chart, types of hand on the Range details tab, or an action in the colour key, to choose a group of hands'" @click="lockScope = 'shown'">{{ shownHands ? `The ${shownHands.size} hands shown` : "The hands shown" }}</button>
                    </div>
                    <div class="mt-2 space-y-1">
                      <label v-for="(a, i) in node.actions" :key="i" class="flex items-center gap-2">
                        <span class="w-3 h-3 rounded-sm shrink-0" :style="{ background: colors[i] }"></span>
                        <span class="w-40">{{ actionText(a) }}</span>
                        <input v-model.number="lockPct[i]" type="number" min="0" max="100" step="5" class="input !w-20 !py-1 text-right" :aria-label="actionText(a) + ' percent'" /><span>%</span>
                      </label>
                    </div>
                    <div class="mt-2 flex items-center gap-3">
                      <button class="btn-quiet" :disabled="lockTotal !== 100" @click="addLock">Add this lock</button>
                      <span class="text-xs" :class="lockTotal === 100 ? 'text-muted' : 'text-danger font-bold'">Total {{ lockTotal }}%{{ lockTotal === 100 ? "" : " (must be 100)" }}</span>
                    </div>
                  </template>
                  <div v-if="manualLocks.length || hadHabit" class="mt-3 border-t border-rule pt-2">
                    <div class="flex items-center justify-between gap-2">
                      <h4 class="font-bold">What “{{ currentSet?.name ?? "the next set" }}” uses</h4>
                      <button v-if="manualLocks.length" class="text-xs text-danger underline" :disabled="relocking" @click="removeAllLocks">Remove all locks</button>
                    </div>
                    <label v-if="hadHabit" class="flex items-start gap-2 mt-1.5">
                      <input v-model="habitOn" type="checkbox" class="mt-1 rounded text-accent" :disabled="relocking" @change="locksChanged" />
                      <span><b>{{ players[habitSolved].name }}'s habit from the first solve.</b> <span class="hint">Untick to see your locks on their own, against otherwise balanced play.</span></span>
                    </label>
                    <ul class="mt-1 space-y-1">
                      <li v-for="(l, i) in manualLocks" :key="i" class="flex items-start gap-2 border-t border-rule pt-1" :class="l.off ? 'opacity-60' : ''">
                        <input type="checkbox" class="mt-1 rounded text-accent" :checked="!l.off" :disabled="relocking" :aria-label="`Use this lock: ${l.label}`" :title="l.off ? 'Off: kept in the list but left out of the next solve' : 'On: used in the next solve'" @change="toggleLock(i)" />
                        <span class="flex-1" :class="l.off ? 'line-through' : ''">{{ l.label }}</span>
                        <button class="text-xs text-danger underline shrink-0" :disabled="relocking" @click="removeLock(i)">Remove</button>
                      </li>
                    </ul>
                  </div>
                  <div v-if="manualLocks.length || lockStale || hadHabit" class="mt-3">
                    <button v-if="lockStale || !summary.locked" class="btn-solve !w-auto px-5 !py-2 whitespace-nowrap" :title="relocking ? `Step ${progress[1]} of up to ${progress[2]}` : ''" :disabled="relocking || (!activeLocks.length && !useHabit)" @click="relockNow">{{ relocking ? `Solving… step ${progress[1]}` : activeLocks.length ? `Solve again with ${activeLocks.length} lock${activeLocks.length === 1 ? "" : "s"}${useHabit ? " and the habit" : ""}` : useHabit ? "Solve again with the habit only" : "Solve again" }}</button>
                    <button v-if="relocking" class="ml-2 text-xs underline" @click="api.mwCancel()">Stop</button>
                    <p v-if="lockStale && !relocking" class="hint fact mt-1">The locks changed since the last solve. Solve again to see their effect.</p>
                    <p v-if="lockError" class="text-sm font-bold text-danger mt-1">{{ lockError }}</p>
                  </div>
                  <p v-if="lockNote" class="text-sm font-bold text-accent mt-2" role="status">{{ lockNote }}</p>
                </div>
              </details>
              <details v-if="canAddSize" class="mt-2 rounded-lg border border-rule px-3 py-2" :open="sizeOpen" @toggle="sizeOpen = ($event.target as HTMLDetailsElement).open">
                <summary class="cursor-pointer text-sm font-bold">Add a {{ facingBet ? "raise" : "bet" }} size for {{ players[node.player].name }} here</summary>
                <div v-if="sizeOpen" class="mt-2 text-sm">
                  <p class="hint">Gives this one decision an extra size, any size, and solves the spot again: in a new tab so the two can be compared, or here in place of this result. Every other decision keeps its sizes. To make the player always use the new size, add a node lock on it afterwards.</p>
                  <div class="mt-2 flex flex-wrap items-end gap-3">
                    <label v-if="!facingBet" class="field"><span>Bet, % of the pot</span><input v-model.number="sizePct" type="number" min="1" step="5" class="input !w-24" aria-label="New bet size in percent of the pot" /></label>
                    <label v-else class="field"><span>Raise to, × the bet faced</span><input v-model.number="sizeTimes" type="number" min="2" step="0.5" class="input !w-24" aria-label="New raise size as a multiple of the bet faced" /></label>
                    <span class="pb-2 text-muted">{{ newSize.text }}</span>
                  </div>
                  <p v-if="newSize.problem" class="mt-1 text-xs text-danger font-bold">{{ newSize.problem }}</p>
                  <div class="mt-2 flex items-center gap-3">
                    <button class="btn-quiet" :disabled="!!newSize.problem || !!sizeBusy" @click="solveWithSize(false)">{{ sizeBusy || "Solve in a new tab" }}</button>
                    <button class="btn-quiet" :disabled="!!newSize.problem || !!sizeBusy" title="Solves again in this tab: the result on screen is replaced by the one with the extra size. Save it to the library first if you want to keep it." @click="solveWithSize(true)">Solve here, replacing this result</button>
                  </div>
                  <p v-if="sizeError" class="mt-1 text-xs text-danger font-bold" role="alert">{{ sizeError }}</p>
                </div>
              </details>
              </div>
                <div v-if="node.kind === 'player' && selected !== null" class="panel text-sm mt-3" aria-label="The hand picked in the chart">
                  <h3 class="font-bold">{{ cellName(selected) }}</h3>
                <SuitBreakdown :combos="cellCombos" :actions="node.actions.map((x) => actionText(x))" :colors="colors" :fmt-ev="money1" :show-ev="node.has_ev" />
                <p v-if="node.player === heroSolved && cellCombos.length" class="mt-2 text-xs"><span class="font-bold">Track a hand:</span> <button v-for="c in cellCombos.slice(0, 12)" :key="c.hand" class="chip ml-1 mt-1" :class="c.hand === myHand ? '!border-mine' : ''" @click="trackNamed(c.hand)">{{ c.hand }}</button></p>
                </div>
                <div v-else-if="node.kind === 'player'" class="panel mt-2 text-[13px] leading-snug text-muted">
                  <b class="text-ink">One hand, suit by suit.</b> Click any square in the chart: that hand opens here with what each suit combination does and what it is worth. Squares with a dot play their suits differently.
                </div>
            </div>

            <!-- right: everything else, one tab at a time -->
            <div class="res-col">
              <div class="tabs" role="tablist" aria-label="More about this decision">
                <button v-for="t in sideTabs" :key="t.id" role="tab" :aria-selected="sideTab === t.id" :class="sideTab === t.id ? 'tab-on' : ''" @click="sideTab = t.id">{{ t.label }}</button>
              </div>
              <div v-show="sideTab === 'overview'" class="space-y-2 mt-2">
                <div>
                  <button class="text-xs text-muted underline" :aria-expanded="tableOn" @click="toggleTable">{{ tableOn ? "Hide the table" : "Show the table" }}</button>
        <TableView3 v-if="tableOn" class="mt-1" :board="node.board" :pot="node.pot" :invested="node.invested" :stacks="node.stacks" :folded="node.folded" :acting="node.kind === 'player' ? node.player : -1" :names="players.map((p) => p.name)" :hero="heroSolved" :hero-hand="myHand" :ev="node.ev" :equity="node.equity" :has-ev="node.has_ev" :fmt="money" :fmt-ev="money1" />
        <div v-else class="panel !py-2 mt-1 flex flex-wrap items-center gap-4">
          <div>
            <div class="text-xs text-muted">Pot now</div>
            <div class="font-display font-extrabold text-2xl tabular-nums">{{ money(node.pot) }}</div>
          </div>
          <div class="flex-1 min-w-[18rem] grid grid-cols-3 gap-2">
            <div v-for="(p, i) in players" :key="i" class="rounded-lg border px-3 py-2" :class="node.kind === 'player' && node.player === i ? 'border-felt bg-felt-light' : 'border-rule'">
              <div class="flex items-center justify-between gap-2">
                <span class="font-bold truncate">{{ p.name }}</span>
                <span v-if="i === heroSolved && players[i].name.startsWith('You')" class="text-xs font-bold bg-mine-light border border-mine rounded px-1">you</span>
              </div>
              <div v-if="node.folded[i]" class="text-sm text-muted">Folded</div>
              <div v-else class="text-sm tabular-nums">
                <span title="Average amount of the pot this player ends up with">EV <template v-if="node.has_ev">{{ money1(node.ev[i]) }}</template><span v-else class="thinking align-middle" style="height: 9px" title="Working out the values below this point" role="status" aria-label="Working out the values"><i></i><i></i><i></i></span></span>
                <span class="text-muted"> · wins {{ pct(node.equity[i]) }} at showdown</span>
              </div>
              <div class="text-xs text-muted tabular-nums">{{ node.range_combos[i].toFixed(0) }} hands left<span v-if="node.invested[i] > 0"> · {{ money(node.invested[i]) }} in</span><span v-if="!node.folded[i]"> · {{ node.stacks[i] > 0.5 ? money(node.stacks[i]) + " behind" : "all-in" }}</span></div>
            </div>
          </div>
        </div>
                </div>
        <div v-if="summary.icm" class="rounded-xl border border-felt bg-felt-light p-3 text-sm">
          <b>Solved for prize money.</b>
          After this spot {{ players[heroSolved].name === "You" || players[heroSolved].name.startsWith("You ") ? "you hold" : players[heroSolved].name + " holds" }}
          <b>{{ (which === "locked" && summary.locked ? summary.icm.locked_share : summary.icm.base_share)[heroSolved].toFixed(2) }}%</b> of the prize pool on average,
          against {{ summary.icm.split[heroSolved].toFixed(2) }}% if the pot were shared out now.
          <span v-if="icm?.bounties?.some((x) => x > 0)" data-bounty-note>The figures after the spot include the bounty money won on average.</span>
          <span class="text-muted">Others: {{ [0, 1, 2].filter((i) => i !== heroSolved).map((i) => `${players[i].name} ${(which === "locked" && summary!.locked ? summary!.icm!.locked_share : summary!.icm!.base_share)[i].toFixed(2)}%`).join(", ") }}.</span>
          Amounts won and lost on this screen are prize money in chip-sized units, so the three shares of the pot add up to less than the pot: players outside the hand gain when these three clash, and a player who folds still gains or loses by how the others finish.
        </div>
            <div class="panel border-mine text-sm">
              <h3 class="font-bold text-base">Your hand</h3>
              <div class="flex items-center gap-2 mt-2">
                <input v-model="myHandInput" class="input w-28" placeholder="e.g. AhKd" aria-label="Your hand, like AhKd" maxlength="4" @keyup.enter="trackHand" />
                <button class="btn-quiet" @click="trackHand">Track</button>
                <button v-if="myHand" class="text-xs text-muted underline" @click="untrack">Stop tracking</button>
                <div v-if="myHand" class="flex gap-1 ml-auto">
                  <PlayingCard :card="myHand.slice(0, 2)" size="sm" />
                  <PlayingCard :card="myHand.slice(2)" size="sm" />
                </div>
              </div>
              <p v-if="myHandError" class="text-danger mt-2" role="alert">{{ myHandError }}</p>
              <div v-else-if="myHand && myView" class="mt-3">
                <template v-if="myView.blocked">One of those cards is on the board. Track a different hand.</template>
                <template v-else-if="myView.folded">{{ players[heroSolved].name }} folded earlier in this line.</template>
                <template v-else-if="!myView.in_range">{{ myView.left > 0 ? "" : "This hand is not in the range " + players[heroSolved].name + " started with. " }}The strategy does not bring this hand here: it is folded, or played another way, earlier in this line.</template>
                <template v-else>
                  <div v-if="myView.acting">
                    <div v-for="(f, a) in myView.freqs" :key="a" class="flex items-center gap-2 mt-1">
                      <span class="w-3 h-3 rounded-sm" :style="{ background: colors[a] }"></span>
                      <span class="flex-1">{{ actionText(node.actions[a]) }}</span>
                      <span class="tabular-nums font-bold">{{ pct(f) }}</span>
                      <span v-if="myCompare && myCompare.acting" class="w-36 text-right text-xs text-muted tabular-nums">{{ which === "locked" ? "normally" : "other strategy" }} {{ pct(myCompare.freqs[a] ?? 0) }}</span>
                    </div>
                  </div>
                  <div v-else class="text-muted">{{ node.kind === "player" ? `Waiting on ${players[node.player].name}.` : node.kind === "chance" ? "Waiting for the next card." : "The hand is over." }}</div>
                  <p v-if="myView.acting && rollPick >= 0" class="mt-2 text-xs">
                    <button class="chip" title="A number from 1 to 100, new at every decision. It picks one action in proportion to the frequencies, for playing a mixed strategy the way the solver does. Click for a new number." @click="reroll">Roll {{ roll }}</button>
                    <span class="ml-1.5">→ <b>{{ actionText(node.actions[rollPick]) }}</b></span>
                  </p>
                  <p class="mt-2 text-muted">
                    <template v-if="node.kind === 'terminal' && node.result === 'fold'">{{ node.winner === heroSolved ? "Takes the pot" : "The pot goes to " + players[node.winner].name }}</template><template v-else>Wins {{ pct(myView.equity) }} at showdown against the ranges still in the hand</template><template v-if="node.has_ev"> · average result {{ money1(myView.ev) }}</template>
                    <template v-if="myView.left < 0.995"> · {{ pct1(myView.left) }} of this hand gets here</template>
                  </p>
                </template>
              </div>
              <p v-else class="hint mt-2">Type one of {{ players[heroSolved].name === "You" || players[heroSolved].name.startsWith("You ") ? "your" : players[heroSolved].name + "'s" }} hands to follow it through every step: what it does at each decision, how often it wins and what it is worth.</p>
            </div>
                <div v-if="node.kind === 'player' && notes.length" class="panel">
                  <h3 class="font-bold">Coach notes</h3>
                  <ul class="mt-1 space-y-0.5 text-[13px] leading-snug">
                    <li v-for="(n, i) in notes" :key="i" class="flex gap-2"><span class="text-accent font-bold">•</span><span>{{ n }}</span></li>
                  </ul>
                </div>
            <div v-if="node.kind === 'player'" class="panel">
              <h3 class="font-bold">By hand strength</h3>
              <table class="w-full text-[13px] mt-1">
                <thead><tr class="text-left text-xs text-muted"><th class="font-normal">Group</th><th class="font-normal text-right">Share</th><th class="font-normal pl-3">What they do</th></tr></thead>
                <tbody>
                  <tr v-for="b in node.buckets" :key="b.name" class="border-t border-rule">
                    <td class="py-1">{{ b.name }}</td>
                    <td class="text-right tabular-nums">{{ pct(b.share) }}</td>
                    <td class="pl-3">
                      <div class="flex h-3 rounded overflow-hidden bg-paper" :title="mixText(b.freqs)">
                        <div v-for="(f, a) in b.freqs" :key="a" :style="{ width: f * 100 + '%', background: colors[a] }"></div>
                      </div>
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
            <div v-if="node.kind === 'chance'" class="panel text-sm">
              <h3 class="font-bold">Ranges going to the {{ node.street === "flop" ? "turn" : "river" }}</h3>
              <p class="mt-1">The solver has already removed the hands that folded or took a different line. Each player's remaining hand count is shown above.</p>
              <p v-if="node.cards.length < node.cards_possible" class="mt-2">
                This solve covered {{ node.cards.length }} of the {{ node.cards_possible }} cards that could come.
                <template v-if="canExact">Any other card can be solved on the spot.</template>
                <template v-else>The greyed-out cards were not solved; pick the same rank in another suit, which plays almost the same unless it changes a flush.</template>
              </p>
            </div>
              </div>
              <div v-show="sideTab === 'tools'" class="space-y-2 mt-2">
            <div class="panel text-sm">
              <h3 class="font-bold">Make it simpler to play</h3>
              <p class="hint mt-1">A solved strategy uses more bet sizes and more mixing than a person can carry to the table. These two tools show what can be dropped and what dropping it costs.</p>
              <h4 class="font-bold mt-3">Fewer sizes</h4>
              <p v-if="removedLines.length" class="hint fact mt-1">This result is already solved without {{ removedLines.length }} rarely used {{ removedLines.length === 1 ? "bet or raise" : "bets and raises" }}. Anything found now is dropped as well.</p>
              <div class="flex flex-wrap items-center gap-2 mt-1">
                <span>Find bets and raises used under</span>
                <span class="inline-flex items-center gap-1"><input v-model.number="rarePct" type="number" min="1" max="95" step="1" class="input !py-1 !px-2 !w-20" aria-label="How rarely a bet or raise is used before it is listed, in percent" list="rare-usual" />%</span><datalist id="rare-usual"><option value="2"></option><option value="3"></option><option value="5"></option><option value="10"></option><option value="25"></option></datalist>
                <span>of the time</span>
                <button class="btn-quiet" :disabled="rareBusy" @click="findRare">{{ rareBusy ? "Counting…" : "Find them" }}</button>
              </div>
              <p v-if="rarePct > 10" class="text-sm mt-1 rounded border border-mine bg-mine-light px-2 py-1">Over 10% these are sizes the solve leans on, not leftovers. Dropping them is a fair question to ask ("what if this size is never used?"), and the cost shown after solving again is the answer; expect the strategy to change, not just get tidier.</p>
              <template v-if="rare">
                <p v-if="!rare.length" class="mt-2">Every bet and raise in this tree is used at least {{ Math.round(rareAt * 100) }}% of the time at its decision. Nothing to drop.</p>
                <template v-else>
                  <p class="mt-2"><b>{{ rare.length }}</b> could go. "Used" is how often the action is taken when its decision comes up, over every turn and river card in the solve.</p>
                  <ul class="mt-1 max-h-44 overflow-y-auto pr-1">
                    <li v-for="r in rare" :key="r.edit" class="flex items-baseline gap-2 border-t border-rule py-0.5">
                      <span class="flex-1 min-w-0"><span class="text-muted"><span class="capitalize">{{ r.street }}</span>, {{ players[r.player].name }}:</span> {{ rareLabel(r) }}</span>
                      <span class="tabular-nums shrink-0">used {{ (r.used * 100).toFixed(1) }}%</span>
                    </li>
                  </ul>
                  <div class="flex flex-wrap items-center gap-2 mt-2">
                    <button class="btn-quiet" :disabled="!!simplerBusy || !canSimpler" @click="solveSimpler">{{ simplerBusy || "Solve without them, in a new tab" }}</button>
                    <span v-if="canSimpler" class="hint">Then put the two results side by side with ◫ to compare.</span>
                    <span v-else class="hint fact">Only a spot set up in Study a spot can be solved again from here.</span>
                  </div>
                </template>
              </template>
              <p v-if="rareError" class="font-bold text-danger mt-1" role="alert">{{ rareError }}</p>
              <!-- one play for the whole range at this decision, priced -->
              <template v-if="node.kind === 'player'">
                <h4 class="font-bold mt-4">One play with every hand, here</h4>
                <p class="hint">What does it cost {{ players[node.player].name }} to make the same play with the whole range at this decision, with the other two solved again against it?</p>
                <div class="flex flex-wrap gap-1.5 mt-1.5">
                  <button v-for="(a, i) in node.actions" :key="i" class="btn-quiet !px-2.5 inline-flex items-center gap-1.5" :disabled="relocking || furthering || setsBusy" :title="which !== 'base' ? 'Switch back to the normal strategy first' : `Solve again with ${players[node.player].name} always choosing: ${actionText(a)}`" @click="costOfOnePlay(i)">
                    <span class="w-2.5 h-2.5 rounded-sm" :style="{ background: colors[i] }"></span>Always {{ actionText(a).toLowerCase().replace(/^(check|bet|raise|call|fold)s\b/, "$1") }}
                  </button>
                </div>
                <p v-if="relocking && onePlayRunning" class="mt-1" role="status">Solving… step {{ progress[1] }} <button class="underline text-xs" @click="api.mwCancel()">Stop</button></p>
                <div v-if="onePlayCost" class="mt-2 rounded-lg border border-felt bg-felt-light p-3 text-sm" role="status">
                  <p class="font-bold text-base">{{ onePlayCost.what }}: {{ onePlayCost.loss > 0 ? `it costs ${money1(onePlayCost.loss)} a hand, ${onePlayCost.pct.toFixed(1)}% of the pot.` : "it costs nothing that can be measured." }}</p>
                  <p class="mt-0.5">{{ onePlayCost.pct < 0.5 ? "Next to nothing: a fine simplification." : onePlayCost.pct < 2 ? "A small price for a play that needs no thought." : onePlayCost.pct < 5 ? "A real price: use it only where simplicity is worth it." : "Expensive: the others can take a lot from it." }}</p>
                  <p class="mt-1.5">Average result for {{ onePlayCost.who }}: <b>{{ money1(onePlayCost.simple) }}</b> this way, <b>{{ money1(onePlayCost.solved) }}</b> as solved. With three players the other two each do the best they can against it, which is not the same as the two of them working together. The chart shows this solve; the normal one is a click away above the line.</p>
                </div>
              </template>
              <h4 class="font-bold mt-4">Less mixing</h4>
              <div class="flex flex-wrap items-center gap-2 mt-1">
                <span>With each of {{ players[heroSolved].name === "You" || players[heroSolved].name.startsWith("You ") ? "my" : players[heroSolved].name + "'s" }} hands dropping actions it takes under</span>
                <span class="inline-flex items-center gap-1"><input v-model.number="roundPct" type="number" min="1" max="50" step="1" class="input !py-1 !px-2 !w-20" aria-label="How rarely a hand takes an action before the action is dropped, in percent" list="round-usual" />% of the time</span><datalist id="round-usual"><option value="10"></option><option value="25"></option><option value="50"></option></datalist>
                <button class="btn-quiet" :disabled="relocking || furthering" @click="costOfRounding">{{ relocking && roundRunning ? `Solving… step ${progress[1]}` : "Solve it and show the cost" }}</button>
              </div>
              <div v-if="roundCost" class="mt-2 rounded-lg border border-felt bg-felt-light p-3 text-sm" role="status">
                <p class="font-bold text-base">{{ roundCost.loss > 0 ? `It costs ${money1(roundCost.loss)} a hand, ${roundCost.pct.toFixed(1)}% of the pot.` : "It costs nothing that can be measured." }}</p>
                <p class="mt-0.5">{{ roundCost.pct < 0.5 ? "Next to nothing: play it the simpler way." : roundCost.pct < 2 ? "A small price for a strategy that is easier to carry out." : roundCost.pct < 5 ? "A real price: worth it only if the mixing cannot be managed at the table." : "Expensive: the mixing is doing real work here." }}</p>
                <p class="mt-1.5">Average result: <b>{{ money1(roundCost.simple) }}</b> simplified, <b>{{ money1(roundCost.solved) }}</b> as solved, with the other two solved again against the change. Actions a hand took under {{ Math.round(roundedAt * 100) }}% of the time were dropped.</p>
                <p v-if="roundCost.changed !== null" class="mt-1.5">At the decision on screen, <b>{{ roundCost.changed }}</b> of {{ roundCost.held }} starting hands play differently. The chart now shows the {{ which === "locked" ? "simplified" : "solved" }} play.</p>
                <p class="mt-1.5"><button class="btn-quiet" @click="which = which === 'locked' ? 'base' : 'locked'; load()">Show the {{ which === "locked" ? "solved" : "simplified" }} play</button></p>
              </div>
              <p class="hint mt-1">That player's play is fixed that way at every decision and the other two are solved again against it, so the cost is what good opponents could take from the simpler strategy.</p>
            </div>
            <div class="panel text-sm">
              <h3 class="font-bold">How good is this solution?</h3>
              <p class="mt-1">
                Best gain any single player could get by changing their own strategy:
                <b>{{ worstGain.toFixed(2) }}% of the pot</b> ({{ worstGain <= 0.15 ? "very close" : worstGain <= 0.5 ? "close enough to study" : "rough, solve longer" }}).
                Solved in {{ (which === "base" ? summary.base_secs : summary.locked_secs).toFixed(0) }}s<template v-if="summary.cancelled">, stopped early</template>.
              </p>
              <p v-if="furthering" class="mt-1.5 font-bold" role="status">Solving further: step {{ progress[1] }}<template v-if="progress[3] < 100">, {{ progress[3].toFixed(2) }}% of the pot left<template v-if="progress[4] > 0 && progress[1] - progress[4] >= 5"> at step {{ progress[4] }}</template></template>. <button class="underline text-accent" @click="api.mwCancel()">Stop</button></p>
              <p v-else-if="summary.can_continue && !relocking" class="mt-1.5">
                <button v-if="!furtherOpen" class="underline font-bold text-accent" title="Carry the normal solve on from where it stopped" @click="openFurther">Solve further</button>
                <span v-else class="inline-flex flex-wrap items-center gap-1.5">Solve further, until no player can gain more than <input v-model.number="furtherPct" type="number" min="0.02" step="0.05" class="input !w-20 !py-0.5 text-sm" aria-label="Accuracy to reach, percent of the pot" @keyup.enter="solveFurther" />% of the pot <button class="btn-quiet !py-0.5" :disabled="!(furtherPct > 0)" @click="solveFurther">Go</button> <button class="underline text-xs" @click="furtherOpen = false">Cancel</button></span>
              </p>
              <p v-if="furtherNote" class="mt-1 font-bold" :class="furtherBad ? 'text-danger' : 'text-accent'" role="status">{{ furtherNote }}</p>
              <p v-if="node.exact && exactSummary" class="mt-1.5">
                This turn card was then solved exactly: <b>{{ Math.max(0, ...(exactSummary.locked ? exactSummary.locked_gain_pct : exactSummary.base_gain_pct)).toFixed(2) }}% of the pot</b> left, in {{ (exactSummary.base_secs + exactSummary.locked_secs).toFixed(0) }}s.
              </p>
              <p class="hint fact mt-1.5">
                With three players there can be more than one sound solution, and two opponents' choices can help or hurt
                the third. Treat exact percentages as a guide, and look for the patterns.
              </p>
              <EvCompare v-if="summary.locked && summary.locked_ev" class="mt-3" :names="players.map((x) => x.name)" :before="summary.base_ev" :after="summary.locked_ev" :fmt="money1" :mark="heroSolved" :after-label="roundedAt || onePlay ? 'Simplified' : manualLocks.length ? 'With the locks' : 'Against the habit'" />
              <p v-if="summary.locked && roundedAt" class="mt-2">
                <template v-if="roundedAt">Your hands dropped the actions they take less than {{ Math.round(roundedAt * 100) }}% of the time, and both others were solved again against that: it costs you <b>{{ money1(Math.max(0, summary.base_ev[heroSolved] - summary.locked_ev[heroSolved])) }}</b> a hand at most, the worst case against opponents who know exactly how you simplified.</template>
              </p>
            </div>
            <div class="panel text-sm">
              <h3 class="font-bold">Takeaway</h3>
              <textarea v-model="takeaway" rows="4" class="input w-full mt-2 text-sm" aria-label="Takeaway from this result"></textarea>
              <div class="flex flex-wrap gap-2 mt-2">
                <button class="btn-solve !w-auto px-4 !py-1.5 !text-sm" :disabled="!takeaway.trim()" @click="saveTakeaway">{{ noteSaved ? "Saved to notebook" : "Save to notebook" }}</button>
                <button class="btn-quiet" :disabled="!takeaway.trim()" @click="copyTakeaway">{{ noteCopied ? "Copied" : "Copy" }}</button>
                <button class="btn-quiet" title="Replaces the text with a summary of the point on screen" @click="takeaway = suggestTakeaway()">Write it for this point</button>
              </div>
            </div>
              </div>
              <div v-if="sideTab === 'review'" class="mt-3">
                <div class="bg-surface border border-rule rounded-xl p-4">
                  <h2 class="font-display font-extrabold text-lg">Your hand, decision by decision</h2>
                  <p v-if="reviewError" class="text-sm font-bold text-danger mt-1" role="alert">{{ reviewError }}</p>
                  <template v-if="review">
                    <p class="hint fact mt-1">
                      Each of your decisions in this hand, priced for {{ reviewHand }} against the normal solve. "Gave up" is how much less the action you took is worth than the best one, on average.
                      <template v-if="reviewRows.length"> In total: <b :class="review.total_loss > 0.02 * pot * solvedScale ? 'text-danger' : ''">{{ money1(review.total_loss) }}</b>.</template>
                    </p>
                    <div class="overflow-x-auto">
                      <table v-if="reviewRows.length" class="w-full text-sm mt-3">
                        <thead><tr class="text-left text-xs text-muted border-b border-rule"><th class="py-1 pr-3 font-normal">Where</th><th class="py-1 pr-3 font-normal">You</th><th class="py-1 pr-3 font-normal">The solve with this hand</th><th class="py-1 pr-3 font-normal text-right">Gave up</th><th class="py-1 font-normal">Reading</th><th></th></tr></thead>
                        <tbody>
                          <tr v-for="x in reviewRows" :key="x.i" class="border-b border-rule align-top">
                            <td class="py-1.5 pr-3 whitespace-nowrap"><span class="capitalize font-bold">{{ x.r.street }}</span> <span class="text-muted">· pot {{ money(x.r.pot) }}</span></td>
                            <td class="py-1.5 pr-3">
                              <b>{{ reviewAction(x.r, x.r.chosen) }}</b>
                              <div v-if="x.r.played_as" class="text-xs text-muted">you made it {{ money(Number(x.r.played_as.split(" to ")[1])) }}; this is the closest size in the solve</div>
                            </td>
                            <td class="py-1.5 pr-3">
                              <span v-for="(f, a) in x.r.freqs" :key="a" class="inline-block mr-3 whitespace-nowrap" :class="a === x.r.best ? 'font-bold' : ''">{{ reviewAction(x.r, a) }} {{ pct(f) }} <span class="text-muted font-normal">({{ money1(x.r.evs[a]) }})</span></span>
                            </td>
                            <td class="py-1.5 pr-3 text-right tabular-nums font-bold" :class="x.r.loss >= 0.05 * x.r.pot ? 'text-danger' : ''">{{ x.r.loss <= 0.005 * x.r.pot ? "–" : money1(x.r.loss) }}</td>
                            <td class="py-1.5 pr-3">{{ reviewVerdict(x.r) }}</td>
                            <td class="py-1.5 text-right"><button class="text-xs text-accent underline font-bold whitespace-nowrap" @click="showReviewRow(x.r)">Show</button></td>
                          </tr>
                        </tbody>
                      </table>
                    </div>
                    <p v-for="(n, i) in reviewSizeNotes" :key="'n' + i" class="hint fact mt-2">{{ n }}</p>
                    <p v-if="!reviewRows.length && !review.stopped" class="text-sm mt-2">You had no decisions after the flop in this hand.</p>
                    <p v-if="review.exact_from !== null" class="hint fact mt-2">The turn and river rows come from an exact solve of the turn card that was dealt.</p>
                    <p v-if="review.stopped" class="text-sm mt-2"><b>The review stops {{ reviewRows.length ? "there" : "before your first decision" }}.</b> {{ review.stopped }}</p>
                    <div v-if="review.needs_turn" class="mt-2">
                      <button class="btn-quiet" :disabled="resolving || reviewBusy" @click="continueReview">{{ resolving || reviewBusy ? "Solving that turn…" : `Solve the ${cardLabel(review.needs_turn.card_text)} turn exactly and go on` }}</button>
                      <span class="hint ml-2">Usually a minute or more.</span>
                      <p v-if="resolving" class="hint fact mt-1.5" role="status">Step {{ progress[1] }} of up to {{ progress[2] }}, {{ elapsedText }} so far.</p>
                      <p v-if="resolveError" class="text-sm font-bold text-danger mt-1" role="alert">{{ resolveError }}</p>
                    </div>
                    <p class="hint mt-2">Figures in brackets are what each action is worth with this exact hand. A mixed strategy means the actions are worth about the same, so "fine" covers anything the solve does a fair share of the time.</p>
                  </template>
                </div>
              </div>
              <div v-show="sideTab === 'ranges'" class="space-y-2 mt-2">
            <div v-if="node.curves && node.curves.some((c) => c.length)" class="panel">
              <h3 class="font-bold">Who has the stronger range</h3>
              <EquityGraph class="mt-2" :curves="node.curves" :names="players.map((p) => p.name)" />
            </div>
            <div v-if="node.kind === 'player'" class="panel">
              <h3 class="font-bold">{{ players[node.player].name }}'s play by type of hand</h3>
              <p class="text-xs text-muted mt-1">Click types to show only those hands in the chart. Ctrl-click (or Shift-click) a type to hide it. <button v-if="typeOn" class="underline text-accent font-bold" @click="typePick = {}">Show all hands</button></p>
              <HandTypes class="mt-2" :combos="node.combos" :board="node.board" :actions="node.actions.map((x) => actionText(x))" :colors="colors" :picked="typePick" @pick="typePick = $event" />
            </div>
                <p v-if="!(node.curves && node.curves.some((c) => c.length)) && node.kind !== 'player'" class="hint">Nothing to show about the ranges at this point.</p>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
    <NotebookDrawer v-model:open="notebookOpen" />
  </div>
</template>

<script setup lang="ts">
import { lingering, reportWhile } from "../../guided/activity";
import EvCompare from "./EvCompare.vue";
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import * as api from "../../guided/api3";
import { studyRangeGrid } from "../../guided/api";
import { formatRange, rangePercent } from "../../guided/rangeTools";
import { drawChart, copyPicture, savePicture } from "../../guided/chartPicture";
import * as api2 from "../../guided/api";
import { memory, refreshMemory, releaseSolve, startMemoryWatch, gb, fit, slowText, noFitText } from "../../guided/memory";
import { RANGES, PROFILES, LEAKS, RANK_CHARS, SUIT_CHARS, SUIT_SYMBOL, SUIT_COLOR, cardStr } from "../../guided/data";
import { actionColors } from "../../guided/coach";
import ActionKey from "./ActionKey.vue";
import LockSetBar from "./LockSetBar.vue";
import LockSetList from "./LockSetList.vue";
import { useLockSets } from "../../guided/lockSets";
import InfoTip from "./InfoTip.vue";
import HandGrid from "./HandGrid.vue";
import RangeSlider from "./RangeSlider.vue";
import ActionBar, { type Step } from "./ActionBar.vue";
import SuitBreakdown from "./SuitBreakdown.vue";
import EquityGraph from "./EquityGraph.vue";
import ChartMode from "./ChartMode.vue";
import HandTypes from "./HandTypes.vue";
import { classify } from "../../guided/handClass";
import CardReport, { type CardRow } from "./CardReport.vue";
import PlayingCard from "./PlayingCard.vue";
import TableView3 from "./TableView3.vue";
import Practice from "./Practice.vue";
import { engine3 } from "../../guided/practice";
import NotebookDrawer from "./NotebookDrawer.vue";
import { verbOf, type ReviewOutcome } from "../../guided/leaks";
import { notebook, addNote } from "../../guided/notebook";

interface Seat3 { name: string; preset: string; range: string }
const SCENARIOS3: { id: string; label: string; help: string; hero: number; pot: number; stack: number; seats: [string, string][] }[] = [
  { id: "open_two", label: "I open, the button and big blind call", help: "You raise from the cutoff and get two callers. You are in the middle after the flop.", hero: 1, pot: 46, stack: 285,
    seats: [["Big blind", "rec_bbdefend"], ["You (Cutoff)", "hero_open_CO"], ["Button", "rec_coldcall"]] },
  { id: "call_btn", label: "Someone opens, I call on the button, big blind calls", help: "You have position on both opponents.", hero: 2, pot: 46, stack: 285,
    seats: [["Big blind", "rec_bbdefend"], ["Opener", "rec_open"], ["You (Button)", "hero_btnflat_MP"]] },
  { id: "bb_two", label: "I defend my big blind against an opener and a caller", help: "You act first on every street.", hero: 0, pot: 46, stack: 285,
    seats: [["You (Big blind)", "hero_bbflat_MP"], ["Opener", "rec_open"], ["Caller", "rec_coldcall"]] },
];
const SIZINGS3 = [
  { id: "std", label: "Standard: river bets 33% or 75% of the pot", flop: "66%", turn: "66%", bet: "33%, 75%", raise: "60%", turnMax: 2, max: 3 },
  { id: "simple", label: "Simple: one bet size, 66% (fastest)", flop: "66%", turn: "66%", bet: "66%", raise: "60%", turnMax: 2, max: 2 },
  { id: "big", label: "Detailed: two sizes early, three river sizes", flop: "33%, 75%", turn: "33%, 75%", bet: "33%, 75%, 125%", raise: "60%", turnMax: 2, max: 3 },
];
const RANKS_DESC = [12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];

const step = ref<"setup" | "results">("setup");
const emit = defineEmits<{ (e: "new"): void }>();
// `slot`: which backend solve this screen shows (one per result tab)
const props = withDefaults(defineProps<{ slot?: number; active?: boolean; narrow?: boolean; /** solves a spot in a new result tab (the simpler tree) */ openNew?: (p: Custom3, title: string) => Promise<{ ok: boolean; error: string }> }>(), { slot: 0, active: true, narrow: false, openNew: undefined });
const sapi = api.api3For(props.slot); const sapi2 = api2.apiFor(props.slot);
const fromBuilder = ref(false);
const newSpot = () => emit("new"); // the result stays open in its tab
const scenarioId = ref("open_two");
const players = reactive<Seat3[]>([{ name: "", preset: "", range: "" }, { name: "", preset: "", range: "" }, { name: "", preset: "", range: "" }]);
const hero = ref(1);
const board = ref<number[]>([]);
const pot = ref(46);
const stacks = reactive<number[]>([285, 285, 285]);
const rakePct = ref(0);
const rakeCap = ref(0);
const sameStacks = computed(() => stacks[0] === stacks[1] && stacks[1] === stacks[2]);
const stackText = computed(() => (sameStacks.value ? amt(stacks[0]) : `${amt(Math.min(...stacks))} to ${amt(Math.max(...stacks))}`));
// cash games are typed in dollars; tournaments in big blinds (sent to the engine as hundredths of a big blind)
const format = ref<"cash" | "tourney">("cash");
const depth = ref(25);
const openTo = ref(2.2);
const anteKind = ref<"bb" | "each" | "none">("bb");
const unit = computed(() => (format.value === "tourney" ? "bb" : "$"));
const scale = computed(() => (format.value === "tourney" ? 100 : 1));
const solvedScale = ref(1);
const amt = (x: number) => (format.value === "tourney" ? `${Math.round(x * 100) / 100} bb` : `$${x}`);
function tourneyMoney() {
  const dead = anteKind.value === "bb" ? 1 : anteKind.value === "each" ? 9 * 0.125 : 0;
  const each = anteKind.value === "each" ? 0.125 : 0;
  const r2 = (x: number) => Math.round(x * 100) / 100;
  pot.value = r2(3 * openTo.value + 0.5 + dead);
  // the big blind pays the big-blind ante on top of the call
  const bbSeat = 0;
  for (let i = 0; i < 3; i++) stacks[i] = r2(Math.max(0.5, depth.value - openTo.value - each - (i === bbSeat && anteKind.value === "bb" ? 1 : 0)));
  rakePct.value = 0; rakeCap.value = 0;
}
function setFormat(f: "cash" | "tourney") { format.value = f; pickScenario(scenarioId.value); }
watch([depth, openTo, anteKind], () => { if (format.value === "tourney") pickScenario(scenarioId.value); });
const T_SEATS: Record<string, string[]> = { open_two: ["bb_vs_late", "open_CO", "btn_flat"], call_btn: ["bb_vs_late", "open_CO", "btn_flat"], bb_two: ["bb_vs_early", "open_MP", "btn_flat"] };

const sizingId = ref("std");
/** Bet sizes typed on the setup page in place of a preset, and an accuracy target in place of the usual one. */
export type Own3 = { flop: string; turn: string; bet: string; raise: string; max: number };
const ownSizes = ref<Own3 | null>(null); const ownAccuracy = ref(0);
const sizingFor = (id: string, own?: Own3 | null) => (id === "own" && own
  ? { id: "own", label: "Your own sizes", flop: own.flop, turn: own.turn, bet: own.bet, raise: own.raise, turnMax: Math.max(1, Math.min(2, own.max)), max: Math.max(1, own.max) }
  : SIZINGS3.find((x) => x.id === id) ?? SIZINGS3[0]);
const accuracyFor = (cards: number, own?: number) => (own && own > 0 ? own : [0.5, 0.3, 0.1][cards - 3] ?? 0.1);
const DETAILS = [
  { id: "fast", label: "Balanced sample: one card of each rank (fastest)", turn: 1, river: 1 },
  { id: "better", label: "Larger sample: two turn cards of each rank", turn: 2, river: 1 },
  { id: "allturn", label: "Every turn card, sampled river cards (near exact, slow)", turn: 0, river: 1 },
  { id: "exact", label: "Every turn and river card (exact, very slow)", turn: 0, river: 0 },
];
/** A sample of one's own: "t2r3" is two turn cards and three river cards of each rank (0: every card). The solver
 *  takes any of these; the four above are only the usual ones. */
const ownDetail = (id: string) => { const m = /^t([0-3])r([0-3])$/.exec(id); return m ? { id, label: "Your own sample", turn: Number(m[1]), river: Number(m[2]) } : null; };
const detailId = ref("fast");
const detailOptions = computed(() => (board.value.length === 3 ? DETAILS : [
  { id: "exact", label: "Every river card (exact)", turn: 0, river: 0 },
  { id: "fast", label: "Balanced sample of river cards (2-3 times faster)", turn: 0, river: 1 },
]));
watch(() => board.value.length, (n, old) => {
  if (n === 3 && old !== 3) { detailId.value = "fast"; sizingId.value = "simple"; }
  if (n === 4 && old !== 4) detailId.value = "exact";
  if (n === 5 && old === 3) sizingId.value = "std";
});
const habitSeat = ref(-1);
const removedLines = ref<string[]>([]);
const addedSizes = ref<string[]>([]);
const profileId = ref("station");
const combos = ref<number[]>([0, 0, 0]);
const estimate = ref<api.Estimate3 | null>(null);
const estimateError = ref("");

function pickScenario(id: string) {
  removedLines.value = [];
  const s = SCENARIOS3.find((x) => x.id === id)!;
  scenarioId.value = id;
  const tier = depth.value < 23 ? "short" : "deep";
  s.seats.forEach(([name, cash], i) => {
    const preset = format.value === "tourney" ? `t_${tier}_${T_SEATS[id][i]}` : cash;
    players[i].name = name; players[i].preset = preset; players[i].range = RANGES[preset].range;
  });
  hero.value = s.hero;
  if (format.value === "tourney") tourneyMoney(); else { pot.value = s.pot; stacks.splice(0, 3, s.stack, s.stack, s.stack); }
  if (habitSeat.value === s.hero) habitSeat.value = -1;
}
function setPreset(i: number, k: string) { players[i].preset = k; if (k) players[i].range = RANGES[k].range; }
function toggleCard(c: number) {
  const k = board.value.indexOf(c);
  if (k >= 0) board.value.splice(k, 1); else if (board.value.length < 5) board.value.push(c);
}
function randomBoard(n: number) {
  const deck = [...Array(52).keys()]; const b: number[] = [];
  while (b.length < n) b.push(deck.splice(Math.floor(Math.random() * deck.length), 1)[0]);
  board.value = b;
}
watch(hero, (h) => { if (habitSeat.value === h) habitSeat.value = -1; });

const comboText = (i: number) => (combos.value[i] ? `${combos.value[i].toFixed(0)} hands` : "");
async function countCombos() {
  for (let i = 0; i < 3; i++) {
    try {
      const w = await studyRangeGrid(players[i].range);
      combos.value[i] = w.reduce((s, x, k) => s + x * (Math.floor(k / 13) === k % 13 ? 6 : Math.floor(k / 13) < k % 13 ? 4 : 12), 0);
    } catch { combos.value[i] = 0; }
  }
}

/** Set when the spot on screen is played for prize money (only from Study a spot, tournaments). */
const icm = ref<{ payouts: number[]; others: number[]; bounties?: number[]; bounty_paid_pct?: number; bounty_added_pct?: number } | null>(null);
/** the bounty settings as the solver takes them (nothing when there are none) */
const bountySpec = (i: { bounties?: number[]; bounty_paid_pct?: number; bounty_added_pct?: number } | null | undefined) => (i?.bounties?.length === 3 ? { icm_bounties: i.bounties, icm_bounty_paid_pct: i.bounty_paid_pct ?? 100, icm_bounty_added_pct: i.bounty_added_pct ?? 0 } : {});
const leaks = computed<api.Leak3[]>(() => {
  if (habitSeat.value < 0 || habitSeat.value === hero.value) return [];
  const prof = PROFILES.find((p) => p.id === profileId.value);
  if (!prof) return [];
  return Object.entries(prof.leaks).flatMap(([id, strength]) => {
    const def = LEAKS.find((l) => l.id === id);
    return def ? [{ player: habitSeat.value, street: def.street, effect: def.effect, strength }] : [];
  });
});
const detail = computed(() => ownDetail(detailId.value) ?? detailOptions.value.find((d) => d.id === detailId.value) ?? detailOptions.value[0]);
// the big blind in the page's money: no opening bet is smaller. A tournament spot is in big blinds; a cash spot brings
// its stakes from Study a spot, and one typed in here without stakes has no minimum.
const builderMinBet = ref(0);
const minBet = computed(() => (format.value === "tourney" ? 1 : builderMinBet.value));
const spec = computed<api.Spec3>(() => {
  const s = sizingFor(sizingId.value, ownSizes.value);
  return {
    ranges: [players[0].range, players[1].range, players[2].range], board: board.value.map(cardStr).join(""),
    min_bet: minBet.value * scale.value,
    pot: pot.value * scale.value, stack: Math.max(...stacks) * scale.value, stacks: [stacks[0] * scale.value, stacks[1] * scale.value, stacks[2] * scale.value], rake_rate: Math.max(0, rakePct.value || 0) / 100, rake_cap: Math.max(0, rakeCap.value || 0) * scale.value, flop_bet_sizes: s.flop, flop_max_raises: s.turnMax, turn_bet_sizes: s.turn, turn_max_raises: s.turnMax,
    bet_sizes: s.bet, raise_sizes: s.raise, max_raises: s.max, allin_spr: 1.0, threads: 0,
    turn_cards: detail.value.turn, river_cards: board.value.length === 5 ? 0 : detail.value.river,
    accuracy_pct: accuracyFor(board.value.length, ownAccuracy.value), max_iter: ([400, 300, 600][board.value.length - 3] ?? 600) * (ownAccuracy.value > 0 ? 10 : 1), leaks: leaks.value,
    ...(icm.value ? { icm_payouts: icm.value.payouts, icm_others: icm.value.others.map((x) => x * scale.value), ...bountySpec(icm.value) } : {}),
    ...(removedLines.value.length ? { removed_lines: removedLines.value } : {}),
    ...(addedSizes.value.length ? { added_sizes: addedSizes.value } : {}),
  };
});
const problem = computed(() => {
  if (board.value.length < 3) return `Choose ${3 - board.value.length} more board card${board.value.length === 2 ? "" : "s"} (3 for a flop, 4 for a turn, 5 for a river).`;
  if (!(pot.value > 0) || stacks.some((x) => !(x > 0))) return "Enter a pot and three stacks above zero.";
  if (players.some((p) => !p.name.trim())) return "Give every player a name.";
  return estimateError.value;
});
let estTimer: number | undefined;
watch([spec], () => {
  window.clearTimeout(estTimer);
  estTimer = window.setTimeout(async () => {
    countCombos();
    if (board.value.length < 3) { estimate.value = null; estimateError.value = ""; return; }
    try { estimate.value = await api.mwEstimate(spec.value); estimateError.value = ""; }
    catch (e) { estimate.value = null; estimateError.value = String((e as Error).message ?? e); }
  }, 250);
}, { deep: true });

const estSecs = computed(() => {
  const e = estimate.value; if (!e) return 0;
  return e.secs_per_iter * (e.start === 3 ? 250 : e.start === 4 ? 130 : 200) * 1.2 * (leaks.value.length ? 1.6 : 1);
});
// this tab's own stored solve is dropped when the next one starts, so it counts as free
const freeMb = computed(() => (memory.availMb ? memory.availMb + memory.heldThreeMb : 0));
const memoryProblem = computed(() => {
  const e = estimate.value; if (!e || !freeMb.value) return "";
  const how = fit(e.memory_mb, freeMb.value);
  if (how === "no") return noFitText(e.memory_mb);
  if (how === "slow" && !memory.allowSlow) return slowText(e.memory_mb, freeMb.value) + " Tick “Solve anyway” on the Study a spot page to start it.";
  return "";
});

const duration = (s: number) => (s < 45 ? "under a minute" : s < 5400 ? `about ${Math.max(1, Math.round(s / 60))} minute${Math.round(s / 60) > 1 ? "s" : ""}` : `about ${(s / 3600).toFixed(1)} hours`);
const timeText = computed(() => duration(estSecs.value));

// ---------- solving ----------
const solving = ref(false);
const error = ref("");
const progress = ref<[number, number, number, number, number]>([0, 0, 0, 100, 0]);
const summary = ref<api.Summary3 | null>(null);
const startLen = ref(5);
const elapsed = ref(0);
const elapsedText = computed(() => (elapsed.value < 60 ? `${elapsed.value}s` : `${Math.floor(elapsed.value / 60)}m ${elapsed.value % 60}s`));
const heroSolved = ref(0);
const habitSolved = ref(0);
const phaseText = computed(() => (progress.value[0] === 2 ? "Solving against the habit…" : "Solving normal play…"));
const progressPct = computed(() => {
  const g = Math.max(progress.value[3], 0.1);
  const byAccuracy = Math.min(1, Math.max(0, 1 - Math.log10(g / 0.1) / 3));
  const byIter = progress.value[2] ? progress.value[1] / progress.value[2] : 0;
  return Math.round(100 * Math.max(byAccuracy, byIter));
});
type Custom3 = { minBet?: number; format: "cash" | "tourney"; names: string[]; ranges: string[]; hero: number; pot: number; stacks: number[]; board: number[]; rakePct: number; rakeCap: number; habitSeat: number; profile: string | null; sizingId: string; own?: Own3; accuracyPct?: number; laterId: string; icm?: { payouts: number[]; others: number[]; bounties?: number[]; bounty_paid_pct?: number; bounty_added_pct?: number }; /** bets and raises left out of the tree (the simpler tree) */ removed?: string[]; /** sizes added at single decisions, as Spec3.added_sizes takes them */ added?: string[]; /** the line to show once solved */ goto?: number[]; /** the cards of a pasted hand, tracked on the result */ heroHand?: string; /** the pasted hand's play after the flop, in the setup's units, for the review */ line?: api.Review3Step[] };
/** Size and time of a spot from the spot builder, without touching what is on this screen. */
async function previewCustom(p: Custom3): Promise<{ text: string; problem: string; slow?: string; mb?: number }> {
  const sz = sizingFor(p.sizingId, p.own);
  const k = p.format === "tourney" ? 100 : 1;
  const opts = p.board.length === 3 ? DETAILS : [{ id: "exact", turn: 0, river: 0 }, { id: "fast", turn: 0, river: 1 }];
  const d = ownDetail(p.laterId) ?? opts.find((x) => x.id === p.laterId) ?? opts[0];
  const sp: api.Spec3 = {
    ...spec.value, ranges: [p.ranges[0], p.ranges[1], p.ranges[2]], board: p.board.map(cardStr).join(""),
    pot: p.pot * k, stack: Math.max(...p.stacks) * k, stacks: [p.stacks[0] * k, p.stacks[1] * k, p.stacks[2] * k], rake_rate: Math.max(0, p.rakePct || 0) / 100, rake_cap: Math.max(0, p.rakeCap || 0) * k,
    flop_bet_sizes: sz.flop, flop_max_raises: sz.turnMax, turn_bet_sizes: sz.turn, turn_max_raises: sz.turnMax, bet_sizes: sz.bet, raise_sizes: sz.raise, max_raises: sz.max,
    turn_cards: d.turn, river_cards: p.board.length === 5 ? 0 : d.river, leaks: [],
    accuracy_pct: accuracyFor(p.board.length, p.accuracyPct), max_iter: ([400, 300, 600][p.board.length - 3] ?? 600) * (p.accuracyPct ? 10 : 1),
    icm_payouts: p.icm?.payouts ?? [], icm_others: (p.icm?.others ?? []).map((x) => x * k), ...bountySpec(p.icm),
  };
  try {
    const e = await api.mwEstimate(sp);
    await refreshMemory();
    const secs = e.secs_per_iter * (e.start === 3 ? 250 : e.start === 4 ? 130 : 200) * 1.2 * (p.habitSeat >= 0 ? 1.6 : 1) * (p.icm ? 1.6 : 1);
    const free = memory.availMb ? memory.availMb + memory.heldThreeMb : 0;
    const how = fit(e.memory_mb, free);
    const problem = how === "no" ? noFitText(e.memory_mb) : "";
    const size = e.memory_mb >= 1024 ? gb(e.memory_mb) : `${Math.max(1, Math.round(e.memory_mb))} MB`;
    return { text: `${e.nodes.toLocaleString()} decision points, about ${size} of memory. Rough solve time on this computer: ${duration(secs)}.`, problem, slow: how === "slow" ? slowText(e.memory_mb, free) : "", mb: e.memory_mb };
  } catch (e) { return { text: "", problem: String((e as Error).message ?? e) }; }
}
/** Takes a spot from the spot builder and solves it. Resolves when the solve is over. */
const chartMode = ref<"strategy" | "ev" | "equity">("strategy");
let lastPayload: Custom3 | null = null; const lastPayloadSet = ref(false);
const saveState = ref<"" | "busy" | "done">(""); const saveError = ref("");
async function saveSpot() {
  if (!lastPayload) { saveError.value = "Only spots set up in Study a spot can be saved."; return; }
  saveState.value = "busy"; saveError.value = "";
  const cards = lastPayload.board.map((c) => RANK_CHARS[c >> 2] + SUIT_SYMBOL[SUIT_CHARS[c & 3]]).join(" ");
  try { await sapi2.librarySaveThree(`${lastPayload.names.join(", ")} · ${cards}`, { payload: lastPayload, locks: lockStale.value ? [] : activeLocks.value }); saveState.value = "done"; }
  catch (e) { saveError.value = String((e as Error).message ?? e); saveState.value = ""; }
}
/** Puts a spot from the spot builder on this screen, ready to solve or to show a stored solve. */
async function applyCustom(p: Custom3) {
  lastPayload = p; lastPayloadSet.value = true; saveState.value = "";
  fromBuilder.value = true; format.value = p.format; builderMinBet.value = p.format === "cash" ? p.minBet ?? 0 : 0;
  p.names.forEach((n, i) => { players[i].name = n; players[i].preset = ""; players[i].range = p.ranges[i]; });
  hero.value = p.hero; pot.value = p.pot; stacks.splice(0, 3, p.stacks[0], p.stacks[1], p.stacks[2]);
  board.value = [...p.board]; rakePct.value = p.rakePct; rakeCap.value = p.rakeCap;
  removedLines.value = [...(p.removed ?? [])]; addedSizes.value = [...(p.added ?? [])];
  habitSeat.value = p.habitSeat; icm.value = p.icm && p.format === "tourney" ? { ...p.icm, payouts: [...p.icm.payouts], others: [...p.icm.others] } : null;
  if (p.profile && PROFILES.some((x) => x.id === p.profile)) profileId.value = p.profile;
  await nextTick();
  ownSizes.value = p.own ? { ...p.own } : null; ownAccuracy.value = p.accuracyPct ?? 0;
  sizingId.value = p.sizingId;
  if (ownDetail(p.laterId) || detailOptions.value.some((x) => x.id === p.laterId)) detailId.value = p.laterId;
  step.value = "setup"; error.value = "";
  await nextTick();
}
async function loadCustom(p: Custom3): Promise<{ ok: boolean; error: string }> {
  await applyCustom(p);
  try { estimate.value = await api.mwEstimate(spec.value); } catch { /* the solve reports it */ }
  if (memoryProblem.value) return { ok: false, error: memoryProblem.value };
  await solve();
  const ok = (step.value as string) === "results" && !error.value;
  if (ok && p.heroHand) await trackNamed(p.heroHand);
  if (ok) await runReview();
  // back to the decision the solve was asked from, as far as the new tree has the same steps
  if (ok && p.goto?.length) {
    for (const x of p.goto) {
      const v = node.value; if (!v) break;
      if (v.kind === "player" && x < v.actions.length) await play(x);
      else if (v.kind === "chance" && dealable.value.has(x)) await deal(x);
      else break;
    }
  }
  return { ok, error: error.value };
}
/** Shows a three-player solve kept in the library, without solving again. */
async function openSaved(e: api2.LibraryEntry): Promise<{ ok: boolean; error: string }> {
  const p = e.meta.payload as Custom3 | undefined;
  if (!p) return { ok: false, error: "That entry is missing its spot." };
  try {
    await applyCustom(p);
    const s = await sapi2.libraryOpenThree<api.Summary3>(e.id);
    solvedScale.value = scale.value;
    await showSolved(s, (e.meta.locks as api.ManualLock3[] | undefined) ?? []);
    saveState.value = "done";
    if (p.heroHand) await trackNamed(p.heroHand);
    await runReview();
    return { ok: true, error: "" };
  } catch (x) { step.value = "setup"; return { ok: false, error: String((x as Error).message ?? x) }; }
}
/** Switches the screen to a solve the engine now holds. */
async function showSolved(s: api.Summary3, locks: api.ManualLock3[] = []) {
  ls.reset();
  manualLocks.value = locks; lockStale.value = false; lockError.value = ""; hadHabit.value = leaks.value.length > 0; habitOn.value = true; solvedHabit.value = true; lockNote.value = ""; roundedAt.value = 0; onePlay.value = ""; furtherNote.value = ""; furtherOpen.value = false;
  summary.value = s;
  startLen.value = board.value.length;
  heroSolved.value = hero.value; habitSolved.value = Math.max(habitSeat.value, 0);
  which.value = s.locked ? "locked" : "base";
  history.value = []; line.value = []; selected.value = null; exactAt.value = null; exactSummary.value = null; resolveError.value = "";
  myHand.value = ""; myHandInput.value = ""; myHandError.value = ""; rare.value = null; rareError.value = "";
  await load();
  takeaway.value = suggestTakeaway(); noteSaved.value = false;
  step.value = "results";
}
async function saveNamed(): Promise<{ ok: boolean; error: string }> { await saveSpot(); return { ok: saveState.value === "done", error: saveError.value }; }
defineExpose({ loadCustom, previewCustom, openSaved, saveNamed, reviewCustom, openPractice: () => { if (step.value === "results" && node.value && summary.value && (!summary.value.icm || summary.value.icm.pct_per_chip)) { startPot.value = rootPot(); practiceOn.value = true; } } });
async function solve() {
  await refreshMemory();
  if (memoryProblem.value) return;
  solving.value = true; error.value = ""; progress.value = [1, 0, spec.value.max_iter, 100, 0];
  const began = Date.now(); elapsed.value = 0;
  const timer = window.setInterval(async () => { elapsed.value = Math.round((Date.now() - began) / 1000); try { progress.value = await api.mwProgress(); } catch { /* ignore */ } }, 400);
  try {
    const usedScale = scale.value;
    const s = await sapi.mwSolve(spec.value);
    solvedScale.value = usedScale;
    if (s.error) { error.value = s.error; return; }
    await showSolved(s);
  } catch (e) { error.value = String((e as Error).message ?? e); }
  finally { window.clearInterval(timer); solving.value = false; }
}

// ---------- results ----------
const which = ref<"base" | "locked">("base");
const history = ref<number[]>([]);
const line = ref<{ player: number; label: string; p?: number }[]>([]);
const node = ref<api.NodeView3 | null>(null);
const other = ref<api.NodeView3 | null>(null);
const selected = ref<number | null>(null);
let loadToken = 0;
const loadingNow = ref(false); const slow = lingering(loadingNow); // what is on screen is dimmed while a slow load replaces it
let loading = false; // clicks are ignored until the screen shows the point they would act on
async function load() {
  const token = ++loadToken; const w = which.value; const h = [...history.value];
  // strategies first (fast), then the EVs, which need a walk of everything below this point
  loading = true; loadingNow.value = true;
  const hand = myHand.value ? { player: heroSolved.value, hand: myHand.value } : null;
  try { node.value = await sapi.mwNode(w, h, false, hand); } finally { loading = false; loadingNow.value = false; }
  other.value = summary.value?.locked ? await sapi.mwNode(w === "base" ? "locked" : "base", h, false, hand).catch(() => null) : null;
  sapi.mwNode(w, h, true, hand).then((full) => { if (token === loadToken) node.value = full; }).catch(() => undefined);
}
async function play(i: number) {
  if (!node.value || node.value.kind !== "player" || loading) return;
  line.value.push({ player: node.value.player, label: actionText(node.value.actions[i]), p: lineProb.value * node.value.action_freqs[i] });
  history.value.push(i);
  await load();
}
const dealable = computed(() => new Set((node.value?.cards ?? []).map((c) => c[1])));
const onBoard = computed(() => new Set((node.value?.board ?? []).map((c) => RANK_CHARS.indexOf(c[0]) * 4 + SUIT_CHARS.indexOf(c[1]))));
// exact turn solving: offered where the flop betting ends
const canExact = computed(() => node.value?.kind === "chance" && node.value.street === "flop" && !node.value.exact);
const exactMode = ref(false);
const resolving = ref(false);
const resolveError = ref("");
const exactSummary = ref<api.Summary3 | null>(null);
const exactAt = ref<{ which: string; prefix: number[] } | null>(null);
const exactCard = computed(() => {
  const e = exactAt.value; const h = history.value;
  return e && e.which === which.value && e.prefix.length === h.length + 1 && h.every((x, i) => x === e.prefix[i]) ? e.prefix[h.length] : -1;
});
const cardTitle = (card: number) => {
  if (!canExact.value || onBoard.value.has(card)) return "";
  if (exactCard.value === card) return "Already solved exactly";
  return dealable.value.has(card) ? "In the flop solve's sample" : "Not in the sample: picking it solves it exactly";
};
async function deal(card: number) {
  const v = node.value;
  if (!v || v.kind !== "chance" || resolving.value || loading) return;
  resolveError.value = "";
  if (canExact.value && exactCard.value !== card && (exactMode.value || !dealable.value.has(card))) {
    resolving.value = true; progress.value = [1, 0, 300, 100, 0];
    const began = Date.now(); elapsed.value = 0;
    const timer = window.setInterval(async () => { elapsed.value = Math.round((Date.now() - began) / 1000); try { progress.value = await api.mwProgress(); } catch { /* ignore */ } }, 400);
    try {
      const s = await sapi.mwResolve(which.value, [...history.value], card);
      if (s.error) { resolveError.value = s.error; exactAt.value = null; return; }
      exactSummary.value = s; exactAt.value = { which: which.value, prefix: [...history.value, card] };
    } catch (e) { resolveError.value = String((e as Error).message ?? e); return; }
    finally { window.clearInterval(timer); resolving.value = false; refreshMemory(); }
  }
  const c = cardStr(card);
  line.value.push({ player: -1, label: `${v.street === "flop" ? "Turn" : "River"} ${c[0] === "T" ? "10" : c[0]}${SUIT_SYMBOL[c[1]]}`, p: lineProb.value });
  history.value.push(card);
  try { await load(); }
  catch (e) {
    // the card could not be shown (its exact solve was lost, or it is not in this solve): step back to the picker and say so
    history.value.pop(); line.value.pop(); exactAt.value = null;
    resolveError.value = String((e as Error).message ?? e).replace(/^"|"$/g, "");
    await load().catch(() => undefined);
  }
}
/** what the next player does, and who is ahead, if this card comes (from the solve already done) */
async function loadCard(id: number): Promise<CardRow> {
  const v = await sapi.mwNode(which.value, [...history.value, id], false);
  const bet = v.actions.reduce((a, name, i) => a + (/^(Bet|Raise|All-in)/.test(name) ? v.action_freqs[i] : 0), 0);
  return { actor: v.kind === "player" ? players[v.player].name : "the next player", bet, equity: v.equity.map((e, i) => (v.folded[i] ? undefined : e)) as number[], ev: summary.value?.icm ? undefined : [...v.ev] };
}
// ---------- locks made by hand ----------
const RANKS_HI = "AKQJT98765432";
const cellName = (i: number) => { const r = Math.floor(i / 13), c = i % 13; return r === c ? RANKS_HI[r] + RANKS_HI[c] : c > r ? RANKS_HI[r] + RANKS_HI[c] + "s" : RANKS_HI[c] + RANKS_HI[r] + "o"; };
const manualLocks = ref<api.ManualLock3[]>([]);
const lockOpen = ref(false); const lockScope = ref<"all" | "cell" | "shown">("all"); const lockPct = ref<number[]>([]);
const lockStale = ref(false); const relocking = ref(false); const lockError = ref("");
const lockTotal = computed(() => lockPct.value.reduce((a, v) => a + (Number(v) || 0), 0));
const hadHabit = ref(false);
const onePlay = ref(""); // "always check": the one play the solve on screen gives a whole range, when it is that kind of solve
const lockedLabel = computed(() => currentSet.value ? currentSet.value.name : roundedAt.value ? "Your play, simplified" : onePlay.value ? `Simplified: ${onePlay.value}` : (activeLocks.value.length && !lockStale.value ? (hadHabit.value && solvedHabit.value ? "Vs the habit and your locks" : "With your locks") : `Vs ${players[habitSolved.value].name}'s habit`));
const lockedHere = computed(() => activeLocks.value.some((l) => l.history.join() === history.value.join()));
function fillLock() {
  const v = node.value; if (!v || v.kind !== "player") return;
  if (lockScope.value === "cell" && selected.value === null) lockScope.value = "all";
  if (lockScope.value === "shown" && !shownHands.value) lockScope.value = "all";
  const group = lockScope.value === "shown" && shownHands.value ? v.combos.filter((c) => shownHands.value!.has(c.hand)) : null;
  const groupW = group ? group.reduce((t, c) => t + c.weight, 0) : 0;
  const src = group && groupW > 0 ? v.actions.map((_a, i) => group.reduce((t, c) => t + c.weight * (c.freqs[i] ?? 0), 0) / groupW)
    : lockScope.value === "cell" && selected.value !== null && v.grid[selected.value].weight > 0 ? v.grid[selected.value].freqs : v.action_freqs;
  const out = src.map((f) => Math.round(f * 100));
  const off = 100 - out.reduce((a, x) => a + x, 0);
  if (out.length) out[out.indexOf(Math.max(...out))] += off;
  lockPct.value = out;
}
onMounted(() => watch([() => node.value?.actions.join("|"), () => history.value.join(), selected, lockScope, lockOpen, which, summary, shownHands], fillLock));
async function addLock() {
  // a lock goes into the set being edited; with none, or with a simplification on screen, it starts a new set
  if (!currentSet.value || currentSet.value.kind !== "locks") {
    // what was typed is kept across the switch to the new set, which reads the decision again
    const typed = [...lockPct.value]; const scope = lockScope.value;
    if (!(await ls.add("locks", "Lock set"))) return;
    lockPct.value = typed; lockScope.value = scope;
  }
  const v = node.value!; const cell = lockScope.value === "cell" ? selected.value : null;
  const hands = lockScope.value === "shown" && shownHands.value ? [...shownHands.value].sort() : [];
  const what = lockPct.value.map((p, i) => (p > 0 ? `${actionText(v.actions[i]).toLowerCase()} ${p}%` : "")).filter(Boolean).join(", ");
  const where = line.value.length ? line.value.map((l) => (l.player < 0 ? l.label : `${players[l.player].name} ${l.label.toLowerCase()}`)).join(" › ") : "First decision";
  const who = hands.length ? `${shownWhat.value.toLowerCase()} (${hands.length} hands)` : cell === null ? "every hand" : cellName(cell);
  const key = (l: api.ManualLock3) => `${l.history.join()}|${l.cells.join()}|${(l.hands ?? []).join()}`;
  const mine: api.ManualLock3 = { history: [...history.value], cells: cell === null ? [] : [cell], ...(hands.length ? { hands } : {}), freqs: lockPct.value.map((p) => (Number(p) || 0) / 100), label: `${where}: ${players[v.player].name} with ${who}: ${what}` };
  manualLocks.value = [...manualLocks.value.filter((l) => key(l) !== key(mine)), mine];
  lockStale.value = true; saveState.value = ""; ls.touch();
}
const activeLocks = computed(() => manualLocks.value.filter((l) => !l.off));
const lockNote = ref("");
const habitOn = ref(true);
const useHabit = computed(() => hadHabit.value && habitOn.value);
const solvedHabit = ref(true); // whether the locked solve on screen included the habit
/** After any change to the set: with no lock in use and no habit there is nothing to solve, so the normal solve comes straight back. */
async function locksChanged() {
  lockNote.value = ""; lockError.value = ""; ls.touch();
  if (activeLocks.value.length || useHabit.value) { lockStale.value = true; return; }
  lockStale.value = false;
  if (!summary.value?.locked) return;
  try {
    // with nothing to lock the backend drops the locked solve and says so; that message is not an error here
    const s = await sapi.mwRelock([], false);
    summary.value = { ...s, locked: false, error: null }; which.value = "base"; saveState.value = "";
    if (exactAt.value?.which === "locked") exactAt.value = null;
    lockNote.value = "No locks are in use, so the normal solve is back on screen.";
    await load();
  } catch (e) { lockError.value = String((e as Error).message ?? e); }
}
const removeLock = (i: number) => { manualLocks.value = manualLocks.value.filter((_l, j) => j !== i); return locksChanged(); };
const removeAllLocks = () => { manualLocks.value = []; return locksChanged(); };
const toggleLock = (i: number) => { manualLocks.value = manualLocks.value.map((l, j) => (j === i ? { ...l, off: !l.off } : l)); return locksChanged(); };
// ---- carry the normal solve on; price a simpler way of playing; copy the range or the chart
const furthering = ref(false); const furtherOpen = ref(false); const furtherPct = ref(0.25); const furtherNote = ref(""); const furtherBad = ref(false);
function openFurther() { const now = Math.max(0, ...(summary.value?.base_gain_pct ?? [0.5])); furtherPct.value = Math.max(0.02, Math.round((now / 2) * 100) / 100); furtherNote.value = ""; furtherOpen.value = true; }
async function solveFurther() {
  if (furthering.value || !(furtherPct.value > 0) || !summary.value) return;
  const before = Math.max(0, ...summary.value.base_gain_pct); const hadLocked = summary.value.locked;
  if (furtherPct.value >= before) { furtherNote.value = `It is already at ${before.toFixed(2)}% of the pot. Ask for a smaller figure.`; furtherBad.value = false; return; }
  furthering.value = true; furtherOpen.value = false; furtherNote.value = ""; furtherBad.value = false; progress.value = [1, summary.value.base_iters, summary.value.base_iters + 1, 100, 0];
  const timer = window.setInterval(async () => { try { progress.value = await api.mwProgress(); } catch { /* keep the last reading */ } }, 400);
  try {
    const s = await sapi.mwContinue(furtherPct.value, 4000);
    if (s.error) { furtherNote.value = s.error; furtherBad.value = true; summary.value = { ...s, error: null }; }
    else {
      summary.value = s; which.value = "base"; roundedAt.value = 0; onePlay.value = ""; exactAt.value = null; exactSummary.value = null; saveState.value = "";
      if (hadLocked) lockStale.value = activeLocks.value.length > 0 || useHabit.value;
      furtherNote.value = `Now ${Math.max(0, ...s.base_gain_pct).toFixed(2)}% of the pot left (was ${before.toFixed(2)}%).${hadLocked ? " The locked solve was built on the old answer and was dropped; solve again with your locks." : ""}`;
    }
    await load();
  } catch (e) { furtherNote.value = String((e as Error).message ?? e); furtherBad.value = true; }
  finally { window.clearInterval(timer); furthering.value = false; }
}
/** The answer to "less mixing", once solved: what the simpler play gives up, and how much of the chart changed. */
const roundCost = computed(() => {
  const sm = summary.value; if (!sm?.locked || !sm.locked_ev || !roundedAt.value || relocking.value) return null;
  const h = heroSolved.value; const loss = Math.max(0, sm.base_ev[h] - sm.locked_ev[h]);
  const a = node.value, b = other.value; let changed: number | null = null; let held = 0;
  if (a && b && a.kind === "player" && b.kind === "player" && a.player === h && a.grid.length === b.grid.length) {
    changed = 0;
    a.grid.forEach((c, i) => { if (c.weight <= 0) return; held++; if (c.freqs.some((f, k) => Math.abs(f - (b.grid[i].freqs[k] ?? 0)) > 0.02)) changed!++; });
  }
  return { loss, pct: (100 * loss) / Math.max(1, pot.value * solvedScale.value), simple: sm.locked_ev[h], solved: sm.base_ev[h], changed, held };
});
// ---- one play for the whole range at the decision on screen, priced by a lock solve
const onePlayRunning = ref(false);
const onePlayCost = ref<{ what: string; who: string; loss: number; pct: number; simple: number; solved: number } | null>(null);
// ---- lock sets: several what-ifs on one result, each solved on its own and kept
interface SetSnap { locks: api.ManualLock3[]; habitOn: boolean; solvedHabit: boolean; stale: boolean; roundedAt: number; onePlay: string; onePlayCost: typeof onePlayCost.value }
const ls = useLockSets<SetSnap>({
  take: () => ({ locks: manualLocks.value.map((l) => ({ ...l })), habitOn: habitOn.value, solvedHabit: solvedHabit.value, stale: lockStale.value, roundedAt: roundedAt.value, onePlay: onePlay.value, onePlayCost: onePlayCost.value }),
  put: (x) => { manualLocks.value = x.locks.map((l) => ({ ...l })); habitOn.value = x.habitOn; solvedHabit.value = x.solvedHabit; lockStale.value = x.stale; roundedAt.value = x.roundedAt; onePlay.value = x.onePlay; onePlayCost.value = x.onePlayCost; lockError.value = ""; lockNote.value = ""; },
  blank: () => ({ locks: [], habitOn: false, solvedHabit: false, stale: false, roundedAt: 0, onePlay: "", onePlayCost: null }),
  lockedNow: () => !!summary.value?.locked,
  shelf: () => summary.value?.shelf ?? [],
  // with too little memory to keep a solve aside the engine drops it: the set is then solved again when wanted
  shelve: async (id) => { leaveExact(); summary.value = { ...(await sapi.mwShelve(id)), error: null }; },
  unshelve: async (id, keep) => { leaveExact(); summary.value = { ...(await sapi.mwUnshelve(id, keep)), error: null }; },
  unshelf: async (id) => { summary.value = { ...(await sapi.mwUnshelf(id)), error: null }; },
  dropLocked,
  show: async (locked) => { await setWhich(locked && summary.value?.locked ? "locked" : "base"); },
  describe: (x) => {
    if (x.onePlay) return `A simplification: ${x.onePlayCost?.who ?? "one player"} plays “${x.onePlay}” with every hand at one decision.`;
    if (x.roundedAt) return `A simplification: each of your hands drops the actions it takes under ${Math.round(x.roundedAt * 100)}% of the time.`;
    const on = x.locks.filter((l) => !l.off); const off = x.locks.length - on.length;
    return [on.length ? `${on.length} lock${on.length === 1 ? "" : "s"}: ${on.slice(0, 2).map((l) => l.label).join("; ")}${on.length > 2 ? `; and ${on.length - 2} more` : ""}` : "", off ? `${off} switched off` : "", hadHabit.value && x.habitOn ? `${players[habitSolved.value].name}'s habit from the first solve` : ""].filter(Boolean).join(" · ");
  },
});
const { sets: lockSets, cur: curSet, current: currentSet, busy: setsBusy, note: setsNote, full: setsFull } = ls;
/** A locked solve leaving the screen takes its exact turn solve with it: step back out of that turn. */
function leaveExact() { if (exactAt.value?.which === "locked") { const n = exactAt.value.prefix.length - 1; exactAt.value = null; exactSummary.value = null; if (which.value === "locked") { history.value = history.value.slice(0, n); line.value = line.value.slice(0, n); } } }
async function dropLocked() { leaveExact(); const s = await sapi.mwRelock([], false); summary.value = { ...s, locked: false, error: null }; }
const setRows = computed(() => lockSets.value.map((x) => ({ id: x.id, name: x.name, kind: x.kind, ready: ls.ready(x.id), stale: x.id === curSet.value ? lockStale.value : x.snap.stale, ev: x.ev, baseEv: x.baseEv, what: x.what })));
const pickSet = (id: number) => ls.pick(id);
async function newSet() { if (await ls.add("locks", "Lock set")) { lockOpen.value = true; setsNote.value = "A new, empty set. Go to a decision and add a lock; the other sets stay as they are."; } }
const removeSet = (id: number) => ls.remove(id);
const copySet = (id: number) => ls.duplicate(id, (x) => ({ ...x, stale: true, roundedAt: 0, onePlay: "", onePlayCost: null }));
const renameSet = (id: number, name: string) => ls.rename(id, name);
// a locked solve on screen always belongs to a set: the first solve's habit and a saved file's locks get one here
watch(() => !!summary.value?.locked && !curSet.value, (on) => { if (on) ls.adopt(hadHabit.value && habitOn.value && !manualLocks.value.length ? `Vs ${players[habitSolved.value].name}'s habit` : "Lock set"); });
const recordSet = (s: api.Summary3) => ls.record(s.locked_ev?.[heroSolved.value] ?? s.base_ev[heroSolved.value], s.base_ev[heroSolved.value]);
async function costOfOnePlay(a: number) {
  const v = node.value; if (!v || v.kind !== "player") return;
  const nameOf = `Always ${actionText(v.actions[a]).toLowerCase().replace(/^(check|bet|raise|call|fold)s\b/, "$1")}`;
  const before = curSet.value; const mine = await ls.add("simple", nameOf); if (!mine) { furtherNote.value = setsNote.value; furtherBad.value = true; return; }
  relocking.value = true; onePlayRunning.value = true; lockError.value = ""; lockNote.value = ""; roundedAt.value = 0; onePlay.value = ""; onePlayCost.value = null; furtherNote.value = "";
  const p = v.player; const what = `Always ${actionText(v.actions[a]).toLowerCase().replace(/^(check|bet|raise|call|fold)s\b/, "$1")}`;
  const lock: api.ManualLock3 = { history: [...history.value], cells: [], freqs: v.actions.map((_x, i) => (i === a ? 1 : 0)) };
  const timer = window.setInterval(async () => { try { progress.value = await api.mwProgress(); } catch { /* ignore */ } }, 400);
  try {
    const s = await sapi.mwRelock([lock], false);
    if (s.error) { lockError.value = s.error === "Solve cancelled" ? "Stopped. The normal solve is still here." : s.error; summary.value = { ...s, error: null }; furtherNote.value = lockError.value; furtherBad.value = true; await ls.remove(mine); if (before) await ls.pick(before); }
    else {
      summary.value = s; which.value = "locked"; lockStale.value = false; saveState.value = ""; if (exactAt.value?.which === "locked") exactAt.value = null; onePlay.value = what.toLowerCase();
      const after = s.locked_ev?.[p] ?? s.base_ev[p]; const loss = Math.max(0, s.base_ev[p] - after);
      onePlayCost.value = { what, who: players[p].name, loss, pct: (100 * loss) / Math.max(1, pot.value * solvedScale.value), simple: after, solved: s.base_ev[p] };
      recordSet(s);
    }
    await load();
  } catch (e) { furtherNote.value = String((e as Error).message ?? e); furtherBad.value = true; }
  finally { window.clearInterval(timer); relocking.value = false; onePlayRunning.value = false; }
}
const roundPct = ref(25); const roundAt = computed(() => Math.max(1, Math.min(50, Number(roundPct.value) || 25)) / 100); const roundedAt = ref(0); const roundRunning = ref(false);
async function costOfRounding() {
  const before = curSet.value; const mine = await ls.add("simple", `Less mixing ${Math.round(roundAt.value * 100)}%`); if (!mine) { furtherNote.value = setsNote.value; furtherBad.value = true; return; }
  relocking.value = true; roundRunning.value = true; lockError.value = ""; lockNote.value = "";
  const timer = window.setInterval(async () => { try { progress.value = await api.mwProgress(); } catch { /* ignore */ } }, 400);
  try {
    const s = await sapi.mwRelock([], false, { player: heroSolved.value, share: roundAt.value });
    if (s.error) { lockError.value = s.error === "Solve cancelled" ? "Stopped. The normal solve is still here." : s.error; summary.value = { ...s, error: null }; furtherNote.value = lockError.value; furtherBad.value = true; roundedAt.value = 0; onePlay.value = ""; await ls.remove(mine); if (before) await ls.pick(before); }
    else { summary.value = s; roundedAt.value = roundAt.value; onePlay.value = ""; which.value = "locked"; lockStale.value = false; saveState.value = ""; if (exactAt.value?.which === "locked") exactAt.value = null; recordSet(s); }
    await load();
  } catch (e) { furtherNote.value = String((e as Error).message ?? e); furtherBad.value = true; }
  finally { window.clearInterval(timer); relocking.value = false; roundRunning.value = false; }
}
const copied = ref("");
const R13 = "AKQJT98765432";
const cellHand = (i: number) => { const r = Math.floor(i / 13), k = i % 13; return r === k ? R13[r] + R13[k] : r < k ? R13[r] + R13[k] + "s" : R13[k] + R13[r] + "o"; };
async function copyRange(action: number) {
  const v = node.value; if (!v || v.kind !== "player") return;
  const weights = new Map<string, number>();
  v.grid.forEach((c, i) => {
    const left = c.full > 0 ? Math.min(1, c.weight / c.full) : 0;
    const w = Math.round(left * (action < 0 ? 1 : c.freqs[action] ?? 0) * 100) / 100;
    if (w >= 0.01) weights.set(cellHand(i), Math.min(1, w));
  });
  const text = formatRange({ weights, extras: [] });
  try { await navigator.clipboard.writeText(text); copied.value = text ? `Copied (${rangePercent({ weights, extras: [] }).toFixed(1)}% of hands)` : "Nothing to copy: no hands take this action"; }
  catch { copied.value = "Could not reach the clipboard"; }
  window.setTimeout(() => { copied.value = ""; }, 2500);
}
async function chartPicture(how: "copy" | "save") {
  const v = node.value; if (!v || v.kind !== "player") return;
  const who = players[v.player].name;
  const cv = drawChart({
    title: `${who} on ${v.board.map((c) => (c[0] === "T" ? "10" : c[0]) + SUIT_SYMBOL[c[1]]).join(" ")}`,
    sub: `Three players: ${players.map((p) => p.name).join(", ")}. ${steps.value.filter((x) => !x.card).map((x) => `${x.who} ${x.text.toLowerCase()}`).join(" › ") || "First decision"}. Pot ${money(v.pot)}.`,
    grid: v.grid.map((c) => ({ ...c, reach: c.weight })) as unknown as api2.Cell[], actions: v.actions.map((a) => actionText(a)), freqs: v.action_freqs, colors: colors.value, dark: document.documentElement.classList.contains("dark"),
  });
  try {
    if (how === "copy") { await copyPicture(cv); copied.value = "Picture copied"; }
    else if (await savePicture(cv, `${who} ${v.board.join("")}.png`.replace(/[^\w .-]+/g, " "))) copied.value = "Picture saved";
  } catch (e) { copied.value = how === "copy" ? "Could not copy a picture here; use save" : String((e as Error).message ?? e); }
  window.setTimeout(() => { copied.value = ""; }, 2500);
}
async function relockNow() {
  if (!curSet.value) ls.adopt("Lock set");
  roundedAt.value = 0; onePlay.value = "";
  relocking.value = true; lockError.value = ""; progress.value = [2, 0, spec.value.max_iter, 100, 0];
  const timer = window.setInterval(async () => { try { progress.value = await api.mwProgress(); } catch { /* ignore */ } }, 400);
  try {
    lockNote.value = "";
    const withHabit = useHabit.value;
    const s = await sapi.mwRelock(activeLocks.value, withHabit);
    if (!s.error) solvedHabit.value = withHabit;
    if (s.error) { lockError.value = s.error === "Solve cancelled" ? "Stopped. The normal solve is still here." : s.error; summary.value = { ...s, error: null }; which.value = "base"; }
    else { summary.value = s; which.value = "locked"; lockStale.value = false; saveState.value = ""; exactAt.value = exactAt.value?.which === "locked" ? null : exactAt.value; recordSet(s); }
    await load();
  } catch (e) { lockError.value = String((e as Error).message ?? e); }
  finally { window.clearInterval(timer); relocking.value = false; }
}

async function goto(n: number) { history.value = history.value.slice(0, n); line.value = line.value.slice(0, n); await load(); }
async function setWhich(w: "base" | "locked") {
  which.value = w;
  try { await load(); }
  catch {
    // the other solution has no exact solve for this turn card: step back to where the flop betting ends
    const n = exactAt.value ? exactAt.value.prefix.length - 1 : 0;
    history.value = history.value.slice(0, n); line.value = line.value.slice(0, n);
    await load();
  }
}

const colors = computed(() => actionColors(node.value?.actions ?? []));
const money = (x: number) => (solvedScale.value > 1 ? `${x < -0.5 ? "-" : ""}${(Math.abs(x) / solvedScale.value).toFixed(1)} bb` : `${x < -0.5 ? "-" : ""}$${Math.abs(Math.round(x))}`);
const money1 = (x: number) => (solvedScale.value > 1 ? `${x < -0.5 ? "-" : ""}${(Math.abs(x) / solvedScale.value).toFixed(2)} bb` : `${x < -0.05 ? "-" : ""}$${Math.abs(x).toFixed(1)}`);
const pct = (x: number) => `${Math.round(x * 100)}%`;
const pct1 = (x: number) => `${(x * 100).toFixed(x > 0 && x < 0.1 ? 1 : 0)}%`;
const actionText = (a: string) => a.replace(/^(Bet|Raise to|All-in) (\d+)/, (_m, v, n) => `${v === "Bet" ? "Bets" : v === "Raise to" ? "Raises to" : "All-in"} ${money(Number(n))}`)
  .replace(/^Fold$/, "Folds").replace(/^Check$/, "Checks").replace(/^Call$/, "Calls");
const mixText = (f: number[]) => {
  const acts = node.value?.actions ?? [];
  const parts = f.map((x, i) => [x, i]).filter(([x]) => x >= 0.005).sort((a, b) => b[0] - a[0]).map(([x, i]) => `${actionText(acts[i]).toLowerCase()} ${pct(x)}`);
  return parts.join(", ");
};
const steps = computed<Step[]>(() => line.value.map((st, k) => {
  if (st.player >= 0) return { who: players[st.player].name, text: st.label };
  const [street] = st.label.split(" ");
  return { who: street, text: st.label, card: cardStr(history.value[k]) };
}));
const nowText = computed(() => {
  const v = node.value; if (!v) return "";
  return v.kind === "player" ? `${players[v.player].name} to act` : v.kind === "chance" ? `Deal the ${v.street === "flop" ? "turn" : "river"}` : "Hand over";
});
// squares where the exact hands do not all play alike (20 points or more apart on some action)
const suitMarks = computed(() => {
  const lo = new Map<number, number[]>(); const hi = new Map<number, number[]>();
  for (const c of node.value?.combos ?? []) {
    if (c.weight < 0.02) continue;
    const a = lo.get(c.cell), b = hi.get(c.cell);
    if (!a || !b) { lo.set(c.cell, [...c.freqs]); hi.set(c.cell, [...c.freqs]); continue; }
    c.freqs.forEach((f, i) => { a[i] = Math.min(a[i], f); b[i] = Math.max(b[i], f); });
  }
  const out = new Set<number>();
  lo.forEach((a, cell) => { const b = hi.get(cell)!; if (a.some((x, i) => b[i] - x >= 0.2)) out.add(cell); });
  return out;
});
const cellCombos = computed(() => (node.value?.combos ?? []).filter((c) => c.cell === selected.value && (!typeHands.value || typeHands.value.has(c.hand))).sort((a, b) => b.ev - a.ev));
// a type of hand picked in "play by type of hand": the chart fades every square that holds none of it
const typePick = ref<Record<string, "show" | "hide">>({});
const typeOn = computed(() => Object.keys(typePick.value).length > 0);
const typeText = computed(() => {
  const of = (m: string) => Object.entries(typePick.value).filter(([, v]) => v === m).map(([k]) => k.toLowerCase());
  const [show, hide] = [of("show"), of("hide")];
  return [show.length ? `Showing ${show.join(", ")} only.` : "", hide.length ? `Hiding ${hide.join(", ")}.` : ""].filter(Boolean).join(" ");
});
const typeHands = computed<Set<string> | null>(() => {
  const n = node.value;
  if (!n || !typeOn.value || n.kind !== "player") return null;
  const show = new Set(Object.entries(typePick.value).filter(([, v]) => v === "show").map(([k]) => k));
  const hide = new Set(Object.entries(typePick.value).filter(([, v]) => v === "hide").map(([k]) => k));
  const out = new Set<string>();
  for (const c of n.combos) {
    if (c.weight <= 0 || c.hand.length !== 4) continue;
    const k = classify(c.hand, n.board); const types = [k.made as string, ...(k.draws as string[])];
    if (types.some((t) => hide.has(t))) continue;
    if (!show.size || types.some((t) => show.has(t))) out.add(c.hand);
  }
  return out;
});
const typeLit = computed<boolean[] | null>(() => {
  const n = node.value; const hands = typeHands.value;
  if (!n || !hands) return null;
  const lit = new Array<boolean>(169).fill(false);
  for (const c of n.combos) if (hands.has(c.hand)) lit[c.cell] = true;
  return lit;
});
// one action shown alone: click it in the chart's colour key
const soloAct = ref<number | null>(null);
watch(node, () => { soloAct.value = null; });
const shownLit = computed<boolean[] | null>(() => {
  const n = node.value; const a = soloAct.value; const t = typeLit.value;
  if (!n || a === null) return t;
  return n.grid.map((c, i) => (!t || t[i]) && c.weight > 0 && (c.freqs[a] ?? 0) >= 0.005);
});
// squares picked by hand with the brush (the "Pick squares" switch under the chart)
const painting = ref(false); const pickedCells = ref<Set<number>>(new Set());
function paintCell(i: number, on: boolean) { const n = new Set(pickedCells.value); if (on) n.add(i); else n.delete(i); pickedCells.value = n; }
watch(node, (a, b) => { if (a?.kind !== "player" || b?.kind !== "player" || a.player !== b.player) { pickedCells.value = new Set(); } });
/** The exact hands picked out on the chart: squares picked by hand, a type of hand, the action shown alone, or any of them together. Null when nothing is picked. */
const shownHands = computed<Set<string> | null>(() => {
  const n = node.value; const a = soloAct.value; const t = typeHands.value;
  const sq = pickedCells.value;
  if (!n || n.kind !== "player" || (a === null && !t && !sq.size)) return null;
  const out = new Set<string>();
  for (const c of n.combos) { if (c.weight > 0.0005 && c.hand.length === 4 && (!sq.size || sq.has(c.cell)) && (!t || t.has(c.hand)) && (a === null || (c.freqs[a] ?? 0) >= 0.005)) out.add(c.hand); }
  return out.size ? out : null;
});
const shownWhat = computed(() => {
  const types = Object.entries(typePick.value).filter(([, v]) => v === "show").map(([k]) => k); const hidden = Object.entries(typePick.value).filter(([, v]) => v === "hide").map(([k]) => k);
  const parts: string[] = []; const n = node.value;
  if (pickedCells.value.size) parts.push(`${pickedCells.value.size} picked square${pickedCells.value.size === 1 ? "" : "s"}`);
  if (types.length) parts.push(`${parts.length ? "of " : ""}${types.join(", ")}`); else if (hidden.length) parts.push(`${parts.length ? "without" : "every hand except"} ${hidden.join(", ")}`);
  if (soloAct.value !== null && n) parts.push(`${parts.length ? "that" : "Hands that"} ${actionText(n.actions[soloAct.value]).toLowerCase()}`);
  const text = parts.join(" "); return text ? text[0].toUpperCase() + text.slice(1) : "The hands shown";
});
const soloNote = computed(() => {
  const n = node.value; const a = soloAct.value; if (!n || a === null) return "";
  let all = 0, part = 0, kinds = 0;
  for (const c of n.combos) { all += c.weight; const f = c.freqs[a] ?? 0; part += c.weight * f; if (c.weight > 0.0005 && f >= 0.005) kinds++; }
  if (!all) return "";
  return `Only ${actionText(n.actions[a])}: ${kinds} exact hands take it at least sometimes; together it is ${Math.round((part / all) * 100)}% of the range.`;
});
const stillIn = computed(() => players.filter((_p, i) => !node.value?.folded[i]).map((p) => p.name).join(" and "));
const worstGain = computed(() => {
  const g = which.value === "base" ? summary.value?.base_gain_pct : summary.value?.locked_gain_pct;
  return Math.max(0, ...(g ?? [0]));
});
const evLine = (ev: number[]) => players.map((p, i) => `${p.name} ${money1(ev[i])}`).join(", ");
const notes = computed(() => {
  const v = node.value; if (!v || v.kind !== "player") return [];
  const out: string[] = []; const name = players[v.player].name;
  const aggr = v.actions.map((a, i) => (/^(Bet|Raise|All-in)/.test(a) ? v.action_freqs[i] : 0)).reduce((s, x) => s + x, 0);
  const facing = v.actions[0] === "Fold";
  if (facing) {
    const callAmt = Math.max(...v.invested) - v.invested[v.player];
    out.push(`${name} must call ${money(callAmt)} to win ${money(v.pot)}, and folds ${pct(v.action_freqs[0])} of the time.`);
    const behind = [0, 1, 2].filter((i) => i !== v.player && !v.folded[i] && v.invested[i] < Math.max(...v.invested)).length;
    if (behind) out.push("A player still to act behind makes calling riskier, so expect tighter calls than heads-up.");
  } else {
    out.push(aggr < 0.15 ? `${name} checks almost everything here (${pct(1 - aggr)}).` : `${name} bets ${pct(aggr)} of the time and checks the rest.`);
    const weak = v.buckets[2]; const strong = v.buckets[0];
    if (weak && strong && aggr >= 0.05) out.push(`Strong hands bet ${pct(1 - strong.freqs[0])}; weak hands bluff ${pct(1 - weak.freqs[0])}. Against two players, bluffs must get through both.`);
  }
  if (other.value && other.value.kind === "player") {
    let big = 0; let bi = 0;
    v.action_freqs.forEach((f, i) => { const d = f - (other.value!.action_freqs[i] ?? 0); if (Math.abs(d) > Math.abs(big)) { big = d; bi = i; } });
    if (Math.abs(big) >= 0.03) out.push(`Biggest change ${which.value === "locked" ? (manualLocks.value.length ? "with the locks" : "against the habit") : manualLocks.value.length ? "compared with the locked solve" : "compared with the habit solve"}: ${actionText(v.actions[bi]).toLowerCase()} ${big > 0 ? "more" : "less"} often (${pct1(Math.abs(big))} ${big > 0 ? "up" : "down"}).`);
  }
  return out;
});

// ---------- layout: the same columns, tabs and keys as the two-player result ----------
const wideNow = ref(window.innerWidth >= 1240);
const onResize = () => { wideNow.value = window.innerWidth >= 1240; };
onMounted(() => window.addEventListener("resize", onResize));
onBeforeUnmount(() => window.removeEventListener("resize", onResize));
const wide = computed(() => wideNow.value && !props.narrow);
type SideTab = "overview" | "ranges" | "tools" | "review";
const sideTab = ref<SideTab>("overview");
const sideTabs = computed<{ id: SideTab; label: string }[]>(() => [
  { id: "overview", label: "Overview" }, { id: "ranges", label: "Range details" }, { id: "tools", label: "Simplify & notes" },
  ...(review.value || reviewError.value ? [{ id: "review" as SideTab, label: "Hand review" }] : []),
]);

// ---------- review of a pasted hand: each of the tracked player's decisions priced against the normal solve ----------
const review = ref<api.Review3 | null>(null); const reviewError = ref(""); const reviewHand = ref("");
const reviewRows = computed(() => (review.value?.rows ?? []).map((r, i) => ({ r, i })).filter((x) => x.r.hero));
async function runReview() {
  review.value = null; reviewError.value = "";
  const p = lastPayload;
  if (!p?.line?.length || !p.heroHand) return;
  reviewHand.value = p.heroHand;
  const steps = p.line.map((st) => (st.kind === "action" ? { ...st, to: Math.round(st.to * solvedScale.value * 100) / 100 } : st));
  try { review.value = await sapi.mwReview("base", heroSolved.value, p.heroHand, steps); }
  catch (e) { reviewError.value = String((e as Error).message ?? e).replace(/^"|"$/g, ""); }
}
watch(() => !!(review.value || reviewError.value), (on) => { sideTab.value = on ? "review" : sideTab.value === "review" ? "overview" : sideTab.value; });
const reviewAction = (r: api.Review3Row, a: number) => actionText(r.actions[a]);
const reviewVerdict = (r: api.Review3Row) => {
  const share = r.freqs[r.chosen] ?? 0; const small = r.loss <= 0.005 * r.pot;
  if (r.chosen === r.best || small) return share >= 0.05 ? "Fine: the solve does this too" : "Costs almost nothing, though the solve rarely does it";
  return r.loss >= 0.05 * r.pot ? "A real mistake" : "A small mistake";
};
/** bets by the other players that the solve has no exact size for */
const reviewSizeNotes = computed(() => (review.value?.rows ?? []).filter((r) => !r.hero && r.played_as).map((r) =>
  `On the ${r.street}, ${players[r.player].name}'s ${r.played_as!.split(" to ")[0]} of ${money(Number(r.played_as!.split(" to ")[1]))} is read as ${reviewAction(r, r.chosen).toLowerCase()}, the closest size in the solve, so the figures after it are for that size.`));
/** For reviewing many hands in turn: solves the spot here, prices the hand's decisions (solving the turn card exactly when the flop solve did not deal it) and returns them in plain form. */
async function reviewCustom(p: Custom3): Promise<ReviewOutcome> {
  const began = Date.now(); const secs = () => Math.round((Date.now() - began) / 1000);
  const none = { rows: [], startPot: 0, stopped: null };
  const r = await loadCustom({ ...p, habitSeat: -1, profile: null });
  if (!r.ok) return { ok: false, error: r.error || "The solve did not finish.", ...none, secs: secs() };
  if (review.value?.needs_turn) await continueReview();
  const rv = review.value;
  if (!rv) return { ok: false, error: reviewError.value || "This hand has no play after the flop to review.", ...none, secs: secs() };
  const rows = rv.rows.filter((x) => x.hero).map((x) => ({ street: x.street, pot: x.pot, did: reviewAction(x, x.chosen), best: reviewAction(x, x.best), didVerb: verbOf(x.actions[x.chosen]), bestVerb: verbOf(x.actions[x.best]), loss: x.loss, share: x.freqs[x.chosen] ?? 0, nearest: !!x.played_as }));
  return { ok: true, error: "", rows, startPot: pot.value * solvedScale.value, stopped: rv.stopped, secs: secs() };
}
const reviewBusy = ref(false);
const cardLabel = (c: string) => `${c[0] === "T" ? "10" : c[0]}${SUIT_SYMBOL[c[1]] ?? c[1]}`;
/** Solves the hand's turn card exactly (it was not in the flop solve's sample) and runs the review again. */
async function continueReview() {
  const need = review.value?.needs_turn; if (!need || reviewBusy.value) return;
  reviewBusy.value = true;
  try {
    if (which.value !== "base") await setWhich("base");
    await goto(0);
    for (const h of need.history) { const v = node.value; if (!v || v.kind !== "player") break; await play(h); }
    await deal(need.card);
    if (!resolveError.value) { await runReview(); sideTab.value = "review"; }
  } finally { reviewBusy.value = false; }
}
/** Opens the result at one decision of the reviewed hand. */
async function showReviewRow(r: api.Review3Row) {
  if (which.value !== "base") await setWhich("base");
  await goto(0);
  for (const h of r.history) { const v = node.value; if (!v) break; if (v.kind === "player") await play(h); else await deal(h); }
}
const spotTitle = computed(() => {
  const v = node.value; if (!v) return "";
  const start = pot.value * solvedScale.value;
  return `${players.map((p) => p.name).join(", ")}: three players, ${money(start)} in the pot at the start, ${sameStacks.value ? `${money(stacks[0] * solvedScale.value)} behind each` : `${players.map((_p, i) => money(stacks[i] * solvedScale.value)).join(" / ")} behind`}.`;
});
// the same, in two short lines for the line bar's first card
const startLines = computed(() => {
  const start = pot.value * solvedScale.value; const short = (n: string) => n.replace(/^You \((.*)\)$/, "$1 (you)");
  return [players.map((p) => short(p.name)).join(" · "), `${money(start)} pot · ${sameStacks.value ? `${money(stacks[0] * solvedScale.value)} behind each` : players.map((_p, i) => money(stacks[i] * solvedScale.value)).join(" / ") + " behind"}`];
});
// keys: a number takes that action; up, down and Enter choose one; left or Backspace goes back a step; Home goes to the start
const kbd = ref(-1);
watch(node, () => { kbd.value = -1; });
// how often the line on screen is taken: each action's share of the whole range, multiplied along the line (cards are not counted)
const lineProb = computed(() => line.value[line.value.length - 1]?.p ?? 1);
const probText = (p: number) => (p >= 0.1 ? pct(p) : p >= 0.01 ? `${(p * 100).toFixed(1)}%` : "under 1%");
// a clicked square belongs to the player who was acting: it is dropped when someone else is to act
watch(() => (node.value?.kind === "player" ? node.value.player : -1), () => { selected.value = null; });
// the trainer takes the place of the result while it is open
const practiceOn = ref(false);
const pEngine = engine3(sapi);
/** in a prize-money solve a cost is a share of the prize pool */
const prizeCost = computed(() => { const k = summary.value?.icm?.pct_per_chip; return k ? (chips: number) => `${(chips * k).toFixed(chips * k < 0.095 ? 3 : 2)}% of the prize pool` : undefined; });
const startPot = ref(0);
/** the pot when the spot began: the pot on screen less what has gone in since */
const rootPot = () => { const v = node.value; return v ? v.pot - v.invested.reduce((a, b) => a + b, 0) : pot.value; };
function onKey(ev: KeyboardEvent) {
  if (practiceOn.value) return;
  if (!props.active || step.value !== "results" || relocking.value || ev.ctrlKey || ev.metaKey || ev.altKey) return;
  const t = ev.target as HTMLElement | null;
  if (t && (t.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName))) return;
  const v = node.value; if (!v) return;
  const n = v.kind === "player" ? v.actions.length : 0;
  const k = ev.key;
  if (k === "ArrowLeft" || k === "Backspace") { if (history.value.length) { ev.preventDefault(); void goto(history.value.length - 1); } return; }
  if (k === "Home") { if (history.value.length) { ev.preventDefault(); void goto(0); } return; }
  if (!n) return;
  if (k === "ArrowDown") { ev.preventDefault(); kbd.value = (kbd.value + 1) % n; return; }
  if (k === "ArrowUp") { ev.preventDefault(); kbd.value = (kbd.value + n - 1 + (kbd.value < 0 ? 1 : 0)) % n; return; }
  if ((k === "Enter" || k === "ArrowRight") && kbd.value >= 0 && kbd.value < n) {
    if (t && t.tagName === "BUTTON" && k === "Enter") return; // let a focused button act as itself
    ev.preventDefault(); void play(kbd.value); return;
  }
  if (/^[1-9]$/.test(k) && Number(k) <= n) { ev.preventDefault(); void play(Number(k) - 1); }
}
onMounted(() => window.addEventListener("keydown", onKey));
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));

// ---------- fewer sizes: the rarely used bets and raises, and the same spot solved without them in a new tab ----------
const rarePct = ref(3); const rareAt = computed(() => Math.max(1, Math.min(95, Number(rarePct.value) || 3)) / 100); const rare = ref<api.RareLine3[] | null>(null); const rareBusy = ref(false); const rareError = ref(""); const simplerBusy = ref("");
if (props.slot) reportWhile(`result-${props.slot}`, () => (resolving.value ? "Exact turn" : relocking.value ? "Node lock" : furthering.value ? "Solving further" : simplerBusy.value ? "Simpler tree" : ""), () => progressPct.value,
  () => (resolving.value ? "Solving this turn card exactly." : relocking.value ? "Solving again with the locked decisions." : furthering.value ? "Taking this solve closer to balanced play." : "Solving the spot again without the rarely used bets, in a new tab."));
const canSimpler = computed(() => !!lastPayloadSet.value && !!props.openNew);
const rareLabel = (r: api.RareLine3) => r.label.replace(/(Bet|Raise to|All-in) (\d+)/g, (_m, w: string, n: string) => `${w} ${money(Number(n))}`);
async function findRare() {
  rareBusy.value = true; rareError.value = ""; rare.value = null;
  try { rare.value = await sapi.mwRare(rareAt.value); } catch (e) { rareError.value = String((e as Error).message ?? e).replace(/^"|"$/g, ""); }
  finally { rareBusy.value = false; }
}
watch(rareAt, () => { rare.value = null; });
async function solveSimpler() {
  if (!lastPayload || !rare.value?.length || !props.openNew) return;
  // the habit is left out: the simpler tree is compared with normal play
  const p: Custom3 = { ...lastPayload, habitSeat: -1, profile: null, removed: [...(lastPayload.removed ?? []), ...rare.value.map((r) => r.edit)] };
  simplerBusy.value = "Solving the simpler tree…"; rareError.value = "";
  const cards = lastPayload.board.map((c) => { const r = RANK_CHARS[c >> 2]; return (r === "T" ? "10" : r) + SUIT_SYMBOL[SUIT_CHARS[c & 3]]; }).join(" ");
  try { const r = await props.openNew(p, `Simpler: ${cards} · ${lastPayload.names.join(", ")}`); if (!r.ok) rareError.value = r.error; }
  catch (e) { rareError.value = String((e as Error).message ?? e); }
  finally { simplerBusy.value = ""; }
}

// ---------- one more bet or raise size at the decision on screen ----------
const sizeOpen = ref(false); const sizePct = ref(150); const sizeTimes = ref(4); const sizeBusy = ref(""); const sizeError = ref("");
const facingBet = computed(() => { const v = node.value; return !!v && v.kind === "player" && Math.max(...v.invested) > v.invested[v.player] + 1e-9; });
const canAddSize = computed(() => lastPayloadSet.value && !!props.openNew && node.value?.kind === "player" && !node.value.exact && which.value === "base");
/** The new size in chips, and what is wrong with it if anything. A bet is the chips put in; a raise is the total raised to on this street. */
const newSize = computed(() => {
  const v = node.value; if (!v || v.kind !== "player") return { chips: 0, text: "", problem: "No decision here." };
  const base = v.street_base ?? 0, most = Math.max(...v.invested), mine = v.invested[v.player];
  const faced = most - base; // the bet or raise faced, as an amount on this street
  const chips = facingBet.value ? Math.round(faced * (Number(sizeTimes.value) || 0)) : Math.round(v.pot * (Number(sizePct.value) || 0) / 100);
  const allIn = mine + v.stacks[v.player] - base; // everything this player can have in on this street
  const text = chips > 0 ? `= ${facingBet.value ? "raise to" : "bet"} ${money(chips)}` : "";
  const least = (lastPayload?.format === "cash" ? lastPayload.minBet ?? 0 : 1) * solvedScale.value;
  let problem = "";
  if (chips <= 0) problem = "Type a size.";
  else if (!facingBet.value && chips < least) problem = `A bet has to be at least one big blind (${money(least)}).`;
  else if (facingBet.value && chips < faced + Math.max(least, most - mine)) problem = `A raise has to be to at least ${money(faced + Math.max(least, most - mine))}.`;
  else if (chips >= allIn) problem = `That is all-in or more (${money(allIn)} is everything).`;
  else if (v.action_amounts.some((x, i) => Math.abs(x - (base + chips)) < 0.5 && /^(Bet|Raise)/.test(v.actions[i]))) problem = "That size is already an option here.";
  return { chips, text, problem };
});
/** `here`: solve in this tab, in place of the result on screen; otherwise in a new tab beside it. */
async function solveWithSize(here: boolean) {
  const v = node.value; if (!lastPayload || !v || v.kind !== "player" || newSize.value.problem) return;
  sizeError.value = "";
  const chips = newSize.value.chips;
  // the habit is left out, as for the simpler tree: the new tree is compared with normal play
  const p: Custom3 = { ...lastPayload, habitSeat: -1, profile: null, line: undefined, goto: [...history.value], added: [...(lastPayload.added ?? []), `${v.edit_line ?? ""}+${chips}`] };
  const cards = lastPayload.board.map((c) => { const r = RANK_CHARS[c >> 2]; return (r === "T" ? "10" : r) + SUIT_SYMBOL[SUIT_CHARS[c & 3]]; }).join(" ");
  sizeBusy.value = "Solving with the new size…";
  try {
    const r = here ? await loadCustom(p) : await props.openNew?.(p, `With ${facingBet.value ? "raise to" : "bet"} ${money(chips)}: ${cards} · ${lastPayload.names.join(", ")}`);
    if (r && !r.ok) sizeError.value = r.error;
  } catch (e) { sizeError.value = String((e as Error).message ?? e).replace(/^"|"$/g, ""); }
  finally { sizeBusy.value = ""; }
}

// ---------- your hand: one exact hand followed through the result ----------
const myHandInput = ref(""); const myHand = ref(""); const myHandError = ref("");
const myView = computed(() => node.value?.tracked ?? null);
const myCompare = computed(() => other.value?.tracked ?? null);
const normHand = (s: string) => {
  const t = s.replace(/\s/g, "");
  if (!/^[2-9tjqkaTJQKA][cdhsCDHS][2-9tjqkaTJQKA][cdhsCDHS]$/.test(t)) return "";
  return t[0].toUpperCase() + t[1].toLowerCase() + t[2].toUpperCase() + t[3].toLowerCase();
};
const myCell = computed(() => {
  if (!myHand.value) return null;
  const r1 = R13.indexOf(myHand.value[0]), r2 = R13.indexOf(myHand.value[2]);
  const [hi, lo] = r1 <= r2 ? [r1, r2] : [r2, r1];
  return hi === lo ? hi * 13 + hi : myHand.value[1] === myHand.value[3] ? hi * 13 + lo : lo * 13 + hi;
});
async function trackHand() {
  const h = normHand(myHandInput.value);
  if (!h) { myHandError.value = "Type two cards with suits, like AhKd or 7c7d."; return; }
  if (h.slice(0, 2) === h.slice(2)) { myHandError.value = "Those are the same card twice."; return; }
  myHandError.value = ""; myHand.value = h; myHandInput.value = h;
  try { await load(); } catch (e) { myHandError.value = String((e as Error).message ?? e); }
}
const trackNamed = (h: string) => { myHandInput.value = h; return trackHand(); };
async function untrack() { myHand.value = ""; myHandInput.value = ""; myHandError.value = ""; await load(); }
// a roll of 1 to 100 for following a mixed strategy with the tracked hand
const roll = ref(1 + Math.floor(Math.random() * 100));
const reroll = () => { roll.value = 1 + Math.floor(Math.random() * 100); };
const rollPick = computed(() => {
  const f = myView.value?.acting ? myView.value.freqs : null; if (!f || !f.length) return -1;
  let acc = 0;
  for (let a = 0; a < f.length; a++) { acc += f[a] * 100; if (roll.value <= acc + 1e-6) return a; }
  return f.length - 1;
});
watch(() => history.value.join(), reroll);

// ---------- table drawing, takeaway and notebook ----------
// The table sits at the top of the side column, as on the two-player result; hidden, the three boxes take its place.
const tableOn = ref(true);
try { tableOn.value = localStorage.getItem("pontiac.table3") !== "off"; } catch { /* no storage: keep it on */ }
function toggleTable() { tableOn.value = !tableOn.value; try { localStorage.setItem("pontiac.table3", tableOn.value ? "on" : "off"); } catch { /* not remembered */ } }

const takeaway = ref(""); const noteSaved = ref(false); const noteCopied = ref(false); const notebookOpen = ref(false);
/** A note about the point on screen: the spot, the line so far and what the player to act does. */
function suggestTakeaway(): string {
  const v = node.value; if (!v) return "";
  const spot = `Three players (${players.map((p) => p.name).join(", ")}), pot ${money(pot.value * solvedScale.value)} at the start, ${sameStacks.value ? `${money(stacks[0] * solvedScale.value)} behind each` : `stacks ${players.map((_p, i) => money(stacks[i] * solvedScale.value)).join(" / ")}`}.`;
  const sofar = steps.value.map((s) => (s.card ? `${s.who} ${s.card}` : `${s.who} ${s.text.charAt(0).toLowerCase()}${s.text.slice(1)}`)).join(", ");
  let text = `${spot} On ${v.board.join(" ")}${sofar ? ` after ${sofar}` : ""}: `;
  if (v.kind === "player") {
    const name = players[v.player].name;
    const mix = v.actions.map((a, i) => ({ a: actionText(a).toLowerCase(), f: v.action_freqs[i] })).filter((x) => x.f >= 0.005).sort((x, y) => y.f - x.f).map((x) => `${x.a} ${pct(x.f)}`).join(", ");
    text += `${which.value === "locked" && summary.value?.locked ? `${lockedLabel.value.toLowerCase()}, ` : "game-theory play, "}${name}: ${mix}.`;
    if (other.value && other.value.kind === "player" && summary.value?.locked) {
      const o = other.value;
      const omix = o.actions.map((a, i) => ({ a: actionText(a).toLowerCase(), f: o.action_freqs[i] })).filter((x) => x.f >= 0.005).sort((x, y) => y.f - x.f).map((x) => `${x.a} ${pct(x.f)}`).join(", ");
      text += ` ${which.value === "locked" ? "Normal strategy" : lockedLabel.value}: ${omix}.`;
    }
  } else if (v.kind === "chance") {
    text += `the ${v.street} betting is over with ${money(v.pot)} in the pot.`;
  } else {
    text += v.result === "fold" ? `${players[v.winner].name} wins the ${money(v.pot)} pot.` : `${stillIn.value} go to showdown for ${money(v.pot)}.`;
  }
  if (v.has_ev) text += ` Average result: ${evLine(v.ev)}.`;
  return text + " [Lockpick GTO solve]";
}
function saveTakeaway() { if (!addNote(takeaway.value)) return; noteSaved.value = true; setTimeout(() => (noteSaved.value = false), 1800); }
async function copyTakeaway() { try { await navigator.clipboard.writeText(takeaway.value); noteCopied.value = true; setTimeout(() => (noteCopied.value = false), 1500); } catch { /* clipboard refused: nothing copied */ } }

onMounted(() => {
  pickScenario("open_two");
  startMemoryWatch();
});
</script>

<style scoped>
.step-title { @apply font-display font-extrabold text-lg flex items-center gap-2.5; }
.step-num { @apply inline-flex items-center justify-center w-7 h-7 rounded-full bg-ink text-white text-sm font-body font-bold; }
.choice { @apply w-full text-left bg-surface border border-rule rounded-lg px-3.5 py-3 hover:border-felt transition-colors; }
.choice-on { @apply border-felt ring-1 ring-felt bg-felt-light; }
.pill { @apply px-3 py-1.5 rounded-full border border-rule bg-surface text-sm hover:border-felt transition-colors disabled:opacity-40; }
.pill-on { @apply border-felt bg-felt text-onfelt hover:border-felt; }
.field { @apply flex flex-col text-sm gap-1 font-bold; }
.input { @apply rounded-md border-rule text-sm font-normal focus:border-felt focus:ring-felt; }
.hint { @apply text-sm text-muted; }
.deck-btn { @apply h-9 rounded-md border border-rule bg-surface text-sm font-bold font-display hover:border-felt disabled:opacity-25 disabled:hover:border-rule; }
.deck-on { @apply !bg-ink !text-white border-ink; }
.deck-extra { @apply border-dashed border-muted bg-paper; }
.deck-done { @apply !border-felt ring-1 ring-felt bg-felt-light; }
.stat { @apply rounded-lg bg-paper py-2; }
.stat dt { @apply text-xs text-muted; }
.stat dd { @apply font-display font-extrabold text-lg tabular-nums; }
.btn-solve { @apply w-full py-3 rounded-lg bg-felt text-onfelt text-lg font-bold hover:bg-felt-dark disabled:opacity-40 disabled:hover:bg-felt; }
.btn-quiet { @apply px-3 py-1.5 rounded-md border border-rule bg-surface text-sm font-bold hover:border-felt disabled:opacity-40; }
.crumb { @apply px-2.5 py-1 rounded-md bg-surface border border-rule hover:border-felt; }
.chip { @apply inline-flex items-center px-2 py-0.5 rounded-full border border-rule bg-surface font-bold hover:border-felt; }
.panel { @apply bg-surface rounded-xl border border-rule px-3 py-2; }
.panel > h3 { @apply text-sm; }
.action-row { @apply w-full flex items-center gap-3 rounded-lg border border-rule px-3 py-1.5 hover:border-felt hover:bg-felt-light/40 transition-colors; }
.action-row.action-row-kbd { @apply border-felt ring-2 ring-felt/40; }
/* the chart column is as wide as the chart can be tall, so nothing is lost beside it; the rest goes to the other columns */
.btn-mini { @apply px-2 py-0.5 rounded-md border border-rule bg-surface text-xs font-bold whitespace-nowrap hover:border-felt disabled:opacity-50; }
.info { @apply inline-flex items-center justify-center w-4 h-4 ml-1 rounded-full border border-rule text-[10px] font-bold text-muted cursor-help align-middle; }
.res-grid { display: grid; gap: 0.5rem; grid-template-columns: clamp(25rem, calc(100vh - 16.4rem), 50%) minmax(0, 1fr); }
.res-col { min-height: 0; overflow-y: auto; padding-right: 0.125rem; scrollbar-gutter: stable; scrollbar-width: thin; }
.res-right { min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 0.5rem; padding-right: 0.125rem; scrollbar-width: thin; }
.res-right > .res-col { overflow: visible; flex-shrink: 0; padding-right: 0; }
.res-right-2 { display: grid; gap: 0.5rem; grid-template-columns: minmax(420px, 0.85fr) minmax(0, 1.15fr); overflow: hidden; padding-right: 0; }
.res-right-2 > .res-col { overflow-y: auto; height: 100%; padding-right: 0.125rem; }
.tabs { @apply sticky top-0 z-10 flex gap-1 bg-paper pb-1 border-b border-rule overflow-x-auto; }
.tabs > button { @apply shrink-0 whitespace-nowrap px-3 py-1.5 rounded-t-lg text-sm font-bold text-muted border border-transparent hover:text-ink; }
.tabs > .tab-on { @apply text-ink bg-surface border-rule border-b-transparent; }
.seg { @apply inline-flex rounded-lg border border-ink overflow-hidden; }
.seg button { @apply px-3 py-1.5 text-sm font-bold bg-surface; }
.seg .seg-on { @apply bg-felt text-onfelt; }
button:focus-visible, input:focus-visible, select:focus-visible, textarea:focus-visible { @apply outline-none ring-2 ring-felt ring-offset-1; }
</style>
