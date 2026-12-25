# Escribe THIRD-PARTY-LICENSES.txt: las bibliotecas que acaban dentro del exe
# (x64 y arm64) y el texto de sus licencias. Se vuelve a lanzar cuando cambia
# Cargo.lock; con -Check solo mira si está al día, para el CI.
param([switch]$Check)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$names = foreach ($t in 'x86_64-pc-windows-msvc', 'aarch64-pc-windows-msvc') {
    cargo tree -p brimsy --locked --target $t -e normal --prefix none --format '{p}'
    if ($LASTEXITCODE -ne 0) { throw 'cargo tree falló' }
}
$inside = @($names | ForEach-Object { ($_ -split ' ')[0..1] -join ' ' } | Sort-Object -Unique)
$meta = cargo metadata --format-version 1 --locked | Out-String | ConvertFrom-Json
$out = New-Object System.Text.StringBuilder
[void]$out.Append("Brimsy includes these works of others, each under its own licence.`n")
foreach ($p in ($meta.packages | Where-Object { $_.source -and $inside -contains "$($_.name) v$($_.version)" } | Sort-Object name, version)) {
    [void]$out.Append("`n" + ('=' * 78) + "`n$($p.name) $($p.version)  ($($p.license))`n$(if ($p.repository) { $p.repository } else { $p.source -replace '^git\+([^?]*).*$', '$1' })`n" + ('=' * 78) + "`n")
    $dir = Split-Path $p.manifest_path
    $texts = @()
    # La de un repositorio con varias bibliotecas está en su raíz, más arriba.
    for ($up = 0; -not $texts -and $up -le $(if ($p.source -like 'git+*') { 2 } else { 0 }); $up++) {
        $texts = @(Get-ChildItem $dir -File | Where-Object { $_.Name -match '^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE)' } | Sort-Object Name)
        $dir = Split-Path $dir
    }
    if (-not $texts) { throw "$($p.name) no trae el texto de su licencia" }
    foreach ($f in $texts) {
        [void]$out.Append("`n" + [System.IO.File]::ReadAllText($f.FullName).Replace("`r`n", "`n").Trim() + "`n")
    }
}
# Lo que no viene de una biblioteca: dibujos y lógica tomados de otros.
[void]$out.Append([System.IO.File]::ReadAllText((Join-Path $PSScriptRoot 'third_party_extra.txt')).Replace("`r`n", "`n"))
$file = Join-Path $root 'THIRD-PARTY-LICENSES.txt'
if ($Check) {
    if ([System.IO.File]::ReadAllText($file).Replace("`r`n", "`n") -ne $out.ToString()) { throw 'THIRD-PARTY-LICENSES.txt no está al día: lance tools\third_party.ps1' }
    Write-Output 'THIRD-PARTY-LICENSES.txt está al día'
} else {
    [System.IO.File]::WriteAllText($file, $out.ToString(), (New-Object System.Text.UTF8Encoding($false)))
    Write-Output $file
}
