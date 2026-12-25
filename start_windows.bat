@echo off
setlocal
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0start_windows.ps1" %*
if errorlevel 1 (
    echo.
    echo [ERROR] Launch failed. See the details above.
    pause
)
