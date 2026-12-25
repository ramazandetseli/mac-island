// Runs the built app on a real Windows desktop and uses it: node check.mjs <kavra.exe> <folder for the photos>
import { execFileSync, spawn } from "node:child_process"
import { mkdirSync, readFileSync, writeFileSync, existsSync } from "node:fs"
import { join, resolve, dirname } from "node:path"
import { fileURLToPath } from "node:url"
import { tmpdir } from "node:os"
import { chromium } from "playwright-core"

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

const env = { ...process.env, KAVRA_HOME: home, USERPROFILE: home, PATH: join(home, "bin") + ";" + process.env.PATH, KAVRA_CHECK_PORT: "9333" }
const notes = spawn("notepad.exe", { detached: true, stdio: "ignore" }); notes.unref()
await nap(3000)
const kavra = spawn(program, { env, stdio: "ignore" })
let browser
await until(async () => browser = await chromium.connectOverCDP("http://127.0.0.1:9333"), "the interface starts", 40000)
if (!browser?.contexts) {
  hand("photo", 0, 0, join(out, "0-start.png"))
  const log = join(home, "Kavra/kavra.log")
  say(false, `exit ${kavra.exitCode}, log: ${existsSync(log) ? readFileSync(log, "utf8") : "none"}, front "${hand("front")}", processes: ` + execFileSync("powershell", ["-NoProfile", "-Command", "Get-CimInstance Win32_Process -Filter \"Name='kavra.exe' or Name='msedgewebview2.exe'\" | ForEach-Object { $_.CommandLine.Substring(0, [Math]::Min(260, $_.CommandLine.Length)) }"], { encoding: "utf8" }))
  process.exit(1)
}
const page = await until(() => browser.contexts()[0].pages().find(page => page.url().includes("bar.html")), "the bar opens")
page.on("pageerror", trouble => say(false, "page: " + trouble.message))
const spot = async key => page.evaluate(key => { const item = rest.items.find(item => item.key === key || item.key.includes(key)); return item && { x: (item.x + item.wide / 2) * devicePixelRatio, wide: item.wide, y: innerHeight - edge - 11 - settings.icon / 2 } }, key)
const floor = () => page.evaluate(() => innerHeight)
await until(() => page.evaluate(() => state.apps.length > 1 && state.apps.some(app => app.key.includes("notepad") && app.windows.length)), "open windows are found")
say(true, "apps: " + await page.evaluate(() => state.apps.map(app => `${app.name} [${app.key}] ${app.windows.length}${app.pinned ? " pinned" : ""}${app.icon ? "" : " NO ICON"}`).join(" | ")))
await until(() => page.evaluate(() => rise.value > .99), "the welcome opens"); hand("photo", 0, 0, join(out, "1-welcome.png"))
const [full] = hand("area").split(" ").map(Number)
const at = async key => { const place = await spot(key), low = full - (await floor()) * await page.evaluate(() => devicePixelRatio); return [place.x, low + place.y] }

