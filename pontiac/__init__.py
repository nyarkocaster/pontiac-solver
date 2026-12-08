"""Pontiac Solver, headless.

    import pontiac
    result = pontiac.solve("examples/river_quick.json", save="spot.pontiac")
    node = pontiac.query("spot.pontiac", "river/BB_check/SB_bet0.5", hand="Qc9c")

`solve` takes a spot (a dict or the path of a JSON file) and returns the result as a dict.
`query` reads any node of a saved solve without solving again. See docs/HEADLESS.md.
"""
import json
import os
import subprocess
import tempfile
import time
from pathlib import Path

from ._binary import binary

__version__ = "0.15.0"
__all__ = ["solve", "sweep", "sweep_flops", "query", "pack", "info", "estimate", "pushfold", "pushfold3", "preflop", "icm", "version", "SolverError", "binary",
           "example", "examples", "guide", "selftest", "read_turn_export", "label_turns", "TurnExport"]


class SolverError(RuntimeError):
    """The solver rejected the request; the message says what to change."""


def _run(args, timeout=None, progress=False):
    proc = subprocess.run(
        [binary(), *args],
        stdout=subprocess.PIPE,
        stderr=None if progress else subprocess.DEVNULL,
        text=True,
        timeout=timeout,
    )
    try:
        data = json.loads(proc.stdout)
    except json.JSONDecodeError:
        raise SolverError(f"solver exited with code {proc.returncode} and no readable output") from None
    if isinstance(data, dict) and data.get("ok") is False:
        raise SolverError(data.get("error", "unknown error"))
    return data


def _spot_file(spot):
    """Returns (path, temporary?) for a spot given as a dict or a path."""
    if isinstance(spot, (str, os.PathLike)):
        return str(spot), False
    f = tempfile.NamedTemporaryFile("w", suffix=".json", delete=False)
    json.dump(spot, f)
    f.close()
    return f.name, True


def solve(spot, save=None, timeout=None, progress=False, library=None, export_turns=None, export_steps=None, export_keep=None, export_seed=None):
    """Solves a spot. `save`: file to keep the full solve in, for `query`.
    `library`: also write a library file (two-player flop spots): the flop strategy and values
    only, a few tens of kilobytes; `query` on it solves a turn again when a path asks for one.
    `timeout`: hard limit in seconds for the whole call (the spot's own `max_seconds`
    is the normal way to bound a solve; it keeps the result reached so far).
    `progress`: show the solver's progress lines.
    `export_turns`: a folder for turn-start training examples (two-player flop spots; see
    docs/TURN_EXPORT.md and `read_turn_export`). `export_steps`: True for steps 3, 10 and 30,
    or a list of step numbers, to also write the ranges at those steps of the solve.
    `export_keep`: keep only this many records, chosen at random (`export_seed`)."""
    path, temp = _spot_file(spot)
    try:
        args = ["solve", path]
        if export_turns:
            args += ["--export-turns", str(export_turns)]
            if export_steps is True:
                args += ["--export-steps"]
            elif export_steps:
                args += ["--export-steps", ",".join(str(int(x)) for x in export_steps)]
            if export_keep:
                args += ["--export-keep", str(int(export_keep))]
            if export_seed is not None:
                args += ["--export-seed", str(int(export_seed))]
        if save:
            args += ["--save", str(save)]
        if library:
            args += ["--library", str(library)]
        return _run(args, timeout=timeout, progress=progress)
    finally:
        if temp:
            os.unlink(path)


