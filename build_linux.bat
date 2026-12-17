@echo off
setlocal EnableExtensions DisableDelayedExpansion
rem Build a native Linux executable using the default WSL distribution.
where wsl.exe >nul 2>&1
if errorlevel 1 (
    echo WSL is not installed. Open PowerShell as administrator and run:
    echo   wsl --install -d Ubuntu-24.04
    echo See docs\BUILD-LINUX.md.
    set "RC=1"
    goto finish
)
pushd "%~dp0"
if errorlevel 1 (
    echo Cannot open the project directory.
    set "RC=1"
    goto finish
)
wsl.exe --cd "%CD%" --exec bash ./build_linux.sh %*
set "RC=%ERRORLEVEL%"
popd
if not "%RC%"=="0" (
    echo.
    echo Linux command failed. See the error above and docs\BUILD-LINUX.md.
    echo Check installed distributions with: wsl --list --verbose
    echo For Ubuntu or Debian dependencies: build_linux.bat --install-deps
)
:finish
if "%~1"=="" pause
exit /b %RC%
