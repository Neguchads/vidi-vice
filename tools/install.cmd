@echo off
rem Vidi Vice / worldsmith installer: copies worldsmith.dll and worldsmith\worldsmith_core.dll
rem into <launcher>\mods for Darner, VIctory, Larp, or a custom Vodka/Larp folder.
rem Usage: install.cmd [optional path to launcher folder]
setlocal enabledelayedexpansion
title Vidi Vice installer

set "DLL="
set "CORE="
if exist "%~dp0worldsmith.dll" set "DLL=%~dp0worldsmith.dll"
if not defined DLL if exist "%~dp0..\target\release\worldsmith.dll" set "DLL=%~dp0..\target\release\worldsmith.dll"
if exist "%~dp0worldsmith\worldsmith_core.dll" set "CORE=%~dp0worldsmith\worldsmith_core.dll"
if not defined CORE if exist "%~dp0worldsmith_core.dll" set "CORE=%~dp0worldsmith_core.dll"
if not defined CORE if exist "%~dp0..\target\release\worldsmith_core.dll" set "CORE=%~dp0..\target\release\worldsmith_core.dll"

echo.
echo   ==============================
echo     Vidi Vice installer
echo   ==============================
echo.
if not defined DLL (
  echo   worldsmith.dll was not found next to this script or in target\release.
  echo   Build with "cargo build --release --locked" or extract the release zip first.
  echo.
  pause
  exit /b 1
)
if not defined CORE (
  echo   worldsmith_core.dll was not found next to this script or in target\release.
  echo   Build with "cargo build --release --locked" or extract the release zip first.
  echo.
  pause
  exit /b 1
)

set "COUNT=0"
set "FAIL=0"

if not "%~1"=="" (
  call :mods "%~1" "Custom folder"
  goto :summary
)

if defined DARNER_HOME if /i not "%DARNER_HOME%"=="%LOCALAPPDATA%\darner" call :mods "%DARNER_HOME%" "Darner (DARNER_HOME)"
call :mods "%LOCALAPPDATA%\darner" "Darner"
call :mods "%USERPROFILE%\AppData\LocalLow\darner" "Darner (LocalLow)"
for /d %%F in ("%LOCALAPPDATA%\*victory") do call :mods "%%~fF" "%%~nxF"
if exist "%LOCALAPPDATA%\victory-side\" for /d %%F in ("%LOCALAPPDATA%\victory-side\*") do call :mods "%%~fF\victory" "VIctory fork %%~nxF"
call :mods "%LOCALAPPDATA%\larp" "Larp"

echo.
set /p "CUSTOM=  Vodka / custom launcher folder (or press Enter to skip): "
if not "!CUSTOM!"=="" call :mods "!CUSTOM:"=!" "Custom folder"

:summary
echo.
if "!COUNT!"=="0" (
  echo   No launcher folder was installed.
  echo   Pass your launcher folder:  install.cmd "C:\Games\Vodka"
  echo   Or copy worldsmith.dll and worldsmith\worldsmith_core.dll into ^<launcher^>\mods\
) else if not "!FAIL!"=="0" (
  echo   Some copies failed: close the game and the launcher, then run install.cmd again.
) else (
  echo   Done. Start the game and press F8 ^(or D-pad down on a controller^) to open the menu.
  echo   Tip for Vodka/Larp: rebind Open key to F4 in Menu ^> Keys if F8 toggles camera.
)
echo.
pause
exit /b 0

:mods
if not exist "%~1\" (
  echo   [!] Folder not found: %~1
  exit /b 0
)
set "H=%~1"
set "N=%~2"
if not exist "!H!\mods\worldsmith\" mkdir "!H!\mods\worldsmith" 2>nul
copy /y "%DLL%" "!H!\mods\worldsmith.dll" >nul 2>nul
set "E1=!errorlevel!"
copy /y "%CORE%" "!H!\mods\worldsmith\worldsmith_core.dll" >nul 2>nul
set "E2=!errorlevel!"
if not "!E1!"=="0" (
  echo   [!] Could not copy worldsmith.dll into !H!\mods ^(game still running?^)
  set /a FAIL+=1
) else if not "!E2!"=="0" (
  echo   [!] Could not copy worldsmith_core.dll into !H!\mods\worldsmith ^(game still running?^)
  set /a FAIL+=1
) else (
  echo   [OK] !N!: !H!\mods\worldsmith.dll + worldsmith\worldsmith_core.dll
  set /a COUNT+=1
)
exit /b 0
