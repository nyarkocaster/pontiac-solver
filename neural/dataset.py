"""Packs labelled turn exports into one training set, and reads it back.

    python3 -m neural.dataset pack OUT FOLDER [FOLDER ...] [--hold-depth 50] [--hold-flops 0.1] [--hold-solves 0.1]

A FOLDER is a turn export (docs/TURN_EXPORT.md) that `pontiac label-turns` has labelled, or a folder
of such folders. The packed set holds, per example:

    weights   (2, 1326)  the two ranges as exported (not rescaled, no floor), 32-bit
                         (16-bit would turn very small weights into 0)
    values    (2, 1326)  the label: each hand's value as a share of the pot at the turn start, 32-bit;
                         NaN where there is no value (the loss is masked there)
    equity    (2, 1326)  showdown equity against the other range, 16-bit (computed here)
    and one row of meta.json: board, pot_bb, behind_bb, kind, step, solve, flop type, depth, split.

Splits (spec 2 and the strategy chat's note of 8 December):
    held_depth   every example of one whole stack depth
    held_flop    every example of some whole flop types (suit swaps of a flop are one type)
    held_solve   every example of some whole flop solves
    train        the rest
An example is given to the first of these that applies, in that order. A solve whose spot file names
its split (the `neural` block written by neural/runs/make_spots.py) keeps that split instead.
"""
import argparse, json, hashlib, sys, time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import numpy as np

try:
    from . import cards as C
except ImportError:                      # run as a script
    import cards as C

# rows a record in turns.bin, and the row where the two rows of label values start
_LAYOUT = {"pontiac-turn-export-1": (4, 2), "pontiac-turn-export-2": (6, 4)}
MISSED_CAP = 0.02     # labels that missed their accuracy target are dropped only if at most this share at every depth


def _folders(paths):
    out = []
    for p in map(Path, paths):
        if (p / "index.json").exists():
            out.append(p)
        else:
            # NAME_b is a second-label copy of some of NAME's records (neural/tools/label_error.py), not more examples
            out += sorted(q.parent for q in p.glob("*/index.json") if not q.parent.name.endswith("_b"))
    return out


def _share(text, salt):
    """A fixed number in [0, 1) for a name, so the same solve or flop is always held out or always not."""
    return int(hashlib.sha256((salt + text).encode()).hexdigest()[:12], 16) / 16 ** 12


def _equity_job(args):
    board, w = args
    return C.turn_equity(board, w).astype(np.float16)


