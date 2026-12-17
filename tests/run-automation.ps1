# Start an isolated NEST test instance (own data dir, own mutex, automation
# channel on), run nestctl commands, convert snapshots to PNG, then quit it.
# It never touches the user's own NEST instance or configuration.
#
# Usage: .\tests\run-automation.ps1 -Exe target\t\release\nest.exe -Commands @('list', ...)
param(
    [string]$Exe = "target\t\release\nest.exe",
    [string]$Ctl = "target\t\release\examples\nestctl.exe",
    [string]$DataDir = "$env:TEMP\nest-automation",
    [string[]]$Commands = @('list'),
    [switch]$KeepData,
    [switch]$KeepRunning
)
$ErrorActionPreference = 'Stop'
if (-not $KeepData -and (Test-Path $DataDir)) { Remove-Item -Recurse -Force $DataDir }
New-Item -ItemType Directory -Force $DataDir | Out-Null
$env:NEST_AUTOMATION = '1'
$env:NEST_DATA_DIR = $DataDir
$proc = Start-Process -FilePath $Exe -PassThru
Start-Sleep -Milliseconds 1500
Add-Type -AssemblyName System.Drawing
foreach ($c in $Commands) {
    Write-Output "> $c"
    if ($c -like 'wait *') { Start-Sleep -Milliseconds ([int]$c.Split(' ')[1]); continue }
    & $Ctl $c.Split(' ')
    if ($c -like 'snapshot *' -or $c -like 'panel-shot *' -or $c -like 'picker-shot *' -or $c -like '*-shot-dpi *') {
        $bmp = $c.Split(' ')[-1]
        Start-Sleep -Milliseconds 100
        if (Test-Path $bmp) {
            $img = [System.Drawing.Image]::FromFile($bmp)
            $img.Save([IO.Path]::ChangeExtension($bmp, '.png'), [System.Drawing.Imaging.ImageFormat]::Png)
            $img.Dispose()
        }
    }
    Start-Sleep -Milliseconds 250
}
$proc.Refresh()
Write-Output ("working set: {0:N1} MB, handles: {1}" -f ($proc.WorkingSet64 / 1MB), $proc.HandleCount)
if (-not $KeepRunning) {
    & $Ctl quit | Out-Null
    Start-Sleep -Milliseconds 800
    Write-Output ("test instance exited: " + $proc.HasExited)
}
Get-Content "$DataDir\logs\nest.log" -ErrorAction SilentlyContinue | Select-String -Pattern 'WARN|ERROR' | ForEach-Object { $_.Line }
