# Changelog

What changed for the people who use Brimsy. The newest version is on top.

## Unreleased

### New
- Click a network in the network panel and its options open under it: connect or disconnect, and whether Windows connects to it automatically. The info button opens the Wi-Fi page of Windows. Bluetooth devices work the same way.
- *Connect with one click*, in Settings → Taskbar → Panels, connects at once instead. It is off until you turn it on.
- *Network panel colours*, in the same place: all blue, blue and purple, or the accent colour of Rusty Files.

### Better
- Wi-Fi and Bluetooth are both blue in the network panel, also next to Rusty Files, so a red theme does not look like a fault. Switches in the notch take the accent colour, like the buttons next to them.
- The other networks around you show up much sooner when you open the panel.
- A network without internet says so, like the icon above it, instead of Connected.
- With a second screen, the brightness bars are all the same length.

## 0.7.1

### New
- Connects to Hermes Agent: a mascot shows what it is doing, and you hear when it is done or needs you. Turn it on in Settings → AI helpers, then open Hermes once in a terminal: it asks whether Brimsy may listen.

### Better
- Brimsy asks the Rusty Files dock for its icons itself. The next version of the dock only shares them when an add-on asks, so this version is needed there to replace its islands.
- On the Agents page everything stands at the same height, also for a helper without a bar.

## 0.7.0

### New
- An Agents page shows your AI helpers, each with its own little mascot doing what the helper does. For Claude Code and Codex you see how full the conversation is, the limits of your plan and the tokens of today and the last five hours. With several, click one to see all of it. Turn it on in Settings → AI helpers → Agents page.
- *Read its limits* shows how much of your Claude plan is used, for five hours and for the week. It counts your whole account, the desktop app included, and uses no tokens. It needs Claude Code for the terminal, signed in with `claude auth login`.

### Better
- Settings → AI helpers has three parts now: Connections, Agents page, and Notices and mascot.
- The open notch answers the pointer at once, also on a page where little moves.
- After a full-screen video the notch comes back by itself. It could stay away until you switched to another window.

## 0.6.0

### New
- The Clipboard page has two buttons at the top: Text and Images. Screenshots and copied images stand next to each other like the files on the Shelf. Click one to copy it again, drag it into a folder or a chat, or pin it. Select several to copy or remove them together. You can turn images off in Settings → Pages.
- Lock the notch aside: press the mouse's back button on it, or a shortcut of your own, and it moves out of the way by itself whenever the pointer comes close, and returns when it leaves. Press again to unlock. You choose how close, in Settings → General.
- A shortcut can turn Minimal on and off, in Settings → Shortcuts.

### Better
- The mascot drinks smoothly when a shortcut logs a glass, and the bar on the Water page grows along with the litres.
- With Do not disturb on, the mascot stays away: no naps and no greetings.

## 0.5.0

### New
- The taskbar panels go round: from More you swipe or click on to Start, and from Notifications back to Start. Arrows halfway up both sides do it without a touchpad.
- Swipe up with two fingers to go from a panel back to the pages. Without a touchpad there is an arrow at the bottom for it; you can always show it or never.
- Swipe down on a page to open a panel: More, or the one you choose in Settings → Taskbar.
- If a panel closes and leaves the pointer below the notch, the notch waits a moment for you to move up. You choose how long, or not at all.
- Many more wireless devices tell their battery: mice, keyboards, headsets and controllers with their own 2.4 GHz receiver, from Razer, ASUS, SteelSeries, Corsair, HyperX, Logitech, Ajazz, Inphic, Glorious, Lamzu, Pulsar, Keychron, 8BitDo, GameSir, Sony and others, and also a UPS on USB. Sony, Nothing and Galaxy earbuds tell the left one, the right one and some their case. As before, it is off until you turn on Settings → Devices → Read device battery.
- The battery panel lists those devices too, the emptiest first. On a PC without a battery of its own, the icon of the emptiest device stands in the taskbar row and opens that panel.
- The Devices page shows each device in a tile, with the battery drawn in the style you chose. Click one to see how it is connected, each earbud and the case, and to disconnect a Bluetooth audio device or hide it. Prefer a list? Settings → Devices.
- The notices for the charger, headphones and a low battery draw the battery in your style too, instead of a ring, and so do the devices along the top of the notch.