def query(saved, node, hand=None, detail="class", normal=False, accuracy=None, max_seconds=None, save_turn=None):
    """One node of a saved solve. `node` is a path such as
    "flop/BB_check/SB_bet0.33/BB_call/turn=7h". `hand` narrows the answer to one
    exact hand ("AhKd") or one hand class ("AKs"). `detail="combo"` lists every exact hand.
    `normal=True`: for a three-player solve saved with a lock or habit, read the
    normal solve instead of the locked one.

    `saved` may be a library file. A path on the flop is answered from the file. A path that goes
    past a turn card solves that turn (and its rivers) first, from the ranges the stored flop
    strategy leaves each player, and the answer gains `turn_solve`. `accuracy` (percent of the pot,
    default 0.1) and `max_seconds` (default 60) bound that solve; `save_turn` keeps it as an
    ordinary saved solve that starts on the turn, so further questions about it need no solving."""
    args = ["query", str(saved), "--node", node, "--detail", detail]
    if accuracy is not None:
        args += ["--accuracy", str(accuracy)]
    if max_seconds is not None:
        args += ["--max-seconds", str(max_seconds)]
    if save_turn:
        args += ["--save-turn", str(save_turn)]
    if hand:
        args += ["--hand", hand]
    if normal:
        args += ["--normal"]
    return _run(args)


def sweep(spot, flops=25, out_dir="sweep", seed=1, fresh=False, timeout=None, progress=False):
    """Solves one two-player flop spot over many flops. Each flop is kept as a library file in
    `out_dir` (for `query`), with `summary.json`, `summary.csv` and one row per flop.
    `flops`: "all" (every different flop, 1,755), a number (that many, spread over all flops in
    proportion to how often each comes), a list of flops, a file holding a list, or the folder
    of a finished sweep (the same flops and weights, to set two sweeps side by side). The spot's
    own `board` is ignored; its `max_seconds` and target apply to each flop. A spot with `habits`
    or `node_locks` is solved twice per flop, and each row gains `with_locks` (see HEADLESS.md).
    A sweep that was stopped carries on from the flops already in `out_dir`; `fresh=True`
    starts over. Returns the summary, with every row under "rows"."""
    path, temp = _spot_file(spot)
    try:
        if not isinstance(flops, (str, int, os.PathLike)):
            flops = ",".join(flops)
        args = ["sweep", path, "--flops", str(flops), "--out-dir", str(out_dir), "--seed", str(seed), "--rows"]
        if fresh:
            args.append("--fresh")
        return _run(args, timeout=timeout, progress=progress)
    finally:
        if temp:
            os.unlink(path)


def sweep_flops(flops=25, seed=1):
    """The flops `sweep` would solve for this choice, with what kind of flop each is. Solves nothing."""
    if not isinstance(flops, (str, int, os.PathLike)):
        flops = ",".join(flops)
    f = tempfile.NamedTemporaryFile("w", suffix=".json", delete=False)
    json.dump({"players": ["A", "B"]}, f)
    f.close()
    try:
        return _run(["sweep", f.name, "--flops", str(flops), "--seed", str(seed), "--list"])
    finally:
        os.unlink(f.name)


def pack(saved, library):
    """Makes a library file from a whole two-player flop solve saved earlier with `save`."""
    return _run(["pack", str(saved), "-o", str(library)])


def info(library):
    """What a library file holds (the spot, the bet tree, how it was solved), without unpacking it."""
    return _run(["info", str(library)])


def estimate(spot):
    """Memory needed for a spot, without solving it."""
    path, temp = _spot_file(spot)
    try:
        return _run(["estimate", path])
    finally:
        if temp:
            os.unlink(path)


def pushfold(stack_bb, small_blind=0.5, ante=0.0):
    """Heads-up push/fold equilibrium: the small blind moves all-in or folds, the big blind
    calls or folds. `stack_bb` is the shorter stack before the blinds are posted. Returns the
    two ranges as text (`jam_range`, `call_range`) and per hand class (`jam`, `call`, `classes`)."""
    return _run(["pushfold", "--stack", str(stack_bb), "--sb", str(small_blind), "--ante", str(ante)])


def preflop(stack_bb, open_sizes=(2.0,), limp=True, reraise=3.0, small_blind=0.5, ante=0.0, iterations=0, model=None):
    """Heads-up preflop with limps, raises, re-raises and all-ins. `stack_bb` is the shorter
    stack before blinds; `open_sizes` are the raise sizes the button may open to (big blinds).
    Returns `nodes` (every decision: `path`, `actions`, `freqs`, `strategy` per hand class),
    `lines` (each way to reach a flop, with both ranges for the postflop solver), EVs and
    `max_gain_bb`. All-in pots are exact; pots that see a flop are estimated (see `model_note`).
    `model` overrides the estimate: (position, initiative, playability, half_spr)."""
    args = ["preflop", "--stack", str(stack_bb), "--open", ",".join(str(x) for x in open_sizes),
            "--reraise", str(reraise), "--sb", str(small_blind), "--ante", str(ante)]
    if not limp:
        args.append("--no-limp")
    if iterations:
        args += ["--iterations", str(int(iterations))]
    if model:
        args += ["--model", ",".join(str(x) for x in model)]
    return _run(args)


