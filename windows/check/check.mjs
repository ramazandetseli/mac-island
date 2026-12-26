// Runs the built app on a real Windows desktop and uses it: node check.mjs <kavra.exe> <folder for the photos>
import { execFileSync, spawn } from "node:child_process"
import { appendFileSync, mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs"
import { join, resolve, dirname } from "node:path"
import { fileURLToPath } from "node:url"
import { tmpdir } from "node:os"
import { chromium } from "playwright-core"
import { createServer } from "node:http"
import { createHash } from "node:crypto"

const [program, out] = process.argv.slice(2).map(path => resolve(path)), here = dirname(fileURLToPath(import.meta.url))
mkdirSync(out, { recursive: true })
const nap = time => new Promise(done => setTimeout(done, time))
const hand = (what, x = 0, y = 0, file = "x") => execFileSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(here, "hand.ps1"), what, Math.round(x), Math.round(y), file], { encoding: "utf8" }).trim()
let bad = 0
const all = []
const say = (good, text) => { const line = `${good ? "ok  " : "FAIL"} ${String(text).replace(/\r?\n/g, " / ").slice(0, 900)}`; all.push(line); writeFileSync(join(out, "report.txt"), all.join("\n")); console.log(good ? line : `::error title=FAIL::${line}`); if (!good) bad++ }
const until = async (act, text, time = 20000) => { let last; for (const end = Date.now() + time; Date.now() < end; await nap(300)) { try { last = await act(); if (last) { say(true, text); return last } } catch (trouble) { last = trouble.message } } say(false, `${text} (${last})`) }

// a home folder with a little work in it, and a Claude Code that only knows its limits
const home = join(tmpdir(), "kavra-check"), project = join(home, "magaza"), ago = time => new Date(Date.now() - time * 1000).toISOString()
mkdirSync(join(home, ".claude/projects/magaza"), { recursive: true }); mkdirSync(project, { recursive: true }); mkdirSync(join(home, "Pictures"), { recursive: true }); mkdirSync(join(home, "bin"), { recursive: true })
const line = (type, time, message) => JSON.stringify({ type, timestamp: ago(time), sessionId: "a", cwd: project, requestId: String(time), message }) + "\n"
const answer = (time, input, output) => line("assistant", time, { id: "m" + time, stop_reason: "end_turn", content: [], usage: { input_tokens: input, output_tokens: output } })
writeFileSync(join(home, ".claude/projects/magaza/a.jsonl"), [6, 5, 3, 2, 1].map((day, at) => line("user", day * 86400, { content: "Add a discount code box to the cart" }) + answer(day * 86400 - 9, [400, 900, 200, 650, 1200][at] * 1000, 40000)).join("") + line("user", 900, { content: "Add a discount code box to the cart" }) + answer(840, 1_500_000, 90_000))
writeFileSync(join(home, "bin/claude.cmd"), "@echo Current session: 12%% used, resets 11pm (UTC)\r\n@echo Current week (all models): 31%% used, resets 11pm (UTC)\r\n")

