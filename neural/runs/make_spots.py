#!/usr/bin/env python3
"""Writes the spot files and the run order for an example-making run of the network pilot.

    python3 neural/runs/make_spots.py OUT_FOLDER [--pool 250] [--seed 1208] [--limit-mb 10500] [--no-estimate]
    python3 neural/runs/make_spots.py OUT_FOLDER --more 250 --after FIRST_FOLDER [--after ...]     a later step of the curve

Each spot is a cheap flop solve whose only job is to supply turn ranges (flop 33%, turn and river 66%,
2.5x raises, to 1% of the pot); the labels are solved afterwards with the fixed label menu.

What the default makes (350 flop solves, 100 records kept from each):

    pool        250   chart lines at 10 to 30 bb (200) and deep stand-in ranges at 50 and 100 bb (50)
    held_flop    40   the same mix, on flop types the pool never uses
    held_solve   20   the same mix, on flop types the pool does use, with a different line or depth
    held_depth   30   the 25 bb chart, which the pool never uses
    held_depth   10   the deep stand-in ranges at 75 bb, a depth the pool never uses

The 100 held-out solves are fixed by the first run and never change: every later step of the learning
curve is judged on them (strategy chat, 8 December). `--more` adds pool solves only, with the same
settings, on flop types that are not held out (new types first).

One solve in ten of the pool is a re-raised pot, the extra ones taken from limp-and-check.
In the first run every solve has its own flop type. Lines of a chart are drawn in proportion to the square root of how
often the chart plays them, so thin lines appear without swamping the set. About four solves in ten
have every hand's weight nudged at random, so the network is not tied to one chart.

Each spot file carries `depth_bb` and a `neural` block (split, source, line, nudged), which the solver
copies into the export and neural/dataset.py reads.
"""
import argparse, json, math, random, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(ROOT))
from neural import cards as C

TREE = {"flop": {"bet": ["33%"], "raise": ["2.5x"]}, "turn": {"bet": ["66%"], "raise": ["2.5x"]}, "river": {"bet": ["66%"], "raise": ["2.5x"]}}
COMMON = {"bet_tree": TREE, "target_exploitability_pct": 1.0, "max_iterations": 2000, "max_seconds": 3600}
HELD_DEPTH_CHART = "ante_25"
MIN_FREQ = 0.001           # a chart line played less often than this has no real ranges
NUDGE_SHARE, NUDGE_SIGMA = 0.4, 0.35
RANKS = "AKQJT98765432"
# stand-ins until deep charts exist: study 1's button open against a big-blind call
STUDY1 = {"SB": "22+,A2s+,A9o+,K8s+,KJo+,Q9s+,QJo,J9s+,T8s+,97s+,87s,76s", "BB": "99-55,ATs-A5s,KJs-KTs,QJs-QTs,JTs,AJo,ATo,KQo,KJo"}
DEEP = {"deep_50": (50, 5.0, 47.5), "deep_100": (100, 5.0, 97.5)}     # depth, pot, stack behind
DEEP_SHARE = 0.2
HELD_DEEP = ("deep_75", (75, 5.0, 72.5))                             # held-out depth at the deep end: depth only, same ranges
RERAISED_SHARE = 0.1       # of a group's solves; the extra ones replace limp-and-check solves


def expand(text):
    """A range in shorthand ("22+,A2s+,99-55,KJs-KTs,AJo:0.5") as {class: weight}."""
    out = {}

    def classes(tok):
        if "-" in tok:
            a, b = tok.split("-")
        elif tok.endswith("+"):
            a, b = tok[:-1], None
        else:
            return [tok]
        if a[0] == a[1]:                                         # pairs
            hi = RANKS.index(a[0]); lo = RANKS.index(b[0]) if b else 0
            lo, hi = sorted((lo, hi)) if b else (0, hi)
            return [RANKS[i] * 2 for i in range(lo, hi + 1)]
        top, kind = a[0], a[2]
        first = RANKS.index(a[1]); last = RANKS.index(b[1]) if b else RANKS.index(top) + 1
        first, last = sorted((first, last))
        return [top + RANKS[i] + kind for i in range(first, last + 1)]

    for tok in text.split(","):
        tok = tok.strip()
        if not tok:
            continue
        w = 1.0
        if ":" in tok:
            tok, w = tok.split(":"); w = float(w)
        for c in classes(tok):
            out[c] = w
    return out


