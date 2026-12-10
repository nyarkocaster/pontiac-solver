<template>
  <div class="h-full overflow-hidden bg-paper text-ink font-body">
    <div class="mx-auto h-full flex flex-col" :class="[step === 'results' ? 'pt-1.5 pb-1.5' : 'pt-3 pb-3', step === 'results' ? 'max-w-[2400px]' : 'max-w-[1180px]', narrow || step === 'results' ? 'px-3' : 'px-6']">
      <!-- nothing solved yet -->
      <div v-if="step === 'setup'" class="max-w-xl mx-auto mt-24 text-center">
        <h1 class="font-display font-extrabold text-2xl">No result yet</h1>
        <p class="text-muted mt-2">This page shows a solved spot: what each player does, hand by hand. Set a spot up first and it opens here when the solve finishes.</p>
        <button class="btn-solve mt-5 !w-auto px-6" @click="emit('new')">Study a spot</button>
      </div>
      <!-- ================= SOLVING ================= -->
      <div v-if="step === 'solving'" class="max-w-xl mx-auto mt-20">
        <div class="flex gap-2 justify-center">
          <PlayingCard v-for="i in Math.max(3, board.length)" :key="i" :card="boardCards[i - 1] ?? ''" size="lg" />
        </div>
        <h1 class="font-display font-extrabold text-2xl text-center mt-6">Solving</h1>
        <p class="text-muted text-center mt-1">{{ phaseText }}</p>
        <div class="h-2.5 bg-rule rounded-full mt-6 overflow-hidden" role="progressbar" :aria-valuenow="progressPct" aria-valuemin="0" aria-valuemax="100">
          <div class="h-full bg-felt transition-[width] duration-500" :style="{ width: progressPct + '%' }"></div>
        </div>
        <div class="flex justify-between text-sm text-muted mt-2">
          <span>{{ elapsedText }} elapsed</span>
          <span>{{ etaText }}</span>
        </div>
        <p class="hint mt-5 text-center max-w-[52ch] mx-auto">
          The solver plays the spot against itself over and over, and stops when neither player could gain more than
          {{ accuracy.pct }}% of the pot by changing strategy.<template v-if="expl < 100"> It's at {{ expl.toFixed(2) }}% now.</template>
        </p>
        <div class="text-center mt-6"><button class="btn-quiet" @click="cancel">Cancel</button></div>
      </div>

      <!-- ================= RESULTS: the page never scrolls; each column scrolls on its own ================= -->
      <div v-if="step === 'results' && node" class="flex-1 min-h-0 flex gap-2">
      <div v-if="practiceOn || diffOn || adjustOn" class="min-h-0 min-w-0 flex flex-col" :class="showBeside ? 'w-1/2 shrink-0' : 'flex-1'">
      <Practice v-if="practiceOn" :engine="pEngine" :story="built.description" can-show :init-here="practiceInit.here" :init-hand="practiceInit.hand" :cost-fmt="prizeCost" :basis="summary?.icm ? `Solved for prize money${hasBounty ? ' with bounties' : ''}: a play is graded by what it does to the share of the prize pool, not to chips.` : ''" :pack-size="fromFile ? packEntries.length : 0" :next-spot="packNext" :spot-name="`${built.description}, ${boardStr}`" :session-key="`2:${built.description}:${board.join('')}:${built.pot}`" :which="view === 'locked' && summary?.locked ? 'locked' : 'base'" :start="history" :can-start-here="node.kind === 'player' && history.length > 0" :names="[built.oopName, built.ipName]" :hero-default="heroIdx" :fmt="fmt" :chips-per-bb="chipsPerBb" :start-pot="built.pot" :locked-name="summary?.locked ? (setRows.find((x) => x.id === curSet)?.name || solvedWith || 'the locked solve') : ''" :locked-accuracy-pct="summary?.locked_expl_pct || 0" :accuracy-pct="summary?.base_expl_pct || 0" :narrow="tight" :active="active" :hand="myHand || lastHeroHand" @close="practiceOn = false" @show="showFromPractice" :beside="showBeside" :can-beside="!narrow" @beside="besideOn = !besideOn" />
      <DiffView v-else-if="diffOn" :api="sapi" :others="others ?? []" :locked-name="summary?.locked ? (setRows.find((x) => x.id === curSet)?.name || solvedWith || 'the locks') : ''" :which="view === 'locked' && summary?.locked ? 'locked' : 'base'" :history="history" :names="[built.oopName, built.ipName]" :fmt="fmt" :narrow="tight" :beside="showBeside" :can-beside="!narrow" @beside="besideOn = !besideOn" @close="diffOn = false" />
      <AdjustQuiz v-else-if="adjustOn" :api="sapi" :others="others ?? []" :locked-name="summary?.locked ? (setRows.find((x) => x.id === curSet)?.name || solvedWith || 'the locks') : ''" :read="summary?.locked ? (currentSet?.what ?? '') : ''" :names="[built.oopName, built.ipName]" :fmt="fmt" :narrow="tight" :beside="showBeside" :can-beside="!narrow" :active="active" @beside="besideOn = !besideOn" @show="showFromAdjust" @close="adjustOn = false" />
      </div>
      <div v-if="(!practiceOn && !diffOn && !adjustOn) || showBeside" class="flex-1 min-h-0 min-w-0 flex flex-col">
        <!-- which solve is on screen -->
        <div v-if="summary?.locked || lockSets.length" class="shrink-0 rounded-lg border border-mine bg-mine-light px-3 py-1.5">
          <div class="flex flex-wrap items-center gap-3">
            <LockSetBar :sets="setRows" :cur="curSet" :view="view" :busy="setsBusy || relocking" :can-add="!setsFull && !fromFile" @normal="setView('base')" @pick="pickSet" @add="newSet" />
            <label v-if="summary?.locked" class="text-sm flex items-center gap-1.5">
              <input v-model="compareOn" type="checkbox" class="rounded text-accent" @change="load" />
              Show what changes at each step
            </label>
            <span v-if="busy" class="text-sm text-accent font-bold" role="status">Loading…</span>
          </div>
        </div>

        <!-- line -->
        <ActionBar class="mt-1 shrink-0" :start="['Flop', 'Turn', 'River'][Math.max(0, board.length - 3)] ?? 'Flop'" :board="displayBoard" :compact="tight" :pre="built.description" :steps="steps" :now="nowText" :pot="node ? fmt(node.pot) : ''" @goto="goTo">
          <template #before>
            <button v-if="!tight" class="btn-quiet shrink-0 self-center" @click="newSpot">New spot</button>
            <button v-if="!showBeside && (!summary?.icm || summary.icm.pct_per_chip)" class="btn-quiet shrink-0 self-center" title="Play hands through this solve: the other player plays as the solve does, and every decision is priced" :disabled="busy || relocking" @click="openPractice()">Practice</button>
            <button v-if="!showBeside" class="btn-quiet shrink-0 self-center" title="What changes at this decision in another result (another bet size, stack or range), or in this result with its locks" :disabled="busy || relocking" @click="diffOn = true">Difference</button>
            <button v-if="!showBeside" class="btn-quiet shrink-0 self-center" title="Questions on how to play against the player the locks describe: fold more or less, bet more or less. Needs a solve with a lock or a habit." :disabled="busy || relocking" data-adjust-open @click="adjustOn = true">Adjust</button>
            <h1 class="sr-only" :title="built.description">{{ built.description }}</h1>
          </template>
          <template #after>
            <!-- how good the solve is, in two short lines; the full sentence is the tooltip -->
            <div class="self-center text-right leading-tight text-xs text-muted">
              <span v-if="fromFile" class="whitespace-nowrap cursor-help" :title="`From a library file.${summary?.base_expl_pct ? ` Its flop was solved to within ${summary.base_expl_pct.toFixed(2)}% of the pot.` : ''} The flop is stored; each turn is solved when you pick its card.`">Library file<template v-if="summary?.base_expl_pct"><br />±{{ summary.base_expl_pct.toFixed(2) }}%</template></span>
              <template v-else-if="furthering">
                <div class="whitespace-nowrap" role="status">step {{ iter }}<template v-if="expl < 100"> · ±{{ expl.toFixed(2) }}%</template></div>
                <button class="underline font-bold text-accent" @click="cancel">Stop</button>
              </template>
              <template v-else>
                <div class="whitespace-nowrap cursor-help" :title="`${summary?.stopped ? 'Stopped early, accurate' : 'Accurate'} to within ${summary?.base_expl_pct.toFixed(2)}% of the pot: the most a perfect opponent could gain. Solved in ${secs(summary?.base_secs ?? 0)}${summary?.locked ? `, exploit solve ${secs(summary.locked_secs)}` : ''}.`"><b class="text-ink">±{{ summary?.base_expl_pct.toFixed(2) }}%</b> · {{ secs(summary?.base_secs ?? 0) }}<template v-if="summary?.stopped"> · stopped</template></div>
                <template v-if="summary?.can_continue && !relocking">
                  <button v-if="!furtherOpen" class="underline font-bold text-accent whitespace-nowrap" title="Carry this solve on to a tighter accuracy, from where it stopped" @click="openFurther">Solve further</button>
                  <span v-else class="inline-flex items-center gap-1 whitespace-nowrap">to ±<input v-model.number="furtherPct" type="number" min="0.02" step="0.05" class="input !w-14 !py-0 !px-1 text-xs" aria-label="Accuracy to reach, percent of the pot" @keyup.enter="solveFurther" />% <button class="underline font-bold text-accent" @click="solveFurther">Go</button> <button class="underline" @click="furtherOpen = false">Cancel</button></span>
                </template>
              </template>
              <div v-if="furtherNote" class="font-bold max-w-[12rem]" :class="furtherBad ? 'text-danger' : 'text-accent'" role="status">{{ furtherNote }}</div>
            </div>
            <!-- saving and the notebook, one above the other -->
            <div class="self-center flex flex-col items-stretch gap-1 relative">
              <button v-if="!fromFile" class="btn-mini" title="Keep this solve in the library" @click="toggleSave">{{ savedId ? "Saved ✓" : "Save to library" }}</button>
              <button class="btn-mini" @click="notebookOpen = true">Notebook<span v-if="notebook.length" class="ml-1 inline-flex min-w-[1rem] justify-center rounded-full bg-felt text-onfelt text-[10px] px-1">{{ notebook.length }}</span></button>
              <div v-if="saveOpen" class="absolute right-0 top-full mt-1 z-30 rounded-xl border border-rule bg-surface shadow-lg p-2 flex items-center gap-2 whitespace-nowrap">
                <input v-model="saveName" class="input !w-64" aria-label="Name for this solve" @keyup.enter="saveNow" />
                <button class="btn-quiet" :disabled="saveBusy || !saveName.trim()" title="Keeps the whole solve: every turn and river as solved. A large file." @click="saveNow">{{ saveBusy ? "Saving…" : "Save whole" }}</button>
                <button v-if="board.length === 3" class="btn-quiet" :disabled="saveBusy || !saveName.trim()" title="Keeps the flop only, in a file small enough to send to someone. Turn and river are solved again in a few seconds when a card is picked." @click="shareNow">Save small, to share</button>
                <button class="text-xs text-muted underline" @click="saveOpen = false">Cancel</button>
              </div>
              <p v-if="saveError" class="absolute right-0 top-full mt-1 z-30 rounded-lg border border-danger bg-surface px-2 py-1 text-xs font-bold text-danger whitespace-nowrap">{{ saveError }}</p>
            </div>
          </template>
        </ActionBar>

        <div class="res-grid mt-1.5 flex-1 min-h-0" :class="[wide ? 'res-wide' : '', slow ? 'stale' : '']" :aria-busy="slow">
          <!-- left: the chart, or the card to deal -->
          <div class="res-col">
            <div class="bg-surface rounded-xl border border-rule p-3">
              <template v-if="node.kind === 'player'">
                <div class="flex items-center justify-between gap-2 flex-wrap">
                  <h3 class="text-sm font-bold">{{ actorName }}'s hands <InfoTip text="The fill height shows how much of each hand is still in the range here. A sliver means that hand rarely reaches this point. A dot in the corner marks squares where the suits play differently; click one to see each suit." /></h3>
                  <ChartMode v-model="chartMode" />
                  <ActionKey v-model="soloAct" :actions="node.actions.map((_x, a) => shortAction(a))" :colors="colors" />
                </div>
                <p v-if="soloNote" class="mt-2 text-sm rounded-lg border border-rule bg-paper px-2.5 py-1.5" role="status">{{ soloNote }} <button class="font-bold text-accent underline" @click="soloAct = null">Show every action</button></p>
                <div class="mt-2">
                  <HandGrid :grid="node.grid" :colors="colors" :actions="node.actions.map((_x, a) => shortAction(a))" :selected="selectedCell" :mine="myCell" :marks="suitMarks" :mode="chartMode" :fmt-ev="fmt" :lit="shownLit ?? undefined" :solo="soloAct" :painting="painting" :picked="pickedCells" @paint="paintCell" @select="selectCell" />
                  <div class="flex flex-wrap items-center gap-1.5 mt-2 text-xs">
                    <button class="chip" :class="painting ? '!border-ink !text-ink font-bold' : ''" :aria-pressed="painting" title="Pick squares by hand: click or drag across the chart to add them to a group, start on a picked square to take squares out. The group can then be given a node lock." @click="painting = !painting">{{ painting ? "Picking squares" : "Pick squares" }}<template v-if="pickedCells.size"> · {{ pickedCells.size }}</template></button>
                    <button v-if="pickedCells.size" class="text-xs underline text-accent font-bold" @click="pickedCells = new Set()">Clear</button>
                    <span class="font-bold" title="Copy as range text, to paste into another tool">Copy range:</span>
                    <button class="chip" title="Every hand this player still holds here, with how much of each is left" @click="copyRange(-1)">all hands here</button>
                    <button v-for="(a, i) in node.actions" :key="i" class="chip" :title="`The hands that ${shortAction(i).toLowerCase()} here, each with how often`" @click="copyRange(i)"><span class="inline-block w-2 h-2 rounded-sm mr-1" :style="{ background: colors[i] }"></span>{{ shortAction(i) }}</button>
                    <span class="font-bold ml-2" title="A picture of this chart">Picture:</span>
                    <button class="chip" title="Copy the chart as a picture, to paste into a chat or a document" @click="chartPicture('copy')">copy</button>
                    <button class="chip" title="Save the chart as a PNG file" @click="chartPicture('save')">save</button>
                    <span v-if="rangeCopied" class="text-accent font-bold" role="status">{{ rangeCopied }}</span>
                  </div>
                </div>
                <details v-if="otherGrid" class="mt-2 rounded-lg border border-rule px-3 py-1" :open="otherOn" @toggle="setOther(($event.target as HTMLDetailsElement).open)">
                  <summary class="cursor-pointer font-bold text-sm">What {{ node.player === 0 ? built.ipName : built.oopName }} holds here</summary>
                  <div v-if="otherOn" class="mt-2 max-w-sm">
                    <HandGrid :grid="otherGrid" :colors="['#8792a8']" :selected="null" :mode="chartMode" :fmt-ev="fmt" />
                    <p class="hint fact mt-1.5">The other player's range at this point: {{ Math.round(otherCombos) }} hands, winning {{ Math.round(node.equity[1 - node.player] * 100) }}% against the range above. The fill height is how much of each hand is left; the chart buttons above switch both charts.</p>
                  </div>
                </details>
              </template>

              <template v-else-if="node.kind === 'chance'">
                <h2 class="font-display font-extrabold text-xl">Deal the {{ node.board.length === 3 ? 'turn' : 'river' }}</h2>
                <p class="text-sm text-muted mt-1">Pick the card that came. Pot {{ fmt(node.pot) }}.<template v-if="fromFile && node.board.length === 3"> This is a library file: the turn you pick is solved here first, usually in a few seconds.</template></p>
                <p v-if="turnBusy" class="text-sm font-bold text-accent mt-2" role="status">Solving the {{ turnBusy }} turn… {{ iter }} steps<template v-if="expl < 100">, within {{ expl.toFixed(2) }}% of the pot</template> <button class="ml-2 text-xs underline" @click="cancel">Stop</button></p>
                <p v-if="turnError" class="text-sm font-bold text-danger mt-2">{{ turnError }}</p>
                <div class="mt-4 inline-grid gap-1" style="grid-template-columns: repeat(13, 2.25rem)">
                  <template v-for="s in [3, 2, 1, 0]" :key="s">
                    <button
                      v-for="r in RANKS_DESC"
                      :key="r * 4 + s"
                      class="deck-btn"
                      :class="suitColor(r * 4 + s)"
                      :disabled="!dealable.has(r * 4 + s)"
                      @click="play(r * 4 + s, cardLabel(r * 4 + s))"
                    >
                      {{ cardLabel(r * 4 + s) }}
                    </button>
                  </template>
                </div>
                <h3 class="font-bold mt-5">Which cards matter</h3>
                <CardReport class="mt-2" :board="node.board" :cards="node.cards" :names="[built.oopName, built.ipName]" :hero="heroIdx" :street="node.board.length === 3 ? 'turn' : 'river'" :reset-key="view + ':' + history.join(',')" :fmt="fmt" :load="loadCard" @pick="play($event, cardLabel($event))" />
              </template>

              <template v-else>
                <h2 class="font-display font-extrabold text-xl">Hand over</h2>
                <p class="text-muted mt-1">{{ terminalText }}</p>
                <button class="btn-quiet mt-3" @click="goTo(crumbs.length - 1)">Back one step</button>
              </template>
            </div>
          </div>

          <div class="res-right" :class="wide ? 'res-right-2' : ''">
            <!-- middle: the decision, and your own hand (which stays while a card is dealt) -->
            <div class="res-col">
              <div v-if="node.kind === 'player'" class="bg-surface rounded-xl border border-rule p-3">
                <div class="flex items-baseline justify-between gap-3">
                  <h2 class="font-display font-extrabold text-xl">
                    {{ actorName }}
                    <span v-if="node.locked && view === 'locked'" class="ml-1 align-middle text-xs font-body font-bold bg-mine text-[#1B1417] px-2 py-0.5 rounded">{{ onePlay || (roundedAt ? "simplified" : manualLocks.length ? "locked" : "habit applied") }}</span>
                  </h2>
                  <span class="text-sm text-muted">Pot {{ fmt(node.pot) }}</span>
                </div>
                <p class="text-sm mt-1" :class="lineProb < 0.03 ? 'text-danger' : 'text-muted'">
                  <template v-if="history.length">Players take this line {{ probText(lineProb) }} of the time<template v-if="node.board.length > 3"> when {{ node.board.length === 4 ? 'this turn card comes' : 'these turn and river cards come' }}</template>.</template>
                  <template v-else>Click an action to see what happens next.</template>
                  <template v-if="lineProb < 0.03"> That's rare, so the solver spent little effort here — treat these numbers as rough.</template>
                </p>
                <div class="mt-4 flex h-7 rounded-lg overflow-hidden border border-rule" role="img" :aria-label="`How ${actorName} splits the whole range here: ${node.actions.map((_a, i) => actionLabel(i) + ' ' + pct(node!.action_freqs[i])).join(', ')}`">
                  <span
                    v-for="(a, i) in node.actions"
                    v-show="node.action_freqs[i] >= 0.002"
                    :key="i"
                    class="h-full flex items-center justify-center overflow-hidden text-[11px] font-bold text-[#1B1417] whitespace-nowrap"
                    :style="{ width: node.action_freqs[i] * 100 + '%', background: colors[i] }"
                    :title="`${actionLabel(i)} ${pct(node.action_freqs[i])}`"
                  >{{ node.action_freqs[i] >= 0.14 ? shortAction(i) + " " + pct(node.action_freqs[i]) : node.action_freqs[i] >= 0.06 ? pct(node.action_freqs[i]) : "" }}</span>
                </div>
                <div class="mt-2 space-y-1.5">
                  <button
                    v-for="(a, i) in node.actions"
                    :key="i"
                    class="action-row"
                    :class="kbd === i ? 'action-row-kbd' : ''"
                    @click="play(i, actionLabel(i))"
                  >
                    <kbd v-if="i < 9" class="w-5 text-center text-[11px] text-muted border border-rule rounded" aria-hidden="true">{{ i + 1 }}</kbd>
                    <span class="w-3.5 h-3.5 rounded-sm shrink-0" :style="{ background: colors[i] }"></span>
                    <span class="w-44 font-bold text-left">{{ actionLabel(i) }}</span>
                    <span class="flex-1 h-2.5 bg-paper rounded-full overflow-hidden">
                      <span class="block h-full rounded-full" :style="{ width: node.action_freqs[i] * 100 + '%', background: colors[i] }"></span>
                    </span>
                    <span class="w-12 text-right tabular-nums font-bold">{{ pct(node.action_freqs[i]) }}</span>
                    <span v-if="compareNode" class="w-24 text-right text-xs tabular-nums text-muted">
                      {{ view === 'locked' ? 'normally' : otherWord }} {{ pct(compareNode.action_freqs[i] ?? 0) }}
                    </span>
                  </button>
                </div>

                <p class="text-xs text-muted mt-2" title="Press a number to take that action, or use the up and down arrows and Enter. The left arrow or Backspace goes back one step; Home goes to the start.">Keys: 1–9 take an action · ↑ ↓ Enter · ← back · Home</p>
                <p v-if="fromFile && node.board.length === 3" class="hint fact mt-3">Node locks open once a turn card is picked: a library file stores the flop instead of solving it.</p>
                <p v-if="turnNote" class="hint fact mt-3">
                  The {{ turnNote.card[0] === "T" ? "10" : turnNote.card[0] }}{{ SUIT_SYMBOL[turnNote.card[1]] }} turn was solved on this computer in {{ turnNote.secs < 10 ? turnNote.secs.toFixed(1) : Math.round(turnNote.secs) }}s, to within {{ turnNote.expl_pct.toFixed(2) }}% of the pot.
                  The stored flop solve valued this card at {{ fmt(Math.round(turnNote.stored_ev[heroIdx] * 10) / 10) }} for {{ heroIdx === 0 ? built.oopName : built.ipName }}; this solve says {{ fmt(Math.round(turnNote.ev[heroIdx] * 10) / 10) }}.
                </p>
                <details v-if="!fromFile || node.board.length > 3" class="mt-3 rounded-lg border border-rule px-3 py-2" :open="lockOpen" @toggle="lockOpen = ($event.target as HTMLDetailsElement).open">
                  <summary class="cursor-pointer text-sm font-bold">Change how {{ actorName }} plays here (node lock){{ manualLocks.length ? ` · ${manualLocks.length} set` : "" }}</summary>
                  <div v-if="lockOpen" class="mt-2 text-sm">
                    <p class="hint">Fix what this player does at this exact point, then solve again to see how everyone should adjust. Use it for reads like "this player never raises here".</p>
                    <p v-if="fromFile" class="hint fact mt-1">In a library file the lock works from the turn on: this turn and its rivers are solved again with it, and the stored flop stays as it is. All locks have to sit on the same turn card.</p>
                    <LockSetList class="mt-2 rounded-lg border border-rule px-2.5 py-2" :sets="setRows" :cur="curSet" :shown="view === 'locked'" :busy="setsBusy || relocking" :can-add="!setsFull && !fromFile" :note="setsNote" :who="heroIdx === 0 ? built.oopName : built.ipName" :fmt="fmt" @pick="pickSet" @add="newSet" @remove="removeSet" @duplicate="copySet" @rename="renameSet" />
                    <h4 class="font-bold mt-3">Add a lock at this decision{{ currentSet && currentSet.kind === 'locks' ? ` to “${currentSet.name}”` : ", in a new set" }}</h4>
                    <p class="hint">No limit to the number of locks in a set. Where two locks at the same decision cover the same hand, the one added later decides.</p>
                    <div class="seg mt-2" role="group" aria-label="Which hands the lock covers">
                      <button :class="lockScope === 'all' ? 'seg-on' : ''" @click="lockScope = 'all'">Every hand</button>
                      <button :class="lockScope === 'cell' ? 'seg-on' : ''" :disabled="selectedCell === null" :title="selectedCell === null ? 'Click a square in the chart first' : ''" @click="lockScope = 'cell'">Only {{ selectedCell !== null ? cellName(selectedCell) : "the square I click" }}</button>
                      <button :class="lockScope === 'shown' ? 'seg-on' : ''" :disabled="!shownHands" :title="shownHands ? `The lock covers exactly these ${shownHands.size} hands, suit by suit` : 'Pick squares with “Pick squares” under the chart, types under “By type of hand”, or an action in the colour key, to choose a group of hands'" @click="lockScope = 'shown'">{{ shownHands ? `The ${shownHands.size} hands shown` : "The hands shown" }}</button>
                    </div>
                    <p v-if="lockScope === 'shown' && shownHands" class="hint mt-1">{{ shownWhat }}: {{ shownHands.size }} exact hands. Change the group with “Pick squares” under the chart, the types under “By type of hand”, and the colour key above the chart.</p>
                    <div class="mt-2 space-y-1">
                      <label v-for="(a, i) in node.actions" :key="i" class="flex items-center gap-2">
                        <span class="w-3 h-3 rounded-sm shrink-0" :style="{ background: colors[i] }"></span>
                        <span class="w-40">{{ actionLabel(i) }}</span>
                        <input v-model.number="lockPct[i]" type="number" min="0" max="100" step="5" class="input !w-20 !py-1 text-right" :aria-label="actionLabel(i) + ' percent'" /><span>%</span>
                      </label>
                    </div>
                    <div class="mt-2 flex items-center gap-3">
                      <button class="btn-quiet" :disabled="lockTotal !== 100" @click="addLock">Add this lock</button>
                      <span class="text-xs" :class="lockTotal === 100 ? 'text-muted' : 'text-danger font-bold'">Total {{ lockTotal }}%{{ lockTotal === 100 ? "" : " (must be 100)" }}</span>
                    </div>
                    <div v-if="manualLocks.length || habitInSolve" class="mt-3 border-t border-rule pt-2">
                      <div class="flex items-center justify-between gap-2">
                        <h4 class="font-bold">What “{{ currentSet?.name ?? "the next set" }}” uses</h4>
                        <button v-if="manualLocks.length" class="text-xs text-danger underline" :disabled="relocking" @click="removeAllLocks">Remove all locks</button>
                      </div>
                      <label v-if="habitInSolve" class="flex items-start gap-2 mt-1.5">
                        <input v-model="habitOn" type="checkbox" class="mt-1 rounded text-accent" :disabled="relocking" @change="locksChanged" />
                        <span><b>The habit from the first solve</b> ({{ leakSummary.toLowerCase() }}). <span class="hint">Untick to see your locks on their own, against otherwise balanced play.</span></span>
                      </label>
                      <ul class="mt-1 space-y-1">
                        <li v-for="(l, i) in manualLocks" :key="i" class="flex items-start gap-2 border-t border-rule pt-1" :class="l.off ? 'opacity-60' : ''">
                          <input type="checkbox" class="mt-1 rounded text-accent" :checked="!l.off" :disabled="relocking" :aria-label="`Use this lock: ${l.label}`" :title="l.off ? 'Off: kept in the list but left out of the next solve' : 'On: used in the next solve'" @change="toggleLock(i)" />
                          <span class="flex-1" :class="l.off ? 'line-through' : ''">{{ l.label }}</span>
                          <button class="text-xs text-accent underline shrink-0" title="Go to this decision with the lock's percentages filled in, to change them" @click="editLock(i)">Change</button>
                          <button class="text-xs text-danger underline shrink-0" :disabled="relocking" @click="removeLock(i)">Remove</button>
                        </li>
                      </ul>
                    </div>
                    <div v-if="manualLocks.length || lockStale || habitInSolve" class="mt-3">
                      <button v-if="lockStale || !summary?.locked" class="btn-solve !w-auto px-5 !py-2" :disabled="relocking || (!activeLocks.length && !(habitInSolve && habitOn))" @click="relockNow">{{ relocking ? `Solving again… ${iter} of ${maxIter}` : relockText }}</button>
                      <button v-if="relocking" class="ml-2 text-xs underline" @click="cancel">Stop</button>
                      <p v-if="lockStale && !relocking" class="hint fact mt-1">The locks changed since the last solve. Solve again to see their effect.</p>
                      <p v-else-if="!relocking && summary?.locked" class="hint fact mt-1">The solve on screen uses {{ solvedWith || 'the habit' }}. Switch between it and the normal strategy with the buttons above the line.</p>
                      <p v-if="lockError" class="text-sm font-bold text-danger mt-1">{{ lockError }}</p>
                    </div>
                    <p v-if="lockNote" class="text-sm font-bold text-accent mt-2" role="status">{{ lockNote }}</p>
                  </div>
                </details>
                <details v-if="!fromFile && canAddSize" class="mt-2 rounded-lg border border-rule px-3 py-2" :open="sizeOpen" @toggle="sizeOpen = ($event.target as HTMLDetailsElement).open">
                  <summary class="cursor-pointer text-sm font-bold">Add a {{ facingBet ? "raise" : "bet" }} size for {{ actorName }} here</summary>
                  <div v-if="sizeOpen" class="mt-2 text-sm">
                    <p class="hint">Gives this one decision an extra size, any size, and solves the spot again: in a new tab so the two can be compared, or here in place of this result. Use it to ask "what if a big overbet were allowed here?". To make the player always use the new size, add a node lock on it in the new tab.</p>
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
            <section v-if="node.kind === 'player' && selectedCell !== null && node.grid[selectedCell]" class="panel mt-2" aria-label="The hand picked in the chart">
              <div class="flex items-center justify-between">
                <h3 class="font-bold">{{ cellName(selectedCell) }}</h3>
                <button v-if="node.player === heroIdx" class="text-sm text-accent font-bold underline" @click="trackCell(selectedCell)">Track this hand</button>
              </div>
              <template v-if="node.grid[selectedCell].weight > 0">
                <p class="text-sm text-muted">Wins {{ pct(node.grid[selectedCell].equity) }} at showdown on average · average result {{ fmt(node.grid[selectedCell].ev) }}</p>
                <div v-for="(f, a) in node.grid[selectedCell].freqs" :key="a" class="flex items-center gap-2 text-sm mt-1">
                  <span class="w-3 h-3 rounded-sm" :style="{ background: colors[a] }"></span>
                  <span class="flex-1">{{ actionLabel(a) }}</span><span class="tabular-nums font-bold">{{ pct(f) }}</span>
                </div>
                <h4 class="font-bold text-sm mt-4">By suit</h4>
                <SuitBreakdown class="mt-1" :combos="cellCombos" :actions="node.actions.map((_x, a) => shortAction(a))" :colors="colors" :fmt-ev="fmt" />
              </template>
              <p v-else class="text-sm text-muted">Not in {{ actorName.toLowerCase() }}'s range at this point.</p>
            </section>
            <!-- what each kind of hand does here; click a kind to light it in the chart -->
            <section v-if="node.kind === 'player'" class="panel mt-2">
              <div class="flex items-baseline justify-between gap-2">
                <h3 class="font-bold text-sm">By type of hand <InfoTip text="Click types to show only those hands in the chart and in the list of every hand. Ctrl-click (or Shift-click) a type to hide it. Click any square in the chart to open that one hand, suit by suit." /></h3>
                <button v-if="typeOn" class="text-xs underline text-accent font-bold" @click="typePick = {}">Show every hand</button>
                <span v-else class="text-xs text-muted">click a type, or a square in the chart</span>
              </div>
              <HandTypes class="mt-1" :combos="node.combos" :board="node.board" :actions="node.actions.map((_x, a) => shortAction(a))" :colors="colors" :picked="typePick" @pick="typePick = $event" />
            </section>
            <section class="panel border-mine" :class="node.kind === 'player' ? 'mt-2' : ''">
              <div class="flex items-center gap-2">
                <h3 class="font-bold text-sm shrink-0" title="Type one of your hands, or click a square in the chart and choose Track this hand, to follow it through every step.">Your hand</h3>
                <input
                  v-model="myHandInput"
                  class="input w-28 uppercase-first"
                  placeholder="e.g. AhKd"
                  aria-label="Your hand, like AhKd"
                  maxlength="4"
                  @keyup.enter="trackHand"
                />
                <button class="btn-quiet" @click="trackHand">Track</button>
                <div v-if="myHand" class="flex gap-1 ml-auto">
                  <PlayingCard :card="myHand.slice(0, 2)" size="sm" />
                  <PlayingCard :card="myHand.slice(2)" size="sm" />
                </div>
              </div>
              <p v-if="myHandError" class="text-sm text-danger mt-2">{{ myHandError }}</p>
              <div v-else-if="myHand && myView" class="mt-1.5 text-[13px] leading-snug">
                <template v-if="myView.blocked">One of your cards is on the board. Track a different hand.</template>
                <template v-else-if="!myView.in_range">
                  You wouldn't have this hand here — your strategy folds it, or plays it differently, earlier in this line.
                </template>
                <template v-else>
                  <div v-if="myView.acting">
                    <div v-for="(f, a) in myView.freqs" :key="a" class="flex items-center gap-2 mt-1">
                      <span class="w-3 h-3 rounded-sm" :style="{ background: colors[a] }"></span>
                      <span class="flex-1">{{ actionLabel(a) }}</span>
                      <span class="tabular-nums font-bold">{{ pct(f) }}</span>
                      <span v-if="myCompare && myCompare.acting" class="w-20 text-right text-xs text-muted tabular-nums">{{ view === 'locked' ? 'normally' : otherWord }} {{ pct(myCompare.freqs[a] ?? 0) }}</span>
                    </div>
                  </div>
                  <div v-else class="text-muted">Waiting on the other player.</div>
                  <p v-if="myView.acting && rollPick >= 0" class="mt-2 text-xs">
                    <button class="chip" title="A number from 1 to 100, new at every decision. It picks one action in proportion to the frequencies, for playing a mixed strategy the way the solver does. Click for a new number." @click="reroll">Roll {{ roll }}</button>
                    <span class="ml-1.5">→ <b>{{ actionLabel(rollPick) }}</b></span>
                  </p>
                  <p class="mt-2 text-muted">
                    Wins {{ pct(myView.equity) }} at showdown against their range right now · average result {{ fmt(myView.ev) }}
                  </p>
                </template>
              </div>
            </section>
            </div>

            <!-- right: everything else, one tab at a time -->
            <div class="res-col">
              <div class="tabs" role="tablist" aria-label="More about this decision">
                <button v-for="t in sideTabs" :key="t.id" role="tab" :aria-selected="sideTab === t.id" :class="sideTab === t.id ? 'tab-on' : ''" @click="sideTab = t.id">{{ t.label }}</button>
              </div>
              <div v-show="sideTab === 'overview'" class="space-y-2 mt-2">
        <div v-if="!introDismissed" class="explain bg-surface border border-rule rounded-xl px-3 py-2 flex gap-3">
          <div class="text-[13px] leading-snug max-w-[90ch]">
            <b>How to read this.</b> Each decision shows what the player does and how often. Click an action to follow
            that line; click a turn or river card when one is dealt. The chart colours every starting hand by what it
            does here — split colours mean the solver mixes. Type your own hand under <b>Your hand</b> to see exactly what
            to do with it at each step.
          </div>
          <button class="btn-quiet self-start shrink-0" @click="dismissIntro">Got it</button>
        </div>
        <div>
          <button class="text-xs text-muted underline" :aria-expanded="tableOn" @click="toggleTable">{{ tableOn ? "Hide the table" : "Show the table" }}</button>
          <TableView v-if="tableOn" class="mt-1" :board="node.board" :pot="node.pot" :bets="node.bets" :stack="node.stack" :acting="node.kind === 'player' ? node.player : -1" :names="[built.oopName, built.ipName]" :hero="heroIdx" :hero-hand="lastHeroHand" :ev="node.ev" :equity="node.equity" :fmt="fmt" />
        </div>
        <div v-if="summary?.icm" class="rounded-xl border border-felt bg-felt-light p-3 text-sm">
          <b>Solved for prize money.</b>
          After this spot you hold <b>{{ summary.icm.base_share[heroIdx].toFixed(2) }}%</b> of the prize pool on average<template v-if="summary.locked"> (<b>{{ summary.icm.locked_share[heroIdx].toFixed(2) }}%</b> {{ manualLocks.length ? "with the locks in place" : "against this player" }})</template>,
          against {{ summary.icm.split[heroIdx].toFixed(2) }}% if the pot were split and {{ summary.icm.give_up[heroIdx].toFixed(2) }}% if you gave it up now.
          <span v-if="hasBounty" data-bounty-note>The figure after the spot includes the bounty money won on average.</span>
          Amounts won and lost on this screen are prize money in chip-sized units, so the two players' shares of the pot add up to less than the pot: the players sitting out gain when you two clash.
        </div>
                <div v-if="summary?.locked" class="rounded-xl border border-mine bg-mine-light p-3">
          <p v-if="summary.turn_lock" class="text-sm">
            The locks sit on the {{ cardName(summary.turn_lock.card) }} turn, which was solved again with them in {{ summary.turn_lock.secs < 10 ? summary.turn_lock.secs.toFixed(1) : Math.round(summary.turn_lock.secs) }}s. When that turn comes, with {{ fmt(summary.turn_lock.pot) }} in the pot,
            you win on average <b>{{ fmt(r1(summary.turn_lock.base_ev[heroIdx])) }}</b> normally and <b>{{ fmt(r1(summary.turn_lock.locked_ev[heroIdx])) }}</b> with the locks in place —
            <b :class="evGain >= 0 ? 'text-accent' : 'text-danger'">{{ evGain >= 0 ? '+' : '' }}{{ fmt(r1(evGain)) }}</b> each time, if they really play the way you locked.
            <template v-if="Math.abs(evGain) < turnLockNoise"> That is inside what the two solves can tell apart (about {{ fmt(r1(turnLockNoise)) }}), so read it as no real change in value.</template>
            The flop comes from the file and stays as it was, so this shows how to answer the lock from the turn on, not how the flop would change.
          </p>
          <p v-else-if="roundedAt" class="text-sm">
            With each of your hands dropping the actions it takes less than {{ Math.round(roundedAt * 100) }}% of the time{{ roundedAt >= 0.5 ? " (one action a hand)" : "" }}, and the other player playing perfectly against that,
            you win on average <b>{{ fmt(summary.locked_ev[heroIdx]) }}</b> of this {{ fmt(built.pot) }} pot against <b>{{ fmt(summary.base_ev[heroIdx]) }}</b> normally:
            the simpler play costs <b :class="-evGain > 0.01 * built.pot ? 'text-danger' : 'text-accent'">{{ fmt(Math.max(0, -evGain)) }}</b> a hand at most.
            That is the worst case: it takes an opponent who knows exactly how you simplified and changes their whole game to punish it.
          </p>
          <p v-else-if="onePlay && onePlayCost" class="text-sm">
            A simplification, not a player's habit: {{ onePlayCost.who }} plays “{{ onePlay }}” with every hand at that one decision, and the other player is solved again to make the most of it.
            {{ onePlayCost.who }} wins on average <b>{{ fmt(onePlayCost.simple) }}</b> of this {{ fmt(built.pot) }} pot that way against <b>{{ fmt(onePlayCost.solved) }}</b> as solved:
            it costs <b :class="onePlayCost.pct > 1 ? 'text-danger' : 'text-accent'">{{ fmt(onePlayCost.loss) }}</b> a hand at most.
          </p>
          <p v-else class="text-sm">
            You win on average <b>{{ fmt(summary.base_ev[heroIdx]) }}</b> of this {{ fmt(built.pot) }} pot normally, and
            <b>{{ fmt(summary.locked_ev[heroIdx]) }}</b> {{ manualLocks.length ? "with the locks in place" : "against this player" }} —
            <b :class="evGain >= 0 ? 'text-accent' : 'text-danger'">{{ evGain >= 0 ? '+' : '' }}{{ fmt(evGain) }}</b> a hand,
            {{ manualLocks.length ? "if they really play the way you locked." : "if the habit is as strong as you set it." }} Real players are less consistent, so trust the direction of each
            change more than its size.
          </p>
          <EvCompare v-if="summary.locked && !summary.turn_lock" class="mt-2" :names="[built.oopName, built.ipName]" :before="summary.base_ev" :after="summary.locked_ev" :fmt="fmt" :mark="heroIdx" :after-label="roundedAt || onePlay ? 'Simplified' : manualLocks.length ? 'With the locks' : 'Against the habit'" />
                </div>
                <p v-if="pickedText" class="text-sm text-muted">{{ pickedText }}</p>

            <section v-if="node.kind === 'player'" class="panel">
              <h3 class="font-bold">Coach notes</h3>
              <ul class="mt-1 space-y-0.5 text-[13px] leading-snug list-disc pl-5 marker:text-accent">
                <li v-for="(n, i) in notes" :key="i">{{ n }}</li>
              </ul>
              <template v-if="view === 'locked' && compareNotes.length">
                <h3 class="font-bold text-sm mt-2">{{ manualLocks.length ? "What changes with the locks" : "What changes against this player" }}</h3>
                <ul class="mt-1 space-y-0.5 text-[13px] leading-snug list-disc pl-5 marker:text-mine">
                  <li v-for="(n, i) in compareNotes" :key="i">{{ n }}</li>
                </ul>
              </template>
            </section>

            <section v-if="node.kind === 'player'" class="panel">
              <h3 class="font-bold">By hand strength <InfoTip text="Strength is the chance to win at showdown against the other player's range right now." /></h3>
              
              <div v-for="(b, bi) in node.buckets" :key="bi" class="mt-1 flex items-center gap-2 text-[13px]">
                <span class="w-40 shrink-0 truncate">{{ b.name }}</span>
                <div class="flex-1 flex h-2.5 rounded-full overflow-hidden bg-paper">
                  <span v-for="(f, a) in b.freqs" :key="a" :style="{ width: f * 100 + '%', background: colors[a] }" :title="actionLabel(a) + ' ' + pct(f)"></span>
                </div>
                <span class="w-24 shrink-0 text-right text-muted tabular-nums">{{ pct(b.share) }} of hands</span>
              </div>
            </section>

            <section v-if="tall && node.curves && node.curves.length" class="panel">
              <h3 class="font-bold">Who has the stronger range</h3>
              <EquityGraph brief class="mt-1" :curves="node.curves" :names="[built.oopName, built.ipName]" />
            </section>
              </div>
              <div v-show="sideTab === 'tools'" class="space-y-2 mt-2">
            <section v-if="!fromFile" class="panel">
              <h3 class="font-bold">Make it simpler to play</h3>
              <p class="hint mt-1">A solved strategy uses more bet sizes and more mixing than a person can carry to the table. These two tools show what can be dropped and what dropping it costs.</p>
              <h4 class="font-bold text-sm mt-3">Fewer sizes</h4>
              <div class="flex flex-wrap items-center gap-2 mt-1 text-sm">
                <span>Find bets and raises used under</span>
                <span class="inline-flex items-center gap-1"><input v-model.number="rarePct" type="number" min="1" max="95" step="1" class="input !py-1 !px-2 !w-20" aria-label="How rarely a bet or raise is used before it is listed, in percent" list="rare-usual" />%</span><datalist id="rare-usual"><option value="2"></option><option value="3"></option><option value="5"></option><option value="10"></option><option value="25"></option></datalist>
                <span>of the time</span>
                <button class="btn-quiet" :disabled="rareBusy" @click="findRare">{{ rareBusy ? "Counting…" : "Find them" }}</button>
              </div>
              <p v-if="rarePct > 10" class="text-sm mt-1 rounded border border-mine bg-mine-light px-2 py-1">Over 10% these are sizes the solve leans on, not leftovers. Dropping them is a fair question to ask ("what if this size is never used?"), and the cost shown after solving again is the answer; expect the strategy to change, not just get tidier.</p>
              <template v-if="rare">
                <p v-if="!(rare ?? []).length" class="text-sm mt-2">Every bet and raise in this tree is used at least {{ Math.round(rareAt * 100) }}% of the time at its decision. Nothing to drop.</p>
                <template v-else>
                  <p class="text-sm mt-2"><b>{{ (rare ?? []).length }}</b> could go. "Used" is how often the action is taken when its decision comes up, over every turn and river card.</p>
                  <ul class="mt-1 max-h-44 overflow-y-auto pr-1 text-sm">
                    <li v-for="r in rare" :key="r.edit" class="flex items-baseline gap-2 border-t border-rule py-0.5">
                      <span class="flex-1 min-w-0"><span class="text-muted"><span class="capitalize">{{ r.street }}</span>, {{ r.player === 0 ? built.oopName : built.ipName }}:</span> {{ rareLabel(r) }}</span>
                      <span class="tabular-nums shrink-0">used {{ (r.used * 100).toFixed(1) }}%</span>
                    </li>
                  </ul>
                  <div class="flex flex-wrap items-center gap-2 mt-2">
                    <button class="btn-quiet" :disabled="!!simplerBusy" @click="solveSimpler">{{ simplerBusy || "Solve without them, in a new tab" }}</button>
                    <span class="hint">Then put the two results side by side with ◫ to compare.</span>
                  </div>
                </template>
              </template>
              <p v-if="rareError" class="text-sm font-bold text-danger mt-1">{{ rareError }}</p>
              <!-- one play for the whole range at this decision, priced -->
              <template v-if="node.kind === 'player' && !fromFile">
                <h4 class="font-bold text-sm mt-4">One play with every hand, here</h4>
                <p class="hint">What does it cost {{ actorName }} to make the same play with the whole range at this decision, with the other player solved again to make the most of it?</p>
                <div class="flex flex-wrap gap-1.5 mt-1.5">
                  <button v-for="(a, i) in node.actions" :key="i" class="btn-quiet !px-2.5 inline-flex items-center gap-1.5" :disabled="relocking || furthering || setsBusy" :title="`Solve again with ${actorName} always choosing: ${actionLabel(i)}. The result is kept as a lock set of its own.`" @click="costOfOnePlay(i)">
                    <span class="w-2.5 h-2.5 rounded-sm" :style="{ background: colors[i] }"></span>Always {{ shortAction(i).toLowerCase() }}
                  </button>
                </div>
                <p v-if="relocking && onePlayRunning" class="text-sm mt-1" role="status">Solving… {{ iter }} of {{ maxIter }} <button class="underline text-xs" @click="cancel">Stop</button></p>
                <div v-if="onePlayCost" class="mt-2 rounded-lg border border-felt bg-felt-light p-3 text-sm" role="status">
                  <p class="font-bold text-base">{{ onePlayCost.what }}: {{ onePlayCost.loss > 0 ? `it costs ${fmt(onePlayCost.loss)} a hand, ${onePlayCost.pct.toFixed(1)}% of the pot.` : "it costs nothing that can be measured." }}</p>
                  <p class="mt-0.5">{{ onePlayCost.pct < 0.5 ? "Next to nothing: a fine simplification." : onePlayCost.pct < 2 ? "A small price for a play that needs no thought." : onePlayCost.pct < 5 ? "A real price: use it only where simplicity is worth it." : "Expensive: the other player can take a lot from it." }}</p>
                  <p class="mt-1.5">Average result for {{ onePlayCost.who }}: <b>{{ fmt(onePlayCost.simple) }}</b> this way, <b>{{ fmt(onePlayCost.solved) }}</b> as solved, of a {{ fmt(built.pot) }} pot. The chart shows this solve; the normal one is a click away above the line.</p>
                </div>
              </template>
              <h4 class="font-bold text-sm mt-4">Less mixing</h4>
              <div class="flex flex-wrap items-center gap-2 mt-1 text-sm">
                <span>With each of my hands dropping actions it takes under</span>
                <span class="inline-flex items-center gap-1"><input v-model.number="roundPct" type="number" min="1" max="50" step="1" class="input !py-1 !px-2 !w-20" aria-label="How rarely a hand takes an action before the action is dropped, in percent" list="round-usual" />% of the time</span><datalist id="round-usual"><option value="10"></option><option value="25"></option><option value="50"></option></datalist>
                <button class="btn-quiet" :disabled="relocking || furthering" @click="costOfRounding">{{ relocking && roundRunning ? `Solving… ${iter} of ${maxIter}` : "Solve it and show the cost" }}</button>
              </div>
              <div v-if="roundCost" class="mt-2 rounded-lg border border-felt bg-felt-light p-3 text-sm" role="status">
                <p class="font-bold text-base">{{ roundCost.loss > 0 ? `It costs ${fmt(roundCost.loss)} a hand, ${roundCost.pct.toFixed(1)}% of the pot.` : "It costs nothing that can be measured." }}</p>
                <p class="mt-0.5">{{ roundCost.pct < 0.5 ? "Next to nothing: play it the simpler way." : roundCost.pct < 2 ? "A small price for a strategy that is easier to carry out." : roundCost.pct < 5 ? "A real price: worth it only if the mixing cannot be managed at the table." : "Expensive: the mixing is doing real work here." }}</p>
                <p class="mt-1.5">Average result: <b>{{ fmt(roundCost.simple) }}</b> simplified, <b>{{ fmt(roundCost.solved) }}</b> as solved, of a {{ fmt(built.pot) }} pot, with the other player solved again to make the most of the change. Actions a hand took under {{ Math.round(roundedAt * 100) }}% of the time were dropped.</p>
                <p v-if="roundCost.changed !== null" class="mt-1.5">At the decision on screen, <b>{{ roundCost.changed }}</b> of {{ roundCost.held }} starting hands play differently. The chart now shows the {{ view === "locked" ? "simplified" : "solved" }} play, and each action lists the other beside it.</p>
                <p class="mt-1.5"><button class="btn-quiet" @click="view = view === 'locked' ? 'base' : 'locked'; load()">Show the {{ view === "locked" ? "solved" : "simplified" }} play</button></p>
              </div>
              <p class="hint mt-1">Your play is fixed that way at every decision and the other player is solved again against it, so the cost is what a good opponent could take from the simpler strategy.</p>
            </section>

            <section class="panel">
              <h3 class="font-bold">Takeaway</h3>
              <textarea v-model="takeaway" rows="4" class="input w-full mt-2 text-sm"></textarea>
              <div class="flex gap-2 mt-2">
                <button class="btn-primary" @click="saveTakeaway">{{ saved ? 'Saved to notebook' : 'Save to notebook' }}</button>
                <button class="btn-quiet" @click="copyText(takeaway)">{{ copied ? 'Copied' : 'Copy' }}</button>
              </div>
            </section>
              </div>
              <div v-show="sideTab === 'ranges'" class="space-y-2 mt-2">
            <section v-if="node.curves && node.curves.length" class="panel">
              <h3 class="font-bold">Who has the stronger range</h3>
              <EquityGraph class="mt-2" :curves="node.curves" :names="[built.oopName, built.ipName]" />
            </section>


            <section v-if="node.kind === 'player' && node.actions.some((a) => /^(Bet|Raise|All-in)/.test(a))" class="panel">
              <h3 class="font-bold">Blockers</h3>
              <Blockers class="mt-2" :actor="actorName" :opp="node.player === 0 ? built.ipName : built.oopName" :board="node.board" :actions="node.actions" :labels="node.actions.map((_x, a) => actionLabel(a))" :freqs="node.action_freqs" :combos="node.combos" :reset-key="view + ':' + history.join(',') + ':' + node.action_freqs.map((f) => f.toFixed(2)).join()" :load="loadReply" />
            </section>
                <p v-if="node.kind !== 'player' && !(node.curves && node.curves.length)" class="text-sm text-muted">Range details show at a decision. Pick a card or go back a step.</p>
              </div>
              <div v-show="sideTab === 'hands'" class="mt-3">
        <section v-if="node.kind === 'player' && node.combos.length" class="panel">
          <h3 class="font-bold">Every hand {{ actorName }} can hold</h3>
          <HandsTable class="mt-2" :combos="node.combos" :actions="node.actions.map((_x, a) => shortAction(a))" :colors="colors" :pot="node.pot" :selected="selectedCell" :fmt-ev="fmt" :only="typeHands" :act="soloAct" @select="selectCell" />
          <p v-if="typeOn" class="hint fact mt-1">{{ typeText }} <button class="underline text-accent font-bold" @click="typePick = {}">Show all hands</button></p>
        </section>
                <p v-if="!(node.kind === 'player' && node.combos.length)" class="text-sm text-muted">The list of every hand shows at a decision. Pick a card or go back a step.</p>
              </div>
              <div v-if="sideTab === 'review'" class="mt-3">
        <div v-if="preReview?.rows.length || preMissing" class="bg-surface border border-rule rounded-xl p-4" data-prereview>
          <h2 class="font-display font-extrabold text-lg">Before the flop</h2>
          <p v-if="preMissing" class="hint fact mt-1">{{ preMissing }}</p>
          <template v-if="preReview?.rows.length">
            <p class="hint fact mt-1">
              Each of your plays before the flop, priced for {{ handClass(lastPayloadHand) }} from the solved {{ preReview.chart }} chart. A play the chart makes at least 5% of the time with the hand, or one within 0.02 bb of the best, counts as right.
              In total: <b :class="preReview.total > 0.25 ? 'text-danger' : ''">{{ preReview.total.toFixed(2) }} bb</b>.
            </p>
            <div class="overflow-x-auto">
              <table class="w-full text-sm mt-3">
                <thead><tr class="text-left text-xs text-muted border-b border-rule"><th class="font-normal py-1 pr-3">Decision</th><th class="font-normal pr-3">You played</th><th class="font-normal pr-3">The chart, with this hand (what each is worth, bb)</th><th class="font-normal pr-3 text-right">Gave up</th><th class="font-normal"></th></tr></thead>
                <tbody>
                  <tr v-for="(r, i) in preReview.rows" :key="i" class="border-b border-rule align-top">
                    <td class="py-1.5 pr-3">{{ r.situation }}</td>
                    <td class="py-1.5 pr-3"><b>{{ r.actions[r.chosen] }}</b><div v-if="r.playedAs" class="text-xs text-muted">you made it a {{ r.playedAs }} bb; this is the closest size in the chart</div></td>
                    <td class="py-1.5 pr-3"><span v-for="(f, a) in r.freqs" :key="a" class="inline-block mr-3 whitespace-nowrap" :class="a === r.best ? 'font-bold' : ''">{{ r.actions[a] }} {{ pct(f) }} <span class="text-muted font-normal">({{ r.values[a].toFixed(2) }})</span></span></td>
                    <td class="py-1.5 pr-3 text-right tabular-nums font-bold" :class="r.loss >= 0.25 && r.freqs[r.chosen] < 0.05 ? 'text-danger' : ''">{{ r.loss <= 0.02 || r.freqs[r.chosen] >= 0.05 ? "–" : r.loss.toFixed(2) + " bb" }}</td>
                    <td class="py-1.5">{{ preVerdict(r) }}</td>
                  </tr>
                </tbody>
              </table>
            </div>
            <p v-if="preReview.note" class="text-sm mt-2">{{ preReview.note }}</p>
          </template>
        </div>
        <div v-if="review || reviewError" class="bg-surface border border-rule rounded-xl p-4">
          <h2 class="font-display font-extrabold text-lg">Your hand, decision by decision</h2>
          <p v-if="reviewError" class="text-sm font-bold text-danger mt-1">{{ reviewError }}</p>
          <template v-if="review">
            <p class="hint fact mt-1">
              Each of your decisions after the flop, priced for {{ lastHeroHand }} against the normal solve. "Gave up" is how much less the action you took is worth than the best one, on average.
              <template v-if="reviewRows.length"> In total: <b :class="review.total_loss > 0.02 * built.pot ? 'text-danger' : ''">{{ fmt(Math.round(review.total_loss * 10) / 10) }}</b>.</template>
            </p>
            <div class="overflow-x-auto">
              <table v-if="reviewRows.length" class="w-full text-sm mt-3">
                <thead><tr class="text-left text-xs text-muted border-b border-rule"><th class="py-1 pr-3 font-normal">Where</th><th class="py-1 pr-3 font-normal">You</th><th class="py-1 pr-3 font-normal">The solve with this hand</th><th class="py-1 pr-3 font-normal text-right">Gave up</th><th class="py-1 font-normal">Reading</th><th></th></tr></thead>
                <tbody>
                  <tr v-for="x in reviewRows" :key="x.i" class="border-b border-rule align-top">
                    <td class="py-1.5 pr-3 whitespace-nowrap"><span class="capitalize font-bold">{{ x.r.street }}</span> <span class="text-muted">· pot {{ fmt(x.r.pot) }}</span></td>
                    <td class="py-1.5 pr-3">
                      <b>{{ reviewAction(x.r, x.r.chosen) }}</b>
                      <div v-if="x.r.played_as" class="text-xs text-muted">you made it {{ fmt(Number(x.r.played_as.split(" to ")[1])) }}; this is the closest size in the solve</div>
                    </td>
                    <td class="py-1.5 pr-3">
                      <span v-for="(f, a) in x.r.freqs" :key="a" class="inline-block mr-3 whitespace-nowrap" :class="a === x.r.best ? 'font-bold' : ''">{{ reviewAction(x.r, a) }} {{ pct(f) }} <span class="text-muted font-normal">({{ fmt(Math.round(x.r.evs[a] * 10) / 10) }})</span></span>
                    </td>
                    <td class="py-1.5 pr-3 text-right tabular-nums font-bold" :class="x.r.loss >= 0.05 * x.r.pot ? 'text-danger' : ''">{{ x.r.loss <= 0.005 * x.r.pot ? "–" : fmt(Math.round(x.r.loss * 10) / 10) }}</td>
                    <td class="py-1.5 pr-3">{{ reviewVerdict(x.r) }}</td>
                    <td class="py-1.5 text-right"><button class="text-xs text-accent underline font-bold whitespace-nowrap" @click="showReviewRow(x.r)">Show</button>
                      <button v-if="!summary?.icm || summary.icm.pct_per_chip" class="ml-2 text-xs text-accent underline font-bold whitespace-nowrap" title="Deal this hand at this decision again and again, against new hands for the other player" data-practice-row @click="practiceRow(x.r)">Practice</button></td>
                  </tr>
                </tbody>
              </table>
            </div>
            <p v-for="(n, i) in reviewSizeNotes" :key="'n' + i" class="hint fact mt-2">{{ n }}</p>
            <p v-if="!reviewRows.length && !review.stopped" class="text-sm mt-2">You had no decisions after the flop in this hand.</p>
            <p v-if="review.stopped" class="text-sm mt-2"><b>The review stops {{ reviewRows.length ? "there" : "before your first decision" }}.</b> {{ review.stopped }}</p>
            <p class="hint mt-2">Figures in brackets are what each action is worth with this exact hand. A mixed strategy means the actions are worth about the same, so "fine" covers anything the solve does a fair share of the time.</p>
          </template>
        </div>
              </div>
            </div>
          </div>
        </div>
      </div>
      </div>

      <div v-if="error" class="shrink-0 mt-2 bg-danger/10 border border-danger/40 text-danger rounded-lg p-3" role="alert">{{ error }}</div>
    </div>

    <NotebookDrawer v-model:open="notebookOpen" />
  </div>