const claude = join(home, ".claude/settings.json"); writeFileSync(claude, '{"model":"opus"}')
const env = { ...process.env, KAVRA_HOME: home, USERPROFILE: home, PATH: join(home, "bin") + ";" + process.env.PATH, KAVRA_CHECK_PORT: "9333", KAVRA_BATTERY: "80+", KAVRA_AIR: "Ev|Okul|Komsu|Kafe|eduroam", KAVRA_RELEASES: "http://127.0.0.1:9444/latest", KAVRA_RELAY: "http://127.0.0.1:9445" }
// a server for the phone that only gives links
const heard = []
createServer(async (ask, answer) => { const parts = []; for await (const part of ask) parts.push(part); if (["/alive", "/word"].includes(ask.url)) heard.push([ask.url, JSON.parse(Buffer.concat(parts)), ask.headers.authorization]); answer.end(JSON.stringify({ ok: true, result: { link: "https://t.me/KavraTestBot?start=" + "k".repeat(48), bot: "KavraTestBot", id: 1 } })) }).listen(9445, "127.0.0.1")
// a small GitHub with a newer version, whose file is first a wrong one
const installer = readFileSync(join(here, "../Kavra-windows.exe")), digest = createHash("sha256").update(installer).digest("hex")
let newer = false, right = false
createServer((ask, answer) => {
  if (!newer) return answer.writeHead(404).end()
  if (ask.url !== "/latest") return answer.end(right ? installer : "wrong")
  answer.end(JSON.stringify({ tag_name: "v9.9.9", body: "## English\n\n- Kavra tells you about new versions and updates itself when you say so.\n- The limits beside the notch step back when a menu needs the room, and come back by themselves.\n- Taps work on a monitor arm too.\n\n## Türkçe\n\n- Yeni\n", assets: [{ name: "Kavra-windows.exe", size: installer.length, digest: "sha256:" + digest, browser_download_url: "http://127.0.0.1:9444/file" }] }))
}).listen(9444, "127.0.0.1")
const notes = spawn("notepad.exe", { detached: true, stdio: "ignore" }); notes.unref()
await nap(3000)
const kavra = spawn(program, { env, stdio: "ignore" }), folder = join(home, "Kavra")
// The bar writes down where everything is each time it comes to rest.
const state = () => { for (let left = 20; left; left--) try { return JSON.parse(readFileSync(join(folder, "state.json"), "utf8")) } catch { Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 30) } return {} }
const is = (test, text, time) => until(() => test(state()), text, time)
const photo = name => hand("photo", 0, 0, join(out, name))
// Right after a click the bar may still be on its way, so these two wait for it.
const patient = find => { for (let left = 100; left; left--) { const found = find(); if (found) return found; Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 50) } throw Error("not there: " + find) }
const item = key => patient(() => state().items?.find(item => item.key === key) ?? state().items?.find(item => item.key.includes(key)))
const spot = (where, name) => patient(() => state()[where]?.find(spot => spot.name.includes(name)))
const spot2 = name => patient(() => state().find?.spots.find(spot => spot.name === name))
process.on("uncaughtException", trouble => { say(false, "the check stopped: " + trouble.stack); process.exit(1) })
const press = async ([x, y], what = "click") => { hand("move", x, y); await nap(150); hand(what); await nap(300) }
if (!await is(now => now.apps?.length > 1 && now.apps.some(app => app.key.includes("notepad") && app.windows), "the bar starts and finds the open windows", 40000)) {
  photo("0-start.png"); const log = join(folder, "kavra.log")
  say(false, `exit ${kavra.exitCode}, log: ${existsSync(log) ? readFileSync(log, "utf8") : "none"}, state: ${JSON.stringify(state())}`); process.exit(1)
}
say(state().apps.every(app => app.icon), "apps: " + state().apps.map(app => `${app.name} [${app.key}] ${app.windows}${app.pinned ? " pinned" : ""}${app.icon ? "" : " NO ICON"}`).join(" | "))
await is(now => now.rise === 1, "the welcome opens"); photo("1-welcome.png")
const full = Number(hand("area").split(" ")[0])
const over = () => { const [x, y] = item("island").at.map(Math.round); return hand("at", x, y) }
say(state().small && hand("taskbar") === "True", "at first Kavra is an island on the Windows taskbar")
await press(spot("panel", "keep").at); await is(now => now.tour === 1 && now.rise === 1 && !now.welcome, "then the tour starts"); await nap(500); photo("1-tour.png")
await press(spot("panel", "next").at); await is(now => now.tour === 2 && now.panel.some(spot => spot.name === "connect"), "its second page offers to connect Claude Code"); await nap(300); photo("1-tour-claude.png")
await press(spot("panel", "connect").at); await is(now => now.tour === 3, "its third page"); await until(() => JSON.parse(readFileSync(claude, "utf8")).hooks?.PermissionRequest?.[0].hooks[0].args[0] === "--door", "Claude Code is connected"); say(JSON.parse(readFileSync(claude, "utf8")).model === "opus", "and its other settings stay")
await press(spot("panel", "next").at); await is(now => now.tour === 4, "and the phone"); await nap(500); photo("1-tour-phone.png")
await press(spot("panel", "next").at); await is(now => now.tour === 0 && now.rise === 0, "the tour ends"); await nap(1500); photo("1-island.png")
say(over() === "KavraBar", `the island is in front: ${over()}`); hand("move", 420, full - 4); hand("click"); await nap(1500)
say(over() === "KavraBar", `and stays there after a click on the taskbar: ${over()}`); photo("1-clicked.png"); hand("key", 0x1B); await nap(500)
await press(item("island").at); await is(now => now.rise === 1, "the island opens on the taskbar"); await nap(500); photo("1-open.png")
await press(item("island").at); await is(now => now.rise === 0, "and closes"); hand("move", 300, 200); await nap(4000)
say(true, "cost on the taskbar: " + hand("cost", kavra.pid, 20))
// Claude Code asks
const ask = (input, tool = "Bash", more = {}) => { const hook = spawn(program, ["--door"], { env: { ...env, ...more }, stdio: ["pipe", "pipe", "ignore"] }); hook.words = ""; hook.stdout.on("data", part => hook.words += part); hook.on("exit", () => hook.over = true); hook.stdin.end(JSON.stringify({ tool_name: tool, cwd: project, transcript_path: join(home, "log.jsonl"), tool_input: input })); return hook }
const ended = (hook, test, text) => until(() => hook.over && test(hook.words), text)
let hook = ask({ command: "npm run build", description: "Build the shop" }); await is(now => now.ask === "npm run build" && now.rise === 1, "Claude Code's question opens on the island"); await nap(700); photo("2-ask.png"); await press(spot("panel", "allow").at); await ended(hook, said => said.includes('"behavior":"allow"'), "allowed"); await is(now => !now.ask && now.rise === 0, "and it closes")
hook = ask({ command: "Remove-Item -Recurse dist" }); await is(now => now.ask && now.rise === 1, "a command that deletes"); await nap(700); photo("2-delete.png"); await press(spot("panel", "allow").at); await is(now => now.sure && now.ask, "needs a second press"); await nap(600); await press(spot("panel", "refuse").at); await ended(hook, said => said.includes('"behavior":"deny"'), "refused")
hook = ask({ command: "x" }); await is(now => now.ask && now.rise === 1, "a third one"); await nap(700); await press(spot("panel", "terminal").at); await ended(hook, said => said === "", "left to the terminal")
hook = ask({ questions: [{ question: "Where should the discount code go?", multiSelect: false, options: [{ label: "In the cart", description: "People see it before they pay" }, { label: "On the payment page", description: "" }] }, { question: "Which colours?", multiSelect: true, options: [{ label: "Red", description: "" }, { label: "Blue", description: "" }] }] }, "AskUserQuestion")
await is(now => now.panel?.filter(spot => spot.name === "option").length === 2 && now.rise === 1, "a question with its answers"); await nap(700); photo("2-question.png"); const options = () => state().panel.filter(spot => spot.name === "option")
await press(options()[0].at); await is(now => now.page === 1, "its second page"); await nap(500); await press(options()[0].at); await press(options()[1].at); await press(spot("panel", "chosen").at); await ended(hook, said => { const answers = JSON.parse(said).hookSpecificOutput.decision.updatedInput.answers; return answers["Where should the discount code go?"] === "In the cart" && answers["Which colours?"] === "Red, Blue" }, "is answered")
hook = ask({ command: Array.from({ length: 40 }, (_, at) => `echo line ${at + 1}`).join("\n") }); await is(now => now.ask && now.rise === 1, "a long command"); await nap(500); photo("2-long.png"); hand("move", 300, 200); hand("click"); await is(now => now.rise === 0 && now.pill.join().includes("Claude asks"), "a click elsewhere closes it, and the island still says it"); await press(item("island").at); await is(now => now.rise === 1 && now.ask, "a click brings it back")
hook.kill(); await is(now => !now.ask, "a question whose Claude Code is gone disappears")
const log2 = join(home, "log.jsonl"), said = (type, part) => JSON.stringify({ type, message: { content: [part] } }) + "\n"; writeFileSync(log2, said("assistant", { type: "tool_use", name: "Bash", id: "t1", input: { command: "y" } }))
hook = ask({ command: "y" }); await is(now => now.ask === "y", "one that the terminal answers"); appendFileSync(log2, said("user", { type: "tool_result", tool_use_id: "t1", content: "" })); await ended(hook, said => said === "", "goes away by itself")
hook = ask({ command: "ping -n 9 127.0.0.1" }); await is(now => now.ask, "one that runs"); await nap(1500); spawn("cmd.exe", ["/c", "ping -n 9 127.0.0.1"], { stdio: "ignore" }); await ended(hook, said => said === "", "after a yes in the terminal goes away too")
await is(now => now.rise === 0, "all is quiet"); say(true, "a job from the phone: " + await new Promise(done => { const one = ask({ command: "z" }, "Bash", { KAVRA_JOB: "1" }); one.on("exit", () => done(one.words === "" ? "asks nothing here" : "WRONG")) }))
// a file is dropped on the island
const sheet = join(project, "sheet.png"); hand("sheet", 0, 0, sheet)
const helper = (what, file) => spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(here, "hand.ps1"), what, "0", "0", file], { stdio: "ignore" })
const drop = async () => { helper("source", sheet); await until(() => hand("windows").includes("Source"), "something to drag"); await nap(500); const [x, y] = item("island").at; hand("drag", 105, 105, `${Math.round(x)},${Math.round(y)}`) }
await drop(); await is(now => now.hole && now.rise === 1 && now.panel.filter(spot => spot.name === "make").length === 3, "the island asks what to do with a dropped picture"); await nap(500); photo("2-drop.png")
await press(patient(() => state().panel.find(spot => spot.name === "make")).at); await is(now => now.hole?.made.length === 1, "a PDF is made"); say(readFileSync(join(project, "sheet.pdf")).subarray(0, 5).toString() === "%PDF-", "next to the picture"); await nap(400); photo("2-made.png")
await press(spot("panel", "keep").at); await is(now => now.shelf.length === 1 && !now.hole && now.panel.some(spot => spot.name === "shelf"), "it is kept on the shelf"); await nap(400); photo("2-shelf.png")
const got = join(home, "got.txt"); helper("target", got); await until(() => hand("windows").includes("Target"), "a place to drop it"); await nap(500); const from = spot("panel", "shelf").at; hand("drag", ...from, "105,105")
await until(() => readFileSync(got, "utf8").endsWith("sheet.pdf"), "the file is carried from the shelf into another program"); await is(now => now.shelf.length === 0, "and leaves the shelf")
hand("move", 300, 200); hand("click"); await is(now => now.rise === 0, "all is quiet again")
await drop(); await is(now => now.hole && now.rise === 1, "once more"); await nap(500); await press(state().panel.filter(spot => spot.name === "make")[2].at); await is(now => now.hole && !now.hole.working && (now.hole.made.length || now.hole.trouble), "the text in a picture"); const read = join(project, "sheet.txt"); say(true, "Windows read: " + (existsSync(read) ? readFileSync(read, "utf8") : state().hole.trouble)); await nap(300); photo("2-text.png")
await press(spot("panel", "keep").at); await is(now => now.shelf.length === 1, "on the shelf"); await press(spot("panel", "clear").at); await is(now => now.shelf.length === 0, "and off it"); hand("move", 300, 200); hand("click"); await is(now => now.rise === 0, "closed")

