@echo off
setlocal EnableExtensions DisableDelayedExpansion

rem Keep the CMD window open when the user double-clicks this script.
if /I "%~1"=="--runnerauto-sha256-child" goto :run
start "RunnerAuto - SHA-256 Check" "%ComSpec%" /D /K ""%~f0" --runnerauto-sha256-child"
exit /b 0

:run
chcp 65001 >nul
set "PROJECT_DIR=%~dp0"
set "LOG_FILE=%~dp0check_sha256.log"
set "CHECK_OUTPUT=%TEMP%\RunnerAuto-cargo-check-sha256.log"
set "TEST_OUTPUT=%TEMP%\RunnerAuto-cargo-test-sha256.log"
set "PREF_TEST_OUTPUT=%TEMP%\RunnerAuto-cargo-test-sha256-preferences.log"
set "CARGO_TARGET_DIR=%TEMP%\RunnerAuto-SHA256-target"
set "RESULT=1"

title RunnerAuto - SHA-256 Integrity Tests
pushd "%PROJECT_DIR%" >nul 2>&1
if errorlevel 1 goto :cannot_enter_folder

>"%LOG_FILE%" echo RunnerAuto - SHA-256 validation
>>"%LOG_FILE%" echo Project: %PROJECT_DIR%
>>"%LOG_FILE%" echo Started: %DATE% %TIME%

echo.
echo ============================================================
echo             RUNNERAUTO - SHA-256 VALIDATION
echo ============================================================
echo.
echo Project folder: %PROJECT_DIR%
echo Log: %LOG_FILE%
echo.

if not exist "Cargo.toml" goto :missing_manifest
if not exist "Cargo.lock" goto :missing_lock
if not exist "src\main.rs" goto :missing_main

where cargo.exe >nul 2>&1
if errorlevel 1 goto :missing_cargo
where rustc.exe >nul 2>&1
if errorlevel 1 goto :missing_rustc

echo Rust:
rustc --version
echo Cargo:
cargo --version
>>"%LOG_FILE%" echo.
>>"%LOG_FILE%" echo Rust:
rustc --version >>"%LOG_FILE%" 2>&1
>>"%LOG_FILE%" echo Cargo:
cargo --version >>"%LOG_FILE%" 2>&1
>>"%LOG_FILE%" echo Cargo target directory: %CARGO_TARGET_DIR%

echo.
echo [1/4] Sincronizando dependencias e Cargo.lock...
echo Comando: cargo metadata --format-version 1
echo.
>>"%LOG_FILE%" echo.
>>"%LOG_FILE%" echo [1/4] cargo metadata --format-version 1
cargo metadata --format-version 1 >nul 2>"%TEMP%\RunnerAuto-cargo-lock-sync.log"
set "LOCK_EXIT=%ERRORLEVEL%"
if not "%LOCK_EXIT%"=="0" goto :lock_sync_failed

echo.
echo [2/4] Verificando compilacao do aplicativo...
echo Comando: cargo check --locked --bin runnerauto
echo.
>>"%LOG_FILE%" echo.
>>"%LOG_FILE%" echo [2/4] cargo check --locked --bin runnerauto
cargo check --locked --bin runnerauto --target-dir "%CARGO_TARGET_DIR%" >"%CHECK_OUTPUT%" 2>&1
set "CHECK_EXIT=%ERRORLEVEL%"
if exist "%CHECK_OUTPUT%" type "%CHECK_OUTPUT%"
if exist "%CHECK_OUTPUT%" type "%CHECK_OUTPUT%" >>"%LOG_FILE%"
if not "%CHECK_EXIT%"=="0" goto :check_failed

echo.
echo [3/4] Executando os testes automatizados de SHA-256...
echo Comando: cargo test --locked --bin runnerauto integrity_tests -- --nocapture
echo.
>>"%LOG_FILE%" echo.
>>"%LOG_FILE%" echo [3/4] cargo test --locked --bin runnerauto integrity_tests -- --nocapture
cargo test --locked --bin runnerauto --target-dir "%CARGO_TARGET_DIR%" integrity_tests -- --nocapture >"%TEST_OUTPUT%" 2>&1
set "TEST_EXIT=%ERRORLEVEL%"
if exist "%TEST_OUTPUT%" type "%TEST_OUTPUT%"
if exist "%TEST_OUTPUT%" type "%TEST_OUTPUT%" >>"%LOG_FILE%"
if not "%TEST_EXIT%"=="0" goto :test_failed

rem This source currently defines ten integrity tests and two preference-persistence tests.
findstr /C:"10 passed" "%TEST_OUTPUT%" >nul
if errorlevel 1 goto :unexpected_test_count

