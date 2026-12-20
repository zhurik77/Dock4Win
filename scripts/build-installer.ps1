#Requires -Version 7.3
# Build the unsigned, per-user x64 installer and its SHA-256 manifest.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (-not $IsWindows -or [Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'Build on x64 Windows with the MSVC Rust toolchain.'
}
$root = Split-Path -Parent $PSScriptRoot
$priorLto = $env:CARGO_PROFILE_RELEASE_LTO
$priorUnits = $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS
Push-Location $root
try {
    $env:CARGO_PROFILE_RELEASE_LTO = 'thin'
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '8'
    $workspace = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    $version = ($workspace.packages | Where-Object name -eq 'muelle-settings').version
    $frontend = Get-Content -LiteralPath 'apps/settings/package.json' -Raw | ConvertFrom-Json
    if (-not $version -or $frontend.version -ne $version) { throw 'Inconsistent release version.' }

    pnpm --dir apps/settings install --frozen-lockfile
    pnpm --dir apps/settings build
    cargo build --locked --release -p muelle -p muelle-hook -p muelle-settings
    $release = Join-Path $workspace.target_directory 'release'
    $bin = 'apps/settings/src-tauri/binaries'
    New-Item -ItemType Directory -Force -Path $bin | Out-Null
    Copy-Item -LiteralPath "$release/muelle.exe" -Destination "$bin/muelle-x86_64-pc-windows-msvc.exe" -Force
    Copy-Item -LiteralPath "$release/muelle_hook.dll" -Destination "$bin/muelle_hook.dll" -Force
    python scripts/third_party_notices.py
    pnpm --dir apps/settings tauri bundle --bundles nsis --config src-tauri/tauri.bundle.conf.json
    $setup = Get-Item -LiteralPath "$release/bundle/nsis/Dock4Win_$($version)_x64-setup.exe"
    $hash = (Get-FileHash -LiteralPath $setup.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    $manifest = Join-Path $setup.DirectoryName 'SHA256SUMS.txt'
    Set-Content -LiteralPath $manifest -Encoding ascii -Value "$hash  $($setup.Name)"
    Write-Output $setup.FullName, $manifest
} finally {
    $env:CARGO_PROFILE_RELEASE_LTO = $priorLto
    $env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = $priorUnits
    Pop-Location
}
