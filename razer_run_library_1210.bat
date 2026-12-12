@echo off
rem The first postflop library run: 24 heads-up spots, 50 flops each (written by the build chat on 2026-12-10).
rem Every flop is solved whole and kept as a small library file in library_1210\<spot>\.
rem Double-click to start. Close the window at any time to stop: every finished flop is kept, and
rem double-clicking again carries on with the flop that was being solved. It runs at low priority,
rem so the laptop stays usable, but a solve can hold up to 5 GB of memory while it runs.
cd /d "%~dp0"
rem the program: a copy of pontiac-np.exe (built 8 December; the same two-player engine as today's build), kept under its own name
if not exist pontiac-lib.exe if exist pontiac-np.exe copy /y pontiac-np.exe pontiac-lib.exe >nul
if not exist pontiac-lib.exe goto missing
if not exist library_1210\hu20a_raise.json goto missing
tasklist 2>nul | find /i "pontiac-" >nul
if not errorlevel 1 (
  echo Another Pontiac run is already going on this laptop. Running both will slow each one down
  echo and the bigger solves here need up to 5 GB of memory.
  echo Press a key to start anyway, or close this window to wait.
  pause >nul
)
pontiac-lib.exe version > library_1210\version.txt 2>&1
echo started %date% %time% >> library_1210\progress.txt
echo Library run: 24 spots, 50 flops each. Progress is in library_1210\progress.txt.
echo Close this window whenever you want the laptop back. Nothing finished is lost.
for %%S in (hu20a_raise hu20a_limp hu25a_raise hu25a_limp hu20a_limpraise hu25a_limpraise hu20a_3bet hu25a_3bet hu15a_limp hu15a_raise hu15a_limpraise hu15a_3bet hu20n_raise hu20n_limp hu25n_raise hu25n_limp hu15n_limp hu15n_raise hu20n_limpraise hu25n_limpraise hu15n_limpraise hu20n_3bet hu25n_3bet hu15n_3bet) do call :sweep %%S
echo ALLDONE %date% %time% >> library_1210\progress.txt
echo All 24 spots are done. Tell the build chat.
pause
exit /b 0

:sweep
if exist library_1210\%1\done.txt exit /b 0
echo %time% %1 ...
echo %date% %time% start %1 >> library_1210\progress.txt
start "" /low /b /wait pontiac-lib.exe sweep library_1210\%1.json --flops 50 --seed 1 --out-dir library_1210\%1 > library_1210\%1.out.json 2>> library_1210\%1.log
if errorlevel 1 (
  echo %date% %time% FAILED %1 >> library_1210\progress.txt
) else (
  echo done > library_1210\%1\done.txt
  echo %date% %time% done %1 >> library_1210\progress.txt
)
exit /b 0

:missing
echo pontiac-lib.exe or the library_1210 folder is not beside this file.
pause
exit /b 1
