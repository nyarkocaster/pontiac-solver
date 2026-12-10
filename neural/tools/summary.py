#!/usr/bin/env python3
"""One table over several training runs: python neural/tools/summary.py RUNS_FOLDER
Errors are in percent of the pot (see neural/README.md). Needs only Python."""
import json, sys
from pathlib import Path


def main(top):
    rows = []
    for rep in sorted(Path(top).glob("*/report.json")):
        r = json.loads(rep.read_text()); c = r["config"]; s = r["splits"]
        g = lambda split, k: (s.get(split, {}).get("all", {}) or {}).get(k)
        d = s.get("held_depth", {}).get("by_depth", {})
        rows.append([rep.parent.name, c["size"], c["baseline"], "yes" if c["zero_sum"] else "no", c["train_examples"], c["epochs"], c["device"],
                     round(r["train_seconds"] / 60, 1), g("train", "hand"), g("held_solve", "hand"), g("held_flop", "hand"),
                     *[d.get(k, {}).get("hand") for k in sorted(d, key=float)], g("held_flop", "hand_equity_only"), g("held_flop", "range"),
                     g("held_flop", "off_range"), g("held_flop", "sum_gap"), g("held_flop", "hand_worst_example")])
        depths = sorted(d, key=float)
    if not rows:
        return print("no report.json found under", top)
    head = ["run", "size", "baseline", "zero-sum", "examples", "passes", "device", "minutes", "train", "held solves", "held flops",
            *[f"held depth {k}" for k in depths], "equity only", "range value", "off-range hands", "sum gap", "worst example"]
    print(" | ".join(head))
    for r in rows:
        print(" | ".join("" if x is None else str(x) for x in r))


if __name__ == "__main__":
    main(sys.argv[1])
