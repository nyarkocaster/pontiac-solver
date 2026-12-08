#!/usr/bin/env python3
"""Copies a random few records of a turn export into a new, small export folder, without values,
ready for `pontiac label-turns`.

A stand-in for the solver's own `--export-keep` until that exists; used to make small test sets.

    python3 sample_export.py FOLDER OUT --keep 100 --seed 1

Mix: 30% finished (chance in proportion to line_reach, never under a quarter of an even share),
50% step spread evenly over the steps, 20% step_average.
"""
import argparse, json
from pathlib import Path
import numpy as np

REC = 4 * 1326


def sample(folder, out, keep=100, seed=1):
    folder, out = Path(folder), Path(out)
    index = json.loads((folder / "index.json").read_text())
    recs = index["records"]
    data = np.memmap(folder / "turns.bin", dtype="<f4", mode="r").reshape(-1, 4, 1326)
    rng = np.random.default_rng(seed)
    by = {}
    for r in recs:
        by.setdefault((r["kind"], r.get("step")), []).append(r)
    chosen = []

    def take(pool, k, p=None):
        k = min(k, len(pool))
        if k > 0:
            chosen.extend(pool[i] for i in rng.choice(len(pool), size=k, replace=False, p=p))

    fin = by.get(("finished", None), [])
    if fin:
        reach = np.array([r["line_reach"] for r in fin], dtype=np.float64)
        p = np.maximum(reach / reach.sum(), 0.25 / len(fin))
        take(fin, round(keep * 0.3), p / p.sum())
    steps = sorted(s for (k, s) in by if k == "step")
    for i, s in enumerate(steps):
        take(by[("step", s)], round(keep * 0.5 / len(steps)))
    avg = [r for (k, s), v in by.items() if k == "step_average" for r in v]
    take(avg, keep - len(chosen))
    out.mkdir(parents=True, exist_ok=False)
    block = np.empty((len(chosen), 4, 1326), dtype="<f4")
    new = []
    for i, r in enumerate(chosen):
        block[i, 0:2] = data[r["n"], 0:2]
        block[i, 2:4] = np.nan
        new.append({**r, "from_n": r["n"], "n": i, "has_values": False})
    block.tofile(out / "turns.bin")
    index["records"] = new
    kinds = {}
    for r in new:
        kinds[r["kind"]] = kinds.get(r["kind"], 0) + 1
    index["records_by_kind"] = kinds
    index["bytes"] = block.nbytes
    index["sampled_from"] = {"records": len(recs), "keep": keep, "seed": seed}
    (out / "index.json").write_text(json.dumps(index))
    return len(new)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("folder"); ap.add_argument("out")
    ap.add_argument("--keep", type=int, default=100); ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args()
    print(sample(a.folder, a.out, a.keep, a.seed), "records kept")