def write_range(classes):
    return ",".join(k if w >= 0.995 else f"{k}:{w:.2f}" for k, w in classes.items() if w >= 0.005)


def nudge(text, rnd):
    """Every hand's weight multiplied by a random factor (about two thirds of them within 0.7x to 1.4x), never over 1."""
    return write_range({k: min(1.0, w * math.exp(rnd.gauss(0, NUDGE_SIGMA))) for k, w in expand(text).items()})


def flop_list(n, seed, avoid=()):
    """n flops of n different types, spread over the kinds of flop by the solver's own sweep list."""
    import pontiac
    got, types, s = [], set(avoid), seed
    while len(got) < n:
        for f in pontiac.sweep_flops(max(n, 25), seed=s)["list"]:
            t = C.flop_type(C.parse_board(f["flop"]))
            if t not in types and len(got) < n:
                types.add(t); got.append(f["flop"])
        s += 1
    return got


def sources(charts, rnd, n, held_depth=False):
    """n (source, line) picks: charts by turn, a line by the square root of its frequency; some deep stand-ins."""
    names = [HELD_DEPTH_CHART] if held_depth else [k for k in charts if k != HELD_DEPTH_CHART]
    n_deep = 0 if held_depth else round(n * DEEP_SHARE)
    picks = []
    for i in range(n - n_deep):
        ch = names[i % len(names)]
        lines = [l for l in charts[ch]["lines"] if l["freq"] >= MIN_FREQ]
        picks.append((ch, rnd.choices(lines, [math.sqrt(l["freq"]) for l in lines])[0]))
    if not held_depth:
        # re-raised pots (two raises before the flop) up to their share, taken from limp and check
        rr = lambda l: l["path"].count("raise") >= 2
        want = round(n * RERAISED_SHARE)
        swaps = [i for i, (ch, l) in enumerate(picks) if l["path"] == "SB limp > BB check" and any(rr(x) and x["freq"] >= MIN_FREQ for x in charts[ch]["lines"])]
        rnd.shuffle(swaps)
        while sum(rr(l) for _, l in picks) < want and swaps:
            i = swaps.pop(); ch = picks[i][0]
            lines = [l for l in charts[ch]["lines"] if rr(l) and l["freq"] >= MIN_FREQ]
            picks[i] = (ch, rnd.choices(lines, [math.sqrt(l["freq"]) for l in lines])[0])
    picks += [(list(DEEP)[i % len(DEEP)], None) for i in range(n_deep)]
    rnd.shuffle(picks)
    return picks


