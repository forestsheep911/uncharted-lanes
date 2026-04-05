$ErrorActionPreference = "Stop"

# Emergency launcher for Windows machines where the rustup proxy
# commands in .cargo\bin are broken. Prefer `cargo run` for normal use.
$toolchainBin = Join-Path $env:USERPROFILE ".rustup\toolchains\stable-x86_64-pc-windows-msvc\bin"
$cargoPath = Join-Path $toolchainBin "cargo.exe"
$rustcPath = Join-Path $toolchainBin "rustc.exe"

if (-not (Test-Path $cargoPath)) {
    throw "找不到 cargo 可执行文件：$cargoPath"
}

if (-not (Test-Path $rustcPath)) {
    throw "找不到 rustc 可执行文件：$rustcPath"
}

$env:RUSTC = $rustcPath
& $cargoPath run
