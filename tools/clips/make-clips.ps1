<#
.SYNOPSIS
  Records the README clips from a Brimling started here, with made-up data.

.DESCRIPTION
  For each scene in scenes.ps1: starts the given brimling.exe with its own
  temporary settings folder, puts a plain gradient window of its own behind the
  notch, records only that rectangle, stops the process it started and writes
  an animated PNG. It refuses to record if a window of another program reaches
  into the rectangle, or if a Brimling is already running.

  It moves the mouse pointer. Do not touch the PC while it records.
  Close first whatever sits at the top centre of the primary screen (another
  notch such as Notchi, an overlay, an always-on-top window).

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File tools\clips\make-clips.ps1 -Exe target\release\brimling.exe
.EXAMPLE
  ... -Only tour,shelf -Out C:\temp\clips
#>
param(
    [Parameter(Mandatory)][string]$Exe,
    [string]$Out = (Join-Path $PSScriptRoot 'out'),
    [string[]]$Only,
    [int]$Fps = 25,
    [int]$MaxWidth = 900
)
$ErrorActionPreference = 'Stop'
$Exe = (Resolve-Path $Exe).Path
if (-not (Get-Command node -ErrorAction SilentlyContinue)) { throw 'node is needed to write the animations' }

Add-Type -Path (Join-Path $PSScriptRoot 'win.cs') -ReferencedAssemblies System.Drawing, System.Windows.Forms
[void][Clip]::SetProcessDpiAwarenessContext([IntPtr](-4))
. (Join-Path $PSScriptRoot 'scenes.ps1')

# A second Brimling would hand over to the running one, and the test events
# would reach the user's own notch.
if ([Clip]::FindWindow('Brimling.Helper', [NullString]::Value) -ne [IntPtr]::Zero) {
    throw 'A Brimling is already running. Quit it first.'
}
# With Start with Windows on and its target gone, Brimling rewrites the value to
# point at whatever exe it runs from. Do not let a recording do that.
$run = (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue).Brimling
if ($run) {
    $target = if ($run.StartsWith('"')) { $run.Split('"')[1] } else { $run.Split(' ')[0] }
    if (-not (Test-Path -LiteralPath $target)) {
        throw "Start with Windows points to a missing file ($target). Turn it off and on in Brimling first."
    }
}

function Merge($base, $over) {
    foreach ($k in $over.Keys) {
        if ($base[$k] -is [hashtable] -and $over[$k] -is [hashtable]) { Merge $base[$k] $over[$k] } else { $base[$k] = $over[$k] }
    }
}
function Write-Json($path, $value) {
    [IO.File]::WriteAllText($path, ($value | ConvertTo-Json -Depth 12))
}

function New-Home($scene) {
    $hd = Join-Path ([IO.Path]::GetTempPath()) ('brimling-clips-' + [guid]::NewGuid().ToString('N'))
    foreach ($d in $hd, "$hd\files", "$hd\files\Holiday photos", "$hd\profile", "$hd\appdata", "$hd\local",
        "$hd\claude", "$hd\codex", "$hd\copilot") { [void](New-Item -ItemType Directory -Force $d) }

    # Everything that would read something real is off.
    $settings = @{
        settings_version = 6; autostart = $false; autostart_asked = $true
        language = 'En'; language_chosen = $true; style = 'Classic'
        mascot = $true; mascot_mood = 'Quiet'; alert_sound = 'Off'
        equalizer = $false; video_thumb = $false; lyrics_online = $false; lyrics_mode = $false
        keep_clipboard = $false; follow_rusty_skin = $false; hide_fullscreen = $false; hide_in_capture = $false
        pages = @{ music = $false; pomodoro = $true; water = $true; shelf = $true; todo = $true; devices = $false; clipboard = $false }
        notices = @{ charger = $false; headphones = $false; network = $false }
        huds = @{ volume = $false; brightness = $false; caps_lock = $false; language = $false }
        devices = @{ enabled = $false }
        aside = @{ first = 'Off'; second = 'Forward' }
        agents = @{ show = 'Never' }
    }
    Merge $settings $scene.settings
    Write-Json "$hd\settings.json" $settings

    [IO.File]::WriteAllText("$hd\files\Trip plan.docx", '')
    [IO.File]::WriteAllText("$hd\files\Budget.xlsx", '')
    [Clip]::Picture("$hd\files\Mountain.png")

    $now = Get-Date
    $today = $now.ToString('yyyy-MM-dd')
    $later = $now.AddDays(2).ToString('yyyy-MM-dd')
    $water = foreach ($h in 3, 2, 1) {
        $t = $now.AddHours(-$h)
        if ($t.Date -eq $now.Date) { @{ at = @{ year = $t.Year; month = $t.Month; day = $t.Day; hour = $t.Hour; minute = 10; second = 0 }; ml = 250 } }
    }
    $shelf = @('Mountain.png', 'Trip plan.docx', 'Budget.xlsx') | ForEach-Object -Begin { $i = 0 } -Process {
        $i++; @{ id = $i; kind = 'file'; path = "$hd\files\$_" }
    }
    $shelf = @($shelf) + @{ id = 4; kind = 'folder'; path = "$hd\files\Holiday photos" }
    Write-Json "$hd\data.json" @{
        version = 5
        last_page = $(if ($scene.page) { $scene.page } else { 'music' })
        water = @($water)
        todo = @{
            lists = @(@{ id = 1; name = 'Personal'; color = 'violet' }, @{ id = 2; name = 'Work'; color = 'sky' })
            next_id = 4
            tasks = @(
                @{ id = 1; title = 'Water the plants'; date = $today; list = 1 },
                @{ id = 2; title = 'Send the meeting notes'; date = $today; list = 2 },
                @{ id = 3; title = 'Book train tickets'; date = $later; list = 1 }
            )
        }
        shelf = @{ items = $shelf; next_id = 5 }
    }
    return $hd
}