### Better
- Settings explains more: rows that said nothing have a line now, and a small arrow opens a longer explanation where one helps. The width of the open notch, the closed notch, the full-width bar and the Devices page are picked from small pictures.
- The sound panel shows what each device is with its own icon, a clear highlight under the pointer and what a click does. The microphone in use has its name there too; click it to pick another.
- "Hide the notch" is now in Settings → General, under Behavior.
- A Bluetooth mouse, keyboard or controller gets its own icon even when its name does not say what it is.

### Fixed
- The notch stays, open or closed, while you cut out a screenshot, unless you hide it from captures. It went away because Windows counts the Snipping Tool as full screen, and because Win+Shift+S holds the key that moves the notch aside.

## 0.4.4

### Fixed
- Holding down a volume or brightness key no longer makes Windows' own bar flicker beside the one in the notch.

## 0.4.3

### Better
- The battery in the notch is a block with the percentage in it, as in Rusty Files' dock. If you already have Brimsy, your style stays; the ring is still there in Settings → Size and content.

## 0.4.2

### Better
- Installed on its own next to Rusty Files, Brimsy now follows all of its look: the font, the text size, the colours and HyperGlass behind the Settings window too, and at once. Until now only the add-on did. Pick "Rusty Files" in Settings → Appearance.
- The switch that puts Rusty Files' side islands away is only there when the Rusty Files on your PC can do that.

### Fixed
- With app notifications in the notch, Windows' Do not disturb goes back to how you had it: it stays on if it was on before Brimsy, and it no longer stays on after a crash.
- With Rusty Files' dock running, the Windows key could open two Start menus: Rusty Files' and the one in the notch.
- After Rusty Files closed, its last number stayed on the bell when Windows does not let Brimsy count your notifications.

## 0.4.1

### New
- When Rusty Files uses HyperGlass, the Settings window of its Brimsy add-on is drawn with the same glass, with your values for frost, tint, refraction, saturation and surface. If the glass cannot start, the window uses Acrylic.

## 0.4.0

### New
- The arrow in the top row opens a panel in the notch with the rest: quick buttons, brightness, the power mode, the charge limit and the icons of your background programs.
- Start opens in the notch too: your pinned apps, all apps, a search field and the power buttons. The Windows key can open it as well; Windows' own shortcuts with that key keep working.
- Swipe with two fingers from one panel to the next: more, network, sound, battery, calendar and notifications.
- App notifications can appear in the notch instead of at the bottom right. Click one to open its app. Off until you turn it on, because it keeps Windows' Do not disturb on meanwhile.
- Windows' own volume and brightness bar can be hidden, as the notch already shows them.
- Choose how wide the open notch is. Its height stays the same.
- An experiment: the top row as a bar across the whole screen, always there or as a thin line that comes down when you move the pointer to it.
- Five alert sounds to choose from: bells, marimba, glass, soft and arcade.
- What's new, in Settings → About, and a short message after an update.
- Update Brimsy with one click, in Settings → About or on the message about a new version. It downloads the installer, checks it and restarts. Nothing is downloaded until you click.

### Better
- The sound panel always names the device that plays, and shows the volume of every program that can make sound.
- Clearing notifications wipes them away one after the other, and the number on the bell shrinks away with them.
- The taskbar has its own section in Settings.

### Fixed
- The number on the bell stayed after all notifications were cleared.
- The battery's bar is blue while the charge limit holds it, also on laptops that keep saying they charge.

## 0.3.0

