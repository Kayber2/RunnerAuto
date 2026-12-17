@echo off
setlocal EnableExtensions DisableDelayedExpansion

rem Double-click opens a persistent CMD window for the build.
if /I "%~1"=="--runnerauto-build-child" goto :run_build
start "RunnerAuto - Windows Build" "%ComSpec%" /D /K ""%~f0" --runnerauto-build-child"
exit /b 0

:run_build
set "PROJECT_DIR=%~dp0"
set "LOG_FILE=%~dp0build_windows.log"
set "BUILD_OUTPUT=%~dp0build_cargo_output.log"
set "LOCK_OUTPUT=%~dp0build_lock_sync.log"
set "RUST_HOST="
set "APP_EXE="
set "APP_SIZE=0"
set "BUILD_EXIT=1"

 title RunnerAuto - Windows Build
pushd "%PROJECT_DIR%" >nul 2>&1
if errorlevel 1 goto :cannot_enter_folder

>"%LOG_FILE%" echo RunnerAuto Windows build log
>>"%LOG_FILE%" echo Project: %PROJECT_DIR%
>>"%LOG_FILE%" echo Started: %DATE% %TIME%

echo.
echo ============================================================
echo                  RUNNERAUTO - WINDOWS BUILD
echo ============================================================
echo.
echo Pasta do projeto: %PROJECT_DIR%
echo Log principal: %LOG_FILE%
echo Log do Cargo:   %BUILD_OUTPUT%
echo.

if not exist "Cargo.toml" goto :missing_manifest
if not exist "Cargo.lock" goto :missing_lock
if not exist "src\main.rs" goto :missing_main
if not exist "assets\fonts\Doto-Round.ttf" goto :missing_fonts

where cargo.exe >nul 2>&1
if errorlevel 1 goto :missing_cargo
where rustc.exe >nul 2>&1
if errorlevel 1 goto :missing_rustc

for /f "tokens=2 delims=: " %%H in ('rustc -vV ^| findstr /b /c:"host:"') do set "RUST_HOST=%%H"
if not defined RUST_HOST goto :missing_target

 echo Rust:
rustc --version
echo Cargo:
cargo --version
echo Target: %RUST_HOST%
echo.
>>"%LOG_FILE%" echo Rust:
rustc --version >>"%LOG_FILE%" 2>&1
>>"%LOG_FILE%" echo Cargo:
cargo --version >>"%LOG_FILE%" 2>&1
>>"%LOG_FILE%" echo Target: %RUST_HOST%

if /I not "%RUST_HOST:windows=%"=="%RUST_HOST%" goto :target_ok
goto :not_windows_target

:target_ok
rem Limpeza segura: somente o diretorio temporario exclusivo do RunnerAuto.
set "RUNNERAUTO_TEMP_BUILD=%TEMP%\RunnerAuto-R3125-target"
echo [0/3] Limpando residuos temporarios exclusivos do RunnerAuto...
>>"%LOG_FILE%" echo Cleaning RunnerAuto temporary target: %RUNNERAUTO_TEMP_BUILD%
powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop'; $base=[IO.Path]::GetFullPath($env:TEMP).TrimEnd('\'); $target=[IO.Path]::GetFullPath($env:RUNNERAUTO_TEMP_BUILD).TrimEnd('\'); if ([IO.Path]::GetDirectoryName($target) -ine $base -or [IO.Path]::GetFileName($target) -ne 'RunnerAuto-R3125-target') { throw 'Unsafe cleanup path' }; if (Test-Path -LiteralPath $target) { Remove-Item -LiteralPath $target -Recurse -Force -ErrorAction Stop }" >>"%LOG_FILE%" 2>&1
if errorlevel 1 goto :temp_cleanup_failed
echo Limpeza concluida. Arquivos temporarios de outros programas preservados.
echo.
rem Use um diretorio curto fora da arvore do projeto. O caminho anterior podia
rem ultrapassar o limite classico de 260 caracteres do linker MSVC (LNK1104).
for %%I in ("%RUNNERAUTO_TEMP_BUILD%") do set "CARGO_TARGET_DIR=%%~fI"
if not exist "%CARGO_TARGET_DIR%\" mkdir "%CARGO_TARGET_DIR%" >nul 2>&1
if not exist "%CARGO_TARGET_DIR%\" goto :target_dir_failed

