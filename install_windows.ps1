#Requires -Version 5.1
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

if ($env:OS -ne 'Windows_NT') {
    Write-Host 'This installer is for Windows only. On Linux/macOS run: bash install_unix.sh' -ForegroundColor Yellow
    exit 0
}

$principal = New-Object Security.Principal.WindowsPrincipal(
    [Security.Principal.WindowsIdentity]::GetCurrent()
)
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Error 'Run PowerShell as Administrator, then re-run install_windows.ps1.'
    exit 1
}

$root = $PSScriptRoot
$exe = Join-Path $root 'bin\woblang.exe'
$woExe = Join-Path $root 'bin\wo.exe'
$icon = Join-Path $root 'icons\woblang.ico'

if (-not (Test-Path -LiteralPath $exe)) {
    Write-Error "Expected $exe. Build with 'cargo build --release' and copy the binaries to bin\\."
    exit 1
}

# Short alias: wo run script.wbl
if (Test-Path -LiteralPath $woExe) {
    Write-Host "Short command available: wo.exe" -ForegroundColor Green
} else {
    Write-Host "Note: wo.exe not found next to woblang.exe. The 'wo' short command is optional." -ForegroundColor Yellow
}

$binDir = Split-Path -Parent $exe

# Add the bin directory to the machine PATH (without duplicates).
$machinePath = [Environment]::GetEnvironmentVariable('Path', 'Machine')
$pathParts = @()
if (-not [string]::IsNullOrEmpty($machinePath)) {
    $pathParts = $machinePath -split ';'
}
if ($pathParts -notcontains $binDir) {
    $newPath = if ([string]::IsNullOrEmpty($machinePath)) {
        $binDir
    } else {
        $machinePath.TrimEnd(';') + ';' + $binDir
    }
    [Environment]::SetEnvironmentVariable('Path', $newPath, 'Machine')
    $env:Path = "$env:Path;$binDir"
    Write-Host "Added to PATH: $binDir" -ForegroundColor Green
} else {
    Write-Host "PATH already contains: $binDir" -ForegroundColor Green
}

# Register .wbl -> Woblang.Script -> woblang.exe
$extKey = 'Registry::HKEY_CLASSES_ROOT\.wbl'
$classKey = 'Registry::HKEY_CLASSES_ROOT\Woblang.Script'
$iconKey = Join-Path $classKey 'DefaultIcon'
$commandKey = Join-Path $classKey 'shell\open\command'

New-Item -Path $extKey -Force | Out-Null
Set-ItemProperty -Path $extKey -Name '(Default)' -Value 'Woblang.Script'
Set-ItemProperty -Path $extKey -Name 'Content Type' -Value 'text/plain'

New-Item -Path $classKey -Force | Out-Null
Set-ItemProperty -Path $classKey -Name '(Default)' -Value 'Woblang Source File'

New-Item -Path $iconKey -Force | Out-Null
$iconValue = if (Test-Path -LiteralPath $icon) { "$icon,0" } else { "$exe,0" }
Set-ItemProperty -Path $iconKey -Name '(Default)' -Value $iconValue
if (-not (Test-Path -LiteralPath $icon)) {
    Write-Host "Icon not found: $icon. Using the executable icon; place woblang.ico in icons\\ and re-run." -ForegroundColor Yellow
}

New-Item -Path $commandKey -Force | Out-Null
Set-ItemProperty -Path $commandKey -Name '(Default)' -Value ('"{0}" "%1"' -f $exe)

Write-Host 'Registered .wbl files with woblang.exe.' -ForegroundColor Green

# Refresh Explorer icon cache.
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

Write-Host 'Installation complete. Double-click a .wbl file to run it.' -ForegroundColor Green
