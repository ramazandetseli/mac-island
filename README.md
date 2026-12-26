# Kavra

**The AI coding tools you use, at a glance: in the notch on a Mac, on the taskbar on Windows.**

See which tool is working, how many tokens it used today and how much of your limit is left, without opening anything. *kavra* is Turkish for "grasp".

![The notch opens when Claude Code asks for permission, takes the answer to its question, and shows the latest work, tokens and limits](docs/kavra.gif)

## Install

Download from the [latest release](https://github.com/ramazandetseli/mac-island/releases/latest).

| | File | You need |
|---|---|---|
| **Windows** | `Kavra-windows.exe` | Windows 10 or 11, 64-bit |
| **Mac** | `Kavra-mac.dmg` | macOS 14 or later |

Kavra is free and not signed with a paid developer account, so both systems ask once if you trust it:

- **Windows:** in the blue SmartScreen window press **More info**, then **Run anyway**.
- **Mac:** drag Kavra onto Applications and open it. Then go to System Settings, Privacy & Security, and press **Open Anyway**.

When there is a new version, Kavra says what is new in it and installs it if you press **Update**. You can skip a version, or turn this off.

The files are built on GitHub from this code; you can see each build under [Actions](https://github.com/ramazandetseli/mac-island/actions). Kavra speaks English and Turkish. It starts in the language of your system, and you can change it in the settings.

## What it does

| | Windows | Mac |
|---|:-:|:-:|
| Tokens today and this week for Claude Code, Codex, Antigravity, OpenCode, Copilot and Gemini CLI | yes | yes |
| What is left of your Claude and Codex limits | yes | yes |
| Your latest work in every tool, one click from its folder | yes | yes |
| Allow or refuse what Claude Code asks, and answer its questions | yes | yes |
| Your week as a picture to share | yes | yes |
| News when a job is done, on the screen and in Telegram | yes | yes |
| Music controls | yes | yes |
| Prices: currencies, gold, stocks | yes | yes |
| A shelf for files, and turning pictures and PDFs into something else | yes | yes |
| A dock that can replace the taskbar, with its own search | yes | |
| Coding jobs from your phone, with your permission for each command | yes | yes |
| Files from the shelf and a photo of the screen on your phone | yes | yes |
| Your screen live on the phone, with touch and typing | yes | yes |
| Volume of each app and the Wi-Fi networks on the bar | yes | |
| Selfie, voice messages and jobs on the screen from your phone | | yes |
| Control by lips, whispers and taps beside the trackpad | | yes |
| Word files, films and translations | | yes |

Cursor's tokens are counted only on the Mac. Antigravity's limit too.

## Windows: an island or a whole bar

A laptop without a notch gets one that is upside down: a small black island that grows upwards into the panel. The first start asks how you want it, and a right-click on the island changes it at any time.

- **On your Windows taskbar.** The taskbar stays exactly as it is, and the island sits just left of the icons beside the clock.
- **As the Kavra bar.** Kavra takes the place of the taskbar, with your apps, a clock and the island. The Windows taskbar comes back when you change your mind or close Kavra, also after a crash.

![The island on the Windows taskbar](docs/windows-island.png)

![The Kavra bar: icons grow under the mouse, and the black island opens upwards into a panel](docs/windows.png)

**Turn features on and off** with a right-click on the island: limits, music, news when a job is done, new versions, opening with Windows, the phone. The settings have the same switches on the Features page.

**Answer Claude Code from the island.** Turn it on in the tour, the settings or the island's menu. It adds one line to `~/.claude/settings.json` and takes it out again when you turn it off. The terminal keeps asking too, and the first answer counts.

**Drop a file on the island** to keep it on the shelf, make a PDF, PNG or JPG of a picture, take the text out of a picture or a PDF, or turn a PDF into pictures. Windows does this itself, so nothing leaves your computer, and the original always stays.

The Kavra bar in detail:

- **Icons grow under the mouse.** Under each app there is one light for each open window, amber for the app in front.
- **Click** to open an app, bring it forward or put it away. **Middle-click** for a new window. **Right-click** for its windows and to keep it in the bar.
- **Drag** icons to change their order, or pull one up out of the bar to remove it. Drop a program on the bar to add it. The apps on your Windows taskbar are there from the start.
- **Make it yours** in the settings: icon size, growth, spacing, corners, colour, solidity, and when the bar hides.
- **Search.** The start button and the Windows key open Kavra's own search: apps, your latest projects, files by name, Windows settings, sums and the web. You choose what it looks for on the Search page of the settings, or go back to the Windows menu there.
- **Network, sound and battery** stand beside the clock. A click opens the quick settings of Windows. The battery is only there on a laptop, and while it is not plugged in, Kavra looks less often and lets no snow fall.
- **The line at the right end** shows the desktop, and brings the windows back.
- **In a full-screen game or film** the bar goes away. Rest the mouse at the very bottom of the screen to call it.
- **The icons beside the Windows clock** are one right-click on Kavra's clock away: it brings the Windows taskbar up for 15 seconds.

Kavra draws itself without a browser. As an island on the taskbar it takes about 15 MB of memory and, at rest, no measurable processor time; the [build](https://github.com/ramazandetseli/mac-island/actions) measures it on a real desktop each time. Only the settings window uses the browser that comes with Windows, and only while it is open.

The bar is on the main screen only. A window on another virtual desktop does not show in it.

## Mac: Kavra in the notch

![Kavra's panel under the MacBook notch](docs/mac.png)

**Answer Claude Code without leaving what you are doing.** When it asks for permission or has a question, the notch opens with the whole command and the buttons. The terminal keeps asking too, and the first answer counts. A command that can delete files is marked in red and needs a second press. The first start offers to connect it, which adds one line to `~/.claude/settings.json`; turning it off in the menu bar takes the line out again. In Claude Code's auto mode permission questions are rare, but Claude's own questions still come here.

The Mac app does more: control the Mac without a sound, turn a PDF into a Word file by dropping it on the notch. Everything is in the [Mac guide](mac/README.md).

## Your data

Kavra has no account, and by itself it sends nothing about you anywhere. Token counts come from the logs the tools keep on your own computer. What is left of the Claude limit comes from Claude Code's own `/usage` command, which asks Anthropic and does not use a model. The picture of your week holds numbers and tool names, no projects and no prompts. Features that do use the internet, such as phone control on the Mac, are off until you turn them on. If you connect your phone to the shared Telegram bot, the messages between the two pass through a [small server](relay/README.md) that does not store them; whoever runs it could in theory read them, so jobs, the screen and files stay closed until you open them on your computer. Prices come from Yahoo Finance, only if you turn them on and while the panel is open. Without any of this, Kavra does two small things, and you can turn both off in the settings. It asks GitHub every hour whether there is a new version. And once a day it tells its server that one more computer uses it: the system, the version, and whether it is the first time this week, this month or ever. That carries no name and no number, so nobody can tell who it was; the code for it is `mac/Sources/Alive.swift` and `windows/app/src/alive.rs`. The [Mac guide](mac/README.md#privacy) lists them all.

What protects you when your phone controls the computer, and what does not, is in [SECURITY.md](SECURITY.md), in English and Turkish.

## Build it yourself

- **Mac:** `bash mac/build.sh`, with Xcode or its Command Line Tools.
- **Windows:** in `windows/app` run `npx @tauri-apps/cli build`, with [Rust](https://rustup.rs) and Node.js. Everything on the bar is drawn by `windows/app/src/bar.rs` and `panel.rs`. Only the settings window is a web page, in `windows/ui`.

`windows/core` reads the logs, `windows/app` talks to Windows, and `windows/check` uses the finished app on a real desktop for every change.

## License

[MIT](LICENSE)