</template>

<script setup lang="ts">
import { lingering, reportWhile } from "../../guided/activity";
import EvCompare from "./EvCompare.vue";
import { computed, nextTick, reactive, ref, watch, onMounted, onBeforeUnmount } from "vue";
import InfoTip from "./InfoTip.vue";
import HandGrid from "./HandGrid.vue";
import RangeSlider from "./RangeSlider.vue";
import { formatRange, rangePercent } from "../../guided/rangeTools";
import { drawChart, copyPicture, savePicture } from "../../guided/chartPicture";
import ActionBar, { type Step } from "./ActionBar.vue";
import SuitBreakdown from "./SuitBreakdown.vue";
import EquityGraph from "./EquityGraph.vue";
import ChartMode from "./ChartMode.vue";
import Blockers from "./Blockers.vue";
import HandTypes from "./HandTypes.vue";
import { classify } from "../../guided/handClass";
import HandsTable from "./HandsTable.vue";
import ActionKey from "./ActionKey.vue";
import LockSetBar from "./LockSetBar.vue";
import LockSetList from "./LockSetList.vue";
import { useLockSets } from "../../guided/lockSets";
import TableView from "./TableView.vue";
import Practice from "./Practice.vue";
import { handClass, preVerdict, reviewPreflop, type PreLine, type PreReview } from "../../guided/preflopReview";
import DiffView from "./DiffView.vue";
import AdjustQuiz from "./AdjustQuiz.vue";
import { engine2 } from "../../guided/practice";
import NotebookDrawer from "./NotebookDrawer.vue";
import { verbOf, type ReviewOutcome } from "../../guided/leaks";
import { notebook, addNote } from "../../guided/notebook";
import CardReport, { type CardRow } from "./CardReport.vue";
import PlayingCard from "./PlayingCard.vue";
import RangePreview from "./RangePreview.vue";
import {
  SCENARIOS, OPPONENTS, SIZINGS, ACCURACY, LEAKS, STRENGTHS, PROFILES, TEXTURES, SEAT_LABEL,
  RANK_CHARS, SUIT_CHARS, SUIT_SYMBOL, SUIT_COLOR, randomFlop, type ScenarioResult,
} from "../../guided/data";
import * as api from "../../guided/api";
import { memory, releaseSolve, startMemoryWatch, gb, fit, slowText, noFitText } from "../../guided/memory";
import { actionColors, describeNode, compareNodes, pct } from "../../guided/coach";

