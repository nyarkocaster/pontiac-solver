@echo off
rem First trainings of the network pilot on the first example run. Written by the network chat.
rem Run from the folder that holds "neural" (the unpacked neural-pilot branch):   neural\runs\train_first25k.cmd TURNS_FOLDER [THREADS]
rem TURNS_FOLDER is the example run's turns folder. THREADS (default 2) caps the processor use.
rem Safe to stop and start again: finished steps are skipped and a training carries on from its last pass.
setlocal
set TURNS=%~1
set TH=%2
if "%TH%"=="" set TH=2
if "%TURNS%"=="" goto usage
if not exist neural\train.py goto usage
if not exist pilot mkdir pilot
if not exist pilot\set_first25k\meta.json (
  echo packing ...
  python -m neural.dataset pack pilot\set_first25k "%TURNS%" --jobs %TH% > pilot\pack.json 2> pilot\pack.log
  if errorlevel 1 goto failed
)
python neural\tools\label_error.py "%TURNS%" > pilot\label_error.txt 2>&1
python neural\tools\run_report.py "%TURNS%" > pilot\run_report.txt 2>&1
for %%S in (small medium large) do for %%B in (none equity) do call :one %%S %%B "" %%S_%%B
call :one medium none --zero-sum medium_none_zs
call :one medium equity --zero-sum medium_equity_zs
python neural\tools\summary.py pilot\runs > pilot\summary.txt 2>&1
type pilot\summary.txt
echo TRAININGS DONE. Tell the network chat; the files it needs are in the folder pilot.
exit /b 0

:one
if exist pilot\runs\%4\report.json exit /b 0
echo training %4 ...
python -m neural.train pilot\set_first25k --out pilot\runs\%4 --size %1 --baseline %2 %~3 --epochs 100 --batch 256 --threads %TH% --resume > pilot\runs_%4.out 2>&1
if errorlevel 1 echo FAILED %4 >> pilot\failed.txt
exit /b 0

:failed
echo Packing failed; see pilot\pack.log
exit /b 1

:usage
echo Run from the folder that holds "neural":  neural\runs\train_first25k.cmd TURNS_FOLDER [THREADS]
exit /b 1
