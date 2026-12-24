# Security

If you find a security problem in Brimling, please tell us privately. Do not open a public issue for it.

**How:** open the repository's **Security** tab and choose **Report a vulnerability**, or go straight to
[a private report](https://github.com/LucasDelcloo/brimling/security/advisories/new). Only the maintainers see it.

Say which version you use, your Windows version, what you did and what happened. A small example helps.
Please do not include passwords, tokens or other people's data.

You will get an answer as soon as we can manage it. This is a small project, so we do not promise a time.
Once a fix is out we are happy to name you in its notes, if you like.

Only the latest release gets fixes.

A problem that is also in [Notchi](https://github.com/NiAlCa/notchi), which Brimling is built on, is worth
telling them too, privately if they offer a way.

## Worth knowing

- The downloads are not code-signed. Check them against the `SHA256SUMS.txt` of the same release.
- Brimling connects to LRCLIB for lyrics, when you open them, and to GitHub for the newest version number, when you ask or switch that on. It never downloads or runs updates.
