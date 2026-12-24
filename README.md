<p align="center"><img src="app/res/brimling.svg" width="96" alt=""></p>

<h1 align="center">Brimling</h1>

<p align="center"><b>A live notch for Windows.</b><br>
Your music, timers, tasks, files and batteries, one glance away at the top of the screen.</p>

<p align="center">
<a href="https://github.com/LucasDelcloo/brimling/releases/latest"><img src="https://img.shields.io/github/v/release/LucasDelcloo/brimling?label=release&color=ff8a3d" alt="Latest release"></a>
<a href="https://github.com/LucasDelcloo/brimling/actions/workflows/ci.yml"><img src="https://github.com/LucasDelcloo/brimling/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
<img src="https://img.shields.io/badge/Windows-10%20%7C%2011-7b5cff" alt="Windows 10 and 11">
<img src="https://img.shields.io/badge/x64%20%7C%20arm64-2fbeb4" alt="x64 and arm64">
<a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-lightgrey" alt="MIT licence"></a>
</p>

<p align="center"><b>English</b> · <a href="README.es.md">Español</a></p>

<p align="center"><img src=".github/readme/notchi-en.webp" width="780" alt="The notch opens from the clock and goes through music, Pomodoro, water, shelf and tasks, closes, and shows that the headphones connected"></p>

Closed, it is a small clock with your battery. Move the pointer onto it and it opens; turn the wheel, or swipe sideways with two fingers on a touchpad, to change page. When something happens, like plugging in the charger, it tells you for a moment and goes back to being a clock.

- **Light.** One program of about 2 MB, written in Rust, with no browser engine inside. With the notch closed and nothing moving it uses 0 % CPU and about 10 MB of memory.
- **Private.** Nothing leaves your PC except lyrics lookups, and only when you open the lyrics.
- **Out of the way.** It never takes the keyboard on its own, and it hides during full-screen games, videos and presentations.

## Install

