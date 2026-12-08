#!/usr/bin/env python3
"""Checks on a turn export (docs/TURN_EXPORT.md).

    python3 checks/turn_export_checks.py sums FOLDER
        every finished (or labelled) record: do the two players' range values add up to the pot?
    python3 checks/turn_export_checks.py compare FOLDER STRIPPED
        STRIPPED is `pontiac strip-turns FOLDER STRIPPED` after `pontiac label-turns STRIPPED`:
        the flop solve's own turn values against the values of the same records solved again
    python3 checks/turn_export_checks.py same A.json B.json
        two result files of the same spot: identical apart from the clock?
"""
import json, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import numpy as np
import pontiac


def sums(folder):
    ex = pontiac.read_turn_export(folder)
    rows = []
    for r in ex.records:
        if not r["has_values"]: continue
        a, b = ex.range_values(r["n"])
        rows.append((abs(a + b - r["pot_bb"]) / r["pot_bb"] * 100, r))
    if not rows: return print("no records with values")
    d = np.array([x for x, _ in rows])
    worst = max(rows, key=lambda x: x[0])
    print(f"{len(rows)} records with values: the two range values against the pot, mean gap {d.mean():.4f}% of the pot, worst {d.max():.4f}% ({worst[1]['path']})")
    reach = {}
    for r in ex.records: reach[(r["kind"], r.get("step"))] = reach.get((r["kind"], r.get("step")), 0) + r["line_reach"]
    for k, v in sorted(reach.items(), key=str): print(f"  reach of all {k[0]}{'' if k[1] is None else ' step ' + str(k[1])} records together: {v:.4f}")


def compare(folder, stripped):
    ex, st = pontiac.read_turn_export(folder), pontiac.read_turn_export(stripped)
    rows = []
    # how often each flop line is reached, all its turn cards together
    line_reach = {}
    for r in ex.records:
        if r["kind"] == "finished": line_reach[r["path"].rsplit("/", 1)[0]] = line_reach.get(r["path"].rsplit("/", 1)[0], 0) + r["line_reach"]
    for r in st.records:
        if not r["has_values"]: continue
        n0, n1 = r["from_n"], r["n"]
        pot = r["pot_bb"]
        a, b = np.array(ex.range_values(n0)), np.array(st.range_values(n1))
        f, mass = ex.facing(n0)
        w = np.asarray(ex.weights[n0], dtype=np.float64)
        hand = []
        for p in (0, 1):
            v0, v1 = np.asarray(ex.values[n0][p], dtype=np.float64), np.asarray(st.values[n1][p], dtype=np.float64)
            ok = np.isfinite(v0) & np.isfinite(v1) & (w[p] > 0)
            k = w[p][ok] * f[p][ok]
            hand.append(float((k * np.abs(v0[ok] - v1[ok])).sum() / k.sum() / pot * 100) if k.sum() > 0 else float("nan"))
        rows.append({"path": r["path"], "reach": r["line_reach"], "line": line_reach.get(r["path"].rsplit("/", 1)[0], 0), "range": float(np.abs(a - b).max() / pot * 100), "hand": float(np.nanmean(hand)), "label": r.get("label", {})})
    if not rows: return print("no labelled records to compare")
    def line(name, sel):
        if not sel: return print(f"  {name}: none")
        wt = np.array([x["reach"] for x in sel]); wt = wt / wt.sum()
        print(f"  {name}: {len(sel)} records | range value differs by {sum(w * x['range'] for w, x in zip(wt, sel)):.3f}% of the pot (reach-weighted), worst {max(x['range'] for x in sel):.3f}% | "
              f"a hand's value differs by {sum(w * x['hand'] for w, x in zip(wt, sel)):.3f}% of the pot on average (reach-weighted), worst record {max(x['hand'] for x in sel):.3f}%")
    print(f"{len(rows)} records solved again as turn starts, against the flop solve's own values:")
    line("all", rows)
    line("lines reached 1% of the time or more", [x for x in rows if x["line"] >= 0.01])
    line("lines reached under 1% of the time", [x for x in rows if x["line"] < 0.01])
    secs = [x["label"].get("seconds", 0) for x in rows]
    print(f"  label solves: {np.mean(secs):.1f} s mean, {max(secs):.1f} s worst, one core each; target missed in {sum(1 for x in rows if not x['label'].get('met'))}")


def same(a, b):
    drop = {"total_seconds", "runtime_seconds", "seconds", "threads"}
    def clean(v):
        if isinstance(v, dict): return {k: clean(x) for k, x in v.items() if k not in drop}
        if isinstance(v, list): return [clean(x) for x in v]
        return v
    x, y = clean(json.load(open(a))), clean(json.load(open(b)))
    print("the two result files are the same apart from the clock" if x == y else "the two result files DIFFER")
    if x != y:
        for k in x:
            if x.get(k) != y.get(k): print("  differs in:", k)


if __name__ == "__main__":
    {"sums": sums, "compare": compare, "same": same}[sys.argv[1]](*sys.argv[2:])
