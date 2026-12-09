# Pontiac Solver: headless interface

For running the solver with nobody at the keyboard: a JSON spot file goes in, a JSON result comes out. It is meant for scripts, study pipelines and AI assistants that need solver answers without a screen.

## 1. Access

- **Environment:** Linux x86-64 with Python 3.9+ and glibc 2.34 or newer (Ubuntu 22.04 and later). No GPU. Nothing is downloaded when it runs.
- **Install** (no clone needed):

  ```
  pip install "git+https://github.com/nyarkocaster/pontiac-solver"
  python -m pontiac selftest          # about ten seconds; add --full for three players and prize money
  ```

  `selftest` solves a river spot and compares it with a stored answer, saves and queries it, and checks push/fold and prize-money values. It prints JSON with `"ok": true` when the solver is working on this machine. From Python: `pontiac.selftest()`.
- **What gets installed:** a small Python package, `pontiac`, with a prebuilt solver program for Linux x86-64 (3 MB, no dependencies beyond glibc), the sample spots (`pontiac.examples()`, `pontiac.example("hu_sng_flop_20bb")` returns one as a dict to edit) and this guide (`pontiac.guide()`). On Windows or a Mac, download the command-line program for your machine from the project's Releases page and set the environment variable `PONTIAC_BIN` to its path; with Rust installed and a clone of the repository, the package builds it instead.
- **Working on the code:** clone the repository, then `pip install -e ".[test]" && pytest` (30 tests, about two minutes).
- **Where the code lives:** `github.com/nyarkocaster/pontiac-solver` (public). Saved solves (`*.pontiac`) are large and are git-ignored.
- **How far to trust it** (details in the project notes for 2026-11-20): on a heads-up flop spot, range EVs matched GTO Wizard to the third decimal and responses to a bet within one or two points, with and without a node lock and with prize money; three-handed all-in-or-fold with prize money matched within about one point on all six decisions. Three players after the flop has only internal checks (a full count of showdowns, and agreement between the two engines when one player has folded). Preflop beyond all-in-or-fold is an estimate, not a solution.

## 2. Headless interface

### Python

```python
import pontiac

result = pontiac.solve("examples/hu_sng_flop_20bb.json", save="q8h3.pontiac")   # dict
node   = pontiac.query("q8h3.pontiac", "flop/BB_check/SB_bet0.33", hand="AhKd")  # no re-solve
size   = pontiac.estimate(spot_dict)   # memory needed, without solving
pontiac.version()
```

`solve` and `estimate` take a dict or a file path. Problems raise `pontiac.SolverError` with a message that says what to change. `solve(..., timeout=seconds)` stops waiting after that long (prefer `max_seconds` in the spot, which keeps the result so far); `progress=True` lets the solver's progress lines through to stderr.

A typical call:

```python
spot = pontiac.example("hu_sng_flop_20bb")          # 18 bb behind, 4 bb pot, both ranges, two sizes per street
spot["board"] = "Ts7s2d"
spot["max_seconds"] = 300                            # keep what it has after five minutes
r = pontiac.solve(spot, save="t72.pontiac")
r["exploitability_pct"], r["stopped_because"], r["ev_bb"]
r["nodes"]["flop/BB_check"]["actions"]               # what the small blind does when checked to
pontiac.query("t72.pontiac", "flop/BB_check/SB_bet0.33/BB_call/turn=Ah", hand="QsJs")
```

### Command line

```
pontiac solve spot.json [-o result.json] [--save solved.pontiac] [--library spot.plib]
pontiac query solved.pontiac --node <path> [--hand AhKd | --hand AKs] [--detail class|combo] [--normal]
pontiac query spot.plib --node <path> [--accuracy 0.1] [--max-seconds 60] [--save-turn turn.pontiac]
pontiac pack solved.pontiac -o spot.plib
pontiac sweep spot.json --flops 50 --out-dir folder [--seed 1] [--fresh] [--rows] [--list]
pontiac info spot.plib
pontiac estimate spot.json
pontiac pushfold --stack 10 [--sb 0.5] [--ante 0]
pontiac pushfold --stacks 12,8,15 [--payouts 50,30,20]
pontiac icm --stacks 5000,3000,2000 --payouts 50,30,20
pontiac version
```

(`python -m pontiac ...` is the same thing.) Results go to stdout as JSON; progress goes to stderr. On an error, stdout is `{"ok": false, "error": "..."}` and the exit code is non-zero.

### Spot file

```json
{
  "players": ["SB", "BB"],
  "effective_stack_bb": 18,
  "pot_bb": 4,
  "board": "Qh8c3h",
  "ranges": {"SB": "22+,A2s+,K5s+,QJo:0.5", "BB": "..."},
  "bet_tree": {
    "flop":  {"bet": [0.33, 0.75], "raise": [2.5]},
    "turn":  {"bet": [0.5, 1.0],  "raise": [2.5]},
    "river": {"bet": [0.5, 1.0],  "raise": [2.5]},
    "allin_threshold": 0.67
  },
  "rake": 0,
  "target_exploitability_pct": 0.5,
  "max_seconds": 600,
  "node_locks": [],
  "habits": []
}
```

