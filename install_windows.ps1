#Requires -Version 5.1
[CmdletBinding()]
param(
    [ValidateSet('User', 'Machine')]
    [string] $Scope = 'User'
)

$ErrorActionPreference = 'Stop'

if ($env:OS -ne 'Windows_NT') {
    Write-Host 'This installer is for Windows only. On Linux/macOS run: bash install_unix.sh' -ForegroundColor Yellow
    exit 0
}

$principal = New-Object Security.Principal.WindowsPrincipal(
    [Security.Principal.WindowsIdentity]::GetCurrent()
)
$isAdmin = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

if ($Scope -eq 'Machine' -and -not $isAdmin) {
    Write-Error 'Run PowerShell as Administrator for Machine scope, or use -Scope User.'
    exit 1
}

$root = $PSScriptRoot
$binDir = Join-Path $root 'bin'
New-Item -ItemType Directory -Force -Path $binDir | Out-Null

$exe = Join-Path $binDir 'woblang.exe'
$woExe = Join-Path $binDir 'wo.exe'
$icon = Join-Path $root 'icons\woblang.ico'

# Copy fresh binaries from target/release when they are not staged in bin\ yet.
foreach ($name in @('woblang.exe', 'wo.exe')) {
    $target = Join-Path $root "target\release\$name"
    $dest = Join-Path $binDir $name
    if (-not (Test-Path -LiteralPath $dest) -and (Test-Path -LiteralPath $target)) {
        Copy-Item -LiteralPath $target -Destination $dest -Force
    }
}

if (-not (Test-Path -LiteralPath $exe)) {
    Write-Error "Expected $exe. Build with 'cargo build --release' first."
    exit 1
}
if (-not (Test-Path -LiteralPath $woExe)) {
    Write-Host "Note: wo.exe not found. The 'wo run script.wbl' short command is optional." -ForegroundColor Yellow
}

# Add the bin directory to PATH for the chosen scope (without duplicates).
$machinePath = [Environment]::GetEnvironmentVariable('Path', 'Machine')
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
$scopePath = if ($Scope -eq 'Machine') { $machinePath } else { $userPath }
$pathParts = @()
if (-not [string]::IsNullOrEmpty($scopePath)) {
    $pathParts = $scopePath -split ';' | Where-Object { $_ -ne '' }
}
if ($pathParts -notcontains $binDir) {
    $newPath = if ([string]::IsNullOrEmpty($scopePath)) {
        $binDir
    } else {
        $scopePath.TrimEnd(';') + ';' + $binDir
    }
    [Environment]::SetEnvironmentVariable('Path', $newPath, $Scope)
    $env:Path = "$env:Path;$binDir"
    Write-Host "Added to $Scope PATH: $binDir" -ForegroundColor Green
} else {
    Write-Host "$Scope PATH already contains: $binDir" -ForegroundColor Green
}

# Register .wbl -> Woblang.Script -> woblang.exe
# HKCR is the merged view and needs admin; use HKCU\Software\Classes for User scope.
$classesRoot = if ($isAdmin) {
    'Registry::HKEY_CLASSES_ROOT'
} else {
    'Registry::HKEY_CURRENT_USER\Software\Classes'
}
$extKey = Join-Path $classesRoot '.wbl'
$classKey = Join-Path $classesRoot 'Woblang.Script'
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
    Write-Host "Icon not found: $icon. Using the executable icon; place woblang.ico in icons\ and re-run." -ForegroundColor Yellow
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

Write-Host 'Installation complete. Open a new terminal, then: wo run script.wbl' -ForegroundColor Green
