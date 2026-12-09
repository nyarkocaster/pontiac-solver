@echo off
rem Pontiac job queue, version 2 (written by Claude, 2026-12-08, for the weeks nobody is at the machine).
rem
rem Same job files as pontiac_queue.bat: every 30 seconds it looks in runs\queue for the next *.job
rem file, in name order. A job file has three lines:
rem   1) a program in this folder whose name starts with "pontiac"   2) its arguments   3) its output file
rem It runs that program, waits, records start, finish and exit code in runs\queue\queue_log.txt,
rem renames the job to .done, and goes on. Anything not named pontiac*.exe is renamed .rejected.
rem
rem New in version 2:
rem   - After a restart, a job that was interrupted (left as .running) is put back as .job and run
rem     again. Chart jobs carry --resume, so they carry on from their last finished round.
rem   - Only one queue runs per folder: a second copy says so and closes.
rem   - If a pontiac program is already running (an older queue window is still open), it does not
rem     start: it says so and closes, so the same run is never started twice.
rem To stop it: close this window. To pause it without closing: create the file runs\queue\PAUSE.
cd /d "%~dp0"
if not exist runs\queue mkdir runs\queue
rem the lock file stays open for as long as the queue runs; a second copy cannot open it
2>nul ( 9>"runs\queue\queue.lock" call :main ) || ( echo Another Pontiac queue is already running in this folder. This window closes in 15 seconds. & timeout /t 15 /nobreak > nul )
exit /b

:main
title Pontiac job queue 2 (leave open)
if exist runs\queue\NOGUARD goto guarded
tasklist /fi "imagename eq pontiac-*" 2>nul | find /i "pontiac-" > nul && goto busy
tasklist /fi "imagename eq pontiac.exe" 2>nul | find /i "pontiac.exe" > nul && goto busy
:guarded
echo queue2 started %date% %time% >> runs\queue\queue_log.txt
echo Pontiac job queue 2 started %date% %time% > con
for %%F in (runs\queue\*.running) do (
  echo put back after a restart %date% %time% ^| %%~nF >> runs\queue\queue_log.txt
  echo put back after a restart: %%~nF > con
  ren "%%F" "%%~nF.job"
)
:loop
if exist runs\queue\PAUSE goto sleep
for /f "delims=" %%F in ('dir /b /on runs\queue\*.job 2^>nul') do (
  call :run "%%F"
  goto loop
)
:sleep
rem runs\queue\ONCE: stop when there is nothing left to run (used for testing this file)
if exist runs\queue\ONCE if not exist runs\queue\PAUSE exit /b 0
timeout /t 30 /nobreak > nul
goto loop

:busy
echo A Pontiac run is already going on this machine, so this queue is not starting. > con
echo Close the other queue window first if you mean to switch to this one. > con
echo queue2 not started, a run was already going %date% %time% >> runs\queue\queue_log.txt
timeout /t 20 /nobreak > nul
exit /b 0

:run
set "JOB=%~1"
set "NAME=%~n1"
set "EXE="
set "ARGS="
set "OUT="
< "runs\queue\%JOB%" (
  set /p EXE=
  set /p ARGS=
  set /p OUT=
)
echo %EXE%| findstr /b /i /r "pontiac[a-z0-9._-]*\.exe$" > nul
if errorlevel 1 goto reject
if not exist "%EXE%" goto reject
if "%OUT%"=="" goto reject
ren "runs\queue\%JOB%" "%NAME%.running"
echo started %date% %time% ^| %NAME% ^| %EXE% %ARGS% >> runs\queue\queue_log.txt
echo. > con
echo === %NAME%: %EXE% %ARGS% > con
"%EXE%" %ARGS% > "%OUT%" 2> con
echo finished %date% %time% ^| %NAME% ^| exit code %errorlevel% >> runs\queue\queue_log.txt
ren "runs\queue\%NAME%.running" "%NAME%.done"
goto :eof
:reject
echo rejected %date% %time% ^| %JOB% >> runs\queue\queue_log.txt
ren "runs\queue\%JOB%" "%NAME%.rejected"
goto :eof