say(hand("taskbar") === "False", "the Windows taskbar is hidden from the start"); await page.click(".hello .strong")
await until(() => page.evaluate(() => rise.value === 0 && !settings.welcome), "the welcome closes"); await nap(1500)
const [, work] = hand("area").split(" ").map(Number); say(work < full && work > full - 120, `windows leave room for the bar: ${work} of ${full}`)
hand("photo", 0, 0, join(out, "2-bar.png"))
hand("move", ...await at("notepad")); await nap(600)
say(await page.evaluate(() => rest.items.find(item => item.key.includes("notepad")).wide > settings.icon * 1.5 && getComputedStyle($("name")).opacity === "1"), "the icon grows under the real mouse"); hand("photo", 0, 0, join(out, "3-grown.png"))
const before = hand("front"); hand("click"); await nap(1200); const after = hand("front"); hand("click"); await nap(1200); const again = hand("front")
say(before !== after || after !== again, `a click brings the window up and down: "${before}" > "${after}" > "${again}"`)
hand("move", ...await at("pill")); hand("click"); await until(() => page.evaluate(() => rise.value > .99), "the island opens")
await until(() => page.evaluate(() => $("pill").textContent.includes("69")), "Claude's limit is read", 15000); await nap(800); hand("photo", 0, 0, join(out, "4-island.png"))
say(await page.evaluate(() => $("panel").innerText.includes("magaza") && state.snapshot.days.filter(Boolean).length === 6), "work and tokens are read: " + await page.evaluate(() => $("panel").innerText.slice(0, 200)))
await page.evaluate(() => Panel.share()); const day = new Date(), name = `Kavra ${day.getFullYear()}-${String(day.getMonth() + 1).padStart(2, "0")}-${String(day.getDate()).padStart(2, "0")}.png`
if (await until(() => existsSync(join(home, "Pictures", name)), "the week is saved")) writeFileSync(join(out, "5-week.png"), readFileSync(join(home, "Pictures", name)))
say(await page.evaluate(() => Panel.note?.length > 0), "and says so: " + await page.evaluate(() => Panel.note)); await nap(1500)
hand("move", 300, 200); hand("click"); await until(() => page.evaluate(() => rise.value === 0), "a click elsewhere closes the island")
await page.evaluate(() => invoke("open_settings")); await until(() => hand("front") === "Kavra", "settings open in front"); await nap(1200); hand("photo", 0, 0, join(out, "6-settings.png"))
await page.evaluate(() => save({ look: "dusk", icon: 46 })); await until(() => page.evaluate(() => settings.look === "dusk" && document.querySelector(".app").offsetWidth === 46), "a change shows on the bar"); await nap(1500); hand("photo", 0, 0, join(out, "7-dusk.png"))
const bottom = await page.evaluate(() => (screenY + outerHeight) * devicePixelRatio); say(Math.abs(bottom - full) < 3, `the bar stays at the bottom: ${bottom} of ${full}`)
hand("move", 165, 169); hand("click"); await nap(4000); hand("photo", 0, 0, join(out, "8-apps.png"))
const apps = await page.evaluate(() => invoke("all_apps")); say(apps.length > 5 && apps[0].pinned, `installed apps are listed: ${apps.length}, ${apps.slice(0, 12).map(app => app.name).join(", ")}`)
const extra = apps.find(app => !app.pinned && !/explorer|notepad|edge|terminal/i.test(app.name)); await page.evaluate(key => invoke("pin", { key, on: true }), extra.key)
await until(() => page.evaluate(key => state.apps.some(app => app.key === key && app.pinned && app.icon), extra.key), `${extra.name} is added to the bar`)
await page.evaluate(key => invoke("pin", { key, on: false }), extra.key); await until(() => page.evaluate(key => !state.apps.some(app => app.key === key), extra.key), "and removed")
await page.evaluate(() => { const notepad = state.apps.find(app => app.key.includes("notepad")); menu.app(notepad) }); await nap(500); hand("photo", 0, 0, join(out, "9-menu.png")); await page.evaluate(() => menu.close())
await page.evaluate(() => save({ hide: "always" })); hand("move", 300, 200); await until(() => page.evaluate(() => down.value > .99), "the bar hides"); hand("photo", 0, 0, join(out, "10-hidden.png"))
hand("move", 512, full - 1); await until(() => page.evaluate(() => down.value < .01), "the bar comes back at the edge")
await page.evaluate(() => save({ hide: "never" })); await nap(1500); hand("move", 300, 200); await nap(1500)
say(true, "cost at rest: " + hand("cost", kavra.pid, 20))
const game = spawn("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", join(here, "hand.ps1"), "full", "45"], { stdio: "ignore" })
await nap(5000); hand("move", 300, 200); hand("click"); await until(() => hand("front") === "A game", "a game fills the screen"); await until(() => page.evaluate(() => full && down.value > .99), "the bar goes away"); await nap(1500); hand("photo", 0, 0, join(out, "11-game.png"))
const cursor = hand("cursor"); hand("move", 512, full - 1)
if (cursor !== "0") {
  await until(() => page.evaluate(() => down.value < .01), "the mouse at the very bottom calls it"); await nap(400); hand("photo", 0, 0, join(out, "12-game-bar.png"))
  hand("move", 512, 200); await until(() => page.evaluate(() => down.value > .99), "and it leaves again")
} else { await nap(1500); say(await page.evaluate(() => down.value > .99), `without a visible mouse (${cursor}) the bar stays away`) }
game.kill(); await nap(1500)
kavra.kill(); await until(() => hand("taskbar") === "True", "Kavra is killed and the Windows taskbar comes back")
const log = join(home, "Kavra/kavra.log"); if (existsSync(log)) say(!readFileSync(log, "utf8").includes("panic"), "log: " + readFileSync(log, "utf8"))
console.log(bad ? `${bad} FAILED` : "ALL OK"); process.exit(bad ? 1 : 0)
