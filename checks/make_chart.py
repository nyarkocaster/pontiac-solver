#!/usr/bin/env python3
"""Turns a finished preflop run file into a chart file for the app (app/src/assets/preflop/hu_<stack>bb[_noante][_rake].json).

    python3 checks/make_chart.py RUN.json OUT.json --stack 25 --rounds 20 --cost 0.0050 --solved 2026-12-06

The run file is kept as it is, apart from the round-by-round history, which is cut down to what the
page shows. A `chart` block is added: the stack as played (after the ante), the rounds, what the run's
own values say the strategy gives up over every decision, the best-reply figures, and the bet sizes
in words, read from the file's own decisions.
"""
import argparse, json, re, sys

def words(actions):
    a = [x for x in actions if x not in ("Fold", "Call", "Check")]
    out = [("limp" if x == "Limp" else "all-in" if x == "All-in" else x[0].lower() + x[1:]) for x in a]
    # "raise to 3", "raise to 6.5" -> "raise to 3 or 6.5"
    kinds = {}
    for x in out:
        m = re.match(r"(re-raise to|raise to) ([\d.]+)$", x)
        if m: kinds.setdefault(m.group(1), []).append(m.group(2))
    parts, seen = [], set()
    for x in out:
        m = re.match(r"(re-raise to|raise to) ([\d.]+)$", x)
        if m:
            if m.group(1) in seen: continue
            seen.add(m.group(1)); parts.append(f"{m.group(1)} {' or '.join(kinds[m.group(1)])}")
        else: parts.append(x)
    if len(parts) < 2: return parts[0] if parts else "no raise"
    return ", ".join(parts[:-1]) + (", or " if len(parts) > 2 or any(" or " in x for x in parts) else " or ") + parts[-1]

def sizes(nodes):
    by = {n["path"]: n for n in nodes}
    s = [f"Button: {words(by['']['actions'])}."]
    if "SB limp" in by: s.append(f"Big blind over a limp: {words(by['SB limp']['actions'])}.")
    opens = [p for p in by if re.fullmatch(r"SB raise [\d.]+", p)]
    for p in opens: s.append(f"Big blind over the raise{'' if len(opens) == 1 else ' to ' + p.split()[-1]}: {words(by[p]['actions'])}.")
    # later decisions that still have a raise smaller than all-in
    for n in nodes:
        if n["path"].count(">") >= 1 and any(re.match(r"(Re-raise|Raise) to", a) for a in n["actions"]):
            who = "Button" if n["player"].startswith("Small") else "Big blind"
            steps = [("a limp" if x.endswith("limp") else "an all-in" if x.endswith("all-in") else "a raise to " + x.split()[-1]) for x in n["path"].split(" > ")]
            s.append(f"{who} after {' and '.join(steps)}: {words(n['actions'])}.")
    return " ".join(s)

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("run"); ap.add_argument("out")
    ap.add_argument("--stack", type=float, required=True, help="stack in big blinds as the chart is named")
    ap.add_argument("--rounds", type=int, required=True)
    ap.add_argument("--cost", type=float, required=True, help="own-values cost over every decision, bb a hand")
    ap.add_argument("--mark", type=float, default=0.0088, help="the pass mark the run was held to")
    ap.add_argument("--solved", required=True, help="date the run finished")
    a = ap.parse_args()
    d = json.load(open(a.run))
    if not d.get("ok", True) or not d.get("nodes"): sys.exit("not a finished run file")
    flops = max((l.get("flops", 0) for p in d.get("accurate", []) for l in p.get("lines", [])), default=0)
    d["accurate"] = [{"pass": p["pass"], "root_actions": p["root_actions"], "root_freqs": p["root_freqs"]} for p in d.get("accurate", [])]
    if "settings" in d: d["settings"].pop("flop_list", None)
    d["chart"] = {"stack_bb": int(a.stack) if a.stack == int(a.stack) else a.stack, "flops_per_line": flops, "rounds": a.rounds, "own_cost_bb": a.cost, "pass_mark_bb": a.mark,
                  "best_reply_bb": d.get("best_reply_gain_bb"), "start_bb": d["stack_bb"], "solved": a.solved, "sizes": sizes(d["nodes"])}
    json.dump(d, open(a.out, "w"), separators=(",", ":"))
    print(a.out, d["chart"])

if __name__ == "__main__": main()
