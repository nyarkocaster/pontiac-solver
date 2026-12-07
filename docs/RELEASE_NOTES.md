# Pontiac Solver 0.15.0

**New in 0.15.0 (in progress, not released).** Builds of `main` carry this number so a test build can be told from the 0.14.0 release.

- **Hand review for three players.** Paste a hand that three players took to the flop, solve it, and the result opens on "Your hand, decision by decision": each of your decisions priced for the exact hand held, what the solve does with it, and what your action gave up. A bet of a size the solve does not have is read as the closest one and the table says so. If the hand's turn card was not among the cards the flop solve dealt, a button solves that turn exactly and the review goes on through the turn and river. "Show" opens the result at that decision.
- **Find the leaks in a session.** Load a whole session (Study a spot, "Paste a hand history" or "Open a file") and use "Find the leaks in this session": the hands are solved one after another, biggest first, and every decision made after the flop is priced against its solve. The report adds up what was given up, by kind of mistake ("called where folding was best") and by street, and lists the costliest decisions with a Study button. Choose how many hands; it can be stopped and gone on with later, and what is done is kept. Pots with two or three players at the flop are covered. A record that shows several players' cards asks whose hands to read it as. Solves over a chosen size can be left out (deep cash pots with wide ranges need several GB each), and "one bet size a street" keeps each solve small. A hand played from outside the range suggested for its seat is added to that range for the review, and its row says so.
- **Sweeps with habits and node locks (headless program and Python package).** A sweep's spot can now carry `habits` or `node_locks`: every flop is solved normally and again with them, and each row, the averages and the spreadsheet file report what each player averages then and the change from the normal solve. A sweep can also take its flops from another sweep's folder, so two sweeps cover exactly the same flops.
- **A result that fits the window.** The hand picked in the chart now opens right beside the chart, suit by suit, on two- and three-player results; before it sat far down the Overview tab. "Make it simpler to play", the solution's quality and the takeaway moved to a tab of their own, and panels are a little tighter, so Overview fits without scrolling on a full-size window. The card that follows the pointer over the chart no longer nudges the chart's size.
- **"Less mixing" gives an answer.** Its button is now "Solve it and show the cost", and the answer appears under it: the cost a hand and as a share of the pot, a plain verdict, both average results, and how many hands at the decision on screen play differently, with a button to switch between the two strategies.
- **Tools take any number.** "Fewer sizes" and "Less mixing" accept any percentage instead of a short list; a note appears when the number is past what counts as tidying up. The solver's own 50% cap on "Fewer sizes" is gone. The same now holds across the app: the flop report takes any number of flops beside its four buttons; the leak finder takes any hand count and any size limit; the heads-up preflop tool takes any opening size and any re-raise multiple; three-player spots can be given typed bet sizes, raise sizes, the most raises a street and an accuracy target in place of the three presets; and up to 24 results can be open as tabs (those not on screen wait on disk). Where a choice can make a solve very large or slow, the page says so and the size estimate shows it before anything runs.
- **No seat has to be marked as yours.** "This is me" is optional and can be clicked off. A spot with no seat marked solves as before; nobody is called "You" and the result is read from the seat that acts last.
- **Tabs.** A result's tab is named by its board and seats ("K♠ 7♥ 2♦ LJ v BTN"); the full description is its tooltip. Double-click a tab to rename it. Side by side, there is one New spot button, on the tab strip.
- **Node locks, solving further and exact turn solves show in the menu bar** like any other solve.
- **A shorter line bar.** On a result, each street that is over is folded into a small card with one row a player ("BB check, call / BTN bet 3.8bb"), and the play before the flop is a card too, so a long hand fits a narrow window or two results side by side. Click a folded street to open it out step by step, and the small arrow to fold it again. The street being played is always shown in full.
- **Result pages use the whole window.** The chart column is now exactly as wide as the chart can be tall, so there is no empty space beside it and nothing under it to scroll to at common window sizes; the space saved goes to the decision and detail columns. Three columns from 1240 pixels wide (was 1500), and very wide windows are used in full. "Your hand" sits under the decision it belongs to, and the chart's reading note is behind an "i" next to its title. The title row is gone: "New spot", how accurate the solve is, saving and the notebook sit in the line bar, whose first card already says how the hand reached the flop. The text panels are set tighter, "By type of hand" sits under the decision (click a type to light it in the chart), "Your hand" is one row, and on a tall window the range comparison joins the overview.
- **Two windows of tabs.** Side by side now works like two browser windows: each result has its own strip of tabs above it, marked Left and Right, and the one with the keyboard is marked "keys". Drag a tab along its strip to reorder it, onto the other strip to move it there, or into the right half of a single view to open the second window. A variant of a result (a simpler tree, an added size) opens in the other window when two are open.
- **A smaller line bar.** How accurate the solve is reads "±0.43% · 2s" with "Solve further" under it (the full sentence is the tooltip); Save and Notebook sit one above the other. In a side-by-side window the board is on two rows and Back is an arrow, which leaves the room to the line.
- **Solved heads-up charts: 20 bb replaced, 25 bb added.** Both with an eighth of a big blind ante each. These runs were held to a stricter finish than the first 20 bb chart: what the strategy gives up by its own values, counted over every decision of both players, had to stay under 0.0088 bb a hand for three rounds in a row (20 bb finished at 0.0041, 25 bb at 0.0050). Each chart's bet sizes are read from its own file and listed on the page; 25 bb uses different raise sizes from 20 bb.
- **Charts: close calls can be shown as "either".** Under a chart, "Close calls as either" shows every hand whose two best actions are worth within 0.02 bb of each other split evenly between them, in place of the solver's exact mix, and the hover text names the actions. The count of such hands is always shown. Off by default.
- **Charts: a decision that is never reached is marked.** Where the play that leads to a decision is used in under 1 hand in 2,000 (the big blind facing an open all-in at 25 bb, for instance), the action reads "not used" and the decision behind it carries a "Never reached" note in place of a frequency.
- **Lock sets: several what-ifs on one result.** Every way of fixing play now makes a *lock set*: node locks (every hand, one square, or a group), the habit from the first solve, "One play with every hand" and "Less mixing". Each set is solved on its own and kept on the result. The row above the line shows the normal strategy and every set; clicking a solved set shows it straight away, with no solving. Sets can be renamed, duplicated and deleted in the node-lock panel, which also shows what each holds and what it came to. A result holds up to 8 sets; a set holds any number of locks. Where two locks at one decision cover the same hand, the later one decides. This replaces the single "locked" strategy that each new lock solve or simplification used to overwrite, and the "Lock sets solved so far" table. Two and three players. Two-player solves keep the other sets' solves on disk (up to 6); three-player solves keep them in memory while there is room, and solve a set again when it is picked otherwise. A library file still holds one locked turn at a time.
- **Fixed: heads-up chart ranges at a bigger table.** After following a heads-up preflop line, changing the table to three or more players left the button and big blind with the heads-up line's ranges (a button "call" range of 27% with aces in it, for instance). They now go back to the ranges suggested for their action, unless they were changed by hand.
- **Lock a group of hands.** A node lock can cover "the hands shown": the types picked under "By type of hand" (flush draws, top pair…), the hands that take the action picked in the colour key, or both, down to the exact suits. "Pick squares" under the chart turns the pointer into a brush: click or drag across squares to add them to the group, start on a picked square to take squares out. Picked squares combine with the types and the action. Two and three players.
- **One play with every hand.** On the Simplify tab, "Always check", "Always bet 33%"… solves again with the whole range making that play at the decision on screen and says what it costs. Two and three players; with three, the other two are each solved again against it.
- **Colour-blind-safe colours.** The eye in the menu bar switches the actions to blue, green, yellow, orange and purple, and the suits to colours that stay apart without telling red from green.
- **Smaller things.** An added bet size can be solved in place of the result on screen as well as in a new tab. The "i" marks open their note on a click. The list of every hand can be shown whole and cut back to the first 60 again, and remembers which.
- **No bet below one big blind.** A bet size is a share of the pot, and in a small pot (a limped heads-up pot is about 2 bb) a third of the pot came to less than the one big blind the rules allow. Such a size is now raised to one big blind, in two- and three-player solves from Study a spot, in the command line (`min_bet_bb`, default 1), in lines added to a tree by hand, and on the later streets of a library file saved from now on. Three-player cash spots typed straight into the three-player page have no stakes to go by and are unchanged. Solves saved earlier keep the tree they were made with.
- **Three players: an all-in for less than a full raise.** It no longer sets a smaller raise size for the players after it, and a player who had already matched the betting may call or fold but not raise again, as the rules say. A saved three-player solve whose tree had such a line will ask to be solved again.
- **A rules audit runs with the tests.** Every decision in about 65,000 two-player trees and 1,200 three-player trees is checked against the betting rules: minimum bet, minimum raise, all-in amounts, what may follow an all-in, and which of fold, check and call are offered.
- **Add a size at one decision, after solving.** On a two- or three-player result, under the node lock, "Add a bet size here" gives that one decision an extra size of any amount, a 300% overbet for instance, or a bigger raise when facing a bet, and solves the spot again in a new tab that opens at the same decision, or in the same tab in place of the result on screen. The two tabs sit side by side for comparison, and a node lock in the new tab can make the player always use the new size.
- **Show one action alone.** Click an action in the chart's colour key, say "bet 33%", and the chart keeps only the hands that take it, drawn by how often, with a line saying how many hands that is and what share of the range. The "Every hand" tab then lists just those hands, most often first. Click it again to see everything. Works for two and three players.
- **Heads-up, the play before the flop is part of Study a spot.** With two players the page follows the hand action by action, the way the hand is played: the button's first decision, the big blind's reply, and so on, each with its chart, and clicking an action that reaches a flop carries both players' ranges straight on to the board. Setting the actions and ranges by hand is still one click away, and a cash table starts that way. The separate "Heads-up, limps and raises" tools page is gone.
- **Solved preflop charts, heads-up.** Where a stack has been solved, the line-follower opens the solved chart, not an estimate: every line that reaches a flop solved on 64 flops and fed back into the choices before the flop until the button's play stopped moving. The first is 20 bb with a 0.125 bb ante; more stacks follow as their runs settle. Each chart says how it was made and how far to trust it. For any other stack or ante the page offers a quick estimate and calls it that.
- **A step denser.** The normal view's text and spacing are about a sixteenth smaller throughout, so more fits on a screen. Pro mode still hides the explanations on top of that.
- **Three-player later cards: your own sample.** Beside the three presets, "Your own sample" sets how many turn cards and river cards of each rank the solve deals (1, 2, 3 or every card). Cards of a suit that can make a flush always come.
- **MCP server: clearer errors.** A missing or misnamed argument is answered in the tool's own words ("pushfold needs `stack_bb`; it was given `stack`"), not as a Python error. Checked end to end with the official MCP client library (`checks/mcp_client_check.py`).
- **A little faster.** The app and the headless program use a memory allocator built for many threads. Measured on Windows: 2 to 4% on three-player solves, about 11% on a two-player flop. A thread sweep on an 8-core laptop showed the solver already runs about 7 times faster on 16 threads than on one, so there is little more to gain there.
- **Three-player time estimates corrected.** They were about four times too low on a 16-thread laptop: the cost of a step was set 2.4 times too low and every thread was assumed to add most of a core. Both are measured again against whole solves (2 December).
- **A stale accuracy figure no longer passes as current.** A three-player solve measures its accuracy at widening intervals, because the measurement costs several steps. Between measurements the solving card and the headless log repeated the last figure as if it were new; they now say which step it belongs to.
- **Clearer when the app is working.** A solve in progress now shows as a card of its own with a moving bar, what it is doing in words ("Building the tree", "Within 0.84% of the pot of balanced play; it stops at 0.5%"), the time so far and a Stop button that answers at once. The bar fills by how far the accuracy has come toward its target, not by a step count that was rarely reached. The menu bar shows the same solve on every page with three red lights that come on in turn, like the start of a race. A thin, slow line under the menu shows any other wait on the solver that lasts more than a moment; it stays away while a solve is already shown, and the size estimate on the setup page no longer triggers it. A result that takes time to open its next decision dims until it has, and values still being worked out show a moving mark where "…" was.
- **Presses answer at once.** Every button dips when pressed, shows a ring when reached by keyboard, and shows a "not allowed" pointer when it is off.
- **An engine for the finished-solve sound.** The speaker button in the menu bar steps through a chime, an engine starting up, and silence; each new choice is played once and the choice is remembered. The engine is a big V8 turning over, catching, revving once and settling into a lumpy idle, with its weight kept low so it sounds deep on small speakers too. If a recording is placed in `app/src/assets/sounds` as `engine.ogg`, `.mp3` or `.wav`, the build plays that instead.
- **Average results as bars.** After a node lock, a habit or "less mixing", each player's average result under the two strategies shows as a small pair of bars with the change beside it, in place of two lines of figures.
- **Steadier menu bar.** The running solve now sits at the left at a fixed width, with its place kept when nothing is running, so the page buttons never move. Solving a simpler tree shows there too.
- **Tidying.** Side tabs stay on one row when two results are side by side ("Simplify & notes", "Hand review"); number fields show their whole number; the chart tooltip on "Who has the stronger range" stays inside its panel; the node-lock button stays on one line while it solves.