Download the zip for your PC from the [latest release](https://github.com/LucasDelcloo/brimling/releases/latest) (`x64` for most, `arm64` for ARM), unzip it where you want to keep it and open `brimling.exe`.

- It is not code-signed, so Windows may warn you before opening it. The release has a `SHA256SUMS.txt` to check your download.
- It turns on **Start with Windows** the first time. Turn it off in Settings → General.
- New versions are up to you: download the new zip and replace the file.
- **Coming from Notchi?** The first time, it copies your settings, tasks and saved clipboard. Notchi keeps its own. Close Notchi first, since both sit in the same place, and connect your AI helpers again in Brimling.

To open Settings, click the gear on the open notch or right-click its icon in the taskbar tray. **Ctrl+F** searches them.

## What's inside

<table>
<tr>
<td width="50%"><img src=".github/readme/music-en.webp" alt="Music page: cover, title, progress bar and playback buttons"><br><b>Music</b><br>Cover, progress bar you can click, playback and volume. For Spotify, YouTube in your browser and any player that shows up in Windows' media controls.</td>
<td width="50%"><img src=".github/readme/lyrics-en.webp" alt="Lyrics next to the player, with the current line highlighted"><br><b>Lyrics</b><br>The words in time with the song. Click a line to jump there.</td>
</tr>
<tr>
<td><img src=".github/readme/video-en.webp" alt="Video page: wide thumbnail and 10-second buttons"><br><b>Video</b><br>The whole thumbnail, 10 seconds back and forward, and a button that brings its window to the front.</td>
<td><img src=".github/readme/pomodoro-en.webp" alt="Pomodoro page: ring, countdown, Break and Focus"><br><b>Pomodoro</b><br>Focus and breaks, with your own lengths. When one ends you hear it and the notch opens for a moment.</td>
</tr>
<tr>
<td><img src=".github/readme/shelf-en.webp" alt="Shelf page with an image, two documents and a folder"><br><b>Shelf</b><br>Drop files and folders on the notch, and drag them out anywhere. Removing one never deletes the file.</td>
<td><img src=".github/readme/clipboard-en.webp" alt="Clipboard page with the last copied texts, one of them pinned"><br><b>Clipboard</b><br>The last texts you copied. Click to copy again, pin the ones you reuse. What password managers mark as private is never saved.</td>
</tr>
<tr>
<td><img src=".github/readme/water-en.webp" alt="Water page: litres today, Drink button and hourly chart"><br><b>Water</b><br>Today's total against your goal, an hourly chart and optional reminders.</td>
<td><img src=".github/readme/devices-en.webp" alt="Devices page with the battery of a controller, a mouse, headphones and a keyboard"><br><b>Devices</b><br>The battery of Bluetooth headphones and mice, Xbox controllers and some wireless mice and keyboards. Off until you turn it on.</td>
</tr>
</table>

### Tasks, with a planner

Type a task and press Enter. Open the planner to see the month, drag a task to another day, and give it a time, a note, a colour list or a repeat.

<p align="center"><img src=".github/readme/planner-en.webp" width="780" alt="The planner: December calendar on the left, the tasks of the day and those without a date on the right"></p>

### It tells you, then leaves

Headphones, charger, low battery, a task that is due, water, Internet lost and back; and small displays for volume, brightness, Caps Lock and keyboard language. Turn off the ones you don't want. It can also remind you to move after a long stretch at the PC; that one is off until you turn it on.

<p align="center"><img src=".github/readme/notices-en.webp" width="830" alt="Six notices: headphones connected, charging, low mouse battery, a task due, time to drink water and the volume"></p>

With **Claude Code**, **Codex**, **Cursor**, **GitHub Copilot** or **Antigravity** connected (Settings → Notifications and HUD), it also tells you when they are done, and when they need an answer if they say so (Cursor doesn't). Codex asks you to approve the hooks once, with `/hooks`. Anything else that can run a command can do the same: `brimling.exe --helper "My helper" --event done` (`working`, `reading`, `writing`, `running`, `searching`, `waiting`, `done`, `failed`, `stopped`).

### And when you leave the PC

**Bolitas** takes the clock's place: it blinks, looks around, falls asleep, and says hello when you come back. If you'd rather have someone else, there are also **Michi** the cat, **Pixel** the robot and **Boo** the ghost, in eight colors and with the name you give them. Each AI helper can have its own: an orange Pixel for Claude Code, a blue one for Antigravity. It comes when that helper works, and brings its notices.

<p align="center"><img src=".github/readme/closed-en.webp" width="830" alt="The closed notch with the time, with Bolitas awake and with Bolitas asleep"></p>

## Make it yours

Five styles, from solid black to liquid glass, plus one that follows Rusty Files' own backdrop and accent. Choose the display, the size (80 % to 160 %), which pages you see and in what order, or shrink the closed notch to a thin line. Everything changes at once.

<p align="center">
<picture>
<source media="(prefers-color-scheme: dark)" srcset=".github/readme/settings-dark-en.webp">
<img src=".github/readme/settings-light-en.webp" width="700" alt="Settings, Appearance: the five styles and the liquid glass sliders">
</picture>
</p>

<details>
<summary><b>Every setting</b></summary>

| Section | What you can change |
| --- | --- |
| **General** | Start with Windows · open on hover (fast, normal, slow) or on click · how soon it closes · lift on hover · what a right-click does · language |
| **Display** | Which display shows the notch, or follow the main one · its size |
| **Appearance** | Style, and for the glass ones their blur, transparency, edge, colour and shadow · minimal · battery on the closed notch · date and time format · hide in screenshots, screen sharing and full screen |
| **Pages** | Turn each page on or off and change their order · keep the clipboard history after closing |
| **Notifications and HUD** | Charger, headphones and Internet · how alerts sound: Brimling's own, Windows' or none · volume, brightness, Caps Lock and keyboard language |
| **Devices** | Read wireless batteries · show them in the bar · low battery alert and its threshold |
| **Mascot** | Whether it appears, and after how long · which one, its color and its name, for everything or for each AI helper · whether it also drops by when something happens |
| **Music & video** | Synced lyrics · equalizer and video thumbnail on the closed notch |
| **Pomodoro** | Presets or your own lengths and names · what starts on its own · sound |
| **Water** | Daily goal and sip size · reminders: from, until and how often |
| **Tasks** | "It's time" alerts and how long Snooze waits |

**Reset section**, next to the title of a section you have changed, brings it back to how it came. You can undo it.

</details>

## Your privacy

- The only connection Brimling makes is to [LRCLIB](https://lrclib.net), to ask for a song's lyrics (title, artist, album and length), and only when you open the lyrics.
- It never asks for administrator rights.
- It never records what you type. To show Caps Lock and the keyboard language it looks at each key and lets it through; with those two displays off, it doesn't look at the keyboard at all.
- Connecting an AI helper adds hooks to its own settings, and turning it off removes them. From what a hook hands over, only the kind of step and the folder's name are used; the rest is dropped at once, and nothing is stored or sent anywhere.
- Your settings and data stay in `%APPDATA%\Brimling`.

## Questions

<details>
<summary><b>Does it work with my music player?</b></summary>

If it shows up in Windows' own media controls (the ones above the volume in Quick Settings), yes.
</details>

<details>
<summary><b>Do the glass styles cost more?</b></summary>

Yes. Frosted and Liquid copy what is behind the notch and keep the graphics card awake: count on about 75 MB of memory and some CPU. Classic, Smoked and Light are the light ones.
</details>

<details>
<summary><b>Can it step aside for a moment?</b></summary>

Yes. Move the pointer to it and hold **Shift**, or press the mouse's forward button on it: it shrinks to a line and your clicks go through. Settings → General has other keys.
</details>

<details>
<summary><b>It covers something I need to click.</b></summary>

Right-click the notch to shrink it to a thin line, make it smaller in Settings → General → Display, or move it to another display. Only the notch itself catches the mouse; clicks around it go through.
</details>

<details>
<summary><b>How do I remove it?</b></summary>

First turn off your AI helpers and **Start with Windows** in Settings. Then close it and delete its folder. Your settings stay in `%APPDATA%\Brimling`; delete that folder if you don't want them.
</details>

Something else, or something broken? [Open an issue](https://github.com/LucasDelcloo/brimling/issues).

## Where it comes from

Brimling is built on [**Notchi**](https://github.com/NiAlCa/notchi) by NiAlCa, and is a separate project: report Brimling's bugs here, not there.

## Licence

[MIT](LICENSE). Keep the licence notice, which credits **NiAlCa** and **Notchi**. The licences of the libraries inside are in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt). The images above were drawn by the app itself with made-up data.
