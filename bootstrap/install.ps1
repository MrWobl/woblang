#Requires -Version 5.1
[CmdletBinding()]
param(
    [string] $Version = 'latest',
    [string] $InstallDir = $(Join-Path $env:LOCALAPPDATA 'Woblang'),
    [switch] $NoPath
)

$ErrorActionPreference = 'Stop'

if ($env:OS -ne 'Windows_NT') {
    Write-Error 'This bootstrap installer is for Windows. Use bootstrap/install.sh on Linux/macOS.'
    exit 1
}

$repo = 'MrWobl/woblang'
$arch = 'x86_64-pc-windows-msvc'
$api = if ($Version -eq 'latest') {
    "https://api.github.com/repos/$repo/releases/latest"
} else {
    "https://api.github.com/repos/$repo/releases/tags/$Version"
}

Write-Host "Resolving Woblang release ($Version)..." -ForegroundColor Cyan
$release = Invoke-RestMethod -Uri $api -Headers @{ 'User-Agent' = 'woblang-installer' }
$tag = $release.tag_name
$asset = $release.assets | Where-Object { $_.name -like "*$arch*.zip" } | Select-Object -First 1
if (-not $asset) {
    throw "No Windows release asset found for $tag ($arch). Check https://github.com/$repo/releases"
}

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("woblang-" + [System.Guid]::NewGuid().ToString('n'))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$zip = Join-Path $tmp $asset.name

Write-Host "Downloading $($asset.name)..." -ForegroundColor Cyan
Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zip -Headers @{ 'User-Agent' = 'woblang-installer' }

Write-Host "Installing to $InstallDir..." -ForegroundColor Cyan
if (Test-Path -LiteralPath $InstallDir) {
    Remove-Item -LiteralPath $InstallDir -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
Expand-Archive -LiteralPath $zip -DestinationPath $tmp -Force

# Archive contains top-level woblang/ folder.
$extracted = Join-Path $tmp 'woblang'
if (-not (Test-Path -LiteralPath $extracted)) {
    $extracted = $tmp
}
Copy-Item -Path (Join-Path $extracted '*') -Destination $InstallDir -Recurse -Force

$binDir = Join-Path $InstallDir 'bin'
if (-not (Test-Path -LiteralPath (Join-Path $binDir 'wo.exe'))) {
    throw "Install failed: wo.exe not found in $binDir"
}

if (-not $NoPath) {
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $parts = @()
    if (-not [string]::IsNullOrEmpty($userPath)) { $parts = $userPath -split ';' | Where-Object { $_ -ne '' } }
    if ($parts -notcontains $binDir) {
        $newPath = if ([string]::IsNullOrEmpty($userPath)) { $binDir } else { $userPath.TrimEnd(';') + ';' + $binDir }
        [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
        $env:Path = "$env:Path;$binDir"
        Write-Host "Added to User PATH: $binDir" -ForegroundColor Green
    } else {
        Write-Host "User PATH already contains: $binDir" -ForegroundColor Green
    }
}

Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue

Write-Host "" 
Write-Host "Woblang $tag installed." -ForegroundColor Green
Write-Host "Open a NEW terminal, then run: wo version" -ForegroundColor Green
Write-Host "Run a script:                 wo run .\script.wbl" -ForegroundColor Green