// prices
await press(item("island").at, "right"); await is(now => now.menu, "the menu for the prices"); await press(spot("menu", "Show prices").at); hand("move", 300, 200); hand("click"); await is(now => !now.menu, "are switched on"); await press(item("island").at); await is(now => now.quotes.length > 0, "prices come", 25000); say(true, state().quotes.join(" | ")); await nap(400); photo("2-prices.png"); hand("move", 300, 200); hand("click"); await is(now => now.rise === 0, "closed again")
await press(item("island").at, "right"); await is(now => now.menu, "the island has a menu"); await nap(300); photo("1-menu.png")
await press(spot("menu", "left of my limits").at); await is(now => now.menu && !now.limits && !now.pill.join().includes("69"), "a switch in the menu turns the limits off"); await press(spot("menu", "left of my limits").at); await is(now => now.menu && now.limits && now.pill.join().includes("69"), "and on again")
await press(spot("menu", "Use the Kavra bar").at)
await is(now => !now.small, "one click changes to the Kavra bar"); await until(() => hand("taskbar") === "False", "and the Windows taskbar goes away"); await nap(1500)
const work = Number(hand("area").split(" ")[1]); say(work < full && work > full - 120, `windows leave room for the bar: ${work} of ${full}`)
photo("2-bar.png")
await is(now => now.items.some(item => item.key === "tray") && now.tray[2] === 80 && now.tray[0] === 4, "network, sound and battery are on the bar"); say(true, "tray: " + JSON.stringify(state().tray))
hand("move", ...item("notepad").at); await is(now => now.grow === 1 && now.name && now.items.find(item => item.key.includes("notepad")).wide > now.icon * 1.5, "the icon grows under the real mouse"); photo("3-grown.png")
const before = hand("front"); hand("click"); await nap(1200); const after = hand("front"); hand("click"); await nap(1200); const again = hand("front")
say(before !== after || after !== again, `a click brings the window up and down: "${before}" > "${after}" > "${again}"`)
await press(item("island").at); await is(now => now.rise === 1, "the island opens")
await is(now => now.pill.join().includes("69"), "Claude's limit is read", 15000); await nap(800); photo("4-island.png")
say(state().panel.filter(spot => spot.name === "fill").length === 2, "two bars show how full Claude's limits are, also beside tokens")
say(state().works.some(work => work.includes("magaza")) && state().days.filter(Boolean).length === 6, "work and tokens are read: " + JSON.stringify(state().days))
const day = new Date(), name = `Kavra ${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, "0")}-${String(day.getDate()).padStart(2, "0")}.png`
await press(spot("panel", "share").at)
if (await until(() => existsSync(join(home, "Pictures", name)), "the week is saved")) { await nap(500); writeFileSync(join(out, "5-week.png"), readFileSync(join(home, "Pictures", name))) }
await is(now => now.said, "and says so"); photo("5-said.png")
await nap(1500); hand("move", 300, 200); hand("click"); await is(now => now.rise === 0, "a click elsewhere closes the island")
await press(item("notepad").at, "right"); await is(now => now.menu?.length > 3, "a right click opens the menu"); hand("move", ...spot("menu", "Keep").at); await nap(300); photo("6-menu.png")
hand("move", 300, 200); hand("click"); await is(now => !now.menu, "and a click elsewhere closes it")