const RANKS_DESC = [12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
const store = (k: string) => { try { return localStorage.getItem(k); } catch { return null; } };
const persist = (k: string, v: string) => { try { localStorage.setItem(k, v); } catch { /* ignore */ } };

// ---------- setup state ----------
const step = ref<"setup" | "solving" | "results">("setup");
const scenarioId = ref("open_bb");
const seat = ref("BTN");
const opponent = ref("rec");
const openSize = ref(15);
const stackIn = ref(200);
const board = ref<number[]>([47, 22, 1]); // Ks 7h 2d
const sizingId = ref("simple");
const accuracyId = ref("study");
const exploitOn = ref(false);
const profileId = ref("loose_rec");
const leakOn = reactive<Record<string, boolean>>({});
const leakStrength = reactive<Record<string, number>>({});
LEAKS.forEach((l) => { leakOn[l.id] = false; leakStrength[l.id] = 0.6; });
const error = ref("");
const memMb = ref(0); // normal-mode estimate
const memLow = ref(0); // memory-saver estimate
const forceSaver = ref(false);
const freezeRest = ref(true);
const CONFIDENCE = [
  { value: 1.0, label: "Certain", help: "The maximum exploit, as if they always play this way. Can produce extreme strategies that backfire if the read is off." },
  { value: 0.75, label: "Fairly sure", help: "Recommended. They play this way most of the time, so you exploit hard but stay sensible." },
  { value: 0.5, label: "Just a hunch", help: "A gentle exploit that costs little if you're wrong." },
];
const confidence = ref(0.75);

const scenario = computed(() => SCENARIOS.find((s) => s.id === scenarioId.value)!);
const fmtKind = computed<"live" | "hu">(() => custom.value?.format ?? scenario.value.format);
const pickScenario = (id: string) => {
  scenarioId.value = id;
  const s = scenario.value;
  if (!s.seats.includes(seat.value)) seat.value = s.seats[s.seats.length - 1];
  if (s.format === "hu") { stackIn.value = 25; sizingId.value = "hu"; }
  else { if (stackIn.value < 40) stackIn.value = 200; if (sizingId.value === "hu") sizingId.value = "simple"; }
};
const seatLabel = (s: string) => SEAT_LABEL[s] ?? (s === "BB" ? "Big blind" : s);
/** chips per big blind in the spot on screen: 10 for spots set up here, 100 for library files made by the headless program */
const chipsPerBb = ref(10);
const fmt = (chips: number) =>
  fmtKind.value === "hu" ? `${(chips / chipsPerBb.value).toFixed(1)}bb` : `$${Number.isInteger(chips) ? chips : chips.toFixed(1)}`;
const secs = (s: number) => (s < 90 ? `${Math.round(s)}s` : `${Math.round(s / 60)} min`);

// a spot handed over by the spot builder replaces the built-in scenarios
const custom = ref<{ res: ScenarioResult; format: "live" | "hu" } | null>(null);
const override = ref<Record<string, unknown>>({});
/** whether the prize-money solve on screen counts knockout bounties */
const hasBounty = computed(() => !!(override.value?.icm as { bounties?: number[] } | undefined)?.bounties?.some((x) => x > 0));
const built = computed(() => custom.value?.res ?? scenario.value.build(seat.value, opponent.value, openSize.value, stackIn.value));
const emit = defineEmits<{ (e: "new"): void }>();
// `slot`: which backend solve this screen shows. `active`: it is the result on screen that takes the
// keyboard. `narrow`: it shares the window with another result, side by side.
const props = withDefaults(defineProps<{ slot?: number; active?: boolean; narrow?: boolean; /** the other two-player results that are open, for the difference view */ others?: { id: number; title: string }[]; /** solves a spot in a new result tab (the simpler tree) */ openNew?: (p: Custom2, title: string) => Promise<{ ok: boolean; error: string }> }>(), { slot: 0, active: true, narrow: false, openNew: undefined });
const sapi = api.apiFor(props.slot);
const wideNow = ref(window.innerWidth >= 1240);
// a tall window has room for more on the overview
const tall = ref(window.innerHeight >= 1000);
const onResize = () => { wideNow.value = window.innerWidth >= 1240; tall.value = window.innerHeight >= 1000; };
onMounted(() => window.addEventListener("resize", onResize));
onBeforeUnmount(() => window.removeEventListener("resize", onResize));
/** the result beside Practice or Difference, in one window (not offered when two results already share the window) */
const besideOn = ref(false);
const showBeside = computed(() => besideOn.value && !props.narrow && (practiceOn.value || diffOn.value || adjustOn.value));
/** little room: the result shares the window with another result, or with Practice or Difference */
const tight = computed(() => props.narrow || showBeside.value);
const wide = computed(() => wideNow.value && !tight.value);
const newSpot = () => emit("new"); // the result stays open in its tab
watch(step, (v) => { if (v === "setup" && custom.value) emit("new"); });
type Custom2 = { practiceWorst?: boolean; pre?: PreLine; res: ScenarioResult; format: "live" | "hu"; board: number[]; profile: string | null; overrides: Record<string, unknown>; heroHand?: string; line?: api.ReviewStep[]; autoSizes?: boolean; /** chips per big blind for "hu" spots; 10 when missing (spots saved before 0.13.13) */ chips?: number; /** the decision to open the result at (actions and cards from the start) */ goto?: number[] };
/** "Pick the bet sizes for me": a rough first solve tries these sizes (percent of pot) and keeps each player's two most used */
const SIZES_TRIED = [33, 50, 75, 100, 150];
const autoSizes = ref(false);
const picking = ref(false);
const picked = ref<api.SizePick | null>(null);
const pickedText = computed(() => {
  const p = picked.value; if (!p) return "";
  const list = (v: number[]) => v.map((x) => `${x}%`).join(" and ");
  const used = (i: number) => p.used[i].filter((u) => !p.chosen[i].includes(u[0]) && u[1] >= 0.005).map((u) => `${u[0]}% (${Math.round(u[1] * 100)}% of hands)`).join(", ");
  const who = p.street === "flop"
    ? `${built.value.oopName} bets ${list(p.chosen[0])} of the pot, ${built.value.ipName} ${list(p.chosen[1])}`
    : `both players bet ${list(p.chosen[0])} of the pot`;
  const dropped = [used(0), used(1)].filter(Boolean);
  return `Bet sizes on the ${p.street} were picked for this spot: ${who}. A rough first solve (${secs(p.secs)}) tried ${SIZES_TRIED.join(", ")}% and these were used most${dropped.length ? `; left out: ${p.street === "flop" ? `${built.value.oopName} ${used(0) || "none"}; ${built.value.ipName} ${used(1) || "none"}` : dropped.join("; ")}` : ""}.`;
});
/** Memory a spot from the spot builder needs, without touching what is on this screen. */
async function previewCustom(p: Custom2): Promise<{ text: string; problem: string; slow?: string; mb?: number }> {
  const sp = { ...specCore.value, oop_range: p.res.oopRange, ip_range: p.res.ipRange, board: p.board.map((c) => RANK_CHARS[c >> 2] + SUIT_CHARS[c & 3]).join(""), pot: p.res.pot, stack: p.res.stack, leaks: [], ...p.overrides } as api.StudySpec;
  try {
    const [mb] = await sapi.studyMemory(sp);
    const need = p.profile ? mb * 2 : mb;
    const size = (x: number) => (x >= 1024 ? (x / 1024).toFixed(1) + " GB" : x.toFixed(0) + " MB");
    const free = freeMb.value;
    const how = fit(mb, free);
    const problem = how === "no" ? noFitText(mb) : "";
    return { text: `Every turn and river card. About ${size(need)} of memory${free ? `, ${size(free)} free` : ""}. Usually seconds to a few minutes${p.profile ? ", twice over for the habit" : ""}.`, problem, slow: how === "slow" ? slowText(mb, free) : "", mb: need };
  } catch (e) { return { text: "", problem: String((e as Error).message ?? e) }; }
}
/** Takes a spot from the spot builder and solves it. Resolves when the solve is over. */
async function loadCustom(p: Custom2): Promise<{ ok: boolean; error: string }> {
  fromFile.value = false; chipsPerBb.value = p.chips && p.format === "hu" ? p.chips : 10; turnNote.value = null;
  furtherNote.value = ""; furtherOpen.value = false; roundedAt.value = 0; onePlay.value = ""; rare.value = null; lastPayload = p; manualLocks.value = []; lockStale.value = false; habitOn.value = true; lockNote.value = ""; savedId.value = ""; ls.reset();
  custom.value = { res: p.res, format: p.format }; override.value = p.overrides; board.value = [...p.board];
  autoSizes.value = !!p.autoSizes; picked.value = null;
  if (p.profile) applyProfile(p.profile); else exploitOn.value = false;
  await nextTick();
  oopRangeEdit.value = p.res.oopRange; ipRangeEdit.value = p.res.ipRange;
  await nextTick();
  await startSolve();
  if (step.value === "results" && p.heroHand) { myHandInput.value = p.heroHand; await trackHand(); }
  if (step.value === "results") await runReview();
  if (step.value === "results" && p.practiceWorst) {
    // asked for from the leak report: straight to practising the decision that cost the most
    p.practiceWorst = false;
    const worst = reviewRows.value.map((x) => x.r).filter((r) => r.loss > 0).sort((a, b) => b.loss - a.loss)[0];
    if (worst) { try { await practiceRow(worst); } catch { /* the review stays on screen */ } }
  }
  if (step.value === "results" && p.goto?.length) { try { await jumpTo(p.goto); } catch { /* stay at the start */ } }
  return { ok: step.value === "results", error: error.value };
}

// ---------- review of a pasted hand ----------
const lastHeroHand = ref("");
const review = ref<api.Review | null>(null); const reviewError = ref("");
/** the hero's plays before the flop in a heads-up hand, priced from a solved chart (when one covers the stack) */
const preReview = ref<PreReview | null>(null); const preMissing = ref("");
const lastPayloadHand = computed(() => lastHeroHand.value || myHand.value || "AsAd");
const reviewRows = computed(() => (review.value?.rows ?? []).map((r, i) => ({ r, i })).filter((x) => x.r.hero));
/** Prices each of the hero's decisions in the pasted hand against the normal solve. */
async function runReview() {
  review.value = null; reviewError.value = ""; preReview.value = null; preMissing.value = "";
  const p = lastPayload;
  if (p?.pre && p.heroHand) {
    lastHeroHand.value = p.heroHand;
    try {
      preReview.value = await reviewPreflop(p.pre, p.heroHand);
      if (!preReview.value) preMissing.value = `No solved chart covers ${p.pre.stack} bb ${p.pre.ante ? "with the ante" : "without an ante"} yet, so the plays before the flop are not priced.`;
    } catch { preReview.value = null; }
  }
  if (!p?.line?.length || !p.heroHand) return;
  lastHeroHand.value = p.heroHand;
  try { review.value = await sapi.studyReview("base", heroIdx.value, p.heroHand, p.line); }
  catch (e) { reviewError.value = String((e as Error).message ?? e); }
}
/** bets by the other player that the solve has no exact size for */
const reviewSizeNotes = computed(() => (review.value?.rows ?? []).filter((r) => !r.hero && r.played_as).map((r) =>
  `On the ${r.street} the other player's ${r.played_as!.split(" to ")[0]} of ${fmt(Number(r.played_as!.split(" to ")[1]))} is read as ${reviewAction(r, r.chosen).toLowerCase()}, the closest size in the solve, so the figures after it are for that size.`));
const reviewAction = (r: api.ReviewRow, a: number) => r.actions[a].replace(/^(Bet|Raise to|All-in) (\d+)$/, (_m, v, n) => `${v} ${fmt(Number(n))}`);
const reviewVerdict = (r: api.ReviewRow) => {
  const share = r.freqs[r.chosen] ?? 0; const small = r.loss <= 0.005 * r.pot;
  if (r.chosen === r.best || small) return share >= 0.05 ? "Fine: the solve does this too" : "Costs almost nothing, though the solve rarely does it";
  return r.loss >= 0.05 * r.pot ? "A real mistake" : "A small mistake";
};
/** For reviewing many hands in turn: solves the spot here, prices the hand's decisions and returns them in plain form. */
async function reviewCustom(p: Custom2): Promise<ReviewOutcome> {
  const began = Date.now(); const secs = () => Math.round((Date.now() - began) / 1000);
  const none = { rows: [], startPot: 0, stopped: null };
  const r = await loadCustom({ ...p, profile: null });
  if (!r.ok) return { ok: false, error: r.error || "The solve did not finish.", ...none, secs: secs() };
  const rv = review.value;
  if (!rv) return { ok: false, error: reviewError.value || "This hand has no play after the flop to review.", ...none, secs: secs() };
  const rows = rv.rows.filter((x) => x.hero).map((x) => ({ street: x.street, pot: x.pot, did: reviewAction(x, x.chosen), best: reviewAction(x, x.best), didVerb: verbOf(x.actions[x.chosen]), bestVerb: verbOf(x.actions[x.best]), loss: x.loss, share: x.freqs[x.chosen] ?? 0, nearest: !!x.played_as }));
  return { ok: true, error: "", rows, startPot: built.value.pot, stopped: rv.stopped, secs: secs() };
}
/** Opens the result at one decision of the reviewed hand. */
async function showReviewRow(r: api.ReviewRow) {
  if (view.value !== "base") view.value = "base";
  await goTo(0);
  for (const h of r.history) { const v = node.value; if (!v) break; await play(h, v.kind === "player" ? actionLabel(h) : cardLabel(h)); }
  if (lastPayload?.heroHand && myHand.value !== lastPayload.heroHand) { myHandInput.value = lastPayload.heroHand; await trackHand(); }
}
/** One quick solve of this spot on another flop, for the flop report. Leaves this screen empty afterwards. */
async function quickFlop(p: Custom2, flop: number[]) {
  const sp = { ...specCore.value, oop_range: p.res.oopRange, ip_range: p.res.ipRange, board: flop.map((c) => RANK_CHARS[c >> 2] + SUIT_CHARS[c & 3]).join(""), pot: p.res.pot, stack: p.res.stack, ...p.overrides, leaks: [], low_memory: false, accuracy_pct: Math.max(1, Number(p.overrides.accuracy_pct ?? 0)), max_iter: 300 } as api.StudySpec;
  step.value = "setup"; node.value = null;
  const s = await sapi.studySolve(sp);
  if (s.error) throw new Error(s.error);
  const root = await sapi.studyNode("base", []);
  const bets = (v: api.NodeView) => v.actions.reduce((a, n, i) => a + (/^(Bet|Raise|All-in)/.test(n) ? v.action_freqs[i] : 0), 0);
  const check = root.actions.findIndex((a) => a.startsWith("Check"));
  const after = check >= 0 ? await sapi.studyNode("base", [check]) : root;
  let best = -1; after.actions.forEach((n, i) => { if (/^(Bet|All-in)/.test(n) && (best < 0 || after.action_freqs[i] > after.action_freqs[best])) best = i; });
  const h = p.res.heroIsOop ? 0 : 1;
  return { heroEq: root.equity[h], heroEv: s.base_ev[h] / p.res.pot, oopBet: bets(root), ipBet: after.kind === "player" ? bets(after) : 0,
    ipSize: best >= 0 && after.action_freqs[best] > 0.02 ? (after.actions[best].startsWith("All-in") ? "all-in" : Math.round((after.action_amounts[best] / after.pot) * 100) + "% of the pot") : "–" };
}

// ---------- saving, and locks made by hand ----------
let lastPayload: Custom2 | null = null;
const chartMode = ref<"strategy" | "ev" | "equity">("strategy");
const manualLocks = ref<api.ManualLock[]>([]);
const lockOpen = ref(false); const lockScope = ref<"all" | "cell" | "shown">("all"); const lockPct = ref<number[]>([]);
const lockStale = ref(false); const relocking = ref(false); const lockError = ref("");
const onePlay = ref(""); // "always check": the one play the solve on screen gives a whole range, when it is that kind of solve
const otherWord = computed(() => (roundedAt.value || onePlay.value ? "simplified" : manualLocks.value.length ? "locked" : "vs habit"));
const lockedLabel = computed(() => currentSet.value ? currentSet.value.name : roundedAt.value ? "Your play, simplified" : onePlay.value ? `Simplified: ${onePlay.value}` : (manualLocks.value.length && summary.value?.locked_nodes ? (habitInSolve.value && habitOn.value ? "Vs habit and your locks" : "With your locks") : "Vs " + leakSummary.value.toLowerCase()));
const lockTotal = computed(() => lockPct.value.reduce((a, v) => a + (Number(v) || 0), 0));
function fillLock() {
  const v = node.value; if (!v || v.kind !== "player") return;
  if (lockScope.value === "cell" && selectedCell.value === null) lockScope.value = "all";
  if (lockScope.value === "shown" && !shownHands.value) lockScope.value = "all";
  // start from what the chosen hands do now
  const group = lockScope.value === "shown" && shownHands.value ? v.combos.filter((c) => shownHands.value!.has(c.hand)) : null;
  const groupW = group ? group.reduce((t, c) => t + c.weight, 0) : 0;
  const src = group && groupW > 0 ? v.actions.map((_a, i) => group.reduce((t, c) => t + c.weight * (c.freqs[i] ?? 0), 0) / groupW)
    : lockScope.value === "cell" && selectedCell.value !== null && v.grid[selectedCell.value].weight > 0 ? v.grid[selectedCell.value].freqs : v.action_freqs;
  const out = src.map((f) => Math.round(f * 100));
  const off = 100 - out.reduce((a, x) => a + x, 0);
  if (out.length) out[out.indexOf(Math.max(...out))] += off;
  lockPct.value = out;
}
onMounted(() => watch([node, selectedCell, lockScope, lockOpen, shownHands], fillLock));
async function addLock() {
  // a lock goes into the set being edited; with none, or with a simplification on screen, it starts a new set
  if (!currentSet.value || currentSet.value.kind !== "locks") {
    // what was typed is kept across the switch to the new set, which reads the decision again
    const typed = [...lockPct.value]; const scope = lockScope.value;
    if (!(await ls.add("locks", "Lock set"))) return;
    lockPct.value = typed; lockScope.value = scope;
  }
  const v = node.value!; const cell = lockScope.value === "cell" ? selectedCell.value : null;
  const hands = lockScope.value === "shown" && shownHands.value ? [...shownHands.value].sort() : [];
  const what = lockPct.value.map((p, i) => (p > 0 ? `${shortAction(i).toLowerCase()} ${p}%` : "")).filter(Boolean).join(", ");
  const where = crumbs.value.length ? crumbs.value.join(" › ") : "First decision";
  const who = hands.length ? `${shownWhat.value.toLowerCase()} (${hands.length} hands)` : cell === null ? "every hand" : cellName(cell);
  const key = (l: api.ManualLock) => `${l.history.join()}|${l.cells.join()}|${(l.hands ?? []).join()}`;
  const mine: api.ManualLock = { history: [...history.value], cells: cell === null ? [] : [cell], ...(hands.length ? { hands } : {}), freqs: lockPct.value.map((p) => (Number(p) || 0) / 100), label: `${where}: ${v.player === 0 ? built.value.oopName : built.value.ipName} with ${who}: ${what}` };
  manualLocks.value = [...manualLocks.value.filter((l) => key(l) !== key(mine)), mine];
  lockStale.value = true; savedId.value = ""; lockNote.value = ""; ls.touch();
}
// ---- simpler strategies: fewer sizes (a smaller tree, solved in a new tab) and less mixing (priced by a lock solve)
const rarePct = ref(3); const rareAt = computed(() => Math.max(1, Math.min(95, Number(rarePct.value) || 3)) / 100); const rare = ref<api.RareLine[] | null>(null); const rareBusy = ref(false); const rareError = ref(""); const simplerBusy = ref("");
const rareLabel = (r: api.RareLine) => r.label.replace(/(Bet|Raise to|All-in) (\d+)/g, (_m, w: string, n: string) => `${w} ${fmt(Number(n))}`);
async function findRare() {
  rareBusy.value = true; rareError.value = ""; rare.value = null;
  try { rare.value = await sapi.studyRareLines(rareAt.value); } catch (e) { rareError.value = String((e as Error).message ?? e).replace(/^"|"$/g, ""); }
  finally { rareBusy.value = false; }
}
watch(rareAt, () => { rare.value = null; });
async function solveSimpler() {
  if (!lastPayload || !rare.value?.length) return;
  const had = (lastPayload.overrides.tree_edits as string[] | undefined) ?? [];
  // the sizes picked for this solve are kept as they are; only the listed lines go
  const p: Custom2 = { ...lastPayload, autoSizes: false, profile: null, line: undefined, overrides: { ...lastPayload.overrides, ...(picked.value?.overrides ?? {}), tree_edits: [...had, ...rare.value.map((r) => r.edit)] } };
  simplerBusy.value = "Solving the simpler tree…"; rareError.value = "";
  const t = window.setInterval(async () => { try { const [, it, , ex] = await sapi.studyProgress(); simplerBusy.value = `Solving the simpler tree… step ${it}${ex < 1e5 && it ? `, within ${ex.toFixed(2)}%` : ""}`; } catch { /* keep the last reading */ } }, 600);
  try { const r = await props.openNew?.(p, `Simpler: ${boardText(node.value?.board.slice(0, board.value.length) ?? [])} · ${built.value.description}`); if (r && !r.ok) rareError.value = r.error; }
  catch (e) { rareError.value = String((e as Error).message ?? e); }
  finally { window.clearInterval(t); simplerBusy.value = ""; }
}
const toggleSave = () => { if (saveOpen.value) saveOpen.value = false; else openSave(); };
// ---- one more size at this decision: the same spot with one line added to its bet tree, solved in a new tab
const sizeOpen = ref(false); const sizePct = ref(150); const sizeTimes = ref(4); const sizeBusy = ref(""); const sizeError = ref("");
const facingBet = computed(() => { const v = node.value; return !!v && v.kind === "player" && v.bets[0] !== v.bets[1]; });
const canAddSize = computed(() => !!lastPayload && !!props.openNew && node.value?.kind === "player" && view.value === "base");
/** The new size in chips, with what is wrong with it if anything. A bet is the chips put in on this street; a raise is the total raised to. */
const newSize = computed(() => {
  const v = node.value; if (!v || v.kind !== "player") return { amount: 0, text: "", problem: "No decision here." };
  const mine = v.bets[v.player], theirs = Math.max(v.bets[0], v.bets[1]);
  const allIn = mine + v.stack; // everything this player can have in on this street
  const amount = facingBet.value ? Math.round(theirs * (Number(sizeTimes.value) || 0)) : Math.round(v.pot * (Number(sizePct.value) || 0) / 100);
  const text = amount > 0 ? `= ${facingBet.value ? "raise to" : "bet"} ${fmt(amount)}` : "";
  let problem = "";
  const least = Number(lastPayload?.overrides.min_bet) || 0; // the big blind: no opening bet is smaller
  if (amount <= 0) problem = "Type a size.";
  else if (!facingBet.value && amount < least) problem = `A bet has to be at least one big blind (${fmt(least)}).`;
  else if (facingBet.value && amount < theirs + (theirs - mine)) problem = `A raise has to be to at least ${fmt(theirs + (theirs - mine))}.`;
  else if (amount >= allIn) problem = `That is all-in or more (${fmt(allIn)} is everything). All-in is ${v.actions.some((a) => a.startsWith("All")) ? "already an option here" : "added by putting the all-in size in the bet sizes on Study a spot"}.`;
  else if (v.action_amounts.some((x, i) => x === amount && /^(Bet|Raise)/.test(v.actions[i]))) problem = "That size is already an option here.";
  return { amount, text, problem };
});
const codeOf = (v: api.NodeView, a: number) => { const t = v.actions[a] ?? ""; return t.startsWith("Fold") ? "F" : t.startsWith("Check") ? "X" : t.startsWith("Call") ? "C" : `${t.startsWith("Bet") ? "B" : t.startsWith("Raise") ? "R" : "A"}${v.action_amounts[a]}`; };
/** `here`: solve in this tab, in place of the result on screen; otherwise in a new tab beside it. */
async function solveWithSize(here: boolean) {
  const v = node.value; if (!lastPayload || !v || v.kind !== "player" || newSize.value.problem) return;
  sizeError.value = ""; sizeBusy.value = "Reading the line…";
  try {
    // the line to this decision as the bet tree names it: the actions only, cards left out
    const codes: string[] = [];
    for (let k = 0; k < history.value.length; k++) { const at = await nodeAt("base", history.value.slice(0, k)); if (at.kind === "player") codes.push(codeOf(at, history.value[k])); }
    const amount = newSize.value.amount; const edit = `+${[...codes, `${facingBet.value ? "R" : "B"}${amount}`].join("-")}`;
    const had = (lastPayload.overrides.tree_edits as string[] | undefined) ?? [];
    const p: Custom2 = { ...lastPayload, autoSizes: false, line: undefined, goto: [...history.value], overrides: { ...lastPayload.overrides, ...(picked.value?.overrides ?? {}), tree_edits: [...had, edit] } };
    sizeBusy.value = "Solving with the new size…";
    const r = here ? await loadCustom(p) : await props.openNew?.(p, `With ${facingBet.value ? "raise to" : "bet"} ${fmt(amount)}: ${built.value.description}`);
    if (r && !r.ok) sizeError.value = r.error;
  } catch (e) { sizeError.value = String((e as Error).message ?? e).replace(/^"|"$/g, ""); }
  finally { sizeBusy.value = ""; }
}
/** The answer to "less mixing", once solved: what the simpler play gives up, and how much of the chart changed. */
const roundCost = computed(() => {
  const sm = summary.value; if (!sm?.locked || !roundedAt.value || relocking.value) return null;
  const h = heroIdx.value; const loss = Math.max(0, sm.base_ev[h] - sm.locked_ev[h]);
  const a = node.value, b = compareNode.value; let changed: number | null = null; let held = 0;
  if (a && b && a.kind === "player" && b.kind === "player" && a.player === h && a.grid.length === b.grid.length) {
    changed = 0;
    a.grid.forEach((c, i) => { if (c.weight <= 0) return; held++; if (c.freqs.some((f, k) => Math.abs(f - (b.grid[i].freqs[k] ?? 0)) > 0.02)) changed!++; });
  }
  return { loss, pct: (100 * loss) / Math.max(1, built.value.pot), simple: sm.locked_ev[h], solved: sm.base_ev[h], changed, held };
});
// ---- one play for the whole range at the decision on screen ("range bet", "range check"), priced by a lock solve
const onePlayRunning = ref(false);
const onePlayCost = ref<{ what: string; who: string; loss: number; pct: number; simple: number; solved: number; at: string } | null>(null);
async function costOfOnePlay(a: number) {
  const v = node.value; if (!v || v.kind !== "player") return;
  const before = curSet.value; const mine = await ls.add("simple", `Always ${shortAction(a).toLowerCase()}`); if (!mine) { rareError.value = setsNote.value; return; }
  relocking.value = true; onePlayRunning.value = true; lockError.value = ""; lockNote.value = ""; iter.value = 0; roundedAt.value = 0; onePlay.value = ""; onePlayCost.value = null; rareError.value = "";
  const who = v.player === 0 ? built.value.oopName : built.value.ipName; const what = `Always ${shortAction(a).toLowerCase()}`;
  const lock: api.ManualLock = { history: [...history.value], cells: [], freqs: v.actions.map((_x, i) => (i === a ? 1 : 0)) };
  const t = window.setInterval(async () => { try { const [, it, mx] = await sapi.studyProgress(); iter.value = it; maxIter.value = mx || 1; } catch { /* ignore */ } }, 500);
  try {
    const s = await sapi.studyRelock({ ...spec.value, leaks: [] }, [lock]);
    if (s.error) { rareError.value = s.error === "Solve cancelled" ? "Stopped. The normal solve is still here." : s.error; summary.value = { ...s, error: null }; view.value = "base"; await ls.remove(mine); if (before) await ls.pick(before); }
    else {
      summary.value = s; view.value = "locked"; compareOn.value = true; lockStale.value = false; savedId.value = ""; solvedWith.value = `"${what.toLowerCase()}" with every hand`; onePlay.value = what.toLowerCase();
      const loss = Math.max(0, s.base_ev[v.player] - s.locked_ev[v.player]);
      onePlayCost.value = { what, who, loss, pct: (100 * loss) / Math.max(1, built.value.pot), simple: s.locked_ev[v.player], solved: s.base_ev[v.player], at: history.value.join() };
      ls.record(s.locked_ev[heroIdx.value], s.base_ev[heroIdx.value]);
    }
    await load();
  } catch (e) { rareError.value = String((e as Error).message ?? e); await ls.remove(mine); }
  finally { window.clearInterval(t); relocking.value = false; onePlayRunning.value = false; }
}
const roundPct = ref(25); const roundAt = computed(() => Math.max(1, Math.min(50, Number(roundPct.value) || 25)) / 100); const roundedAt = ref(0); const roundRunning = ref(false);
async function costOfRounding() {
  const before = curSet.value; const mine = await ls.add("simple", `Less mixing ${Math.round(roundAt.value * 100)}%`); if (!mine) { rareError.value = setsNote.value; return; }
  relocking.value = true; roundRunning.value = true; lockError.value = ""; lockNote.value = ""; iter.value = 0;
  const t = window.setInterval(async () => { try { const [, it, mx] = await sapi.studyProgress(); iter.value = it; maxIter.value = mx || 1; } catch { /* ignore */ } }, 500);
  try {
    const s = await sapi.studyRelock({ ...spec.value, leaks: [{ player: heroIdx.value, street: "all", effect: "round", strength: roundAt.value }], confidence: 1, freeze_rest: true }, []);
    if (s.error) { lockError.value = s.error === "Solve cancelled" ? "Stopped. The normal solve is still here." : s.error; summary.value = { ...s, error: null }; view.value = "base"; roundedAt.value = 0; rareError.value = lockError.value; await ls.remove(mine); if (before) await ls.pick(before); }
    else { summary.value = s; roundedAt.value = roundAt.value; onePlay.value = ""; view.value = "locked"; compareOn.value = true; lockStale.value = false; savedId.value = ""; ls.record(s.locked_ev[heroIdx.value], s.base_ev[heroIdx.value]); }
    await load();
  } catch (e) { rareError.value = String((e as Error).message ?? e); await ls.remove(mine); }
  finally { window.clearInterval(t); relocking.value = false; roundRunning.value = false; }
}
// ---- carry the normal solve on from where it stopped
const furthering = ref(false); const furtherOpen = ref(false); const furtherPct = ref(0.1); const furtherNote = ref(""); const furtherBad = ref(false);
function openFurther() {
  const now = summary.value?.base_expl_pct ?? 0.5;
  furtherPct.value = Math.max(0.02, Math.round((now / 2) * 100) / 100); furtherNote.value = ""; furtherOpen.value = true;
}
async function solveFurther() {
  if (furthering.value || !(furtherPct.value > 0)) return;
  const before = summary.value?.base_expl_pct ?? 0; const hadLocked = !!summary.value?.locked;
  if (furtherPct.value >= before) { furtherNote.value = `It is already within ${before.toFixed(2)}%. Ask for a smaller figure.`; furtherBad.value = false; furtherOpen.value = false; return; }
  furthering.value = true; furtherOpen.value = false; furtherNote.value = ""; furtherBad.value = false; iter.value = summary.value?.base_iters ?? 0; expl.value = 100;
  const t = window.setInterval(async () => { try { const [, it, mx, ex] = await sapi.studyProgress(); iter.value = it; maxIter.value = mx || 1; expl.value = ex > 1e5 ? 100 : ex; } catch { /* keep the last reading */ } }, 500);
  try {
    const s = await sapi.studyContinue(spec.value, furtherPct.value, 5000);
    if (s.error) { furtherNote.value = s.error; furtherBad.value = true; }
    else furtherNote.value = `Now within ${s.base_expl_pct.toFixed(2)}% (was ${before.toFixed(2)}%).${hadLocked ? " The locked solve was built on the old answer and was dropped; solve again with your locks." : ""}`;
    summary.value = { ...s, error: null }; view.value = "base"; compareOn.value = false; savedId.value = "";
    if (hadLocked) lockStale.value = activeLocks.value.length > 0 || (habitInSolve.value && habitOn.value);
    ls.unsolveAll();
    await load();
    if (review.value) await runReview();
  } catch (e) { furtherNote.value = String((e as Error).message ?? e); furtherBad.value = true; }
  finally { window.clearInterval(t); furthering.value = false; }
}
// Each lock can be switched off without losing it; the habit from the first solve has its own switch.
const habitOn = ref(true);
const habitInSolve = computed(() => leakList.value.length > 0 && !fromFile.value);
const activeLocks = computed(() => manualLocks.value.filter((l) => !l.off));
const lockNote = ref("");
const solvedWith = ref("");
const relockText = computed(() => {
  const n = activeLocks.value.length; const hab = habitInSolve.value && habitOn.value;
  if (!n) return hab ? "Solve again with the habit only" : "Solve again";
  return `Solve again with ${n} lock${n === 1 ? "" : "s"}${hab ? " and the habit" : ""}`;
});
/** After any change to the set: with nothing left to lock there is nothing to solve, so the normal solve comes straight back. */
async function locksChanged() {
  lockNote.value = ""; lockError.value = ""; ls.touch();
  if (!activeLocks.value.length && !(habitInSolve.value && habitOn.value)) {
    lockStale.value = false;
    if (summary.value?.locked) await revertLocks();
    return;
  }
  lockStale.value = true;
}
async function revertLocks() {
  try {
    const s = await sapi.studyRelock({ ...spec.value, leaks: [] }, []);
    summary.value = { ...s, error: null }; view.value = "base"; compareOn.value = false; savedId.value = "";
    lockNote.value = "No locks are in use, so the normal solve is back on screen.";
    await load();
  } catch (e) { lockError.value = String((e as Error).message ?? e); }
}
const removeLock = (i: number) => { manualLocks.value = manualLocks.value.filter((_l, j) => j !== i); return locksChanged(); };
const removeAllLocks = () => { manualLocks.value = []; return locksChanged(); };
const toggleLock = (i: number) => { manualLocks.value = manualLocks.value.map((l, j) => (j === i ? { ...l, off: !l.off } : l)); return locksChanged(); };
/** Goes to a lock's decision and fills the boxes with its percentages, ready to change and add again. */
async function editLock(i: number) {
  const l = manualLocks.value[i]; if (!l) return;
  await jumpTo(l.history);
  await nextTick();
  if (l.cells.length === 1) { selectedCell.value = l.cells[0]; lockScope.value = "cell"; } else if (!l.hands?.length) lockScope.value = "all";
  lockOpen.value = true;
  await nextTick();
  lockPct.value = l.freqs.map((f) => Math.round(f * 100));
}
async function relockNow() {
  if (!curSet.value) ls.adopt("Lock set");
  relocking.value = true; lockError.value = ""; lockNote.value = ""; iter.value = 0; roundedAt.value = 0; onePlay.value = "";
  const useHabit = habitInSolve.value && habitOn.value; const locks = activeLocks.value;
  const t = window.setInterval(async () => { try { const [, it, mx] = await sapi.studyProgress(); iter.value = it; maxIter.value = mx || 1; } catch { /* ignore */ } }, 500);
  try {
    const s = await sapi.studyRelock(useHabit ? spec.value : { ...spec.value, leaks: [] }, locks);
    if (s.error) { lockError.value = s.error === "Solve cancelled" ? "Stopped. The normal solve is still here." : s.error; summary.value = { ...s, error: null }; view.value = "base"; }
    else {
      summary.value = s; view.value = "locked"; compareOn.value = true; lockStale.value = false; savedId.value = "";
      solvedWith.value = [locks.length ? `${locks.length} lock${locks.length === 1 ? "" : "s"}` : "", useHabit ? "the habit" : ""].filter(Boolean).join(" and ");
    }
    await load();
    if (!s.error) { const sm = summary.value; if (sm?.locked) ls.record(sm.turn_lock ? r1(sm.turn_lock.locked_ev[heroIdx.value]) : sm.locked_ev[heroIdx.value], sm.turn_lock ? r1(sm.turn_lock.base_ev[heroIdx.value]) : sm.base_ev[heroIdx.value]); }
  } catch (e) { lockError.value = String((e as Error).message ?? e); }
  finally { window.clearInterval(t); relocking.value = false; }
}
// ---- lock sets: several what-ifs on one result, each solved on its own and kept
interface SetSnap { locks: api.ManualLock[]; habitOn: boolean; stale: boolean; roundedAt: number; onePlay: string; onePlayCost: typeof onePlayCost.value; solvedWith: string }
const ls = useLockSets<SetSnap>({
  take: () => ({ locks: manualLocks.value.map((l) => ({ ...l })), habitOn: habitOn.value, stale: lockStale.value, roundedAt: roundedAt.value, onePlay: onePlay.value, onePlayCost: onePlayCost.value, solvedWith: solvedWith.value }),
  put: (x) => { manualLocks.value = x.locks.map((l) => ({ ...l })); habitOn.value = x.habitOn; lockStale.value = x.stale; roundedAt.value = x.roundedAt; onePlay.value = x.onePlay; onePlayCost.value = x.onePlayCost; solvedWith.value = x.solvedWith; lockError.value = ""; lockNote.value = ""; },
  blank: () => ({ locks: [], habitOn: false, stale: false, roundedAt: 0, onePlay: "", onePlayCost: null, solvedWith: "" }),
  lockedNow: () => !!summary.value?.locked,
  shelf: () => summary.value?.shelf ?? [],
  // a library file keeps one locked turn at a time, so there a set's solve is dropped when another is picked
  shelve: async (id) => { if (fromFile.value) return dropLocked(); try { summary.value = { ...(await sapi.studyShelve(id)), error: null }; } catch { await dropLocked(); } },
  unshelve: async (id, keep) => { summary.value = { ...(await sapi.studyUnshelve(id, keep)), error: null }; },
  unshelf: async (id) => { summary.value = { ...(await sapi.studyUnshelf(id)), error: null }; },
  dropLocked,
  show: async (locked) => { view.value = locked && summary.value?.locked ? "locked" : "base"; compareOn.value = view.value === "locked"; await load(); },
  describe: (x) => {
    if (x.onePlay) return `A simplification: ${x.onePlayCost?.who ?? "one player"} plays “${x.onePlay}” with every hand at one decision.`;
    if (x.roundedAt) return `A simplification: each of your hands drops the actions it takes under ${Math.round(x.roundedAt * 100)}% of the time.`;
    const on = x.locks.filter((l) => !l.off); const off = x.locks.length - on.length;
    const parts = [on.length ? `${on.length} lock${on.length === 1 ? "" : "s"}: ${on.slice(0, 2).map((l) => l.label).join("; ")}${on.length > 2 ? `; and ${on.length - 2} more` : ""}` : "", off ? `${off} switched off` : "", habitInSolve.value && x.habitOn ? `the habit from the first solve (${leakSummary.value.toLowerCase()})` : ""].filter(Boolean);
    return parts.join(" · ");
  },
});
const { sets: lockSets, cur: curSet, current: currentSet, busy: setsBusy, note: setsNote, full: setsFull } = ls;
async function dropLocked() { const s = await sapi.studyRelock({ ...spec.value, leaks: [] }, []); summary.value = { ...s, error: null }; }
const setRows = computed(() => lockSets.value.map((x) => ({ id: x.id, name: x.name, kind: x.kind, ready: ls.ready(x.id), stale: x.id === curSet.value ? lockStale.value : x.snap.stale, ev: x.ev, baseEv: x.baseEv, what: x.what })));
const pickSet = (id: number) => ls.pick(id);
async function newSet() { if (await ls.add("locks", "Lock set")) { lockOpen.value = true; setsNote.value = "A new, empty set. Go to a decision and add a lock; the other sets stay as they are."; } }
const removeSet = (id: number) => ls.remove(id);
const copySet = (id: number) => ls.duplicate(id, (x) => ({ ...x, stale: true, roundedAt: 0, onePlay: "", onePlayCost: null, solvedWith: "" }));
const renameSet = (id: number, name: string) => ls.rename(id, name);
/** the other player's hands and replies after one of this player's actions */
async function loadReply(action: number) { const v = await nodeAt(view.value, [...history.value, action]); return { actions: v.actions, combos: v.kind === "player" ? v.combos : [] }; }

const saveOpen = ref(false); const saveName = ref(""); const saveBusy = ref(false); const saveError = ref(""); const savedId = ref("");
function openSave() { saveName.value = `${built.value.description} · ${boardText(node.value?.board.slice(0, 3) ?? [])}`; saveError.value = ""; saveOpen.value = true; }
async function saveNow() {
  if (!lastPayload) { saveError.value = "Only spots set up in Study a spot can be saved."; return; }
  saveBusy.value = true; saveError.value = "";
  try { const e = await sapi.librarySaveTwo(saveName.value, { payload: lastPayload, locks: lockStale.value ? [] : activeLocks.value, board: boardStr.value }); savedId.value = e.id; saveOpen.value = false; }
  catch (e) { saveError.value = String((e as Error).message ?? e); }
  finally { saveBusy.value = false; }
}
/** Keeps the flop of this solve as a small library file (see the Library page to get the file itself). */
async function shareNow() {
  if (!lastPayload) { saveError.value = "Only spots set up in Study a spot can be saved."; return; }
  saveBusy.value = true; saveError.value = "";
  try { const e = await sapi.libraryShare(saveName.value, { payload: lastPayload, board: boardStr.value }); savedId.value = e.id; saveOpen.value = false; }
  catch (e) { saveError.value = String((e as Error).message ?? e); }
  finally { saveBusy.value = false; }
}

// ---------- library files: the flop is stored, a turn is solved when its card is picked ----------
const fromFile = ref(false);
const turnBusy = ref(""); const turnError = ref("");
let pendingCard = "";
const turnNote = ref<api.TurnSolve | null>(null);
/** A node of the solve on screen. With a library file, a turn that is not solved yet is solved first. */
async function nodeAt(v: "base" | "locked", hist: number[]): Promise<api.NodeView> {
  try { return await sapi.studyNode(v, hist); }
  catch (e) {
    if (!fromFile.value || !String((e as Error).message ?? e).includes(api.TURN_NOT_SOLVED)) throw e;
    await solveTurn(hist);
    return await sapi.studyNode(v, hist);
  }
}
async function solveTurn(hist: number[]) {
  turnError.value = ""; iter.value = 0; expl.value = 100; turnBusy.value = pendingCard || "next";
  const t = window.setInterval(async () => { try { const [, it, , ex] = await sapi.studyProgress(); iter.value = it; expl.value = ex > 1e5 || it === 0 ? 100 : ex; } catch { /* ignore */ } }, 300);
  try { await sapi.studyTurn(hist, 0.1, 60, threads.value); }
  catch (e) { const m = String((e as Error).message ?? e); turnError.value = m.includes("cancelled") ? "Stopped. Pick a card to try again." : m; throw e; }
  finally { window.clearInterval(t); turnBusy.value = ""; }
}
/** The setup the result page needs, made from a library file written by the headless program. */
function payloadFromHeadless(h: Record<string, unknown>): Custom2 | null {
  const names = h.names as string[] | undefined; const spot = h.spot as { ranges?: Record<string, string> } | undefined; const tree = h.tree as { starting_pot?: number; effective_stack?: number } | undefined; const b = String(h.board ?? "");
  if (!names || names.length !== 2 || !spot?.ranges || !tree?.starting_pot || b.length !== 6) return null;
  const ids = [0, 2, 4].map((i) => RANK_CHARS.indexOf(b[i]) * 4 + SUIT_CHARS.indexOf(b[i + 1]));
  const res: ScenarioResult = { heroIsOop: false, pfrIsOop: false, oopRange: spot.ranges[names[0]] ?? "", ipRange: spot.ranges[names[1]] ?? "", pot: tree.starting_pot, stack: tree.effective_stack ?? 0,
    description: `${seatLabel(names[1])} against ${seatLabel(names[0]).toLowerCase()}`, oopName: seatLabel(names[0]), ipName: seatLabel(names[1]) };
  return { res, format: "hu", board: ids, profile: null, overrides: {} };
}

/** Re-opens a solve from the library without solving again. */
async function openSaved(e: api.LibraryEntry): Promise<{ ok: boolean; error: string }> {
  const headless = e.meta.headless as Record<string, unknown> | undefined;
  const p = (e.meta.payload as Custom2 | undefined) ?? (headless ? payloadFromHeadless(headless) ?? undefined : undefined);
  if (!p || !e.summary) return { ok: false, error: "That entry cannot be opened." };
  try {
    await sapi.libraryOpenTwo(e.id);
    fromFile.value = e.kind === "flop"; chipsPerBb.value = headless ? Number(headless.chips_per_bb) || 100 : p.chips && p.format === "hu" ? p.chips : 10; turnNote.value = null; turnError.value = "";
    lastPayload = p; custom.value = { res: p.res, format: p.format }; override.value = p.overrides; board.value = [...p.board];
    if (p.profile) applyProfile(p.profile); else exploitOn.value = false;
    await nextTick();
    oopRangeEdit.value = p.res.oopRange; ipRangeEdit.value = p.res.ipRange;
    manualLocks.value = (e.meta.locks as api.ManualLock[] | undefined) ?? []; lockStale.value = false; savedId.value = e.id; ls.reset();
    summary.value = { ...e.summary, swap_mode: false }; view.value = e.summary.locked ? "locked" : "base"; compareOn.value = true;
    history.value = []; crumbs.value = []; probs.value = []; takeaway.value = ""; saved.value = false; error.value = "";
    await load();
    step.value = "results";
    if (p.heroHand) { myHandInput.value = p.heroHand; await trackHand(); }
    await runReview();
    return { ok: true, error: "" };
  } catch (x) { return { ok: false, error: String((x as Error).message ?? x) }; }
}
/** Saves the solve on this screen to the library under `name` (the queue does this after each solve). */
async function saveNamed(name: string): Promise<{ ok: boolean; error: string }> {
  if (!lastPayload) return { ok: false, error: "Nothing to save." };
  try { const e = await sapi.librarySaveTwo(name, { payload: lastPayload, locks: [], board: boardStr.value }); savedId.value = e.id; return { ok: true, error: "" }; }
  catch (e) { return { ok: false, error: String((e as Error).message ?? e) }; }
}
defineExpose({ loadCustom, previewCustom, quickFlop, openSaved, saveNamed, reviewCustom, openPractice: () => { if (step.value === "results" && node.value && !practiceOn.value && (!summary.value?.icm || summary.value.icm.pct_per_chip)) { diffOn.value = false; void openPractice(); } } });
const oopRangeEdit = ref(""), ipRangeEdit = ref("");
const resetRanges = () => { oopRangeEdit.value = built.value.oopRange; ipRangeEdit.value = built.value.ipRange; };
watch(() => [built.value.oopRange, built.value.ipRange], resetRanges, { immediate: true });
const oppHelp = computed(() => OPPONENTS.find((o) => o.id === opponent.value)?.help ?? "");
const heroIdx = computed(() => (built.value.heroIsOop ? 0 : 1));
const villIdx = computed(() => 1 - heroIdx.value);
const villainName = computed(() => (villIdx.value === 0 ? built.value.oopName : built.value.ipName));
const sizingList = computed(() => SIZINGS[fmtKind.value]);
const sizing = computed(() => sizingList.value.find((s) => s.id === sizingId.value) ?? sizingList.value[0]);
const accuracy = computed(() => ACCURACY.find((a) => a.id === accuracyId.value)!);

const toggleBoard = (c: number) => {
  const i = board.value.indexOf(c);
  if (i >= 0) board.value.splice(i, 1);
  else if (board.value.length < 3) board.value.push(c);
};
const boardCards = computed(() =>
  [...board.value.slice(0, 3).sort((a, b) => b - a), ...board.value.slice(3)].map((c) => RANK_CHARS[c >> 2] + SUIT_CHARS[c & 3]));

const applyProfile = (id: string) => {
  exploitOn.value = true;
  // a preset name this version does not know (from a file saved by an older one) falls back to the first preset
  if (id !== "custom" && !PROFILES.some((x) => x.id === id)) id = PROFILES[0].id;
  profileId.value = id;
  if (id === "custom") return;
  const p = PROFILES.find((x) => x.id === id)!;
  LEAKS.forEach((l) => {
    leakOn[l.id] = l.id in p.leaks;
    if (l.id in p.leaks) leakStrength[l.id] = p.leaks[l.id];
  });
};
const leakList = computed<api.Leak[]>(() =>
  exploitOn.value
    ? LEAKS.filter((l) => leakOn[l.id]).map((l) => ({ player: villIdx.value, street: l.street, effect: l.effect, strength: leakStrength[l.id] }))
    : []
);
const leakSummary = computed(() => {
  if (profileId.value !== "custom") return PROFILES.find((p) => p.id === profileId.value)?.label ?? "";
  return LEAKS.filter((l) => leakOn[l.id]).map((l) => l.label.split(" — ")[0].toLowerCase()).join(", ");
});
// live reading; this tab's own stored solve is dropped when the next one starts, so it counts as free
startMemoryWatch();
const freeMb = computed(() => (memory.availMb ? memory.availMb + memory.heldGuidedMb : 0));

// memory saver: park the normal solve on disk while the exploit solve runs, and keep only one solve
// in memory while browsing. Turned on automatically when a normal solve won't fit comfortably.
const lowMemory = computed(() => leakList.value.length > 0 && (forceSaver.value || (freeMb.value > 0 && memMb.value > freeMb.value * 0.6)));
const memNeeded = computed(() => (lowMemory.value ? memLow.value : memMb.value));
const setupError = computed(() => {
  if (exploitOn.value && leakList.value.length === 0) return "Tick at least one habit, or choose “No habit”.";
  const how = fit(memNeeded.value, freeMb.value);
  if (how === "no") return noFitText(memNeeded.value);
  if (how === "slow" && !memory.allowSlow) return slowText(memNeeded.value, freeMb.value) + " Tick “Solve anyway” on the Study a spot page to start it.";
  return "";
});

const boardStr = computed(() => board.value.map((c) => RANK_CHARS[c >> 2] + SUIT_CHARS[c & 3]).join(""));
const threads = ref(4);
sapi.cpuThreads().then((n) => (threads.value = n)).catch(() => {});

const specCore = computed<api.StudySpec>(() => {
  const s = sizing.value;
  const pfrOop = built.value.pfrIsOop;
  return {
    oop_range: oopRangeEdit.value, ip_range: ipRangeEdit.value, board: boardStr.value,
    pot: built.value.pot, stack: built.value.stack,
    // no opening bet below the big blind; a spot from Study a spot brings its own figure in its overrides
    min_bet: fmtKind.value === "hu" ? Math.round(chipsPerBb.value) : 0,
    oop_flop_bet: pfrOop ? s.pfrFlop : s.callerFlop, ip_flop_bet: pfrOop ? s.callerFlop : s.pfrFlop,
    turn_bet: s.turn, river_bet: s.river, raise: s.raise, allin_threshold: 1.5,
    accuracy_pct: accuracy.value.pct, max_iter: accuracy.value.iters, leaks: leakList.value, threads: threads.value,
    low_memory: false, freeze_rest: freezeRest.value, confidence: confidence.value,
    ...(custom.value ? override.value : {}),
    ...(picked.value?.overrides ?? {}),
  };
});
const spec = computed<api.StudySpec>(() => ({ ...specCore.value, low_memory: lowMemory.value }));
watch(specCore, async (sp) => {
  if (sp.board.length < 6) { memMb.value = 0; memLow.value = 0; return; }
  try { [memMb.value, memLow.value] = await sapi.studyMemory(sp); error.value = ""; }
  catch (e) { memMb.value = 0; memLow.value = 0; error.value = String(e); }
}, { immediate: true, deep: true });

// ---------- solving ----------
const phase = ref(0), iter = ref(0), maxIter = ref(1), expl = ref(100);
const startedAt = ref(0), phaseStartedAt = ref(0), now = ref(0);
let timer: number | undefined;
const phaseText = computed(() =>
  picking.value ? `First, a rough solve to pick bet sizes: trying ${SIZES_TRIED.join(", ")}% of the pot` :
  ["Starting", "Step 1 of " + (leakList.value.length ? 2 : 1) + ": the normal (game-theory) strategy", "Applying the habit to every decision", "Step 2 of 2: your best counter-strategy", "Done", "Stopped"][phase.value] ?? ""
);
const progressPct = computed(() => {
  const target = accuracy.value.pct;
  const conv = expl.value <= target ? 1 : Math.max(0, Math.min(1, Math.log(100 / expl.value) / Math.log(100 / target)));
  const p = Math.max(iter.value / maxIter.value, conv);
  if (!leakList.value.length) return Math.round(p * 100);
  if (phase.value <= 1) return Math.round(p * 50);
  if (phase.value === 2) return 50;
  return Math.round(50 + p * 50);
});
const elapsedText = computed(() => secs((now.value - startedAt.value) / 1000));
// a node lock or "solve further" on this result shows in the menu bar too, on every page
if (props.slot) reportWhile(`result-${props.slot}`, () => (relocking.value ? "Node lock" : furthering.value ? "Solving further" : simplerBusy.value ? "Simpler tree" : ""), () => progressPct.value, () => (relocking.value ? "Solving again with the locked decisions." : furthering.value ? "Taking this solve closer to balanced play." : "Solving the spot again without the rarely used bets, in a new tab."));
const etaText = computed(() => {
  const t = (now.value - phaseStartedAt.value) / 1000;
  if (iter.value < 10 || t < 3) return "Estimating time…";
  const rate = iter.value / t;
  let left = (maxIter.value - iter.value) / rate;
  if (leakList.value.length && phase.value <= 1) left += maxIter.value / rate; // second solve to come
  return `at most ~${secs(left)} left, often less`;
});

const summary = ref<api.StudySummary | null>(null);
// a locked solve on screen always belongs to a set: the first solve's habit and a saved file's locks get one here
watch(() => !!summary.value?.locked && !curSet.value, (on) => { if (on) ls.adopt(habitInSolve.value && habitOn.value && !manualLocks.value.length ? `Vs ${leakSummary.value.toLowerCase()}` : "Lock set"); });
const startSolve = async () => {
  error.value = "";
  step.value = "solving";
  phase.value = 0; iter.value = 0; expl.value = 100;
  startedAt.value = phaseStartedAt.value = now.value = Date.now();
  let lastPhase = 0;
  timer = window.setInterval(async () => {
    now.value = Date.now();
    try {
      const [ph, it, mx, ex] = await sapi.studyProgress();
      if (ph !== lastPhase) { lastPhase = ph; phaseStartedAt.value = Date.now(); }
      phase.value = ph; iter.value = it; maxIter.value = mx || 1; expl.value = ex > 1e5 || it === 0 ? 100 : ex;
    } catch { /* ignore */ }
  }, 500);
  try {
    if (autoSizes.value && custom.value) {
      picked.value = null; picking.value = true;
      try { picked.value = await sapi.studyPickSizes(spec.value, SIZES_TRIED, 2, freeMb.value ? freeMb.value * 0.85 : 0); }
      finally { picking.value = false; }
      phaseStartedAt.value = Date.now(); iter.value = 0; expl.value = 100;
    }
    const s = await sapi.studySolve(spec.value);
    window.clearInterval(timer);
    if (s.error) { error.value = s.error; step.value = "setup"; return; }
    summary.value = s;
    view.value = s.locked ? "locked" : "base";
    compareOn.value = !s.swap_mode;
    history.value = []; crumbs.value = []; probs.value = [];
    takeaway.value = ""; saved.value = false;
    await load();
    step.value = "results";
  } catch (e) {
    window.clearInterval(timer);
    error.value = String(e);
    step.value = "setup";
  }
};
const cancel = () => sapi.studyCancel();

// ---------- results ----------
const view = ref<"base" | "locked">("base");
const history = ref<number[]>([]);
const crumbs = ref<string[]>([]);
const probs = ref<number[]>([]); // probability of reaching each step of the line
const node = ref<api.NodeView | null>(null);
const compareNode = ref<api.NodeView | null>(null);
const selectedCell = ref<number | null>(null);
const takeaway = ref("");
const copied = ref(false);
const saved = ref(false);
const compareOn = ref(true);
const busy = ref(false); const slow = lingering(busy);
const introDismissed = ref(store("ns-intro") === "1");
const dismissIntro = () => { introDismissed.value = true; persist("ns-intro", "1"); };

const load = async () => {
  busy.value = true;
  try {
    node.value = await nodeAt(view.value, history.value);
    compareNode.value = summary.value?.locked && compareOn.value
      ? await sapi.studyNode(view.value === "locked" ? "base" : "locked", history.value)
      : null;
    turnNote.value = fromFile.value && node.value.board.length > 3 ? await sapi.studyTurnNote(history.value) : null;
    await refreshMyHand();
  } finally { busy.value = false; }
  if (!takeaway.value) takeaway.value = await suggestTakeaway();
};
const setView = async (v: "base" | "locked") => { view.value = v; await load(); };
const play = async (action: number, label: string) => {
  const v = node.value!;
  const actor = v.kind === "player" ? actorName.value : "";
  const p = (probs.value[probs.value.length - 1] ?? 1) * (v.kind === "player" ? v.action_freqs[action] : 1);
  history.value = [...history.value, action];
  probs.value = [...probs.value, p];
  crumbs.value = [...crumbs.value, actor ? `${actor}: ${label}` : `${v.board.length === 3 ? "Turn" : "River"} ${label}`];
  selectedCell.value = null;
  pendingCard = v.kind === "chance" ? label : "";
  try { await load(); }
  catch (e) {
    // a library file's turn could not be solved (or was stopped): stay where the card is picked
    if (!(fromFile.value && v.kind === "chance")) throw e;
    history.value = history.value.slice(0, -1); probs.value = probs.value.slice(0, -1); crumbs.value = crumbs.value.slice(0, -1);
  }
};
const goTo = async (n: number) => {
  history.value = history.value.slice(0, n);
  crumbs.value = crumbs.value.slice(0, n);
  probs.value = probs.value.slice(0, n);
  selectedCell.value = null;
  await load();
};
// the range at this decision as text, to paste into a range box or a note
const rangeCopied = ref("");
async function copyRange(action: number) {
  const v = node.value; if (!v || v.kind !== "player") return;
  const weights = new Map<string, number>();
  v.grid.forEach((c, i) => {
    const left = c.weight <= 0 ? 0 : c.full && c.reach !== undefined ? Math.min(1, c.reach / c.full) : 1; // share of this hand still in the range
    const w = Math.round(left * (action < 0 ? 1 : c.freqs[action] ?? 0) * 100) / 100;
    const r = Math.floor(i / 13), k = i % 13;
    if (w >= 0.01) weights.set(r === k ? R[r] + R[k] : r < k ? R[r] + R[k] + "s" : R[k] + R[r] + "o", Math.min(1, w));
  });
  const text = formatRange({ weights, extras: [] });
  try { await navigator.clipboard.writeText(text); rangeCopied.value = text ? `Copied (${rangePercent({ weights, extras: [] }).toFixed(1)}% of hands)` : "Nothing to copy: no hands take this action"; }
  catch { rangeCopied.value = "Could not reach the clipboard"; }
  window.setTimeout(() => { rangeCopied.value = ""; }, 2500);
}
async function chartPicture(how: "copy" | "save") {
  const v = node.value; if (!v || v.kind !== "player") return;
  const where = crumbs.value.length ? crumbs.value.join(" › ") : "First decision";
  const cv = drawChart({
    title: `${actorName.value} on ${boardText(v.board)}`, sub: `${built.value.description} ${where}. Pot ${fmt(v.pot)}.`,
    grid: v.grid, actions: v.actions.map((_x, a) => shortAction(a)), freqs: v.action_freqs, colors: colors.value, dark: document.documentElement.classList.contains("dark"),
  });
  try {
    if (how === "copy") { await copyPicture(cv); rangeCopied.value = "Picture copied"; }
    else if (await savePicture(cv, `${actorName.value} ${v.board.join("")}.png`.replace(/[^\w .-]+/g, " "))) rangeCopied.value = "Picture saved";
  } catch (e) { rangeCopied.value = how === "copy" ? "Could not copy a picture here; use save" : String((e as Error).message ?? e); }
  window.setTimeout(() => { rangeCopied.value = ""; }, 2500);
}
// a roll of 1 to 100 for following a mixed strategy with the tracked hand
const roll = ref(1 + Math.floor(Math.random() * 100));
const reroll = () => { roll.value = 1 + Math.floor(Math.random() * 100); };
const rollPick = computed(() => {
  const f = myView.value?.acting ? myView.value.freqs : null; if (!f || !f.length) return -1;
  let acc = 0;
  for (let a = 0; a < f.length; a++) { acc += f[a] * 100; if (roll.value <= acc + 1e-6) return a; }
  return f.indexOf(Math.max(...f));
});
/** Walks the line `h` from the start, in the solve on screen. */
async function jumpTo(h: number[]) {
  await goTo(0);
  for (const x of h) { const v = node.value; if (!v || v.kind === "terminal") break; await play(x, v.kind === "player" ? actionLabel(x) : cardLabel(x)); }
}
// the right-hand column shows one group of panels at a time
type SideTab = "overview" | "ranges" | "hands" | "tools" | "review";
const sideTab = ref<SideTab>("overview");
const sideTabs = computed<{ id: SideTab; label: string }[]>(() => [
  { id: "overview", label: "Overview" }, { id: "ranges", label: "Range details" }, { id: "hands", label: "Every hand" }, { id: "tools", label: "Simplify & notes" },
  ...(review.value || reviewError.value ? [{ id: "review" as SideTab, label: "Hand review" }] : []),
]);
watch(() => !!(review.value || reviewError.value), (on) => { sideTab.value = on ? "review" : sideTab.value === "review" ? "overview" : sideTab.value; });
// keyboard movement through the line (results page only, and never while typing in a field)
const kbd = ref(-1);
watch(node, () => { kbd.value = -1; reroll(); });
// the trainer takes the place of the result while it is open
const practiceOn = ref(false);
const diffOn = ref(false);
/** the questions on adjusting to the player the locks describe */
const adjustOn = ref(false);
/** an answered question's decision, opened in the result beside it or in place of the questions: the solve against the player */
async function showFromAdjust(h: number[]) { if (!showBeside.value) adjustOn.value = false; if (summary.value?.locked) view.value = "locked"; await jumpTo(h); }
const pEngine = engine2(sapi, () => threads.value);
/** in a prize-money solve a cost is a share of the prize pool, not big blinds */
const prizeCost = computed(() => { const k = summary.value?.icm?.pct_per_chip; return k ? (chips: number) => `${(chips * k).toFixed(chips * k < 0.095 ? 3 : 2)}% of the prize pool` : undefined; });
// the small library files Practice can play in turn (offered when the result on screen is one of them)
const packEntries = ref<api.LibraryEntry[]>([]);
/** how Practice opens: at the decision on screen with one hand, when it is opened from a reviewed decision */
const practiceInit = ref({ here: false, hand: "" });
async function practiceRow(r: api.ReviewRow) {
  await showReviewRow(r);
  practiceInit.value = { here: true, hand: myHand.value || lastHeroHand.value || "" };
  await openPractice(true);
}
async function openPractice(keep = false) {
  if (keep !== true) practiceInit.value = { here: false, hand: "" };
  practiceOn.value = true;
  try { packEntries.value = (await sapi.libraryEntries()).filter((e) => e.kind === "flop" && !!e.summary && !e.summary.icm && !!(e.meta.payload || e.meta.headless)); } catch { packEntries.value = []; }
}
async function packNext() {
  const list = packEntries.value.filter((e) => e.id !== savedId.value);
  if (!list.length) return;
  const r = await openSaved(list[Math.floor(Math.random() * list.length)]);
  if (!r.ok) throw new Error(r.error);
}
async function showFromPractice(h: number[]) { if (!showBeside.value) practiceOn.value = false; await jumpTo(h); }
function onKey(ev: KeyboardEvent) {
  if (practiceOn.value) return;
  if (diffOn.value) { if (ev.key === "Escape") { diffOn.value = false; return; } if (!showBeside.value) return; }
  if (adjustOn.value) { if (ev.key === "Escape") adjustOn.value = false; return; }
  if (!props.active || step.value !== "results" || busy.value || ev.ctrlKey || ev.metaKey || ev.altKey) return;
  const t = ev.target as HTMLElement | null;
  if (t && (t.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName))) return;
  const v = node.value; if (!v) return;
  const n = v.kind === "player" ? v.actions.length : 0;
  const k = ev.key;
  if (k === "ArrowLeft" || k === "Backspace") { if (history.value.length) { ev.preventDefault(); void goTo(history.value.length - 1); } return; }
  if (k === "Home") { if (history.value.length) { ev.preventDefault(); void goTo(0); } return; }
  if (!n) return;
  if (k === "ArrowDown") { ev.preventDefault(); kbd.value = (kbd.value + 1) % n; return; }
  if (k === "ArrowUp") { ev.preventDefault(); kbd.value = (kbd.value + n - 1 + (kbd.value < 0 ? 1 : 0)) % n; return; }
  if ((k === "Enter" || k === "ArrowRight") && kbd.value >= 0 && kbd.value < n) {
    if (t && t.tagName === "BUTTON" && k === "Enter") return; // let a focused button act as itself
    ev.preventDefault(); void play(kbd.value, actionLabel(kbd.value)); return;
  }
  if (/^[1-9]$/.test(k) && Number(k) <= n) { ev.preventDefault(); void play(Number(k) - 1, actionLabel(Number(k) - 1)); }
}
onMounted(() => window.addEventListener("keydown", onKey));
onBeforeUnmount(() => window.removeEventListener("keydown", onKey));
const lineProb = computed(() => probs.value[probs.value.length - 1] ?? 1);
const probText = (p: number) => (p >= 0.1 ? pct(p) : p >= 0.01 ? `${(p * 100).toFixed(1)}%` : "under 1%");