echo.
echo [4/4] Testando a persistencia da preferencia SHA-256...
echo Comando: cargo test --locked --bin runnerauto sha256_preference_tests -- --nocapture
echo.
>>"%LOG_FILE%" echo.
>>"%LOG_FILE%" echo [4/4] cargo test --locked --bin runnerauto sha256_preference_tests -- --nocapture
cargo test --locked --bin runnerauto --target-dir "%CARGO_TARGET_DIR%" sha256_preference_tests -- --nocapture >"%PREF_TEST_OUTPUT%" 2>&1
set "PREF_EXIT=%ERRORLEVEL%"
if exist "%PREF_TEST_OUTPUT%" type "%PREF_TEST_OUTPUT%"
if exist "%PREF_TEST_OUTPUT%" type "%PREF_TEST_OUTPUT%" >>"%LOG_FILE%"
if not "%PREF_EXIT%"=="0" goto :preference_test_failed
findstr /C:"2 passed" "%PREF_TEST_OUTPUT%" >nul
if errorlevel 1 goto :unexpected_preference_test_count

set "RESULT=0"
>>"%LOG_FILE%" echo.
>>"%LOG_FILE%" echo Result: SUCCESS - cargo check, 10 integrity tests and 2 preference tests passed.
>>"%LOG_FILE%" echo Finished: %DATE% %TIME%
echo.
echo ============================================================
echo                    VALIDACAO APROVADA
echo ============================================================
echo.
echo Cargo check: OK
echo Testes de integridade SHA-256: 10 aprovados, 0 falharam.
echo Testes de persistencia da preferencia: 2 aprovados, 0 falharam.
echo.
echo Foram validados: formato do digest, leitura de checksums,
echo calculo SHA-256, hash correspondente/divergente, opcao
echo desativada, aviso sem checksum, importacao manual e
echo persistencia da preferencia em configuracoes novas e antigas.
echo.
echo Log completo: %LOG_FILE%
goto :finish_screen

:missing_manifest
echo [ERRO] Cargo.toml nao encontrado. Extraia o ZIP completo.
goto :fail
:missing_lock
echo [ERRO] Cargo.lock nao encontrado. O projeto esta incompleto.
goto :fail
:missing_main
echo [ERRO] src\main.rs nao encontrado.
goto :fail
:missing_cargo
echo [ERRO] Cargo nao encontrado no PATH. Instale Rust e reabra o CMD.
goto :fail
:missing_rustc
echo [ERRO] rustc nao encontrado. Verifique a instalacao do Rust.
goto :fail
:lock_sync_failed
echo.
echo [FALHA] Nao foi possivel sincronizar Cargo.lock.
echo Consulte %TEMP%\RunnerAuto-cargo-lock-sync.log
if exist "%TEMP%\RunnerAuto-cargo-lock-sync.log" type "%TEMP%\RunnerAuto-cargo-lock-sync.log"
goto :fail
:check_failed
echo.
echo [FALHA] cargo check retornou codigo %CHECK_EXIT%.
echo O log do Cargo esta em: %CHECK_OUTPUT%
goto :fail
:test_failed
echo.
echo [FALHA] Os testes SHA-256 retornaram codigo %TEST_EXIT%.
echo O log dos testes esta em: %TEST_OUTPUT%
goto :fail
:unexpected_test_count
echo.
echo [FALHA] O comando terminou, mas nao confirmou os 10 testes de integridade esperados.
echo Confira a saida e o codigo-fonte antes de considerar a validacao aprovada.
goto :fail
:preference_test_failed
echo.
echo [FALHA] Os testes de persistencia da preferencia retornaram codigo %PREF_EXIT%.
echo O log dos testes esta em: %PREF_TEST_OUTPUT%
goto :fail
:unexpected_preference_test_count
echo.
echo [FALHA] O comando terminou, mas nao confirmou os 2 testes de persistencia esperados.
echo Confira a saida e o codigo-fonte antes de considerar a validacao aprovada.
goto :fail

:fail
>>"%LOG_FILE%" echo.
>>"%LOG_FILE%" echo Result: FAILED
>>"%LOG_FILE%" echo Finished: %DATE% %TIME%
echo.
echo ============================================================
echo                    VALIDACAO FALHOU
echo ============================================================
echo.
echo Consulte o log para identificar o erro: %LOG_FILE%
echo Nenhuma aprovacao de SHA-256 deve ser presumida.

:finish_screen
echo.
echo Esta janela permanecera aberta. Digite EXIT para fecha-la.
echo.
popd
endlocal
goto :eof

:cannot_enter_folder
echo [ERRO] Nao foi possivel acessar a pasta: %PROJECT_DIR%
echo Extraia o projeto para uma pasta local e tente novamente.
echo.
pause
endlocal
exit /b 1
