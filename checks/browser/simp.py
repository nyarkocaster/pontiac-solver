import json, urllib.request, time
def call(cmd, **a):
    r = urllib.request.urlopen(urllib.request.Request(f"http://127.0.0.1:8765/{cmd}", data=json.dumps(a).encode(), method="POST"), timeout=3000); return json.loads(r.read().decode())
R1 = "22+,A2s+,K5s+,Q8s+,J8s+,T8s+,97s+,87s,76s,65s,A7o+,K9o+,QTo+,JTo"; R2 = "JJ-22,AQs-A2s,K7s+,Q8s+,J8s+,T8s+,97s+,86s+,75s+,65s,54s,AQo-A9o,KTo+,QTo+,JTo"
spec = {"oop_range": R2, "ip_range": R1, "board": "Ks7h2d9c", "pot": 60, "stack": 270, "oop_flop_bet": "33%", "ip_flop_bet": "33%, 75%", "turn_bet": "33%, 66%, 125%", "river_bet": "33%, 75%, 150%", "raise": "3x", "allin_threshold": 1.5, "accuracy_pct": 0.3, "max_iter": 2000, "leaks": [], "threads": 2, "low_memory": False, "freeze_rest": True, "confidence": 1}
t = time.time(); s = call("study_solve", spec=spec, slot=7); print("solve: %.2f%%, %d steps, %.0fs, EV %s, memory %.0f MB" % (s["base_expl_pct"], s["base_iters"], time.time() - t, [round(x, 2) for x in s["base_ev"]], s["memory_mb"]))
t = time.time(); rare = call("study_rare_lines", threshold=0.05, slot=7); print("rare lines under 5%%: %d, counted in %.1fs" % (len(rare), time.time() - t))
for r in rare[:8]: print("   ", r["edit"], "|", r["label"], "| player", r["player"], r["street"], "| used %.1f%% of the time, decision reached %.1f%%" % (r["used"] * 100, r["reached"] * 100))
spec2 = dict(spec, tree_edits=[r["edit"] for r in rare])
t = time.time(); s2 = call("study_solve", spec=spec2, slot=8); print("simpler tree: error %s | %.2f%%, %d steps, %.0fs, EV %s, memory %.0f MB" % (s2["error"], s2["base_expl_pct"], s2["base_iters"], time.time() - t, [round(x, 2) for x in s2["base_ev"]], s2["memory_mb"]))
print("   rare lines left in the simpler solve:", len(call("study_rare_lines", threshold=0.05, slot=8)))
t = time.time(); s3 = call("study_relock", spec=dict(spec, leaks=[{"player": 1, "street": "all", "effect": "round", "strength": 0.5}]), locks=[], slot=7)
print("in-position play rounded to one action a hand: error %s | locked nodes %d | %.0fs | EV normal %s, rounded %s -> costs %.2f chips of a 60 pot" % (s3["error"], s3["locked_nodes"], time.time() - t, [round(x, 2) for x in s3["base_ev"]], [round(x, 2) for x in s3["locked_ev"]], s3["base_ev"][1] - s3["locked_ev"][1]))
v = call("study_node", which="locked", history=[0], slot=7); g = [c for c in v["grid"] if c["weight"] > 0]
print("   after a check, rounded: share of hands playing one action only:", round(sum(1 for c in g if max(c["freqs"]) > 0.999) / len(g), 3))
call("slot_drop", slot=7); call("slot_drop", slot=8)
