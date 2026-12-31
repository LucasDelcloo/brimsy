[← Brimsy](../README.md) · [Español](es/privacidad.md)

# Privacy

No account and no telemetry. Your settings and data stay in `%APPDATA%\Brimsy`.

## What goes online

- **Lyrics** come from [LRCLIB](https://lrclib.net). It gets the title, artist, album and length, and only when you open the lyrics.
- **New versions.** *Tell me about new versions* asks GitHub for the newest version number when Brimsy starts and every six hours, and sends nothing about you. You can turn it off, and as an add-on of Rusty Files it never asks. Nothing is downloaded until you click **Update**; Brimsy then gets the installer from GitHub, checks it against `SHA256SUMS.txt`, installs it and restarts.
- **Your calendars**, only if you add one. See [below](#your-calendars).

## What it looks at on your PC, and why

### Clipboard

Texts stay in memory; images wait in `%LOCALAPPDATA%\Brimsy\clips`. Both are gone when Brimsy closes, unless you turn on *Save clipboard history*.

### Keyboard

It never records what you type. To show Caps Lock, Num Lock and the keyboard language, and for the keys that move the notch aside, open its Start or stop the tour (Shift, the Windows key, Escape), it looks at each key and lets it through. With all of that off, it doesn't look at the keyboard at all.

### Files you drag

To show where you can drop a file, Brimsy notices that a drag starts in a file manager, not what you drag. It only learns which files they are when you move them onto the notch. *Show where to drop* turns this off.

### Microphone and camera

The dot only knows which program uses them, from Windows' own list. Brimsy never listens or looks. Clicking the dot, or its key, mutes the microphone in Windows.

### Your calendars

Only if you add one: every half hour Brimsy asks the address you pasted for the calendar, over a secure connection. The address and the copy are encrypted for your Windows account, and removing the calendar deletes both.

### Taskbar panels

They show your networks, Windows' notifications and the events of the calendars Rusty Files keeps on this PC and those you add. They are read while a panel is open and not sent anywhere. With the row on, or with app notifications in the notch, Brimsy also keeps count of Windows' notifications while the notch is closed. When you click one, it reads from Windows' own list what that click should open, and keeps none of it. A Wi-Fi password you type goes to Windows and nowhere else.

### AI helpers

Connecting one adds hooks to its own settings, and turning it off removes them. From what a hook hands over, only the kind of step and the folder's name are used. Brimsy also notes which window the helper runs in, so a click can take you there. Nothing is sent anywhere.

With *Nearly full* on, Brimsy also reads the token counts at the end of a conversation each time Claude Code or Codex finishes an answer, and remembers only that it has warned you.

The Agents page is off until you turn it on. While it is open, Brimsy reads the token counts, the model, the time and the folder's name from the conversations Claude Code and Codex keep on your PC; what was written is not used, and nothing is sent.

When several sessions share a folder, Brimsy also looks up what they are called there, to tell them apart on the page and in notices (*Session names*); it never keeps those names.

*Read its limits* is a second switch, also off: while the page is open, Brimsy then runs Claude Code's own `/usage` command every five minutes. Claude Code asks Anthropic with its own sign-in, and Brimsy only reads the percentages and when they start again.

### Administrator rights

They are never needed, except to change the 80 % charge limit of some Acer laptops. Windows asks you each time.

### Starting with Windows

It asks once, on the notch. Nothing is set until you say yes.
