# Turn export: training examples from a flop solve

Experimental, on the `neural-pilot` branch. It writes what a heads-up **turn value network** would be trained on: turn-start situations with both players' ranges and each hand's value. Nothing here changes a solve's result or the app.

## Two commands

```
pontiac solve spot.json -o out.json --export-turns FOLDER [--export-steps 3,10,30] [--export-keep 60] [--export-seed 1]
pontiac label-turns FOLDER [--kinds step|step_average|finished|all] [--floor 0.002] [--jobs N] [--accuracy 0.3] [--limit N] [--max-steps 2000]
```

**`--export-turns`** is for two-player spots that start on the flop, solved normally: no node locks or habits, no prize money, no rake. Every turn and river card is always dealt in a two-player solve. The folder must be empty.

For every way the flop betting can end with a turn card to come and chips behind, and for every turn card, it writes one record:

- after the solve, with `kind` `finished`: both ranges and every hand's value;
- with `--export-steps`, at each step named (3, 10 and 30 when no list is given), two records **without values**: `kind` `step`, the ranges from that step's own strategy (regret matching on the regrets so far, what a network-assisted solve would send the network), and `kind` `step_average`, the ranges from the average strategy up to that step.

Lines that end all-in on the flop have nothing left to decide and are left out. So are records that play never reaches: a line no hand takes, or a card that leaves a player without a hand.

**`--export-keep N`** keeps N records chosen at random once the solve is done, and writes only those: about 30% finished records, 50% from a step's own strategy and 20% step averages, the step kinds spread evenly over the steps. A finished record's chance is in proportion to its `line_reach`, but never under a quarter of an even share, so thin lines still appear; its chance is kept as `pick_weight`. Step records are chosen evenly. The same `--export-seed` gives the same records. The index keeps the counts before sampling. With 100 records a folder is 3 MB.

**`label-turns`** solves records as turn starts, from each record's own ranges hand by hand, and writes every hand's value into the same file as a **label**, beside any values the record already has.

- `--kinds`: `step`, `step_average`, `finished`, a list of them, or `all` (the default).
- `--floor` (default 0.002): every hand of the player's **flop-start range** that shares no card with the board gets at least this share of the range's mean weight (the mean over the hands the range holds at the record), so every hand a flop solve could ask about has a strategy and a value, whether or not it takes this line. A hand that was never in the flop-start range stays out and has no value. `--floor 0` solves the range as it is.

- Fixed menu: turn and river bets of 33% and 75% of the pot, raises 2.5x, all-in under the usual thresholds, a minimum bet of one big blind, every river card, no rake, to 0.3% of the pot (`--accuracy`).
- One single-threaded solve per core, `--jobs` at a time (default: every core).
- Safe to stop and start again: a record is marked done in `labels.jsonl` only after its values are on disk, and done records are skipped.
- Each range is scaled so its largest hand has weight 1 before solving. This changes no hand's value.
- `--limit N` labels N more records, taken evenly through the list so every kind and line is touched.

The flop solve may use any turn and river sizes: the label menu is fixed inside `label-turns`. A solve made only to supply ranges can be cheap (one size a street, 1% of the pot). A finished record's own values then come from different sizes than its label and the two are not comparable; the index says whether the sizes were the label menu (`menu_matches`).

## The folder

| File | What it holds |
|---|---|
| `index.json` | the spot as given, the program version, the solve (steps, gain from deviating as a percent of the pot), the conventions below in words, and one entry per record |
| `turns.bin` | little-endian 32-bit floats. Record `n` starts at float `n * 7956` and holds six rows of 1,326: weights of the player out of position, weights of the player in position, the flop solve's own values for each (finished records only), and the label values for each |
| `start.bin` | 2 × 1,326 floats: both players' weights at the start of the spot |
| `labels.jsonl` | one line per record labelled by `label-turns`: `n`, `seconds`, `steps`, `gain_pct` (the gain from deviating reached, percent of the pot), `met`, `memory_mb`, `floor`, `hands_at_the_floor`, `accuracy_pct` |

A record in `index.json`:

