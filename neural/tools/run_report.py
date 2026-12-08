#!/usr/bin/env python3
"""What an example-making run has cost so far, and what the rest will cost. Needs only Python.

    python3 neural/tools/run_report.py TURNS_FOLDER [SPOTS_FOLDER]

TURNS_FOLDER is the run's `turns` folder (or a copy of its small files: NAME.result.json, NAME/index.json,
NAME/labels.jsonl). With SPOTS_FOLDER it also estimates the time left for the spots not yet done.
"""
import json, sys
from pathlib import Path


def kind_of(spot):
    line = (spot.get("neural") or {}).get("line", "")
    if line.startswith("stand-in"):
        return f"deep stand-in, {spot.get('depth_bb')} bb"
    n = line.count("raise")
    return ("limp and check" if n == 0 else "raised once" if n == 1 else "re-raised") + f", {spot.get('depth_bb')} bb"


def main(turns, spots=None):
    turns = Path(turns); rows = []
    for idx in sorted(turns.glob("*/index.json")):
        if idx.parent.name.endswith("_b"):
            continue
        index = json.loads(idx.read_text()); spot = index["spot"]
        labels = []
        if (idx.parent / "labels.jsonl").exists():
            for line in (idx.parent / "labels.jsonl").read_text().splitlines():
                try:
                    labels.append(json.loads(line))
                except ValueError:
                    pass
        labels = [l for l in labels if "error" not in l]
        rows.append({"name": idx.parent.name, "kind": kind_of(spot), "solve_s": index["solve"]["runtime_seconds"], "threads": spot.get("threads"),
                     "records": len(index["records"]), "labels": len(labels), "label_s": sum(l["seconds"] for l in labels),
                     "worst": max([l["seconds"] for l in labels], default=0), "missed": sum(not l.get("met", True) for l in labels),
                     "mem": max([l.get("memory_mb", 0) for l in labels], default=0)})
    if not rows:
        return print("nothing finished yet")
    print(f"{'kind':34} {'solves':>6} {'flop solve s':>13} {'labels':>7} {'core-s a label':>15} {'worst':>6} {'missed':>7}")
    by = {}
    for r in rows:
        by.setdefault(r["kind"], []).append(r)
    for k, g in sorted(by.items()):
        n = sum(r["labels"] for r in g)
        print(f"{k:34} {len(g):6d} {sum(r['solve_s'] for r in g) / len(g):13.0f} {n:7d} {(sum(r['label_s'] for r in g) / n if n else 0):15.1f} "
              f"{max(r['worst'] for r in g):6.1f} {sum(r['missed'] for r in g):7d}")
    n = sum(r["labels"] for r in rows); solve = sum(r["solve_s"] for r in rows); lab = sum(r["label_s"] for r in rows)
    print(f"\n{len(rows)} flop solves: {solve / 3600:.2f} hours of clock time. {n} labels: {lab / 3600:.2f} core-hours, "
          f"{sum(r['missed'] for r in rows)} missed 0.3% ({(sum(r['missed'] for r in rows) / n * 100 if n else 0):.2f}%). Most label memory {max(r['mem'] for r in rows):.0f} MB.")
    prog = turns / "progress.txt"
    if prog.exists():
        lines = prog.read_text().splitlines()
        print(f"progress.txt: {len(lines)} lines; first: {lines[0]}; last: {lines[-1]}")
        bad = [l for l in lines if "FAILED" in l]
        if bad:
            print("FAILED lines:", *bad, sep="\n  ")
    if spots:
        todo = [s for s in (Path(spots) / "order.txt").read_text().split() if not (turns / s / "labels.done").exists()]
        mean = {k: (sum(r["solve_s"] for r in g) / len(g), sum(r["label_s"] for r in g) / max(1, sum(r["labels"] for r in g))) for k, g in by.items()}
        all_s = (solve / len(rows), lab / max(1, n))
        left_solve = left_label = 0.0
        for s in todo:
            spot = json.loads((Path(spots) / f"{s}.json").read_text())
            a, b = mean.get(kind_of(spot), all_s)
            left_solve += a; left_label += b * 100
        print(f"{len(todo)} spots left: about {left_solve / 3600:.1f} hours of flop solves and {left_label / 3600:.0f} core-hours of labels "
              f"(estimate from the kinds finished so far; kinds not seen yet are priced at the average).")


if __name__ == "__main__":
    main(*sys.argv[1:3])