function Send-Hook($s) {
    $json = @{ session_id = $s.session; cwd = "C:\work\$($s.folder)"; hook_event_name = $s.event }
    if ($s.tool) { $json.tool_name = $s.tool }
    $i = New-Object Diagnostics.ProcessStartInfo $Exe, "--helper $($s.who)"
    $i.UseShellExecute = $false; $i.RedirectStandardInput = $true; $i.RedirectStandardOutput = $true
    $p = [Diagnostics.Process]::Start($i)
    $p.StandardInput.Write(($json | ConvertTo-Json -Compress)); $p.StandardInput.Close()
}

function Wait-Window($class, $procId) {
    foreach ($n in 1..100) {
        $h = [Clip]::FindWindow($class, [NullString]::Value)
        if ($h -ne [IntPtr]::Zero -and [Clip]::PidOf($h) -eq $procId) { return $h }
        Start-Sleep -Milliseconds 100
    }
    throw "no $class window from the Brimling started here"
}

$port = 8797
$fake = Start-Process node -ArgumentList "`"$PSScriptRoot\fake-lyrics.mjs`"", $port -PassThru -WindowStyle Hidden
$saved = @{}
$mouse = New-Object Clip+POINT
[void][Clip]::GetCursorPos([ref]$mouse)
[void](New-Item -ItemType Directory -Force $Out)

try {
    foreach ($name in $Scenes.Keys) {
        if ($Only -and $Only -notcontains $name) { continue }
        $scene = $Scenes[$name]
        Write-Host "== $name"
        $hd = New-Home $scene
        $env_ = @{
            STABAR_HOME = $hd; STABAR_SIMULATE = '1'; STABAR_LYRICS_API = "http://127.0.0.1:$port/api"
            STABAR_THEME = 'dark'; STABAR_REST_S = '9999'; STABAR_SLEEP_S = '9999'; STABAR_ANIMATIONS = $null
            USERPROFILE = "$hd\profile"; APPDATA = "$hd\appdata"; LOCALAPPDATA = "$hd\local"
            CLAUDE_CONFIG_DIR = "$hd\claude"; CODEX_HOME = "$hd\codex"; COPILOT_HOME = "$hd\copilot"
        }
        foreach ($k in $env_.Keys) {
            if (-not $saved.ContainsKey($k)) { $saved[$k] = [Environment]::GetEnvironmentVariable($k) }
            [Environment]::SetEnvironmentVariable($k, $env_[$k])
        }
        $proc = $null
        try {
            # The notch sits at the top centre of the primary screen.
            $mid = [int]([Clip]::GetSystemMetrics(0) / 2)
            [void][Clip]::SetCursorPos($mid, [int]([Clip]::GetSystemMetrics(1) * 0.75))
            [Clip]::ShowBackdrop($mid - 100, 0, 200, 50)
            $s = [Clip]::GetDpiForWindow([Clip]::Back) / 96.0
            $area = @{ x = $mid - [int](300 * $s); y = 0; w = [int](600 * $s); h = [int](190 * $s) }
            [void][Clip]::SetWindowPos([Clip]::Back, [IntPtr](-1), $area.x - 40, 0, $area.w + 80, $area.h + 40, 0x10)

            $proc = Start-Process $Exe -PassThru
            $island = Wait-Window 'Brimling.Island' $proc.Id
            $helper = Wait-Window 'Brimling.Helper' $proc.Id
            # Below the island, above everything else.
            [void][Clip]::SetWindowPos([Clip]::Back, $island, 0, 0, 0, 0, 0x13)
            Start-Sleep -Seconds 3
            # From here on the real media sessions are never read; only then is
            # the music page turned on.
            [Clip]::Sim($helper, '{"media":null}')
            [Clip]::Sim($helper, '{"settings":{"pages":{"music":true}}}')
            foreach ($j in $scene.before) { [Clip]::Sim($helper, $j) }
            Start-Sleep -Milliseconds 2500

            $target = $island
            if ($scene.settingsWindow) {
                Start-Process $Exe -ArgumentList '--settings' -Wait
                $target = Wait-Window 'Brimling.Settings' $proc.Id
                # Topmost, over a backdrop that covers it.
                [void][Clip]::SetWindowPos($target, [IntPtr](-1), $mid - [int](440 * $s), [int](60 * $s), 0, 0, 0x1)
                Start-Sleep -Milliseconds 800
                $f = [Clip]::FrameBounds($target)
                $area = @{ x = $f.l; y = $f.t; w = $f.r - $f.l; h = $f.b - $f.t }
                [void][Clip]::SetWindowPos([Clip]::Back, $target, $area.x - 40, $area.y - 40, $area.w + 80, $area.h + 80, 0x10)
            }
            $lp = { param($x, $y) [IntPtr](([int]($y * $s) -shl 16) -bor ([int]($x * $s) -band 0xFFFF)) }
            function Click-Field {
                [void][Clip]::PostMessage($target, 0x201, [IntPtr]1, (& $lp 110 69))
                Start-Sleep -Milliseconds 60
                [void][Clip]::PostMessage($target, 0x202, [IntPtr]0, (& $lp 110 69))
                Start-Sleep -Milliseconds 150
            }
            if ($scene.settingsWindow) {
                Click-Field
                foreach ($c in 'mascot'.ToCharArray()) { [void][Clip]::PostMessage($target, 0x102, [IntPtr][int]$c, [IntPtr]0) }
                Start-Sleep -Milliseconds 400
                [void][Clip]::PostMessage($target, 0x100, [IntPtr]0x0D, [IntPtr]0)
                Start-Sleep -Milliseconds 900
                [void][Clip]::PostMessage($target, 0x100, [IntPtr]0x1B, [IntPtr]0)
                Start-Sleep -Milliseconds 400
                Click-Field
            }

            $frames = Join-Path $Out $name
            if (Test-Path $frames) { Remove-Item "$frames\f*.png", "$frames\delays.txt" -ErrorAction SilentlyContinue }
            [void](New-Item -ItemType Directory -Force $frames)
            $delays = New-Object Collections.Generic.List[int]
            $queue = New-Object Collections.Generic.Queue[object]
            foreach ($step in ($scene.steps | Sort-Object { $_.at })) { $queue.Enqueue($step) }
            $clock = [Diagnostics.Stopwatch]::StartNew()
            $last = 0; $n = 0; $step_ms = [int](1000 / $Fps)
            while ($clock.ElapsedMilliseconds -lt $scene.seconds * 1000) {
                while ($queue.Count -and $queue.Peek().at -le $clock.ElapsedMilliseconds) {
                    $e = $queue.Dequeue()
                    switch ($e.do) {
                        'sim' { [Clip]::Sim($helper, $e.json) }
                        'hook' { Send-Hook $e }
                        'hover' { [void][Clip]::SetCursorPos($mid, [int](12 * $s)) }
                        'away' { [void][Clip]::SetCursorPos($mid, [int](420 * $s)) }
                        'wheel' { [void][Clip]::PostMessage($island, 0x20A, [IntPtr](-7864320), [IntPtr]0) } # -120 notches
                        'char' { [void][Clip]::PostMessage($target, 0x102, [IntPtr][int][char]$e.c, [IntPtr]0) }
                        'key' { [void][Clip]::PostMessage($target, 0x100, [IntPtr]$e.vk, [IntPtr]0) }
                    }
                }
                $bad = [Clip]::Intruder($area.x, $area.y, $area.w, $area.h, $proc.Id)
                if ($bad) { throw "Another window is over the recording area: $bad" }
                $t = [int]$clock.ElapsedMilliseconds
                $file = Join-Path $frames ('f{0:d4}.png' -f $n)
                [Clip]::Save($area.x, $area.y, $area.w, $area.h, $file)
                # And again after: a window that popped up meanwhile is not kept.
                $bad = [Clip]::Intruder($area.x, $area.y, $area.w, $area.h, $proc.Id)
                if ($bad) { Remove-Item $file; throw "Another window is over the recording area: $bad" }
                if ($n) { $delays.Add($t - $last) }
                $last = $t; $n++
                $rest = $step_ms - ([int]$clock.ElapsedMilliseconds - $t)
                if ($rest -gt 0) { Start-Sleep -Milliseconds $rest }
            }
            $delays.Add($step_ms)
            [IO.File]::WriteAllLines("$frames\delays.txt", [string[]]$delays)
            & node "$PSScriptRoot\apng.mjs" $frames (Join-Path $Out "$name.png") $MaxWidth
            if ($LASTEXITCODE) { throw "writing $name.png failed" }
        }
        finally {
            if ($proc -and -not $proc.HasExited) { Stop-Process -Id $proc.Id; $proc.WaitForExit(5000) | Out-Null }
            [Clip]::CloseBackdrop()
            Remove-Item -LiteralPath $hd -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}
finally {
    foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k]) }
    [void][Clip]::SetCursorPos($mouse.x, $mouse.y)
    if ($fake -and -not $fake.HasExited) { Stop-Process -Id $fake.Id }
}