// Kavra's own search
mkdirSync(join(home, "Documents"), { recursive: true }); writeFileSync(join(home, "Documents/Kavra note to myself.txt"), "x")
hand("move", 300, 200); await is(now => now.grow === 0, "the bar rests")
await press(item("start").at); await is(now => now.find && now.find.spots.filter(spot => spot.name.startsWith("found")).length > 5, "the start button opens Kavra's search"); await nap(1500); photo("6-search.png"); say(hand("front") === "Kavra Bar", "and it has the keyboard: " + hand("front"))
hand("type", 0, 0, "note"); await is(now => now.find?.text === "note" && now.find.spots[0].name.includes("Notepad"), "typing finds an app"); await nap(500); photo("6-found.png")
hand("type", 0, 0, "{BACKSPACE 4}12{MULTIPLY}4,5"); await is(now => now.find?.spots[0].name === "found 54", "and works out a sum"); await nap(300); photo("6-sum.png")
hand("type", 0, 0, "{ESC}"); await is(now => now.find?.text === "", "escape clears it"); hand("type", 0, 0, "kavra note"); await is(now => now.find?.spots.some(spot => spot.name === "found Kavra note to myself.txt"), "a file in Documents is found"); say(true, "found: " + state().find.spots.map(spot => spot.name).slice(0, 7).join(" | "))
hand("type", 0, 0, "{ESC}"); hand("type", 0, 0, "{ESC}"); await is(now => !now.find, "and escape closes it"); say(hand("front") !== "Kavra Bar", "the window before is in front again: " + hand("front"))
hand("key", 0x5B); await is(now => now.find, "the Windows key opens it too"); await nap(600); hand("type", 0, 0, "paint{ENTER}"); await is(now => !now.find, "enter closes it"); await until(() => hand("windows").includes("Paint") || state().apps.some(app => app.windows && /paint/i.test(app.name)), "and opens the app"); photo("6-paint.png")
for (const window of ["Untitled - Paint"]) hand("close", 0, 0, window); await nap(1500)
hand("with", 0x53); await is(now => now.find, "the Windows key with S opens it, not the search of Windows"); say(hand("kind") === "KavraBar", "nothing of Windows is over it: " + hand("kind")); hand("key", 0x5B); await is(now => !now.find, "the Windows key closes it again")
const open3 = hand("front"); hand("with", 0x44); await nap(1200); const bare = hand("front"); hand("with", 0x44); await nap(1200); say(!state().find && bare !== open3, `the Windows key with D still shows the desktop: "${open3}" > "${bare}"`)
hand("deaf"); { const kinds = []; for (let left = 12; left && !state().find; left--) { kinds.push(hand("kind")); await nap(400) }
  if (state().find) { await nap(900); say(hand("kind") === "KavraBar", "where Kavra cannot hear the key, its search takes the place of the Windows menu: " + [...new Set(kinds)] + " > " + hand("kind")); photo("6-instead.png"); hand("type", 0, 0, "{ESC}"); await is(now => !now.find, "closed") }
  else { photo("6-instead.png"); say(!kinds.includes("Windows.UI.Core.CoreWindow"), "the Windows menu does not open on this machine, so its place cannot be taken: " + [...new Set(kinds)]) } }
