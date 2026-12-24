# Las notas de una versión: su apartado de CHANGELOG.md, en dist\notes.md.
param([Parameter(Mandatory = $true)][string]$Version)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$text = [System.IO.File]::ReadAllText((Join-Path $root 'CHANGELOG.md'))
$m = [regex]::Match($text, "(?ms)^## $([regex]::Escape($Version))\b[^\n]*\n(.*?)(?=^## |\z)")
if (-not $m.Success -or -not $m.Groups[1].Value.Trim()) { throw "CHANGELOG.md no tiene nada para $Version" }
$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
$out = Join-Path $dist 'notes.md'
[System.IO.File]::WriteAllText($out, $m.Groups[1].Value.Trim() + "`n", (New-Object System.Text.UTF8Encoding($false)))
Write-Output $out