const actorName = computed(() => {
  if (!node.value || node.value.kind !== "player") return "";
  return node.value.player === 0 ? built.value.oopName : built.value.ipName;
});
const colors = computed(() => actionColors(node.value?.actions ?? []));
const actionLabel = (i: number) => {
  const v = node.value!;
  const a = v.actions[i];
  if (a === undefined) return ""; // a list from the previous decision can still be on screen for a moment
  const amt = v.action_amounts[i];
  if (a.startsWith("Bet")) return `Bet ${fmt(amt)} (${Math.round((amt / v.pot) * 100)}% pot)`;
  if (a.startsWith("Raise")) return `Raise to ${fmt(amt)}`;
  if (a.startsWith("All-in")) return `All-in ${fmt(amt)}`;
  return a;
};
const shortAction = (i: number) => {
  const v = node.value!;
  const a = v.actions[i];
  if (a.startsWith("Bet")) return `bet ${Math.round((v.action_amounts[i] / v.pot) * 100)}%`;
  if (a.startsWith("Raise")) return "raise";
  if (a.startsWith("All-in")) return "all-in";
  return a.toLowerCase();
};
const notes = computed(() => (node.value ? describeNode(node.value, actorName.value, fmt) : []));
const compareNotes = computed(() => {
  if (!node.value || !compareNode.value || view.value !== "locked") return [];
  return compareNodes(compareNode.value, node.value, actorName.value, node.value.player === heroIdx.value, fmt);
});
const evGain = computed(() => { const s = summary.value; if (!s) return 0; const t = s.turn_lock; return t ? t.locked_ev[heroIdx.value] - t.base_ev[heroIdx.value] : s.locked_ev[heroIdx.value] - s.base_ev[heroIdx.value]; });
const r1 = (x: number) => Math.round(x * 10) / 10;
/** the two turn solves are each only accurate to a share of the pot; a smaller difference between them is noise */
const turnLockNoise = computed(() => { const t = summary.value?.turn_lock; return t ? ((t.expl_pct + t.base_expl_pct) / 100) * t.pot : 0; });
const cardName = (c: string) => (c[0] === "T" ? "10" : c[0]) + SUIT_SYMBOL[c[1]];
const dealable = computed(() => new Set((node.value?.cards ?? []).map((c) => c[1])));
const terminalText = computed(() => {
  const last = crumbs.value[crumbs.value.length - 1] ?? "";
  return last.includes("Fold") ? "Someone folded, so the other player wins the pot." : "The hand goes to showdown and the best hand wins.";
});

