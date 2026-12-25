# Kavra

**The AI coding tools you use, at a glance: in the notch on a Mac, on the taskbar on Windows.**

See which tool is working, how many tokens it used today and how much of your limit is left, without opening anything. *kavra* is Turkish for "grasp".

![Kavra Bar on Windows: icons grow under the mouse, and the black island opens upwards into a panel](docs/windows.png)

## Install

Download from the [latest release](https://github.com/ramazandetseli/mac-island/releases/latest).

| | File | You need |
|---|---|---|
| **Windows** | `Kavra-windows.exe` | Windows 10 or 11, 64-bit |
| **Mac** | `Kavra-mac.dmg` | macOS 14 or later |

Kavra is free and not signed with a paid developer account, so both systems ask once if you trust it:

- **Windows:** in the blue SmartScreen window press **More info**, then **Run anyway**.
- **Mac:** drag Kavra onto Applications and open it. Then go to System Settings, Privacy & Security, and press **Open Anyway**.

The files are built on GitHub from this code; you can see each build under [Actions](https://github.com/ramazandetseli/mac-island/actions). The interface is in English or Turkish, depending on your system.

## What it does

| | Windows | Mac |
|---|:-:|:-:|
| Tokens today and this week for Claude Code, Codex, Antigravity, OpenCode, Copilot and Gemini CLI | yes | yes |
| What is left of your Claude and Codex limits | yes | yes |
| Your latest work in every tool, one click from its folder | yes | yes |
| Your week as a picture to share | yes | yes |
| Music controls | yes | yes |
| A dock that can replace the taskbar | yes | |
| Coding jobs, live screen and voice from your phone | | yes |
| Control by lips, whispers and taps beside the trackpad | | yes |
| Shelf, file conversion, focus timer, questions about your code | | yes |

Cursor's tokens are counted only on the Mac. Antigravity's limit too.

## Windows: an island or a whole bar

A laptop without a notch gets one that is upside down: a small black island that grows upwards into the panel. The first start asks how you want it, and a right-click on the island changes it at any time.

- **On your Windows taskbar.** The taskbar stays exactly as it is, and the island sits just left of the icons beside the clock.
- **As the Kavra bar.** Kavra takes the place of the taskbar, with your apps, a clock and the island. The Windows taskbar comes back when you change your mind or close Kavra, also after a crash.

![The island on the Windows taskbar](docs/windows-island.png)

The Kavra bar in detail:

- **Icons grow under the mouse.** Under each app there is one light for each open window, amber for the app in front.
- **Click** to open an app, bring it forward or put it away. **Middle-click** for a new window. **Right-click** for its windows and to keep it in the bar.
- **Drag** icons to change their order, or pull one up out of the bar to remove it. Drop a program on the bar to add it. The apps on your Windows taskbar are there from the start.
- **Make it yours** in the settings: icon size, growth, spacing, corners, colour, solidity, and when the bar hides.
- **In a full-screen game or film** the bar goes away. Rest the mouse at the very bottom of the screen to call it.
- **The icons beside the Windows clock** are one right-click on Kavra's clock away: it brings the Windows taskbar up for 15 seconds.

Kavra draws itself without a browser. As an island on the taskbar it takes about 15 MB of memory and, at rest, no measurable processor time; the [build](https://github.com/ramazandetseli/mac-island/actions) measures it on a real desktop each time. Only the settings window uses the browser that comes with Windows, and only while it is open.

The bar is on the main screen only. A window on another virtual desktop does not show in it.

## Mac: Kavra in the notch

![Kavra's panel under the MacBook notch](docs/mac.png)

The Mac app does more: start a coding job from your phone and watch the screen live, control the Mac without a sound, turn a PDF into a Word file by dropping it on the notch. Everything is in the [Mac guide](mac/README.md).

## Your data

Kavra has no server and no account, and it sends nothing about you anywhere. Token counts come from the logs the tools keep on your own computer. What is left of the Claude limit comes from Claude Code's own `/usage` command, which asks Anthropic and does not use a model. The picture of your week holds numbers and tool names, no projects and no prompts. Features that do use the internet, such as phone control on the Mac, are off until you turn them on; the [Mac guide](mac/README.md#privacy) lists them.

## Build it yourself

- **Mac:** `bash mac/build.sh`, with Xcode or its Command Line Tools.
- **Windows:** in `windows/app` run `npx @tauri-apps/cli build`, with [Rust](https://rustup.rs) and Node.js. Everything on the bar is drawn by `windows/app/src/bar.rs` and `panel.rs`. Only the settings window is a web page, in `windows/ui`.

`windows/core` reads the logs, `windows/app` talks to Windows, and `windows/check` uses the finished app on a real desktop for every change.

## License

[MIT](LICENSE)