**New in 0.14.0, a screen that stays put, hand-painted ranges, node locks you can switch on and off, and a guide:**

- **No more scrolling the whole page.** Every page now fits the window. On the result, the hand so far stays at the top, the chart is on the left, the decision in the middle, and everything else sits in tabs on the right (Overview, Range details, Every hand, and the review of a pasted hand). Each part scrolls on its own when it needs to. Study a spot keeps the summary and the Solve button in view while the steps scroll beside it.
- **Paint a range by hand.** In step 3 of Study a spot, click a player's small grid (or the grids in the summary on the right). A large grid opens: click a hand to put it in or take it out, hold the button and drag to paint several, and choose 100, 75, 50 or 25% for hands played part of the time. Undo and Clear are there too. The text box follows along.
- **Node locks can be switched off and brought back.** Each lock in the list has a tick box, a Change link that goes back to its decision with its numbers filled in, and Remove. If the first solve used a habit, the habit has its own tick box, so locks can be solved with or without it. This works with two and with three players. When no lock and no habit is left ticked, the normal solve comes straight back; before, removing the last lock left the locked solve on screen with no way back.
- **Clicking a step in the line goes to that decision.** Clicking a player's step at the top of the result now opens that player's decision, to choose differently. Before, it opened the decision after it. Clicking a card goes back to choosing the card.
- **Solves bigger than the free memory can be started.** If a solve needs more than is free but less than the computer has, a warning explains the cost and a tick box lets it start. Windows makes room by moving other programs to disk, so it can be many times slower; closing other programs helps at once, also while it runs. A solve bigger than the computer's memory is still refused, because starting it would end the program.
- **Pro mode.** The Pro switch at the right of the top bar hides the explanations on every page and packs the panels tighter. It is remembered.
- **A guide in About.** How to set up a first solve, how to read the result, habits and node locks, three players, the preflop tools, pasted hands, the library, memory and speed, and the keyboard.
- **Results open as tabs, and two can sit side by side.** Every solve, with two players or three, opens in its own tab, up to six, and each tab keeps its place in the hand, its locks and its tracked hand. The ◫ button on a tab puts that result beside the one on screen; the result you last clicked takes the keyboard. Results that are not on screen are put aside on disk, so only what you are looking at holds memory; they come back by themselves when you return to them, in a moment for small solves and a few seconds for large ones.
- **Solve further.** A finished or stopped solve can be carried on to a tighter accuracy from where it stopped, with "Solve further" beside the accuracy figure. A continued solve gives exactly the answer a single longer solve would have. It costs disk space of about half the solve's memory while the result is open.
- **Stopping a solve keeps the answer so far.** "Stop early" now opens the result as it stands, with its accuracy shown, instead of throwing the work away. Solve further picks it up again.
- **Three-player results have the same tools.** They open as tabs (marked with a 3), sit side by side with each other or with a two-player result, wait on disk when not on screen, and can be solved further; a three-player solve keeps its working numbers when put aside, so it can still be continued afterwards. The chart has "copy as range text" and the picture, and "less mixing" prices a simpler way of playing against the two others. Listing rarely used sizes is two-player only: a three-player tree is changed by choosing fewer sizes in Study a spot.
- **A queue.** "Queue" beside the Solve button lines the spot up. "Solve the waiting" then solves them one after another and saves each to the library, so a batch can run while you are away.
- **Notebook and table drawing on three-player results.** A three-player result now has the Takeaway box and the Notebook button: the note is written for the point on screen (the spot, the line so far, what the player to act does and what each player averages), and "Write it for this point" rewrites it after moving. The notebook is one list for every tab, two-player or three-player. "Show the table" draws the three seats around a table in place of the three boxes, with chips in, stacks behind, who has folded and who is to act.
- **A hand followed through a three-player result.** "Your hand" on the three-player result: type two cards, or click a square in the chart and pick one of its hands, and every step shows what that exact hand does, how often it wins and what it averages, with the other strategy beside it when there are two. The square is ringed on the chart, the cards sit at the seat on the table drawing, and the roll from 1 to 100 picks one action of a mixed strategy.
- **Fewer sizes for three players.** The three-player result now has "Fewer sizes" too: it lists the bets and raises used under 2, 3, 5 or 10% of the time, counted over every turn and river card in the solve, and solves the spot without them in a new tab. A result solved that way says so, and anything found on it is dropped as well. An exact turn solve inside a simpler flop result leaves the same bets out.
- **Tools pages laid out to fit the window.** Push or fold, limps and raises, and three-handed now have the settings in a column on the left and the charts on the right, so the charts are on screen without scrolling past the settings. Each column scrolls on its own and the page never does. The three-handed tool shows its six charts three to a row. On limps and raises the "estimate, not a solution" note sits beside the result, and the ways to see a flop are a list under the decision. Range against range keeps its three columns, and each now scrolls on its own.
- **Three-player results laid out like two-player ones.** The same three columns: the chart on the left at the same size, the decision in the middle with the bar of the whole range and numbered actions, and a side column with Overview and Range details tabs. The table drawing sits at the top of the side column and is on from the start. The title line gives the spot and its accuracy. The keys work too: a number takes that action, up and down with Enter choose one, left or Backspace goes back a step, Home goes to the start.
- **Smaller things on three-player results.** Under the player's name: how often players take the line on screen. A pasted hand's cards are tracked on the result without typing them. A clicked square is dropped when another player is to act. If a turn card cannot be shown, the picker says why instead of failing.
- **Range against range on a short window.** Under 1000 pixels high, each player's column shows the kinds of hand or the hand-by-hand chart, one at a time, with a switch.
- **Make it simpler to play.** A new panel on the result's Overview. "Fewer sizes" lists the bets and raises the solve uses under 2, 3, 5 or 10% of the time, counted over every turn and river card, and solves the spot without them in a new tab, ready to set beside the original. "Less mixing" fixes your own play so that each hand drops the actions it rarely takes (under 10%, 25%, or down to one action a hand), solves the other player again against that, and shows what the simpler play gives up at worst.
- **Range against range.** A new tab under Tools (the page that was called Preflop): two ranges and a board of three to five cards give each side's chance to win, by kind of hand and hand by hand, with the equity graph. Nothing is solved, so the answer is immediate.
- **Copy a setup as text.** Under the Solve button: ranges, board, pot, stacks and bet sizes as plain text, to paste into another solver or a note.
- **Your own ranges, kept by name.** "Save this range" under any player's range keeps it; it then appears at the top of "Load a range…" for every seat. "Manage saved ranges" lists and deletes them.
- **The page opens the way you left it, and My spots.** Study a spot remembers the whole setup between sessions. "My spots" at the top saves the setup on screen under a name and lists the last eight spots you solved; one click loads any of them.
- **Two-player spots can start on the turn or the river.** Click a fourth or a fifth board card. A turn spot is a small fraction of the size of its flop, so it is also the way to study deep or many-size spots on a small computer. The ranges should be the ones that reach that street.
- **Make it smaller.** When a spot is bigger than the free memory, one button cuts it to one bet size a street.
- **A picture of the chart.** Under the chart, "copy" puts the chart on the clipboard as a picture with its title and colour key, and "save" writes it as a PNG file.
- **Copy a range from the result.** Under the chart: all the hands a player still holds at this decision, or the hands that take any one action, as range text with how often each is played. Paste it into a range box or a note.
- **A signal when a long solve ends.** A short chime, a mark in the window title and a flash of the taskbar button when the window is in the background. The chime can be turned off beside the progress bar.
- **A roll for mixed strategies.** With a tracked hand at its own decision, a number from 1 to 100 picks one action in proportion to the frequencies.
- **Smaller fixes.** The range controls in a three-player spot no longer run into the next player's box. A picked board card is now a tinted square with a clear edge instead of a bright block. Built-in ranges and presets have general names ("Tight open: button", "Loose recreational: big blind calls", "Typical recreational player").