set "APP_EXE=%CARGO_TARGET_DIR%\%RUST_HOST%\release\runnerauto.exe"
echo Diretorio curto de compilacao: %CARGO_TARGET_DIR%
>>"%LOG_FILE%" echo Cargo target directory: %CARGO_TARGET_DIR%

rem Sincroniza Cargo.toml e Cargo.lock antes do build bloqueado.
rem cargo metadata resolve o grafo sem compilar e atualiza o lockfile somente
rem quando a manifest estiver diferente (por exemplo, novos codecs de imagem).
echo [1/3] Sincronizando dependencias e Cargo.lock...
echo O Cargo pode consultar o indice do crates.io se novas dependencias forem necessarias.
echo.
>>"%LOG_FILE%" echo Lock sync command: cargo metadata --format-version 1
cargo metadata --format-version 1 >nul 2>"%LOCK_OUTPUT%"
set "LOCK_EXIT=%ERRORLEVEL%"
if not "%LOCK_EXIT%"=="0" goto :lock_sync_failed
>>"%LOG_FILE%" echo Cargo.lock synchronized successfully.

rem Apaga artefatos antigos antes do build: uma compilacao que falha nunca pode
rem deixar um RunnerAuto.exe antigo parecendo ser o executavel desta versao.
if exist "%APP_EXE%" del /F /Q "%APP_EXE%" >nul 2>&1
if exist "dist\RunnerAuto.exe" del /F /Q "dist\RunnerAuto.exe" >nul 2>&1

if exist "%APP_EXE%" goto :copy_failed
if exist "dist\RunnerAuto.exe" goto :copy_failed
echo [2/3] Compilando RunnerAuto em modo Release...
echo O Cargo pode levar alguns minutos na primeira compilacao.
echo As mensagens completas serao exibidas quando o Cargo terminar.
echo.
>>"%LOG_FILE%" echo Build command: cargo build --release --locked --bin runnerauto --target %RUST_HOST% --target-dir "%CARGO_TARGET_DIR%"
>>"%LOG_FILE%" echo Build identity: R3.12.5 - UI destination, isolated target

cargo build --release --locked --bin runnerauto --target "%RUST_HOST%" --target-dir "%CARGO_TARGET_DIR%" >"%BUILD_OUTPUT%" 2>&1
set "BUILD_EXIT=%ERRORLEVEL%"
if exist "%BUILD_OUTPUT%" type "%BUILD_OUTPUT%"
if exist "%BUILD_OUTPUT%" type "%BUILD_OUTPUT%" >>"%LOG_FILE%"
if not "%BUILD_EXIT%"=="0" goto :build_failed

if not exist "%APP_EXE%" goto :missing_exe
for %%F in ("%APP_EXE%") do set "APP_SIZE=%%~zF"
if "%APP_SIZE%"=="0" goto :empty_exe

if not exist "dist" mkdir "dist"
if errorlevel 1 goto :dist_failed
copy /Y "%APP_EXE%" "dist\RunnerAuto.exe" >nul
if errorlevel 1 goto :copy_failed
if exist "README.md" copy /Y "README.md" "dist\README.txt" >nul
if exist "README.md" copy /Y "README.md" "dist\README.md" >nul
if exist "CHANGELOG.md" copy /Y "CHANGELOG.md" "dist\CHANGELOG.md" >nul
if exist "LICENSE" copy /Y "LICENSE" "dist\LICENSE" >nul
if exist "LICENSES" (
    xcopy /E /I /Y "LICENSES" "dist\LICENSES\" >nul
    if errorlevel 1 goto :copy_licenses_failed
)
if exist "docs" (
    xcopy /E /I /Y "docs" "dist\docs\" >nul
    if errorlevel 1 goto :copy_licenses_failed
)
rem Audio opcional com qualidade original: se estiver no projeto, acompanha o executavel.
if exist "assets\audio\runnerauto-done-sound.wave" (
    if not exist "dist\assets\audio" mkdir "dist\assets\audio"
    copy /Y "assets\audio\runnerauto-done-sound.wave" "dist\assets\audio\runnerauto-done-sound.wave" >nul
)

