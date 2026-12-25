<p align="center"><img src="app/res/brimsy.svg" width="96" alt=""></p>

<h1 align="center">Brimsy</h1>

<p align="center"><b>A live notch for Windows.</b><br>
Music, timers, tasks, files and batteries at the top of your screen. Closed, it is a small clock.</p>

<p align="center"><a href="https://github.com/LucasDelcloo/brimsy/releases/latest"><b>Download</b></a> (x64 and ARM64) · <b>English</b> · <a href="README.es.md">Español</a></p>

<p align="center"><img src=".github/readme/notchi-en.webp" width="780" alt="The notch opens from the clock and goes through music, Pomodoro, water, shelf and tasks, closes, and shows that the headphones connected"></p>

<p align="center">
<a href="https://github.com/LucasDelcloo/brimsy/releases/latest"><img src="https://img.shields.io/github/v/release/LucasDelcloo/brimsy?label=release&color=ff8a3d" alt="release"></a>
<a href="https://github.com/LucasDelcloo/brimsy/actions/workflows/ci.yml"><img src="https://github.com/LucasDelcloo/brimsy/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
<img src="https://img.shields.io/badge/Windows-10%20%7C%2011-7b5cff" alt="Windows 10 and 11">
<img src="https://img.shields.io/badge/x64%20%7C%20arm64-2fbeb4" alt="x64, arm64">
<a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-lightgrey" alt="MIT"></a>
</p>

- **Light.** One program of less than 4 MB, written in Rust, with no browser engine inside. Closed and with nothing happening it uses less than 1 % of one processor core and about 50 MB of memory. A busy mascot takes more, around 5 % of one core on our laptop.
- **Private.** Nothing leaves your PC except lyrics lookups, when you open the lyrics, a check for new versions if you switch it on, and the download when you click Update.
- **Out of the way.** It never takes the keyboard on its own, and it hides during full-screen games, videos and presentations.

## Install