The first version under its own name, built on [Notchi 0.2.0](https://github.com/NiAlCa/notchi/releases/tag/v0.2.0).

### New
- Connects to Claude Code, Codex, Cursor, GitHub Copilot, Antigravity, Qwen Code, JetBrains Junie and Factory Droid: a mascot shows what each one is doing, side by side, and you hear when one is done or needs you.
- Your own scripts can report too: add them in Settings, with their own name, mascot and test button.
- Dutch, German and French, next to English and Spanish.
- An installer for x64 and Arm that needs no administrator rights. Uninstalling also removes Start with Windows and the AI helpers' hooks.
- Settings → About checks for new versions when you ask, or once a day if you switch it on. It never installs anything itself.
- Four mascots with their own colors and names. They peek in, breathe while they sleep and react to what happens.
- Hold Shift near the notch, or the mouse's forward button on it, to move it aside and click what is underneath.
- Settings can be searched, are grouped in one page you glide through, and each section can be reset.
- Swipe between pages with a touchpad, and drag pages into your own order.
- A reminder to move after a long stretch at the PC, off until you turn it on.
- Its own alert sounds.
- As a Rusty Files add-on it follows the look of Rusty Files at once: theme, colours, font, text size, backdrop and language. The mascots keep their own colours, and you can still pick another style.
- Keyboard shortcuts, in Settings → Shortcuts: open or close the notch, open it on any page, start and pause the timer, log a drink (the mascot takes a sip while you see today's total), add a task and more. None is set until you choose one.
- Do not disturb: nothing pops up or rings, and reminders wait until you turn it off. In Settings, in the tray menu or with a shortcut; a moon shows it is on.
- Tasks can be renamed and deleted from their row, with a pencil and a bin that show under the pointer.
- Five looks for the battery, including the one your Rusty Files dock uses, with the same signs: a bolt while it charges, a leaf with energy saver, orange when it gets low, red with an exclamation mark when it is nearly empty, and on Acer laptops a blue shield while the charge limit holds it.
- Next to Rusty Files, but not as its add-on, Brimsy can follow its theme, accent colour and backdrop too: pick "Rusty Files" in Settings → Appearance.
- An experiment, in Settings → Size and content: the top row of the open notch can be your taskbar, with Start, a search field, the system icons, a two-line clock and the notifications. The network, sound, battery, calendar and notifications open right in the notch: pick a network or a speaker, set the volume of each program, the brightness and the power mode, see the tasks of a day, and read or clear your notifications. Next to a Rusty Files that knows about it, the row has the same icons in the same order as its dock, opens its Start, search and hidden icons under the notch, and takes the place of the islands at its sides.
- In those panels you can also type the password of a Wi-Fi network, leave a network, search again and sign in where a hotel or a train asks for it; see your Bluetooth devices with their battery and connect a headset or a speaker; set the microphone's level, mute it or choose another one; and mute a single program with a click on its icon.
- The network panel has a strip of quick buttons: dark mode, keep the PC awake, night light, airplane mode, on which screens to show, and snip. They work in the notch itself, without opening Windows' settings; only snipping, and looking for a wireless screen, use Windows' own tool.
- The battery panel also sets the brightness of external monitors (over DDC/CI) and, on Acer laptops with that function, turns the 80% charge limit on or off. That is the only thing Brimsy needs administrator rights for, and Windows asks you each time.
- A dot on the notch shows when a program uses the microphone (orange) or the camera (green), and the sound panel says which one. Settings → Notifications and HUD can turn the dot off.
- Notifications are grouped by program with the program's own icon and show up to three lines. A click brings the program's open window forward instead of starting it again, and Windows' own Do not disturb has a switch there.
- The calendar panel shows the events of the calendars your Rusty Files dock already keeps on this PC, next to your tasks.
- Right-click an icon in the taskbar row for its Windows pages and tools; on Start you also find Lock, Sleep, Restart and Shut down. Keep the pointer on an icon to see what it is.
- With the pointer against the top of the screen the notch opens without waiting for the mascot; a little lower you can still pet it.
- How soon the notch opens and closes, up to "Instant", and whether the battery shows on the closed notch, are up to you.

### Better
- It asks before it starts with Windows, and sets nothing until you say yes.
- Coming from Notchi, it asks once whether to connect the AI helpers you had there.
- The mascot also stays while an AI helper works when the closed notch is minimal.
- The mascot goes from one step of an AI helper to the next at once, from the face it has, and back to work after you pet it.
- Settings has its own quiet window frame. Appearance is split up, and the notch size is there now.
- Going to another group in Settings folds the one you came from, so the list stays short.
- Settings pages have short headers and shorter texts, and About has help links and credits.
- The clipboard, the task list and the planner follow your fingers or the wheel and glide, instead of jumping a row for every small touchpad step. The row under the pointer is larger.
- Checking off a task draws the check and strikes the name through; a moment later the task glides down to the finished ones.
- The time and the short date are written the way your Windows region does, also when Brimsy speaks another language.
- The reminder switch on the Water page has room again, next to a bell.
- The page icons under the notch swell a little around the pointer.
- The arrows to the next and previous page sit halfway the sides, come up when the pointer is near, and go round: after the last page comes the first.
- Pages slide, lists open from their button and numbers roll, all following Windows' "Animation effects".

### Fixed
- Minimising the Settings window no longer closes the program.
- When the closed notch is minimal, the clock and battery no longer flash by as a message leaves.
- The notch no longer disappears for a moment when its drawing engine changes.

### Coming from Notchi
- Your settings, tasks and saved clipboard are copied the first time. Connect your AI helpers again in Settings.
