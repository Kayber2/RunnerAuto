# Remove only the first-run configuration, preserving installed ports and saves.
$ErrorActionPreference = 'Stop'
$path = Join-Path $env:APPDATA 'RunnerAuto\RunnerAuto\config\settings.json'
if (Get-Process -Name runnerauto -ErrorAction SilentlyContinue) { throw 'Close RunnerAuto before resetting setup.' }
if (Test-Path -LiteralPath $path) {
    $cfg = Get-Content -LiteralPath $path -Raw | ConvertFrom-Json
    $cfg.PSObject.Properties.Remove('setup_completed')
    $cfg.PSObject.Properties.Remove('game_root_dir')
    $temp = "$path.setup-reset.tmp"
    [IO.File]::WriteAllText($temp, ($cfg | ConvertTo-Json -Depth 100), (New-Object Text.UTF8Encoding($false)))
    [IO.File]::Replace($temp, $path, $null)
}
