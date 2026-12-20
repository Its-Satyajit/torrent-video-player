# Build a Windows release archive for Torrent Video Player.
#
# Links libmpv through libmpv-sys, so mpv-2.dll has to ship next to the binary.
# See docs/PACKAGING.md. This script has not been run on Windows yet: it mirrors
# scripts/package-linux.sh, so expect to fix paths the first time.
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1
#   ... -MpvDll C:\mpv\mpv-2.dll      # explicit DLL when it is not next to cargo's output
[CmdletBinding()]
param(
    [string]$MpvDll = ""
)

$ErrorActionPreference = "Stop"

Set-Location (Join-Path $PSScriptRoot "..")

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value
$arch = switch ($env:PROCESSOR_ARCHITECTURE) {
    "AMD64" { "x86_64" }
    "ARM64" { "arm64" }
    default { $env:PROCESSOR_ARCHITECTURE.ToLowerInvariant() }
}
$name = "torrent-video-player-$version-windows-$arch"
$stage = Join-Path "dist" $name
$bin = Join-Path "target" "release\torrent-video-player.exe"

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "cargo not found; install Rust from https://rustup.rs"
}

cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

if (-not (Test-Path $bin)) { throw "missing $bin" }

# libmpv is loaded from the executable's directory on Windows, so the DLL has
# to sit next to torrent-video-player.exe.
if (-not $MpvDll) {
    foreach ($candidate in @(
        (Join-Path "target" "release\mpv-2.dll"),
        (Join-Path (Split-Path $bin) "mpv-2.dll")
    )) {
        if (Test-Path $candidate) { $MpvDll = $candidate; break }
    }
}
if (-not $MpvDll -and $env:MPV_DLL) { $MpvDll = $env:MPV_DLL }
if (-not $MpvDll -or -not (Test-Path $MpvDll)) {
    Write-Warning "mpv-2.dll not found (pass -MpvDll <path> or set MPV_DLL)."
    Write-Warning "The packaged app will fail to start without it; grab a Windows mpv build"
    Write-Warning "from https://mpv.io/installation/ and copy mpv-2.dll in."
}

if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $stage "licenses") | Out-Null

Copy-Item $bin $stage
if ($MpvDll -and (Test-Path $MpvDll)) {
    Copy-Item $MpvDll $stage
    Write-Host "bundled $MpvDll"
}
Copy-Item README.md, LICENSE -Destination $stage
Copy-Item docs\PACKAGING.md, docs\LICENSE-AUDIT.md -Destination $stage
Copy-Item assets\fonts\OFL.txt -Destination (Join-Path $stage "licenses\OFL-Geist.txt")
Copy-Item assets\licenses\gpui-icons-LICENSE.txt -Destination (Join-Path $stage "licenses\Lucide-ISC.txt")
Copy-Item assets\licenses\gpui-icons-MIT.txt -Destination (Join-Path $stage "licenses\Lucide-Feather-MIT.txt")

$zip = Join-Path "dist" "$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $stage -DestinationPath $zip
Write-Host "packaged $zip"
Write-Host "note: code signing is not configured; add signtool before distributing."