const cardLabel = (id: number) => RANK_CHARS[id >> 2] + SUIT_SYMBOL[SUIT_CHARS[id & 3]];
const suitColor = (id: number) => SUIT_COLOR[SUIT_CHARS[id & 3]];
const RANK_ORDER = "23456789TJQKA";
const sortFlop = (b: string[]) => [...b.slice(0, 3).sort((x, y) => RANK_ORDER.indexOf(y[0]) - RANK_ORDER.indexOf(x[0])), ...b.slice(3)];
/** what the next player does, and who is ahead, if this card comes */
let cardNotes: { key: string; notes: Map<number, api.CardNote> } | null = null;
async function loadCard(id: number): Promise<CardRow> {
  if (fromFile.value && node.value?.board.length === 3) {
    // a library file keeps what the whole solve said about every turn card, so none has to be solved for this
    const key = history.value.join(",");
    if (cardNotes?.key !== key) cardNotes = { key, notes: new Map((await sapi.studyCards(history.value)).map((c) => [c.id, c])) };
    const c = cardNotes.notes.get(id);
    if (c) return { actor: built.value.oopName, bet: c.bet, equity: [...c.equity], ev: summary.value?.icm ? undefined : [...c.ev] };
  }
  const v = await nodeAt(view.value, [...history.value, id]);
  const bet = v.actions.reduce((a, name, i) => a + (/^(Bet|Raise|All-in)/.test(name) ? v.action_freqs[i] : 0), 0);
  return { actor: v.player === 0 ? built.value.oopName : built.value.ipName, bet, equity: [...v.equity], ev: summary.value?.icm ? undefined : [...v.ev] };
}
const displayBoard = computed(() => sortFlop(node.value?.board ?? []));
const boardText = (b: string[]) => sortFlop(b).map((c) => c[0] + SUIT_SYMBOL[c[1]]).join(" ");
const R = "AKQJT98765432";
const cellName = (i: number) => {
  const r = Math.floor(i / 13), c = i % 13;
  return r === c ? R[r] + R[c] : r < c ? R[r] + R[c] + " suited" : R[c] + R[r] + " offsuit";
};
const SYMBOL_SUIT: Record<string, string> = { "♣": "c", "♦": "d", "♥": "h", "♠": "s" };
const steps = computed<Step[]>(() => crumbs.value.map((c) => {
  const k = c.indexOf(": ");
  if (k >= 0) return { who: c.slice(0, k), text: c.slice(k + 2) };
  const [street, card = ""] = c.split(" ");
  const suit = SYMBOL_SUIT[card.slice(-1)]; const r = card.slice(0, -1) === "10" ? "T" : card.slice(0, -1);
  return suit ? { who: street, text: card, card: r + suit } : { who: street, text: card };
}));
const nowText = computed(() => {
  const v = node.value; if (!v) return "";
  return v.kind === "player" ? `${actorName.value} to act` : v.kind === "chance" ? `Deal the ${v.board.length === 3 ? "turn" : "river"}` : "Hand over";
});
const cellCombos = computed(() => (node.value?.combos ?? []).filter((c) => c.cell === selectedCell.value));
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
// the other player's range beside the deciding player's; open or closed is remembered on this computer
const otherOn = ref(false);
try { otherOn.value = localStorage.getItem("pontiac.other") === "on"; } catch { /* no storage: closed */ }
function setOther(open: boolean) { if (open === otherOn.value) return; otherOn.value = open; try { localStorage.setItem("pontiac.other", open ? "on" : "off"); } catch { /* not remembered */ } }
/** one neutral bar per square: how much of the hand is left */
const otherGrid = computed(() => (node.value?.kind === "player" && node.value.other_grid?.length === 169 ? node.value.other_grid.map((c) => ({ ...c, freqs: c.weight > 0 ? [1] : [] })) : null));
const otherCombos = computed(() => (node.value?.other_grid ?? []).reduce((s, c) => s + (c.reach ?? 0), 0));
// a type of hand picked in "play by type of hand": the chart fades every other square and the hands table lists only that type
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
/** per chart square: does any hand of the picked type sit in it? null when nothing is picked or the type is not held here */
const typeLit = computed<boolean[] | null>(() => {
  const n = node.value; const hands = typeHands.value;
  if (!n || !hands) return null;
  const lit = new Array<boolean>(169).fill(false);
  for (const c of n.combos) if (hands.has(c.hand)) lit[c.cell] = true;
  return lit;
});
// One action shown alone: click it in the chart's colour key. The chart fades every hand that never takes it and draws
// only that action's share in the rest; the "Every hand" table lists just those hands, most often first.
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
/** The group in words: "Flush draw, top pair" / "Hands that bet 75%". */
const shownWhat = computed(() => {
  const types = Object.entries(typePick.value).filter(([, v]) => v === "show").map(([k]) => k); const hidden = Object.entries(typePick.value).filter(([, v]) => v === "hide").map(([k]) => k);
  const parts: string[] = [];
  if (pickedCells.value.size) parts.push(`${pickedCells.value.size} picked square${pickedCells.value.size === 1 ? "" : "s"}`);
  if (types.length) parts.push(`${parts.length ? "of " : ""}${types.join(", ")}`); else if (hidden.length) parts.push(`${parts.length ? "without" : "every hand except"} ${hidden.join(", ")}`);
  if (soloAct.value !== null) parts.push(`${parts.length ? "that" : "Hands that"} ${shortAction(soloAct.value).toLowerCase()}`);
  const text = parts.join(" "); return text ? text[0].toUpperCase() + text.slice(1) : "The hands shown";
});
const soloNote = computed(() => {
  const n = node.value; const a = soloAct.value; if (!n || a === null) return "";
  let all = 0, some = 0, part = 0, kinds = 0;
  for (const c of n.combos) { all += c.weight; const f = c.freqs[a] ?? 0; part += c.weight * f; if (c.weight > 0.0005 && f >= 0.005) { some += c.weight; kinds++; } }
  if (!all) return "";
  return `Only ${shortAction(a)}: ${kinds} exact hands take it at least sometimes; together it is ${Math.round((part / all) * 100)}% of the range. The full list is under "Every hand".`;
});
// the table drawing can be hidden; the choice is remembered on this computer
const tableOn = ref(true);
try { tableOn.value = localStorage.getItem("pontiac.table") !== "off"; } catch { /* no storage: keep it on */ }
function toggleTable() { tableOn.value = !tableOn.value; try { localStorage.setItem("pontiac.table", tableOn.value ? "on" : "off"); } catch { /* not remembered */ } }
const selectCell = (i: number) => { selectedCell.value = selectedCell.value === i ? null : i; };