hand("key", 0x1B); hand("move", 300, 200); hand("click"); await is(now => now.grow === 0 && !now.find, "all is quiet")

// the network and the speaker
const near = by => { const { at: [x, y], wide } = item("tray"); return [x - wide / 2 + by, y] }
// The icons grow on the way there and move the signs a little, so the hand looks once more before it presses.
const touch = async by => { hand("move", ...near(by)); await nap(700); hand("move", ...near(by)); await nap(500); hand("click"); await nap(300) }
await touch(10); await is(now => now.quick?.filter(spot => spot.name.startsWith("air ")).length === 5, "a click on the network shows the networks around"); await nap(500); photo("6-wifi.png")
await press(spot("quick", "air Komsu").at); await is(now => now.quick?.some(spot => spot.name === "join"), "a new one asks for its password"); say(hand("front") === "Kavra Bar", "with the keyboard"); hand("type", 0, 0, "gizli-sifre"); await nap(500); photo("6-wifi-key.png")
say(!JSON.stringify(state()).includes("gizli") && !readFileSync(join(folder, "settings.json"), "utf8").includes("gizli"), "the password is written down nowhere")
await press(spot("quick", "seen").at); await nap(300); photo("6-wifi-seen.png"); await press(spot("quick", "join").at); await nap(1500); photo("6-wifi-trouble.png"); hand("type", 0, 0, "{ESC}"); await is(now => !now.quick, "escape closes it")
if (state().tray[1] === null) { say(true, "no speaker on this machine") }
else {
  await touch(34); await is(now => now.quick?.some(spot => spot.name === "volume"), "a click on the speaker shows the volume"); await nap(900); photo("6-sound.png"); say(state().over <= 0, "all of it is on the screen"); say(true, "sound: " + state().quick.map(spot => spot.name).join(" | "))
  const [mx, my] = spot("quick", "volume").at; hand("move", mx, my); hand("click"); await is(now => Math.abs(now.tray[1] - 50) <= 2, "a click in its middle is half as loud"); hand("drag", mx, my, `${mx - 70},${my}`); await is(now => now.tray[1] < 30 && now.tray[1] > 5, "dragging makes it quieter"); photo("6-sound-low.png")
  await press(spot("quick", "mute").at); await is(now => now.tray[1] === 0, "and it can be muted"); await press(spot("quick", "mute").at); await is(now => now.tray[1] > 0, "and heard again")
  await touch(34); await is(now => !now.quick, "a second click closes it")
}
await touch(10); await is(now => now.quick, "open once more"); hand("move", 300, 200); hand("click"); await is(now => !now.quick, "a click elsewhere closes it")
await press(item("start").at); await is(now => now.find, "open once more"); await press(spot2("off").at); await is(now => now.find, "shutting down asks first"); await nap(400); photo("6-off.png"); hand("move", 300, 200); hand("click"); await is(now => !now.find, "a click elsewhere closes it")
// the Task Manager runs as administrator
spawn("cmd.exe", ["/c", "start", "taskmgr"], { stdio: "ignore" }); await until(() => state().apps.some(app => app.windows && /taskmgr/.test(app.key)), "the Task Manager is open"); await nap(1500)
await press(item("taskmgr").at, "right"); await is(now => now.menu, "its menu"); await press(spot("menu", "Close window").at); await until(() => !state().apps.some(app => app.windows && /taskmgr/.test(app.key)), "it closes")
if (state().winter) { hand("move", ...item("clock").at); await is(now => now.snows, "it snows on the bar"); await nap(2500); photo("6-snow.png"); hand("move", 300, 200) }
await press(item("desk").at); await nap(1200); photo("6-desktop.png"); await press(item("desk").at); await nap(800); say(true, "the line at the right end shows the desktop")
await press(item("clock").at, "right"); await is(now => now.menu, "the clock has a menu"); await press(spot("menu", "Bar settings").at)
let browser; await until(async () => browser = await chromium.connectOverCDP("http://127.0.0.1:9333"), "the settings start", 40000)
const page = await until(() => browser.contexts()[0].pages().find(page => page.url().includes("settings.html")), "the settings open")
page.on("pageerror", trouble => say(false, "page: " + trouble.message))
await until(() => hand("front") === "Kavra settings", "in front"); await nap(1500); photo("7-settings.png")
await page.evaluate(() => save({ look: "dusk", icon: 46 })); await is(now => now.look === "dusk" && now.icon === 46, "a change shows on the bar"); await nap(1500); photo("8-dusk.png")
const speak = async (name, lang) => { await page.getByRole("button", { name, exact: true }).click(); await until(() => page.url().includes("lang=" + lang) && page.locator("#tabs button").count(), "the settings speak " + name) }
await speak("Türkçe", "tr"); say(await page.getByRole("tab", { name: "Özellikler" }).count() === 1, "in Turkish"); await is(now => /Oca|Şub|Mar|Nis|May|Haz|Tem|Ağu|Eyl|Eki|Kas|Ara/.test(now.date), "and so does the bar, at once: " + state().date); await nap(700); photo("8-turkish.png"); await speak("English", "en")
await page.getByRole("tab", { name: "Apps" }).click(); await nap(4000); photo("9-apps.png")
const apps = await page.evaluate(() => invoke("all_apps")); say(apps.length > 5 && apps[0].pinned, `installed apps are listed: ${apps.length}, ${apps.slice(0, 12).map(app => app.name).join(", ")}`)
const extra = apps.find(app => !app.pinned && !/explorer|notepad|edge|terminal/i.test(app.name)); await page.evaluate(key => invoke("pin", { key, on: true }), extra.key)
await is(now => now.apps.some(app => app.key === extra.key && app.pinned && app.icon), `${extra.name} is added to the bar`)
await page.evaluate(key => invoke("pin", { key, on: false }), extra.key); await is(now => !now.apps.some(app => app.key === extra.key), "and removed")

