"""`python -m pontiac mcp`: Pontiac Solver as a Model Context Protocol server over stdin/stdout,
so an AI assistant (Claude and others) can run studies against the solver on this computer.

Nothing here needs a package beyond Python itself. Messages are JSON-RPC 2.0, one per line.
Long jobs (a big solve, a sweep over many flops) are started in the background and polled, so a
tool call never sits past a client's time limit.
"""
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

KNOWN_PROTOCOLS = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"]

INSTRUCTIONS = (
    "Pontiac Solver: a free no-limit hold'em solver running on this computer. "
    "Call `guide` first for the spot-file format, node paths and limits. "
    "A study across many flops: `sweep_flops` to see the list, `sweep_start` to solve it in the background, "
    "`job_status` until it is finished, `sweep_summary` for the per-flop table and averages, then `query` on single flops "
    "for hands and later streets. `study_prompts` holds ready-made study plans. "
    "Everything is in big blinds; frequencies, equity and shares are 0 to 1. "
    "Say how accurate each solve was (exploitability_pct) when reporting, and treat lines taken under 1% of the time as rough."
)

_jobs = {}
_jobs_lock = threading.Lock()


def _work_dir():
    d = Path(os.environ.get("PONTIAC_WORK", Path.home() / "pontiac-studies"))
    d.mkdir(parents=True, exist_ok=True)
    return d


def _path(name, must_exist=False):
    """A file or folder inside the work folder. Names from the assistant never leave it."""
    base = _work_dir().resolve()
    p = (base / str(name)).resolve()
    if p != base and base not in p.parents:
        raise ValueError(f"'{name}' is outside the work folder {base}")
    if must_exist and not p.exists():
        raise ValueError(f"'{name}' does not exist in {base}")
    return p


def _spot_path(spot):
    if isinstance(spot, dict):
        f = tempfile.NamedTemporaryFile("w", suffix=".json", delete=False, dir=_work_dir())
        json.dump(spot, f)
        f.close()
        return f.name, True
    return str(_path(spot, must_exist=True)), False


def _start(kind, args, out_dir=None, cleanup=None):
    from ._binary import binary
    job_id = f"{kind}-{int(time.time() * 1000) % 100000000}"
    log = _work_dir() / f"{job_id}.log"
    out = _work_dir() / f"{job_id}.out.json"
    proc = subprocess.Popen([binary(), *args], stdout=open(out, "w"), stderr=open(log, "w"))
    with _jobs_lock:
        _jobs[job_id] = {"proc": proc, "log": log, "out": out, "kind": kind, "started": time.time(), "out_dir": out_dir, "cleanup": cleanup}
    return job_id


def _job_status(job_id, wait_seconds=0):
    with _jobs_lock:
        j = _jobs.get(job_id)
    if not j:
        raise ValueError(f"no job '{job_id}' in this session; jobs: {sorted(_jobs)}")
    end = time.time() + max(0, min(float(wait_seconds or 0), 50))
    while j["proc"].poll() is None and time.time() < end:
        time.sleep(0.5)
    running = j["proc"].poll() is None
    try:
        tail = j["log"].read_text(errors="replace").strip().splitlines()[-3:]
    except OSError:
        tail = []
    r = {"job": job_id, "kind": j["kind"], "running": running, "seconds": round(time.time() - j["started"], 1), "progress": tail}
    if j["out_dir"]:
        rows = Path(j["out_dir"]) / "rows.jsonl"
        r["flops_finished"] = sum(1 for _ in open(rows)) if rows.exists() else 0
        r["folder"] = Path(j["out_dir"]).name
    if not running:
        if j["cleanup"]:
            try:
                os.unlink(j["cleanup"])
            except OSError:
                pass
            j["cleanup"] = None
        try:
            data = json.loads(j["out"].read_text())
        except (OSError, json.JSONDecodeError):
            data = {"ok": False, "error": f"the solver stopped with code {j['proc'].returncode} and no readable result"}
        if isinstance(data, dict) and data.get("ok") is False:
            r["error"] = data.get("error")
        elif j["kind"] == "sweep":
            r["result"] = {k: v for k, v in data.items() if k not in ("rows", "spot")}
            r["next"] = "sweep_summary for the per-flop rows; query for single flops"
        else:
            r["result"] = _trim_solve(data)
    return r


def _trim_solve(data):
    """A solve's result without the per-hand tables, which run to megabytes; `query` gives those."""
    if not isinstance(data, dict):
        return data
    out = {k: v for k, v in data.items() if k not in ("nodes", "normal", "spot")}
    nodes = data.get("nodes")
    if isinstance(nodes, dict):
        out["nodes"] = {path: {k: v for k, v in n.items() if k not in ("by_class", "by_combo")} for path, n in nodes.items() if isinstance(n, dict)}
        out["note"] = "per-hand tables left out here; ask `query` with a node path (and a hand) for them"
    return out


