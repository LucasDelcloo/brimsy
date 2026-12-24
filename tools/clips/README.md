# Clips for the README and the site

```
cargo build -p brimling --release --locked
powershell -ExecutionPolicy Bypass -File tools\clips\make-clips.ps1 -Exe target\release\brimling.exe
```

Seven clips land in `tools\clips\out\` as animated PNG (lossless, plays on
GitHub and in every current browser). Needs Windows and `node`; nothing else is
installed. `-Only tour,shelf` records some of them, `-MaxWidth 780` makes them
smaller.

Before you run it: quit Brimling, close anything that sits at the top centre of
the primary screen, and do not touch the mouse while it records. Look at every
clip before you publish it.

What keeps your things out of a frame:

- Only a rectangle at the top of the screen is captured, and behind the notch
  the script puts its own gradient window.
- It stops if any other program's window reaches into that rectangle.
- Brimling runs with a temporary settings folder, temporary AI helper folders
  and made-up data. Real music, clipboard, network and device readings are off.
  The closed notch does show the real time, and the battery of the PC if a
  power event arrives. The headphones notice needs the real Bluetooth watcher
  for a few seconds: do not connect a device while `notices` records.

The clips for the site go in `site\assets\clips\` as `tour.png`,
`notices.png`, `ai-helpers.png`, `step-aside.png` and `lyrics.png` (the site
shows those five).
