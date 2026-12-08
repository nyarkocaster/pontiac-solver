import json, urllib.request, time
def call(cmd, **a):
    r = urllib.request.urlopen(urllib.request.Request(f"http://127.0.0.1:8765/{cmd}", data=json.dumps(a).encode(), method="POST"), timeout=3000)
    t = r.read().decode()
    try: return json.loads(t)
    except Exception: return t
R1 = "22+,A2s+,K5s+,Q8s+,J8s+,T8s+,97s+,87s,76s,65s,A7o+,K9o+,QTo+,JTo"
R2 = "JJ-22,AQs-A2s,K7s+,Q8s+,J8s+,T8s+,97s+,86s+,75s+,65s,54s,AQo-A9o,KTo+,QTo+,JTo"
def spec(acc, mx=2000): return {"oop_range": R2, "ip_range": R1, "board": "Ks7h2d", "pot": 60, "stack": 270, "oop_flop_bet": "33%", "ip_flop_bet": "33%, 75%", "turn_bet": "66%", "river_bet": "75%", "raise": "3x", "allin_threshold": 1.5, "accuracy_pct": acc, "max_iter": mx, "leaks": [], "threads": 2, "low_memory": False, "freeze_rest": True, "confidence": 1}
def freqs(h): v = call("study_node", which="base", history=h); return [round(x, 4) for x in v["action_freqs"]], [round(x, 3) for x in v["ev"]]
t = time.time(); s = call("study_solve", spec=spec(2.0)); print("A: solve to 2%% -> expl %.3f iters %s can_continue %s stopped %s  %.0fs" % (s["base_expl_pct"], s["base_iters"], s["can_continue"], s["stopped"], time.time() - t))
print("   root", freqs([]), "after check", freqs([0]))
t = time.time(); s2 = call("study_continue", spec=spec(2.0), accuracyPct=0.3, moreIters=5000); print("B: continue to 0.3%% -> expl %.3f iters %s err %s  %.0fs" % (s2["base_expl_pct"], s2["base_iters"], s2["error"], time.time() - t))
fb = (freqs([]), freqs([0])); print("   root", fb[0], "after check", fb[1])
s3 = call("study_continue", spec=spec(2.0), accuracyPct=0.15, moreIters=5000); print("C: continue again to 0.15%% -> expl %.3f iters %s" % (s3["base_expl_pct"], s3["base_iters"]))
fc = (freqs([]), freqs([0]))
t = time.time(); s4 = call("study_solve", spec=spec(0.15)); print("D: fresh solve to 0.15%% -> expl %.3f iters %s  %.0fs" % (s4["base_expl_pct"], s4["base_iters"], time.time() - t))
fd = (freqs([]), freqs([0])); print("   C root", fc[0], "after check", fc[1]); print("   D root", fd[0], "after check", fd[1])
print("   largest frequency gap C vs D:", max(abs(a - b) for x, y in zip(fc, fd) for a, b in zip(x[0], y[0])), "| EV gap:", max(abs(a - b) for x, y in zip(fc, fd) for a, b in zip(x[1], y[1])))
