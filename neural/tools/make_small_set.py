#!/usr/bin/env python3
"""Makes a small set of labelled turn examples for testing the training code. NOT training data:
narrow ranges, a handful of flops, labels without the floor.

    python3 make_small_set.py OUT --pontiac PATH/TO/pontiac --flops 10 --keep 80

For each depth and flop: a cheap flop solve with the turn export (flop 33%, turn and river 66%,
to 1% of the pot), a random few records kept, each labelled with `pontiac label-turns`.
"""
import argparse, json, random, shutil, subprocess, sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
from sample_export import sample

RANGES = [  # narrow on purpose, so a flop solve fits a small machine
    {"SB": "22+,A2s+,K5s+,Q8s+,J8s+,T8s+,98s,87s,76s,A8o+,KTo+,QTo+,JTo",
     "BB": "99-22,A9s-A2s,K2s+,Q6s+,J7s+,T7s+,97s+,86s+,75s+,65s,54s,ATo-A5o,K9o+,Q9o+,J9o+,T9o"},
    {"SB": "55+,A5s+,K9s+,Q9s+,J9s+,T9s,98s,87s,ATo+,KJo+,QJo",
     "BB": "TT-22,AJs-A2s,K8s+,Q9s+,J8s+,T8s+,97s+,87s,76s,65s,AJo-A9o,KTo+,QTo+,JTo"},
    {"SB": "88+,A9s+,KTs+,QTs+,JTs,T9s,AJo+,KQo,A5s-A2s,76s,65s",
     "BB": "QQ-66,AQs-ATs,KTs+,QTs+,JTs,T9s,98s,87s,AQo-AJo,KQo"},
]
DEPTHS = {12: (3.0, 10.5), 20: (4.25, 17.875), 30: (5.0, 27.5), 50: (5.0, 47.5), 100: (5.0, 97.5)}   # pot, stack behind
RANKS, SUITS = "23456789TJQKA", "cdhs"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out"); ap.add_argument("--pontiac", required=True)
    ap.add_argument("--flops", type=int, default=10); ap.add_argument("--keep", type=int, default=80)
    ap.add_argument("--threads", type=int, default=2); ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("--depths", default="12,20,30")
    a = ap.parse_args()
    out = Path(a.out); out.mkdir(parents=True, exist_ok=True)
    rnd = random.Random(a.seed)
    deck = [r + s for r in RANKS for s in SUITS]
    log = open(out / "make_log.jsonl", "a")
    for i in range(a.flops):
        for depth in [int(d) for d in a.depths.split(",")]:
            flop = "".join(rnd.sample(deck, 3)); ranges = rnd.randrange(len(RANGES))
            name = f"d{depth}_{i:02d}_{flop}"
            if (out / name / "index.json").exists():
                continue
            pot, behind = DEPTHS[depth]
            spot = {"players": ["BB", "SB"], "oop": "BB", "board": flop, "pot_bb": pot, "effective_stack_bb": behind,
                    "ranges": RANGES[ranges],
                    "bet_tree": {"flop": {"bet": ["33%"], "raise": ["2.5x"]}, "turn": {"bet": ["66%"], "raise": ["2.5x"]},
                                 "river": {"bet": ["66%"], "raise": ["2.5x"]}},
                    "target_exploitability_pct": 1.0, "threads": a.threads}
            tmp = out / "_full"; shutil.rmtree(tmp, ignore_errors=True); shutil.rmtree(out / name, ignore_errors=True)
            (out / "_spot.json").write_text(json.dumps(spot))
            t = time.time()
            r = subprocess.run([a.pontiac, "solve", str(out / "_spot.json"), "-o", str(out / "_res.json"), "--export-turns", str(tmp),
                                "--export-steps", "3,10,30"], capture_output=True, text=True)
            if r.returncode != 0 or not (tmp / "index.json").exists():
                log.write(json.dumps({"name": name, "error": (r.stderr or r.stdout)[-400:]}) + "\n"); log.flush(); continue
            solve_s = time.time() - t
            kept = sample(tmp, out / name, a.keep, seed=a.seed * 1000 + i)
            shutil.rmtree(tmp)
            t = time.time()
            r = subprocess.run([a.pontiac, "label-turns", str(out / name), "--jobs", str(a.threads)], capture_output=True, text=True)
            log.write(json.dumps({"name": name, "depth": depth, "flop": flop, "ranges": ranges, "solve_seconds": round(solve_s, 1),
                                  "kept": kept, "label_seconds": round(time.time() - t, 1), "label_out": r.stdout[-300:]}) + "\n"); log.flush()


if __name__ == "__main__":
    main()
