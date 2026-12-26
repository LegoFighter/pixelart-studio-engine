# The Engine and its player for Windows, built on Windows itself (Rust with the MSVC toolchain, Visual Studio's C++ tools):
#   powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1
# Leaves both programs in target\native\release. scripts/build-windows.sh packs them: EXES=<folder> scripts/build-windows.sh
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
# (the C runtime is linked in, so nobody has to install one; no path of the computer that builds goes into what is handed out,
# neither from Rust nor from Lua's C nor as the name of the debug file)
$env:RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$env:USERPROFILE=/build -C link-arg=/PDBALTPATH:%_PDB%"
$env:CFLAGS = "/d1trimfile:$env:USERPROFILE\"
$env:CARGO_TARGET_DIR = 'target\native'
# (the Rust the other packages are built with, beside whichever is there: rustup toolchain install <version> --profile minimal)
$rust = if ($env:RUST) { $env:RUST } else { '1.100.1' }
$ErrorActionPreference = 'Continue' # (cargo tells its progress on stderr)
cargo "+$rust" build --release --locked -p pxs-player -p pxs-editor
if ($LASTEXITCODE) { exit $LASTEXITCODE }
Get-Item target\native\release\pixelart-studio-engine.exe, target\native\release\pxs-player.exe | ForEach-Object { "$($_.Name) $($_.Length)" }
