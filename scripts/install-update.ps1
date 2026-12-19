# RunnerAuto: start only the downloaded official installer, after the app exits.
# All paths are passed via environment variables, never interpolated into a shell command.
$ErrorActionPreference = 'Stop'
$guard = $null
try {
    $installer = $env:RA_UPDATE_INSTALLER
    if ([IO.Path]::GetDirectoryName($installer) -ne $PSScriptRoot) { throw 'Invalid staging path.' }
    $guard = [IO.File]::Open($installer,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::Read)
    $expected = $env:RA_UPDATE_SHA256
    if ($expected -notmatch '^[0-9a-fA-F]{64}$') { throw 'Invalid SHA-256.' }
    if ((Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash -ne $expected) { throw 'Installer checksum mismatch.' }
    $oldPid = [int]$env:RA_UPDATE_PID
    $parent = Get-Process -Id $oldPid -ErrorAction Stop
    if ($parent.Path -ne $env:RA_UPDATE_EXE) { throw 'Unexpected parent application.' }
    $ready = [IO.File]::Open((Join-Path $PSScriptRoot 'update.ready'),[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
    try { $ready.Write([Text.Encoding]::ASCII.GetBytes($expected),0,64) } finally { $ready.Dispose() }
    if (-not $parent.HasExited) {
        Wait-Process -Id $oldPid -Timeout 120 -ErrorAction Stop
    }
    if ((Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash -ne $expected) { throw 'Installer changed after verification.' }
    Write-Output ('Starting verified installer: ' + $installer)
    if ($env:RA_UPDATE_MSI -eq '1') {
        $msiexec = Join-Path $env:RA_UPDATE_SYSTEM 'msiexec.exe'
        $arguments = '/i "' + $installer + '" /L*v "' + $env:RA_UPDATE_LOG + '"'
        $process = Start-Process -FilePath $msiexec -ArgumentList $arguments -PassThru -Wait
    } else {
        $process = Start-Process -FilePath $installer -PassThru -Wait
    }
    Write-Output ('Installer exit code: ' + $process.ExitCode)
    if ($process.ExitCode -notin @(0, 1641, 3010)) { throw ('Installer cancelled or failed: ' + $process.ExitCode) }
    if ($process.ExitCode -eq 0 -and (Test-Path -LiteralPath $env:RA_UPDATE_EXE -PathType Leaf)) {
        # NSIS can offer to start the application itself. Avoid another instance.
        if (-not (Get-Process -Name 'runnerauto' -ErrorAction SilentlyContinue)) {
            Start-Process -FilePath $env:RA_UPDATE_EXE
        }
    }
} catch {
    Write-Error $_ -ErrorAction Continue
    if (Test-Path -LiteralPath $env:RA_UPDATE_EXE -PathType Leaf) {
        if (-not (Get-Process -Id ([int]$env:RA_UPDATE_PID) -ErrorAction SilentlyContinue) -and
            -not (Get-Process -Name 'runnerauto' -ErrorAction SilentlyContinue)) {
            Start-Process -FilePath $env:RA_UPDATE_EXE -ErrorAction SilentlyContinue
        }
    }
    exit 1
}
finally {
    if ($null -ne $guard) { $guard.Dispose() }
}
