#!/usr/bin/env python3
"""Writes the 24 spot files of the one-night turn-export run (spec 1 of the network pilot) into a folder.

    python3 checks/razer_turns_spots.py OUT_FOLDER

20 bb with the ante: the first 5 flops of the chart runs' flop list on two lines of the finished
20 bb chart (limp and check; raise to 2 and call), ranges from the chart. 50 bb and 100 bb: 7 flops
each with the ranges of study 1 (button open against a big-blind call) as stand-ins, pot 5.
Flop: one bet of 33% with a 2.5x raise. Turn and river: one bet of 66% with a 2.5x raise, to 1% of
the pot. Each file carries "depth_bb", the stack each player started the hand with: the solver ignores it and the export copies
it into index.json with the rest of the spot (index["spot"]["depth_bb"]), so nothing has to work the depth out from the stack behind.
These solves only supply ranges; the labels are solved separately with the label menu.
"""
import json, sys
from pathlib import Path
ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
import pontiac

CHART_FLOPS = ["TdTc4c", "Tc8d6c", "Th9d3c", "QcTd8c", "AcJd9c"]  # the first five of the 64-flop chart list
STUDY1 = {"BTN": "22+,A2s+,A9o+,K8s+,KJo+,Q9s+,QJo,J9s+,T8s+,97s+,87s,76s", "BB": "99-55,ATs-A5s,KJs-KTs,QJs-QTs,JTs,AJo,ATo,KQo,KJo"}
# range-making solves are cheap: one size a street and 1% of the pot. Every value used in training comes from a label solve.
TREE = {"flop": {"bet": ["33%"], "raise": ["2.5x"]}, "turn": {"bet": ["66%"], "raise": ["2.5x"]}, "river": {"bet": ["66%"], "raise": ["2.5x"]}}
COMMON = {"bet_tree": TREE, "target_exploitability_pct": 1.0, "max_iterations": 2000, "max_seconds": 3600}

LIMIT_MB = 10500

def narrow(text, cut):
    """Drops the hands of a range written as "AKs:0.4,QQ,..." whose weight is under `cut`."""
    if not cut: return text
    keep = [t for t in text.split(",") if ":" not in t or float(t.split(":")[1]) >= cut]
    return ",".join(keep)

def main(out):
    out = Path(out); out.mkdir(parents=True, exist_ok=True)
    chart = json.loads((ROOT / "app/src/assets/preflop/hu_20bb.json").read_text())
    lines = {l["path"]: l for l in chart["lines"]}
    spots = []
    for tag, path, behind in (("lc", "SB limp > BB check", 18.875), ("rc", "SB raise 2 > BB call", 17.875)):
        l = lines[path]
        for k, flop in enumerate(CHART_FLOPS, 1):
            spots.append((f"d020_{tag}{k}", {"depth_bb": 20, "players": ["BB", "SB"], "oop": "BB", "board": flop, "pot_bb": l["pot_bb"], "effective_stack_bb": behind,
                                               "ranges": {"SB": l["button_range"], "BB": l["big_blind_range"]}, **COMMON}))
    flops = [f["flop"] for f in pontiac.sweep_flops(7, seed=1)["list"]]
    for depth, behind in ((50, 47.5), (100, 97.5)):
        for k, flop in enumerate(flops, 1):
            spots.append((f"d{depth:03d}_s{k}", {"depth_bb": depth, "players": ["BB", "BTN"], "oop": "BB", "board": flop, "pot_bb": 5, "effective_stack_bb": behind, "ranges": STUDY1, **COMMON}))
    notes = []
    for name, spot in spots:
        # the machine has 16 GB: a spot must fit in LIMIT_MB with room for Windows. One that does not is narrowed
        # by dropping each range's rarest hands (those under a weight), never by sampling the cards.
        spot["max_memory_mb"] = LIMIT_MB + 500
        full = pontiac.estimate(spot)["memory_mb_compressed"]
        mb, cut = full, 0.0
        for cut in (0.0, 0.05, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7):
            trial = {**spot, "ranges": {k: narrow(v, cut) for k, v in spot["ranges"].items()}}
            mb = pontiac.estimate(trial)["memory_mb_compressed"]
            if mb <= LIMIT_MB: spot = trial; break
        else: raise SystemExit(f"{name} does not fit even narrowed")
        notes.append(f"{name}  {spot['board']}  {mb:7.0f} MB" + (f"  NARROWED: hands under weight {cut} dropped from both ranges (full width needs {full:.0f} MB)" if cut else ""))
        (out / f"{name}.json").write_text(json.dumps(spot, indent=1))
    (out / "spots.txt").write_text("Memory each spot needs (16-bit storage, chosen automatically above 1500 MB)\n" + "\n".join(notes) + "\n")
    print("\n".join(notes))

if __name__ == "__main__":
    main(sys.argv[1])