// ---------- your hand ----------
const myHandInput = ref("");
const myHand = ref("");
const myHandError = ref("");
const myView = ref<api.HandView | null>(null);
const myCompare = ref<api.HandView | null>(null);
const normHand = (s: string) => {
  const t = s.replace(/\s/g, "");
  if (!/^[2-9tjqkaTJQKA][cdhsCDHS][2-9tjqkaTJQKA][cdhsCDHS]$/.test(t)) return "";
  return t[0].toUpperCase() + t[1].toLowerCase() + t[2].toUpperCase() + t[3].toLowerCase();
};
const myCell = computed(() => {
  if (!myHand.value) return null;
  const r1 = R.indexOf(myHand.value[0]), r2 = R.indexOf(myHand.value[2]);
  const suited = myHand.value[1] === myHand.value[3];
  const [hi, lo] = r1 <= r2 ? [r1, r2] : [r2, r1];
  if (hi === lo) return hi * 13 + hi;
  return suited ? hi * 13 + lo : lo * 13 + hi;
});
const trackHand = async () => {
  const h = normHand(myHandInput.value);
  if (!h) { myHandError.value = "Type two cards with suits, like AhKd or 7c7d."; return; }
  if (h.slice(0, 2) === h.slice(2)) { myHandError.value = "Those are the same card twice."; return; }
  myHandError.value = "";
  myHand.value = h;
  myHandInput.value = h;
  await refreshMyHand();
};
const trackCell = async (i: number) => {
  const r = Math.floor(i / 13), c = i % 13;
  const used = new Set(node.value?.board ?? []);
  const suits = ["s", "h", "d", "c"];
  let pick = "";
  if (r === c || r > c) {
    // pair or offsuit: two different suits
    const [a, b] = r === c ? [R[r], R[r]] : [R[c], R[r]];
    outer: for (const s1 of suits) for (const s2 of suits) {
      if (s1 === s2) continue;
      if (!used.has(a + s1) && !used.has(b + s2)) { pick = a + s1 + b + s2; break outer; }
    }
  } else {
    for (const s of suits) if (!used.has(R[r] + s) && !used.has(R[c] + s)) { pick = R[r] + s + R[c] + s; break; }
  }
  if (pick) { myHandInput.value = pick; await trackHand(); }
};
async function refreshMyHand() {
  if (!myHand.value || !summary.value) { myView.value = null; myCompare.value = null; return; }
  try {
    myView.value = await sapi.studyHand(view.value, history.value, heroIdx.value, myHand.value);
    myCompare.value = compareOn.value && summary.value.locked
      ? await sapi.studyHand(view.value === "locked" ? "base" : "locked", history.value, heroIdx.value, myHand.value)
      : null;
  } catch (e) { myHandError.value = String(e); }
}

