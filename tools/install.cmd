@echo off
rem worldsmith by worldsmithh and the worldsmith contributors; see NOTICE.md.
setlocal
title Vidi Vice installer
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1" %*
set "RESULT=%ERRORLEVEL%"
echo.
if not "%RESULT%"=="0" echo Installer failed with exit code %RESULT%.
pause
exit /b %RESULT%
