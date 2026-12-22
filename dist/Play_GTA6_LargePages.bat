@echo off
setlocal
set "LMB_DIR=%~dp0"
if "%LMB_DIR:~-1%"=="\" set "LMB_DIR=%LMB_DIR:~0,-1%"
powershell -NoProfile -ExecutionPolicy Bypass -File "%LMB_DIR%\bin\launch_game.ps1" -Dir "%LMB_DIR%" -LargePages 1