def pack(out, folders, hold_depth=None, hold_flops=0.1, hold_solves=0.1, allow_missed=False, jobs=2, seed="pilot"):
    out = Path(out); out.mkdir(parents=True, exist_ok=True)
    rows, W, V = [], [], []
    missed = {}                                   # depth -> [missed, labelled]
    for f in _folders(folders):
        index = json.loads((f / "index.json").read_text())
        fmt = index.get("format")
        if fmt not in _LAYOUT:
            raise SystemExit(f"{f} is not a turn export this code reads ({', '.join(_LAYOUT)})")
        n_rows, label_row = _LAYOUT[fmt]
        labels = {}
        if (f / "labels.jsonl").exists():
            for line in (f / "labels.jsonl").read_text().splitlines():
                try:
                    row = json.loads(line)
                except ValueError:
                    continue
                labels[row.get("n")] = row
        data = np.memmap(f / "turns.bin", dtype="<f4", mode="r").reshape(-1, n_rows, 1326)
        spot = index["spot"]
        depth = spot.get("depth_bb") or round(spot["effective_stack_bb"] + spot["pot_bb"] / 2, 1)
        flop = C.parse_board(spot["board"])[:3]
        tag = spot.get("neural") or {}              # written by neural/runs/make_spots.py
        for r in index["records"]:
            lab = labels.get(r["n"])
            if lab is None or "error" in lab:
                continue                           # not labelled: a finished record's own values are never used as labels
            m = missed.setdefault(depth, [0, 0]); m[1] += 1
            if not lab.get("met", True):
                m[0] += 1
            v = np.array(data[r["n"], label_row:label_row + 2], dtype=np.float32) / r["pot_bb"]
            if not np.isfinite(v).any():
                continue
            rows.append({"board": C.parse_board(r["board"]), "pot_bb": r["pot_bb"], "behind_bb": r["behind_bb"], "kind": r["kind"],
                         "step": r.get("step"), "line_reach": r["line_reach"], "solve": f.name, "flop_type": C.flop_type(flop),
                         "texture": C.flop_texture(flop), "depth": depth, "met": bool(lab.get("met", True)),
                         "label_seconds": lab.get("seconds"), "label_gain_pct": lab.get("gain_pct"), "floor": lab.get("floor"),
                         "accuracy_pct": lab.get("accuracy_pct"), "split": tag.get("split"), "source": tag.get("source"), "line": tag.get("line"),
                         "nudged": tag.get("nudged"), "from_n": r.get("from_n"), "n": r["n"]})
            W.append(np.array(data[r["n"], 0:2], dtype=np.float32)); V.append(v)
    if not rows:
        raise SystemExit("no labelled records found")
    report = {str(d): {"labelled": n, "missed": k, "share": round(k / n, 4)} for d, (k, n) in sorted(missed.items())}
    over = [d for d, (k, n) in missed.items() if k / n > MISSED_CAP]
    if over and not allow_missed:
        raise SystemExit(f"labels that missed their target are over {MISSED_CAP:.0%} at depth {over}: {report}. "
                         "These are to be labelled again with a higher step limit, not dropped (strategy chat, 8 December). "
                         "--allow-missed keeps them in, marked.")
    keep = [i for i, r in enumerate(rows) if r["met"] or over]
    rows = [rows[i] for i in keep]; W = np.stack([W[i] for i in keep]); V = np.stack([V[i] for i in keep])
    for r in rows:
        if r.get("split"):
            continue                                # the run's spot file said which split this solve belongs to
        if hold_depth is not None and abs(r["depth"] - hold_depth) < 1e-6:
            r["split"] = "held_depth"
        elif _share(r["flop_type"], seed + "flop") < hold_flops:
            r["split"] = "held_flop"
        elif _share(r["solve"], seed + "solve") < hold_solves:
            r["split"] = "held_solve"
        else:
            r["split"] = "train"
    t = time.time()
    with ProcessPoolExecutor(jobs) as ex:
        E = np.stack(list(ex.map(_equity_job, [(r["board"], w) for r, w in zip(rows, W)], chunksize=16)))
    np.save(out / "weights.npy", W); np.save(out / "values.npy", V); np.save(out / "equity.npy", E)
    splits = {}
    for r in rows:
        splits[r["split"]] = splits.get(r["split"], 0) + 1
    meta = {"format": "pontiac-turn-set-1", "examples": len(rows), "splits": splits, "missed_labels_by_depth": report,
            "missed_kept": bool(over), "hold_depth": hold_depth, "hold_flops": hold_flops, "hold_solves": hold_solves,
            "equity_seconds": round(time.time() - t, 1), "rows": rows}
    (out / "meta.json").write_text(json.dumps(meta))
    return {k: v for k, v in meta.items() if k != "rows"}


class TurnSet:
    """A packed set, opened without reading it all into memory."""

    def __init__(self, folder):
        folder = Path(folder)
        meta = json.loads((folder / "meta.json").read_text())
        self.rows = meta.pop("rows"); self.meta = meta
        self.weights = np.load(folder / "weights.npy", mmap_mode="r")
        self.values = np.load(folder / "values.npy", mmap_mode="r")
        self.equity = np.load(folder / "equity.npy", mmap_mode="r")
        self.board = np.array([r["board"] for r in self.rows], dtype=np.int64)
        self.pot = np.array([r["pot_bb"] for r in self.rows], dtype=np.float32)
        self.behind = np.array([r["behind_bb"] for r in self.rows], dtype=np.float32)

    def __len__(self):
        return len(self.rows)

    def indices(self, split):
        return np.array([i for i, r in enumerate(self.rows) if r["split"] == split], dtype=np.int64)

    def train_indices(self, limit=None, seed=0):
        """The training examples; with a limit, whole solves chosen at random until the limit is reached."""
        idx = self.indices("train")
        if limit is None or limit >= len(idx):
            return idx
        by = {}
        for i in idx:
            by.setdefault(self.rows[i]["solve"], []).append(i)
        names = sorted(by); np.random.default_rng(seed).shuffle(names)
        out = []
        for n in names:
            if len(out) >= limit:
                break
            out += by[n]
        return np.array(out[:limit], dtype=np.int64)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["pack"]); ap.add_argument("out"); ap.add_argument("folders", nargs="+")
    ap.add_argument("--hold-depth", type=float); ap.add_argument("--hold-flops", type=float, default=0.1)
    ap.add_argument("--hold-solves", type=float, default=0.1); ap.add_argument("--allow-missed", action="store_true")
    ap.add_argument("--jobs", type=int, default=2)
    a = ap.parse_args()
    print(json.dumps(pack(a.out, a.folders, a.hold_depth, a.hold_flops, a.hold_solves, a.allow_missed, a.jobs), indent=1))