// ---------- takeaway & notebook ----------
async function suggestTakeaway(): Promise<string> {
  const hist = history.value;
  let hv = await sapi.studyNode(view.value, hist);
  let path = hist;
  let facing = "";
  if (hv.kind === "player" && hv.player !== heroIdx.value) {
    // follow the other player's most common action, so the note is about a spot that actually comes up
    const top = hv.action_freqs.indexOf(Math.max(...hv.action_freqs));
    const name = hv.actions[top];
    facing = name === "Check" ? " when checked to" : ` facing a ${/^All-in/.test(name) ? "shove" : "bet"} of ${fmt(hv.action_amounts[top])}`;
    path = [...hist, top];
    hv = await sapi.studyNode(view.value, path);
  }
  if (hv.kind !== "player") return "";
  const words = (v: api.NodeView) => {
    const ag = (fr: number[]) => fr.map((f, i) => (/^(Bet|Raise|All-in)/.test(v.actions[i]) ? f : 0)).reduce((x, y) => x + y, 0);
    if (v.actions[0] === "Fold") {
      const call = v.actions.findIndex((x) => x === "Call");
      return `fold ${pct(v.action_freqs[0])}, call ${pct(call >= 0 ? v.action_freqs[call] : 0)}, raise ${pct(ag(v.action_freqs))}`;
    }
    return `bet ${pct(ag(v.action_freqs))} (strong hands ${pct(ag(v.buckets[0].freqs))}, weak hands ${pct(ag(v.buckets[2].freqs))})`;
  };
  const where = facing;
  const base = view.value === "base" ? hv : await sapi.studyNode("base", path);
  let text = `${built.value.description} On ${boardText(hv.board)}${where}: game-theory play is to ${words(base)}.`;
  if (summary.value?.locked) {
    const lv = view.value === "locked" ? hv : await sapi.studyNode("locked", path);
    if (lv.kind === "player") text += ` Against ${leakSummary.value.toLowerCase()}: ${words(lv)}, worth about ${evGain.value >= 0 ? "+" : ""}${fmt(evGain.value)} a hand if the habit is that strong.`;
  }
  return text + " [Lockpick GTO solve]";
}
const copyText = async (t: string) => {
  try { await navigator.clipboard.writeText(t); copied.value = true; setTimeout(() => (copied.value = false), 1500); } catch { /* ignore */ }
};
const notebookOpen = ref(false);
const saveTakeaway = () => {
  if (!addNote(takeaway.value)) return;
  saved.value = true;
  setTimeout(() => (saved.value = false), 1800);
};
</script>