**New in 0.13.21 (headless):** every hand in a result or a query answer now carries what each action is worth to it (`action_ev_bb`) and what each action gives up against the hand's best one (`action_cost_bb`), so a mistake can be priced in big blinds. Two-player solves and library files. The app already shows this when a hand is selected.


**New in 0.13.20, studies across many flops and use by an AI assistant (headless program and Python package; nothing new on screen):**

- `pontiac sweep` solves one two-player flop spot over a list of flops: every different flop (1,755), a number spread over all flops in proportion to how often each comes, or your own list. Each flop is kept as a small library file, and a summary gives one row per flop (who is ahead, how much of each range is far ahead, how often each player bets first) with averages by kind of flop, as JSON and as a spreadsheet file. A stopped sweep carries on where it was.
- `python -m pontiac mcp` offers the solver to an AI assistant such as Claude over the Model Context Protocol: it can build spots, run sweeps in the background, read the tables, look into single flops and hands, and write up a study. Four ready-made study plans come with it. Setup is in the headless guide, section 7.


**New in 0.13.19, node locks on library files:** a library file (the small kind that stores the flop and solves each turn when you pick its card) can now take node locks on the turn and river. Pick a turn card, open "Change how … plays here (node lock)" at any decision on that turn or its rivers, and solve again: that turn and its rivers are solved again with the lock, in about the time the turn took the first time. "With your locks" and "Normal strategy" switch between the two, and the note at the top gives your value when that turn comes, with and without the locks. Limits: the flop is stored, not solved, so it cannot be locked and does not change (to lock the flop, solve the spot yourself in Study a spot); all locks have to sit on the same turn card; the locked turn is not kept when the file is closed.