// the phone
await page.getByRole("tab", { name: "Phone" }).click(); await nap(600); photo("9-phone.png")
await page.getByRole("button", { name: "Connect" }).click(); await until(() => page.locator("svg.code path").count(), "a code for the phone comes"); await nap(500); photo("9-phone-code.png")
say(existsSync(join(folder, "phone.json")), "it is kept"); await page.getByRole("button", { name: "Cancel" }).click(); await until(() => !existsSync(join(folder, "phone.json")), "and forgotten")

// the count and a word to whoever builds Kavra
{ const counts = heard.filter(([door]) => door === "/alive"); say(counts.length === 1 && Object.keys(counts[0][1]).sort().join() === "first,month,os,version,week" && counts[0][1].os === "windows" && !counts[0][2], "it is counted once, and says nothing about the person: " + JSON.stringify(counts.map(one => one[1]))) }
await page.getByRole("tab", { name: "Write to us" }).click(); await page.getByRole("button", { name: "A bug" }).click(); await page.getByLabel("Your message").fill("The bar went away"); await page.getByLabel("Add the end of the log").check(); await until(async () => !(await page.locator("pre.log").getAttribute("hidden")), "the log can be read before it goes"); await nap(400); photo("9-word.png")
await page.getByRole("button", { name: "Send" }).click(); await until(() => page.getByText("it has arrived").count(), "a word is sent"); { const sent = heard.find(([door]) => door === "/word")?.[1]; say(sent?.kind === "bug" && sent.text === "The bar went away" && !JSON.stringify(sent).toLowerCase().includes("runneradmin"), "with what was written: " + JSON.stringify(sent)) }

