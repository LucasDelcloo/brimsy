# Changelog

What changed for the people who use Brimsy. The newest version is on top.

## 0.12.0

### New
- The Devices page can look for Bluetooth devices. *Add* at the end of the page lists what is in pairing mode near you, and a click pairs it, with the code if the device asks for one. It only searches while that list is open.
- The Devices page also shows mice, keyboards, headphones and controllers that don't tell their battery, such as a wired one, with how they are connected. They come after the others, and stay out of the top of the notch and the battery panel.
- A device that sleeps says so on that page, with a moon next to its last known battery.
- Once Brimsy has measured how fast a device runs down, the page says about how many hours of use are left. Click the device to see how much it uses per hour.
- The notice for a device that connects has a *Bluetooth only* choice, next to *All* and *Audio only*. It leaves out what comes in through a receiver of its own.

### Changed
- *Help* under *About* has an icon on every row, and the whole row opens it. New there are the website, an idea form and the release notes, and the problem form already has your version and Windows filled in.
- Settings is simpler to find your way in. *Closed notch*, *Mascot* and *Taskbar* have an entry of their own in the list on the left, and every entry shows what is in it once you open it. *Pages* starts with the list of pages: click one to go down to its settings, or scroll through them all. A bar at the top then says which page you are at, and takes you back to the list. What you might look for in two places is in both, such as the key that locks the notch aside, or has a link to where it is. No setting is gone, and yours stay as they are. Thanks to [keks-maker](https://github.com/keks-maker), whose design in [#18](https://github.com/LucasDelcloo/brimsy/issues/18) and [#19](https://github.com/LucasDelcloo/brimsy/pull/19) got this going.
- The sound panel shows only the speaker or headphones you use, like it does for the microphone. A click on it shows the others below it.
- *Do not disturb* lets the end of a Pomodoro phase or a timer through, without a sound. It waited until you turned *Do not disturb* off. *Pomodoro and timer* in its list holds it back again.
- On a new install, Windows' own volume and brightness bar stays away from the start, so you no longer see two. If you already use Brimsy, your choice stays as it is: *Hide Windows' volume bar*, under *Volume and keys* in Settings.

### Fixed
- The tour went on right after you take a snip, but kept showing *Take a snip* without a button until something in the notch moved. It now shows the next step at once.
- When *Frosted* or *Liquid* can't work on a PC, the notch looks like *Smoked* and the settings of the glass change nothing. Settings now says so under the styles, with the reason.
- On such a PC Brimsy tried the glass again with every frame, and filled its log with it. It now tries once, and the log tells which error Windows gave.
- *Do not disturb* also holds back the notifications Windows shows in the corner, and their sound, when the notch doesn't show your apps' notifications. They came through as if it were off. Windows goes back to how it was when you turn it off.
- Headphones that just connected show their battery on the Devices page within seconds. They could stay without one until you opened the notch again.
- Going from the copied images to another page no longer flashes the empty list of texts.
- A double click on a background program's icon now reaches it. Some programs only open that way.
- A click on Brimsy's own icon in that list opens Settings. It only closed the notch.
- A reminder that was showing when you started dragging a file comes back afterwards.
- When another program stops Windows from shutting down, Brimsy goes on holding back Windows' volume bar and notifications. It gave them back until the next start.
- After choosing a shortcut in Settings, the keyboard could stop working in that window if you let go of the keys quickly.
- Turning a notice off and on again no longer shows an old change as if it were new, such as airplane mode.
- Battery levels of both earbuds and the case no longer run under the buttons on the Devices page.
- When a network asks you to sign in while Windows' location is off, the two buttons no longer lie on top of each other.
- A list that is open in Settings closes when you scroll or press Tab.
- French says *l'encoche* everywhere. Some texts still said *le notch*.

## 0.11.3

### New
- *Battery health*: a button in the battery panel says how much of a laptop's battery is left since it was new. A click shows how it went down over the years and how long a full charge lasts, inside the notch. *Full report* there opens the report Windows makes, in your browser.
- When a timer or a Pomodoro phase ends, your mascot comes with its alarm clock instead of the page just opening. Buttons beside it start or skip the break, start the next focus, or give the timer one more minute.
- With the taskbar row on, the arrow panel shows the icons of the programs in the background (Discord, OneDrive and the like) without Rusty Files too. Click, double-click and right-click do what they do in the Windows taskbar.
- Num Lock and airplane mode show in the notch when they change. They and the microphone each have a switch under *Volume and keys* in Settings; the microphone went with the one for the volume. With airplane mode on, Brimsy no longer adds that the internet is gone.
- The mascot joins in: it watches a paper plane take off and land, nods along with the keys of Num Lock, and sees the microphone crossed out. Each has a switch under *Reacts to keys and shortcuts*.
- Start dragging a file in Explorer or Rusty Files and the notch comes out with a place to drop it. The mascot follows your pointer with its mouth open. *Show where to drop* in Settings, under Shelf, turns it off.
- Muting the sound now puts a cross over the mascot's mouth, and it takes a breath when the sound is back.

### Fixed
- On the Wi-Fi of a train or a hotel, the button to its sign-in page could be missing. It now shows whenever you are on a Wi-Fi without internet.
- *No internet* and *Back online* wait while the notch is busy. They were skipped, and a connection lost while the PC slept was never told.
- A program that leaves the same icon behind over and over shows it once in the arrow panel, with a number. A click on the number shows them all.
- Notices about the charger, the connection, devices and downloads are only as wide as what they say. Short ones were half empty.
- With the closed notch set to *Hidden*, moving it aside hides it completely. A thin line showed up when the pointer came near.
- Plus and minus in Settings go one step per click. All but the top one on a page went two.
- The Shelf glides when you scroll it and follows two fingers on a touchpad, instead of jumping from card to card. A mouse wheel no longer overshoots there or in the Clipboard's images.
- The notifications panel opens with the list already there. With many notifications it stayed empty for a while, because each one was read again.
- The notch stays open while the menu of a background program is open, also when the pointer goes down into it, and its glass no longer takes on the colour of that menu.
- A download by HyperDownload that took longer than ten seconds lands on the Shelf too.
- A download that finishes while the notch is busy shows its animation as soon as the notch is free. It was skipped.

## 0.11.2

### Fixed
- An AI helper beside the song in the closed notch can be clicked again, and takes you to its session. The notch opened as soon as the pointer came near it.
- Scrollbars: a thumb you hold still stays where it is, and letting go outside the notch no longer leaves the notch open.
- *Minimal* stays minimal while music plays, and your AI helpers show up again as they do without music.
- The calendar behind the date opens and stays open without the taskbar row, under the notch's own status line.
- The buttons on the Pomodoro page no longer touch the icon bar below them.
- Lyrics timed for another recording of a song no longer stand in the way of the ones that fit, and an answer cut short by LRCLIB or your connection is asked again instead of kept for a month.
- A running timer no longer wakes Brimsy every second behind a panel, the planner or the lock screen.
- Settings: emoji and Asian input methods work in its text fields, the text cursor looks like one, a search result on another page is marked when you get there, and *All the details* opens the changelog.
- A light notch: the coffee cup, the camera and the falling download keep an edge you can see, and green, orange and other colored text is dark enough to read.
- The To-do page: the field to add a task makes room for the count of today, which touched it in Dutch.
- One AI helper beside the song has its own mascot and color again, and the line that shows how far your own tool is stays while music plays.
- The mascot's answers to shortcuts also come out in French and Spanish: the notch grows with longer words.
- The bar on top asks for its place again when Windows Explorer restarts, and the hand shows over its buttons.
- The glass comes back when a screen that failed is set right again.
- Windows also tells Brimsy about sleeping and waking on laptops with Modern Standby.
- With animations off, the timers' page stays still, and *Reset* no longer flashes when you go from one timer to another.
- Text read from an image no longer replaces something you copied in the meantime.
- With only the *Agents* page on, *Music* no longer switches itself back on.
- Skipping songs quickly no longer holds up the lyrics of the one you stop at.
- The short date in Chinese has the month first. A Windows in Traditional Chinese starts in English; Simplified Chinese can be chosen in *Settings → General*.
- The picture of a video in another window of the same browser no longer stays on the one that plays now.
- Without a network, one song no longer holds up the lyrics of the next one for a minute.
- With animations off, the search field of the Clipboard page opens at once.
- Copying something else while Brimsy reads the text of an image no longer says that it failed.
- Tray icons that keep changing no longer fill the memory.

## 0.11.1

### New
- **The closed notch shows your song, with the AI helpers beside it.** While music plays, the cover takes the battery's place, and the title and artist take the clock's. Your AI helpers stand to the right of it while they work. Under *Settings → Music → Song* you choose cover, title, both or off. Would you rather keep the song in view? Set *The mascot plays along* to *Always, less with music*, and they only look in now and then. Thank you, @madsinner!
- Brimsy speaks Simplified Chinese (简体中文). Choose it in *Settings → General*, or keep *System* on a Chinese Windows. Thank you, @LiangDongXing-cn!

### Better
- Switch off a single animation of your mascot and keep the rest. In *Settings → Mascot → Character* every row now opens a list with each animation, what brings it out and what your mascot does. A screen snip photographed by your mascot and its moves in your AI helpers' notices are in there too.
- Settings has a scrollbar, and so does the list of apps in Start: you see that there is more, and you can drag it. Thank you, cundallini on Reddit!
- The Pomodoro page is calmer. The time is larger and stands in the middle, *Focus*, *Timer* and *Stopwatch* are three icons, and which focus session you are in is written inside the ring. The timer's lengths are one strip that makes way once it runs, and a button only shows when it can do something.
- Music has its buttons in the order of a video: first the one that brings the player's window to the front, new for songs, then the lyrics, and on the right the switch to the other player. That one now shows the icon of the player it takes you to.

### Fixed
- The icons of apps are sharp, in notifications, on the Music page and in the row on top. A small logo in the middle of a plain square or circle, such as Spotify's or WhatsApp's, now fills its icon.
- Lyrics a song's length hid: when LRCLIB's exact match misses because the recording is a slightly different length, Brimsy asks without the duration, searches by free text, and no longer drops what it found when a late search times out. Synced lyrics now stay synced when a desktop player's recording differs by up to 10 s (browser tabs keep the tighter 6 s limit).
- The button on the Agents page that takes you to a session is there as soon as the session starts. It could come a few seconds late.
- The mascot's answers to *Do not disturb* and the Pomodoro shortcut now belong with Caps Lock, volume and brightness, under *Reacts to keys and shortcuts*. A *Normal* mascot leaves them out; a *Playful* one does them.
- A *Quiet* mascot no longer comes out to photograph your screen snips.

## 0.11.0

### New
- Your mascot has many more scenes, each with something in its hands or on its head. It plays with your controller when it connects, lights up when you plug in the charger, and holds a shield when the battery reaches its charge limit. After an update it wears a party hat, a new version comes as a present, and when the internet is gone it looks at a pulled plug, which clicks together again when you are back online.
- It answers what you do. A task that is due brings an alarm clock: *Done* makes it wink with stars, *Snooze* makes it yawn. When Brimsy asks you something, its face follows your mouse to *Yes* or *No*. Files you drag to the Shelf fall into its open mouth.
- It reacts to more keys when it is *Playful*: very loud sound blows it back, muting makes it close its eyes and mouth. *Do not disturb* puts on a sleep mask, and the timer brings a serious look for focus and a coffee for a break.
- In the closed notch it winks at the camera and listens to the microphone when a program starts using them, yawns when your PC wakes up after more than half an hour, celebrates the last task of the day, and gets sleepy with a small moon late at night.
- Switch these on or off per kind in *Settings → Mascot → Character*, with a new row for the camera and microphone.

### Better
- *What's new* in Settings shows the main things as four coloured tiles, and the rest as short lines under *New*, *Changed* and *Fixed*. A click takes you to the setting itself and marks it. It now speaks your language too; every detail stays in this list on GitHub.

## 0.10.0

### New
- Six new mascots in *Settings → Mascot*: Kero the frog, Ollie the owl, Nimbi the cloud, Spike the hedgehog, Pinchy the crab and Bibi the bee. Each has its own colours, or the one you give it, and does everything the others do.
- Your mascot joins in with the notices. It eats a download that goes to the Shelf, or ends up with it on its head when the Shelf is full; looks thirstily at a drop when it is time to drink; searches around when the internet is gone and jumps when it is back; puts on headphones when yours connect; and is startled when an AI helper stops on an error. For a mascot that is *Normal* or *Playful* in *Settings → Mascot*; a *Quiet* one stays out of them.
- A *Playful* mascot also reacts to your keys: it shouts with Caps Lock, and when you turn the screen very bright or nearly dark it pops up for a moment, with sunglasses or with huge eyes.
- You decide what your mascot does while you use your PC: click *Character* in *Settings → Mascot* and switch each thing on or off, from celebrating with you to swaying to your music. *Quiet*, *Normal* and *Playful* are still there, and now show exactly what each of them does.
- The taskbar row is no longer an experiment. The tour lets you try it, asks whether it stays, and shows the switch in *Settings → Appearance → Taskbar*. It is off until you choose it.
- With several sessions of the same AI helper, ten of them now get a figure of their own.
- Go straight to the window an AI helper works in: a button on its card on the Agents page, or a click on the mascot while it works in the closed notch. In the Claude app and the Codex app each mascot opens its own conversation, not just the app. Before, only a notice could take you there.
- A notice when an AI helper is nearly full: once when a conversation passes 85%, and once when a limit of your plan passes 90%, with the time it resets. For Claude Code and Codex; for Claude Code's limits, turn on *Read its limits*. *Nearly full* in *Settings → AI helpers* turns it off.
- Mute the microphone from any program: give it a key in *Settings → Shortcuts*, or click the orange dot that shows while a program uses it. A muted microphone in use shows crossed out, also when Windows or another program muted it.
- Search in what you copied: click the magnifier on the Clipboard page, or open the page with its shortcut and just type. Capitals and accents don't matter, and Enter copies the first result.
- Copy the text out of a picture: a new button on the notice of a snip, and on a copied image you select. Windows reads the text on your PC; nothing goes online.
- A loose timer and a stopwatch on the Pomodoro page: choose *Focus*, *Timer* or *Stopwatch* at the top. Set 1 to 180 minutes with a click, − and +, or the wheel over the number. What runs also counts beside the clock in the closed notch, and the Timer shortcut starts and pauses the one you chose.
- Switch between players: with music and a video open at once, the Music page shows the icon of the one it controls. A click goes to the next; the others keep playing. Your choice stays until that player closes or another one starts.
- Your own tools can show how far they are: add `--progress 45` and `--detail "Copying photos"` to the command. A thin line under the mascot and a bar on the Agents page follow along, and the notice at the end can say what came out of it.
- Do more with files on the Shelf: select them and show them in their folder, copy their path, or make a zip of them. The zip lands next to the first one and on the Shelf; nothing is overwritten.
- Type a sum in Start's search, like 12*7.5 or 80*15%, and the answer is there. Enter copies it.
- Save your settings to a file and load them again, on this PC or another, in *Settings → General → Behavior*. Nothing personal is in the file, and a copy of your present settings is kept first.
- A tour for new users in which you do everything yourself, in the real notch: turn the pages, tick off a task, take a snip and see what you can do with it, open the taskbar row, swipe between its panels and close it again, let the notch step aside, and choose your mascot and AI helpers. The screen goes dim, what you need lights up, and beside the mascot two fingers, a mouse or the keys show how it is done. The pages are filled with examples meanwhile; your own things stay as they are. It ends in Settings, where a ring goes past the styles, the pages, the taskbar row, your mascot, *Do not disturb* and the shortcuts, and you try them on the spot. *Next* always takes you on, whether you try something or not. Stop at any time, or take the tour again from *Settings → About → Take the tour*.
- See your own calendar without Rusty Files: paste the iCal address of a Google, Outlook or iCloud calendar in *Settings → Pages → Calendar*, up to five. Brimsy renews them every half hour and keeps the last copy when it can't. The addresses and the copies are stored encrypted on your PC.
- A notice before your next appointment, with the time and place: 5, 10, 15 or 30 minutes ahead. A click opens that day in the calendar. It is off until you choose a time in *Settings → Pages → Calendar*.
- A click on the date and time at the top of the notch opens the calendar, also with the taskbar row off.
- The notch can follow you to another display: choose *Where the mouse is* or *Where you work* in *Settings → Display*. It moves after a moment, up out of one display and down into the other, and never while you use it, while it shows a notice, or to a display with a full-screen game or video. With the full-width bar on, it stays on the main display.

### Better
- *Notifications and HUD* in Settings has parts of its own on the left, like the other groups: *Do not disturb*, *Apps and snips*, *PC and devices*, *Sound*, *Volume and keys* and *Breaks*.
- Every page has its own part under *Pages* in Settings, now also the Shelf, the Clipboard and Agents.
- What you download lands on the Shelf from the start in a new install. Nothing changes if you already use Brimsy; the switch is in *Settings → Pages → Shelf*. When the Shelf is full, the oldest of those downloads make room; what you put there yourself stays.
- Every page, shortcut and choice in Settings says in a line what it is for.
- The charger notice shows a laptop instead of a monitor.

### Fixed
- With two players open at once, the Music page shows the one that started last. It could stay with the other one while that kept playing.
- On a second display that is rotated, the notch uses smoke instead of glass; back on the first one it is glass again.
- The microphone key of your keyboard shows in the notch too, like the volume keys. Before, it only showed while a program used the microphone.
- A step of your own tool that arrives just after its `done` no longer makes it look busy again.
- An event that is in two calendars no longer shows twice when another one starts at the same time.

## 0.9.3

### New
- You choose what *Do not disturb* keeps away, like on a phone: AI helpers, the mascot, app notifications, your PC and devices, reminders, and sounds. Click its row in *Settings → Notifications and HUD*. Everything is held back until you change it.
- Several sessions of the same AI helper are easy to tell apart: each has its own card on the Agents page, its own figure in the helper's colour, and a name. The name is the folder; when two sessions share one, it is the first words of their title, or a number.
- Turning on an AI helper opens its own options right below it: a button to its mascot, a different figure for each session, and session names.
- The closed notch can be *Hidden*, next to *Normal* and *Minimal* in *Settings → Size and content*: nothing stays on the screen, not even a line. Move the pointer to the middle of the top edge and it comes out. Everything else works as in *Minimal*: notifications and the mascot still come by.
- Snip a piece of the screen and the mascot takes a photo of it: your snip comes out of its camera with its size, and buttons to edit it, save it or put it on the Shelf. A click on it opens your copied images. It replaces the Snipping Tool's own notification in the notch, and has a switch in *Settings → Notifications*.

### Better
- The volume and brightness bar, Caps Lock and the keyboard language show with *Do not disturb* on too: you pressed the key yourself.
- When there are more files on the Shelf or more copied images than fit, a piece of the next one shows, so you see that there is more to scroll to.
- The Shelf works like Explorer: one click selects a file, a double click opens it. Ctrl adds or removes one, Shift takes a whole stretch, and a click next to the files lets go. *Open* and *Remove* appear at the top.
- Files on the Shelf are tiles with room for their name, and say what kind of file they are. The border of a selected file is no longer cut off.
- Copied images work the same way, and what you select is copied at once: one click copies an image, Ctrl or Shift copies several together, a double click opens it. Their pictures are larger and sharp, and stay in place while you click.
- Scroll down on a notice, with the wheel or two fingers, and it makes way: the notch opens right away.
- Rest the pointer on a copied text that does not fit its line and the whole text appears below the list. Scroll a long one with the pointer on it; a click there copies it too.

## 0.9.2

### New
- *Battery saver* has a switch in the battery panel: Windows then saves whenever the charger is out. Turn it off and Windows is back to the level it had before.

### Better
- Frosted and Liquid stay glass when the notch shows in screenshots. The picture behind them then stands still, and is renewed when you open the notch or change window. Before, they turned into Smoked.
- *Do not disturb* in the More panel works while app notifications come out in the notch. It showed the state of Windows, which Brimsy keeps on then, so a click did nothing.
- Buttons that open a page of Windows Settings bring it to the front. If Settings was already open behind other windows, it changed page there and the button seemed dead.

## 0.9.1

### Better
- Brimsy looks for a new version by itself: at the start and every six hours. New installs have it on; if you had it off, it stays off (Settings → About). As a Rusty Files add-on it never asks, Rusty Files updates it.
- Pause and play tell the player exactly that. Before, it sent a play/pause toggle, and someone's browser kept playing.
- The reminder to drink no longer comes the moment you switch the PC on: the hour counts from when you sign in, or from when it wakes after a long sleep. Restarting Brimsy does not repeat one you just had.
- Windows' own volume and brightness bar stays away from the first key press after switching the PC on. Before, it could show until you changed a setting.
- Click the alert sound you chose again to hear its other tunes: a drink, a task and a timer each have their own.

## 0.9.0

### New
- Any wireless device that connects says so on the notch, with its battery: mice, keyboards and controllers too, not only headphones. Click it for the Devices page. Those with a receiver of their own join in when *Read device battery* is on. Choose all, audio only or off in Settings → Notifications → *Devices*.

### Better
- Every style now comes with a few ready-made looks, such as Calm, Clear and Outline, each with a small preview. The sliders moved into Advanced, in one tidy card, and your own mix stays there as Custom while you try the others. Classic, Smoked and Light can be fine-tuned too.
- Frosted and Liquid tell you when the glass is off because the notch shows in screenshots, with a button to turn it back on. Before, the sliders simply did nothing.
- The line around the notch follows its top corners instead of stopping where they begin.
- The Music page is redrawn: a bigger cover with everything else in one column beside it, and a play button filled with the cover's colour. Black-and-white covers get a white one, so it no longer looks switched off. A new song slides in.
- Synced lyrics stand still while a line is sung and glide to the next one, instead of creeping up all the time in small jerks. That also asks far less of your PC. Point at a line to see it light up.
- A mouse you switch from Bluetooth to its own receiver shows up again by itself (receivers of Ajazz, Inphic and others). Brimsy looked once, often before the mouse was there. Switched off, it leaves the Devices page within some ten seconds.

## 0.8.0

### New
- Click a network in the network panel and its options open under it: connect or disconnect, and whether Windows connects to it automatically. The info button opens the Wi-Fi page of Windows. Bluetooth devices work the same way.
- *Downloads on the shelf*, in Settings → Pages: every file you download lands on the shelf as soon as it is done, and the notch says so. Click that to open the shelf. It is off until you turn it on.
- Slipped off the notch by accident? Come back within ten seconds and it is where you left it, panel and all. Change the time in Settings → Behavior → *Remember your place*.
- *Connect with one click*, in Settings → Taskbar → Panels, connects at once instead. It is off until you turn it on.
- Click a notification in the notch and the thing itself opens: that screenshot, that mail, that chat. Until now you only got the program. A program that leaves no such address behind still comes to the front.
- Five sets of alert sounds that each play their own tunes: bells, marimba, glass, a soft chord and an old console. Click a speaker in Settings → Notifications to hear one and choose it.
- Choose how long a notification stays, from 2.5 to 12 seconds, in Settings → Notifications → *How long they stay*. It was six seconds, now it is four. Under the pointer it waits.
- Click the notice of an AI helper and its window comes to the front: the app or the terminal it works in.
- *Network panel colours*, in Settings → Taskbar → Panels: all blue, blue and purple, or the accent colour of Rusty Files.

### Better
- With app notifications in the notch, Windows keeps its own corner quiet for good. Some programs, like the Snipping Tool, still came through its Do not disturb. Alarms keep ringing.
- A notification comes out in the notch about half a second after it arrives. It could take four.
- An AI helper with a mascot of its own tells you once: the notification of its app no longer comes out next to it. Turn that off in Settings → AI helpers → *Don't say it twice*.
- A notification shows the icon of its program instead of a bell.
- A notification that arrives while the notch is open or a program is full screen comes out afterwards.
- The Balanced power mode has scales for an icon, and Devices a keyboard and mouse. Both used to be a plain battery.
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