**Also in 0.13.19:** three-player results can highlight a type of hand, as two-player results do: click rows in "play by type of hand" to show only those hands in the chart, Ctrl-click (or Shift-click) to hide a type.

**Headless:** `pontiac query` marks lines that are taken under 0.5% of the time with `"rare_line": true` and a warning, and leaves out the comparison with the stored solve there, which means nothing on such lines.


**New in 0.13.18, on the Result page:**

- A strip above the actions shows at a glance how the player to act splits the whole range, one coloured segment per action.
- Keyboard movement through the line: press 1 to 9 to take that action, or the up and down arrows and Enter; the left arrow or Backspace goes back one step and Home goes to the start. Keys are ignored while you are typing in a field.

**New in 0.13.17, session statistics:** load a whole session in Study a spot ("Paste a hand history") and open "How each player played in this session". For you and every other player it counts, out of the chances each had: played the hand (VPIP), raised before the flop (PFR), re-raised a raise (3-bet), folded to a re-raise, saw the flop, bet the flop after raising (c-bet), folded to that bet, went to showdown, and bets and raises per call after the flop. It counts every hand in the file, including those that ended before the flop, and reads every site layout the hand loader reads. Winnings are not counted.

**New in 0.13.16:**

- Ranges from other programs: in Study a spot, each player's range has "Bring in a range from another program". Paste the text or choose a text file. Read: lists such as "TT+, AJs+, KQo"; weights as "AKs:0.5" or "AKs:50"; weights as blocks, "[50]AQo,KJs[/50]"; and card-by-card lists such as "AhKh:0.25, AsKs:1, …", which are averaged into hand classes (the app says which hands had different weights by suit). Anything not understood is listed and left out.
- Lock sets side by side: after each "Solve again" with node locks, a table under the locks lists every set solved so far, with your value, the change from the normal solve, and the play at the decision that was on screen. "Use again" brings a set's locks back. Only the newest solve can be browsed; up to eight sets are kept until the next new solve.

