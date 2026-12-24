# Cambia el nombre del programa en todas partes, mientras no haya salido nada:
#   .\tools\rename.ps1 -From Brimsy -To OtroNombre
# Solo letras. Deja los cambios sin confirmar, para mirarlos.
param([Parameter(Mandatory = $true)][string]$From, [Parameter(Mandatory = $true)][string]$To)

$ErrorActionPreference = 'Stop'
if ($From -cnotmatch '^[A-Z][A-Za-z]+$' -or $To -cnotmatch '^[A-Z][A-Za-z]+$') { throw 'Los nombres empiezan por mayúscula y solo llevan letras' }
Set-Location (Split-Path -Parent $PSScriptRoot)
if (git status --porcelain) { throw 'Hay cambios sin confirmar' }
$low = $From.ToLower(); $new = $To.ToLower()
foreach ($f in (git grep -Iil $low)) {
    $path = Join-Path (Get-Location) $f
    $bytes = [System.IO.File]::ReadAllBytes($path)
    $bom = $bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF
    $text = [System.IO.File]::ReadAllText($path).Replace($From, $To).Replace($low, $new)
    [System.IO.File]::WriteAllText($path, $text, (New-Object System.Text.UTF8Encoding($bom)))
}
foreach ($f in (git ls-files "*$low*" "*$From*")) { git mv $f $f.Replace($From, $To).Replace($low, $new) }
cargo fmt
git status --short
