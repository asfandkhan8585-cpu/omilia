@echo off
setlocal
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\start-manual-verification.ps1" %*
set "omilia_exit=%errorlevel%"
if not "%omilia_exit%"=="0" (
    echo.
    echo Omilia could not start. Read the message above.
    if "%~1"=="" pause
)
exit /b %omilia_exit%
