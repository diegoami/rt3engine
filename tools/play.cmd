@echo off
rem Opens rt3engine's start screen: to play, to go on, to watch a win.
rem Double-click it. The first time, drop the folder of your Railroad
rem Tycoon 3 (the one with RT3.exe) on it instead: it is remembered.
rem A saved game of the original (.gms) that is dropped on it is looked
rem into, and a game can go on from it. The save itself is only read.
rem A recorded game (.rt3game, or a recording's folder) is shown.
rem This console holds the program's messages; it closes with the game.
setlocal
title rt3engine
set "GAME=%~dp0..\target\release\rt3play.exe"
if exist "%~dp0rt3play.exe" set "GAME=%~dp0rt3play.exe"
if not exist "%GAME%" (
  echo rt3play.exe is not built yet. In the repository's folder run:
  echo   cargo build --release -p rt3play
  pause
  exit /b 1
)
if "%~1"=="" (
  "%GAME%"
) else if /i "%~x1"==".gms" (
  "%GAME%" --save "%~1"
) else if /i "%~x1"==".rt3game" (
  "%GAME%" "%~1"
) else if exist "%~1\session.json" (
  "%GAME%" "%~1"
) else (
  "%GAME%" --path "%~1"
)
if errorlevel 1 pause