def _stop(job_id):
    with _jobs_lock:
        j = _jobs.get(job_id)
    if not j:
        raise ValueError(f"no job '{job_id}'")
    if j["proc"].poll() is None:
        j["proc"].terminate()
        return {"job": job_id, "stopped": True, "note": "a sweep keeps the flops it finished; sweep_start on the same folder carries on"}
    return {"job": job_id, "stopped": False, "note": "it had already finished"}


PROMPTS = {
    "continuation_bet_by_flop": (
        "Study how the pre-flop raiser should bet the flop across boards.\n"
        "1. Ask the user for the two ranges, stack and pot (or take them from a spot file), and build the spot with two flop sizes (0.33 and 0.75 of the pot).\n"
        "2. sweep_flops with 50 flops to see the spread; sweep_start; poll job_status until done.\n"
        "3. From sweep_summary: sort flops by how often the raiser bets; relate it to equity and to each side's share of hands at 75% equity or more; "
        "break it down by height, pairing, suits and connectedness.\n"
        "4. Pick the three flops that break the pattern most and query them (the checking range by hand class, and which size is used).\n"
        "5. Write the result as 5 to 8 rules a player can remember, each with the numbers behind it and one exception flop. Say what the study did not cover."
    ),
    "one_flop_in_depth": (
        "Study one flop thoroughly.\n"
        "1. solve_start the spot with a library file; job_status until done.\n"
        "2. query the first decision and the reply to a check and to each bet size, with detail by class.\n"
        "3. Group hands by what they do (value bets, bluffs, checks with strong hands, check-folds) and explain each group by blockers and equity.\n"
        "4. Query the three most common turn cards and the three that change the most (a card completing a flush or straight, an overcard, a paired board); note how the betting changes.\n"
        "5. Summarise as a plan for the hand: flop, good turns, bad turns."
    ),
    "exploit_a_habit": (
        "Find how to adjust to a player's habit.\n"
        "1. Solve the spot normally and note the baseline.\n"
        "2. Solve it again with `habits` (for example the caller folds too much to flop bets) or `node_locks` for an exact read; see the guide's node-locking section.\n"
        "3. Compare both: what changes in the first player's betting, which hand classes switch action, and how much value it adds in big blinds.\n"
        "4. Report the adjustment as two or three plain rules, and say how wrong the read can be before the adjustment starts to lose."
    ),
    "range_change_test": (
        "Test what a change of range does across flops.\n"
        "1. Sweep the same spot twice into two folders, once with each version of the range (for example with and without the suited aces in the three-bet range).\n"
        "2. Compare sweep_summary of both: betting frequency, equity and the share of very strong hands, overall and by kind of flop.\n"
        "3. List the kinds of flop where the change matters most and why."
    ),
}


