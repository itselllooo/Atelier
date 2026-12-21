<#
.SYNOPSIS
  Measures how much memory and CPU Atelier uses while idle.

.DESCRIPTION
  Start Atelier first, leave it on the Library page and don't touch it. The
  script waits for things to settle, then takes a sample every 2 seconds.
  Memory is the private working set, the number in Task Manager's Memory column.

  The launcher window is the total of atelier.exe and its WebView2 processes.

.EXAMPLE
  npm run measure
#>
param(
  [int]$SettleSeconds = 10,
  [int]$Samples = 15
)

$ErrorActionPreference = 'Stop'

$launcher = @(Get-Process -Name 'atelier' -ErrorAction SilentlyContinue)
if ($launcher.Count -ne 1) {
  Write-Host "Found $($launcher.Count) copies of Atelier running. Start exactly one, then try again."
  exit 1
}
$launcherId = $launcher[0].Id

$helperPath = Join-Path (Split-Path $launcher[0].Path) 'atelier-helper.exe'

# Atelier, every process it started, directly or not, and its helper, which may
# have been running before.
function Get-AtelierProcess {
  $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name, ExecutablePath
  $ids = [System.Collections.Generic.List[uint32]]::new()
  $ids.Add($launcherId)
  for ($i = 0; $i -lt $ids.Count; $i++) {
    foreach ($process in $all) {
      if ($process.ParentProcessId -eq $ids[$i] -and -not $ids.Contains($process.ProcessId)) {
        $ids.Add($process.ProcessId)
      }
    }
  }
  $all | Where-Object { $ids.Contains($_.ProcessId) -or $_.ExecutablePath -eq $helperPath }
}

# CPU seconds used so far. Processes that have ended count as zero.
function Get-CpuSeconds($ids) {
  $total = 0.0
  foreach ($id in $ids) {
    $process = Get-Process -Id $id -ErrorAction SilentlyContinue
    if ($process) { $total += $process.TotalProcessorTime.TotalSeconds }
  }
  $total
}

Write-Host "Waiting $SettleSeconds seconds for Atelier to settle..."
Start-Sleep -Seconds $SettleSeconds

$family = @(Get-AtelierProcess)
$helperIds = @($family | Where-Object Name -eq 'atelier-helper.exe' | ForEach-Object ProcessId)
$windowIds = @($family | Where-Object Name -ne 'atelier-helper.exe' | ForEach-Object ProcessId)

Write-Host "Measuring for $($Samples * 2) seconds..."
$windowCpu = Get-CpuSeconds $windowIds
$helperCpu = Get-CpuSeconds $helperIds
$clock = [System.Diagnostics.Stopwatch]::StartNew()

$windowSamples = @()
$helperSamples = @()
for ($i = 0; $i -lt $Samples; $i++) {
  Start-Sleep -Seconds 2
  $windowBytes = 0
  $helperBytes = 0
  foreach ($row in Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate) {
    if ($windowIds -contains $row.IDProcess) { $windowBytes += $row.WorkingSetPrivate }
    if ($helperIds -contains $row.IDProcess) { $helperBytes += $row.WorkingSetPrivate }
  }
  $windowSamples += $windowBytes / 1MB
  $helperSamples += $helperBytes / 1MB
}

$seconds = $clock.Elapsed.TotalSeconds
# Percent of the whole processor, like Task Manager.
$scale = 100 / $seconds / [Environment]::ProcessorCount
$windowCpu = ((Get-CpuSeconds $windowIds) - $windowCpu) * $scale
$helperCpu = ((Get-CpuSeconds $helperIds) - $helperCpu) * $scale

function Write-Result($name, $values, $cpu, $count) {
  $stats = $values | Measure-Object -Average -Minimum -Maximum
  '{0,-18} {1,6:N1} MB   (from {2:N1} to {3:N1})   CPU {4:N2}%   processes: {5}' -f `
    $name, $stats.Average, $stats.Minimum, $stats.Maximum, $cpu, $count
}

Write-Host ''
Write-Result 'Launcher window' $windowSamples $windowCpu $windowIds.Count
if ($helperIds.Count -gt 0) {
  Write-Result 'Background helper' $helperSamples $helperCpu $helperIds.Count
} else {
  Write-Host 'Background helper  not running'
}
