@echo off
setlocal EnableExtensions
cd /d "%~dp0"
if not exist "Cargo.toml" (
  echo [ERRO] Execute este script na raiz do RunnerAuto.
  pause
  exit /b 1
)
where powershell.exe >nul 2>&1
if errorlevel 1 (
  echo [ERRO] Windows PowerShell 5.1 nao encontrado.
  pause
  exit /b 1
)
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\instalar_dependencias.ps1" %*
set "RESULT=%ERRORLEVEL%"
echo.
if "%RESULT%"=="0" (echo [OK] Verificacao/instalacao concluida.) else (echo [ERRO] Codigo %RESULT%. Consulte o log de instalacao.)
pause
exit /b %RESULT%
