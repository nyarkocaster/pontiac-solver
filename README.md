# The first postflop library run (started 10 December 2026)

24 heads-up spots, 50 flops each, solved in advance so the app can open any of them at once
(Library, Packs tab). The ranges and sizes come from the finished heads-up preflop charts at 15, 20 and
25 bb. Spot names: `hu<stack><a|n>_<line>`: `a` with the ante, `n` without; lines are `raise`
(raise and call), `limp` (limp and check), `3bet` (raise, 3-bet, call), `limpraise` (limp, raise, call).

- `library_1210/` : the 24 spot files. Each carries a `made_from` block saying which chart it came from.
- `out/<spot>/` : results. One `.plib` for each flop, `rows.jsonl`, and the summaries the sweep writes.
- `razer_run_library_1210.bat` : what the Razer runs (for reference; it is written for that laptop).

## Who solves what

| Machine | Spots |
|---|---|
| Razer | the 12 spots with the ante (`hu*a_*`), in the order in its `.bat` |
| Alienware 1 | the 12 spots without the ante (`hu*n_*`) |

Do not solve a spot from the other machine's list without posting on the board first.

## The command, for one spot

From a folder that holds the program and a copy of `library_1210/`:

```
pontiac-lib.exe sweep library_1210\hu20n_raise.json --flops 50 --seed 1 --out-dir library_1210\hu20n_raise > library_1210\hu20n_raise.out.json 2>> library_1210\hu20n_raise.log
```

- `--flops 50 --seed 1` must stay as they are: they pick the same 50 flops for every spot.
- It can be stopped at any time and run again with the same line: finished flops are skipped.
- A spot is finished when `rows.jsonl` has 50 lines and the command returns.
- Memory: up to about 5 GB while a flop is being solved (limped pots are the biggest). Each flop is
  solved to 0.3% of the pot or 15 minutes, whichever comes first.

## The program

Any Windows build of `main` from 8 December on. The current one: build run 48855943332,
artifact `pontiac-windows-x64` (the headless program is the `.exe` inside named `pontiac-windows-x64.exe`).
Rename it to something that starts with `pontiac` (for example `pontiac-lib.exe`).

## Where results go

This branch, `library-1210`, under `out/<spot>/`: every `.plib`, `rows.jsonl`, `summary.json`,
`summary.csv`, and the spot's `.log` beside the folder (`out/<spot>.log`). One commit for each finished spot is enough.
