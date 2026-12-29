# Rellena los manifiestos de tools/winget con una release ya publicada y los
# comprueba. No envía nada: eso se hace a mano, en microsoft/winget-pkgs.
#   ./tools/winget.ps1 -Version 0.9.3
param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [string]$Repo = 'LucasDelcloo/brimsy',
    [string]$Out = "$PSScriptRoot\..\dist\winget"
)
$ErrorActionPreference = 'Stop'

# Las sumas salen de la release y no de dist/: valen las de lo que se descarga.
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$sums = (New-Object Net.WebClient).DownloadString("https://github.com/$Repo/releases/download/v$Version/SHA256SUMS.txt")
function Get-Sum($arch) {
    $m = [regex]::Match($sums, "(?m)^([0-9a-f]{64})\s+brimsy-$([regex]::Escape($Version))-$arch-setup\.exe\s*$")
    if (-not $m.Success) { throw "SHA256SUMS.txt no trae el instalador $arch de $Version" }
    $m.Groups[1].Value.ToUpper()
}
$x64 = Get-Sum 'x64'
$arm64 = Get-Sum 'arm64'

$dir = Join-Path $Out "manifests\l\LucasDelcloo\Brimsy\$Version"
New-Item -ItemType Directory -Force $dir | Out-Null
foreach ($f in Get-ChildItem "$PSScriptRoot\winget\*.yaml") {
    $t = [IO.File]::ReadAllText($f.FullName).Replace('<VERSION>', $Version).Replace('<SHA256_X64>', $x64).Replace('<SHA256_ARM64>', $arm64)
    if ($t -match '<[A-Z0-9_]+>') { throw "$($f.Name): queda un hueco sin rellenar" }
    [IO.File]::WriteAllText((Join-Path $dir $f.Name), $t)
}
if (Get-Command winget -ErrorAction SilentlyContinue) {
    winget validate --manifest $dir --disable-interactivity
    if ($LASTEXITCODE -ne 0) { throw 'winget validate no los da por buenos' }
} else {
    Write-Warning 'winget no está en este PC: sin comprobar'
}
Write-Output (Resolve-Path $dir).Path
