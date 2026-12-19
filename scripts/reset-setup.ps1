# Remove only the first-run configuration, preserving installed ports and saves.
$ErrorActionPreference = 'Stop'
$path = Join-Path $env:APPDATA 'RunnerAuto\Config\settings.json'
if (-not (Test-Path -LiteralPath $path)) {
    $path = Join-Path $env:APPDATA 'RunnerAuto\RunnerAuto\config\settings.json'
}
if (Get-Process -Name runnerauto -ErrorAction SilentlyContinue) { throw 'Close RunnerAuto before resetting setup.' }
if (Test-Path -LiteralPath $path) {
    $cfg = Get-Content -LiteralPath $path -Raw | ConvertFrom-Json
    foreach ($key in @('welcome_seen','quick_guide_seen','show_shortcuts_screen','setup_completed')) { $cfg.PSObject.Properties.Remove($key) }
    $cfg.PSObject.Properties.Remove('game_root_dir')
    $temp = "$path.setup-reset.tmp"
    [IO.File]::WriteAllText($temp, ($cfg | ConvertTo-Json -Depth 100), (New-Object Text.UTF8Encoding($false)))
    [IO.File]::Replace($temp, $path, $null)
}
