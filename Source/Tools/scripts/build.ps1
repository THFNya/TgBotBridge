param(
    [switch]$Release,
    [switch]$Run
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$cargoHome = Join-Path $root "Tools\toolchain\cargo"
$rustupHome = Join-Path $root "Tools\toolchain\rustup"
$mingw = Join-Path $root "Tools\toolchain\mingw64\mingw64\bin"

if (!(Test-Path (Join-Path $mingw "gcc.exe"))) {
    throw "MinGW not found. Extract winlibs to Tools\toolchain\mingw64."
}
if (!(Test-Path (Join-Path $cargoHome "bin\cargo.exe"))) {
    throw "Rust not found in Tools\toolchain\cargo."
}

# MinGW links a default asInvoker manifest (default-manifest.o). It conflicts
# with our requireAdministrator manifest, so disable it once in this local toolchain.
$defaultManifest = Join-Path $root "Tools\toolchain\mingw64\mingw64\x86_64-w64-mingw32\lib\default-manifest.o"
if (Test-Path $defaultManifest) {
    Rename-Item -LiteralPath $defaultManifest -NewName "default-manifest.o.disabled" -Force
    Write-Host "Disabled MinGW default manifest (asInvoker)"
}

$env:RUSTUP_HOME = $rustupHome
$env:CARGO_HOME = $cargoHome
$env:PATH = "$cargoHome\bin;$mingw;$env:PATH"
$env:CARGO_TARGET_DIR = Join-Path $root "Tools\build\cargo-target"

$config = "debug"
$cargoArgs = @("build")
if ($Release) {
    $config = "release"
    $cargoArgs += "--release"
}

Push-Location (Join-Path $root "Tools\src\app")
try {
    Write-Host "cargo $($cargoArgs -join ' ')"
    & (Join-Path $cargoHome "bin\cargo.exe") @cargoArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed: $LASTEXITCODE" }
} finally {
    Pop-Location
}

# prepare-app.ps1 expects target under Tools\src\app\target by default.
# With CARGO_TARGET_DIR redirect, copy the exe to the expected place first.
$built = Join-Path $env:CARGO_TARGET_DIR "x86_64-pc-windows-gnu\$config\tgbotbridge.exe"
$expectedDir = Join-Path $root "Tools\src\app\target\x86_64-pc-windows-gnu\$config"
New-Item -ItemType Directory -Force -Path $expectedDir | Out-Null
Copy-Item -LiteralPath $built -Destination (Join-Path $expectedDir "tgbotbridge.exe") -Force

& (Join-Path $PSScriptRoot "prepare-app.ps1") -Configuration $config
if ($LASTEXITCODE -ne 0) { throw "prepare-app failed" }

if ($Run) {
    Start-Process -FilePath (Join-Path $root "App\TgBotBridge.exe") -WorkingDirectory (Join-Path $root "App")
}