def pushfold3(stacks_bb, payouts=None, others_bb=None, small_blind=0.5, ante=0.0, bb_ante=0.0, iterations=200):
    """Three-handed push/fold. `stacks_bb` is (button, small blind, big blind) before antes and
    blinds. With `payouts` (first prize first) players play for prize money (ICM) instead of chips;
    `others_bb` lists stacks of players still in the tournament but not in the hand. Returns six
    decisions (`btn_jam`, `sb_call`, `sb_jam`, `bb_call_btn`, `bb_call_sb`, `bb_call_both`), each
    with `pct`, `range`, and `freq` / `edge` per hand class."""
    join = lambda xs: ",".join(str(x) for x in (xs or []))
    args = ["pushfold", "--stacks", join(stacks_bb), "--sb", str(small_blind), "--ante", str(ante),
            "--bb-ante", str(bb_ante), "--iterations", str(iterations)]
    if payouts:
        args += ["--payouts", join(payouts)]
    if others_bb:
        args += ["--others", join(others_bb)]
    return _run(args)


def icm(stacks, payouts):
    """Prize-money value of tournament stacks (Independent Chip Model). Returns `prize_value`,
    `chip_share` and `prize_share`, one entry per stack."""
    return _run(["icm", "--stacks", ",".join(str(x) for x in stacks), "--payouts", ",".join(str(x) for x in payouts)])