echo.
echo [3/3] Build concluida com sucesso.
echo Executavel de compilacao: %APP_EXE%
echo COPIE/EXECUTE ESTA VERSAO: %PROJECT_DIR%dist\RunnerAuto.exe
echo Identificacao visual: R3.12.5 UI DESTINATION
echo Tamanho: %APP_SIZE% bytes
echo.
>>"%LOG_FILE%" echo Result: SUCCESS
>>"%LOG_FILE%" echo Executable: %PROJECT_DIR%dist\RunnerAuto.exe
goto :finish

:missing_manifest
echo [ERRO] Cargo.toml nao encontrado. Extraia o ZIP inteiro.
goto :fail
:missing_lock
echo [ERRO] Cargo.lock nao encontrado. O pacote-fonte esta incompleto.
goto :fail
:missing_main
echo [ERRO] src\main.rs nao encontrado. O pacote-fonte esta incompleto.
goto :fail
:missing_fonts
echo [ERRO] Fonte Doto nao encontrada em assets\fonts.
goto :fail
:missing_cargo
echo [ERRO] Cargo nao encontrado no PATH. Instale Rust e reabra o terminal.
goto :fail
:missing_rustc
echo [ERRO] rustc nao encontrado. Reinstale o toolchain Rust stable.
goto :fail
:missing_target
echo [ERRO] Nao foi possivel ler o target de rustc -vV.
goto :fail
:not_windows_target
echo [ERRO] O target do compilador nao e Windows: %RUST_HOST%
goto :fail
:temp_cleanup_failed
echo [ERRO] Falha ao limpar a pasta temporaria exclusiva do RunnerAuto.
echo Feche outras compilacoes do RunnerAuto e consulte: %LOG_FILE%
goto :fail
:target_dir_failed
echo [ERRO] Nao foi possivel criar o diretorio curto de compilacao:
echo %CARGO_TARGET_DIR%
goto :fail
:lock_sync_failed
echo.
echo [ERRO] Nao foi possivel sincronizar Cargo.toml e Cargo.lock.
if exist "%LOCK_OUTPUT%" type "%LOCK_OUTPUT%"
>>"%LOG_FILE%" echo Lock sync failed with code %LOCK_EXIT%.
>>"%LOG_FILE%" echo Log: %LOCK_OUTPUT%
goto :fail
:build_failed
echo.
echo [ERRO] Cargo falhou com codigo %BUILD_EXIT%.
echo O log completo esta em: %BUILD_OUTPUT%
echo O resumo esta em: %LOG_FILE%
goto :fail
:missing_exe
echo [ERRO] Cargo terminou sem erro, mas o executavel nao foi encontrado:
echo %APP_EXE%
goto :fail
:empty_exe
echo [ERRO] O executavel gerado esta vazio.
goto :fail
:dist_failed
echo [ERRO] Nao foi possivel criar a pasta dist.
goto :fail
:copy_failed
echo [ERRO] Nao foi possivel copiar RunnerAuto.exe para dist.
goto :fail

:fail
>>"%LOG_FILE%" echo Result: FAILED
>>"%LOG_FILE%" echo Finished: %DATE% %TIME%
echo.
echo Resultado: FALHA. A janela permanecera aberta.
goto :finish_screen

:cannot_enter_folder
echo [ERRO] Nao foi possivel acessar a pasta do projeto: %PROJECT_DIR%
echo Confira se a pasta foi extraida corretamente.
goto :finish_screen

:finish
>>"%LOG_FILE%" echo Finished: %DATE% %TIME%
echo Resultado: SUCESSO.

:finish_screen
echo.
echo Esta janela permanecera aberta. Digite EXIT para fecha-la.
echo.
popd
endlocal
goto :eof
