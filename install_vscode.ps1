#Requires -Version 5.1
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'

function Invoke-Native {
    param(
        [Parameter(Mandatory = $true)][string] $File,
        [Parameter(Mandatory = $true)][string[]] $Arguments
    )
    # Native stderr (VS Code CLI prints crashpad noise on Windows) must not be
    # treated as a terminating error under $ErrorActionPreference = 'Stop'.
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & $File @Arguments 2>&1 | ForEach-Object { Write-Host $_ }
        $nativeExit = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
    if ($nativeExit -ne 0) {
        throw "$File exited with code $nativeExit"
    }
}

$root = $PSScriptRoot
$manifestPath = Join-Path $root 'package.json'
if (-not (Test-Path -LiteralPath $manifestPath)) {
    Write-Error "Missing extension manifest: $manifestPath"
    exit 1
}

$manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
$publisher = $manifest.publisher
$name = $manifest.name
$version = $manifest.version
if (-not $publisher -or -not $name -or -not $version) {
    Write-Error 'package.json must define publisher, name and version.'
    exit 1
}

$vsix = Join-Path $root "woblang-language-$version.vsix"
$code = (Get-Command code.cmd -ErrorAction SilentlyContinue).Source
if (-not $code) {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Microsoft VS Code\bin\code.cmd'),
        'D:\Microsoft VS Code\bin\code.cmd',
        'C:\Program Files\Microsoft VS Code\bin\code.cmd'
    )
    $code = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
}

# Prefer a real VSIX install so VS Code registers the extension in its cache.
if (-not (Test-Path -LiteralPath $vsix) -and (Get-Command npx -ErrorAction SilentlyContinue)) {
    Write-Host 'Packaging VSIX with @vscode/vsce ...' -ForegroundColor Cyan
    Push-Location $root
    try {
        Invoke-Native -File (Get-Command npx).Source -Arguments @('--yes', '@vscode/vsce', 'package', '--out', $vsix)
    } finally {
        Pop-Location
    }
}

if ((Test-Path -LiteralPath $vsix) -and $code) {
    Invoke-Native -File $code -Arguments @('--install-extension', $vsix, '--force')
    Write-Host "Installed VS Code extension from: $vsix" -ForegroundColor Green
    Write-Host 'Reload VS Code (Ctrl+Shift+P -> Developer: Reload Window) to enable .wbl highlighting.' -ForegroundColor Yellow
    Invoke-Native -File $code -Arguments @('--list-extensions', '--show-versions')
    exit 0
}

# Fallback: copy an unpacked extension into the VS Code extensions folder.
$extDir = Join-Path $env:USERPROFILE ".vscode\extensions\$publisher.$name-$version"
New-Item -ItemType Directory -Force -Path $extDir | Out-Null
Copy-Item -LiteralPath $manifestPath -Destination (Join-Path $extDir 'package.json') -Force
Copy-Item -LiteralPath (Join-Path $root 'language-configuration.json') -Destination $extDir -Force
New-Item -ItemType Directory -Force -Path (Join-Path $extDir 'syntaxes') | Out-Null
Copy-Item -LiteralPath (Join-Path $root 'syntaxes\woblang.tmLanguage.json') -Destination (Join-Path $extDir 'syntaxes') -Force
Write-Host "Copied unpacked extension to: $extDir" -ForegroundColor Green
Write-Host 'Reload VS Code (Ctrl+Shift+P -> Developer: Reload Window) to enable .wbl highlighting.' -ForegroundColor Yellow