// a job ends
const jobs = join(home, ".claude/projects/magaza/b.jsonl"), told = (type, time, message) => line(type, time, message).replace('"sessionId":"a"', '"sessionId":"b"')
writeFileSync(jobs, told("user", 5, { content: "Run the tests" }) + told("assistant", 3, { id: "b1", stop_reason: "tool_use", content: [], usage: { input_tokens: 10, output_tokens: 10 } })); await nap(24000)
appendFileSync(jobs, told("assistant", 0, { id: "b2", stop_reason: "end_turn", content: [], usage: { input_tokens: 10, output_tokens: 10 } })); await is(now => now.pill.join().includes("Done: magaza"), "the island says that a job is done", 26000); photo("9-done.png")

// a newer version
say(await page.evaluate(() => invoke("look")) === "unknown", "without an answer from GitHub nothing happens"); newer = true
say(await page.evaluate(() => invoke("look")) === "newer", "a newer version is found"); await is(now => now.offer?.version === "9.9.9" && now.rise === 1, "the island says what is new"); await nap(500); photo("9-update.png")
await press(spot("panel", "update").at); await is(now => now.offer?.trouble, "a wrong file is not installed"); await press(spot("panel", "later").at); await is(now => now.rise === 0, "later closes it")
hand("move", 300, 200); await is(now => now.grow === 0, "at rest"); await nap(400); hand("move", ...item("island").at); await nap(700); hand("move", ...item("island").at); await nap(500); hand("click"); await is(now => now.rise === 1 && now.ready === "9.9.9" && now.panel.some(spot => spot.name === "ready now"), "from then on the panel says at its top that there is an update"); await nap(600); photo("9-ready.png")
{ const { at: [x, y] } = patient(() => state().panel?.find(spot => spot.name === "ready")); await press([x - 150, y]) } await is(now => now.panel.some(spot => spot.name === "later"), "a click on it shows what is new"); await press(spot("panel", "later").at); await is(now => now.rise === 0, "and later closes that too")

// drag an icon to another place, and out of the bar
const keys = () => state().apps.filter(app => app.pinned).map(app => app.key), first = keys()
if (first.length > 1) {
  const [a, b] = [item(first[0]).at, item(first[1]).at]
  hand("drag", b[0], b[1], `${a[0]},${a[1]}`); await until(() => keys()[0] === first[1], "an icon can be dragged to another place"); await nap(800)
  hand("move", 300, 200); await is(now => now.grow === 0, "the icons rest"); await nap(400)
  const last = keys().at(-1), from = item(last).at; hand("drag", from[0], from[1], `${from[0]},${from[1] - 400}`); await until(() => !keys().includes(last), "and out of the bar")
} else say(true, `only ${first.length} pinned app, so nothing to drag`)

