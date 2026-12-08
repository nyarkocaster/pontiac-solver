#!/usr/bin/env python3
"""The label error on the held-out set: the same records labelled at 0.3% and again at 0.1% of the pot.

    python3 neural/tools/label_error.py TURNS_FOLDER

TURNS_FOLDER holds export folders NAME and their second-label copies NAME_b (made with
`pontiac copy-turns NAME NAME_b` and `pontiac label-turns NAME_b --accuracy 0.1`).
Reports, in percent of the pot, how far the two labels of a hand are apart: for hands above the floor
weighted by the range, for hands at the floor only, and for the whole range's value. This is the floor
under any error measured for the network (strategy chat, 8 December).
"""
import json, sys
from pathlib import Path
import numpy as np
sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from neural import cards as C
from neural.dataset import _LAYOUT


def _open(folder):
    index = json.loads((folder / "index.json").read_text())
    rows, label_row = _LAYOUT[index["format"]]
    data = np.memmap(folder / "turns.bin", dtype="<f4", mode="r").reshape(-1, rows, 1326)
    return index, data, label_row


def main(top):
    top = Path(top); out = []
    for b in sorted(top.glob("*_b")):
        a = top / b.name[:-2]
        if not (b / "index.json").exists() or not (a / "index.json").exists():
            continue
        ia, da, la = _open(a); ib, db, lb = _open(b)
        depth = ia["spot"].get("depth_bb")
        for r in ib["records"]:
            n0, n1, pot = r["from_n"], r["n"], r["pot_bb"]
            w = np.asarray(da[n0, 0:2], dtype=np.float64)
            v0 = np.asarray(da[n0, la:la + 2], dtype=np.float64) / pot; v1 = np.asarray(db[n1, lb:lb + 2], dtype=np.float64) / pot
            both = np.isfinite(v0) & np.isfinite(v1)
            if not both.any():
                continue
            f, mass = C.facing(w)
            d = np.where(both, np.abs(v0 - v1), 0.0)
            k = w * f * both
            hand = float(np.mean([(k[p] * d[p]).sum() / k[p].sum() for p in (0, 1) if k[p].sum() > 0]))
            at_floor = both & (w <= 0)
            rng = max(abs(float((w[p] * f[p] * np.nan_to_num(v0[p] - v1[p])).sum() / mass)) for p in (0, 1))
            out.append({"depth": depth, "kind": r["kind"], "hand": hand * 100, "floor": float(d[at_floor].mean() * 100) if at_floor.any() else np.nan,
                        "range": rng * 100, "floor_worst": float(d[at_floor].max() * 100) if at_floor.any() else np.nan})
    if not out:
        return print("no second-labelled records found")

    def line(name, rows):
        g = lambda k, fn=np.nanmean: float(fn([x[k] for x in rows]))
        print(f"{name}: {len(rows)} records | a hand in the range {g('hand'):.3f}% of the pot (worst record {g('hand', np.nanmax):.3f}) | "
              f"a hand at the floor {g('floor'):.3f}% (worst hand {g('floor_worst', np.nanmax):.2f}) | range value {g('range'):.3f}% (worst {g('range', np.nanmax):.3f})")

    line("all", out)
    for d in sorted({x["depth"] for x in out}, key=str):
        line(f"depth {d}", [x for x in out if x["depth"] == d])
    for kd in sorted({x["kind"] for x in out}):
        line(kd, [x for x in out if x["kind"] == kd])


if __name__ == "__main__":
    main(sys.argv[1])