def _tools():
    spot = {"description": "The spot: a JSON object in the spot-file format (see `guide`), or the name of a .json file in the work folder.", "anyOf": [{"type": "object"}, {"type": "string"}]}
    flops = {"description": "\"all\" (1,755 different flops), a number (that many, spread over all flops in proportion to how often each comes), or a list of flops like [\"Qh8c3h\", \"Ts7s2d\"].", "anyOf": [{"type": "string"}, {"type": "integer"}, {"type": "array", "items": {"type": "string"}}]}

    def t(name, desc, props=None, required=None):
        return {"name": name, "description": desc, "inputSchema": {"type": "object", "properties": props or {}, "required": required or []}}

    return [
        t("guide", "The headless guide: spot-file format, node paths, node locking, limits, how far to trust results. Read this before building a spot."),
        t("example_spot", "A sample spot file to edit. Without a name, lists the samples.", {"name": {"type": "string"}}),
        t("estimate", "Memory a spot needs, without solving. Check this before a big solve.", {"spot": spot}, ["spot"]),
        t("solve_start", "Starts solving one spot in the background and returns a job id for job_status. Keeps the flop as a library file (`library`, a .plib name in the work folder) so `query` can answer questions afterwards. River and small turn spots finish in seconds; wide flop spots take minutes and gigabytes.",
          {"spot": spot, "library": {"type": "string", "description": "Name for the library file, e.g. q83.plib (two-player flop spots)."}, "save": {"type": "string", "description": "Name for a whole saved solve (.pontiac); large. For turn and river spots."}}, ["spot"]),
        t("sweep_flops", "Lists the flops a sweep would solve, with what kind of flop each is. Solves nothing.", {"flops": flops, "seed": {"type": "integer"}}, ["flops"]),
        t("sweep_start", "Starts solving one two-player flop spot over many flops in the background. Each flop becomes a library file in `folder`. A stopped sweep carries on when started again with the same spot and folder. Time is flops times the time for one; try 3 flops first to learn the pace.",
          {"spot": spot, "flops": flops, "folder": {"type": "string", "description": "Folder name inside the work folder."}, "seed": {"type": "integer"}, "fresh": {"type": "boolean", "description": "Start over instead of carrying on."}}, ["spot", "flops", "folder"]),
        t("job_status", "Progress of a background job, and its result once finished. `wait_seconds` (up to 50) waits that long for it to finish before answering.", {"job": {"type": "string"}, "wait_seconds": {"type": "number"}}, ["job"]),
        t("job_stop", "Stops a background job.", {"job": {"type": "string"}}, ["job"]),
        t("sweep_summary", "The result of a sweep: averages over all flops and by kind of flop, and one row per flop (equity, value, share of each range at 75% equity or more, what each player does first). `rows`: false leaves the per-flop rows out.",
          {"folder": {"type": "string"}, "rows": {"type": "boolean"}}, ["folder"]),
        t("query", "One decision from a solved file: what the player does, by hand class or exact hand. `file` is a .plib or .pontiac in the work folder (for a sweep: folder/Qh8c3h.plib). `node` is a path like flop/BB_check/BTN_bet0.33/BB_call/turn=7h; on a library file a turn card is solved when asked for.",
          {"file": {"type": "string"}, "node": {"type": "string"}, "hand": {"type": "string", "description": "AhKd for one exact hand, AKs for a class."}, "detail": {"type": "string", "enum": ["class", "combo"]}}, ["file", "node"]),
        t("list_files", "Files and folders in the work folder."),
        t("pushfold", "Heads-up all-in-or-fold ranges for a stack in big blinds.", {"stack_bb": {"type": "number"}, "small_blind": {"type": "number"}, "ante": {"type": "number"}}, ["stack_bb"]),
        t("icm", "What each stack is worth in prize money (Independent Chip Model).", {"stacks": {"type": "array", "items": {"type": "number"}}, "payouts": {"type": "array", "items": {"type": "number"}}}, ["stacks", "payouts"]),
        t("study_prompts", "Ready-made study plans. Without a name, lists them.", {"name": {"type": "string"}}),
        t("version", "The solver's version."),
    ]


def _call(name, a):
    import pontiac
    if name == "guide":
        return pontiac.guide()
    if name == "version":
        return {"version": pontiac.version(), "work_folder": str(_work_dir())}
    if name == "example_spot":
        return pontiac.example(a["name"]) if a.get("name") else {"samples": pontiac.examples()}
    if name == "estimate":
        return pontiac.estimate(a["spot"] if isinstance(a["spot"], dict) else str(_path(a["spot"], True)))
    if name == "solve_start":
        path, temp = _spot_path(a["spot"])
        args = ["solve", path]
        if a.get("library"):
            args += ["--library", str(_path(a["library"]))]
        if a.get("save"):
            args += ["--save", str(_path(a["save"]))]
        return {"job": _start("solve", args, cleanup=path if temp else None), "next": "job_status with this job id"}
    if name == "sweep_flops":
        return pontiac.sweep_flops(a["flops"], seed=a.get("seed", 1))
    if name == "sweep_start":
        path, temp = _spot_path(a["spot"])
        fl = a["flops"]
        if isinstance(fl, list):
            fl = ",".join(fl)
        folder = _path(a["folder"])
        args = ["sweep", path, "--flops", str(fl), "--out-dir", str(folder), "--seed", str(a.get("seed", 1))]
        if a.get("fresh"):
            args.append("--fresh")
        return {"job": _start("sweep", args, out_dir=str(folder), cleanup=path if temp else None), "folder": folder.name, "next": "job_status with this job id"}
    if name == "job_status":
        return _job_status(a["job"], a.get("wait_seconds", 0))
    if name == "job_stop":
        return _stop(a["job"])
    if name == "sweep_summary":
        f = _path(a["folder"], True) / "summary.json"
        if not f.exists():
            raise ValueError("no summary yet: the sweep has not finished (job_status), or was stopped; start it again to carry on")
        data = json.loads(f.read_text())
        data.pop("spot", None)
        if a.get("rows") is False:
            data.pop("rows", None)
        return data
    if name == "query":
        return pontiac.query(_path(a["file"], True), a["node"], hand=a.get("hand"), detail=a.get("detail", "class"))
    if name == "list_files":
        base = _work_dir()
        out = []
        for p in sorted(base.iterdir()):
            if p.is_dir():
                out.append({"folder": p.name, "flops": len(list(p.glob("*.plib"))), "has_summary": (p / "summary.json").exists()})
            elif p.suffix in (".plib", ".pontiac", ".json") and not p.name.endswith(".out.json"):
                out.append({"file": p.name, "bytes": p.stat().st_size})
        return {"work_folder": str(base), "contents": out}
    if name == "pushfold":
        return pontiac.pushfold(a["stack_bb"], small_blind=a.get("small_blind", 0.5), ante=a.get("ante", 0.0))
    if name == "icm":
        return pontiac.icm(a["stacks"], a["payouts"])
    if name == "study_prompts":
        if a.get("name"):
            if a["name"] not in PROMPTS:
                raise ValueError(f"no study plan '{a['name']}'; there are: {sorted(PROMPTS)}")
            return PROMPTS[a["name"]]
        return {"plans": {k: v.split("\n")[0] for k, v in PROMPTS.items()}}
    raise ValueError(f"unknown tool '{name}'")


