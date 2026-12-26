# Install the latest Swarmio release for Windows (x86_64).
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts\install-windows.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\install-windows.ps1 -Version v0.3.0
#
# Downloads the portable release ZIP and SHA256SUMS from GitHub Releases,
# verifies the checksum, and installs a per-user copy with a Start Menu shortcut.
# No administrator rights are required.

[CmdletBinding()]
param(
    [string]$Version = ""
)

$ErrorActionPreference = "Stop"
$Repo = "Its-Satyajit/swarmio"
$Api = "https://api.github.com/repos/$Repo/releases/latest"

if (-not $IsWindows -and $env:OS -ne "Windows_NT") {
    throw "this installer is for Windows; use install-linux.sh on Linux"
}

$rawArch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
$arch = switch ($rawArch.ToUpperInvariant()) {
    "AMD64" { "x86_64" }
    "ARM64" {
        throw "Windows ARM64 builds are not available yet (no verified ARM64 libmpv package)."
    }
    default { throw "unsupported Windows architecture: $rawArch (supported: x86_64)" }
}

$tag = $Version.Trim()
if (-not $tag) {
    Write-Host "Checking the latest GitHub release..."
    try {
        $release = Invoke-RestMethod -Uri $Api -Headers @{
            "User-Agent" = "swarmio-installer"
            "Accept" = "application/vnd.github+json"
        }
    } catch {
        throw "could not read the latest GitHub release: $($_.Exception.Message)"
    }
    $tag = $release.tag_name
    if (-not $tag) { throw "the latest release has no tag name" }
}
if (-not $tag.StartsWith("v")) { $tag = "v$tag" }
$versionNumber = $tag.TrimStart("v")

$asset = "swarmio-$versionNumber-windows-$arch.zip"
$baseUrl = "https://github.com/$Repo/releases/download/$tag"
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("swarmio-install-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null

try {
    $archivePath = Join-Path $tmp $asset
    $sumsPath = Join-Path $tmp "SHA256SUMS"
    Write-Host "Downloading $asset..."
    Invoke-WebRequest -Uri "$baseUrl/$asset" -OutFile $archivePath -UseBasicParsing
    Invoke-WebRequest -Uri "$baseUrl/SHA256SUMS" -OutFile $sumsPath -UseBasicParsing

    Write-Host "Verifying checksum..."
    $sumLine = Get-Content -Path $sumsPath | Where-Object {
        $parts = ($_ -replace "`r", "").Split(" ", 2, [System.StringSplitOptions]::RemoveEmptyEntries)
        $parts.Length -ge 2 -and $parts[1].TrimStart("*") -eq $asset
    } | Select-Object -First 1
    if (-not $sumLine) { throw "SHA256SUMS does not contain an entry for $asset" }
    $expected = ($sumLine -replace "`r", "").Split(" ", 2, [System.StringSplitOptions]::RemoveEmptyEntries)[0]
    $actual = (Get-FileHash -Path $archivePath -Algorithm SHA256).Hash
    if ($actual.ToLowerInvariant() -ne $expected.ToLowerInvariant()) {
        throw "checksum verification failed for $asset (expected $expected, got $actual)"
    }

    $extractDir = Join-Path $tmp "extract"
    Expand-Archive -Path $archivePath -DestinationPath $extractDir -Force
    $exe = Get-ChildItem -Path $extractDir -Recurse -Filter "swarmio.exe" -File |
        Select-Object -First 1
    if (-not $exe) { throw "release archive did not contain swarmio.exe" }
    $sourceDir = Split-Path -Parent $exe.FullName

    $installDir = Join-Path $env:LOCALAPPDATA "Programs\Swarmio"
    if (Get-Process -Name "swarmio" -ErrorAction SilentlyContinue) {
        throw "Swarmio is running. Close it and run this installer again to update."
    }
    if (Get-Process -Name "torrent-video-player" -ErrorAction SilentlyContinue) {
        throw "Torrent Video Player is running. Close it and run this installer again."
    }
    $legacyInstallDir = Join-Path $env:LOCALAPPDATA "Programs\TorrentVideoPlayer"
    if (Test-Path $legacyInstallDir) {
        Remove-Item -Recurse -Force $legacyInstallDir
        Write-Host "Removed old install $legacyInstallDir"
    }
    $legacyShortcut = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Torrent Video Player.lnk"
    if (Test-Path $legacyShortcut) {
        Remove-Item -Force $legacyShortcut
    }
    if (Test-Path $installDir) {
        Write-Host "Updating Swarmio to $versionNumber..."
        Remove-Item -Recurse -Force $installDir
    } else {
        Write-Host "Installing Swarmio $versionNumber..."
    }
    New-Item -ItemType Directory -Force -Path $installDir | Out-Null
    Copy-Item -Path (Join-Path $sourceDir "*") -Destination $installDir -Recurse -Force
    if (-not (Test-Path (Join-Path $installDir "libmpv-2.dll"))) {
        throw "installed package is missing libmpv-2.dll"
    }

    $shortcutPath = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\Swarmio.lnk"
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut($shortcutPath)
    $shortcut.TargetPath = Join-Path $installDir "swarmio.exe"
    $shortcut.WorkingDirectory = $installDir
    $shortcut.Description = "Swarmio"
    $shortcut.Save()

    Write-Host "Installed Swarmio $versionNumber to $installDir"
    Write-Host "Launch it from the Start Menu or run: $installDir\swarmio.exe"
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
