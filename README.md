<h1 align="center"><img src="app/res/brimsy.svg" width="44" align="top" alt=""> Brimsy</h1>

<p align="center">
<a href="https://lucasdelcloo.github.io/brimsy/"><picture>
<source media="(prefers-reduced-motion: reduce) and (prefers-color-scheme: dark)" srcset=".github/readme/hero-still-dark-en.webp">
<source media="(prefers-reduced-motion: reduce)" srcset=".github/readme/hero-still-light-en.webp">
<source media="(prefers-color-scheme: dark)" srcset=".github/readme/hero-dark-en.webp">
<img src=".github/readme/hero-light-en.webp" width="100%" alt="Someone lives at the top of your screen. Brimsy turns the top edge of Windows into a notch with music, timers and tasks, and a mascot that joins in.">
</picture></a>
</p>

<p align="center">
<a href="https://github.com/LucasDelcloo/brimsy/releases/latest"><b>Download for Windows</b></a> &nbsp;·&nbsp;
<a href="https://lucasdelcloo.github.io/brimsy/"><b>Website and live demo</b></a> &nbsp;·&nbsp;
<a href="#install">Install</a> &nbsp;·&nbsp;
<a href="#privacy">Privacy</a> &nbsp;·&nbsp;
<a href="#questions">Questions</a> &nbsp;·&nbsp;
<a href="README.es.md">Español</a>
</p>

<p align="center">
<a href="https://github.com/LucasDelcloo/brimsy/releases/latest"><img src="https://img.shields.io/github/v/release/LucasDelcloo/brimsy?label=release&color=ff8a3d" alt="release"></a>
<a href="https://github.com/LucasDelcloo/brimsy/actions/workflows/ci.yml"><img src="https://github.com/LucasDelcloo/brimsy/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
<img src="https://img.shields.io/badge/Windows-10%20%7C%2011-7b5cff" alt="Windows 10 and 11">
<img src="https://img.shields.io/badge/x64%20%7C%20ARM64-2fbeb4" alt="x64, ARM64">
<a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-8a8a94" alt="MIT"></a>
</p>

Closed, Brimsy is a small clock. Point at it and it opens; turn the wheel or swipe sideways with two fingers to change page. Move away and it is a clock again.

| **Under 1 %** | **3.9 MB** | **2 connections** |
| :-- | :-- | :-- |
| of one processor core and about 50 MB of memory while closed and nothing happens | to download: one native program written in Rust, with no browser engine inside | to the Internet by default: song lyrics, only when you open them, and GitHub for a new version |

## See it in 46 seconds

<p align="center">
<a href="https://lucasdelcloo.github.io/brimsy/#film"><picture>
<source media="(prefers-reduced-motion: reduce)" srcset=".github/readme/film-still.webp">
<img src=".github/readme/film.webp" width="100%" alt="The film in short: music and lyrics, three AI helpers at work, tasks ticked off, a timer that ends in cheers, the battery charging and a scroll through the settings">
</picture></a><br>
Press it to watch with sound.
</p>

## What it does

<table>
<tr>
<td width="50%" valign="top"><img src=".github/readme/music-en.webp" width="100%" alt="The music page: cover, title, progress bar and playback buttons"><br><b>Music and video</b><br>Cover, clickable progress bar, playback and volume, for any player in Windows' media controls.</td>
<td width="50%" valign="top"><img src=".github/readme/lyrics-en.webp" width="100%" alt="Lyrics next to the player, with the current line highlighted"><br><b>Lyrics</b><br>In time with the song. Click a line to jump there.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src=".github/readme/focus-en.webp" width="100%" alt="The Pomodoro page: a ring, a countdown, Break and Focus"><br><b>Pomodoro</b><br>Focus and breaks with your own lengths. When the time is up, your mascot jumps for joy.</td>
<td width="50%" valign="top"><img src=".github/readme/water-en.webp" width="100%" alt="The water page: today's total, the Drink button and a chart by hour"><br><b>Water</b><br>A daily goal, one button per glass, and reminders if you want them.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src=".github/readme/shelf-en.webp" width="100%" alt="The shelf with a picture, two documents and a folder"><br><b>Shelf</b><br>Drop files on the notch and drag them out anywhere. Removing one never deletes the file. New downloads can land on it by themselves.</td>
<td width="50%" valign="top"><img src=".github/readme/clipboard-en.webp" width="100%" alt="The clipboard page with five copied images side by side, one of them pinned, and the buttons Text and Images"><br><b>Clipboard</b><br>Recent texts, and your screenshots and images as small pictures. Pin them, or drag several out at once. What password managers mark as private is never saved.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src=".github/readme/tasks-en.webp" width="100%" alt="The tasks page with three tasks for today and the button to the calendar"><br><b>Tasks and planner</b><br>Type one and press Enter. In the planner, drag tasks between days and give them a time, a note, a colour list or a repeat.</td>
<td width="50%" valign="top"><img src=".github/readme/notices-en.webp" width="100%" alt="Two notices: headphones connected, and the robot saying it is time to move"><br><b>Notices</b><br>Headphones, charger, low battery, a task that is due, Internet lost and back, volume, brightness, Caps Lock. Turn off the ones you don't want.</td>
</tr>
</table>

