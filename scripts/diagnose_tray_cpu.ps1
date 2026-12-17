# Read-only CPU sampling for Windows PowerShell 5.1 / PowerShell 7.
# Run separately while RunnerAuto is in the selected window state.
[CmdletBinding()]
param(
    [ValidateSet('visible','minimized','tray','docked','after-game')][string]$Scenario = 'tray',
    [ValidateRange(5,300)][int]$Seconds = 30,
    [int]$LauncherPid = 0,
    [string]$OutputDirectory = (Join-Path (Get-Location) 'runnerauto-benchmark')
)
$ErrorActionPreference = 'Stop'
if ($LauncherPid -eq 0) {
    $apps = @(Get-Process -Name 'RunnerAuto*' -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -notmatch 'setup|installer' })
    if ($apps.Count -ne 1) { throw 'Specify -LauncherPid for exactly one running RunnerAuto process.' }
    $LauncherPid = $apps[0].Id
}
function Read-Snapshot {
    $p = Get-Process -Id $LauncherPid
    $threads = @{}
    foreach ($t in $p.Threads) {
        try {
            # Thread IDs may be reused. Include start time in identity.
            $identity = "$($t.Id)/$($t.StartTime.Ticks)"
            $threads[$identity] = [PSCustomObject]@{
                Tid = $t.Id
                CPUSeconds = $t.TotalProcessorTime.TotalSeconds
            }
        } catch { Write-Verbose 'A thread exited or its timing data was inaccessible.' }
    }
    [PSCustomObject]@{
        ProcessStart = $p.StartTime.Ticks
        CpuSeconds = $p.TotalProcessorTime.TotalSeconds
        Timestamp = [Diagnostics.Stopwatch]::GetTimestamp()
        WorkingSetMiB = [Math]::Round($p.WorkingSet64/1MB,2)
        PrivateMiB = [Math]::Round($p.PrivateMemorySize64/1MB,2)
        Threads = $threads
    }
}
Write-Host "Sampling RunnerAuto PID $LauncherPid ($Scenario) for $Seconds seconds. Keep its window state unchanged."
$a = Read-Snapshot
Start-Sleep -Seconds $Seconds
$b = Read-Snapshot
if ($a.ProcessStart -ne $b.ProcessStart) { throw 'RunnerAuto restarted; discard this sample.' }
$elapsed = ($b.Timestamp - $a.Timestamp) / [double][Diagnostics.Stopwatch]::Frequency
$cores = [Environment]::ProcessorCount
if ($elapsed -le 0) { throw 'Invalid sample interval.' }
$delta = [Math]::Max(0, $b.CpuSeconds - $a.CpuSeconds)
$rows = @(foreach ($key in $b.Threads.Keys) {
    if ($a.Threads.ContainsKey($key)) {
        $t = $b.Threads[$key]
        $d = [Math]::Max(0, $t.CPUSeconds - $a.Threads[$key].CPUSeconds)
        [PSCustomObject]@{
            ThreadId = $t.Tid
            CpuSeconds = [Math]::Round($d,4)
            CPUPercentOfOneCore = [Math]::Round(100*$d/$elapsed,4)
            CPUPercentOfSystem = [Math]::Round(100*$d/($elapsed*$cores),4)
        }
    }
})
$rows = @($rows | Sort-Object CpuSeconds -Descending)
$accounted = [double](($rows | Measure-Object -Property CpuSeconds -Sum).Sum)
$summary = [PSCustomObject]@{
    Scenario = $Scenario
    LauncherPid = $LauncherPid
    Seconds = [Math]::Round($elapsed,2)
    LogicalProcessors = $cores
    CPUPercentOfSystem = [Math]::Round(100*$delta/($elapsed*$cores),4)
    CPUSeconds = [Math]::Round($delta,4)
    WorkingSetMiB = $b.WorkingSetMiB
    PrivateMiB = $b.PrivateMiB
    MatchedThreads = $rows.Count
    UnaccountedCPUSeconds = [Math]::Round([Math]::Max(0,$delta-$accounted),4)
}
$summary | Format-List
$rows | Select-Object -First 10 | Format-Table -AutoSize
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss-fff'
$prefix = Join-Path $OutputDirectory "tray-diagnosis-$Scenario-$stamp"
$summary | Export-Csv "$prefix-summary.csv" -Encoding UTF8 -NoTypeInformation
$rows | Export-Csv "$prefix-threads.csv" -Encoding UTF8 -NoTypeInformation
Write-Host "Reports: $prefix-summary.csv and $prefix-threads.csv"
Write-Warning 'This measures thread timing, not call stacks. Transient or inaccessible threads may be omitted. For exact hot functions use a CPU sampling profiler (WPR/WPA).'