def build(charts, rnd, name, flop, src, line, split, run):
    if line is None:
        depth, pot, behind = HELD_DEEP[1] if src == HELD_DEEP[0] else DEEP[src]
        ranges = dict(STUDY1); path = "stand-in: button open, big blind call (study 1)"; nudged = rnd.random() < 0.8
    else:
        ch = charts[src]; depth, pot = ch["depth_bb"], line["pot_bb"]
        behind = round(ch["stack_bb"] - ch["ante"] - (pot - 2 * ch["ante"]) / 2, 4)
        ranges = {"SB": line["button_range"], "BB": line["big_blind_range"]}; path = line["path"]; nudged = rnd.random() < NUDGE_SHARE
    if nudged:
        ranges = {k: nudge(v, rnd) for k, v in ranges.items()}
    return {"players": ["BB", "SB"], "oop": "BB", "board": flop, "pot_bb": pot, "effective_stack_bb": behind, "ranges": ranges, **COMMON,
            "depth_bb": depth, "neural": {"run": run, "name": name, "split": split, "source": src, "line": path, "nudged": nudged,
                                          "flop_type": C.flop_type(C.parse_board(flop))}}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out"); ap.add_argument("--pool", type=int, default=250); ap.add_argument("--held-flop", type=int, default=40)
    ap.add_argument("--held-solve", type=int, default=20); ap.add_argument("--held-depth", type=int, default=30)
    ap.add_argument("--held-deep", type=int, default=10)
    ap.add_argument("--more", type=int, help="a later step: this many more pool solves"); ap.add_argument("--after", action="append", default=[])
    ap.add_argument("--seed", type=int, default=1208); ap.add_argument("--run", default="first25k")
    ap.add_argument("--limit-mb", type=float, default=10500); ap.add_argument("--no-estimate", action="store_true")
    a = ap.parse_args()
    out = Path(a.out); out.mkdir(parents=True, exist_ok=True)
    charts = json.loads((HERE / "chart_lines.json").read_text())
    rnd = random.Random(a.seed)
    if a.more:
        return more(a, charts, out)
    flops = flop_list(a.pool + a.held_flop, a.seed)
    rnd.shuffle(flops)
    pool_flops, heldflop_flops = flops[:a.pool], flops[a.pool:]
    spots = []
    pool_src = sources(charts, rnd, a.pool)
    for i, (flop, (src, line)) in enumerate(zip(pool_flops, pool_src)):
        spots.append(build(charts, rnd, f"p{i:03d}", flop, src, line, "train", a.run))
    for i, (flop, (src, line)) in enumerate(zip(heldflop_flops, sources(charts, rnd, a.held_flop))):
        spots.append(build(charts, rnd, f"f{i:03d}", flop, src, line, "held_flop", a.run))
    # held solves: a pool flop again, with a source and line the pool did not give that flop
    for i, k in enumerate(rnd.sample(range(a.pool), a.held_solve)):
        used = (pool_src[k][0], pool_src[k][1]["path"] if pool_src[k][1] else None)
        while True:
            src, line = sources(charts, rnd, 5)[0]
            if (src, line["path"] if line else None) != used:
                break
        spots.append(build(charts, rnd, f"s{i:03d}", pool_flops[k], src, line, "held_solve", a.run))
    depth_flops = flop_list(a.held_depth, a.seed + 500)
    for i, (flop, (src, line)) in enumerate(zip(depth_flops, sources(charts, rnd, a.held_depth, held_depth=True))):
        spots.append(build(charts, rnd, f"d{i:03d}", flop, src, line, "held_depth", a.run))
    for i, flop in enumerate(flop_list(a.held_deep, a.seed + 900)):
        spots.append(build(charts, rnd, f"e{i:03d}", flop, HELD_DEEP[0], None, "held_depth", a.run))
    finish(a, out, rnd, spots)


def more(a, charts, out):
    """More pool solves for a later step of the curve: same settings, never a held-out flop type."""
    before = [r for f in a.after for r in json.loads((Path(f) / "spots.json").read_text())]
    if not before:
        raise SystemExit("--more needs --after FOLDER, the earlier run's spots folder")
    start = 1 + max(int(r["name"][1:]) for r in before if r["name"][0] == "p")
    rnd = random.Random(a.seed * 100003 + start)
    held = {r["flop_type"] for r in before if r["split"] == "held_flop"}
    used = {r["flop_type"] for r in before}
    flops = flop_list(min(a.more, 1755 - len(used)), a.seed + start, avoid=used)          # flop types not seen yet, while there are any
    if len(flops) < a.more:
        flops += flop_list(a.more - len(flops), a.seed + start + 7, avoid=held)             # then pool types again, with new lines
    rnd.shuffle(flops)
    spots = [build(charts, rnd, f"p{start + i:04d}" if start + i > 999 else f"p{start + i:03d}", flop, src, line, "train", a.run)
             for i, (flop, (src, line)) in enumerate(zip(flops, sources(charts, rnd, a.more)))]
    finish(a, out, rnd, spots)


def finish(a, out, rnd, spots):
    rows = []
    for s in spots:
        name = s["neural"]["name"]; mb = None
        if not a.no_estimate:
            import pontiac
            s["max_memory_mb"] = a.limit_mb + 500
            mb = pontiac.estimate(s)["memory_mb_compressed"]
            if mb > a.limit_mb:
                raise SystemExit(f"{name} needs {mb:.0f} MB, over the limit of {a.limit_mb:.0f}; narrow its ranges")
        (out / f"{name}.json").write_text(json.dumps(s, indent=1))
        rows.append({"name": name, "memory_mb": mb, **{k: s[k] for k in ("board", "pot_bb", "effective_stack_bb", "depth_bb")}, **s["neural"]})
    rnd.shuffle(rows)                                         # a run stopped part way still holds a fair mix
    (out / "order.txt").write_text("\n".join(r["name"] for r in rows) + "\n")
    (out / "held.txt").write_text("\n".join(r["name"] for r in rows if r["split"] != "train") + "\n")
    (out / "spots.json").write_text(json.dumps(rows, indent=1))
    print(len(rows), "spots written to", out)


if __name__ == "__main__":
    main()