| Field | Meaning |
|---|---|
| `n` | its place in `turns.bin` |
| `kind`, `step` | `finished`, or `step` / `step_average` with the step number |
| `board` | the four cards, flop first (the flop in the engine's order, highest card last) |
| `path` | the flop line and the turn card in the headless path form, e.g. `flop/BB_check/SB_bet0.33/BB_call/turn=7h` |
| `pot_bb`, `behind_bb` | the pot at the turn start and the stack behind, in big blinds |
| `first_to_act` | the player out of position |
| `line_reach` | how often play arrives here from the flop start: both players' share of hands taking the line, times the chance of the card. Over one kind and step, with the lines that end on the flop, these add up to 1 |
| `has_values` | whether the record holds the flop solve's own values (finished records) |
| `pick_weight` | in a sampled export: the chance this record had of being kept, among its kind |

**Hand order.** Cards are numbered rank × 4 + suit: ranks 2 to A are 0 to 12, suits c, d, h, s are 0 to 3 (2c = 0, As = 51). The 1,326 hands are listed by their lower card, then their higher card: (0,1), (0,2) … (0,51), (1,2) … (50,51). The same order for every record and both players.

**Weights** are not rescaled: a hand's starting weight in the spot times how often it takes this line. A hand that shares a card with the board, or was never in the starting range, has weight 0.

**Values** are in big blinds and count the whole pot at the turn start: with no rake the two players' range-weighted values add up to `pot_bb`. A range-weighted average must weight each hand by its weight times how much of the other player's range it can face (the hands that share no card with it). NaN means no value.

- **Own values** (finished records): the flop solve's. NaN for a hand that shares a card with the board or was never in the starting range. They are a cross-check, not labels: they depend on the flop solve's own turn and river sizes, and a hand that hardly ever takes the line has no real play behind its value there.
- **Labels**: from `label-turns`. With a floor every hand of the flop-start range that shares no card with the board has one. Labels solved with a floor are each hand's value against ranges that include the floor's hands, so weighted by the record's own weights the two range values add up to the pot only approximately.

## Reading it in Python

```python
import pontiac
ex = pontiac.read_turn_export("FOLDER")      # needs numpy
ex.header                 # index.json without the records
ex.records[0]             # one record's entry; "label" is added once it has been labelled
ex.weights[0]             # shape (2, 1326), player out of position first
ex.values[0]              # the flop solve's own values, shape (2, 1326), NaN where there is none
ex.labels[0]              # the labelled values, same shape, NaN until labelled
ex.start_weights          # shape (2, 1326): both ranges at the start of the spot
ex.hands[0]               # "2d2c": the names of the 1,326 hands, in order
ex.range_values(0)        # the two range-weighted own values; they add up to pot_bb
ex.range_values(0, labels=True)
ex.facing(0)              # how much of the other range each hand can face, and the joint mass
pontiac.label_turns("FOLDER", kinds="all", floor=0.002, jobs=8)
```

Without the package: `numpy.memmap("FOLDER/turns.bin", dtype="<f4").reshape(-1, 6, 1326)`.

## Checks

`checks/turn_export_checks.py`:

- `sums FOLDER`: the two range values against the pot, for own values and for labels, and the total reach of each kind.
- `compare FOLDER …`: the round trip, for solves that used the label menu. Finished records that have been labelled: their own values against the labels on the hands of the range, weighted by reach, with lines reached under 1% of the time apart.
- `floors BASE OTHER …`: the same records labelled with different floors (copies made with `pontiac copy-turns FOLDER OUT --count 30`): how far the in-range hands' values and the range value move.
- `same A.json B.json`: two result files of one spot, identical apart from the clock.

## Size

One record is 32 kB. A flop with 7 lines that reach the turn gives 343 finished records and, with three steps, 2,058 step records: 73 MB whole, or 3 MB with `--export-keep 100`.


## Depth

A spot file may carry `"depth_bb"`: the stack each player started the hand with, in big blinds. The solver does not read it. Because `index.json` holds the spot as given, it is found there as `index["spot"]["depth_bb"]`. The spot files of the example runs set it; working the depth out as the stack behind plus half the pot is wrong whenever an ante was paid.
