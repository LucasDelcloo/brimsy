# Draws the notch in all its states, languages and styles into one page to look
# over before a release: dist\sheet\index.html. No window opens, nothing of the
# user's is read or shown. The rules a machine can check are ordinary tests, in
# app\src\app\cases.rs; this is for what only an eye sees.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$out = Join-Path $root 'dist\sheet'
New-Item -ItemType Directory -Force $out | Out-Null
Get-ChildItem $out -Filter *.png | Remove-Item
$env:BRIMSY_SHEET = $out
Push-Location $root
try {
    cargo test -p brimsy --locked --target-dir target/serie write_the_sheet -- --ignored
    if ($LASTEXITCODE -ne 0) { throw 'the sheet could not be drawn' }
}
finally {
    Pop-Location
    Remove-Item Env:BRIMSY_SHEET
}
$titles = [ordered]@{
    'closed-classic.png' = 'Closed, black'; 'closed-smoke.png' = 'Closed, smoked'; 'closed-light.png' = 'Closed, light'
    'visits.png' = 'What the mascot brings'; 'quick.png' = 'Quick notices'; 'notices.png' = 'Notices'; 'timers.png' = 'When a timer ends'; 'pages.png' = 'Pages'; 'empty.png' = 'Pages with nothing in them'; 'panels.png' = 'Panels'
}
$html = '<!doctype html><meta charset="utf-8"><title>Brimsy, every state</title><style>body{margin:24px;background:#14171b;color:#eee;font:15px "Segoe UI",sans-serif}img{max-width:100%;display:block;margin:0 0 32px}</style>'
foreach ($f in $titles.Keys) {
    if (-not (Test-Path (Join-Path $out $f))) { throw "$f is missing" }
    $html += "<h2>$($titles[$f])</h2><a href=`"$f`"><img src=`"$f`"></a>"
}
[IO.File]::WriteAllText((Join-Path $out 'index.html'), $html)
"The sheet: $(Join-Path $out 'index.html')"