**New in 0.13.15:**

- Types of hand: click several types to show them together, and Ctrl-click (or Shift-click) a type to hide it. "Flush draw" shown with "Top pair" hidden leaves the flush draws that are not also top pair.
- Flop report: "Show only" buttons for paired, connected, one suit, two-tone, rainbow and four heights of flop. Picks in the same family widen (two-tone or rainbow), picks across families narrow (ace high and two-tone). The average of the shown flops sits above the average of all.

**New in 0.13.14, highlight a type of hand:** on the Result page, click a row in "play by type of hand" (top pair, flush draw, no pair and so on) and the chart fades every square that holds none of that type, while "Every hand" lists only those hands. Click the row again, or "Show all hands", to go back. The choice stays as you move through the hand, so you can follow one type of hand across streets. Two-player results only for now.

**Fixed in 0.13.13:** two-player tournament spots counted chips in tenths of a big blind, so a pot that is not a whole tenth was rounded before solving (with a 0.125 bb ante, 2.25 bb was solved as 2.3 bb, 2% too much). They now count in hundredths. Spots saved to the library before this version open as they were solved.

**New since 0.13.0, the Classic solver tab is gone:**

- Study a spot now has everything the Classic solver tab had and it did not, under "More control over the tree" (two-player spots):
  - **Lead sizes**: what the first player may bet on the turn or river after calling on the street before.
  - **Change the tree line by line**: walk to any decision, take an action out there or add a bet or raise of an exact amount, and undo any change. The count of decision points shows what a change does to the size of the tree.
  - **Cards the folded players took**: type what up to four folded players fold and the solve counts it. Much slower: a spot that took 20 seconds took 2 minutes with one or two folded players; four was stopped unfinished after 8 minutes.
  - **Rake** for two-player cash games (percent and cap).
