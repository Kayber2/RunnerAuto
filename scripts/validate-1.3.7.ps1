# Run from a Windows x64 machine with the MSVC toolchain and Python 3.
[CmdletBinding()]
param([switch]$Benchmark,[int]$LauncherPid=0)
$ErrorActionPreference='Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    if ($Benchmark) {
        if ($LauncherPid -eq 0) { throw 'Provide the running RunnerAuto PID with -LauncherPid.' }
        foreach ($state in @('off','on')) {
            Read-Host "Same game scene and app visibility. Set Monitor performance to $state, then press ENTER" | Out-Null
            Start-Sleep -Seconds 10
            & "$PSScriptRoot/benchmark_windows.ps1" -Scenario game -Mode $state -LauncherPid $LauncherPid -Seconds 60 -IntervalSeconds 2 -OutputDirectory "$env:USERPROFILE/RunnerAuto-Benchmark"
        }
    } else {
        $checks = Get-Content .github/workflows/i18n.yml | Where-Object {$_ -match '^\s*- run: python scripts/'}
        if (@($checks).Count -ne 9) {throw 'Check localization workflow steps.'}
        foreach ($step in $checks) {
            $arguments = ($step -replace '^\s*- run: python ', '') -split '\s+'
            & python @arguments
            if ($LASTEXITCODE) {throw $step}
        }
        $target='x86_64-pc-windows-msvc'
        & cargo check --locked --target $target --all-targets
        if ($LASTEXITCODE) {throw 'cargo check failed'}
        & cargo test --locked --target $target
        if ($LASTEXITCODE) {throw 'cargo test failed'}
        & cargo build --locked --release --target $target --bin runnerauto
        if ($LASTEXITCODE) {throw 'cargo build failed'}
        Write-Host 'OK: validation and build completed locally.'
    }
} finally {Pop-Location}
