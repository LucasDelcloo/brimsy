[← Brimsy](../README.md) · [Español](es/ayudantes-de-ia.md)

# AI helpers

Connect a coding tool and a mascot shows what it is doing: thinking, reading, writing, running tests or searching. When several work at once they line up, each in its own colour.

## Connect one

Turn it on in Settings → AI helpers. Brimsy adds hooks to the tool's own settings, and turning it off removes them.

| Tool | Good to know |
| :-- | :-- |
| Claude Code | Also shows its context, limits and tokens |
| Codex | Also shows its context, limits and tokens. Asks you to approve the hooks once, with `/hooks` |
| Hermes Agent | Asks you to approve them when you next open it in a terminal |
| Cursor, JetBrains Junie | Don't say when they need you |
| GitHub Copilot, Antigravity, Qwen Code, Factory Droid | Nothing else to do |

## What you hear

- When one is **done**, **needs you** or **stops on an error**, with the name of its folder.
- When one is **nearly full**: a conversation past 85 %, or a limit of your plan past 90 %. For Claude Code and Codex; for Claude Code's limits, turn on *Read its limits*.

A click on a working mascot takes you to its window. In the Claude and Codex apps it goes straight to its own conversation.

## The Agents page

Turn it on with the Agents switch in Settings → Pages. It shows every helper with its mascot, what it is doing and how full its conversation is. Click one for its context, the limits of your plan and the tokens of today.

The figures are there for Claude Code and Codex; the others show what they are doing. Claude Code's limits count your whole account, the desktop app included. Reading them is a switch of its own, *Read its limits*, and uses no tokens.

What Brimsy reads for this, and what it leaves alone, is in [Privacy](privacy.md#ai-helpers).

## Your own scripts

Add them under **Your own tools** in Settings → AI helpers, copy the command and run it when the job ends:

```
brimsy.exe --helper my-tool --event done
```

| Option | What for |
| :-- | :-- |
| `--event` | `working`, `reading`, `writing`, `running`, `searching`, `waiting`, `done`, `failed` or `stopped` |
| `--session`, `--folder` | Tell jobs apart |
| `--progress 45` | How far it is, with `working` |
| `--detail "Copying photos"` | What it is on, with `working`, or what came out of it at the end |
