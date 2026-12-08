@echo off
rem Example-making run for the network pilot, written by the network chat.
rem For every spot in spots\order.txt: one cheap flop solve with the turn export (100 records kept),
rem then a label solve for each kept record. At the end, 6 records of every held-out solve are
rem labelled a second time at 0.1%% of the pot.
rem Double-click to start. Safe to close and start again: finished work is skipped.
rem To stop cleanly between spots, make an empty file called STOP beside this file.
rem Needs beside this file: pontiac-np.exe (built from the branch neural-pilot) and the folder spots.
cd /d "%~dp0"
if not exist pontiac-np.exe goto missing
if not exist spots\order.txt goto missing
if not exist turns mkdir turns
set JOBS=%NUMBER_OF_PROCESSORS%
pontiac-np.exe version > turns\version.txt 2>&1
echo started %date% %time% >> turns\progress.txt
set N=0
for /f "usebackq" %%S in ("spots\order.txt") do call :one %%S
if exist STOP goto stopped
echo EXAMPLES DONE %date% %time% >> turns\progress.txt
for /f "usebackq" %%S in ("spots\held.txt") do call :second %%S
if exist STOP goto stopped
echo ALL DONE %date% %time% >> turns\progress.txt
echo All done. Tell the network chat.
pause
exit /b 0

:one
set /a N+=1
if exist STOP exit /b 0
if exist turns\%1\labels.done exit /b 0
if exist turns\%1.result.json goto label
rem an export folder left by a solve that was stopped part way is started again from nothing
if exist turns\%1 rmdir /s /q turns\%1
echo %1: flop solve ...
pontiac-np.exe solve spots\%1.json -o turns\%1.tmp.json --export-turns turns\%1 --export-steps --export-keep 100 --export-seed %N% > turns\%1.out.json 2> turns\%1.log
if errorlevel 1 (
  echo %date% %time% FAILED %1 >> turns\progress.txt
  exit /b 0
)
move /y turns\%1.tmp.json turns\%1.result.json >nul
echo %date% %time% solved %1 >> turns\progress.txt
:label
if not exist turns\%1\index.json exit /b 0
echo %1: labels ...
pontiac-np.exe label-turns turns\%1 --jobs %JOBS% > turns\%1.labels.json 2>> turns\%1.label.log
if errorlevel 1 (
  echo %date% %time% LABELS FAILED %1 >> turns\progress.txt
) else (
  echo done > turns\%1\labels.done
  echo %date% %time% labelled %1 >> turns\progress.txt
)
exit /b 0

:second
if exist STOP exit /b 0
if not exist turns\%1\labels.done exit /b 0
if exist turns\%1_b\labels.done exit /b 0
if exist turns\%1_b rmdir /s /q turns\%1_b
pontiac-np.exe copy-turns turns\%1 turns\%1_b --kinds all --count 6 > turns\%1_b.copy.json 2>&1
if errorlevel 1 (
  echo %date% %time% COPY FAILED %1 >> turns\progress.txt
  exit /b 0
)
echo %1: second labels at 0.1%% ...
pontiac-np.exe label-turns turns\%1_b --accuracy 0.1 --max-steps 6000 --jobs %JOBS% > turns\%1_b.labels.json 2>> turns\%1_b.label.log
if errorlevel 1 (
  echo %date% %time% SECOND LABELS FAILED %1 >> turns\progress.txt
) else (
  echo done > turns\%1_b\labels.done
  echo %date% %time% second labels %1 >> turns\progress.txt
)
exit /b 0

:stopped
echo STOPPED by the STOP file %date% %time% >> turns\progress.txt
echo Stopped. Remove the file STOP and start again to carry on.
pause
exit /b 0

:missing
echo pontiac-np.exe or the folder spots is not beside this file.
pause
exit /b 1
