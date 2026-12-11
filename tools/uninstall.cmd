@echo off
rem Vidi Vice / worldsmith uninstaller: removes only its DLLs from launcher mods folders.
rem Usage: uninstall.cmd [optional path to launcher folder]
setlocal DisableDelayedExpansion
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

echo.
set /p "CUSTOM=  Vodka / custom launcher folder to clean (or press Enter to skip): "
if not "%CUSTOM%"=="" call :mods "%CUSTOM%"

:done
if "%FOUND%"=="0" echo   Vidi Vice / worldsmith is not installed in those folders.
echo.
echo   Settings, presets and log are kept in %LOCALAPPDATA%\worldsmith
echo   ^(delete that folder if you want a full wipe^).
echo.
pause
exit /b 0

:mods
if not exist "%~1\mods\worldsmith.dll" if not exist "%~1\mods\worldsmith\worldsmith_core.dll" exit /b 0
if not exist "%~1\mods\worldsmith.dll" goto :remove_core

del /f "%~1\mods\worldsmith.dll" >nul 2>nul
if exist "%~1\mods\worldsmith.dll" goto :remove_dll_failed
echo   [OK] Removed "%~1\mods\worldsmith.dll"
set /a FOUND=%FOUND%+1
goto :remove_core

:remove_dll_failed
echo   [!] Could not remove "%~1\mods\worldsmith.dll" (game running or access denied?)

:remove_core
if not exist "%~1\mods\worldsmith\worldsmith_core.dll" goto :remove_folder
del /f "%~1\mods\worldsmith\worldsmith_core.dll" >nul 2>nul
if exist "%~1\mods\worldsmith\worldsmith_core.dll" goto :remove_core_failed
echo   [OK] Removed "%~1\mods\worldsmith\worldsmith_core.dll"
set /a FOUND=%FOUND%+1
goto :remove_folder

:remove_core_failed
echo   [!] Could not remove "%~1\mods\worldsmith\worldsmith_core.dll" (game running or access denied?)

:remove_folder
rmdir "%~1\mods\worldsmith" >nul 2>nul
exit /b 0
