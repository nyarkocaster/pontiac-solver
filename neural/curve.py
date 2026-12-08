"""The learning curve of spec 2: train on growing numbers of examples and set the held-out error against the number.

    python3 -m neural.curve SET --out FOLDER --limits 25000,50000,100000,200000,400000 [--size medium] [train options]

Each step takes whole flop solves at random until it has its number of examples. Writes curve.json
and prints one line a step.
"""
import argparse, json
from pathlib import Path

try:
    from .train import train
except ImportError:
    from train import train


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("set"); ap.add_argument("--out", required=True); ap.add_argument("--limits", required=True)
    ap.add_argument("--size", default="small"); ap.add_argument("--baseline", default="none"); ap.add_argument("--zero-sum", action="store_true")
    ap.add_argument("--epochs", type=int, default=100); ap.add_argument("--batch", type=int, default=256); ap.add_argument("--lr", type=float, default=1e-3)
    ap.add_argument("--seed", type=int, default=0)
    a = ap.parse_args()
    out = Path(a.out); rows = []
    for n in [int(x) for x in a.limits.split(",")]:
        r = train(a.set, out / f"n{n}", a.size, a.baseline, a.zero_sum, a.epochs, a.batch, a.lr, n, a.seed, quiet=True)
        row = {"examples": r["config"]["train_examples"], "solves": r["config"]["train_solves"], "seconds": r["train_seconds"]}
        for s in ("train", "held_solve", "held_flop", "held_depth"):
            if s in r["splits"]:
                row[s + "_hand_pct_pot"] = r["splits"][s]["all"]["hand"]; row[s + "_range_pct_pot"] = r["splits"][s]["all"]["range"]
        rows.append(row); print(json.dumps(row), flush=True)
        (out / "curve.json").write_text(json.dumps(rows, indent=1))


if __name__ == "__main__":
    main()