| Field | Meaning |
|---|---|
| `players` | Two names. The names are used everywhere else in the file and in the result. |
| `oop` | Optional: who acts first after the flop. Default: worked out from the seat names (heads-up, `BB` acts first and `SB` last; otherwise earlier seat first). With non-seat names, the first listed. |
| `effective_stack_bb` | **Stack behind at the start of the spot**, not the stack at the start of the hand. 20 bb deep after a min-raise and call is `pot_bb: 4`, `effective_stack_bb: 18`. |
| `pot_bb` | Pot at the start of the spot. |
| `board` | 3 cards (flop, turn and river are solved), 4 (turn and river) or 5 (river only). |
| `ranges` | Per player. `AA`, `TT+`, `99-66`, `AKs`, `A5s+`, `KJo`, exact hands `AhKd`, and weights `QQ:0.5`. |
| `bet_tree` | Per street: `bet` as shares of the pot, `raise` as multiples of the bet being raised (strings such as `"60%"` or `"a"` for all-in pass straight to the engine). Optional `donk` on turn and river (the ordinary bet sizes are used when it is left out). Also optional in `bet_tree`: `force_allin_threshold` (default 0.15: a bet becomes all-in when calling it would leave less than this share of the pot behind) and `merging_threshold` (default 0.1: sizes within 10% of each other are merged). `allin_threshold`: all-in is added when a bet would leave less than this share of the pot behind (default 0.67). For different trees per player, nest them: `{"SB": {"flop": ...}, "BB": {"flop": ...}}`. A street with no sizes is check/call only. |
| `auto_sizes` | Optional, two-player spots. `true`, or `{"candidates": [0.25, 0.33, 0.5, 0.75, 1.0, 1.5], "keep": 2, "rough_exploitability_pct": 0.5}`. A rough first solve offers every candidate as a bet size on the street the spot starts on (with one size on later streets, so it stays small) and keeps the `keep` sizes each player uses most the first time they can bet; a size carrying under a twentieth of that player's betting is dropped even if it ranks. The real solve then uses the kept sizes on that street and the listed sizes on later streets. The result gains an `auto_sizes` section (`offered`, `use`, `chosen`, `rough_solve`), and `spot` in the result holds the bet tree that was actually solved, per player. The rough solve may use up to 40% of `max_seconds`. Not available together with `node_locks` (a lock's path names sizes): solve once, read `chosen`, then list those sizes and lock. |
| `rake` | `0`, or `{"rate": 0.05, "cap_bb": 3}`. |
| `min_bet_bb` | Optional. The smallest opening bet the rules allow, in big blinds (default 1). A size that works out smaller, such as a third of a 2 bb limped pot, is raised to it; all-in for less is always allowed. `0` switches the rule off (results made before 0.15.0 had none). Two and three players. |
| `target_exploitability_pct` | Stop when the solution is this close, as a percent of the starting pot (default 0.5). |
| `max_seconds` | Time limit (default 600). The result reached so far is kept and `stopped_because` says `max_seconds`. With locks that need two solves, the limit covers both. |
| `max_iterations`, `threads`, `max_memory_mb`, `compress` | Optional limits. `compress` forces 16-bit storage on or off; by default it switches on above 1.5 GB and halves memory. |
| `report_nodes` | Extra node paths to include in the result, e.g. a specific turn and river. |
| `detail` | `"combo"` (default) or `"class"` to leave exact hands out of the result. |
| `max_report_nodes` | Cap on first-street nodes in the result (default 60). |

### Result

Top level:

| Field | Meaning |
|---|---|
| `version` | Solver build string. Also stored in saved solves and returned by `query`. |
| `exploitability_pct` | Accuracy actually reached, percent of the starting pot, **within any locks**. |
| `exploitability_ignoring_locks_pct` | How exploitable the result is if the locked player were free. Equal to the above with no locks; large by design when a lock models a mistake. |
| `iterations`, `runtime_seconds`, `total_seconds`, `stopped_because` | `target_reached`, `max_seconds` or `max_iterations`. |
| `ev_bb` | Per player, at the start of the spot. EVs count the starting pot, so with no rake they add up to `pot_bb`. |
| `memory_mb`, `compressed`, `threads` | What the solve used. |
| `locked_decisions` | How many decisions were fixed. |
| `normal` | Present when a normal (unlocked) solve ran first: same summary fields plus its own `nodes`, for before/after comparison. |
| `nodes` | Map from node path to node report: every decision on the starting street, plus `report_nodes`. |
| `spot` | The input, echoed. |

