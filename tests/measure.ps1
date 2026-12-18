# Resource measurements on an isolated NEST test instance (own data dir,
# automation channel on). Never touches the user's own instance.
#
#  - startup time (log "starting" -> "ready"), working set, private bytes,
#    handles, GDI and USER objects after start-up;
#  - CPU time consumed over 10 s at rest;
#  - leak loop: settings window, GRID picker, dialog and theme switch opened
#    and closed N times, then the same counters again;
#  - size of the Release executable.
#
# Usage: .\tests\measure.ps1 [-Cycles 30]
param(
    [string]$Exe = "target\t\release\nest.exe",
    [string]$Ctl = "target\t\release\examples\nestctl.exe",
    [string]$DataDir = "$env:TEMP\nest-measure",
    [int]$Cycles = 30
)
$ErrorActionPreference = 'Stop'
Add-Type -Namespace Nest -Name Gui -MemberDefinition @'
[DllImport("user32.dll")] public static extern uint GetGuiResources(System.IntPtr h, uint flags);
'@

function Counters($p) {
    $p.Refresh()
    [pscustomobject]@{
        WorkingSetMB = [math]::Round($p.WorkingSet64 / 1MB, 1)
        PrivateMB    = [math]::Round($p.PrivateMemorySize64 / 1MB, 1)
        Handles      = $p.HandleCount
        Gdi          = [Nest.Gui]::GetGuiResources($p.Handle, 0)
        User         = [Nest.Gui]::GetGuiResources($p.Handle, 1)
    }
}
function Ctl { & $Ctl @args | Out-Null }

if (Test-Path $DataDir) { Remove-Item -Recurse -Force $DataDir }
New-Item -ItemType Directory -Force $DataDir | Out-Null
$env:NEST_AUTOMATION = '1'
$env:NEST_DATA_DIR = $DataDir
$proc = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Seconds 3

# Startup time from the log timestamps.
$log = Get-Content "$DataDir\logs\nest.log"
$t0 = ($log | Select-String 'starting' | Select-Object -First 1).Line.Substring(0, 27)
$t1 = ($log | Select-String 'NEST ready' | Select-Object -First 1).Line.Substring(0, 27)
$startup = ([datetime]$t1 - [datetime]$t0).TotalMilliseconds
Write-Output ("startup: {0:N1} ms" -f $startup)

$start = Counters $proc
Write-Output "after start: $start"

$cpu0 = $proc.TotalProcessorTime
Start-Sleep -Seconds 10
$proc.Refresh()
$idle = ($proc.TotalProcessorTime - $cpu0).TotalMilliseconds
Write-Output ("idle CPU over 10 s: {0:N1} ms" -f $idle)

# Warm-up cycle (first-use caches), then the measured loop.
function Cycle {
    Ctl panel 1; Start-Sleep -Milliseconds 150
    Ctl panel-section 1 1; Ctl panel-close 1
    Ctl picker 1; Start-Sleep -Milliseconds 100; Ctl picker-dismiss
    Ctl dialog-open confirm; Start-Sleep -Milliseconds 150; Ctl dialog-key esc
    Ctl theme-set light; Ctl theme-set dark
    Start-Sleep -Milliseconds 100
}
Cycle
Start-Sleep -Seconds 1
$before = Counters $proc
for ($i = 0; $i -lt $Cycles; $i++) { Cycle }
Start-Sleep -Seconds 2
$after = Counters $proc
Write-Output "before loop: $before"
Write-Output "after $Cycles cycles: $after"

$cpu0 = $proc.TotalProcessorTime
Start-Sleep -Seconds 10
$proc.Refresh()
Write-Output ("idle CPU over 10 s after loop: {0:N1} ms" -f ($proc.TotalProcessorTime - $cpu0).TotalMilliseconds)

& $Ctl quit | Out-Null
Start-Sleep -Milliseconds 800
Write-Output ("test instance exited: " + $proc.HasExited)
Write-Output ("exe size: {0:N0} KB" -f ((Get-Item $Exe).Length / 1KB))
Get-Content "$DataDir\logs\nest.log" | Select-String -Pattern 'WARN|ERROR' | ForEach-Object { $_.Line }
