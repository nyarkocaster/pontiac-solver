# Run states

Saved states of preflop runs, passed between machines. Not part of the program.

- `O_round2.resume`: run O on the Razer after round 2 (64 flops, preflop-2 d05b0cd, --relative-floor --floor-share 0.05 --smooth-thin, big blind sizes 3 and 6.5 over a limp, 5 and 7.5 over the raise). Use with `--start-from`.
- `O_round2_20bb.json`: the same round's result file (strategy per hand at every decision).
- `O_round3.resume`, `O_round3_20bb.json`: run O after round 3 (resumed on the Razer 12:27 am 2026-11-30).
- `O_round10.resume`, `O_round10_20bb.json`: run O after round 10 (about 2:55 pm Central 2026-11-30): button 1.9 / 68.8 / 27.6 / 1.7.
- `S25_round10_25bb.json`, `S25_round10.resume`, `S25_final_25bb.json`: run S25 (25 bb chart run, 64 flops, from the simple model, preflop-2 bbeb9d2, O's settings at --stack 25.125) settled after round 10 (about 10:45 pm Central 2026-12-01): button 2.3 / 60.1 / 37.5 / 0.1. `S25_final_25bb.json` is the program's final result file (`S25_final.json` on Alienware 3).