Node report (when play reaches the point less than 0.5% of the time, it also carries `"rare_line": true` and a `warning`, and a library file's `turn_solve` leaves out the comparison with the stored figures; nothing at such a point is reliable in any solver):

```json
{
  "path": "flop/BB_check", "kind": "decision", "street": "flop", "board": "3h8cQh",
  "player": "SB", "pot_bb": 4.0, "locked": false, "reached": true, "line_frequency": 0.9043,
  "actions": [{"name": "check", "amount_bb": 0.0, "frequency": 0.476, "path": "flop/BB_check/SB_check"},
              {"name": "bet0.33", "amount_bb": 1.32, "frequency": 0.4336, "path": "flop/BB_check/SB_bet0.33"}],
  "range_ev_bb": 2.41, "range_equity": 0.55, "range_combos": 912.0,
  "by_class": {"AKs": {"combos": 3.0, "freqs": {"check": 0.2, "bet0.33": 0.8}, "ev_bb": 3.1, "equity": 0.63}},
  "by_combo": {"AhKh": {"weight": 1.0, "freqs": {"check": 0.1, "bet0.33": 0.9}, "ev_bb": 3.4, "equity": 0.66}}
}
```

- `line_frequency`: how often play reaches this node (product of the range-wide frequency of each action on the way).
- `reached: false`: the opponent never takes this line in this solve. Frequencies are then averaged over the player's own range, and should be read as rough.
- `weight` (by combo) and `combos` (by class): how much of the hand is still in range here.
- `kind: "deal"` nodes list `next_paths`, one per card that can come. `kind: "terminal"` means the hand is over.

### What each action is worth to a hand

Every hand class in `by_class`, and every exact hand in `by_combo`, carries two more tables beside `freqs` (two-player solves, whole or library files):

- `action_ev_bb`: the hand's value if it takes that action now and both players follow the solve afterwards.
- `action_cost_bb`: how much that action gives up against the hand's best action. The best action is 0.

```python
q = pontiac.query("spot.pontiac", "river/BB_check/SB_bet0.5", hand="Q9s")
q["by_class"]["Q9s"]["action_cost_bb"]     # {"allin": 0.0, "call": 0.068, "fold": 2.871}
```

So folding Q9s there costs 2.87 bb, where the frequencies only say the solver never folds it. How to read small numbers: actions a hand mixes between are worth the same in a finished solve, so the gap between two mixed actions (0.07 bb above) is the solve's own inaccuracy, and any cost of that size or smaller means "no real difference". A cost is against this opponent strategy; against a player who does not play like the solve it can be larger or smaller, which is what node locks are for. Values of actions on lines the solve reaches under 1% of the time are rough. Three-player results do not carry these tables yet.

### Node paths

```
flop/BB_check/SB_bet0.33/BB_call/turn=7h/BB_check/SB_bet0.5/BB_call/river=2c
```

- Segments are separated by `/`. The street words (`flop`, `turn`, `river`) are optional markers.
- An action is `<player>_<action>`; the player prefix is optional but is checked when given.
- Actions: `check`, `call`, `fold`, `allin` (also `jam`), `bet<share of pot>`, `raise<multiple of the bet being raised>`. A size in big blinds also works: `bet1.3bb`.
- A bet or raise matches the closest available size and must be within 25% of it; otherwise the error lists the choices. An all-in counts as a size, so `bet1` finds the all-in when a pot-size bet was merged into it.
- A dealt card is `turn=7h` or `river=2c`.
- Every node report gives the exact path of each action, so paths can be followed without guessing sizes.

### Query without re-solving

`pontiac.query(saved, node, hand=None, detail="class")` loads a saved solve and reports one node. `hand` narrows it to one exact hand (`"AhKd"`, either card order) or one class (`"AKs"`). A query takes a few seconds, nearly all of it loading the file. Saved solves are big: the 20 bb flop example is about 1 GB on disk.

Three-player solves save and query the same way. When the spot had a lock or habit the file holds both solves: `query` reports the locked one, and `pontiac.query(..., normal=True)` (command line: `--normal`) reports the normal one. The answer carries `"solve": "locked" | "normal" | "only"`. A reopened solve gives exactly the figures of the original. The file keeps the finished strategies only, so it is smaller than the solve's memory (a three-way turn spot with one size is under 1 MB; a wide flop solve is hundreds of MB).

### Library files: a flop solve small enough to share

```python
r = pontiac.solve(spot, library="q8h3.plib")            # or pontiac.pack("q8h3.pontiac", "q8h3.plib") from a whole solve
pontiac.query("q8h3.plib", "flop/BB_check")             # answered from the file, 0.15 s
t = pontiac.query("q8h3.plib", "flop/BB_check/SB_bet0.33/BB_call/turn=7d/BB_check")   # solves the 7d turn first
t["turn_solve"]                                          # seconds, exploitability_pct, ev_bb, whole_solve_ev_bb ...
pontiac.info("q8h3.plib")                                # the spot and bet tree, without unpacking
```

A library file holds the flop only: both players' strategy at every flop decision and what each action is worth to each hand. The 20 bb flop example is 44 KB as a library file against 1 GB whole. Flop nodes read as from the whole solve (range frequencies within 0.001, hand values within 0.001 bb on average).

A path that goes past a turn card solves that turn, with its rivers, from the ranges the stored flop strategy leaves each player. On the example that takes about 1 second on average and 7 at most on 2 cores, at the default accuracy of 0.1% of the pot. The answer gains `turn_solve`, which sets the new solve beside what the whole solve said about the same card (`whole_solve_ev_bb`, `whole_solve_first_bet_frequency`), so a turn that came out differently can be spotted. A node where the turn card is dealt lists `cards`: per card, both ranges' value and chance to win and how often the first player bets, as the whole solve had them, with nothing solved.

Each `query` is a separate program run, so each turn question solves that turn again. To ask several questions about one turn, pass `save_turn="turn.pontiac"` (command line `--save-turn`) once and query that file: it is an ordinary saved solve that starts on the turn, with paths beginning `turn/...`.

How close a re-solved turn is to the whole solve's own turn: on the example, 33 turn spots weighted by how often they come up, range frequencies differed by 1.2 points on average (7 at worst) and each hand's strategy by 3.9 points; range value by 0.04% of the pot (0.4% at worst). Two solves of the same turn to different accuracy differ from each other by about as much, so this is the ordinary noise between two solves, not something lost in the file. On lines the flop solve takes under 1% of the time the gap can be several times larger: a whole solve spends little effort there.

Limits: two players, a spot that starts on the flop, a normal solve (no `node_locks`, `habits` or `icm`), no separate turn lead sizes (`donk` on the turn). The layout is in [LIBRARY_FILES.md](LIBRARY_FILES.md).

## 3. Node locking

```json
"node_locks": [
  {"node": "flop/BB_check/SB_bet0.33", "player": "BB",
   "lock": {"hands": "A2s-A5s,76s,65s", "action_freqs": {"raise": 0.0}}}
]
```

- `node`: path of the decision. `player` is optional and checked.
- `hands`: range text for the hands the lock covers. Leave it out to lock the whole range. **Hands outside it stay free and are re-solved.**
- `action_freqs`: frequencies by action name. Besides exact names (`bet0.33`), `bet`, `raise`, `jam` and `aggressive` cover every action of that kind, sharing the frequency equally.
- **Every action listed** (adding up to 1): a plain lock, one solve.
- **Some actions left out**: the listed ones are fixed, and each hand's leftover frequency is split between the unlisted actions in the proportions of the normal solve. This needs a normal solve first, so the run does two solves and the result includes `normal`. Example: `{"raise": 0.0}` means "never raises here, otherwise plays as it normally would".

Limit worth knowing: a hand is either locked or free. The engine cannot fix one action's frequency for a hand and re-optimise that same hand's other actions; the proportional split above is the stand-in.

Examples:

- *Never bluffs with air on the turn:* lock the turn betting node with `hands` set to the air hands and `{"check": 1.0}`, or use the habit below, which finds the weak hands itself.
- *3-bet jams 40% at 20 bb:* that is a preflop frequency, and this solver starts on the flop. Model it in the ranges you pass in.

### Habits (player profiles)

Tendencies applied across the whole tree, as in the app:

```json
"habits": [{"player": "BB", "effect": "fold_less", "strength": 0.6, "street": "all"}]
```

| Effect | Meaning |
|---|---|
| `fold_less` | Calls too much: that share of folds become calls. |
| `fold_more` | Folds too much: that share of calls and raises become folds. |
| `raise_less` | Too passive facing bets: raises become calls. |
| `bet_less` | Too passive when checked to: bets become checks. |
| `bet_more` | Bets too often when checked to. |
| `bluff_less` | Weak hands (under 45% equity) stop betting. |

`street` is `flop`, `turn`, `river` or `all`. `strength` is 0 to 1. Habits run a normal solve first, then fix the habit player to "normal play plus the habit" everywhere and re-solve the other player. Set `"freeze_rest": false` to fix only the decisions the habit touches. Habits and `node_locks` can be combined; an explicit lock wins where both apply.

## 4. Scope

- **Preflop: all-in or fold is solved; the rest is an estimate.** The solver starts on the flop, turn or river, so supply preflop ranges. Heads-up and three-handed push/fold ranges come from `pontiac.pushfold` and `pontiac.pushfold3` (section 6) and are exact. `pontiac.preflop` (limps and small raises, next section) gives a rough starting point only: do not present its charts as solved, and check exact hands against a published chart.
- **Depth: yes.** A full flop-through-river tree at 15 to 30 bb is supported heads-up, with every turn and river card solved exactly.
- **Performance**, measured on a 2-core cloud container (8 GB RAM), the example spot `examples/hu_sng_flop_20bb.json`: 18 bb behind, 4 bb pot, wide ranges (SB opens about 80% of hands), raises at 2.5x, all-in available.

  | Bet sizes | Memory | Time to under 0.5% of the pot |
  |---|---|---|
  | Two per street | 2.1 GB (16-bit storage; 4.1 GB without) | 6.1 minutes, 130 iterations |
  | One per street | 0.8 GB (16-bit storage; 1.6 GB without) | 1.5 minutes, 80 iterations |

  Three sizes per street was not measured; expect more than double the two-size figures. A lock that needs a normal solve first doubles the time. Turn and river spots take seconds. Use `pontiac.estimate` to check memory before solving.

  Accuracy does not always fall smoothly: a two-size flop solve can sit near 0.5% for several minutes and briefly rise before settling. For study answers 0.5% is enough (range EVs are already right to about 0.01 bb); set `max_seconds` rather than chasing 0.3%. A long solve started in the background of a chat can be stopped when the reply ends, so run it and wait for it within one turn.
- **Three players: yes**, with the same `solve` call (section 5). `save` and `query` work as for two players, so later streets can be read without solving again.

## Heads-up preflop with limps and raises

```
pontiac preflop --stack 20 [--open 2,2.5] [--no-limp] [--reraise 3] [--ante 0] [--sb 0.5] [--iterations 3000]
```
```python
r = pontiac.preflop(20, open_sizes=[2.0], limp=True)
root = r["nodes"][0]                      # the button's first decision
dict(zip(root["actions"], root["freqs"]))  # {'Fold': .., 'Limp': .., 'Raise to 2': .., 'All-in': ..}
r["lines"][0]                              # most common way to a flop, with both ranges
```

The small blind is the button. It may fold, limp, open to any of `open_sizes`, or move all-in; the big blind may check, call, re-raise (`reraise` times the raise it faces, or that many big blinds over a limp) or move all-in; after one re-raise the only raise left is all-in. A sized raise of 40% of the stack or more is dropped in favour of all-in.

| Field | Meaning |
|---|---|
| `nodes[]` | Every decision. `path` (`"SB raise 2 > BB raise 6"`), `player`, `situation`, `actions`, `amounts_bb`, `freqs` (over the range that gets there), `reach` (how often the hand gets there), `strategy[action][class]`, `range[class]`, `next[action]` (id of the next decision, or -1). |
| `lines[]` | Each way the hand reaches a flop: `path`, `freq`, `pot_bb`, `behind_bb`, `button_range`, `big_blind_range` (weighted range text the `solve` command accepts), `button_share` (the model's pot share for the button). |
| `ev_button_bb`, `ev_big_blind_bb`, `max_gain_bb` | Average result per hand, and the most either player could gain by changing strategy inside the model. |
| `model`, `model_note` | The flop estimate in use. |

**Accurate mode (experimental; known to be wrong hand by hand).** Each hand is valued on a small sample of flops, and hands that connect with the sample more often than they would with a random flop come out too strong (with the built-in 16 flops, 72o pairs on 56% of them against 32% in real life). Treat its output as a research tool, not a chart. `pontiac preflop --stack 20 --accurate [--flops 8] [--passes 4] [--min-line 0.02] [--flop-accuracy 1.0] [--log progress.txt] [--save result.json] [--resume]` replaces the estimate with real flop solves. After each preflop solve, every line that reaches a flop in at least `--min-line` of hands is solved on the first `--flops` flops of a fixed spread (one bet size per street, to `--flop-accuracy` percent of the pot); each hand's solved value is turned into match-up payoffs (equity plus a fitted offset per hand, so payoffs still respond when ranges move), averaged with the previous round, and the preflop is solved again. `--save` rewrites that file with the answer so far after every round (with `rounds_done` and `rounds_planned`), so a run that stops loses one round at most. With `--save`, the run also keeps its working state in `result.json.resume`; start the same command again with `--resume` added and it carries on from the last finished round and ends at the same answer an unbroken run would (it starts from round 1 if there is nothing saved, and refuses if the settings differ). `--passes` may be raised on a resumed run to add rounds. `--flops` goes up to 16; 16 gives noticeably different raise and all-in frequencies from 8, so prefer it for results you will rely on. The result gains `accurate` (one entry per round: the button's first-decision frequencies, and per line the button's pot share going in and what the flops gave) and `lines[].solved`. Expect hours: at 20 bb on a 16-thread laptop a limped-pot flop takes about 95 s, so one round of three lines on 8 flops is roughly half an hour.

**What is exact and what is not.** Pots where all the chips go in before the flop use the exact all-in table. Pots that see a flop are estimated, not solved: each pair of hands splits the pot by all-in equity, shifted toward the button (position), the last raiser, and suited or connected hands, and the shift grows with the chips left behind (`half_spr` is the stack-to-pot ratio where half of it applies). `--model position,initiative,playability,half_spr` overrides the four numbers. To check a line, pass its two ranges, `pot_bb` and `behind_bb` (as `effective_stack_bb`) to `solve` on a few flops and compare the button's `ev_bb / pot_bb` with `button_share`.

## 5. Three players

Give three names in `players` and the same `solve` / `estimate` calls use the three-player engine. Example: `examples/three_way_river.json`.

```json
{
  "players": ["BB", "CO", "BTN"],
  "stacks_bb": {"BB": 40, "CO": 100, "BTN": 65},
  "pot_bb": 15,
  "board": "Kh9s6d4c2s",
  "ranges": {"BB": "...", "CO": "...", "BTN": "..."},
  "bet_tree": {"river": {"bet": [0.33, 0.75], "raise": [2.5]}, "max_raises": 3, "allin_spr": 1.0},
  "rake": {"rate": 0.05, "cap_bb": 1.5},
  "target_exploitability_pct": 0.2,
  "max_seconds": 120
}
```

What differs from two players:

- **Acting order** follows the seat names (SB, BB, UTG ... CO, BTN). For other names, add `"order": ["first", "second", "third"]`. The result repeats it as `acting_order`.
- **Stacks:** `stacks_bb` per player, or one `effective_stack_bb` for everyone. Unequal stacks create side pots: a short stack that is all-in plays for the main pot only.
- **Rake:** `{"rate": 0.05, "cap_bb": 1.5}`; taken from pots that see a call. Leave it out for tournaments.
- **Bet tree:** per street `bet` (shares of the pot) and `raise` (a number is a multiple of the bet being raised; a text like `"60%"` is a share of the pot). `max_raises` (default 3) caps raises per street; a bet becomes all-in when what is left behind is at most `allin_spr` times the pot (default 1.0).
- **Later cards:** flop and turn spots can deal a balanced sample of later cards to save time and memory: `"later_cards": "sample"` (default on the flop), `"larger"`, `"all_turns"`, or `"exact"` (default on the turn; every card).
- **Accuracy:** `exploitability_pct` is the most any one player could gain by changing only their own strategy, as a percent of the starting pot; `gain_pct_by_player` lists all three. With three players there can be more than one sound solution, so treat exact frequencies as a guide.
- **A player who already folded:** `"folded": ["BTN"]` starts the spot with that player out and their chips in the pot. Their range still matters as dead cards; give every hand if you do not know what they folded.
- **Node locks and habits** work as in section 3; paths name the player at every step (`river/BB_check/CO_bet0.33/BTN_fold`).
- **Result:** `ev_bb` (three values, adding up to the pot less rake), and `nodes` for the first street, each with `actions`, `by_class`, `by_combo`, `stacks_bb` and who is still `in_hand`.

Measured on the same 2-core container: the river example solves in about 1 second; the same spot started on the turn with one bet size and every river card takes about 35 seconds and 60 MB. Flop spots take minutes to hours depending on bet sizes and the card sample; check `pontiac.estimate` first (`seconds_per_iteration` times roughly 100 to 250 iterations).

**Cross-check between the two engines.** A three-way pot with one player already folded is a heads-up pot, and the three-player and two-player engines share no code. The tests solve the same turn and river spots (30 bb behind, bet 50%, raise 2.5x, all-in) with both: the decision points match and the players' EVs agree within 0.002 bb of a 12 bb pot.

## 6. Heads-up push/fold

```python
r = pontiac.pushfold(10)                  # 10 bb effective, blinds 0.5/1, no ante
r = pontiac.pushfold(8.5, small_blind=0.5, ante=0.125)
r["jam_pct"], r["call_pct"]               # 0.583, 0.374 at 10 bb
r["jam_range"], r["call_range"]           # range text, mixed hands as "Q8o:0.036"
dict(zip(r["classes"], r["jam"]))["K5o"]  # frequency for one hand class
```

The small blind moves all-in or folds; the big blind calls or folds. `stack_bb` is the shorter stack before the blinds are posted. The answer is the equilibrium (58.3% jam / 37.4% call at 10 bb, in line with published charts), found in well under a second. `jam_edge_bb` and `call_edge_bb` say how much each hand gains over folding, so values near zero are close decisions. `ev_small_blind_bb` is the small blind's average result per hand. Heads-up sit-and-gos pay the winner only, so chip values need no prize adjustment.

### Three-handed, and prize money (ICM)

```python
r = pontiac.pushfold3([12, 8, 15])                               # button, small blind, big blind; chips
r = pontiac.pushfold3([12, 8, 15], payouts=[50, 30, 20])         # play for prize money
r = pontiac.pushfold3([12, 8, 15], payouts=[50, 30, 20], others_bb=[6], bb_ante=1)   # a fourth player waiting; big-blind ante
r = pontiac.pushfold3([12, 8, 15], payouts=[50, 30, 20], bounties=[5, 5, 5])         # knockout bounties, all paid at once
r = pontiac.pushfold3([12, 8, 15], payouts=[50, 30, 20], bounties=[10, 10, 10], bounty_paid_pct=50)   # progressive: half paid at once
{d["id"]: d["pct"] for d in r["decisions"]}     # btn_jam, sb_call, sb_jam, bb_call_btn, bb_call_sb, bb_call_both
pontiac.icm([5000, 3000, 2000], [50, 30, 20])["prize_value"]     # [38.39, 32.75, 28.86]
```

Command line: `pontiac pushfold --stacks 12,8,15 [--payouts 50,30,20] [--others 6] [--ante 0.125] [--bb-ante 1] [--bounties 5,5,5] [--bounty-paid 50] [--bounty-added 0]` and `pontiac icm --stacks ... --payouts ...`.

- Stacks are in big blinds before antes and blinds. Each decision has `pct`, `range` (text), and `freq` / `edge` per hand class; `edge` is what committing gains over folding each time the spot comes up.
- `value` is each player's average result: big blinds per hand for chips, expected prize for prize money (`value_before` is the stack's prize value before the hand). `max_gain` is the most any one player could gain by changing only their own ranges.
- Prize values use the Independent Chip Model (Malmuth-Harville). A call counts as all-in for the caller's whole stack.
- All-in results are exact: every board counted for every pair and trio of hand classes, ties as split pots (tables built by `pushfold/src/bin/gen_exact.rs`, checked count for count against direct enumeration by `check_exact.rs`). The trio table stores each result to the nearest 1/255. Card removal from the folded player is ignored in two-way all-ins. Takes about 10 seconds on 2 cores at the default 200 iterations.
- Checked against published HoldemResources figures for 3-handed 10 bb stacks with 50/30/20 prizes (button 27%, small blind call 7.1%, overcall 1.8%): this gives 27.4%, 7.2%, 1.6%.
- Postflop solves, two-player and three-player, can play for prize money: see below.

### Prize money after the flop (two-player pots)

Add an `icm` block to a two-player spot file and every result of the hand is valued in prize money instead of chips:

```json
"icm": {"payouts": [50, 30, 20], "stacks_bb": {"SB": 20, "BB": 60}, "others_bb": [30, 8]}
```

- `payouts`: the prizes, first place first (any unit). `stacks_bb`: each player's stack behind at the start of the spot, pot not included; the smaller must equal `effective_stack_bb` (leave it out when both have the effective stack). `others_bb`: the stacks of players still in the tournament who are not in this hand (up to 7).
- A win, a loss and a split are each valued with the Independent Chip Model from the stacks they leave. Because the players sitting out gain when the two in the pot clash, the game is no longer zero-sum: the two players' `ev_bb` add up to less than the pot.
- `ev_bb`, the EVs in node reports and `exploitability_pct` are then in chip-sized units of prize money (prize pool divided by chips in play, per chip), so they read like big blinds. The result gains `icm.prize_pool_share_pct` (each player's expected share of the prize pool after the spot), `icm.if_pot_were_split_pct` and `icm.if_player_gave_up_the_pot_pct` for comparison.
- Checked: with one prize and no other players the answer equals the chip solve; on a bubble the player at risk calls an all-in less often (both in the smoke tests). `examples/icm_bubble_river.json` is a sample.
- **Knockout bounties** (with `icm` only): two players `"bounties": {"SB": 5, "BB": 5}`, three players `"bounties": [5, 5, 5]` in the order of `players`, in the units of the payouts. Whoever wins all of a player's chips at a showdown wins that player's bounty (the best hand among the players who put in at least as much; shared on a tie). `"bounty_paid_pct"` is the share paid at once: 100 by default (a plain knockout, or a mystery bounty's average), 50 for a progressive knockout. `"bounty_added_pct"` is what the rest, which goes on the winner's own bounty, is counted at: 0 by default, so only the money paid at once counts; what that part is really worth is an estimate, not a fact. With bounties, `ev_bb` and the prize shares include the bounty money won on average.
- **Three players:** add `"icm": {"payouts": [50, 30, 20], "others_bb": [30, 12]}` to a three-player spot; the three stacks are the spot's `stacks_bb`. Every finishing order of a showdown is valued, side pots included, and a player who has folded keeps a stake in how the other two finish (someone busting moves them up). Showdown weights are exact, checked against a count of every pair of opposing hands. With one of the three folded from the start, the answer matches the two-player engine's (in the smoke tests). Prize-money steps cost about one and a half times a chip step. A player folded before the spot starts is reported at their value if the pot were shared, not solved for.
- In the app: Study a spot, Tournament, a two-player or three-player pot, then tick "Play for prize money, not chips" beside the Solve button. The stacks of the players who folded are taken from the table you set up.
- Limits for now: no rake, no `--save` from the command line (the app's library does keep prize-money solves), and node locks and habits work but their reports are in the same prize-money units.

## 7. Studies across many flops, and use by an AI assistant

### Sweep: one spot over a list of flops

```python
s = pontiac.sweep(spot, flops=50, out_dir="btn_vs_bb")      # or flops="all", or ["Qh8c3h", "Ts7s2d"]
s["all_flops"]                       # averages over the flops, weighted by how often each comes
s["by_kind_of_flop"]["suits"]        # the same, split by rainbow / two-tone / one suit (also height, pairing, connected)
s["rows"][0]                         # one flop: see below
pontiac.query("btn_vs_bb/Qh8c3h.plib", "flop/BB_check", hand="AKs")   # every flop is a library file
pontiac.sweep_flops(50)              # which flops a choice means, without solving
```

Command line: `pontiac sweep spot.json --flops 50 --out-dir btn_vs_bb [--seed 1] [--fresh] [--rows] [--list]`. `--flops` also takes the folder of a finished sweep.

- **Which flops.** `"all"` is every flop that differs once suits are renamed: 1,755, each with a `weight` saying how many of the 22,100 real flops it stands for. A number takes that many, spread over all flops in proportion to how often each comes (17% paired, 55% two-tone and so on), so every row has weight 1 and plain averages stand for all flops; `seed` shifts the pick. A list or a file of flops is solved as given.
- **Each row:** `flop`, `texture` (`high_card`, `height`, `pairing`, `suits`, `connected`, `straights_possible`: how many straights two hole cards can already make), and per player `equity`, `ev_bb`, `share_at_75_equity_or_more` (the "nut advantage" figure: how much of the range is far ahead), `share_at_50_to_75`, `share_under_33`. `first_to_act` gives the first player's action mix and `bets` (1 minus checks); `after_a_check` gives the other player's. Then `exploitability_pct`, `seconds`, `stopped_because` and the file name.
- **Files in the folder:** one `.plib` per flop, `summary.json` (everything above), `summary.csv` (one line per flop, for a spreadsheet), `rows.jsonl` (written as each flop finishes).
- **Stopping and carrying on.** A sweep that is stopped keeps its finished flops. Running it again with the same spot and folder solves only what is missing; asking for more flops adds to it. A different spot in the same folder is refused; `fresh=True` starts over.
- **Time** is the number of flops times one solve. The spot's `max_seconds` and target apply to each flop, and `stopped_before_target` lists flops that ran out of time. Three-bet pots with narrow ranges take seconds a flop; wide single-raised pots take minutes and gigabytes, so try three flops first.
- **Habits and node locks.** A spot with `habits` or `node_locks` is solved twice on every flop: normally, then with the locks read off that solve, as a single solve does. Each row gains `with_locks`: `players` (equity, `ev_bb` and the shares, with the locks in place), `first_to_act`, `after_a_check`, `locked_decisions`, and `ev_change_bb` per player (that solve's `ev_bb` minus the normal solve's, so a positive figure is what the habit hands that player). `all_flops` and every group in `by_kind_of_flop` gain `with_locks` with the averages, and `summary.csv` gains four columns. The library file of each flop is the normal solve. A lock whose path does not exist on some flop is reported in that row as `with_locks_error` and listed in `with_locks_failed`; the sweep goes on. The time is twice a normal sweep: `max_seconds` is shared between the two solves of a flop.
- **The same flops for two sweeps.** Give `flops` the folder of a finished sweep and the new sweep solves exactly those flops with the same weights, so the two can be set side by side: the same spot at another stack depth, with another habit, or with other bet sizes. A number with the same `seed` also gives the same flops; the folder form works for any list.
- **Limits:** two players, a flop spot, no prize money.

### MCP server: the solver as tools for an AI assistant

`python -m pontiac mcp` serves the solver over the Model Context Protocol on stdin and stdout, so an assistant such as Claude can run studies on this computer: build a spot, sweep it over flops, read the table, look into single flops, and write up what it finds. No extra packages are needed.

Claude Desktop, in `claude_desktop_config.json`:

```json
{"mcpServers": {"pontiac": {"command": "python", "args": ["-m", "pontiac", "mcp"], "env": {"PONTIAC_WORK": "C:\\Users\\you\\pontiac-studies"}}}}
```

Claude Code: `claude mcp add pontiac -- python -m pontiac mcp`.

- **Tools:** `guide`, `example_spot`, `estimate`, `solve_start`, `sweep_flops`, `sweep_start`, `job_status`, `job_stop`, `sweep_summary`, `query`, `list_files`, `pushfold`, `icm`, `study_prompts`, `version`.
- **Long jobs run in the background.** `solve_start` and `sweep_start` answer at once with a job id; `job_status` reports progress (flops finished, the solver's last lines) and the result when done, and can wait up to 50 seconds per call. Jobs stop when the assistant's program closes the server; a sweep carries on from its finished flops next time.
- **Work folder.** Everything is read and written under one folder: `PONTIAC_WORK`, or `pontiac-studies` in the home folder. File names from the assistant cannot point outside it.
- **Study plans.** `study_prompts` (also offered as MCP prompts) holds four ready-made plans: continuation betting by flop, one flop in depth, adjusting to a habit, and testing a change of range across flops.
- **Protocol.** JSON-RPC 2.0, one message per line; the handshake revisions of the protocol from 2024-11-05 to 2025-11-25. Tools and prompts only.
- On Windows or a Mac the package needs the solver program from the Releases page and `PONTIAC_BIN` set to it (section 1).

## 8. Extras

- **Samples** (in `examples/` and inside the package, see `pontiac.examples()`): `river_quick` (solves in milliseconds; expected output in `examples/expected/`), `hu_sng_flop_20bb`, `three_way_river`, `speed_three_way_flop`, `icm_bubble_river`.
- **Self-test:** `python -m pontiac selftest [--full]` or `pontiac.selftest(full=False)`.
- **Version string:** in every result, every saved solve and every query answer.
- **Reproducibility:** the solver uses no random numbers. The same spot file, program version and thread count give the same result; the smoke tests check this. Different thread counts can differ in the last decimals.
