# neural/: the heads-up turn value network (pilot)

Experimental, on the `neural-pilot` branch only. Nothing here is used by the app or the solver yet.
The design is the project note "network pilot, spec 2, the heads-up turn network (2026-12-08)".

The network answers: given the board after the turn card, the pot, the stack behind and both players'
ranges, what is each hand worth? It is trained on labels from `pontiac label-turns` (docs/TURN_EXPORT.md).

## Needs

Python 3.10 or later, `numpy`, `torch`. A graphics card is used when PyTorch can see one.

## Steps

```
# 1. pack labelled turn exports into one training set (also computes showdown equity and the hold-outs)
python3 -m neural.dataset pack SET EXPORTS_FOLDER --hold-depth 50

# 2. train one network and write its report and its weights
python3 -m neural.train SET --out RUN --size small --epochs 100

# 3. the learning curve
python3 -m neural.curve SET --out CURVE --limits 25000,50000,100000,200000,400000
```

Run them from the repository's top folder.

| File | What it does |
|---|---|
| `cards.py` | hand order (the export's), suit swaps, the 1,755 flop types, seven-card strength, showdown equity on the turn |
| `dataset.py` | packs exports into a set; assigns the hold-outs (one depth, whole flop types, whole solves); the reader |
| `model.py` | the network: small 4 x 512, medium 6 x 1,024, large 6 x 1,536; the two options under test (`--baseline equity`, `--zero-sum`) |
| `train.py` | training and the stage-1 report (errors in percent of the pot, by hold-out, kind, depth and flop) |
| `curve.py` | the learning curve |
| `export_weights.py` | the weights as plain arrays (`weights.json` + `weights.bin`) and the whole calculation in plain numpy, for the Rust side to match |
| `tools/` | `make_small_set.py`: a small labelled set for testing this code. Not training data |
| `tests/` | `pytest neural/tests`: checks that need no solver and no data |

## What a report's numbers mean

All in percent of the pot at the turn start.

- `hand`: the average error in a hand's value, each hand weighted by its share of the range.
- `hand_equity_only`: the same error if the answer were just showdown equity. The network should be far under this.
- `range`: the error in the whole range's value.
- `sum_gap`: how far the two predicted range values are from adding up to the pot.
- `off_range`: the average error on hands that have a label but no weight in the range as given.
- `plain`: the average error over every labelled hand, unweighted.

## Rules that are built in

- A finished record's own values are never used as labels; only `label-turns` values are.
- Labels that missed their accuracy target are dropped only when they are at most 2% at every depth;
  otherwise packing stops and says so (they are to be labelled again, not dropped).
- Hands with no label (NaN) are left out of the loss and the scoring.
- The network is given the range as exported, without the label's floor.

## Example-making runs (`runs/`)

| File | What it does |
|---|---|
| `runs/make_spots.py` | writes a run's spot files: which flops, depths, lines and ranges, which solves are held out, and the order |
| `runs/chart_lines.json` | the flop-reaching lines of the finished heads-up charts with their ranges (our own charts) |
| `runs/run_examples.bat` | the run on a Windows machine: flop solve, 100 records kept, a label for each; then second labels at 0.1% for the held-out solves |
| `runs/run_examples.sh` | the same sequence on Linux, used to test it |
| `runs/first25k/` | the first run as generated: 350 spot files (250 pool, 100 held out for good), `order.txt`, `held.txt`, `spots.json` |
| `tools/run_report.py` | what a run has cost so far by kind of spot, and an estimate for the rest; needs only Python |
| `tools/label_error.py` | the label error from the second labels: the floor under any error measured for the network |

A run folder on the machine holds `run_examples.bat`, `pontiac-np.exe` and `spots\`; everything it writes goes into `turns\`.
