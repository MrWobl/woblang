#Requires -Version 5.1
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

if ($env:OS -ne 'Windows_NT') {
    Write-Host 'This uninstaller is for Windows only. On Linux/macOS remove ~/.local/bin/woblang manually.' -ForegroundColor Yellow
    exit 0
}

$principal = New-Object Security.Principal.WindowsPrincipal(
    [Security.Principal.WindowsIdentity]::GetCurrent()
)
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Error 'Run PowerShell as Administrator, then re-run uninstall_windows.ps1.'
    exit 1
}

$root = $PSScriptRoot
$exe = Join-Path $root 'bin\woblang.exe'
$binDir = Split-Path -Parent $exe

# Remove PATH entry added by install_windows.ps1.
$machinePath = [Environment]::GetEnvironmentVariable('Path', 'Machine')
if (-not [string]::IsNullOrEmpty($machinePath)) {
    $parts = @($machinePath -split ';' | Where-Object { $_ -and $_ -ne $binDir })
    $newPath = $parts -join ';'
    if ($newPath -ne $machinePath) {
        [Environment]::SetEnvironmentVariable('Path', $newPath, 'Machine')
        Write-Host "Removed from PATH: $binDir" -ForegroundColor Green
    }
}

Remove-Item -Path 'Registry::HKEY_CLASSES_ROOT\.wbl' -Force -ErrorAction SilentlyContinue
Remove-Item -Path 'Registry::HKEY_CLASSES_ROOT\Woblang.Script' -Recurse -Force -ErrorAction SilentlyContinue
Write-Host 'Removed .wbl file association.' -ForegroundColor Green

if (Get-Command ie4uinit.exe -ErrorAction SilentlyContinue) {
    & ie4uinit.exe -show | Out-Null
}
if (-not ('Woblang.Shell' -as [type])) {
    Add-Type -Namespace Woblang -Name Shell -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("shell32.dll")]
public static extern void SHChangeNotify(int eventId, uint flags, System.IntPtr item1, System.IntPtr item2);
'@
}
[Woblang.Shell]::SHChangeNotify(0x08000000, 0x0000, [IntPtr]::Zero, [IntPtr]::Zero)

Write-Host 'Uninstall complete. Files in the release folder were left untouched.' -ForegroundColor Green
