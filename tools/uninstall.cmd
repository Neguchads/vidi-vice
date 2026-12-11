@echo off
rem Vidi Vice / worldsmith uninstaller: removes worldsmith.dll and worldsmith\worldsmith_core.dll
rem from every detected launcher folder or a custom Vodka/Larp folder.
rem Usage: uninstall.cmd [optional path to launcher folder]
setlocal enabledelayedexpansion
title Vidi Vice uninstaller
echo.
set "FOUND=0"

if not "%~1"=="" (
  call :mods "%~1"
  goto :done
)

if defined DARNER_HOME call :mods "%DARNER_HOME%"
call :mods "%LOCALAPPDATA%\darner"
call :mods "%USERPROFILE%\AppData\LocalLow\darner"
for /d %%F in ("%LOCALAPPDATA%\*victory") do call :mods "%%~fF"
if exist "%LOCALAPPDATA%\victory-side\" for /d %%F in ("%LOCALAPPDATA%\victory-side\*") do call :mods "%%~fF\victory"
call :mods "%LOCALAPPDATA%\larp"

set /p "CUSTOM=  Vodka / custom launcher folder to clean (or press Enter to skip): "
if not "!CUSTOM!"=="" call :mods "!CUSTOM:"=!"

:done
if "!FOUND!"=="0" echo   Vidi Vice / worldsmith is not installed in those folders.
echo.
echo   Settings, presets and log are kept in %LOCALAPPDATA%\worldsmith
echo   ^(delete that folder if you want a full wipe^).
echo.
pause
exit /b 0

:mods
set "H=%~1"
if not exist "!H!\mods\worldsmith.dll" if not exist "!H!\mods\worldsmith\worldsmith_core.dll" exit /b 0
if exist "!H!\mods\worldsmith.dll" (
  del /f "!H!\mods\worldsmith.dll" >nul 2>nul
  if exist "!H!\mods\worldsmith.dll" (
    echo   [!] Could not remove !H!\mods\worldsmith.dll ^(game still running?^)
  ) else (
    echo   [OK] Removed !H!\mods\worldsmith.dll
    set /a FOUND+=1
  )
)
if exist "!H!\mods\worldsmith\worldsmith_core.dll" (
  del /f "!H!\mods\worldsmith\worldsmith_core.dll" >nul 2>nul
  if exist "!H!\mods\worldsmith\worldsmith_core.dll" (
    echo   [!] Could not remove !H!\mods\worldsmith\worldsmith_core.dll ^(game still running?^)
  ) else (
    echo   [OK] Removed !H!\mods\worldsmith\worldsmith_core.dll
    set /a FOUND+=1
  )
)
rmdir "!H!\mods\worldsmith" >nul 2>nul
exit /b 0
