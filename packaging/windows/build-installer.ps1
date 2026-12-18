# Builds TerraForge and its Windows installer on this PC.
#
# From the repository folder, in PowerShell:
#
#   powershell -ExecutionPolicy Bypass -File packaging\windows\build-installer.ps1
#
# Needs Rust (https://rustup.rs) and Inno Setup 6
# (winget install JRSoftware.InnoSetup). The installer lands in
# target\installer\TerraForge-<version>-windows-x64-setup.exe.
# The release workflow runs this same script.

$ErrorActionPreference = 'Stop'
$repo = Resolve-Path (Join-Path $PSScriptRoot '..\..')
Set-Location $repo

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Rust is not installed. Install it from https://rustup.rs, open a new terminal and run this again."
}

# Find Inno Setup's compiler: on PATH, or in the usual install folders.
$iscc = $env:ISCC
if (-not $iscc) { $iscc = (Get-Command iscc.exe -ErrorAction SilentlyContinue).Source }
if (-not $iscc) {
    $roots = @(${env:ProgramFiles(x86)}, $env:ProgramFiles, (Join-Path $env:LOCALAPPDATA 'Programs')) | Where-Object { $_ }
    $iscc = $roots |
        ForEach-Object { Get-ChildItem -Path $_ -Filter 'ISCC.exe' -Recurse -Depth 1 -ErrorAction SilentlyContinue } |
        Where-Object { $_.Directory.Name -like 'Inno Setup*' } |
        Select-Object -First 1 -ExpandProperty FullName
}
if (-not $iscc) {
    throw "Inno Setup is not installed. Run 'winget install JRSoftware.InnoSetup' (or get it from https://jrsoftware.org/isdl.php), then run this again."
}

$meta = cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
$version = ($meta.packages | Where-Object name -eq 'terraforge').version
if (-not $version) { throw "Could not read the terraforge version from Cargo.toml" }

Write-Host "Building TerraForge $version (the first build takes a while)..."
cargo build --release --locked -p terraforge
if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

Write-Host "Building the installer with $iscc ..."
& $iscc "/DAppVersion=$version" packaging\windows\terraforge.iss
if ($LASTEXITCODE -ne 0) { throw "Inno Setup failed" }

$setup = Join-Path $repo "target\installer\TerraForge-$version-windows-x64-setup.exe"
if (-not (Test-Path $setup)) { throw "The installer was not made at $setup" }
Write-Host ""
Write-Host "Done: $setup"