- The tab itself is replaced by About (version, licence, credits).
- A solve with hand-made tree changes or folded players' cards cannot be saved as a small library file; "Save whole" works.
- Checked in the browser development build; not yet tried in the Windows app.

**More on the Result page (0.13.10):**

- (0.13.12) Hover over a chart square for a card with that hand's share still in range, how often it takes each action, its value and its chance to win.
- (0.13.12) "What the other player holds here", under the chart: the range of the player who is not deciding, as a second chart that follows the Actions / Value / Chance to win buttons.
- A table drawing above the charts: both seats with what each has behind and has put in, the board, the pot, whose turn it is, and each range's chance to win and value. Your cards are shown when a hand history was loaded. "Hide the table" puts it away and is remembered.
- "Every hand ... can hold", under the charts: each exact hand still in the deciding player's range with how much of it is left, how often it takes each action, what it is worth, its chance to win, and "share kept" (value against chance to win times the pot). Click a column to sort, type to filter (AK, 7h, s), click a row to select its square in the chart.
- Checked in the browser development build; not yet tried in the Windows app.

**Flop solves small enough to share (0.13.9):**

- A whole flop solve is about 1 GB. "Save small, to share" on the Result page keeps the flop only: both players' flop strategy and what every action is worth to every hand. The same 20 bb flop is 44 KB. From the command line and Python: `solve --library spot.plib`, or `pack` on a whole solve saved earlier.
- Opening a small file shows the flop at once. When you pick a turn card, that turn and its rivers are solved on your computer first, from the ranges the flop strategy leaves each player: about 1 second on average and 7 at most on a 2-core machine for the 20 bb example. "Which cards matter" works without solving anything, because the file keeps a line per turn card.
- In the Library, "Get the file" hands a small entry over as one `.plib` file and "Add a library file" takes one in, from another person or from the headless program.
- How close a turn solved this way is to the whole solve's own turn, on the 20 bb example (33 turn spots, weighted by how often they come up): how often each action is taken differed by 1.2 points on average and 7 at worst; the value of each player's range by 0.04% of the pot on average and 0.4% at worst. Two solves of the same turn differ from each other by about as much. On lines the flop solve takes under 1% of the time the gap can be several times larger.
- Not in a small file: node locks and habits (solve the spot yourself to lock it), prize money, and spots with separate turn lead sizes. Checked in the browser development build and from the command line; not yet tried in the Windows app.
- Fixed: on a long line, the step tiles above the result were squeezed and their text ran over "Back one step". They now keep their width and the strip scrolls to the newest step.

