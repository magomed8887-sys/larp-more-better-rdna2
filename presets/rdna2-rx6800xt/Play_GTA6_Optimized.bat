@echo off
setlocal
set "LMB_DIR=%~dp0"
if "%LMB_DIR:~-1%"=="\" set "LMB_DIR=%LMB_DIR:~0,-1%"

REM Укажите путь к game_scarlett_master.exe вашей копии игры:
set "GAME_EXE=D:\Games\GTA.6.Recomp-InsaneRamZes\Game\game_scarlett_master.exe"

set "LARP_CONFIG=%LMB_DIR%\lmb.toml"
set "LARP_DATA_DIR=%LMB_DIR%\data"
set "LARP_CACHE_DIR=%LMB_DIR%"

cd /d "%LMB_DIR%"
start "" "%LMB_DIR%\bin\larp.exe" run --console series-s --execute "%GAME_EXE%"
