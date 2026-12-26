**English** | [Türkçe](README.tr.md)

# Kavra for Mac

**Control your Mac without making a sound.**

Sit in a library, mouth "find the bug", and Claude Code gets to work. Whisper "open Safari and find a lofi playlist", and your Mac does it. Kavra lives in the MacBook notch, right under the camera it reads your lips with.

*kavra* is Turkish for "grasp".

## What it does

- **Lips.** Tap the right ⌥ key and mouth a command you taught it. The commands change with the app: prompts in your terminal, tabs in the browser, mute in Zoom and Teams, tools in Figma, cuts in Final Cut, Premiere and Resolve.
- **Whisper.** Hold the right ⌥ key and whisper anything. An AI model looks at the buttons and text on screen and does it step by step.
- **Learn this.** When a whispered task is done, Kavra can save it under a short phrase. Next time, mouth the phrase: the same steps run without AI and without a sound.
- **Head.** Nod twice for "okay", shake for "skip".
- **Tokens.** Today's and this week's tokens for every AI coding tool on your Mac: Claude Code, Codex, Antigravity, Cursor, OpenCode, Copilot and Gemini CLI. The count sits next to the notch while something is running, and in the panel when you rest the pointer on the notch.
- **Black hole.** Drag an error, file or screenshot onto the notch and get a ready prompt on your clipboard.
- **Convert.** Drop a PDF, document, picture or video on the notch and pick what it should become by mouthing "one", "two" or "three", or with a click.
- **Music.** What is playing in YouTube, YouTube Music, Spotify, Apple Music or any other app, with buttons in the notch and two lip commands: "next song" and "stop the music".
- **What is left.** The share of your Claude, Codex and Antigravity limits that is still free, next to the closed notch, with each app's own icon.
- **Your week as a picture.** Seven buildings at night, one for each day, where every lit window is a number of tokens. Press the share button above the week in the panel, or **My week** on your phone. It shows numbers and tool names only, no projects and no prompts.
- **Shelf.** Drop files on the right side of the notch, go to another app, and drag them out again. Or send them all with AirDrop.
- **Phone.** Follow and run your Mac from Telegram, from anywhere: start a coding job, allow or refuse what it wants to do, stop it, see the screen, lock the Mac.
- **Prices.** Currencies, gold, stocks and indexes in the notch, if you turn them on.

Lip commands, whisper control and head gestures are experimental.

## Install

