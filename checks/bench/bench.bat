@echo off
rem Times two builds of the headless program on this machine: the same spots, the same number of steps, at several
rem thread counts. About fifteen minutes. Results go to the "results" folder beside this file; nothing else is touched.
cd /d "%~dp0"
if not exist results mkdir results
echo started %date% %time% > results\log.txt
for %%S in (three_turn_t1 three_turn_t2 three_turn_t4 three_turn_t8 three_turn_t16 two_flop_t1 two_flop_t4 two_flop_t8 two_flop_t16 three_flop_t8 three_flop_t16) do (
  for %%B in (std mimalloc) do (
    echo %%S %%B
    pontiac-%%B.exe solve %%S.json -o results\%%S_%%B.json > nul 2> results\%%S_%%B_err.txt
    echo %%S %%B done %time% >> results\log.txt
  )
)
echo all done %date% %time% >> results\log.txt
echo Finished. The build chat reads the results folder.
pause
