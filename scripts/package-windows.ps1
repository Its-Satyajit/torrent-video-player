# Build a Windows release archive for Torrent Video Player.
#
# Links libmpv through libmpv-sys, so mpv.lib is needed at build time and
# libmpv-2.dll has to ship next to the binary. If target/mpv/mpv.lib is missing
# this script provisions libmpv with scripts/fetch-mpv-windows.ps1.
# See docs/PACKAGING.md.
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File scripts/package-windows.ps1
#   ... -MpvDll C:\mpv\libmpv-2.dll   # explicit DLL when it is not in target/mpv
[CmdletBinding()]
param(
    [string]$MpvDll = ""
)

$ErrorActionPreference = "Stop"

Set-Location (Join-Path $PSScriptRoot "..")

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value
$rawArch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
$arch = switch ($rawArch) {
    "AMD64" { "x86_64" }
    "ARM64" { "arm64" }
    default { $rawArch.ToLowerInvariant() }
}
if ($arch -ne "x86_64") {
    throw "release packaging currently supports x86_64 Windows only (detected $arch)"
}
$name = "torrent-video-player-$version-windows-$arch"
$stage = Join-Path "dist" $name
$bin = Join-Path "target" "release\torrent-video-player.exe"

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "cargo not found; install Rust from https://rustup.rs"
}

# Build-time import library: MPV_LIBS, target/mpv, or provision it now.
$implibDir = $env:MPV_LIBS
if (-not $implibDir -or -not (Test-Path (Join-Path $implibDir "mpv.lib"))) {
    $implibDir = Join-Path "target" "mpv"
}
if (-not (Test-Path (Join-Path $implibDir "mpv.lib"))) {
    Write-Host "mpv.lib not found; provisioning libmpv..."
    & (Join-Path $PSScriptRoot "fetch-mpv-windows.ps1")
    if ($LASTEXITCODE -ne 0) { throw "fetch-mpv-windows.ps1 failed" }
}

cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

if (-not (Test-Path $bin)) { throw "missing $bin" }

# libmpv is loaded from the executable's directory on Windows, so the DLL has
# to sit next to torrent-video-player.exe. The shinchiro mpv build names it
# libmpv-2.dll; older packaging used mpv-2.dll.
if (-not $MpvDll -and $env:MPV_DLL) { $MpvDll = $env:MPV_DLL }
if (-not $MpvDll) {
    foreach ($candidate in @(
        (Join-Path $implibDir "libmpv-2.dll"),
        (Join-Path $implibDir "mpv-2.dll"),
        (Join-Path (Split-Path $bin) "libmpv-2.dll"),
        (Join-Path (Split-Path $bin) "mpv-2.dll")
    )) {
        if (Test-Path $candidate) { $MpvDll = $candidate; break }
    }
}
if (-not $MpvDll -or -not (Test-Path $MpvDll)) {
    throw "libmpv-2.dll not found. Run scripts/fetch-mpv-windows.ps1 first, or pass -MpvDll <path> (or set MPV_DLL). The packaged app cannot start without it."
}

if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $stage "docs") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $stage "licenses") | Out-Null

Copy-Item $bin $stage
Copy-Item $MpvDll $stage
Copy-Item assets\icons\torrent-video-player.ico -Destination $stage
Copy-Item assets\icons\torrent-video-player-dark.ico -Destination $stage
Write-Host "bundled $MpvDll and app icons (light + dark)"
Copy-Item README.md, LICENSE -Destination $stage
Copy-Item docs\PACKAGING.md, docs\LICENSE-AUDIT.md -Destination (Join-Path $stage "docs")
Copy-Item assets\fonts\OFL.txt -Destination (Join-Path $stage "licenses\OFL-Geist.txt")
Copy-Item assets\licenses\gpui-icons-LICENSE.txt -Destination (Join-Path $stage "licenses\Lucide-ISC.txt")
Copy-Item assets\licenses\gpui-icons-MIT.txt -Destination (Join-Path $stage "licenses\Lucide-Feather-MIT.txt")
Copy-Item assets\licenses\mpv-NOTICE.txt -Destination (Join-Path $stage "licenses\mpv-NOTICE.txt")

$zip = Join-Path "dist" "$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $stage -DestinationPath $zip
$sizeMb = [math]::Round((Get-Item $zip).Length / 1MB, 1)
Write-Host "packaged $zip (${sizeMb} MiB)"
Write-Host "note: code signing is not configured; add signtool before distributing."
