# Windows PowerShell 5.1 / PowerShell 7. Run separately from RunnerAuto.
# Measures the launcher and known console helpers, never changes process settings.
[CmdletBinding()]
param(
    [ValidateSet('idle','tray','docked','game','after-game')][string]$Scenario = 'game',
    [ValidateSet('on','off','unspecified')][string]$Mode = 'unspecified',
    [ValidateRange(10,3600)][int]$Seconds = 60,
    [ValidateRange(1,30)][int]$IntervalSeconds = 2,
    [int]$LauncherPid = 0,
    [int[]]$ExcludePid = @(),
    [string]$OutputDirectory = (Join-Path (Get-Location) 'runnerauto-benchmark')
)
$ErrorActionPreference = 'Stop'
if ($LauncherPid -eq 0) {
    $apps = @(Get-Process -Name 'RunnerAuto*' -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -notmatch 'setup|installer' })
    if ($apps.Count -ne 1) { throw 'Specify -LauncherPid for exactly one running RunnerAuto process.' }
    $LauncherPid = $apps[0].Id
}
$launcher = Get-Process -Id $LauncherPid
$rootStart = $launcher.StartTime.Ticks
$cpuCount = [Environment]::ProcessorCount
$helperNames = @('powershell.exe','pwsh.exe','cmd.exe','conhost.exe','OpenConsole.exe')
$previous = @{}
$rows = New-Object 'System.Collections.Generic.List[object]'
$processRows = New-Object 'System.Collections.Generic.List[object]'
$clock = [Diagnostics.Stopwatch]::StartNew()
$lastSample = $null
while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
    $root = Get-Process -Id $LauncherPid -ErrorAction SilentlyContinue
    if (-not $root -or $root.StartTime.Ticks -ne $rootStart) { Write-Warning 'Launcher exited; ending measurement.'; break }
    $snapshot = @(Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId,Name)
    $included = @{$LauncherPid = $true}
    # Traverse only known shell/helper chains; never include engine processes or their children.
    do {
        $added = $false
        foreach ($item in $snapshot) {
            $id = [int]$item.ProcessId
            if ($included.ContainsKey($id) -or ($ExcludePid -contains $id)) { continue }
            if ($included.ContainsKey([int]$item.ParentProcessId) -and (($helperNames -contains $item.Name) -or ($item.Name -like 'PresentMon*.exe'))) {
                $included[$id] = $true; $added = $true
            }
        }
    } while ($added)
    $sampleTime = $clock.Elapsed.TotalSeconds
    $next = @{}; $ram = 0.0; $private = 0.0; $cpuDelta = 0.0; $rootRam = 0.0; $rootPrivate = 0.0; $count = 0; $unmatched = 0
    foreach ($id in $included.Keys) {
        $proc = Get-Process -Id $id -ErrorAction SilentlyContinue
        if (-not $proc) { continue }
        try {
            $identity = "$id/$($proc.StartTime.Ticks)"
            $cpu = [double]$proc.TotalProcessorTime.TotalSeconds
            $next[$identity] = $cpu
            $ram += $proc.WorkingSet64; $private += $proc.PrivateMemorySize64; $count++
            if ($id -eq $LauncherPid) { $rootRam = $proc.WorkingSet64; $rootPrivate = $proc.PrivateMemorySize64 }
            $processCpuPercent = $null
            if ($previous.ContainsKey($identity)) {
                $delta = [Math]::Max(0, $cpu - $previous[$identity])
                $cpuDelta += $delta
                if ($null -ne $lastSample -and $sampleTime -gt $lastSample) {
                    $processCpuPercent = [Math]::Round(100 * $delta / (($sampleTime - $lastSample) * $cpuCount), 4)
                }
            } else { $unmatched++ }
            $processRows.Add([PSCustomObject]@{ Scenario=$Scenario; Mode=$Mode; ElapsedSeconds=[Math]::Round($sampleTime,2); Name=$proc.ProcessName; Pid=$id; WorkingSetMiB=[Math]::Round($proc.WorkingSet64/1MB,2); PrivateMiB=[Math]::Round($proc.PrivateMemorySize64/1MB,2); CPUPercent=$processCpuPercent })
        } catch { Write-Verbose "Process $id disappeared or was inaccessible." }
    }
    $missing = @($previous.Keys | Where-Object { -not $next.ContainsKey($_) }).Count
    $cpuPercent = $null
    # Do not invent CPU for helpers that started or exited between samples.
    if ($null -ne $lastSample -and $sampleTime -gt $lastSample -and $unmatched -eq 0 -and $missing -eq 0) {
        $cpuPercent = [Math]::Round(100 * $cpuDelta / (($sampleTime - $lastSample) * $cpuCount), 4)
    }
    $rows.Add([PSCustomObject]@{ Scenario=$Scenario; Mode=$Mode; ElapsedSeconds=[Math]::Round($sampleTime,2); LauncherMiB=[Math]::Round($rootRam/1MB,2); LauncherPrivateMiB=[Math]::Round($rootPrivate/1MB,2); GroupMiB=[Math]::Round($ram/1MB,2); GroupPrivateMiB=[Math]::Round($private/1MB,2); CPUPercent=$cpuPercent; HelperCount=[Math]::Max(0,$count-1) })
    $previous = $next; $lastSample = $sampleTime
    Start-Sleep -Seconds $IntervalSeconds
}
if ($rows.Count -eq 0) { throw 'No samples collected.' }
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss-fff'
$csv = Join-Path $OutputDirectory "$Scenario-$Mode-$stamp.csv"
$rows | Export-Csv -Path $csv -NoTypeInformation -Encoding UTF8
$summary = foreach ($metric in @('LauncherMiB','LauncherPrivateMiB','GroupMiB','GroupPrivateMiB','CPUPercent','HelperCount')) {
    $values = @($rows | ForEach-Object { $_.$metric } | Where-Object { $null -ne $_ })
    if ($values.Count -gt 0) {
        $stat = $values | Measure-Object -Minimum -Maximum -Average
        [PSCustomObject]@{ Metric=$metric; Samples=$values.Count; Minimum=[Math]::Round($stat.Minimum,3); Average=[Math]::Round($stat.Average,3); Maximum=[Math]::Round($stat.Maximum,3) }
    }
}
$summary | Format-Table -AutoSize
$summary | Export-Csv -Path (Join-Path $OutputDirectory "$Scenario-$Mode-$stamp-summary.csv") -NoTypeInformation -Encoding UTF8
$processCsv = Join-Path $OutputDirectory "$Scenario-$Mode-$stamp-processes.csv"
$processRows | Export-Csv -Path $processCsv -NoTypeInformation -Encoding UTF8
Write-Host "Samples: $csv"
Write-Host "Per-process samples: $processCsv"
Write-Warning 'Helper totals are an estimate of live shell and PresentMon descendants, not Task Manager process grouping. Detached helpers are not counted. CPU samples with process churn are omitted. Working sets may share pages.'