Download `brimsy-<version>-x64-setup.exe` from the [latest release](https://github.com/LucasDelcloo/brimsy/releases/latest), or `arm64` for Windows on ARM, and open it. It installs for you only and needs no administrator rights. No release yet? [Build it](CONTRIBUTING.md#build).

Prefer no installer? Unzip the `.zip` where you want to keep it and open `brimsy.exe`.

It is not code-signed, so Windows may warn you before opening it. Each release has a `SHA256SUMS.txt` to check your download. It asks once, on the notch, whether to start with Windows; nothing is set until you say yes. To update, click **Update** in Settings → About when there is a new version, or install or unzip it over the old one.

To open Settings, click the gear on the open notch or right-click its icon in the taskbar tray. **Ctrl+F** searches them.

**Coming from Notchi?** The first time, it copies your settings, tasks and saved clipboard; Notchi keeps its own. Close Notchi first, since both sit in the same place, and connect your AI helpers again.

## What it does

Point at it and it opens; turn the wheel, or swipe sideways with two fingers, to change page.

<table>
<tr>
<td width="50%"><img src=".github/readme/music-en.webp" alt="Music page: cover, title, progress bar and playback buttons"><br><b>Music and video</b><br>Cover, clickable progress bar, playback and volume, for any player in Windows' media controls.</td>
<td width="50%"><img src=".github/readme/lyrics-en.webp" alt="Lyrics next to the player, with the current line highlighted"><br><b>Lyrics</b><br>In time with the song. Click a line to jump there.</td>
</tr>
<tr>
<td><img src=".github/readme/shelf-en.webp" alt="Shelf page with an image, two documents and a folder"><br><b>Shelf</b><br>Drop files on the notch and drag them out anywhere. Removing one never deletes the file.</td>
<td><img src=".github/readme/clipboard-en.webp" alt="Clipboard page with the last copied texts, one of them pinned"><br><b>Clipboard</b><br>Recent copied texts, with pins. What password managers mark as private is never saved.</td>
</tr>
<tr>
<td><img src=".github/readme/pomodoro-en.webp" alt="Pomodoro page: ring, countdown, Break and Focus"><br><b>Pomodoro and water</b><br>Focus and breaks with your own lengths, and a daily water goal with optional reminders.</td>
<td><img src=".github/readme/devices-en.webp" alt="Devices page with the battery of a controller, a mouse, headphones and a keyboard"><br><b>Devices</b><br>Batteries of Bluetooth headphones and mice, Xbox controllers and some wireless mice and keyboards. Off until you turn it on.</td>
</tr>
</table>

**Tasks, with a planner.** Type one and press Enter. The planner shows the month: drag tasks between days and give them a time, a note, a colour list or a repeat.

<p align="center"><img src=".github/readme/planner-en.webp" width="780" alt="The planner: December calendar on the left, the tasks of the day and those without a date on the right"></p>

**It tells you, then leaves.** Headphones, charger, low battery, a task that is due, water, Internet lost and back, and small displays for volume, brightness, Caps Lock and keyboard language. Turn off the ones you don't want.

<p align="center"><img src=".github/readme/notices-en.webp" width="830" alt="Six notices: headphones connected, charging, low mouse battery, a task due, time to drink water and the volume"></p>

**Your taskbar, if you like.** An experiment, off until you turn it on in Settings → Taskbar: the top row of the open notch gets Start, search, the system icons, a clock and the notifications. Start, network, sound, battery and brightness, calendar, notifications and the hidden icons all open in the notch itself, with quick buttons for dark mode, night light, airplane mode and more. Swipe from one to the next. The same row can also be a bar across the whole screen, always there or as a thin line that comes down.

**Instead of Windows' own.** The notch can show the notifications of your apps and hide Windows' volume and brightness bar, so you don't see everything twice. Both are off until you turn them on in Settings → Notifications and HUD.

### AI helpers

With **Claude Code**, **Codex**, **Cursor**, **GitHub Copilot**, **Antigravity**, **Qwen Code**, **JetBrains Junie** or **Factory Droid** connected (Settings → AI helpers), a mascot shows what each one is doing, side by side, and you are told when one is done or needs you (Cursor and Junie don't say when they need you). Codex asks you to approve the hooks once, with `/hooks`.

Your own scripts can report too: add them under **Your own tools**, copy the command and run it when the job ends.

```
brimsy.exe --helper my-tool --event done
```

The events are `working`, `reading`, `writing`, `running`, `searching`, `waiting`, `done`, `failed` and `stopped`. `--session` and `--folder` tell jobs apart.

**Bolitas**, **Michi** the cat, **Pixel** the robot and **Boo** the ghost, in eight colors and with the name you give them, take the clock's place while you are away. Each AI helper can have its own.

<p align="center"><img src=".github/readme/closed-en.webp" width="830" alt="The closed notch with the time, with Bolitas awake and with Bolitas asleep"></p>

## Make it yours

Five styles, from solid black to liquid glass, and one that follows Rusty Files: its colours, font and text size too, as you change them there. As a Rusty Files add-on it starts with that one, and with HyperGlass its Settings window is made of the same glass. Choose the display, the size (80 % to 160 %), the pages and their order, or shrink the closed notch to a thin line. Everything changes at once; settings are searchable and each section can be reset. The interface is in English, Spanish, Dutch, German and French, and follows Windows until you pick one.

<p align="center">
<picture>
<source media="(prefers-color-scheme: dark)" srcset=".github/readme/settings-dark-en.webp">
<img src=".github/readme/settings-light-en.webp" width="700" alt="Settings, Appearance: the five styles and the liquid glass sliders">
</picture>
</p>

## Your privacy

- Out of the box, the only connection Brimsy makes is to [LRCLIB](https://lrclib.net), to ask for a song's lyrics (title, artist, album and length), and only when you open the lyrics.
- **Tell me about new versions** is off until you turn it on. It then asks GitHub once a day for the newest version number. Nothing about you is sent, and nothing is downloaded until you click **Update**. Brimsy then gets the installer from GitHub, checks it against `SHA256SUMS.txt`, installs it and restarts.
- It runs without administrator rights. Only changing the 80 % charge limit of some Acer laptops needs them, and Windows asks you each time.
- The panels of the taskbar row show your networks, Windows' notifications and the events of the calendars Rusty Files keeps on this PC. They are read while a panel is open and not sent anywhere. With the row on, or with app notifications in the notch, Brimsy also keeps count of Windows' notifications while the notch is closed. A Wi-Fi password you type goes to Windows and nowhere else.
- The dot for the microphone and the camera only knows which program uses them, from Windows' own list. Brimsy never listens or looks.
- It never records what you type. To show Caps Lock and the keyboard language it looks at each key and lets it through; with those two displays off, it doesn't look at the keyboard at all.
- Connecting an AI helper adds hooks to its own settings, and turning it off removes them. From what a hook hands over, only the kind of step and the folder's name are used, and nothing is stored or sent anywhere.
- Your settings and data stay in `%APPDATA%\Brimsy`.

## Questions

<details>
<summary><b>Does it work with my music player?</b></summary>

If it shows up in Windows' own media controls (the ones above the volume in Quick Settings), yes.
</details>

<details>
<summary><b>Do the glass styles cost more?</b></summary>

Yes. Frosted and Liquid copy what is behind the notch and keep the graphics card awake: count on more memory and some CPU. Classic, Smoked and Light are the light ones.
</details>

<details>
<summary><b>Can it step aside for a moment?</b></summary>

Yes. Move the pointer to it and hold **Shift**, or press the mouse's forward button on it: it shrinks to a line and your clicks go through. Settings → General has other keys.
</details>

<details>
<summary><b>It covers something I need to click.</b></summary>

Right-click the notch to shrink it to a thin line, make it smaller in the display settings, or move it to another display. Only the notch itself catches the mouse.
</details>

<details>
<summary><b>How do I remove it?</b></summary>

Uninstall it in Windows' settings. From a zip, run `brimsy.exe --uninstall` and delete its folder. Both also remove Start with Windows and the AI helpers' hooks. Delete `%APPDATA%\Brimsy` too if you don't want your settings.
</details>

Something else, or something broken? [Open an issue](https://github.com/LucasDelcloo/brimsy/issues). Found a security problem? See [SECURITY.md](SECURITY.md). Want to help? [CONTRIBUTING.md](CONTRIBUTING.md).

## Where it comes from

Brimsy is built on [**Notchi**](https://github.com/NiAlCa/notchi) by NiAlCa, and is a separate project: report Brimsy's bugs here, not there.

## Licence

[MIT](LICENSE). Keep the licence notice, which credits **NiAlCa** and **Notchi**. The licences of the libraries inside are in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt). The images above were drawn by the app itself with made-up data.
