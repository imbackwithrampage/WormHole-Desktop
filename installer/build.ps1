# Builds the release exe and the single Windows installer into dist\.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $root

$version = (Select-String -LiteralPath Cargo.toml -Pattern '^version = "(.+)"' | Select-Object -First 1).Matches.Groups[1].Value

# Keep this PC's folder names out of the binary.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$env:CARGO_ENCODED_RUSTFLAGS = @(
    '-C', 'target-feature=+crt-static',
    "--remap-path-prefix=$root=app",
    "--remap-path-prefix=$cargoHome=cargo"
) -join [char]0x1f
# The same for __FILE__ in compiled C code. Quoted, as this folder's path may have spaces. The target's own variable,
# because some build scripts overwrite CFLAGS.
$env:CC_SHELL_ESCAPED_FLAGS = '1'
$env:CFLAGS_x86_64_pc_windows_msvc = "'/d1trimfile:$root\'"

cmd /c "cargo build --release --locked 2>&1"
if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }

# The installer: the app's own installer window (src\setup.rs), LZMA2 compressed into
# one self-extracting file by Inno Setup (installer\wormhole.iss).
$iscc = @(
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Inno Setup 6 (ISCC.exe) was not found.' }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
& $iscc /Qp "/DAppVersion=$version" "/DBinDir=$target\release" installer\wormhole.iss
if ($LASTEXITCODE -ne 0) { throw "ISCC failed ($LASTEXITCODE)" }
Get-Item "dist\WormHole-Setup-$version.exe"
