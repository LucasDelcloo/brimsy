# The seven clips, as data. Every name, task, file and lyric here is made up.
# Each step runs 'at' milliseconds after recording starts. 'before' runs ahead
# of recording. Edit freely; make-clips.ps1 reads this file.

function Sim($at, $json) { @{ at = $at; do = 'sim'; json = $json } }
function Hover($at) { @{ at = $at; do = 'hover' } }      # pointer onto the notch
function Away($at) { @{ at = $at; do = 'away' } }        # pointer away
function Wheel($at) { @{ at = $at; do = 'wheel' } }      # next page
function Hook($at, $who, $session, $folder, $name, $tool) {
    @{ at = $at; do = 'hook'; who = $who; session = $session; folder = $folder; event = $name; tool = $tool }
}
function Char($at, $c) { @{ at = $at; do = 'char'; c = $c } }
function Key($at, $vk) { @{ at = $at; do = 'key'; vk = $vk } }

$song = '{"media":{"title":"Paper Lanterns","artist":"The Example Band","app":"Music","duration":184,"position":12,"playing":true,"art":"square"}}'

$Scenes = [ordered]@{
    'tour' = @{
        seconds = 11
        settings = @{}
        before = @($song)
        steps = @((Hover 900), (Wheel 2700), (Wheel 4300), (Wheel 5900), (Wheel 7500), (Away 9400))
    }
    'notices' = @{
        seconds = 15
        # The headphones notice needs its toggle, which also starts the real
        # Bluetooth watcher: it is on only for its few seconds.
        settings = @{ huds = @{ brightness = $true }; notices = @{ charger = $true } }
        before = @('{"power":{"charging":false,"percent":64,"ac":false}}')
        steps = @(
            (Sim 800 '{"power":{"charging":true,"percent":64,"ac":true}}'),
            (Sim 4300 '{"settings":{"notices":{"headphones":true}}}'),
            (Sim 4600 '{"bluetooth":{"name":"Example Buds","battery":80}}'),
            (Sim 8000 '{"settings":{"notices":{"headphones":false}}}'),
            (Sim 8400 '{"brightness":70}'),
            (Sim 11000 '{"move":true}')
        )
    }
    'ai-helpers' = @{
        seconds = 14
        settings = @{
            mascot_kind = 'Pixel'; mascot_tint = 'Orange'
            agents = @{ show = 'Always'; done = $true; waits = $true; done_after_s = 0; sound = $false }
            agent_mascots = @{
                codex = @{ on = $true; kind = 'Michi'; tint = 'White' }
                antigravity = @{ on = $true; kind = 'Buh'; tint = 'Blue' }
            }
        }
        steps = @(
            (Hook 700 'claude' 'c1' 'my-app' 'PreToolUse' 'Bash'),
            (Hook 2500 'codex' 'x1' 'website' 'PreToolUse' 'Read'),
            (Hook 4300 'antigravity' 'a1' 'notes' 'PreToolUse' 'Edit'),
            (Hook 6500 'codex' 'x1' 'website' 'Stop' ''),
            (Hook 9800 'claude' 'c1' 'my-app' 'Stop' ''),
            (Hook 12500 'antigravity' 'a1' 'notes' 'Stop' '')
        )
    }
    'step-aside' = @{
        seconds = 7
        settings = @{}
        before = @($song)
        steps = @((Sim 1800 '{"aside":true}'), (Sim 4800 '{"aside":false}'))
    }
    'lyrics' = @{
        seconds = 14
        settings = @{ lyrics_mode = $true; lyrics_online = $true }
        before = @($song)
        steps = @((Hover 1200), (Away 12200))
    }
    'shelf' = @{
        seconds = 7
        page = 'shelf'
        settings = @{}
        steps = @((Hover 800), (Away 5500))
    }
    'settings-search' = @{
        seconds = 9
        settingsWindow = $true
        settings = @{}
        # A first search, not recorded, leaves the window on the Mascot section,
        # so that no display name of this PC is ever in a frame.
        steps = @(
            (Char 900 'g'), (Char 1100 'l'), (Char 1300 'a'), (Char 1500 's'), (Char 1700 's'),
            (Key 3800 0x28), (Key 5300 0x0D)
        )
    }
}
