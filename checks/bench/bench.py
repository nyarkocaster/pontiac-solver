"""Times the headless program on fixed spots for a fixed number of steps, per thread count, for one or more builds.
   python bench.py [--flop] name=path/to/pontiac [name=path ...]
Prints seconds a step and how much faster each thread count is than one thread."""
import json, os, subprocess, sys, tempfile
here = os.path.dirname(os.path.abspath(__file__))
args = [a for a in sys.argv[1:] if "=" in a]; flop = "--flop" in sys.argv
cores = os.cpu_count() or 4
counts = sorted({1, 2, 4, 8, 16, cores} & set(range(1, cores + 1)))
spots = [("three-player turn", "three_turn.json", counts), ("two-player flop", "two_flop.json", counts)] + ([("three-player flop", "three_flop.json", [cores])] if flop else [])
print(f"{cores} threads on this machine")
for title, file, ts in spots:
    spot = json.load(open(os.path.join(here, file)))
    print(f"\n{title} ({spot['max_iterations']} steps)\n{'build':14}" + "".join(f"{str(t) + ' thr':>12}" for t in ts) + "   speed-up at most threads")
    for a in args:
        name, exe = a.split("=", 1); row = []
        for t in ts:
            spot["threads"] = t
            with tempfile.TemporaryDirectory() as d:
                sp, out = os.path.join(d, "s.json"), os.path.join(d, "o.json"); json.dump(spot, open(sp, "w"))
                r = subprocess.run([exe, "solve", sp, "-o", out], capture_output=True, text=True)
                try: res = json.load(open(out)); row.append(res["runtime_seconds"] / max(1, res["iterations"]))
                except Exception: row.append(float("nan")); print("   failed:", (r.stderr or r.stdout)[-300:])
        print(f"{name:14}" + "".join(f"{x:11.3f}s" for x in row) + (f"   {row[0] / row[-1]:.1f}x" if len(row) > 1 else ""))