**Load a whole session:**

- Paste a whole session of hands into the hand-history box, or use "Open a file", and you get a list of the hands that can be studied: your cards, seat, board, how many players saw the flop, and how much you put in after the flop, biggest first. Click "Study" on a row to load that hand. Hands that ended before the flop, that you folded, or that the solvers do not cover are counted and left out, with the reason.
- Works for every layout the box reads. In a PokerNow log, one hand where you showed your cards is enough to find your seat in all the others.
- Each hand is still solved when you study it; the list is for finding the hands worth the time. A 2,000-hand session is listed in well under a second.

**The solver can pick the bet sizes:**

- Tick "Pick the bet sizes for me" in Study a spot (two-player pots). A rough first solve tries 33, 50, 75, 100 and 150% of the pot on the street the spot starts on and keeps the two sizes each player uses most; the real solve then uses those. The result page says which sizes were kept and which were left out. Sizes on later streets stay as typed.
- From the command line and Python: add `"auto_sizes": true` to a spot (or `{"candidates": [...], "keep": 2}`). The result reports what was offered, how often each size was used, and what was kept.
- Checked on a 20 bb flop on the laptop: with the picked pair, neither player gave up anything measurable against having all five sizes, and the solve was faster and smaller.
- Measured on eight heads-up turn spots: with five sizes offered, the two kept sizes gave up at most 0.3% of the pot against having all five, and under 0.05% on five of the eight. The rough first solve is small, because it uses one size on later streets: on a 20 bb flop it needed half the memory of the normal two-size solve.

