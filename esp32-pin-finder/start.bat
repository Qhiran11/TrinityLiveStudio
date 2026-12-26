@echo off
setlocal
title ESP32 Pin Finder - Interactive Relay Discovery Studio
cd /d "%~dp0"

echo ========================================================
echo   ESP32 Pin Finder - Interactive Relay Discovery Studio
echo ========================================================
echo.

where python >nul 2>&1
if %errorlevel%==0 (
    python server.py
    goto :done
)

where py >nul 2>&1
if %errorlevel%==0 (
    py -3 server.py
    goto :done
)

echo [ERROR] Python 3 tidak ditemukan di PATH.
echo Silakan install Python 3 dari https://www.python.org/downloads/
echo atau jalankan folder "web" lewat server lokal lainnya.
echo.
pause
exit /b 1

:done
if not %errorlevel%==0 (
    echo.
    echo [INFO] Server berhenti dengan kode %errorlevel%.
    pause
)
endlocal