def handle(msg):
    """Answers one JSON-RPC message; returns None for notifications."""
    mid, method, params = msg.get("id"), msg.get("method"), msg.get("params") or {}
    if mid is None:
        return None
    def ok(result):
        return {"jsonrpc": "2.0", "id": mid, "result": result}
    if method == "initialize":
        import pontiac
        asked = params.get("protocolVersion")
        return ok({"protocolVersion": asked if asked in KNOWN_PROTOCOLS else KNOWN_PROTOCOLS[0], "capabilities": {"tools": {}, "prompts": {}},
                   "serverInfo": {"name": "pontiac-solver", "version": pontiac.__version__}, "instructions": INSTRUCTIONS})
    if method == "ping":
        return ok({})
    if method == "tools/list":
        return ok({"tools": _tools()})
    if method == "prompts/list":
        return ok({"prompts": [{"name": k, "description": v.split("\n")[0]} for k, v in PROMPTS.items()]})
    if method == "prompts/get":
        text = PROMPTS.get(params.get("name"))
        if text is None:
            return {"jsonrpc": "2.0", "id": mid, "error": {"code": -32602, "message": "unknown prompt"}}
        return ok({"description": text.split("\n")[0], "messages": [{"role": "user", "content": {"type": "text", "text": text}}]})
    if method == "tools/call":
        try:
            name, args = params.get("name"), params.get("arguments") or {}
            # say which argument is missing or misnamed in the tool's own words, not as a Python error
            schema = next((t["inputSchema"] for t in _tools() if t["name"] == name), None)
            if schema is not None:
                known = list(schema["properties"])
                missing = [r for r in schema["required"] if r not in args]
                extra = [k for k in args if k not in known]
                if missing:
                    raise ValueError(f"{name} needs {', '.join('`' + m + '`' for m in missing)}"
                                     + (f"; it was given {', '.join('`' + k + '`' for k in args)}" if args else "")
                                     + f". Its arguments are: {', '.join(known) or 'none'}.")
                if extra:
                    raise ValueError(f"{name} has no argument {', '.join('`' + k + '`' for k in extra)}. Its arguments are: {', '.join(known) or 'none'}.")
            result = _call(name, args)
            text = result if isinstance(result, str) else json.dumps(result)
            return ok({"content": [{"type": "text", "text": text}], "isError": False})
        except Exception as e:  # the assistant should see what to change, not a broken connection
            text = str(e) if isinstance(e, ValueError) or type(e).__name__ == "SolverError" else f"{type(e).__name__}: {e}"
            return ok({"content": [{"type": "text", "text": text}], "isError": True})
    return {"jsonrpc": "2.0", "id": mid, "error": {"code": -32601, "message": f"method not found: {method}"}}


def serve(stdin=None, stdout=None):
    stdin, stdout = stdin or sys.stdin, stdout or sys.stdout
    for line in stdin:
        line = line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            stdout.write(json.dumps({"jsonrpc": "2.0", "id": None, "error": {"code": -32700, "message": "parse error"}}) + "\n")
            stdout.flush()
            continue
        for m in (msg if isinstance(msg, list) else [msg]):
            r = handle(m) if isinstance(m, dict) else None
            if r is not None:
                stdout.write(json.dumps(r) + "\n")
                stdout.flush()
    with _jobs_lock:
        for j in _jobs.values():
            if j["proc"].poll() is None:
                j["proc"].terminate()
