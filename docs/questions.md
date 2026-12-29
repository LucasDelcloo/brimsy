[← Brimsy](../README.md) · [Español](es/preguntas.md)

# Questions

## Installing

### Why does Windows warn me?

Because Brimsy is not code-signed. If you trust the download, choose **More info** and then **Run anyway**.

### How do I check the download?

Each release has a `SHA256SUMS.txt`. Compare it with:

```powershell
Get-FileHash .\brimsy-* -Algorithm SHA256
```

### Can I use it without the installer?

Yes. Unzip the `.zip` where you want to keep it and open `brimsy.exe`.

### How do I update?

Click **Update** in Settings → About, when there is a new version. What changed is under *What's new* there, and in full in the [changelog](../CHANGELOG.md).

### I come from Notchi. Do I lose anything?

No. The first time, Brimsy copies your settings, tasks and saved clipboard; Notchi keeps its own. Close Notchi first, since both sit in the same place, and connect your AI helpers again.

### How do I remove it?

Uninstall it in Windows' settings. From a zip, run `brimsy.exe --uninstall` and delete its folder. Both also remove Start with Windows and the AI helpers' hooks. Delete `%APPDATA%\Brimsy` too if you don't want your settings.

## Using it

### Where are the settings?

Click the gear on the open notch, or right-click its icon in the taskbar tray. You can take the tour again from Settings → About.

### Does it work with my music player?

If it shows up in Windows' own media controls (the ones above the volume in Quick Settings), yes.

### It covers something I need to click.

Hold **Shift** near it to move it aside, press the mouse's back button on it to keep it aside, right-click it to shrink it to a thin line, make it smaller, or move it to another display. Only the notch itself catches the mouse.

### Which style is the lightest?

Classic, Smoked and Light. Frosted and Liquid copy what is behind the notch and keep the graphics card awake: count on more memory and some CPU. A mascot at work costs a little too; you can turn it off.

Something else? [Open an issue](https://github.com/LucasDelcloo/brimsy/issues).