**Hand histories from more sites:**

- The hand-history paste box now reads hands as these sites save them, not only the PokerStars layout: GGPoker, Winamax, 888poker, partypoker, Americas Cardroom and the other Winning network sites, Ignition, Bovada and Bodog, iPoker sites (bet365, Betfair and others, whose files are XML), and PokerNow game logs. Paste the hand as it is; the app says which layout it recognised. Everything that worked for PokerStars hands, including the hand review below, works for all of them.
- A PokerNow log does not say which player you are. If the hand reached a showdown your seat is found from the cards you showed; otherwise pick your seat yourself.
- Checked against real sample hands for 888poker, partypoker, Winamax, the Winning network, iPoker, Ignition and PokerStars. The GGPoker and PokerNow layouts were written from their published descriptions and have not yet been tried on a file saved by those sites; if one does not load, please send it.

**Hand review:**

- Paste a hand history for a two-player pot and the result page now reviews it: each of your decisions after the flop, what the solve does with your exact hand, what each action is worth, and how much the action you took gave up. "Show" opens the result at that decision. Bets in sizes the solve does not have are matched to the closest size and marked.

**Three-player spots:**

- Three-player solves can be saved and opened again without solving: in the app's Library, and from the command line and Python (`solve --save`, then `query`).
- Prize money (ICM) for three-player tournament pots is in the app: tick "Play for prize money, not chips" in Study a spot.
- Node locks by hand on the three-player result: fix what a player does at a decision, for every hand or one chart square, and solve again to see how the other two adjust. It reuses the solve on screen, including one opened from the Library.

**Speed:**

- Three-player spots played for tournament prize money solve about four times faster, with the same answers. A prize-money solve now costs under twice a chips solve instead of seven times.
- Three-player solves get closer to the answer in the same number of steps (the average strategy now leans harder on recent steps), and the accuracy check, which costs several steps' worth of time, is run only when it is likely to matter.
- A time limit or Cancel now stops a three-player solve within a moment, even in the middle of a long step; everything learned up to then is kept.

The first public release with ready-made downloads. Free and open source (AGPL-3.0-or-later).

## Which file do I want?

| You have | Desktop app | Command-line program only |
|---|---|---|
| Windows 10 or 11 | the `.msi` or the `-setup.exe` installer | `pontiac-windows-x64.exe` |
| Mac (Apple or Intel chip) | the `.dmg` | `pontiac-macos-universal` |
| Linux | the `.AppImage` (or the `.deb` on Debian and Ubuntu) | `pontiac-linux-x64` |

- **Windows** may say the publisher is unknown: choose "More info", then "Run anyway".
- **macOS**: the app is not signed with an Apple developer certificate. The first time, right-click the app and choose Open, or allow it under System Settings, Privacy & Security.
- **Linux**: `chmod +x` the AppImage, then run it.

`SHA256SUMS.txt` lists a checksum for every file.

## What it does

- Heads-up postflop solving from the flop, turn or river, with node locks and opponent habits.
- Three-player postflop solving with different stacks, side pots and rake.
- Tournament prize money (ICM): all-in-or-fold ranges heads-up and three-handed, and postflop spots.
- Study tools: hand charts, equity graphs, flop reports, blockers, a library of saved solves, hand-history import.
- A headless interface for scripts: JSON in, JSON out, from the command line or Python (`docs/HEADLESS.md`).

## How it has been checked

- Against GTO Wizard on a heads-up flop spot: range EVs agree to the third decimal, responses to a bet within one or two points, with and without a node lock, and with prize money. Three-handed all-in-or-fold with prize money agrees within about one point on all six decisions.
- Three players after the flop has internal checks only: a full count of showdowns, and agreement between the project's two engines when one player has folded.
- Every command-line build in this release passed the built-in self-test on its own operating system before it was published. **The macOS and Linux desktop apps were built automatically and have not yet been opened by a person**: please report what you find.

## Known limits

- Preflop: all-in or fold is solved exactly. Limps and small raises are an estimate, not a solution.
- Three-player solves cannot be saved and reopened; three-player flop spots use a sample of later cards.
- Three-player solves on Apple-chip Macs run without the fast showdown code written for Intel and AMD chips, so they are slower there.

Problems and suggestions: https://github.com/nyarkocaster/pontiac-solver/issues
