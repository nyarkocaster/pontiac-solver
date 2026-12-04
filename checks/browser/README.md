# Browser and backend walk-throughs

Scripts used while building 0.14.0 to check the app end to end. They are not part of the test
suite (`tests/`), because they need a browser and take minutes.

## Running them

1. Build and start the development server, which serves the app's commands over HTTP on port 8765:
   `cd checks && cargo build --release --bin devserver && PONTIAC_LIBRARY=/tmp/pontiac-lib target/release/devserver`
2. Start the front end: `cd app && npx vite --port 5173`
3. Run a script with Python and Playwright (`pip install playwright`), using an installed Chrome
   (the scripts expect `/usr/bin/google-chrome`).

Do not edit files under `app/src` while a script runs: the page reloads and the run is lost.
Set `PONTIAC_FAKE_FREE_MB` before starting the server to pretend a given amount of memory is free.

| Script | What it walks through |
|---|---|
| `ui15.py W H` | Setup screen, painting a range, a flop solve, step click, node locks on and off, tabs on the result, pro mode, About, Library, Tools; reports whether any page scrolls |
| `ui16.py [slow]` | Three-player river solve and lock switch; with `slow`, the low-memory warning |
| `ui17.py` | Three-player habit switch with and without locks |
| `ui18.py` | Saved ranges, remembered setup, turn start, copy a range, the roll |
| `ui19.py` | Result tabs, putting aside on disk, side by side, solve further |
| `ui20.py` | The queue |
| `ui21.py` | Picture of the chart |
| `ui22.py` | Fewer sizes and less mixing |
| `ui23.py` | Three-player tabs, side by side, solve further, less mixing |
| `ui24.py` | Three-player table drawing, takeaway and the notebook shared with two-player results |
| `ui25.py` | Three-player "Your hand": a hand followed through the line, the roll, tracking from a square, the cards on the table |
| `ui26.py` | Three-player "Fewer sizes": the rarely used bets, the simpler tree in a new tab, a second pass on it |
| `ui27.py [all]` | Tools page at four window sizes: how far each column scrolls, chart squares below the window, anything off the right edge |
| `ui28.py [late]` | Three-player result, less common paths: a habit, tournament amounts, a cash flop start (about 18 minutes on two cores), a simpler result saved and reopened, light colours and Pro mode, the short-window switch on Range against range |
| `ui29.py` | Three-player flop start with tournament stacks: a turn card from the sample, one outside it solved exactly, the result hidden behind another tab and brought back |
| `ui30.py` | A pasted three-player hand: its cards are tracked on the result |
| `ui31.py` | The finished-solve sound: the menu-bar button steps through chime, engine and nothing, the choice is remembered, and each sound is rendered off-line with its loudness printed |
| `ui32.py` | Hand review on a three-player result: a pasted three-way hand priced decision by decision, then on through an exact turn solve (about 5 minutes on two cores) |
| `ui33.py` | The leak finder: a file of many hands opened, read as one player's, the biggest reviewed one after another and the report read. Arguments: the file, the player, how many, the size limit in MB. Needs a hand file of your own; none ships with the repository |
| `ui34.py` | How the app feels: every wait on the backend is timed and checked for a visible sign that the app is working (status line, the bar under the menu, a progress bar); prints each kind of call with its longest wait. A wait over 0.4 s with no sign counts as a fault. About two minutes |
| `ui35.py` | Nothing limited to a short list: typed three-player bet sizes and accuracy, any number of flops in the flop report, any opening size and re-raise in the preflop tool, a spot with no seat marked as the player's own. About five minutes |
| `ui36.py` | Small things that must not slip: the menu bar's page buttons stay put when a solve starts and as its clock grows (three window widths), side tabs on one row side by side, number fields unclipped, the chart tooltip inside its panel, the paired-bar chart after a node lock, and where the engine sound's energy sits. About three minutes |
| `ui38.py` | Before the flop inside Study a spot, heads-up: the solved chart is followed action by action, an action that reaches a flop fills both ranges and moves to the board, by-hand entry is one click away, a stack with no chart offers the estimate, three seats are unchanged, the old tools tab is gone. About three minutes |
| `ui39.py` | One action shown alone: clicking an action in the chart's colour key fades the hands that never take it, says how much of the range it is, and narrows the "Every hand" table to those hands sorted by it; clicking again or moving on shows everything. `ui30.py` tries the same on a three-player result. About a minute |
| `ui40.py` | One more size at a decision: a 200% overbet is added at the first decision and solved in a new tab that opens at the same decision; the same after a check, and a raise facing a bet; a raise that is too small or all-in is refused with the reason. About two minutes |
| `ui41.py` | Minimum bet: in a limped heads-up pot of 2.25 bb with a 33% size, the first decision offers 1.0 bb and nothing smaller; a raised pot keeps its 33%. About two minutes |
| `ui42.py` | Two windows of tabs (drag to reorder, drag into the right half, drag between strips, back to one), the compact line bar, an info mark, a lock on the hands shown, an added size solved in place, one play with every hand priced, the hand list whole and cut back, colour-blind-safe colours. About five minutes |
| `cont.py` | Backend only: a continued solve against one solved straight through |
| `simp.py` | Backend only: rare lines, the simpler tree, the cost of rounding |
