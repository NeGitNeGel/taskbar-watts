# Copies Taskbar Watts to Program Files and starts it with every sign-in.
# -Quiet asks nothing and does not install PawnIO.
param([switch]$Quiet)
$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
    $more = if ($Quiet) { ' -Quiet' } else { '' }
    Start-Process powershell -Verb RunAs -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`"$more"
    return
}
$name = 'Taskbar Watts'
# The task runs as administrator, so the program must be where only administrators can change it.
$folder = Join-Path $env:ProgramFiles $name
$exe = Join-Path $folder 'taskbar-watts.exe'
$failed = $false
try {
    $ErrorActionPreference = 'Stop'
    if (-not $Quiet -and -not (Test-Path "$env:ProgramFiles\PawnIO\PawnIOLib.dll")) {
        Write-Host 'Reading the processor needs the free PawnIO driver (https://pawnio.eu).'
        Write-Host 'Without it you still see the battery and the NVIDIA card.'
        if ((Read-Host 'Install PawnIO with winget now? [y/N]') -match '^\s*y') {
            winget install --id namazso.PawnIO -e
            if ($LASTEXITCODE -ne 0) { Write-Host 'PawnIO was not installed. Going on without it.' }
        }
    }
    Get-Process taskbar-watts -ErrorAction SilentlyContinue | Where-Object Path -eq $exe | Stop-Process -Force -PassThru | Wait-Process -Timeout 10
    New-Item -ItemType Directory -Force $folder | Out-Null
    if ($PSScriptRoot -ne $folder) {
        foreach ($f in 'taskbar-watts.exe', 'UNINSTALL.cmd', 'uninstall.ps1', 'LICENSE.txt', 'THIRD-PARTY.txt') {
            Copy-Item (Join-Path $PSScriptRoot $f) $folder -Force
        }
    }
    $user = [Security.Principal.WindowsIdentity]::GetCurrent().Name
    $task = @{
        TaskName  = $name
        Action    = New-ScheduledTaskAction -Execute "`"$exe`""
        Trigger   = New-ScheduledTaskTrigger -AtLogOn -User $user
        Principal = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Highest
        Settings  = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit 0
    }
    Register-ScheduledTask @task -Force | Out-Null
    Start-ScheduledTask -TaskName $name
    Write-Host "Installed in $folder and started."
} catch {
    Write-Host "Error: $_"
    $failed = $true
}
if (-not $Quiet) { Read-Host 'Press Enter to close' }
if ($failed) { exit 1 }