class TurnExport:
    """A folder written by ``pontiac solve --export-turns``: turn-start training examples.

    ``header``   the index without its records: the spot, the solve, the conventions in words
    ``records``  one dict per record (board, path, pot_bb, behind_bb, first_to_act, line_reach,
                 kind, step, has_values, labelled, and ``label`` once ``label-turns`` has solved it)
    ``weights``  numpy array, shape (records, 2, 1326): each player's range arriving at the record,
                 player 0 the one out of position
    ``values``   same shape: the flop solve's own value of each hand in big blinds (finished
                 records only), NaN where there is none. See ``trusted``.
    ``labels``   same shape: each hand's value from ``label-turns``, NaN until labelled
    ``start_weights``  shape (2, 1326): both ranges at the start of the spot
    ``hands``    the 1,326 hand names in the files' fixed order, e.g. "2d2c"
    """

    def __init__(self, folder, writable=False):
        import numpy as np

        folder = Path(folder)
        index = json.loads((folder / "index.json").read_text())
        if index.get("format") != "pontiac-turn-export-2":
            raise SolverError(f"{folder} is not a pontiac turn export this version reads (pontiac-turn-export-2)")
        self.folder = folder
        self.records = index.pop("records")
        self.header = index
        labels = {}
        log = folder / "labels.jsonl"
        if log.exists():
            for line in log.read_text().splitlines():
                try:
                    row = json.loads(line)
                except ValueError:
                    continue
                labels[row.get("n")] = row
        for r in self.records:
            lab = labels.get(r["n"])
            r["labelled"] = lab is not None and "error" not in lab
            if lab is not None:
                r["label"] = lab
        n = len(self.records)
        data = np.memmap(folder / "turns.bin", dtype="<f4", mode="r+" if writable else "r", shape=(n, 6, 1326))
        self.weights = data[:, 0:2, :]
        self.values = data[:, 2:4, :]
        self.labels = data[:, 4:6, :]
        self.start_weights = np.fromfile(folder / "start.bin", dtype="<f4").reshape(2, 1326)
        ranks, suits = "23456789TJQKA", "cdhs"
        card = lambda c: ranks[c // 4] + suits[c % 4]
        self.hands = [card(hi) + card(lo) for lo in range(52) for hi in range(lo + 1, 52)]

    def __len__(self):
        return len(self.records)

    def facing(self, n):
        """For record ``n``: how much of the other player's range each hand can face (the other
        player's hands that share no card with it), shape (2, 1326), and the two ranges' joint
        mass. A range-weighted average must weight a hand by ``weights * facing``."""
        import numpy as np

        w = np.asarray(self.weights[n], dtype=np.float64)
        lo, hi = self._cards()
        out = np.zeros((2, 1326))
        for p in (0, 1):
            o = w[1 - p]
            per_card = np.bincount(lo, o, 52) + np.bincount(hi, o, 52)
            out[p] = o.sum() - per_card[lo] - per_card[hi] + o
        return out, float((w[0] * out[0]).sum())

    def trusted(self, n, share=0.05):
        """For a finished record: which hands' own values can be believed, shape (2, 1326) of
        True and False. A hand is trusted when its weight here is at least ``share`` of its
        starting weight; a hand that hardly ever takes the line has no real play after it in
        the flop solve, so its value there means little."""
        import numpy as np

        w = np.asarray(self.weights[n], dtype=np.float64)
        s = np.asarray(self.start_weights, dtype=np.float64)
        return (s > 0) & (w >= share * s) & np.isfinite(np.asarray(self.values[n]))

    def range_values(self, n, labels=False):
        """The two players' range-weighted values at record ``n`` in big blinds: the flop solve's
        own, or with ``labels=True`` the labelled ones (NaN if there are none). With no rake
        they add up to the record's ``pot_bb``."""
        import numpy as np

        w = np.asarray(self.weights[n], dtype=np.float64)
        v = np.asarray((self.labels if labels else self.values)[n], dtype=np.float64)
        f, mass = self.facing(n)
        if not mass > 0:
            return [float("nan")] * 2
        return [float(np.nansum(w[p] * f[p] * v[p]) / mass) if np.isfinite(v[p]).any() else float("nan") for p in (0, 1)]

    def _cards(self):
        import numpy as np

        if not hasattr(self, "_lo"):
            pairs = [(lo, hi) for lo in range(52) for hi in range(lo + 1, 52)]
            self._lo = np.array([a for a, _ in pairs]); self._hi = np.array([b for _, b in pairs])
        return self._lo, self._hi

    def __repr__(self):
        return f"TurnExport({str(self.folder)!r}, {len(self)} records, {self.header.get('records_by_kind')})"


def read_turn_export(folder):
    """Opens a turn export. See docs/TURN_EXPORT.md.

        ex = pontiac.read_turn_export("ex20")
        r = ex.records[0]; w = ex.weights[0]; v = ex.values[0]     # (2, 1326) each
    """
    return TurnExport(folder)


def label_turns(folder, kinds=None, jobs=None, accuracy=0.3, limit=None, floor=0.002, timeout=None, progress=False):
    """Solves records of a turn export as turn starts and writes each hand's value in as a label,
    beside any values the record already has.

    ``kinds``: "step", "step_average", "finished" or "all" (the default). ``floor``: every hand
    that shares no card with the board gets at least this share of the range's mean weight, so
    every hand has a value (0 for none). One single-threaded solve per core, ``jobs`` at a time
    (default: every core). Safe to stop and start again. Returns the run's summary."""
    args = ["label-turns", str(folder), "--accuracy", str(accuracy), "--floor", str(floor)]
    if kinds:
        args += ["--kinds", kinds if isinstance(kinds, str) else ",".join(kinds)]
    if jobs:
        args += ["--jobs", str(jobs)]
    if limit:
        args += ["--limit", str(limit)]
    return _run(args, timeout=timeout, progress=progress)


def version():
    """Version string of the solver program; the same string is in every result."""
    return subprocess.run([binary(), "version"], capture_output=True, text=True).stdout.strip()


# ---- shipped with the package: sample spots, the interface guide, a self-test ----

_DATA = Path(__file__).resolve().parent


def examples():
    """Names of the sample spots shipped with the package."""
    return sorted(p.stem for p in (_DATA / "examples").glob("*.json") if not p.stem.endswith(".expected"))


def example(name):
    """A sample spot as a dict, ready to edit and pass to `solve`. See `examples()` for the names."""
    path = _DATA / "examples" / f"{name}.json"
    if not path.exists():
        raise SolverError(f"no example called {name!r}; choose from {', '.join(examples())}")
    return json.loads(path.read_text())


def guide():
    """The interface reference (docs/HEADLESS.md) as text."""
    return (_DATA / "HEADLESS.md").read_text()


def selftest(full=False):
    """Checks that the solver runs correctly on this machine. Takes a few seconds; `full=True`
    adds a three-player solve and prize-money solves (under a minute on two cores).
    Returns {"ok": bool, "version": str, "checks": [{"name", "ok", "seconds", "detail"}]}."""
    checks = []

    def run(name, fn):
        t = time.time()
        try:
            detail = fn()
            checks.append({"name": name, "ok": True, "seconds": round(time.time() - t, 2), "detail": detail})
        except Exception as e:  # report every failure, never raise
            checks.append({"name": name, "ok": False, "seconds": round(time.time() - t, 2), "detail": f"{type(e).__name__}: {e}"})

    def near(a, b, tol, what):
        if abs(a - b) > tol:
            raise AssertionError(f"{what}: got {a}, expected {b}")

    def river():
        r = solve(example("river_quick"))
        want = json.loads((_DATA / "examples" / "river_quick.expected.json").read_text())
        for name, ev in want["ev_bb"].items():
            near(r["ev_bb"][name], ev, 0.02, f"EV of {name}")
        return f"EVs {r['ev_bb']}, {r['exploitability_pct']}% of the pot"

    def save_and_query():
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "spot.pontiac")
            r = solve(example("river_quick"), save=path)
            first = next(iter(r["nodes"]))
            q = query(path, first)
            near(q["range_ev_bb"], r["nodes"][first]["range_ev_bb"], 0.001, "queried EV")
        return f"node {first!r} read back from the saved solve"

    def push_fold():
        r = pushfold(10)
        near(r["jam_pct"], 0.583, 0.01, "10 bb heads-up all-in share")
        return "10 bb heads-up: 58% all-in"

    def prizes():
        v = icm([5000, 3000, 2000], [50, 30, 20])
        near(float(v["prize_value"][0]), 38.39, 0.02, "ICM value of the big stack")
        r = pushfold3([10, 10, 10], payouts=[50, 30, 20])
        near(r["decisions"][0]["pct"], 0.271, 0.01, "three-handed button all-in share")
        return "ICM 38.39 / 32.75 / 28.86; three-handed button all-in 27%"

    def three_players():
        spot = example("three_way_river")
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "three.pontiac")
            r = solve(spot, save=path)
            if r["exploitability_pct"] > spot["target_exploitability_pct"]:
                raise AssertionError(f"reached only {r['exploitability_pct']}%")
            first = next(iter(r["nodes"]))
            q = query(path, first)
            near(q["range_ev_bb"], r["nodes"][first]["range_ev_bb"], 0.001, "queried EV")
        return f"EVs {r['ev_bb']}; saved and read back"

    def prize_money_postflop():
        spot = example("icm_bubble_river")
        r = solve(spot)
        if not sum(r["ev_bb"].values()) < spot["pot_bb"]:
            raise AssertionError("prize-money EVs should add up to less than the pot")
        return f"prize pool shares {r['icm']['prize_pool_share_pct']}"

    try:
        ver = version()
    except Exception as e:
        return {"ok": False, "version": None, "checks": [{"name": "program runs", "ok": False, "seconds": 0, "detail": str(e)}]}
    run("two-player river solve matches the stored answer", river)
    run("save and query", save_and_query)
    run("heads-up push/fold", push_fold)
    run("prize-money (ICM) values and three-handed push/fold", prizes)
    if full:
        run("three-player river solve", three_players)
        run("prize-money postflop solve", prize_money_postflop)
    return {"ok": all(c["ok"] for c in checks), "version": ver, "checks": checks}
