@echo off
setlocal EnableExtensions EnableDelayedExpansion
title RunnerAuto - Instaladores Windows (NSIS + MSI)

rem ============================================================
rem RUNNERAUTO - gera os instaladores Windows
rem   NSIS (.exe) + MSI (.msi), via cargo-packager (packager.json)
rem Modelo: nucleo-Recompilar.bat
rem Coloque/execute este arquivo na raiz do projeto (onde esta o Cargo.toml).
rem ============================================================

set "PROJECT_DIR=%~dp0"
cd /d "%PROJECT_DIR%"

rem Pasta padrao onde os instaladores ficam no final. Para mudar, edite so esta linha:
set "OUT_DIR=%PROJECT_DIR%release"

echo.
echo ============================================================
echo           RUNNERAUTO - INSTALADORES WINDOWS
echo ============================================================
echo Projeto: %PROJECT_DIR%
echo Saida:   %OUT_DIR%
echo.

rem --- Verificacoes ---
where cargo >nul 2>nul
if errorlevel 1 (
    echo [ERRO] Rust/cargo nao encontrado. Instale em https://rustup.rs e reabra o terminal.
    goto :fail
)
if not exist "Cargo.toml"   ( echo [ERRO] Cargo.toml nao encontrado. Execute na raiz do projeto. & goto :fail )
if not exist "Cargo.lock"   ( echo [ERRO] Cargo.lock nao encontrado. & goto :fail )
if not exist "packager.json" ( echo [ERRO] packager.json nao encontrado. & goto :fail )

rem --- Sincroniza Cargo.toml e Cargo.lock antes de usar --locked ---
echo [1/5] Sincronizando dependencias e Cargo.lock...
cargo metadata --format-version 1 >nul 2>"%PROJECT_DIR%build_lock_sync.log"
if errorlevel 1 (
    echo [ERRO] Nao foi possivel sincronizar Cargo.lock. Detalhes:
    type "%PROJECT_DIR%build_lock_sync.log"
    goto :fail
)

rem --- cargo-packager (mesma engine de empacotamento NSIS/WiX do Tauri) ---
call cargo packager --version >nul 2>nul
if errorlevel 1 (
    echo [2/5] Instalando cargo-packager ^(so na primeira vez, demora alguns minutos^)...
    call cargo install cargo-packager --locked
    if errorlevel 1 ( echo [ERRO] Nao foi possivel instalar o cargo-packager. & goto :fail )
) else (
    echo [2/5] cargo-packager ja instalado.
)

echo.
echo [3/5] Limpando instaladores antigos...
if exist "dist\installers" rmdir /s /q "dist\installers"

echo.
echo [4/5] Compilando RunnerAuto em modo Release...
call cargo build --release --locked --bin runnerauto
if errorlevel 1 ( echo [ERRO] cargo build falhou. & goto :fail )

echo.
echo [5/5] Gerando instaladores NSIS e MSI...
echo       Na primeira vez o NSIS e o WiX sao baixados automaticamente.
call cargo packager --release
if errorlevel 1 ( echo [ERRO] cargo packager falhou. & goto :fail )

if not exist "%OUT_DIR%" mkdir "%OUT_DIR%"
set /a COUNT=0
for %%F in ("dist\installers\*.exe") do ( copy /y "%%F" "%OUT_DIR%\" >nul & set /a COUNT+=1 )
for %%F in ("dist\installers\*.msi") do ( copy /y "%%F" "%OUT_DIR%\" >nul & set /a COUNT+=1 )
rem Nomes estaveis para a atualizacao oficial via GitHub Releases (Windows x64).
rem Publique SOMENTE assets da arquitetura x64 com digest SHA-256 da release.
if exist "%OUT_DIR%\RunnerAuto-setup-x64.exe" del /q "%OUT_DIR%\RunnerAuto-setup-x64.exe"
if exist "%OUT_DIR%\RunnerAuto-setup-x64.msi" del /q "%OUT_DIR%\RunnerAuto-setup-x64.msi"
for %%F in ("dist\installers\*x64*.exe") do if exist "%%~fF" copy /y "%%~fF" "%OUT_DIR%\RunnerAuto-setup-x64.exe" >nul
for %%F in ("dist\installers\*x64*.msi") do if exist "%%~fF" copy /y "%%~fF" "%OUT_DIR%\RunnerAuto-setup-x64.msi" >nul
if exist "target\release\runnerauto.exe" (
    copy /y "target\release\runnerauto.exe" "%OUT_DIR%\RunnerAuto-portable.exe" >nul
    set /a COUNT+=1
)
if exist "LICENSE" copy /y "LICENSE" "%OUT_DIR%\LICENSE" >nul
if exist "README.md" copy /y "README.md" "%OUT_DIR%\README.md" >nul
if exist "CHANGELOG.md" copy /y "CHANGELOG.md" "%OUT_DIR%\CHANGELOG.md" >nul
if exist "LICENSES" (
    xcopy /E /I /Y "LICENSES" "%OUT_DIR%\LICENSES\" >nul
    if errorlevel 1 ( echo [ERRO] Falha ao copiar LICENSES para release. & goto :fail )
)
if exist "docs" (
    xcopy /E /I /Y "docs" "%OUT_DIR%\docs\" >nul
    if errorlevel 1 ( echo [ERRO] Falha ao copiar docs para release. & goto :fail )
)
if "!COUNT!"=="0" ( echo [ERRO] Nenhum instalador encontrado em dist\installers. & goto :fail )

echo.
echo ============================================================
echo FINALIZADO - !COUNT! arquivo^(s^) em:
echo %OUT_DIR%
echo ============================================================
start "" "%OUT_DIR%"
echo.
pause
exit /b 0

:fail
echo.
echo Processo cancelado.
pause
exit /b 1