There is also a page with the batteries of your Bluetooth headphones and mice, Xbox controllers and many wireless mice, keyboards and headsets with their own receiver. Click one for more about it, or to disconnect Bluetooth audio. It is off until you turn it on.

With their own 2.4 GHz receiver or cable it reads many mice, keyboards, headsets and controllers from Razer, ASUS, Logitech, SteelSeries, Corsair, HyperX, Ajazz, Inphic, Glorious, Lamzu, Pulsar, Keychron, 8BitDo, GameSir, Sony and others, thanks to the readers of [BatTray](https://github.com/MertBak/battray) by MertBak.

## Your AI helpers, side by side

Connect a coding tool and a mascot shows what it is doing: thinking, reading, writing, running tests or searching. When several work at once they line up, each in its own colour, and you are told when one is done or needs you.

<table>
<tr>
<td width="50%" valign="top"><img src=".github/readme/helpers-en.webp" width="100%" alt="Three mascots side by side in the notch: a robot writing, a cat running a command and a ghost reading"><br><b>Who is doing what</b><br>Without switching windows.</td>
<td width="50%" valign="top"><img src=".github/readme/done-en.webp" width="100%" alt="A notice: Claude is done, my-app"><br><b>Done, or waiting for you</b><br>With the name of the folder, so you know which one.</td>
</tr>
</table>

Want to know how far along they are? Turn on the **Agents page** in Settings → AI helpers.

<table>
<tr>
<td width="50%" valign="top"><img src=".github/readme/agents-en.webp" width="100%" alt="The Agents page: Claude Code writing at 74%, Codex running at 82% and Antigravity reading"><br><b>All of them</b><br>Each with its own mascot, what it is doing and how full its conversation is.</td>
<td width="50%" valign="top"><img src=".github/readme/agent-en.webp" width="100%" alt="Claude Code up close: context, the five-hour and weekly limits and the tokens of today"><br><b>One up close</b><br>Click one for its context, the limits of your plan and the tokens of today.</td>
</tr>
</table>

The figures are there for Claude Code and Codex; the others show what they are doing. Claude Code's limits count your whole account, the desktop app included. Reading them is a switch of its own and uses no tokens.

Works with **Claude Code**, **Codex**, **Cursor**, **GitHub Copilot**, **Antigravity**, **Qwen Code**, **JetBrains Junie**, **Factory Droid** and **Hermes Agent**. Turn them on in Settings → AI helpers. Codex asks you to approve the hooks once, with `/hooks`, and Hermes when you next open it in a terminal; Cursor and Junie don't say when they need you.

<details>
<summary><b>Let your own scripts report too</b></summary>

Add them under **Your own tools**, copy the command and run it when the job ends:

```
brimsy.exe --helper my-tool --event done
```

The events are `working`, `reading`, `writing`, `running`, `searching`, `waiting`, `done`, `failed` and `stopped`. `--session` and `--folder` tell jobs apart.
</details>

## Four characters

<p align="center"><img src=".github/readme/mascots-en.webp" width="100%" alt="Bolitas humming along, Michi the cat after a drink, Pixel the robot writing and Boo the ghost reading"></p>

They take the clock's place while you are away, sway to your music, get nervous when the battery runs low and doze off when nothing happens. Pick one, give it a name and one of eight colours, and choose how lively it is. Each AI helper can have its own. You can also turn them off.

## Your taskbar, if you like

An experiment, off until you turn it on in Settings → Taskbar: the top row of the open notch gets Start, search, the system icons, a clock and the notifications. Everything opens inside the notch. Swipe down on a page to open a panel, sideways to go round them and up to go back; arrows do the same without a touchpad.

<table>
<tr>
<td width="50%" valign="top"><img src=".github/readme/panel-network-en.webp" width="100%" alt="The network panel: Wi-Fi and Bluetooth switches and three networks"><br><b>Network</b><br>Wi-Fi, Bluetooth and the networks around you. Click one to connect, or to choose whether it connects automatically.</td>
<td width="50%" valign="top"><img src=".github/readme/panel-volume-en.webp" width="100%" alt="The sound panel: speakers, microphone and the volume of two programs"><br><b>Sound</b><br>Outputs, microphone and the volume of each program.</td>
</tr>
<tr>
<td width="50%" valign="top"><img src=".github/readme/panel-calendar-en.webp" width="100%" alt="The calendar panel: December next to the events and tasks of today"><br><b>Calendar</b><br>The month, today's events and your tasks.</td>
<td width="50%" valign="top"><img src=".github/readme/panel-notifications-en.webp" width="100%" alt="The notifications panel with an email and a chat message"><br><b>Notifications</b><br>Read them, clear them, or turn on Do not disturb.</td>
</tr>
</table>

There is more behind the arrow: quick buttons for dark mode, night light, airplane mode and others, brightness, the power mode and the hidden icons. The same row can also be a bar across the whole screen, always there or as a thin line that comes down.

Seeing things twice? The notch can show the notifications of your apps, so they no longer come out in the corner, and hide Windows' own volume and brightness bar. Click a notification and the thing itself opens: that screenshot, that mail. Both are off until you turn them on.

## Make it yours

<p align="center">
<picture>
<source media="(prefers-color-scheme: dark)" srcset=".github/readme/settings-dark-en.webp">
<img src=".github/readme/settings-light-en.webp" width="760" alt="Settings, Appearance: the five styles, the size of the notch and the battery icons">
</picture>
</p>

- **Look.** Five styles, from solid black to liquid glass, several battery icons, and any size from 80 to 160 %.
- **Place.** Any display, your own pages in your own order, and a closed notch that can shrink to a thin line.
- **Sound.** Five sets of alert sounds, or none.
- **Keys.** Shortcuts for every page, the timer, a drink, a new task and Do not disturb.
- **Out of the way.** Hold **Shift** near it, or the mouse's forward button on it, and click what is underneath. Or lock it aside with the mouse's back button or a shortcut: it then moves away by itself whenever the pointer comes close. It hides during full-screen games, videos and presentations, and never takes the keyboard on its own.
- **Language.** English, Spanish, Dutch, German, French and Korean. It follows Windows until you pick one.

Everything changes at once, **Ctrl+F** searches the settings, a small arrow explains more where it helps, and each section can be reset.

## Works with Rusty Files

[Rusty Files](https://github.com/gelenmedya/rustyfiles) is a file manager for Windows with a dock of its own. Brimsy does not need it. With both on your PC, they go together:

- **Its look.** Pick the Rusty Files style and the notch takes over its colours, font, text size and glass, and with HyperGlass so does the Settings window. Change them there and Brimsy follows at once.
- **Its calendars.** The events of the calendars you added to Rusty Files show in the notch's calendar panel, once the taskbar row is on. Nothing to set up twice.
- **Its battery.** The battery on the notch can be the symbol you chose for its dock.

## Install

1. Download `brimsy-<version>-x64-setup.exe` from the [latest release](https://github.com/LucasDelcloo/brimsy/releases/latest), or `arm64` for Windows on ARM.
2. Open it. It installs for you only and needs no administrator rights.
3. To open Settings, click the gear on the open notch or right-click its icon in the taskbar tray.

Prefer no installer? Unzip the `.zip` where you want to keep it and open `brimsy.exe`. Or [build it yourself](CONTRIBUTING.md#build).

**Windows may warn you**, because Brimsy is not code-signed. If you trust the download, choose **More info** and then **Run anyway**. Each release has a `SHA256SUMS.txt` to check your download with:

```powershell
Get-FileHash .\brimsy-* -Algorithm SHA256
```

**Updating** is one click: **Update** in Settings → About, when there is a new version. What changed is in the [changelog](CHANGELOG.md).

**Coming from Notchi?** The first time, Brimsy copies your settings, tasks and saved clipboard; Notchi keeps its own. Close Notchi first, since both sit in the same place, and connect your AI helpers again.

## Privacy

No account and no telemetry. Your settings and data stay in `%APPDATA%\Brimsy`.

- **Lyrics** come from [LRCLIB](https://lrclib.net). It gets the title, artist, album and length, and only when you open the lyrics.
- **New versions.** *Tell me about new versions* asks GitHub for the newest version number when Brimsy starts and every six hours, and sends nothing about you. You can turn it off, and as an add-on of Rusty Files it never asks. Nothing is downloaded until you click **Update**; Brimsy then gets the installer from GitHub, checks it against `SHA256SUMS.txt`, installs it and restarts.

<details>
<summary><b>What it looks at on your PC, and why</b></summary>

- **Clipboard.** Texts stay in memory; images wait in `%LOCALAPPDATA%\Brimsy\clips`. Both are gone when Brimsy closes, unless you turn on *Save clipboard history*.
- **Keyboard.** It never records what you type. To show Caps Lock and the keyboard language it looks at each key and lets it through; with those two displays off, it doesn't look at the keyboard at all.
- **Microphone and camera.** The dot only knows which program uses them, from Windows' own list. Brimsy never listens or looks.
- **Taskbar panels** show your networks, Windows' notifications and the events of the calendars Rusty Files keeps on this PC. They are read while a panel is open and not sent anywhere. With the row on, or with app notifications in the notch, Brimsy also keeps count of Windows' notifications while the notch is closed. When you click one, it reads from Windows' own list what that click should open, and keeps none of it. A Wi-Fi password you type goes to Windows and nowhere else.
- **AI helpers.** Connecting one adds hooks to its own settings, and turning it off removes them. From what a hook hands over, only the kind of step and the folder's name are used. Brimsy also notes which window the helper runs in, so a click can take you there. Nothing is stored or sent anywhere. The Agents page is off until you turn it on. While it is open, Brimsy reads the token counts, the model, the time and the folder's name from the conversations Claude Code and Codex keep on your PC; what was written is not used, and nothing is sent. When several sessions share a folder, Brimsy also looks up what they are called there, to tell them apart on the page and in notices (*Session names*); it never keeps those names. *Read its limits* is a second switch, also off: while the page is open, Brimsy then runs Claude Code's own `/usage` command every five minutes. Claude Code asks Anthropic with its own sign-in, and Brimsy only reads the percentages and when they start again.
- **Administrator rights** are never needed, except to change the 80 % charge limit of some Acer laptops. Windows asks you each time.
- **Starting with Windows.** It asks once, on the notch. Nothing is set until you say yes.
</details>

## Questions

<details>
<summary><b>Does it work with my music player?</b></summary>

If it shows up in Windows' own media controls (the ones above the volume in Quick Settings), yes.
</details>

<details>
<summary><b>Does it cost anything in performance?</b></summary>

Classic, Smoked and Light are the light styles. Frosted and Liquid copy what is behind the notch and keep the graphics card awake: count on more memory and some CPU. A busy mascot takes around 5 % of one core on our laptop; you can turn it off.
</details>

<details>
<summary><b>It covers something I need to click.</b></summary>

Hold **Shift** near it to move it aside, press the mouse's back button on it to keep it aside, right-click it to shrink it to a thin line, make it smaller, or move it to another display. Only the notch itself catches the mouse.
</details>

<details>
<summary><b>How do I remove it?</b></summary>

Uninstall it in Windows' settings. From a zip, run `brimsy.exe --uninstall` and delete its folder. Both also remove Start with Windows and the AI helpers' hooks. Delete `%APPDATA%\Brimsy` too if you don't want your settings.
</details>

Something else, or something broken? [Open an issue](https://github.com/LucasDelcloo/brimsy/issues). Found a security problem? See [SECURITY.md](SECURITY.md). Want to help? [CONTRIBUTING.md](CONTRIBUTING.md) has the build and the rules.

## Where it comes from

Brimsy is built on [**Notchi**](https://github.com/NiAlCa/notchi) by NiAlCa, and is a separate project: report Brimsy's bugs here, not there.

[MIT licence](LICENSE). Keep the licence notice, which credits **NiAlCa** and **Notchi**. The licences of the libraries inside are in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt). The pictures show the app itself, with made-up data; the header and the four characters are drawn with the website's own code.
