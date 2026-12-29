# Closes Taskbar Watts and removes its task and folder. PawnIO stays, other programs may use it.
param([switch]$Quiet)
$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
    $more = if ($Quiet) { ' -Quiet' } else { '' }
    Start-Process powershell -Verb RunAs -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`"$more"
    return
}
$name = 'Taskbar Watts'
$folder = Join-Path $env:ProgramFiles $name
$exe = Join-Path $folder 'taskbar-watts.exe'
Set-Location $env:SystemRoot
Unregister-ScheduledTask -TaskName $name -Confirm:$false -ErrorAction SilentlyContinue
Get-Process taskbar-watts -ErrorAction SilentlyContinue | Where-Object Path -eq $exe | Stop-Process -Force -PassThru | Wait-Process -Timeout 10
Start-Sleep 1
foreach ($f in 'taskbar-watts.exe', 'UNINSTALL.cmd', 'uninstall.ps1', 'LICENSE.txt', 'THIRD-PARTY.txt') {
    Remove-Item (Join-Path $folder $f) -Force -ErrorAction SilentlyContinue
}
if ((Test-Path $folder) -and -not (Get-ChildItem $folder -Force)) { Remove-Item $folder -ErrorAction SilentlyContinue }
if (Test-Path $exe) { Write-Host "Could not remove $exe." } else { Write-Host 'Taskbar Watts is removed. The PawnIO driver, if you installed it, is still there.' }
if (-not $Quiet) { Read-Host 'Press Enter to close' }