<style scoped>
.step-title { @apply font-display font-extrabold text-lg flex items-center gap-2.5; }
.step-num { @apply inline-flex items-center justify-center w-7 h-7 rounded-full bg-ink text-white text-sm font-body font-bold; }
.choice { @apply w-full text-left bg-surface border border-rule rounded-lg px-3.5 py-3 hover:border-felt transition-colors; }
.choice-on { @apply border-felt ring-1 ring-felt bg-felt-light; }
.pill { @apply px-3 py-1.5 rounded-full border border-rule bg-surface text-sm hover:border-felt transition-colors; }
.pill-on { @apply border-felt bg-felt text-onfelt hover:border-felt; }
.field { @apply flex flex-col text-sm gap-1 font-bold; }
.input { @apply rounded-md border-rule text-sm font-normal focus:border-felt focus:ring-felt; }
.hint { @apply text-sm text-muted; }
.deck-btn { @apply h-9 rounded-md border border-rule bg-surface text-sm font-bold font-display hover:border-felt disabled:opacity-25 disabled:hover:border-rule; }
.stat { @apply rounded-lg bg-paper py-2; }
.stat dt { @apply text-xs text-muted; }
.stat dd { @apply font-display font-extrabold text-lg tabular-nums; }
.btn-solve { @apply w-full py-3 rounded-lg bg-felt text-onfelt text-lg font-bold hover:bg-felt-dark disabled:opacity-40 disabled:hover:bg-felt; }
.btn-primary { @apply px-3.5 py-1.5 rounded-md bg-felt text-onfelt text-sm font-bold hover:bg-felt-dark; }
.btn-quiet { @apply px-3 py-1.5 rounded-md border border-rule bg-surface text-sm font-bold hover:border-felt disabled:opacity-40; }
.crumb { @apply px-2.5 py-1 rounded-md bg-surface border border-rule hover:border-felt; }
.panel { @apply bg-surface rounded-xl border border-rule px-3 py-2; }
.panel > h3 { @apply text-sm; }
/* results: the page stays put and each column scrolls by itself */
/* the chart column is as wide as the chart can be tall, so nothing is lost beside it; the rest goes to the other columns */
.res-grid { display: grid; gap: 0.5rem; grid-template-columns: clamp(25rem, calc(100vh - 16.4rem), 50%) minmax(0, 1fr); }
.res-col { min-height: 0; overflow-y: auto; padding-right: 0.125rem; scrollbar-gutter: stable; scrollbar-width: thin; }
.res-right { min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 0.5rem; padding-right: 0.125rem; scrollbar-width: thin; }
.res-right > .res-col { overflow: visible; flex-shrink: 0; padding-right: 0; }
.res-right-2 { display: grid; gap: 0.5rem; grid-template-columns: minmax(420px, 0.85fr) minmax(0, 1.15fr); overflow: hidden; padding-right: 0; }
.res-right-2 > .res-col { overflow-y: auto; height: 100%; padding-right: 0.125rem; }
.btn-mini { @apply px-2 py-0.5 rounded-md border border-rule bg-surface text-xs font-bold whitespace-nowrap hover:border-felt disabled:opacity-50; }
.info { @apply inline-flex items-center justify-center w-4 h-4 ml-1 rounded-full border border-rule text-[10px] font-bold text-muted cursor-help align-middle; }
.chip { @apply inline-flex items-center px-2 py-0.5 rounded-full border border-rule bg-surface font-bold hover:border-felt; }
.tabs { @apply sticky top-0 z-10 flex gap-1 bg-paper pb-1 border-b border-rule overflow-x-auto; }
.tabs > button { @apply shrink-0 whitespace-nowrap px-3 py-1.5 rounded-t-lg text-sm font-bold text-muted border border-transparent hover:text-ink; }
.tabs > .tab-on { @apply text-ink bg-surface border-rule border-b-transparent; }
.action-row { @apply w-full flex items-center gap-3 rounded-lg border border-rule px-3 py-1.5 hover:border-felt hover:bg-felt-light/40 transition-colors; }
.action-row.action-row-kbd { @apply border-felt ring-2 ring-felt/40; }
.seg { @apply inline-flex rounded-lg border border-ink overflow-hidden; }
.seg button { @apply px-3 py-1.5 text-sm font-bold bg-surface; }
.seg .seg-on { @apply bg-felt text-onfelt; }
button:focus-visible, input:focus-visible, select:focus-visible, summary:focus-visible { @apply outline-none ring-2 ring-felt ring-offset-1; }
</style>
