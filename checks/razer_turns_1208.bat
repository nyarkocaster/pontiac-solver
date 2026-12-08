@echo off
rem One-night turn-export run for the network pilot (spec 1), written by the build chat on 2026-12-08.
rem 24 flop solves with the turn export, then about 200 label solves for each stack depth.
rem Double-click to start. Safe to close and double-click again later: finished work is skipped.
rem Everything it writes goes into the folder turns_1208 beside this file.
cd /d "%~dp0"
if not exist pontiac-np.exe goto missing
if not exist turns_1208\d020_lc1.json goto missing
tasklist 2>nul | find /i "pontiac-" >nul
if not errorlevel 1 (
  echo Another Pontiac run is already going on this laptop. Running both will slow each one down
  echo and the biggest solves here need several GB of memory.
  echo Press a key to start anyway, or close this window to wait.
  pause >nul
)
pontiac-np.exe version > turns_1208\version.txt 2>&1
echo started %date% %time% >> turns_1208\progress.txt
echo Part 1 of 2: 24 flop solves, smallest first. Progress is in turns_1208\progress.txt. Leave this window open.
set N=0
for %%S in (d050_s1 d050_s4 d050_s5 d050_s6 d050_s7 d050_s2 d050_s3 d100_s1 d100_s4 d100_s5 d100_s6 d100_s7 d020_rc1 d020_rc2 d020_rc4 d020_rc5 d100_s2 d100_s3 d020_rc3 d020_lc1 d020_lc2 d020_lc4 d020_lc5 d020_lc3) do call :solve %%S
echo SOLVED %date% %time% >> turns_1208\progress.txt
echo Part 2 of 2: label solves, eight at a time.
for %%S in (d020_lc1 d020_lc2 d020_lc3 d020_lc4 d020_lc5 d020_rc1 d020_rc2 d020_rc3 d020_rc4 d020_rc5) do call :label %%S 20
for %%S in (d050_s1 d050_s2 d050_s3 d050_s4 d050_s5 d050_s6 d050_s7 d100_s1 d100_s2 d100_s3 d100_s4 d100_s5 d100_s6 d100_s7) do call :label %%S 29
echo ALLDONE %date% %time% >> turns_1208\progress.txt
echo All done. Tell the build chat.
pause
exit /b 0

:solve
set /a N+=1
if exist turns_1208\%1.result.json exit /b 0
rem an export folder left by a run that was stopped part way is started again from nothing
if exist turns_1208\%1 rmdir /s /q turns_1208\%1
echo %1 ...
pontiac-np.exe solve turns_1208\%1.json -o turns_1208\%1.tmp.json --export-turns turns_1208\%1 --export-steps --export-keep 100 --export-seed %N% > turns_1208\%1.out.json 2> turns_1208\%1.log
if errorlevel 1 (
  echo %time% FAILED %1 >> turns_1208\progress.txt
) else (
  move /y turns_1208\%1.tmp.json turns_1208\%1.result.json >nul
  echo %time% solved %1 >> turns_1208\progress.txt
)
exit /b 0

:label
if not exist turns_1208\%1\index.json exit /b 0
if exist turns_1208\%1\labels.done exit /b 0
echo labels for %1 ...
pontiac-np.exe label-turns turns_1208\%1 --limit %2 --jobs 8 > turns_1208\%1.labels.json 2>> turns_1208\%1.label.log
if errorlevel 1 (
  echo %time% LABELS FAILED %1 >> turns_1208\progress.txt
) else (
  echo done > turns_1208\%1\labels.done
  echo %time% labelled %1 >> turns_1208\progress.txt
)
exit /b 0

:missing
echo pontiac-np.exe or the turns_1208 folder is not beside this file.
pause
exit /b 1
