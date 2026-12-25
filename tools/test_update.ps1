# Prueba lo que hace el instalador con las opciones del botón de actualizar
# (app/src/services/updater.rs): cierra la copia en marcha, cambia el exe en su
# sitio y vuelve a abrir Brimsy. Para el CI: instala y cierra Brimsy en este
# usuario, así que no se lanza en un PC donde se usa.

$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'Solo en el CI: cerraría el Brimsy de este PC.' }
$root = Split-Path -Parent $PSScriptRoot
$setup = (Get-ChildItem (Join-Path $root 'dist\brimsy-*-x64-setup.exe') | Select-Object -First 1).FullName
$built = Join-Path $root 'target\x86_64-pc-windows-msvc\release\brimsy.exe'
$want = (Get-FileHash $built).Hash
$env:STABAR_HOME = Join-Path $env:RUNNER_TEMP 'brimsy-home'

function Running { @(Get-Process brimsy -ErrorAction SilentlyContinue | Where-Object { -not $_.HasExited }) }

# Espera solo al instalador: `Start-Process -Wait` espera también a lo que él
# abre, y el Brimsy que vuelve a abrir no se cierra solo.
function Setup([string[]]$options) {
    $p = Start-Process $setup -PassThru -ArgumentList (@('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART') + $options)
    # Sin pedirlo ahora, el código de salida se pierde al acabar.
    $null = $p.Handle
    if (-not $p.WaitForExit(120000)) { throw 'El instalador no acaba' }
    if ($p.ExitCode -ne 0) { throw "El instalador acabó con $($p.ExitCode)" }
}

# Con espacios, como en la carpeta de cualquiera.
function Try-Update([string]$dir, [string[]]$more, [bool]$portable) {
    $exe = Join-Path $dir 'brimsy.exe'
    if ($portable) {
        New-Item -ItemType Directory -Force $dir | Out-Null
        # Unos bytes de más al final: corre igual, y se ve si se cambió.
        [IO.File]::WriteAllBytes($exe, [IO.File]::ReadAllBytes($built) + [byte[]](1, 2, 3, 4))
        Start-Process $exe
    } else {
        Setup "/DIR=`"$dir`""
        Start-Process $exe
    }
    Start-Sleep 5
    $before = Running
    if ($before.Count -ne 1) { throw "Brimsy no arrancó antes de actualizar ($($before.Count))" }
    Setup (@('/RELAUNCH=1', "`"/DIR=$dir`"") + $more)
    Start-Sleep 5
    $after = Running
    if ($after.Count -ne 1 -or $after[0].Id -eq $before[0].Id) { throw 'Brimsy no volvió a abrirse' }
    if ($after[0].Path -ne $exe) { throw "Se abrió otro: $($after[0].Path)" }
    if ((Get-FileHash $exe).Hash -ne $want) { throw 'El exe no es el nuevo' }
    if ((Test-Path (Join-Path $dir 'unins000.exe')) -eq $portable) { throw "Desinstalador: al revés de lo esperado en $dir" }
    Start-Process $exe -ArgumentList '--quit' -Wait
    Start-Sleep 2
    if ((Running).Count) { throw 'Brimsy no se cerró' }
    Write-Output "Bien: $dir"
}

$menu = Join-Path ([Environment]::GetFolderPath('Programs')) 'Brimsy.lnk'
Try-Update (Join-Path $env:RUNNER_TEMP 'loose copy') @('/PORTABLE=1') $true
if (Test-Path $menu) { throw 'Una copia suelta no pone nada en el menú Inicio' }
Try-Update (Join-Path $env:RUNNER_TEMP 'installed copy') @() $false
if (-not (Test-Path $menu)) { throw 'Falta Brimsy en el menú Inicio' }