await page.evaluate(() => save({ hide: "always" })); await nap(300); hand("move", 300, 200); await is(now => now.down === 1 && !now.shown, "the bar hides"); await nap(1000); photo("10-hidden.png")
hand("move", 512, full - 1); await is(now => now.down === 0 && now.shown, "the bar comes back at the edge")
await page.evaluate(() => save({ hide: "never" })); await nap(1500); hand("move", 300, 200)
hand("close", 0, 0, "Kavra settings"); await until(() => !hand("windows").includes("Kavra settings"), "the settings close"); await nap(6000)
say(true, "cost of the Kavra bar: " + hand("cost", kavra.pid, 30))
const game = spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(here, "hand.ps1"), "full", "60"], { stdio: "ignore" })
await nap(5000); hand("move", 300, 200)
// On a slow machine the first click can come before the game is there.
await until(() => { if (hand("front") === "A game") return true; hand("click"); return hand("front") === "A game" }, "a game fills the screen"); await is(now => now.full && now.down === 1 && !now.shown, "the bar goes away"); await nap(1500); photo("11-game.png")
const cursor = hand("cursor"); hand("move", 512, full - 1)
await is(now => now.down === 0 && now.shown, `the mouse at the very bottom calls it (cursor ${cursor})`); await nap(400); photo("12-game-bar.png")
hand("move", 512, 200); await is(now => now.down === 1 && !now.shown, "and it leaves again"); game.kill(); await is(now => !now.full && now.shown, "after the game the bar is back")
await press(item("clock").at, "right"); await is(now => now.menu, "the clock's menu"); await press(spot("menu", "Go back").at); await is(now => now.small && now.shown, "one click brings the Windows taskbar back"); await nap(1500)
say(hand("taskbar") === "True" && over() === "KavraBar", "with the island on it"); photo("13-back.png")
await press(item("island").at, "right"); await is(now => now.menu, "the island's menu"); await press(spot("menu", "Use the Kavra bar").at); await until(() => hand("taskbar") === "False", "and away again"); await nap(1000)
kavra.kill(); await until(() => hand("taskbar") === "True", "Kavra is killed and the Windows taskbar comes back")
// a small laptop on its battery: 819 by 614, which is less than a 1366 by 768 screen at 125%
newer = false; await nap(1500)
const small = spawn(program, { env: { ...env, PATH: process.env.PATH, KAVRA_SCALE: "1.25", KAVRA_BATTERY: "22" }, stdio: "ignore" })
await is(now => now.saving && now.tray?.[2] === 22 && now.items.some(item => item.key === "tray"), "a laptop without its cable", 40000); await nap(1500); photo("13-laptop.png")
const fits = async (what, open) => { await is(open, what); await nap(700); say(state().over <= 0, `${what} fits a small screen (${state().over})`); photo(`13-laptop-${what.split(" ").at(-1)}.png`) }
await press(item("island").at); await is(now => now.missing === 1, "without Claude Code its limit is not known"); await fits("the panel", now => now.rise === 1 && now.panel.some(spot => spot.name === "claude")); await press(spot("panel", "no claude").at); await is(now => !now.panel.some(spot => spot.name === "claude"), "the offer to install it goes away for good"); await press(item("island").at); await is(now => now.rise === 0, "closed")
await press(item("start").at); await fits("the search", now => now.find); hand("type", 0, 0, "{ESC}"); await is(now => !now.find, "closed")
await press(item("island").at, "right"); await fits("the menu", now => now.menu); await press(spot("menu", "Show me around").at); await is(now => now.tour === 1 && now.rise === 1, "the tour"); let widest = 0
for (let page = 2; page <= 4; page++) { await press(spot("panel", "next").at); await is(now => now.tour === page, "page " + page); await nap(400); widest = Math.max(widest, state().over) } say(widest <= 0, "the tour fits too")
await press(spot("panel", "next").at); await is(now => now.tour === 0, "its end"); if (state().winter) { await nap(1500); say(!state().snows, "no falling snow on the battery") }
small.kill(); await until(() => hand("taskbar") === "True", "and away"); newer = true
right = true; const again2 = spawn(program, { env, stdio: "ignore" })
await is(now => now.offer?.version === "9.9.9" && now.rise === 1, "the next start finds the newer version by itself", 40000); await nap(500); await press(spot("panel", "update").at)
const running = () => execFileSync("powershell", ["-NoProfile", "-Command", "(Get-Process kavra -ErrorAction SilentlyContinue).Path"], { encoding: "utf8" }).trim().toLowerCase().split(/\r?\n/)
await until(() => running().some(path => path.endsWith("\\local\\kavra\\kavra.exe")) || (() => { throw Error(running().join()) })(), "the update is installed and Kavra starts again", 90000); say(again2.exitCode !== null, "the old one has ended"); await nap(4000); photo("14-updated.png")
const log = join(folder, "kavra.log"); if (existsSync(log)) say(!readFileSync(log, "utf8").includes("panic"), "log: " + readFileSync(log, "utf8"))
console.log(bad ? `${bad} FAILED` : "ALL OK"); process.exit(bad ? 1 : 0)