You need macOS 14 or later, and Claude Code, Codex or Gemini CLI signed in. Download **Kavra-mac.dmg** from the [latest release](https://github.com/ramazandetseli/mac-island/releases/latest); the [main page](../README.md#install) shows how to open it the first time.

To build it yourself you need Xcode or its Command Line Tools (`xcode-select --install`):

```bash
git clone https://github.com/ramazandetseli/mac-island
cd mac-island/mac
bash build.sh
```

Or double-click `start.command`. If you build often, run `certificate.command` once instead: it adds a self-signed certificate named Kavra Local to your keychain, so macOS keeps Kavra's permissions after each build. Any program running as you could sign itself with it, so delete it in Keychain Access when you stop building. On a Mac without a notch, Kavra shows as a black pill at the top of the screen. The interface is in English or Turkish, depending on your system language.

Then click the round icon in the menu bar, open **Settings**, and turn on **Control the Mac with lips and whispers** on the page **Lips and whispers**. macOS asks for the Camera, Microphone, Speech Recognition and Accessibility permissions.

## Lips

You teach Kavra your own mouth once, four times per phrase, so any language works. It understands only the phrases you taught it, not free speech.

A command is shown for 1.4 seconds before it runs. Mouth "skip" to cancel or "okay" to run it right away. Choose **Edit commands…** to change them:

```json
[
  { "say": "write a test", "type": "Write a test for the last change and run it.", "enter": true },
  { "say": "save the file", "keys": "cmd+s" },
  { "say": "microphone", "keys": "cmd+shift+a", "apps": ["us.zoom"], "confirm": true }
]
```

- `apps` limits a command to some apps. Use an app's name, the start of its bundle ID, or the groups `code` and `browser`. Without it, the command works everywhere. The same phrase can do different things in different apps.
- `confirm` waits for "okay" before it runs. The microphone and camera commands use it, because they switch on as well as off.

The app shortcuts are the default ones. If you changed yours, change them here too. A new app's commands appear faded until you press **Teach**.

Longer phrases are easier to tell apart than single words, and fewer commands per app means fewer mistakes. An app shows up to 18. Lip commands press Return only in terminals, editors and AI coding apps, so a misread one cannot send a chat message.

## Whisper

- Every step is shown before it runs. Opening apps, plain clicks and typing go ahead after 1.4 seconds.
- Return, web addresses, unnamed buttons and buttons such as Send, Delete, Allow or Submit wait for "okay", two nods, or a click on **Run**.
- Buttons that look like buying or paying are never pressed. Password fields are never read or filled, and Kavra does not look at password managers.
- It stops after 15 moves. Tap right ⌥ to stop at any time.

These checks go by the words on a button, so they can miss one. Watch the notch while it works.

A saved task asks once, before it starts, if any of its steps is risky. If the screen looks different from last time, the AI takes over and the usual checks apply.

Whisper control uses Claude Sonnet. Without Claude Code it uses Codex or Gemini CLI. This uses your plan.

## Convert

| From | To |
|---|---|
| PDF | Word, translated Word, smaller PDF, pictures, plain text; several PDFs into one |
| Word, RTF, ODT, Pages | PDF, plain text, Word, translated Word (Pages: PDF and Word) |
| PowerPoint, Keynote, Excel, Numbers | PDF |
| Pictures, HEIC included | PDF, JPG or PNG, the text in the picture |
| Videos and screen recordings | GIF for a README, smaller MP4 |

The new file lands next to the original, which is never changed or overwritten. Everything happens on your Mac and no file is uploaded, except for the choice marked **AI**: translation sends the document's text to your AI tool and uses your plan.

- **PDF to Word keeps the text, not the layout.** Font sizes, bold and italic survive. Pictures, tables and columns do not. Scanned pages are read with Apple's text recognition; check the result.
- **Office files to PDF** go through Pages, Keynote or Numbers, or LibreOffice if you have it. macOS asks once for permission to control them. Without any of them, a text document is still turned into a PDF, without its pictures and page design.

- **Translation** goes into your system language, Turkish or English. It keeps the text and headings, not the layout. Check it before you rely on it.
- **GIFs** are at most 720 pixels wide and two minutes long. Long ones get fewer frames per second.

In Finder you can also select a file, tap right ⌥ and mouth "convert this".

## Music and shelf

- **Music** shows whatever macOS itself lists as now playing, browser tabs included. The buttons act like the media keys on your keyboard and need the Accessibility permission. "Next" works where the site offers it: always in YouTube Music, mostly only in playlists on YouTube. Kavra reads this through a part of macOS that Apple does not document, so an update can break it; Spotify and Apple Music then still work on their own. The lip commands appear only while something is playing or one of those two apps is open; to add "previous song", use `{ "say": "previous song", "action": "music back" }`.
- **The shelf** remembers where files are, it does not move or copy them. A file leaves the shelf when you drop it somewhere, and the original stays where it was. It holds up to 20 files.

## Answer Claude Code

Turn on **Answer Claude Code from the notch** in the settings, or press **Connect Claude Code** when Kavra starts for the first time. From then on the notch opens when Claude Code in your terminal asks for permission or has a question.

- You see the whole command or change before you press **Allow**. A command that can delete files is marked in red and needs a second press. This check knows the usual ways to delete, not all of them, so still read what you allow.
- The terminal asks at the same time. The first answer counts, and the other question goes away. **Answer in the terminal** closes only the notch.
- Kavra adds one `PermissionRequest` hook to `~/.claude/settings.json` and keeps a copy of the old file in `~/Library/Application Support/Kavra`. Turning the feature off takes the hook out. If the file is a link or cannot be read, Kavra leaves it alone.
- When Kavra is not running, everything stays in the terminal. Plans are always approved there.

## Taps beside the trackpad

Tap the metal to the left or right of the trackpad once, twice or three times. Open the page **Taps** in the settings to pick what each does: music, volume, switching windows, copy and paste, Enter or Esc in an AI tool, opening an app, or one of your own commands.

Kavra feels the taps with the motion sensor inside MacBooks with an M2 chip or newer. Apple does not document this sensor, so an update can break it, and it was tuned on one MacBook Air M2, on a desk and on a monitor arm. Taps count only while the Mac stands still: on your lap or while you carry it they are off, and they come back a few seconds after you put it down. The readings are used on the spot and never saved. Kavra listens only while this is turned on, and ignores taps right after you type or click.

## Phone

Choose **Connect my phone…** in the menu bar. Press **Connect**, scan the code with your phone and press Start in Telegram. Everybody uses the same bot, and it answers only about your own computers. If you have more than one, write `/pc` to choose. At first the phone may only look: news when a job is done, limits, your week, music, the lock. **Allow everything** opens jobs, the screen and files.

The messages pass through a [small server](../relay/README.md) that does not store them, but whoever runs it could in theory read them or send some in your name. If you do not want that, press **Use my own bot**: you make a free Telegram bot, copy its key, and the Mac asks Telegram directly, without that server. Such a bot may do everything from the start.

Nothing on your Mac can be reached from outside, except while you use the live screen.

Write `/features` to see what the chosen computer can do. What it cannot do has a lock 🔒 in the buttons, and pressing it says why: not allowed, a missing permission, or a feature that only the other system has. `/language` changes the language of the bot, only for you.

- **Anything you write** is copied to the Mac's clipboard, ready to paste. A long message that Telegram splits arrives in parts, and only the last part stays.
- **Start with `/job`** and what you want, or press **Give it to Claude as a job** under a message, then pick a project. Claude Code works there and can edit files in that folder. Anything else it needs permission for, such as running a script, comes to your phone with **Allow** and **Refuse**. No answer means no. A script you allow can still change or delete files inside the project, so read it first; that is what Undo is for.
- **Talk instead of typing.** Send the bot a voice message. Kavra shows what it heard, copies it on the Mac, and offers to start a job with it or to type it into the app in front.
- **Nothing gets deleted.** Jobs from the phone cannot run delete commands or throw away git changes. Their shell commands can write only inside the project folder, and keys, `.env` files and your Library folder are off limits to them.
- **Undo.** Before each job Kavra copies the project. **Undo** puts it back, and undoing can itself be undone. The last twenty copies are kept in `~/Library/Application Support/Kavra/backups`.
- **Several jobs in a row.** Write `/job`, then one job per line, each with a dash in front. They run one after another in the project you pick. A single job sent while another one runs can wait in line or start right away, up to three at once. **Jobs** shows the line, where you can remove a job or stop the line. If a job fails or you stop it, the line stops and asks.
- **When the Claude limit runs out**, Kavra waits until it renews and goes on in the same conversation. It also stops a job when Claude Code reports that it is using paid extra usage.
- **Reply to a finished job** to go on with it.
- **On the Mac's screen** does the task by clicking and typing, with the same checks as whisper control. It needs the Mac unlocked.
- **Selfie** takes one photo with the Mac's camera and says how many people are in front of it, whether they look at the screen, and when the keyboard or trackpad was last touched. **Photo of the screen** sends that and the screen. The camera light turns on, and the photo is not kept on the Mac.
- **Status, Shelf, Music, Lock** are buttons under the chat. A file or photo you send lands on the shelf.
- When an AI tool finishes while you are away from the Mac, you get a message.

The Mac must be on, online and open: with the lid closed it sleeps. Kavra keeps an idle Mac awake while the phone link is on, unless the battery is under 20%. Coding jobs also run while the screen is locked, so lock it before you walk away.

### Live screen

Press **Live screen** in the chat to watch your Mac and use it by touch.

| On the phone | On the Mac |
| --- | --- |
| Tap, tap twice | Click, double click |
| Hold | Right click |
| Hold, then slide | Drag |
| Slide one finger | Scroll |
| Pinch | Zoom the picture on the phone |
| Three fingers sideways | Next or previous full screen window or desktop |
| Three fingers up | Mission Control |

The bar has the same moves as buttons, a trackpad mode, a keyboard with ⌘ ⌃ ⌥ ⇧, your Claude jobs, and a button that turns the picture sideways.

It needs Screen Recording and Accessibility permission, and an unlocked Mac. **Keep the screen on** in the settings, on the page **Phone**, stops the Mac from locking by itself; anyone near the Mac can then use it.

Tap the **microphone** to speak instead of type: your words appear in the writing box, or in the job box when the jobs list is open. Telegram asks for the phone's microphone the first time.

The picture travels through a Cloudflare Quick Tunnel, a free service meant for tests, without a promise that it always works. Kavra asks before it downloads Cloudflare's `cloudflared` and checks Cloudflare's signature on it. The address is random, and the page opens only for your own Telegram account. Kavra closes it when nobody has watched for 3 minutes. While you watch, the notch shows a phone.

## Prices

Turn on **Prices** in the settings, then open the notch. The list is under the switch: up to eight, each with a name and the symbol that Yahoo Finance uses, such as `USDTRY=X`, `THYAO.IS` or `AAPL`.

`GRAM-GOLD-TRY` is the price of a gram of pure gold in lira, worked out from the ounce price and the dollar. A jeweler's price is different.

Prices come from a Yahoo Finance address that is not an official API. They can be delayed or wrong, and the address can stop working. They are for information only, not investment advice, and Kavra cannot trade. Kavra asks for them only while the notch is open, and Yahoo sees which symbols you follow.

## Privacy

Kavra has no account. Its small server carries the messages of the shared Telegram bot, takes the ideas you send and counts how many computers use Kavra, without knowing which.

- **Camera.** Off until you turn on lip control. It runs only while the command panel, whisper control, the convert list or the teaching screen is open. Frames are read on your Mac and thrown away; only the lip movements you taught are saved. When you ask for a photo from your phone, one picture goes to your Telegram chat.
- **Microphone.** On only while you hold right ⌥. Apple's speech recognition turns the whisper into text, on your Mac when it supports your language there and on Apple's servers otherwise. The same recognition reads voice messages you send to the bot and what you say in the live screen; that sound comes from your phone, not from the Mac's microphone, and Kavra does not keep it.
- **Your screen.** During whisper control, the text and button names of the window in front, including open documents, messages or terminal output, go to the AI tool with every step. Do not use it on windows you would not want to share.
- **The count.** Once a day Kavra tells its server that one more Mac uses it, with the version and whether it is the first time this week, this month or ever. No name and no number goes along. Turn it off under General in the settings.
- **Ideas and bug reports.** What you write under Write to us goes to the person who builds Kavra, only when you press Send.
- **Your documents.** Dropping a file sends nothing. Translation sends its text to your AI tool, only when you pick it.
- **Your phone.** Off until you connect it. The bot answers only the one Telegram account that scanned the code. What you write, the answers, permission requests and screenshots pass through Telegram, whose bot chats are not end-to-end encrypted. With the shared bot they also pass through its [server](../relay/README.md). Whoever holds your unlocked phone can use your Mac, so lock both. The bot's key is kept in a file only your user can read. During the live screen, the picture and your touches pass through Cloudflare, which could technically see them.
- **Accessibility.** Needed to notice the ⌥ key, read the window and type for you. No keystrokes are stored.

## Tokens

The numbers come from the logs that coding tools keep on this Mac: Claude Code in the terminal, in an editor or in the Claude app, and the tasks that the Claude app runs on this Mac. Chats and work in the cloud leave no count here, so they add no tokens; they only lower what is left.

The two bars under the table show how full Claude's 5 hour and weekly limits are. They include chats and work in the cloud.

**Left** is the share of a limit you can still use. The notch shows the smaller one of your 5 hour and weekly limits, amber under 25% and red under 10%. Hover over a tool in the panel to see both. At 20% and again at 5% the notch and your phone tell you, and once more when the limit is back. Turn all of this off with **What is left of my limits** in the settings.

- **Claude**: from Claude Code's own `/usage` command, every 5 to 10 minutes. Chats in the Claude app count too. Claude Code has to be installed and signed in.
- **Codex**: from the limits in its own session logs, so it is as fresh as your last turn.
- **Antigravity**: off until you turn it on in the settings, on the page **AI tools**. Kavra then adds a small helper to Antigravity as a [sidecar](https://antigravity.google/docs/sidecars) in `~/.gemini/config/sidecars/kavra-quota` and switches it on in `~/.gemini/config/config.json`, after saving a backup. Antigravity starts the helper and gives it access to its own local server; the helper asks for the quota once a minute and stores only the percentages. The notch shows the Gemini limit. This call is not documented by Google and can stop working.
- **Cursor, OpenCode and Copilot** keep no limit on this Mac that Kavra can read, so they show a dash.

The other columns count only tools that keep logs on this Mac. The Claude app does not write its token counts, so a chat there changes only what is left.

The number shown is input, cache writes and output. Tokens read from cache are left out because they would hide everything else; hover over a tool to see them. Counts come from your own Mac, so they can differ from your provider's bill.

- **Claude Code, Codex, Gemini CLI, Antigravity, OpenCode, and Copilot's command line** are read from the logs they already keep. Copilot's chat inside VS Code writes no counts that Kavra can read.
- **Cursor** writes no counts to disk, so Kavra adds one entry to `~/.cursor/hooks.json`. Cursor then hands over the numbers after each turn, and Kavra stores only those numbers. Counting starts from that moment and leaves out subagents. Your other hooks are kept, and a backup is saved. Turn off **Count Cursor tokens** to remove the entry; do that before deleting Kavra.

**Latest work** lists the newest request from these tools, at least one from each. Click a row to open its folder; the button on the row copies the command that goes on with it. Cursor keeps no request Kavra can read, so it shows only its tokens.

Not read yet: compressed Codex logs (`.jsonl.zst`) and encrypted Antigravity 1 conversations (`.pb`).

The layout of Antigravity's files was worked out with the help of [codeburn](https://github.com/getagentseal/codeburn).

## License

MIT
