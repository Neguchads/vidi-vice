@echo off
rem Vidi Vice / worldsmith installer: copies the release DLL or source-build files into <launcher>\mods.
rem Release layout has worldsmith.dll with its core embedded. Source builds may also provide worldsmith_core.dll.
rem Usage: install.cmd [optional path to launcher folder]
setlocal DisableDelayedExpansion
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
if not defined CORE echo   Release layout detected: the core is embedded; only worldsmith.dll will be copied.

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
if not "%CUSTOM%"=="" call :mods "%CUSTOM%" "Custom folder"

:summary
echo.
if "%COUNT%"=="0" echo   No launcher folder was installed.
if "%COUNT%"=="0" echo   Pass your launcher folder: install.cmd "C:\Games\Vodka"
if "%COUNT%"=="0" echo   Release: one worldsmith.dll; source build: may also include worldsmith\worldsmith_core.dll.
if not "%FAIL%"=="0" echo   Some copies failed. Close the game and launcher, then run install.cmd again.
if not "%COUNT%"=="0" if "%FAIL%"=="0" echo   Done. Start the game and press F8 or hold RB + D-pad left on a controller.
echo.
pause
exit /b 0

:mods
if not exist "%~1\" (
  echo   [!] Folder not found: %~1
  exit /b 0
)
if not exist "%~1\mods\" mkdir "%~1\mods" 2>nul
copy /y "%DLL%" "%~1\mods\worldsmith.dll" >nul 2>nul
if errorlevel 1 goto :copy_failed
if not defined CORE goto :mods_done
if not exist "%~1\mods\worldsmith\" mkdir "%~1\mods\worldsmith" 2>nul
copy /y "%CORE%" "%~1\mods\worldsmith\worldsmith_core.dll" >nul 2>nul
if errorlevel 1 goto :copy_failed

:mods_done
if defined CORE echo   [OK] "%~2": %~1\mods\worldsmith.dll + worldsmith\worldsmith_core.dll
if not defined CORE echo   [OK] "%~2": %~1\mods\worldsmith.dll (embedded core)
set /a COUNT=%COUNT%+1
exit /b 0

:copy_failed
echo   [!] Could not copy files into %~1\mods (game running or path unavailable?)
set /a FAIL=%FAIL%+1
exit /b 0
