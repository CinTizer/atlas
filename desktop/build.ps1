# Build AtlasClient (Rust, Windows GNU toolchain).
# MinGW ld cannot handle Cyrillic paths to .rlib files, so keep CARGO_HOME,
# RUSTUP_HOME and the target dir under an ASCII path (C:\Temp\opencode).
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$asciiBase = "C:\Temp\opencode"

$env:RUSTUP_HOME = Join-Path $asciiBase "rustup"
$env:CARGO_HOME = Join-Path $asciiBase "cargo"
$env:CARGO_TARGET_DIR = Join-Path $asciiBase "atlas-rust-target"

$extraPaths = @(
    (Join-Path $env:USERPROFILE ".cargo\bin"),
    (Join-Path $env:USERPROFILE ".mingw\mingw64\bin")
) | Where-Object { Test-Path $_ }
if ($extraPaths.Count -gt 0) {
    $env:Path = ($extraPaths -join ";") + ";" + $env:Path
}

Push-Location $root
try {
    # Windows PowerShell 5.1 turns any native stderr output (e.g. cargo
    # warnings) into a terminating error when ErrorActionPreference is Stop.
    $ErrorActionPreference = "Continue"
    & cargo build --release 2>&1 | ForEach-Object { Write-Host $_ }
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed (exit $LASTEXITCODE)" }
    $ErrorActionPreference = "Stop"

    $dist = Join-Path $root "dist"
    New-Item -ItemType Directory -Force -Path $dist | Out-Null
    $exe = Join-Path $env:CARGO_TARGET_DIR "release\AtlasClient.exe"
    Copy-Item $exe (Join-Path $dist "AtlasClient.exe") -Force
    Write-Host "Done: $(Join-Path $dist 'AtlasClient.exe')"
} finally {
    Pop-Location
}
