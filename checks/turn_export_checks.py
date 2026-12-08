#!/usr/bin/env python3
"""Checks on a turn export (docs/TURN_EXPORT.md).

    python3 checks/turn_export_checks.py sums FOLDER
        every record: do the two players' range values add up to the pot (own values and labels)?
    python3 checks/turn_export_checks.py compare FOLDER [FOLDER ...]
        the round trip: finished records that have been labelled, their own values against the
        labels on the trusted hands; and the labelled values of untrusted hands beside their own
    python3 checks/turn_export_checks.py floors BASE OTHER [OTHER ...]
        the same records labelled with different floors (copies made with `pontiac copy-turns`):
        how far the in-range hands' values and the range value move against BASE
    python3 checks/turn_export_checks.py trust FOLDER [FOLDER ...]
        the share of hands whose own values are trusted in the finished records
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
    for name, lab in (("own values", False), ("labels", True)):
        rows = []
        for r in ex.records:
            if not (r["labelled"] if lab else r["has_values"]): continue
            a, b = ex.range_values(r["n"], labels=lab)
            rows.append((abs(a + b - r["pot_bb"]) / r["pot_bb"] * 100, r))
        if not rows: print(f"{name}: no records"); continue
        d = np.array([x for x, _ in rows]); worst = max(rows, key=lambda x: x[0])
        print(f"{name}: {len(rows)} records, the two range values against the pot: mean gap {d.mean():.4f}% of the pot, worst {d.max():.4f}% ({worst[1]['path']})")
    reach = {}
    for r in ex.records: reach[(r["kind"], r.get("step"))] = reach.get((r["kind"], r.get("step")), 0) + r["line_reach"]
    if not ex.header.get("sampled"):
        for k, v in sorted(reach.items(), key=str): print(f"  reach of all {k[0]}{'' if k[1] is None else ' step ' + str(k[1])} records together: {v:.4f}")


def _line_reach(ex):
    """How often each flop line is reached, all its turn cards together (from a whole export; a sampled one gives the reach of a single card times 45)."""
    out = {}
    whole = not ex.header.get("sampled") and not ex.header.get("copied_from")
    for r in ex.records:
        if r["kind"] != "finished": continue
        key = r["path"].rsplit("/", 1)[0]
        out[key] = out.get(key, 0) + r["line_reach"] if whole else max(out.get(key, 0), r["line_reach"] * 45)
    return out


def round_trip_rows(folder, share=0.05):
    ex = pontiac.read_turn_export(folder)
    lines = _line_reach(ex)
    rows = []
    for r in ex.records:
        if r["kind"] != "finished" or not r["labelled"]: continue
        n, pot = r["n"], r["pot_bb"]
        a, b = np.array(ex.range_values(n)), np.array(ex.range_values(n, labels=True))
        f, _ = ex.facing(n)
        w = np.asarray(ex.weights[n], dtype=np.float64); tr = ex.trusted(n, share)
        own, lab = np.asarray(ex.values[n], dtype=np.float64), np.asarray(ex.labels[n], dtype=np.float64)
        hand, un, cnt = [], [], [0, 0]
        for p in (0, 1):
            ok = tr[p] & np.isfinite(lab[p])
            k = w[p][ok] * f[p][ok]
            hand.append(float((k * np.abs(own[p][ok] - lab[p][ok])).sum() / k.sum() / pot * 100) if k.sum() > 0 else float("nan"))
            # hands of the starting range that hardly take this line: own value against label, each hand counted once
            u = (~tr[p]) & np.isfinite(own[p]) & np.isfinite(lab[p]) & (np.asarray(ex.start_weights[p]) > 0)
            if u.any(): un.append(float(np.abs(own[p][u] - lab[p][u]).mean() / pot * 100))
            cnt[0] += int(u.sum()); cnt[1] += int(tr[p].sum())
        rows.append({"path": r["path"], "reach": r["line_reach"], "line": lines.get(r["path"].rsplit("/", 1)[0], 0), "range": float(np.abs(a - b).max() / pot * 100), "hand": float(np.nanmean(hand)),
                     "untrusted": float(np.mean(un)) if un else float("nan"), "n_untrusted": cnt[0], "n_trusted": cnt[1], "label": r.get("label", {})})
    return rows


def describe(rows, out=print):
    def line(name, sel):
        if not sel: return out(f"  {name}: none")
        wt = np.array([x["reach"] for x in sel]); wt = wt / wt.sum()
        out(f"  {name}: {len(sel)} records | range value differs by {sum(w * x['range'] for w, x in zip(wt, sel)):.3f}% of the pot (reach-weighted), worst {max(x['range'] for x in sel):.3f}% | "
            f"a trusted hand's value differs by {np.nansum([w * x['hand'] for w, x in zip(wt, sel)]):.3f}% of the pot on average (reach-weighted), worst record {np.nanmax([x['hand'] for x in sel]):.3f}%")
    out(f"{len(rows)} finished records labelled as turn starts, the flop solve's own values against the labels:")
    line("all", rows)
    line("lines reached 1% of the time or more", [x for x in rows if x["line"] >= 0.01])
    line("lines reached under 1% of the time", [x for x in rows if x["line"] < 0.01])
    un = [x for x in rows if np.isfinite(x["untrusted"])]
    if un:
        tot_u, tot_t = sum(x["n_untrusted"] for x in rows), sum(x["n_trusted"] for x in rows)
        out(f"  untrusted hands (in the starting range, under 5% of their weight on the line): {tot_u} against {tot_t} trusted. Their own value differs from the label by {np.mean([x['untrusted'] for x in un]):.2f}% of the pot per hand on average, worst record {max(x['untrusted'] for x in un):.2f}%")
    secs = [x["label"].get("seconds", 0) for x in rows]
    fl = sorted({x["label"].get("floor") for x in rows})
    out(f"  label solves (floor {', '.join(str(x) for x in fl)}): {np.mean(secs):.1f} s mean, {max(secs):.1f} s worst, one core each; target missed in {sum(1 for x in rows if not x['label'].get('met'))}")


def compare(*folders):
    rows = [x for f in folders for x in round_trip_rows(f)]
    if not rows: return print("no finished records with labels to compare")
    describe(rows)


def floors(base, *others):
    b = pontiac.read_turn_export(base)
    fb = sorted({r["label"].get("floor") for r in b.records if r["labelled"]})
    for o in others:
        x = pontiac.read_turn_export(o)
        fo = sorted({r["label"].get("floor") for r in x.records if r["labelled"]})
        hand, rng, secs_b, secs_o = [], [], [], []
        for r in b.records:
            n = r["n"]; ro = x.records[n]
            if not (r["labelled"] and ro["labelled"]) or ro["path"] != r["path"]: continue
            pot = r["pot_bb"]; w = np.asarray(b.weights[n], dtype=np.float64); f, _ = b.facing(n)
            lb, lo = np.asarray(b.labels[n], dtype=np.float64), np.asarray(x.labels[n], dtype=np.float64)
            for p in (0, 1):
                ok = (w[p] > 0) & np.isfinite(lb[p]) & np.isfinite(lo[p]); k = w[p][ok] * f[p][ok]
                if k.sum() > 0: hand.append((k * np.abs(lb[p][ok] - lo[p][ok])).sum() / k.sum() / pot * 100)
            rng.append(np.abs(np.array(b.range_values(n, labels=True)) - np.array(x.range_values(n, labels=True))).max() / pot * 100)
            secs_b.append(r["label"]["seconds"]); secs_o.append(ro["label"]["seconds"])
        if not rng: print(f"floor {fo}: no records in common"); continue
        print(f"floor {fo} against floor {fb}, {len(rng)} records: an in-range hand's value moves {np.mean(hand):.3f}% of the pot on average (worst record and player {np.max(hand):.3f}%), the range value {np.mean(rng):.3f}% (worst {np.max(rng):.3f}%) | "
              f"label seconds {np.mean(secs_b):.1f} -> {np.mean(secs_o):.1f} mean, {np.max(secs_b):.1f} -> {np.max(secs_o):.1f} worst")


def trust_share(folder, share=0.05):
    """Of the hands of the starting ranges that share no card with the board, the part whose own value is trusted, over the finished records."""
    ex = pontiac.read_turn_export(folder)
    t = a = 0
    for r in ex.records:
        if r["kind"] != "finished": continue
        tr = ex.trusted(r["n"], share)
        t += int(tr.sum()); a += int(((np.asarray(ex.start_weights) > 0) & np.isfinite(np.asarray(ex.values[r["n"]]))).sum())
    return t, a


def trust(*folders):
    t = a = 0
    for f in folders:
        x, y = trust_share(f); t += x; a += y
    print(f"finished records of {len(folders)} export(s): {100 * t / max(a, 1):.1f}% of the starting ranges' hands have a trusted own value ({t} of {a})")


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
    {"sums": sums, "compare": compare, "floors": floors, "trust": trust, "same": same}[sys.argv[1]](*sys.argv[2:])
