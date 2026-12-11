@echo off
setlocal
title VCRR - Series S (Keyboard + Mouse)
set "VCRR_ROOT=%~dp0"
if "%VCRR_ROOT:~-1%"=="\" set "VCRR_ROOT=%VCRR_ROOT:~0,-1%"

if not exist "%VCRR_ROOT%\game-dir.txt" (
    echo ERROR: game-dir.txt not found!
    echo Please run 1-Select-Game-Folder.bat first to choose your game folder.
    pause
    exit /b 1
)

rem game-dir.txt is UTF-8 (written by 1-Select-Game-Folder.bat): read it with code page 65001, then restore.
set "VCRR_OLD_CP="
for /f "tokens=2 delims=:." %%c in ('chcp') do set /a "VCRR_OLD_CP=%%c"
chcp 65001 >nul
set /p "VCRR_GAME_DIR="<"%VCRR_ROOT%\game-dir.txt"
if defined VCRR_OLD_CP chcp %VCRR_OLD_CP% >nul
set "VCRR_GAME_DIR=%VCRR_GAME_DIR:"=%"
if "%VCRR_GAME_DIR:~-1%"=="\" set "VCRR_GAME_DIR=%VCRR_GAME_DIR:~0,-1%"
set "VCRR_GAME_EXE=%VCRR_GAME_DIR%\game_scarlett_master.exe"

if not exist "%VCRR_GAME_EXE%" (
    echo ERROR: game_scarlett_master.exe not found at:
    echo   %VCRR_GAME_EXE%
    echo Please re-run 1-Select-Game-Folder.bat and pick the correct folder.
    pause
    exit /b 1
)

if not exist "%VCRR_ROOT%\cache" mkdir "%VCRR_ROOT%\cache"
if not exist "%VCRR_ROOT%\data" mkdir "%VCRR_ROOT%\data"
if not exist "%VCRR_ROOT%\logs" mkdir "%VCRR_ROOT%\logs"
if not exist "%VCRR_ROOT%\mods" mkdir "%VCRR_ROOT%\mods"

set "VCRR_CACHE_DIR=%VCRR_ROOT%\cache"
set "VCRR_DATA_DIR=%VCRR_ROOT%\data"
set "VCRR_DLSS_PATH=%VCRR_ROOT%\bin\dlss"
set "VCRR_FSR_PATH=%VCRR_ROOT%\bin\fsr"
set "VCRR_SHADER_REPLACE=%VCRR_ROOT%\bin\shader-replace"
set "VCRR_CONTROLS=mnk"
set "VCRR_CONTROLS_INI=%VCRR_ROOT%\controls.ini"
set "VCRR_PROMPTS=keys"
set "VCRR_MOUSE_CAMERA=direct"
set "VCRR_KEYBOARD_DRIVING=1"
set "VCRR_VEHICLE_AUTO_CENTER=0"
set "VCRR_DISPLAY_MODE=borderless"
set "VCRR_PRELOAD_THREADS=high"

echo Starting Vcrr (Series S, Keyboard + Mouse)...
echo Game:     %VCRR_GAME_DIR%
echo Mode:     Keyboard + Mouse (PC key prompts, direct 1:1 mouse, keyboard driving)
echo Data:     %VCRR_DATA_DIR%
echo Cache:    %VCRR_CACHE_DIR%
echo In-game:  F10 = Settings, F9 = Overlay, F7 = 1st-Person, Alt+Enter = Fullscreen
echo.

pushd "%VCRR_ROOT%"
powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "$log = Join-Path (Join-Path $env:VCRR_ROOT 'logs') ('vcrr-seriess-kbm-{0:yyyyMMdd-HHmmss}.log' -f (Get-Date)); Write-Host ('Log: ' + $log); & (Join-Path $env:VCRR_ROOT 'bin\vcrr.exe') run $env:VCRR_GAME_EXE --console series-s --execute 2>&1 | Tee-Object -LiteralPath $log; exit $LASTEXITCODE"
set "RC=%ERRORLEVEL%"
popd
if not "%RC%"=="0" (
    echo.
    echo Vcrr ended with code %RC%. Bundling the logs for a bug report:
    "%VCRR_ROOT%\bin\vcrr.exe" zip-logs
    echo Attach the zip named above to your report. Review it for personal information first.
    pause
)
exit /b %RC%