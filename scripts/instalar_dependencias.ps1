#Requires -Version 5.1
[CmdletBinding()]
param([switch]$WithPackager, [switch]$SkipPython)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$log = Join-Path $root 'install_dependencies.log'
Start-Transcript -Path $log -Force | Out-Null
try {
    Set-Location $root
    if (-not (Test-Path 'Cargo.toml')) { throw 'Cargo.toml nao encontrado.' }
    function Refresh-Path {
        $env:PATH = [Environment]::GetEnvironmentVariable('PATH','Machine') + ';' + [Environment]::GetEnvironmentVariable('PATH','User') + ';' + "$env:USERPROFILE\.cargo\bin" + ';' + $env:PATH
    }
    function Has-Command([string]$name) { return [bool](Get-Command $name -ErrorAction SilentlyContinue) }
    function Winget-Install([string]$id, [string[]]$extra=@()) {
        if (-not (Has-Command 'winget.exe')) { throw "winget nao encontrado. Instale/atualize o App Installer pela Microsoft Store e execute novamente. Pacote: $id" }
        Write-Host "[INSTALANDO] $id" -ForegroundColor Cyan
        & winget.exe install --id $id --exact --source winget --accept-source-agreements --accept-package-agreements @extra
        if ($LASTEXITCODE -ne 0) { throw "Falha ao instalar $id (winget exit $LASTEXITCODE)." }
        Refresh-Path
    }
    Write-Host 'RunnerAuto 1.0.0 - Preparacao de dependencias Windows' -ForegroundColor Green
    Write-Host 'O Windows pode solicitar permissao de administrador para instalar ferramentas.'
    Refresh-Path
    if (-not (Has-Command 'rustup.exe')) { Winget-Install 'Rustlang.Rustup' }
    Refresh-Path
    if (-not (Has-Command 'rustup.exe')) { throw 'rustup nao encontrado apos instalacao. Reabra o terminal e execute novamente.' }
    # O target MSVC exige o linker, SDK e bibliotecas C++ do Visual Studio.
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    $hasCpp = $false
    if (Test-Path $vswhere) {
        $found = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
        $hasCpp = [bool]$found
    }
    if (-not $hasCpp) {
        Write-Host '[INFO] Instalando Visual Studio Build Tools com Desktop development with C++ e Windows SDK.'
        Winget-Install 'Microsoft.VisualStudio.2022.BuildTools' @('--override', '--quiet --wait --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended')
        if (Test-Path $vswhere) {
            $found = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
            $hasCpp = [bool]$found
        }
        if (-not $hasCpp) { throw 'Nao foi possivel confirmar o componente C++ MSVC. Abra Visual Studio Installer, instale Desktop development with C++ e Windows SDK, e execute novamente.' }
    } else { Write-Host '[OK] Visual Studio C++ Build Tools encontrado.' }
    & rustup.exe toolchain install stable --profile default
    if ($LASTEXITCODE -ne 0) { throw 'Falha ao instalar toolchain Rust.' }
    & rustup.exe default stable-x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Falha ao selecionar toolchain MSVC.' }
    & rustup.exe target add x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'Falha ao instalar target MSVC.' }
    Refresh-Path
    if (-not (Has-Command 'cargo.exe')) { throw 'cargo nao encontrado. Reabra o terminal e execute novamente.' }
    if (-not $SkipPython) {
        $pythonOk = (Has-Command 'py.exe') -or (Has-Command 'python.exe')
        if (-not $pythonOk) { Winget-Install 'Python.Python.3.12' }
        Write-Host '[OK] Python disponivel para auditorias e scripts opcionais.'
    }
    Write-Host '[CARGO] Baixando dependencias Rust do Cargo.lock...'
    & cargo.exe fetch --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw 'cargo fetch falhou. Confira internet, proxy e Cargo.lock.' }
    if ($WithPackager) {
        & cargo.exe packager --version 2>$null
        if ($LASTEXITCODE -ne 0) {
            Write-Host '[CARGO] Instalando cargo-packager (instaladores NSIS/MSI)...'
            & cargo.exe install cargo-packager --locked
            if ($LASTEXITCODE -ne 0) { throw 'Falha ao instalar cargo-packager.' }
        }
    } else { Write-Host '[INFO] Para instaladores NSIS/MSI execute instalar_dependencias.bat -WithPackager' }
    Write-Host '[OK] Dependencias preparadas. Execute build_windows.bat para compilar.' -ForegroundColor Green
} catch {
    Write-Host "[ERRO] $($_.Exception.Message)" -ForegroundColor Red
    exit 1
} finally {
    Stop-Transcript | Out-Null
}
