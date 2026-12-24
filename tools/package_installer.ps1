# Arma el instalador de Brimling con Inno Setup (tools\installer.iss):
# dist\brimling-<versión>-<x64|arm64>-setup.exe. La versión sale de Cargo.toml.
#
# Inno Setup 6 tiene que estar instalado; el CI usa el que trae windows-latest.

param(
    [ValidateSet('x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc')][string]$Target = 'x86_64-pc-windows-msvc',
    # Usar el exe ya compilado (el CI compila en su propio paso).
    [switch]$NoBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Select-String -Path 'Cargo.toml' -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw "La versión de Cargo.toml ($version) tiene que ser X.Y.Z" }
$arch = if ($Target -like 'aarch64*') { 'arm64' } else { 'x64' }

if (-not $NoBuild) {
    cargo build -p brimling --release --locked --target $Target
    if ($LASTEXITCODE -ne 0) { throw 'cargo build falló' }
}
$exe = Join-Path $root "target\$Target\release\brimling.exe"
if (-not (Test-Path $exe)) { throw "No está $exe" }

$dist = Join-Path $root 'dist'
$stage = Join-Path $dist "stage-setup-$version-$arch"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item $exe $stage
Copy-Item 'LICENSE' (Join-Path $stage 'LICENSE.txt')
Copy-Item 'THIRD-PARTY-LICENSES.txt' $stage

try {
    $iscc = (Get-Command iscc.exe -ErrorAction SilentlyContinue).Source
    if (-not $iscc) {
        $iscc = @(${env:ProgramFiles(x86)}, $env:ProgramFiles) | Where-Object { $_ } |
            ForEach-Object { Join-Path $_ 'Inno Setup 6\ISCC.exe' } |
            Where-Object { Test-Path $_ } | Select-Object -First 1
    }
    if (-not $iscc) { throw 'No se encontró Inno Setup 6 (ISCC.exe). El instalador no se puede compilar sin él.' }

    & $iscc "/DAppVersion=$version" "/DArch=$arch" "/DStageDir=$stage" "/DOutputDir=$dist" (Join-Path $PSScriptRoot 'installer.iss')
    if ($LASTEXITCODE -ne 0) { throw "ISCC falló ($LASTEXITCODE)" }
} finally {
    Remove-Item -Recurse -Force $stage
}

$setup = Join-Path $dist "brimling-$version-$arch-setup.exe"
if (-not (Test-Path $setup)) { throw "No salió $setup" }
Write-Output "$setup  SHA-256 $((Get-FileHash $setup -Algorithm SHA256).Hash.ToLower())"
